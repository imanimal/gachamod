// One profile's page: its mods as cards, where each card's switch puts the mod in the profile or takes it out (a
// profile is an on/off list, so "in" is on in it). Two tabs: the mods in it, and the rest to add from. On the profile
// in use the switch turns the mod on or off (the same thing); on another profile only its list changes and no files
// move until you switch to it, and the bar says what that switch will turn on and off. A mod added or taken out stays
// on screen until you leave the tab, so a slip is one click to put back. A search also counts matches in the other
// tab. The name renames on a click and the icon opens its picker. Many mods can be selected (Ctrl+click, Shift+click,
// Ctrl+A) and added, removed from the profile or moved to the trash at once, and earlier versions of the profile can
// be put back. Route: { view: "profiles", profile, tab?: "every" (Add mods), modId? }. Keys: arrows move, Enter opens the details, Space adds or takes out, Del takes out of the
// profile, Shift+Del moves to the trash, Ctrl+Space selects, Esc clears. Owner: HOME/PROFILES area.
import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { errorText, library, profiles, type GameId, type ModEntry, type Profile, type ProfileVersion } from "../../lib/api";
import { record } from "../../lib/history";
import { t, tn } from "../../lib/i18n";
import { placeFor } from "../../lib/places";
import { portraitNow, usePortraitBatch, usePortraitsVersion } from "../../lib/portraits";
import { jsonPref } from "../../lib/prefs";
import { useAdult } from "../../lib/adult";
import { pictureOf } from "../library/Preview";
import { useProgress } from "../../lib/progress";
import { closeRoute, keepOnPage, keptOnPage, patchRoute, useNav, useRoute } from "../../lib/store";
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
import { publish, stillHere, useMods } from "../library/data";
import { moveInGrid } from "../library/gridNav";
import { useModsDrag } from "../library/drops";
import { ModCard } from "../library/ModCard";
import { ModDrawerHost } from "../library/ModDrawer";
import { BATCH, useBatched } from "../library/useBatched";
import { useTrashDays } from "../settings/automatic";
import { exportProfile, patchProfile, renameProfile, restoreVersion, takeVersionsRequest, useVersionsRequest, type EditFocus } from "./actions";
import { profilesChanged, type useCharacters } from "./data";
import { IconPicker } from "./ProfileEditor";
import { ProfileIcon } from "./ProfileIcon";
import "../characters/characters.css";

/** One switched copy per mod object, so a card keeps the same mod between recomputes and its memo holds. */
const flipped = new WeakMap<ModEntry, ModEntry>();
function flippedOf(m: ModEntry): ModEntry {
  let f = flipped.get(m);
  if (!f) { f = { ...m, enabled: !m.enabled }; flipped.set(m, f); }
  return f;
}

type Sort = "character" | "name" | "newest";
/** How a profile's mods are sorted, the same for every profile. */
const sortPref = jsonPref<Sort>("profiles.modSort", "character");
const SORTS: Record<Sort, (a: ModEntry, b: ModEntry) => number> = {
  character: (a, b) => (a.character ?? "￿").localeCompare(b.character ?? "￿") || a.name.localeCompare(b.name),
  name: (a, b) => a.name.localeCompare(b.name),
  newest: (a, b) => b.installedAt - a.installedAt || a.name.localeCompare(b.name),
};
const sortLabel = (s: Sort) => (s === "name" ? t("Name") : s === "newest" ? t("Newest first") : t("Character"));

/** Put mods in another profile (not the one in use) and take others out, as one step. Only its list changes, unless
 *  an Undo or Redo comes once that profile is in use (its hotkey): the mods turn on or off then, and the screens show it. */
