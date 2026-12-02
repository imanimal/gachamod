// One profile's page: its mods as cards, where each card's switch puts the mod in the profile or takes it out. Two
// tabs: the mods in it, and every mod to add from. On the profile in use the switch turns the mod on or off (the same
// thing); on another profile only its list changes and no files move until you switch to it. A mod taken out stays on
// screen until you leave the tab, so a slip is one click to put back. The name renames on a click and the icon opens
// its picker. Many mods can be selected (Ctrl+click, Shift+click, Ctrl+A) and added, removed from the profile or moved
// to the trash at once, and earlier versions of the profile can be put back. Route: { view: "profiles", profile,
// tab?: "every", modId? }. Keys: arrows move, Enter opens the details, Space adds or takes out, Del takes out of the
// profile, Shift+Del moves to the trash, Ctrl+Space selects, Esc clears. Owner: HOME/PROFILES area.
import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { errorText, library, profiles, type GameId, type ModEntry, type Profile, type ProfileVersion } from "../../lib/api";
import { record } from "../../lib/history";
import { t, tn } from "../../lib/i18n";
import { portraitNow, usePortraitBatch, usePortraitsVersion } from "../../lib/portraits";
import { jsonPref, useNsfw } from "../../lib/prefs";
import { closeRoute, patchRoute, useRoute } from "../../lib/store";
import { menuFor, menuHandler, openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { withoutKeys } from "../../lib/menuHints";
import { Icon } from "../../ui/Icon";
import { Badge, Button, Dialog, Empty, IconButton, SearchField, Skeleton, Tabs, timeAgo, Waiting } from "../../ui/kit";
import { Popover } from "../../ui/Popover";
import { RenameTitle } from "../../ui/Rename";
import { useSelectAllKey } from "../../ui/selectAll";
import { toast } from "../../ui/toast";
import { getUpdate, modsName, openDetails, setOn, setParent, trashMods } from "../library/actions";
import { anchorFor, askOverlap, overlappingAll } from "../library/overlap";
import { liveCharacterOf } from "../ingame/data";
import { useMods } from "../library/data";
import { moveInGrid } from "../library/gridNav";
import { ModCard } from "../library/ModCard";
import { ModDrawerHost } from "../library/ModDrawer";
import { useTrashDays } from "../settings/automatic";
import { patchProfile, renameProfile, restoreVersion, takeVersionsRequest, useVersionsRequest, type EditFocus } from "./actions";
import { profilesChanged, type useCharacters } from "./data";
import { IconPicker } from "./ProfileEditor";
import { ProfileIcon } from "./ProfileIcon";
import "../characters/characters.css";

type Sort = "character" | "name" | "newest";
/** How a profile's mods are sorted, the same for every profile. */
const sortPref = jsonPref<Sort>("profiles.modSort", "character");
const SORTS: Record<Sort, (a: ModEntry, b: ModEntry) => number> = {
  character: (a, b) => (a.character ?? "￿").localeCompare(b.character ?? "￿") || a.name.localeCompare(b.name),
  name: (a, b) => a.name.localeCompare(b.name),
  newest: (a, b) => b.installedAt - a.installedAt || a.name.localeCompare(b.name),
};
const sortLabel = (s: Sort) => (s === "name" ? t("Name") : s === "newest" ? t("Newest first") : t("Character"));

/** Put mods in another profile (not the one in use) and take others out, as one step. Only its list changes. */
async function setMembers(game: GameId, id: number, ins: string[], outs: string[]) {
  if (outs.length) await profiles.setMods(id, outs, false);
  if (ins.length) await profiles.setMods(id, ins, true);
  profilesChanged(game);
}

/** The nearest box above `el` that scrolls up and down, or null for the window. */
function scroller(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) if (/(auto|scroll)/.test(getComputedStyle(p).overflowY)) return p;
  return null;
}