async function setMembers(game: GameId, id: number, ins: ModEntry[], outs: ModEntry[]) {
  const here = new Set((await stillHere(game, [...outs, ...ins])).map((m) => m.id));
  const put = async (mods: ModEntry[], want: boolean) => {
    const ids = mods.filter((m) => here.has(m.id)).map((m) => m.id);
    if (!ids.length) return;
    const { change } = await profiles.setMods(id, ids, want);
    if (change.changed.length) publish(game, change);
  };
  await put(outs, false);
  await put(ins, true);
  profilesChanged(game);
}

export function ProfilePage({ game, p, chars, busy, onSwitch, onEdit, renaming, onRenaming }: {
  game: GameId; p: Profile; chars: ReturnType<typeof useCharacters>; busy: boolean;
  onSwitch: () => void; onEdit: (focus?: EditFocus) => void;
  /** The heading is a name field (a menu's Rename); `onRenaming` hears when it opens or closes. */
  renaming?: boolean; onRenaming?: (on: boolean) => void;
}) {
  const route = useRoute();
  const tab = route.tab === "every" ? "every" : "in";
  const { mods, loaded, error: modsError, scanning, rescan } = useMods(game, { showsErrors: true });
  const scanFill = useProgress(scanning && "library_scan");
  const switchFill = useProgress(busy && "profile_activate");
  const adult = useAdult();
  const trashDays = useTrashDays();
  const sort = sortPref.use();
  usePortraitsVersion();
  // the search goes with this step of the history, so Back from a mod finds it
  const [query, setQuery] = useState(() => keptOnPage<string>("profile.search") ?? "");
  const { n: step } = useNav();
  useEffect(() => { keepOnPage("profile.search", query); }, [step, query]);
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
  // a list that couldn't be read is said in place of the mods, never shown as an empty profile
  const [membersError, setMembersError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => { setMembersState(null); setMembersError(null); }, [p.id]);
  useEffect(() => {
    if (p.active) return;
    let live = true;
    profiles.members(p.id).then((ids) => { if (live) { setMembersState(new Set(ids)); setMembersError(null); } })
      .catch((e) => { if (live) { setMembersState(null); setMembersError(errorText(e)); } });
    return () => { live = false; };
  }, [p.id, p.active, stamp, attempt]);

  // a library stays on for the mods that need it, whatever this profile's list says: say so, or it looks like a mistake
  const [stays, setStays] = useState<Array<{ modId: string; name: string; usedBy: number }>>([]);
  useEffect(() => {
    let live = true;
    profiles.staysOn(p.id).then((l) => { if (live) setStays(l); }).catch(() => { if (live) setStays([]); });
    return () => { live = false; };
  }, [p.id, stamp]);

  // "Restore an earlier version" from a menu anywhere opens here
  const asked = useVersionsRequest();
  useEffect(() => { if (asked === p.id) { takeVersionsRequest(); setVersionsOpen(true); } }, [asked, p.id]);

  const inIds = useMemo(() => (p.active ? new Set(mods.filter((m) => m.enabled).map((m) => m.id)) : members), [p.active, mods, members]);
  // the game's mods couldn't be read (with no list from before, or the Mods folder is missing): said in place of
  // them, with no counts
  const unread = !!modsError && (!mods.length || modsError.kind === "not_set_up");
  const failedText = unread ? modsError.text : membersError;
  const failPlace = placeFor(failedText);
  const ready = loaded && !!inIds && !failedText;
  const isIn = useCallback((m: ModEntry) => !!inIds?.has(m.id), [inIds]);
  const real = useCallback((m: ModEntry) => mods.find((x) => x.id === m.id) ?? m, [mods]);

  // every installed mod is in one tab or the other; the cards of mods for adults blur or have no picture, as the setting says
  const visible = mods;
  const inCount = useMemo(() => visible.filter(isIn).length, [visible, isIn]);
  // the cards follow the search a moment behind the typing, so the field stays quick on a long list
  const dQuery = useDeferredValue(query);
  const hits = useCallback((m: ModEntry) => {
    const q = dQuery.trim().toLowerCase();
    return !q || m.name.toLowerCase().includes(q) || !!m.character?.toLowerCase().includes(q) || m.tags.some((tag) => tag.toLowerCase().includes(q));
  }, [dQuery]);
  // In this profile: the mods in it. Add mods: the rest. Either keeps what changed during this visit to the tab
  const here = useCallback((m: ModEntry) => (tab === "every" ? !isIn(m) : isIn(m)) || kept.has(m.id), [tab, isIn, kept]);
  const shown = useMemo(() => {
    const list = visible.filter((m) => here(m) && hits(m));
    // the card's switch shows whether it's in this profile
    return list.sort(SORTS[sort] ?? SORTS.character).map((m) => (m.enabled === isIn(m) ? m : flippedOf(m)));
  }, [visible, here, hits, isIn, sort]);
  // a search's matches in the other tab, to point at them
  const elsewhere = useMemo(() => (dQuery.trim() && inIds ? visible.filter((m) => !here(m) && hits(m)).length : 0), [dQuery, inIds, visible, here, hits]);
  // what switching to another profile will do: mods in it that are off now turn on, the others that are on turn off
  const toOn = useMemo(() => (p.active || !inIds ? 0 : visible.filter((m) => inIds.has(m.id) && !m.enabled).length), [p.active, inIds, visible]);
  const toOff = useMemo(() => (p.active || !inIds ? 0 : visible.filter((m) => !inIds.has(m.id) && m.enabled).length), [p.active, inIds, visible]);
  const shownRef = useRef(shown);
  shownRef.current = shown;
  // cards are drawn in batches: the first ones at once, more as the end comes near
  const { limit, more, sentinel, reveal } = useBatched(shown.length, `${p.id}:${tab}:${dQuery}`);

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
  // a card (or the selection it is in) drags onto a profile in the sidebar, a character or the trash (library/drops.ts)
  const drag = useModsDrag(game, shownRef, pickedRef);
  const dragRef = drag.ref;
  const setGrid = useCallback((el: HTMLDivElement | null) => { gridRef.current = el; dragRef(el); }, [dragRef]);
  const selectAll = useCallback(() => setSelected(new Set(shownRef.current.map((m) => m.id))), []);
  useSelectAllKey(boxRef, ready && shown.length ? selectAll : null);

  usePortraitBatch(game, useMemo(() => [...new Set(shown.filter((m) => m.character && !pictureOf(m, adult).src).map((m) => m.character!))], [shown, adult]));

  // ── changes, each with Undo ──

  /** `keep` (Shift): the character's other mods stay in without asking. `loud`: a toast with Undo even when the
   *  cards show the change (several at once). */
  const setIn = useCallback(async (list: ModEntry[], on: boolean, keep = false, loud = false) => {
    const ids = list.filter((m) => isIn(m) !== on).map((m) => m.id);
    if (!ids.length) return;
    setKept((k) => new Set([...k, ...ids]));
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
      const [came, went] = [ins, outs].map((ids) => mods.filter((m) => ids.includes(m.id))) as [ModEntry[], ModEntry[]];
      await setMembers(game, p.id, came, went);
      record({ label, brief, undo: () => setMembers(game, p.id, went, came), redo: () => setMembers(game, p.id, came, went) }, !brief);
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
    reveal(hi);
    return true;
  };
  /** The mods an action on `m` covers: the selection when `m` is part of one, else `m`. */
  const targetOf = (m: ModEntry) => (selected.has(m.id) && picked.length > 1 ? picked : [m]);

  const trashItem = (list: ModEntry[], keys?: string): MenuEntry => ({
    label: trashDays > 0 ? t("Move to trash") : t("Delete"), icon: "trash", danger: true, keys,
    title: trashDays > 0
      ? tn(trashDays, "Removes it from every profile. The files stay on your PC for {n} day, and Undo or Mods, Trash puts it back", "Removes it from every profile. The files stay on your PC for {n} days, and Undo or Mods, Trash puts it back")
      : t("Deletes the files and takes it out of every profile. Undo or Mods, Trash can download a GameBanana mod again"),
    onClick: () => void trash(list),
  });

  const itemsFor = useCallback((m: ModEntry): MenuEntry[] => {
    const sel = pickedRef.current;
    const inSel = sel.length > 1 && sel.some((x) => x.id === m.id);
    const list = inSel ? sel : [m];
    const ins = list.filter(isIn), outs = list.filter((x) => !isIn(x));
    const every = shownRef.current;
    const selecting: MenuEntry[] = [
      { label: selected.has(m.id) ? t("Unselect") : t("Select"), icon: "select", more: !selected.has(m.id), keys: "Ctrl+Space", onClick: () => flip(m.id) },
      every.length > 1 && sel.length < every.length && { label: t("Select all shown"), icon: "select", more: true, keys: "Ctrl+A", onClick: selectAll },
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
  // through refs, so a members re-read after a click doesn't hand every card new callbacks and redraw it
  const setInRef = useRef(setIn);
  setInRef.current = setIn;
  const itemsForRef = useRef(itemsFor);
  itemsForRef.current = itemsFor;
  const onToggle = useCallback((m: ModEntry, on: boolean, keep: boolean) => void setInRef.current([m], on, keep), []);
  const onMenu = useCallback((m: ModEntry, el: HTMLElement) => openMenu(el, itemsForRef.current(m)), []);
  const onUpdate = useCallback((m: ModEntry) => void getUpdate(game, m), [game]);

  /** Right, Down and End past the cards drawn so far: draw up to the card, then focus it (Shift selects to it). */
  const moveBeyond = (e: KeyboardEvent<HTMLDivElement>) => {
    const hit = (e.target as HTMLElement).closest<HTMLElement>(".mod-card-hit");
    const grid = gridRef.current;
    if (!more || !hit || !grid || e.altKey || e.ctrlKey || e.metaKey) return false;
    const idx = Number(hit.dataset.idx ?? -1);
    if (idx < 0) return false;
    let to = -1;
    if (e.key === "End") to = shown.length - 1;
    else if (e.key === "ArrowRight") to = idx + 1;
    else if (e.key === "ArrowDown") {
      // cards per row, along the first row
      const items = grid.querySelectorAll<HTMLElement>(".mod-card-hit");
      const top = items[0]?.getBoundingClientRect().top ?? 0;
      let cols = 0;
      for (const x of items) { if (Math.abs(x.getBoundingClientRect().top - top) >= 2) break; cols++; }
      to = Math.min(shown.length - 1, idx + Math.max(1, cols));
    }
    if (to < limit) return false;
    e.preventDefault();
    reveal(to, BATCH / 2);
    requestAnimationFrame(() => gridRef.current?.querySelector<HTMLElement>(`.mod-card-hit[data-idx="${to}"]`)?.focus());
    const target = shown[to], from = shown[idx];
    if (e.shiftKey && target) { if (!anchor.current && from) anchor.current = from.id; selectRange(target.id, false); }
    return true;
  };

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (moveBeyond(e)) return;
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
    const io = new IntersectionObserver(([e]) => setBarSeen(!!e?.isIntersecting));
    io.observe(el);
    return () => io.disconnect();
  }, [hasRow]);

  const tipFor = (m: ModEntry) => (m.enabled ? t("{mod}. Enter opens the details, Space or Del takes it out of {profile}", { mod: m.name, profile: p.name })
    : t("{mod}. Enter opens the details, Space adds it to {profile}", { mod: m.name, profile: p.name }));
  const portraitOf = (m: ModEntry) => (!m.character || pictureOf(m, adult).src ? null : portraitNow(game, m.character, null));
  const total = visible.length;

  const pickedIn = picked.filter(isIn), pickedOut = picked.filter((m) => !isIn(m));
  const tabTotal = tab === "every" ? total - inCount : inCount;
  const toOther = () => patchRoute({ tab: tab === "every" ? undefined : "every", modId: undefined });
  const otherTab = (
    <button type="button" className="link-btn" onClick={toOther}
      title={tab === "every" ? t("Show the mods in {name} that match", { name: p.name }) : t("Show the mods to add that match")}>
      {tab === "every" ? tn(elsewhere, "{n} more in this profile", "{n} more in this profile") : tn(elsewhere, "{n} more in Add mods", "{n} more in Add mods")}
    </button>
  );
  const changes = [toOn > 0 && tn(toOn, "{n} mod turns on", "{n} mods turn on"), toOff > 0 && tn(toOff, "{n} mod turns off", "{n} mods turn off")].filter((x): x is string => !!x);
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
        title={trashDays > 0 ? t("Moves them to the trash, out of every profile. Undo puts them back (Shift+Del)") : t("Deletes their files and takes them out of every profile (Shift+Del)")}>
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
      {picked.length > 0 && actions}
      <span className="hint mod-listbar-n">
        {shown.length < tabTotal ? t("{n} of {total} mods", { n: shown.length, total: tabTotal }) : tn(shown.length, "{n} mod", "{n} mods")}
        {elsewhere > 0 && <>{" "}{otherTab}</>}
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
            {p.updatedAt ? tn(ready ? inCount : p.modCount, "{n} mod, changed {when}", "{n} mods, changed {when}", { when: timeAgo(p.updatedAt) }) : tn(ready ? inCount : p.modCount, "{n} mod", "{n} mods")}
            {p.description ? `. ${p.description}` : ""}
          </span>
          <div className="char-hero-a">
            <Tabs value={tab} onChange={(v) => patchRoute({ tab: v === "every" ? "every" : undefined, modId: undefined })}
              tabs={[{ value: "in", label: t("In this profile"), icon: "profiles", count: ready ? inCount : undefined, title: t("The mods on in {name}", { name: p.name }) },
                { value: "every", label: t("Add mods"), icon: "plus", count: ready ? total - inCount : undefined, title: t("The mods not in {name}, to add", { name: p.name }) }]} />
          </div>
        </div>
        <div className="char-hero-nav">
          {p.active
            ? <Badge tone="accent" icon="check" title={t("The profile in use. Turning mods on or off anywhere saves here")}>{t("On now")}</Badge>
            : <Button variant="primary" icon="swap" busy={busy} progress={switchFill} onClick={onSwitch} title={t("Turns mods on and off to match {name}", { name: p.name })}>{t("Switch to it")}</Button>}
          <IconButton icon="share" label={t("Share")} title={t("A small file with links to the mods and your settings, to send to a friend or another PC")} onClick={() => exportProfile(game, p)} />
          <IconButton icon="history" label={t("Restore an earlier version")} title={t("Restore an earlier version: the mods {name} had before a change", { name: p.name })}
            onClick={() => setVersionsOpen(true)} />
          <IconButton icon="edit" label={t("Edit")} title={t("Edit the name, icon, colour, banner, and hotkey")} onClick={() => onEdit()} />
          <IconButton icon="more" label={t("More")} title={t("More (right-click the header works too)")} onClick={(e) => openMenu(e.currentTarget, withoutKeys(menuFor("profile", { game, id: p.id })))} />
        </div>
      </header>

      <div className="profile-page-bar">
        <SearchField value={query} onChange={setQuery} placeholder={tab === "every" ? t("Search mods to add") : t("Search {name}", { name: p.name })} />
        <Button size="sm" variant="ghost" icon="sort" iconRight="down" title={t("Sort the mods")}
          onClick={(e) => openMenu(e.currentTarget, (["character", "name", "newest"] as Sort[]).map((s) => ({ label: sortLabel(s), checked: sort === s, onClick: () => void sortPref.set(s) })))}>
          {sortLabel(sort)}
        </Button>
        <span className="hint">
          {p.active || !ready ? null
            : !changes.length ? t("Changes here wait until you switch to {name}.", { name: p.name })
            : t("Changes here wait until you switch to {name}. Then {changes}.", { name: p.name,
                changes: changes.length === 2 ? t("{a} and {b}", { a: changes[0]!, b: changes[1]! }) : changes[0]! })}
        </span>
        {stays.map((s) => (
          <span key={s.modId} className="hint" title={t("Those mods switch while you play, so they stay loaded in every profile. Turn {name} off here to leave it out of {profile}", { name: s.name, profile: p.name })}>
            {tn(s.usedBy, "{name} stays on: {n} mod needs it.", "{name} stays on: {n} mods need it.", { name: s.name })}
          </span>
        ))}
      </div>

      <div ref={boxRef} className="mod-grid-wrap">
        {failedText ? (
          <Empty icon="warn" title={unread ? t("Couldn't read your mods") : t("Couldn't read the mods in {name}", { name: p.name })}
            actions={<>
              {unread
                ? <Button icon="refresh" busy={scanning} progress={scanFill} onClick={() => void rescan(true)} title={t("Reads the Mods folder again")}>{t("Try again")}</Button>
                : <Button icon="refresh" onClick={() => { setMembersError(null); setAttempt((a) => a + 1); }}>{t("Try again")}</Button>}
              {failPlace && <Button onClick={failPlace.run}>{failPlace.label}</Button>}
            </>}>
            {failedText}
          </Empty>
        ) : !ready ? (
          <Waiting what={t("Reading the mods in {name}", { name: p.name })}>
            <div className="mod-grid is-loading" aria-busy="true">{Array.from({ length: 8 }, (_, i) => <Skeleton key={i} className="mod-card-skel" />)}</div>
          </Waiting>
        ) : !shown.length ? (
          dQuery.trim() ? <Empty icon="search" title={t("Nothing matches")} actions={elsewhere > 0 ? otherTab : undefined} />
          : tab === "every" ? (total
            ? <Empty icon="check" title={t("Every mod is in {name}", { name: p.name })} />
            : <Empty icon="mods" title={t("No mods installed yet")} />)
          : <Empty icon="profiles" title={t("Nothing in {name} yet", { name: p.name })}
              actions={<Button variant="primary" icon="plus" onClick={() => patchRoute({ tab: "every" })}>{t("Add mods")}</Button>} />
        ) : (
          <>
            {row}
            <div ref={setGrid} className="mod-grid cards" onKeyDown={onKey} onContextMenu={onContextMenu} onPointerDownCapture={drag.onPointerDownCapture}
              onKeyUp={(e) => { if (e.key === " " && (e.target as HTMLElement).closest(".mod-card-hit")) e.preventDefault(); }}>
              {(more ? shown.slice(0, limit) : shown).map((m, i) => (
                <ModCard key={m.id} game={game} mod={m} index={i} row={false} selected={selected.has(m.id)} adult={adult} showCharacter
                  portrait={portraitOf(m)} tip={tipFor(m)} onOpen={onOpen} onToggle={onToggle} onMenu={onMenu} onUpdate={onUpdate} />
              ))}
            </div>
            {more && <div ref={sentinel} className="mod-grid-more" style={{ height: 1 }} aria-hidden="true" />}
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
  const goingFill = useProgress(going !== null && "profile_restore_version");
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
            <ol className="pv-list">
              {list.map((v) => (
                <li key={v.id} className="pv-row">
                  <span className="pv-t">
                    <span className="pv-what">{versionWhat(v)}</span>
                    <span className="hint" title={new Date(v.at * 1000).toLocaleString()}>
                      {tn(v.mods, "{n} mod, {when}", "{n} mods, {when}", { when: timeAgo(v.at) })}
                    </span>
                  </span>
                  <Button size="sm" icon="history" busy={going === v.id} progress={goingFill} disabled={going !== null && going !== v.id} onClick={() => void restore(v)}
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