export function ProfilePage({ game, p, chars, busy, onSwitch, onEdit, renaming, onRenaming }: {
  game: GameId; p: Profile; chars: ReturnType<typeof useCharacters>; busy: boolean;
  onSwitch: () => void; onEdit: (focus?: EditFocus) => void;
  /** The heading is a name field (a menu's Rename); `onRenaming` hears when it opens or closes. */
  renaming?: boolean; onRenaming?: (on: boolean) => void;
}) {
  const route = useRoute();
  const tab = route.tab === "every" ? "every" : "in";
  const { mods, loaded } = useMods(game);
  const nsfw = useNsfw();
  const trashDays = useTrashDays();
  const sort = sortPref.use();
  usePortraitsVersion();
  const [query, setQuery] = useState("");
  const [members, setMembersState] = useState<Set<string> | null>(null);
  // mods taken out during this visit to the tab stay on screen
  const [kept, setKept] = useState<Set<string>>(new Set());
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const anchor = useRef<string | null>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const [versionsOpen, setVersionsOpen] = useState(false);

  useEffect(() => { setKept(new Set()); setSelected(new Set()); }, [p.id, tab]);

  // the profile in use holds exactly the mods that are on; another one keeps its own list. Another profile's page
  // starts empty, so the last one's mods never show under this name.
  const stamp = `${p.updatedAt}:${p.modCount}`;
  useEffect(() => { setMembersState(null); }, [p.id]);
  useEffect(() => {
    if (p.active) return;
    let live = true;
    profiles.members(p.id).then((ids) => { if (live) setMembersState(new Set(ids)); })
      .catch((e) => { if (live) { setMembersState(new Set()); toast(errorText(e), true); } });
    return () => { live = false; };
  }, [p.id, p.active, stamp]);

  // "Restore an earlier version" from a menu anywhere opens here
  const asked = useVersionsRequest();
  useEffect(() => { if (asked === p.id) { takeVersionsRequest(); setVersionsOpen(true); } }, [asked, p.id]);

  const inIds = useMemo(() => (p.active ? new Set(mods.filter((m) => m.enabled).map((m) => m.id)) : members), [p.active, mods, members]);
  const ready = loaded && !!inIds;
  const isIn = useCallback((m: ModEntry) => !!inIds?.has(m.id), [inIds]);
  const real = useCallback((m: ModEntry) => mods.find((x) => x.id === m.id) ?? m, [mods]);

  // every installed mod shows; the cards blur the pictures of mods for adults unless the setting is Show
  const visible = mods;
  const inCount = useMemo(() => visible.filter(isIn).length, [visible, isIn]);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = visible.filter((m) => (tab === "every" || isIn(m) || kept.has(m.id))
      && (!q || m.name.toLowerCase().includes(q) || m.character?.toLowerCase().includes(q) || m.tags.some((tag) => tag.toLowerCase().includes(q))));
    // the card's switch shows whether it's in this profile
    return list.sort(SORTS[sort] ?? SORTS.character).map((m) => (m.enabled === isIn(m) ? m : { ...m, enabled: isIn(m) }));
  }, [visible, tab, isIn, kept, query, sort]);
  const shownRef = useRef(shown);
  shownRef.current = shown;

  // the selection only holds mods that are showing
  useEffect(() => {
    setSelected((s) => {
      if (!s.size) return s;
      const ids = new Set(shown.map((m) => m.id));
      const next = new Set([...s].filter((id) => ids.has(id)));
      return next.size === s.size ? s : next;
    });
  }, [shown]);
  const picked = useMemo(() => shown.filter((m) => selected.has(m.id)), [shown, selected]);
  const pickedRef = useRef(picked);
  pickedRef.current = picked;
  const selectAll = useCallback(() => setSelected(new Set(shownRef.current.map((m) => m.id))), []);
  useSelectAllKey(boxRef, ready && shown.length ? selectAll : null);

  usePortraitBatch(game, useMemo(() => [...new Set(shown.filter((m) => !m.preview && m.character).map((m) => m.character!))], [shown]));

  // ── changes, each with Undo ──

  /** `keep` (Shift): the character's other mods stay in without asking. `loud`: a toast with Undo even when the
   *  cards show the change (several at once). */
  const setIn = useCallback(async (list: ModEntry[], on: boolean, keep = false, loud = false) => {
    const ids = list.filter((m) => isIn(m) !== on).map((m) => m.id);
    if (!ids.length) return;
    if (!on) setKept((k) => new Set([...k, ...ids]));
    if (p.active) {
      // the profile in use: a normal switch, which asks about the character's other mods
      if (await setOn(game, mods.filter((m) => ids.includes(m.id)), on, mods, anchorFor(ids[0]!), keep)) profilesChanged(game);
      return;
    }
    const before = inIds ?? new Set<string>();
    const ins = on ? [...ids] : [];
    const outs = on ? [] : [...ids];
    const notes: string[] = [];
    if (on && !keep) {
      // the same rule as turning mods on ("Another skin already on"), with this profile's mods as the ones on
      const asIn = mods.map((m) => (m.enabled === before.has(m.id) ? m : { ...m, enabled: before.has(m.id) }));
      const going = asIn.filter((m) => ids.includes(m.id));
      const c = await askOverlap(game, going, asIn, anchorFor(ids[0]!));
      if (!c) return;
      if (c.parent && going.length === 1 && !(await setParent(game, mods.find((m) => m.id === going[0]!.id)!, c.parent, mods))) return;
      if (c.turnOffOthers) {
        // only the ones that change the same parts come out: a hair recolour stays next to an outfit
        const near = overlappingAll(going, asIn).filter((o) => !liveCharacterOf(game, o.id));
        const same = near.length ? await library.overlapping(game, ids, near.map((o) => o.id)).catch(() => near.map((o) => o.id)) : [];
        for (const o of near) if (same.includes(o.id)) { outs.push(o.id); notes.push(t("took out {name}", { name: o.name })); }
        if (outs.length) setKept((k) => new Set([...k, ...outs]));
      }
    }
    const next = new Set(before);
    for (const id of outs) next.delete(id);
    for (const id of ins) next.add(id);
    setMembersState(next);
    const named = mods.filter((m) => (on ? ins : outs).includes(m.id) && ids.includes(m.id));
    const what = modsName(named.length ? named : list);
    const base = on ? t("Added {mods} to {profile}", { mods: what, profile: p.name }) : t("Took {mods} out of {profile}", { mods: what, profile: p.name });
    const label = notes.length ? t("{label}, {notes}", { label: base, notes: notes.join(", ") }) : base;
    // the card's switch shows the mod going in or out: the toast is for the character's other mods it took out, and
    // for changes to several mods at once
    const brief = notes.length ? tn(notes.length, "Took {n} other mod for this character out of the profile", "Took {n} other mods for this character out of the profile")
      : loud ? (on ? tn(ids.length, "Added {n} mod to the profile", "Added {n} mods to the profile") : tn(ids.length, "Took {n} mod out of the profile", "Took {n} mods out of the profile"))
      : undefined;
    try {
      await setMembers(game, p.id, ins, outs);
      record({ label, brief, undo: () => setMembers(game, p.id, outs, ins), redo: () => setMembers(game, p.id, ins, outs) }, !brief);
    } catch (e) {
      setMembersState(before);
      toast(errorText(e), true);
    }
  }, [game, p, mods, inIds, isIn]);

  /** Take mods out of this profile (their files stay). Several at once toast with Undo. */
  const removeFromProfile = useCallback((list: ModEntry[]) => {
    const ins = list.filter(isIn);
    if (ins.length) void setIn(ins, false, false, ins.length > 1);
  }, [isIn, setIn]);
  /** Move mods to the trash: gone from every profile, back with Undo or from Mods, Trash. */
  const trash = useCallback(async (list: ModEntry[]) => {
    if (!list.length) return;
    await trashMods(game, list.map(real));
    setSelected(new Set());
  }, [game, real]);

  const flip = (id: string) => {
    setSelected((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
    anchor.current = id;
  };
  const selectRange = (toId: string, add: boolean) => {
    const ids = shownRef.current.map((x) => x.id);
    const a = anchor.current ? ids.indexOf(anchor.current) : -1, b = ids.indexOf(toId);
    if (a < 0 || b < 0) return false;
    const [lo, hi] = a < b ? [a, b] : [b, a];
    setSelected((s) => new Set([...(add ? s : []), ...ids.slice(lo, hi + 1)]));
    return true;
  };
  /** The mods an action on `m` covers: the selection when `m` is part of one, else `m`. */
  const targetOf = (m: ModEntry) => (selected.has(m.id) && picked.length > 1 ? picked : [m]);

  const trashItem = (list: ModEntry[], keys?: string): MenuEntry => ({
    label: trashDays > 0 ? t("Move to trash") : t("Delete"), icon: "trash", danger: true, keys,
    title: trashDays > 0
      ? tn(trashDays, "Removes it from every profile. The files stay on your PC for {n} day, and Undo or Mods, Trash puts it back", "Removes it from every profile. The files stay on your PC for {n} days, and Undo or Mods, Trash puts it back")
      : t("Deletes the files, from every profile. Mods from GameBanana can be downloaded again from Undo or Mods, Trash"),
    onClick: () => void trash(list),
  });

  const itemsFor = useCallback((m: ModEntry): MenuEntry[] => {
    const sel = pickedRef.current;
    const inSel = sel.length > 1 && sel.some((x) => x.id === m.id);
    const list = inSel ? sel : [m];
    const ins = list.filter(isIn), outs = list.filter((x) => !isIn(x));
    const every = shownRef.current;
    const selecting: MenuEntry[] = [
      { label: selected.has(m.id) ? t("Unselect") : t("Select"), icon: "select", keys: "Ctrl+Space", onClick: () => flip(m.id) },
      every.length > 1 && sel.length < every.length && { label: t("Select all shown"), icon: "select", keys: "Ctrl+A", onClick: selectAll },
      sel.length > 0 && { label: t("Clear the selection"), icon: "x", keys: "Esc", onClick: () => setSelected(new Set()) },
    ];
    // the mod menu without its own on/off (the card's switch means in or out here) and trash (it follows Remove
    // from profile, which takes its place)
    const rest = withoutKeys(menuFor("mod", { game, mod: real(m), selection: inSel ? sel.map(real) : undefined })
      .filter((e) => !(e && typeof e === "object" && "label" in e && (e.icon === "trash" || e.keys === "Space"))), ["Enter"]);
    while (rest.length && (rest[rest.length - 1] === "-" || !rest[rest.length - 1])) rest.pop();
    const cut = rest.indexOf("-");
    const body = cut < 0 ? [...rest, "-" as const, ...selecting] : [...rest.slice(0, cut), "-" as const, ...selecting, ...rest.slice(cut)];
    return [
      outs.length > 0 && { label: inSel ? tn(outs.length, "Add {n} mod to {name}", "Add {n} mods to {name}", { name: p.name }) : t("Add to {name}", { name: p.name }),
        icon: "plus", keys: "Space", onClick: () => void setIn(outs, true, false, outs.length > 1) },
      ...body,
      "-",
      ins.length > 0 && { label: t("Remove from profile"), icon: "minus", keys: "Del",
        title: p.active ? t("Takes it out of {name}, which is on now, so it turns off. The files stay", { name: p.name })
          : t("Takes it out of {name}. The files stay, and other profiles keep it", { name: p.name }),
        onClick: () => removeFromProfile(list) },
      trashItem(list, "Shift+Del"),
    ];
  }, [game, p.name, p.active, isIn, setIn, real, selected, selectAll, removeFromProfile, trashDays]); // eslint-disable-line react-hooks/exhaustive-deps

  const onOpen = useCallback((m: ModEntry, e: MouseEvent) => {
    if (e.ctrlKey || e.metaKey) { flip(m.id); return; }
    if (e.shiftKey && selectRange(m.id, true)) return;
    anchor.current = m.id;
    openDetails(m);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const onToggle = useCallback((m: ModEntry, on: boolean, keep: boolean) => void setIn([m], on, keep), [setIn]);
  const onMenu = useCallback((m: ModEntry, el: HTMLElement) => openMenu(el, itemsFor(m)), [itemsFor]);
  const onUpdate = useCallback((m: ModEntry) => void getUpdate(game, m), [game]);

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (moveInGrid(e, gridRef.current, ".mod-card-hit")) {
      // Shift+arrows select from the card the selection started at
      const to = (document.activeElement as HTMLElement | null)?.closest<HTMLElement>(".mod-card")?.dataset.mod;
      const from = (e.target as HTMLElement).closest<HTMLElement>(".mod-card")?.dataset.mod;
      if (e.shiftKey && to) { if (!anchor.current && from) anchor.current = from; selectRange(to, false); }
      return;
    }
    const id = (e.target as HTMLElement).closest<HTMLElement>(".mod-card-hit") && (e.target as HTMLElement).closest<HTMLElement>(".mod-card")?.dataset.mod;
    const m = id ? shownRef.current.find((x) => x.id === id) : undefined;
    if (!m) return;
    if (e.key === " " && (e.ctrlKey || e.metaKey)) { e.preventDefault(); flip(m.id); }
    else if (e.key === " ") {
      // the same rule as the menu: all in takes them out, otherwise in
      e.preventDefault();
      const list = targetOf(m);
      void setIn(list, !list.every((x) => x.enabled), e.shiftKey, list.length > 1);
    }
    else if (e.key === "Delete" && e.shiftKey) { e.preventDefault(); void trash(targetOf(m)); }
    else if (e.key === "Delete") { e.preventDefault(); removeFromProfile(targetOf(m)); }
    else if (e.key === "Escape" && selected.size) { e.preventDefault(); e.stopPropagation(); setSelected(new Set()); }
  };
  const onContextMenu = (e: MouseEvent<HTMLDivElement>) => {
    const id = (e.target as HTMLElement).closest<HTMLElement>(".mod-card")?.dataset.mod;
    const m = id ? shownRef.current.find((x) => x.id === id) : undefined;
    if (!m) return;
    e.preventDefault();
    e.stopPropagation();
    openMenu(e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : (e.target as Element), itemsFor(m));
  };

  // Del, Shift+Del and Esc with a selection work from anywhere on the page (not while typing or with a window open)
  useEffect(() => {
    if (!selected.size) return;
    const h = (e: globalThis.KeyboardEvent) => {
      if ((e.key !== "Delete" && e.key !== "Escape") || document.querySelector(".overlay, .ctx")) return;
      const el = e.target as HTMLElement | null;
      if (el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable)) return;
      if (el?.closest?.(".mod-grid")) return;
      e.preventDefault();
      if (e.key === "Escape") setSelected(new Set());
      else if (e.shiftKey) void trash(pickedRef.current);
      else removeFromProfile(pickedRef.current);
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [selected, trash, removeFromProfile]);

  // the row over the list holds the selection's actions; the bar at the bottom shows them once it is scrolled away
  const barRef = useRef<HTMLDivElement>(null);
  const [barSeen, setBarSeen] = useState(true);
  const hasRow = ready && shown.length > 0;
  useEffect(() => {
    const el = barRef.current;
    if (!hasRow || !el || typeof IntersectionObserver === "undefined") { setBarSeen(hasRow); return; }
    const io = new IntersectionObserver(([e]) => setBarSeen(!!e?.isIntersecting), { root: scroller(el) });
    io.observe(el);
    return () => io.disconnect();
  }, [hasRow]);

  const tipFor = (m: ModEntry) => (m.enabled ? t("{mod}. Enter opens the details, Space or Del takes it out of {profile}", { mod: m.name, profile: p.name })
    : t("{mod}. Enter opens the details, Space adds it to {profile}", { mod: m.name, profile: p.name }));
  const portraitOf = (m: ModEntry) => (m.preview || !m.character ? null : portraitNow(game, m.character, null));
  const total = visible.length;

  const pickedIn = picked.filter(isIn), pickedOut = picked.filter((m) => !isIn(m));
  const shownIn = shown.filter(isIn), shownOut = shown.filter((m) => !isIn(m));
  const actions = (
    <>
      {pickedOut.length > 0 && (
        <Button size="sm" icon="plus" onClick={() => void setIn(pickedOut, true, false, pickedOut.length > 1)}
          title={p.active ? t("Turns them on, since {name} is on now (Space)", { name: p.name }) : t("Adds them to {name} (Space)", { name: p.name })}>
          {t("Add to profile")}
        </Button>
      )}
      {pickedIn.length > 0 && (
        <Button size="sm" variant="ghost" icon="minus" onClick={() => removeFromProfile(pickedIn)}
          title={p.active ? t("Takes them out of {name}, which is on now, so they turn off. The files stay (Del)", { name: p.name })
            : t("Takes them out of {name}. The files stay, and other profiles keep them (Del)", { name: p.name })}>
          {t("Remove from profile")}
        </Button>
      )}
      <IconButton size="sm" icon="more" label={t("More actions")} onClick={(e) => openMenu(e.currentTarget, itemsFor(picked[0]!))} />
      <Button size="sm" variant="danger" icon="trash" onClick={() => void trash(picked)}
        title={trashDays > 0 ? t("Moves them to the trash, out of every profile. Undo puts them back (Shift+Del)") : t("Deletes their files, from every profile (Shift+Del)")}>
        {trashDays > 0 ? t("Move to trash") : t("Delete")}
      </Button>
      <IconButton size="sm" icon="x" label={t("Clear the selection (Esc)")} onClick={() => setSelected(new Set())} />
    </>
  );
  const every = picked.length === shown.length;
  const row = hasRow && (
    <div ref={barRef} className="mod-listbar" role="toolbar" aria-label={t("The list")}>
      <button type="button" role="checkbox" aria-checked={every ? true : picked.length ? "mixed" : false}
        className={`check mod-listbar-all${picked.length ? " on" : ""}`}
        title={every ? t("Clear the selection (Esc)") : t("Select every mod shown (Ctrl+A)")}
        onClick={() => (every ? setSelected(new Set()) : selectAll())}>
        <span className="check-box" aria-hidden="true"><Icon name={picked.length && !every ? "minus" : "check"} /></span>
        <span className="check-t">{picked.length ? t("{n} selected", { n: picked.length }) : t("Select all")}</span>
      </button>
      {picked.length > 0 ? actions : <>
        {shownOut.length > 0 && (
          <Button size="sm" variant="ghost" icon="plus" onClick={() => void setIn(shownOut, true, false, shownOut.length > 1)}
            title={tn(shownOut.length, "Adds the {n} mod shown that isn't in {name}. Undo takes it out again", "Adds the {n} mods shown that aren't in {name}. Undo takes them out again", { name: p.name })}>
            {t("Add all")}
          </Button>
        )}
        {shownIn.length > 0 && (
          <Button size="sm" variant="ghost" icon="minus" onClick={() => removeFromProfile(shownIn)}
            title={tn(shownIn.length, "Takes the {n} mod shown out of {name}. The files stay, and Undo puts it back", "Takes the {n} mods shown out of {name}. The files stay, and Undo puts them back", { name: p.name })}>
            {t("Remove all")}
          </Button>
        )}
      </>}
      <span className="hint mod-listbar-n">
        {shown.length < (tab === "every" ? total : inCount) ? t("{n} of {total} mods", { n: shown.length, total: tab === "every" ? total : inCount }) : tn(shown.length, "{n} mod", "{n} mods")}
      </span>
    </div>
  );

  return (
    <>
      <header className="char-hero profile-hero" onContextMenu={menuHandler(() => withoutKeys(menuFor("profile", { game, id: p.id })))}>
        <HeroIcon game={game} p={p} chars={chars} />
        <div className="char-hero-t">
          <button type="button" className="char-hero-back" onClick={() => closeRoute(["profile", "tab", "modId"])} title={t("Back to all profiles (Alt+Left)")}>
            {t("Profiles")}
          </button>
          <RenameTitle className="char-hero-name" value={p.name} maxLength={60} label={t("Profile name")} onRename={(n) => void renameProfile(game, p, n)}
            editing={renaming} onEditing={onRenaming} />
          <span className="hint">
            {p.updatedAt ? tn(inCount, "{n} mod, changed {when}", "{n} mods, changed {when}", { when: timeAgo(p.updatedAt) }) : tn(inCount, "{n} mod", "{n} mods")}
            {p.description ? `. ${p.description}` : ""}
          </span>
          <div className="char-hero-a">
            <Tabs value={tab} onChange={(v) => patchRoute({ tab: v === "every" ? "every" : undefined, modId: undefined })}
              tabs={[{ value: "in", label: t("In this profile"), icon: "profiles", count: ready ? inCount : undefined },
                { value: "every", label: t("Add mods"), icon: "plus", count: ready ? total - inCount : undefined }]} />
          </div>
        </div>
        <div className="char-hero-nav">
          {p.active
            ? <Badge tone="accent" icon="check" title={t("The profile in use. Turning mods on or off anywhere saves here")}>{t("On now")}</Badge>
            : <Button variant="primary" icon="swap" busy={busy} onClick={onSwitch} title={t("Turns mods on and off to match {name}", { name: p.name })}>{t("Switch to it")}</Button>}
          <IconButton icon="history" label={t("Restore an earlier version")} title={t("Restore an earlier version: the mods {name} had before a change", { name: p.name })}
            onClick={() => setVersionsOpen(true)} />
          <IconButton icon="edit" label={t("Edit")} title={t("Edit the name, icon, colour, banner and hotkey")} onClick={() => onEdit()} />
          <IconButton icon="more" label={t("More")} title={t("More (right-click the header works too)")} onClick={(e) => openMenu(e.currentTarget, withoutKeys(menuFor("profile", { game, id: p.id })))} />
        </div>
      </header>

      <div className="profile-page-bar">
        <SearchField value={query} onChange={setQuery} placeholder={tab === "every" ? t("Search every mod") : t("Search {name}", { name: p.name })} />
        <Button size="sm" variant="ghost" icon="sort" iconRight="down" title={t("Sort the mods")}
          onClick={(e) => openMenu(e.currentTarget, (["character", "name", "newest"] as Sort[]).map((s) => ({ label: sortLabel(s), checked: sort === s, onClick: () => void sortPref.set(s) })))}>
          {sortLabel(sort)}
        </Button>
        <span className="hint">
          {p.active ? t("It's the profile in use, so a switch here turns the mod on or off right away.")
            : t("Switches here only change {name}'s list. Mods turn on and off when you switch to it.", { name: p.name })}
        </span>
      </div>

      <div ref={boxRef} className="mod-grid-wrap">
        {!ready ? (
          <Waiting what={t("Reading the mods in {name}", { name: p.name })}>
            <div className="mod-grid is-loading" aria-busy="true">{Array.from({ length: 8 }, (_, i) => <Skeleton key={i} className="mod-card-skel" />)}</div>
          </Waiting>
        ) : !shown.length ? (
          query ? <Empty icon="search" title={t("Nothing matches")}>{tab === "every"
              ? t("No mod has \"{q}\" in the name, character or tags.", { q: query.trim() })
              : t("No mod in {name} has \"{q}\" in the name, character or tags.", { name: p.name, q: query.trim() })}</Empty>
          : tab === "every" ? <Empty icon="mods" title={t("No mods installed yet")}>{t("Mods you install show up here to add to {name}.", { name: p.name })}</Empty>
          : <Empty icon="profiles" title={t("Nothing in {name} yet", { name: p.name })}
              actions={<Button variant="primary" icon="plus" onClick={() => patchRoute({ tab: "every" })}>{t("Add mods")}</Button>}>
              {p.active ? t("Mods you turn on while it's in use are saved here.") : t("Add mods to it here, or switch to it and turn mods on.")}
            </Empty>
        ) : (
          <>
            {row}
            <div ref={gridRef} className="mod-grid cards" onKeyDown={onKey} onContextMenu={onContextMenu}
              onKeyUp={(e) => { if (e.key === " " && (e.target as HTMLElement).closest(".mod-card-hit")) e.preventDefault(); }}>
              {shown.map((m, i) => (
                <ModCard key={m.id} game={game} mod={m} index={i} row={false} selected={selected.has(m.id)} nsfw={nsfw} showCharacter
                  portrait={portraitOf(m)} tip={tipFor(m)} onOpen={onOpen} onToggle={onToggle} onMenu={onMenu} onUpdate={onUpdate} />
              ))}
            </div>
            {picked.length > 0 && !barSeen && (
              <div className="floatbar mod-bulk" role="toolbar" aria-label={t("Selected mods")}>
                <span className="floatbar-n">{t("{n} selected", { n: picked.length })}</span>
                {actions}
              </div>
            )}
          </>
        )}
      </div>

      {versionsOpen && <VersionsDialog game={game} p={p} onClose={() => setVersionsOpen(false)} />}
      <ModDrawerHost game={game} mods={mods} loaded={loaded} />
    </>
  );
}

/** The profile's icon on its page: a click (Enter, a controller's A) opens the icon and colour picker beside it. A pick
 *  shows at once and is saved when the picker closes, as one step Undo takes back. */
function HeroIcon({ game, p, chars }: { game: GameId; p: Profile; chars: ReturnType<typeof useCharacters> }) {
  const btn = useRef<HTMLButtonElement>(null);
  const [draft, setDraft] = useState<{ icon: string; color: string } | null>(null);
  const draftRef = useRef(draft);
  draftRef.current = draft;
  const save = useCallback(() => {
    const d = draftRef.current;
    draftRef.current = null;
    setDraft(null);
    if (!d || (d.icon === (p.icon ?? "") && d.color === (p.color ?? ""))) return;
    void patchProfile(game, p, { icon: d.icon, color: d.color }, t("Changed the icon of {name}", { name: p.name }));
  }, [game, p]);
  // leaving the page with the picker open keeps what was picked
  const saveRef = useRef(save);
  saveRef.current = save;
  useEffect(() => () => saveRef.current(), []);
  const look = draft ?? { icon: p.icon ?? "", color: p.color ?? "" };
  return (
    <>
      <button ref={btn} type="button" className={`profile-hero-pic${draft ? " on" : ""}`} aria-haspopup="dialog" aria-expanded={!!draft}
        onClick={() => (draft ? save() : setDraft({ icon: p.icon ?? "", color: p.color ?? "" }))} title={t("Change the icon and colour")}>
        <ProfileIcon profile={{ icon: look.icon, name: p.name, color: look.color }} chars={chars} size={88} />
        <span className="pe-icon-edit" aria-hidden="true"><Icon name="edit" /></span>
      </button>
      {draft && (
        <Popover anchor={btn.current} onClose={save} width="25rem" label={t("Icon and colour")} align="start">
          <IconPicker game={game} icon={draft.icon} color={draft.color} name={p.name} chars={chars}
            onIcon={(icon) => setDraft((d) => (d ? { ...d, icon } : d))} onColor={(color) => setDraft((d) => (d ? { ...d, color } : d))} />
        </Popover>
      )}
    </>
  );
}

/** "Before you added Ellen Joe and 2 others": what changed after a version. */
function versionWhat(v: ProfileVersion): string {
  if (v.why === "capture") return t("Before you saved the mods on now into it");
  if (v.why === "restore") return t("Before you restored an earlier version");
  const few = (names: string[]) => (names.length === 1 ? names[0]! : names.length === 2 ? t("{a} and {b}", { a: names[0]!, b: names[1]! })
    : tn(names.length - 1, "{name} and {n} other", "{name} and {n} others", { name: names[0]! }));
  if (v.added.length && v.removed.length) return t("Before you added {added} and took out {removed}", { added: few(v.added), removed: few(v.removed) });
  if (v.added.length) return t("Before you added {mods}", { mods: few(v.added) });
  if (v.removed.length) return t("Before you took out {mods}", { mods: few(v.removed) });
  return t("Before mod options changed");
}

/** A profile's earlier versions, newest first: what changed after each, its mod count and when. Restore puts one back
 *  (with Undo in the toast). */
function VersionsDialog({ game, p, onClose }: { game: GameId; p: Profile; onClose: () => void }) {
  const [list, setList] = useState<ProfileVersion[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [going, setGoing] = useState<number | null>(null);
  const stamp = `${p.updatedAt}:${p.modCount}`;
  useEffect(() => {
    let live = true;
    profiles.versions(p.id).then((l) => { if (live) { setList(l); setError(null); } })
      .catch((e) => { if (live) { setList([]); setError(errorText(e)); } });
    return () => { live = false; };
  }, [p.id, stamp]);
  const restore = async (v: ProfileVersion) => {
    if (going !== null) return;
    setGoing(v.id);
    const ok = await restoreVersion(game, p, v);
    setGoing(null);
    if (ok) onClose();
  };
  return (
    <Dialog title={t("Earlier versions of {name}", { name: p.name })} icon="history" className="profile-versions" onClose={onClose}
      footer={<Button variant="ghost" onClick={onClose}>{t("Close")}</Button>}>
      {list === null ? <Waiting what={t("Reading earlier versions of {name}", { name: p.name })} />
        : error ? <Empty icon="warn" title={t("Couldn't read the earlier versions")}>{error}</Empty>
        : !list.length ? (
          <Empty icon="history" title={t("No earlier versions yet")}>
            {t("Each time the mods in it change, the version from before is kept here. The last 20 stay.")}
          </Empty>
        ) : (
          <>
            <p className="hint">{t("The mods {name} had before each change, newest first. Restoring one keeps what it has now as another version.", { name: p.name })}</p>
            <ol className="pv-list">
              {list.map((v) => (
                <li key={v.id} className="pv-row">
                  <span className="pv-t">
                    <span className="pv-what">{versionWhat(v)}</span>
                    <span className="hint" title={new Date(v.at * 1000).toLocaleString()}>
                      {tn(v.mods, "{n} mod, {when}", "{n} mods, {when}", { when: timeAgo(v.at) })}
                    </span>
                  </span>
                  <Button size="sm" icon="history" busy={going === v.id} disabled={going !== null && going !== v.id} onClick={() => void restore(v)}
                    title={p.active ? tn(v.mods, "Puts {name} back to these {n} mod. It's on now, so mods turn on and off", "Puts {name} back to these {n} mods. It's on now, so mods turn on and off", { name: p.name })
                      : tn(v.mods, "Puts {name} back to these {n} mod", "Puts {name} back to these {n} mods", { name: p.name })}>
                    {t("Restore")}
                  </Button>
                </li>
              ))}
            </ol>
          </>
        )}
    </Dialog>
  );
}

