// Profiles: saved loadouts for the current game (which mods are on and their options). A card is a mural of the
// profile's mods; clicking it opens the profile's page (its mods, to add or take out), and its Switch button switches.
// Make one from the mods on now or empty, duplicate, rename (F2), edit, set a
// hotkey, delete (Del) with Undo, drag a card (or Alt+Up and Alt+Down) to put it in another place. Ctrl+click,
// Shift+click, Ctrl+Space and Ctrl+A select cards to hide or delete several at once (Esc clears). Right-click shows the
// same menu as everywhere else, plus selecting and Move up and Move down. Mods (or files from Explorer, or a Browse mod)
// dropped on a card go into that profile (library/drops.ts). Hidden profiles are listed here, dimmed and marked. Under
// the cards, Recently deleted restores a profile for 30 days. Owner: HOME/PROFILES area.
import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type MouseEvent } from "react";
import type { DeletedProfile, GameId, Profile } from "../../lib/api";
import { go, useGame, useRoute } from "../../lib/store";
import { useHistory } from "../../lib/history";
import { english, t, tn } from "../../lib/i18n";
import { Badge, Button, Empty, IconButton, PageHeader, Panel, Skeleton, timeAgo, Waiting } from "../../ui/kit";
import { useProgress } from "../../lib/progress";
import { jumpToElement } from "../../lib/smoothScroll";
import { menuFor, menuHandler, openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { moveMenu, useDragSort, type DragSort } from "../../ui/dragSort";
import { moveInGrid } from "../library/gridNav";
import { useProfileDrop } from "../library/drops";
import { Preview } from "../library/Preview";
import { deleteProfile, deleteProfiles, renameProfile, restoreDeleted, setHidden, startNewProfile, switchTo, takeDeletedRequest, takeEditRequest, useDeletedRequest, useEditRequest, profileTip, type EditFocus } from "./actions";
import { openHotkeySettings, useCharacters, useDeletedProfiles, useHotkeysOn, useProfileOrder, useProfiles, useSwitching } from "./data";
import { askHotkey } from "./HotkeyAsk";
import { ProfileEditor } from "./ProfileEditor";
import { ProfileIcon } from "./ProfileIcon";
import { ProfilePage } from "./ProfilePage";
import { ProfileThumb, useProfileBanner } from "./ProfileThumb";
import { NameField } from "../../ui/Rename";
import { useSelectAllKey } from "../../ui/selectAll";
import { toast } from "../../ui/toast";
import { pasteShareCode } from "../modtools/shareCode";
import "./menus";
import "../library/library.css";
import "./profiles.css";

// names of the profiles shown this session, so a deleted one's page can find its delete in the history
const seenNames = new Map<number, string>();

export function Profiles() {
  const game = useGame()!;
  const gid = game.id;
  const { list: loaded, reload, error } = useProfiles(gid);
  const { list, move } = useProfileOrder(gid, loaded);
  const chars = useCharacters(gid);
  const history = useHistory();
  useEffect(() => { list?.forEach((p) => seenNames.set(p.id, p.name)); }, [list]);
  const [editing, setEditing] = useState<{ p: Profile; focus?: "name" | "hotkey" | "icon" | "banner" } | null>(null);
  const [renaming, setRenaming] = useState<number | null>(null);
  // the heading of the profile's page is a field (Rename from a menu, F2 or the search)
  const [titleEdit, setTitleEdit] = useState(false);
  const sort = useDragSort<number>((list ?? []).map((p) => p.id), move, list === null || renaming !== null);
  const gridRef = sort.ref;
  const request = useEditRequest();
  const route = useRoute();
  useEffect(() => { setTitleEdit(false); }, [route.profile]);
  const page = route.profile !== undefined && list ? list.find((p) => p.id === route.profile) ?? null : undefined;

  // a menu elsewhere asked to edit or rename one
  useEffect(() => {
    if (!request || !list) return;
    // a profile just made (Duplicate) shows up when the list reloads
    const p = list.find((x) => x.id === request.id);
    if (!p) return;
    takeEditRequest();
    open(p, request.focus);
  }, [request, list]); // eslint-disable-line react-hooks/exhaustive-deps

  // after Del: focus the next card (or the last one) when the list without the deleted one arrives
  const refocus = useRef<{ at: number; from: number } | null>(null);
  useEffect(() => {
    const r = refocus.current;
    if (!r || !list || list.some((x) => x.id === r.from)) return;
    refocus.current = null;
    const cards = gridRef.current?.querySelectorAll<HTMLElement>(".profile-card-main");
    if (cards?.length) cards[Math.min(r.at, cards.length - 1)]!.focus();
  }, [list]);

  // a card being renamed is only on the grid: leaving it ends the rename
  useEffect(() => { if (route.profile !== undefined) setRenaming(null); }, [route.profile]);

  // cards selected to delete several at once; only cards still in the list stay selected, and leaving the grid clears it
  const [picked, setPicked] = useState<Set<number>>(new Set());
  useEffect(() => { if (route.profile !== undefined) setPicked(new Set()); }, [route.profile]);
  const pickFrom = useRef<number | null>(null);
  useEffect(() => {
    setPicked((s) => {
      if (!s.size || !list) return s;
      const next = new Set([...s].filter((id) => list.some((p) => p.id === id)));
      return next.size === s.size ? s : next;
    });
  }, [list]);
  const pickAll = () => setPicked(new Set((list ?? []).map((p) => p.id)));
  useSelectAllKey(gridRef, route.profile === undefined && (list?.length ?? 0) > 1 ? pickAll : null);
  const flipPick = (id: number) => {
    setPicked((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
    pickFrom.current = id;
  };
  const pickRange = (to: number) => {
    const ids = (list ?? []).map((p) => p.id);
    const a = pickFrom.current === null ? -1 : ids.indexOf(pickFrom.current), b = ids.indexOf(to);
    if (a < 0 || b < 0) return false;
    const [lo, hi] = a < b ? [a, b] : [b, a];
    setPicked((s) => new Set([...s, ...ids.slice(lo, hi + 1)]));
    return true;
  };
  const chosen = (list ?? []).filter((p) => picked.has(p.id));
  const keepsOne = chosen.length < (list?.length ?? 0);
  const deleteChosen = () => {
    if (!keepsOne) { toast(t("One profile has to stay. Leave one out of the selection"), true); return; }
    void deleteProfiles(gid, chosen, list).then((gone) => { if (gone) setPicked(new Set()); });
  };
  const canHide = chosen.filter((p) => !p.hidden && !p.active);
  const hideChosen = () => void setHidden(gid, canHide, true).then(() => setPicked(new Set()));
  // Esc clears the selection from anywhere on the page (not while typing or with a window open)
  useEffect(() => {
    if (!picked.size) return;
    const h = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector(".overlay, .ctx, .popover")) return;
      const el = e.target as HTMLElement | null;
      if (el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable)) return;
      e.preventDefault();
      setPicked(new Set());
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [picked]);

  const open = (p: Profile, focus: EditFocus = "all") => {
    // on the grid the card's name turns into a field; on its page the heading does (the editor when it isn't there)
    if (focus === "rename" && route.profile === undefined) { setRenaming(p.id); return; }
    if (focus === "rename" && route.profile === p.id) { setTitleEdit(true); return; }
    setEditing({ p, focus: focus === "all" ? undefined : focus === "rename" ? "name" : focus });
  };

  // a switch from anywhere (menu, search, sidebar) shows on its card
  const busy = useSwitching(gid)?.id ?? null;
  const filled = useProgress(busy !== null && "profile_activate");
  const pick = (p: Profile) => void switchTo(gid, p, list);

  const editor = editing && <ProfileEditor game={gid} profile={editing.p} chars={chars} focus={editing.focus} onClose={() => setEditing(null)} />;

  if (route.profile !== undefined) {
    // Undo is only offered when this session deleted it and that delete is still undoable
    const gone = seenNames.get(route.profile);
    const undoable = gone !== undefined && history.entries.some((e) => e.state === "done"
      && (english(e.label) === `Deleted ${gone}` || english(e.label).startsWith(`Deleted ${gone}. `)));
    return (
      <div className="page profiles">
        {page === undefined ? <Waiting what={t("Reading your profiles")}><Skeleton className="char-hero-skel" /></Waiting>
          : error && !list?.length ? (
            <Empty icon="profiles" title={t("Couldn't read your profiles")} actions={<Button variant="primary" icon="refresh" onClick={reload}>{t("Try again")}</Button>}>
              {error}
            </Empty>
          ) : page === null ? (
            <Empty icon="profiles" title={t("That profile is gone")} actions={<Button variant="primary" onClick={() => go("profiles")}>{t("All profiles")}</Button>}>
              {undoable ? t("This profile was deleted. Undo (Ctrl+Z) brings it back.") : t("This profile was deleted.")}
            </Empty>
          ) : <ProfilePage key={page.id} game={gid} p={page} chars={chars} busy={busy === page.id} onSwitch={() => pick(page)} onEdit={(f) => open(page, f)}
            renaming={titleEdit} onRenaming={setTitleEdit} />}
        {editor}
      </div>
    );
  }

  const onCardKey = (e: KeyboardEvent, p: Profile) => {
    if (moveInGrid(e, gridRef.current, ".profile-card-main")) return;
    if (e.key === "F2") { e.preventDefault(); setRenaming(p.id); }
    else if (e.key === " " && (e.ctrlKey || e.metaKey)) { e.preventDefault(); flipPick(p.id); }
    else if (e.key === "Delete" && picked.has(p.id) && picked.size > 1) { e.preventDefault(); deleteChosen(); }
    else if (e.key === "Delete") {
      e.preventDefault();
      // focus goes to the card that takes its place once the list reloads
      const at = list?.findIndex((x) => x.id === p.id) ?? -1;
      refocus.current = at >= 0 ? { at, from: p.id } : null;
      void deleteProfile(gid, p, list).then((gone) => { if (!gone) refocus.current = null; });
    }
  };

  return (
    <div className="page profiles">
      <PageHeader title={t("Profiles")} icon="profiles" sub={profileTip()}
        actions={<>
          <Button icon="paste" onClick={() => void pasteShareCode()} title={t("Add the mods and profiles from a share code you copied")}>{t("Paste share code")}</Button>
          <Button icon="plus" onClick={() => startNewProfile(gid, "empty")} title={t("A profile with every mod off, for playing without mods")}>{t("Empty profile")}</Button>
          <Button variant="primary" icon="plus" onClick={() => startNewProfile(gid)} title={t("Saves the mods on now as a new profile")}>{t("New profile")}</Button>
        </>} />

      {list === null ? (
        <Waiting what={t("Reading your profiles")}>
          <div className="profile-grid">{Array.from({ length: 3 }, (_, i) => <Skeleton key={i} className="profile-card-skel" />)}</div>
        </Waiting>
      ) : error && !list.length ? (
        <Empty icon="profiles" title={t("Couldn't read your profiles")} actions={<Button variant="primary" icon="refresh" onClick={reload}>{t("Try again")}</Button>}>
          {error}
        </Empty>
      ) : !list.length ? (
        <Empty icon="profiles" title={t("No profiles yet")} actions={<Button variant="primary" icon="plus" onClick={() => startNewProfile(gid)}>{t("New profile")}</Button>}>
          {t("A profile keeps a set of mods to switch to in one click, like \"Story mode\" with no mods at all.")}
        </Empty>
      ) : (
        <div ref={gridRef} className="profile-grid">
          {list.map((p) => (
            <ProfileCard key={p.id} game={gid} p={p} chars={chars} busy={busy === p.id} filled={busy === p.id ? filled : null} renaming={renaming === p.id} sort={list.length > 1 ? sort : null}
              selected={picked.has(p.id)}
              selecting={list.length > 1 ? [
                { label: picked.has(p.id) ? t("Unselect") : t("Select"), icon: "select", keys: "Ctrl+Space", onClick: () => flipPick(p.id) },
                picked.size < list.length && { label: t("Select all"), icon: "select", keys: "Ctrl+A", onClick: pickAll },
                picked.size > 0 && { label: t("Clear the selection"), icon: "x", keys: "Esc", onClick: () => setPicked(new Set()) },
                picked.has(p.id) && picked.size > 1 && canHide.length > 0 && { label: tn(canHide.length, "Hide {n} selected profile", "Hide {n} selected profiles"), icon: "hide", onClick: hideChosen },
                picked.has(p.id) && picked.size > 1 && { label: tn(picked.size, "Delete {n} selected profile", "Delete {n} selected profiles"), icon: "trash", danger: true,
                  disabled: !keepsOne, title: keepsOne ? t("Your mods stay installed. Undo brings them back") : t("One profile has to stay"), onClick: deleteChosen },
              ] : []}
              onPick={() => pick(p)} onKey={(e) => onCardKey(e, p)}
              onOpen={(e) => {
                if (e.ctrlKey || e.metaKey) { flipPick(p.id); return; }
                if (e.shiftKey && pickRange(p.id)) return;
                pickFrom.current = p.id;
                go({ view: "profiles", profile: p.id });
              }}
              onRenamed={() => setRenaming(null)} onEdit={(f) => open(p, f)} />
          ))}
        </div>
      )}

      <RecentlyDeleted key={gid} game={gid} chars={chars} />

      {chosen.length > 0 && (
        <div className="floatbar" role="toolbar" aria-label={t("Selected profiles")}>
          <span className="floatbar-n">{t("{n} selected", { n: chosen.length })}</span>
          <Button size="sm" icon="hide" disabled={!canHide.length} onClick={hideChosen}
            title={canHide.length ? t("Takes them off the sidebar, Home, and the menu over the game. The Profiles page keeps them") : t("These are hidden already, or on now")}>
            {t("Hide")}
          </Button>
          <Button size="sm" variant="danger" icon="trash" disabled={!keepsOne} onClick={deleteChosen}
            title={keepsOne ? t("Deletes the selected profiles (Del). Your mods stay installed, and Undo brings them back") : t("One profile has to stay. Leave one out of the selection")}>
            {t("Delete")}
          </Button>
          <IconButton size="sm" icon="x" label={t("Clear the selection (Esc)")} onClick={() => setPicked(new Set())} />
        </div>
      )}

      {editor}
    </div>
  );
}

/** The profiles deleted in the last 30 days, each with Restore. Nothing at all without one. */
function RecentlyDeleted({ game, chars }: { game: GameId; chars: ReturnType<typeof useCharacters> }) {
  const list = useDeletedProfiles(game);
  const [busy, setBusy] = useState<number | null>(null);
  const asked = useDeletedRequest();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!asked || !list) return;
    takeDeletedRequest();
    if (box.current) jumpToElement(box.current, "center");
  }, [asked, list]);
  if (!list?.length) return null;
  const restore = (d: DeletedProfile) => { setBusy(d.id); void restoreDeleted(game, d).finally(() => setBusy(null)); };
  return (
    <div ref={box} className="profiles-deleted">
      <Panel title={t("Recently deleted")} icon="trash">
        <ul className="pv-list">
          {list.map((d) => (
            <li key={d.id} className="pv-row">
              <ProfileIcon profile={d.profile} chars={chars} size={32} />
              <span className="pv-t">
                <span className="pv-what">{d.profile.name}</span>
                <span className="hint" title={new Date(d.deletedAt * 1000).toLocaleString()}>
                  {tn(d.profile.modCount, "{n} mod, deleted {when}", "{n} mods, deleted {when}", { when: timeAgo(d.deletedAt) })}
                </span>
              </span>
              <span className="hint">{tn(d.daysLeft, "{n} day left", "{n} days left")}</span>
              <Button size="sm" icon="history" busy={busy === d.id} disabled={busy !== null && busy !== d.id} onClick={() => restore(d)}
                title={t("Puts {name} back with the same mods and options", { name: d.profile.name })}>{t("Restore")}</Button>
            </li>
          ))}
        </ul>
      </Panel>
    </div>
  );
}

function ProfileCard({ game, p, chars, busy, filled, renaming, sort, selected, selecting, onPick, onOpen, onKey, onRenamed, onEdit }: {
  game: GameId; p: Profile; chars: ReturnType<typeof useCharacters>; busy: boolean; renaming: boolean;
  /** How far its switch is (0..1), drawn on its Switch button. */
  filled: number | null;
  /** The grid's dragging, when there are cards to move between. */
  sort: DragSort<number, HTMLDivElement> | null;
  /** Picked to delete with others, and the menu entries that select. */
  selected: boolean; selecting: MenuEntry[];
  onPick: () => void; onOpen: (e: MouseEvent) => void; onKey: (e: KeyboardEvent) => void; onRenamed: () => void; onEdit: (focus?: EditFocus) => void;
}) {
  const keysOn = useHotkeysOn();
  const mainRef = useRef<HTMLButtonElement>(null);
  const banner = useProfileBanner(game, p.banner);
  const drop = useProfileDrop(game, p);
  const menu = (): MenuEntry[] => [...menuFor("profile", { game, id: p.id }), ...(selecting.length ? ["-" as const, ...selecting] : []),
    ...(sort ? ["-" as const, ...moveMenu(sort, p.id)] : [])];

  const finish = (name: string | null) => {
    if (name) void renameProfile(game, p, name);
    onRenamed();
    window.setTimeout(() => mainRef.current?.focus(), 0);
  };

  const body = (
    <>
      {p.banner && banner?.src !== null
        ? <Preview className="profile-card-banner" {...banner} src={banner?.src} icon="profiles" />
        : <ProfileThumb game={game} profileId={p.id} profile={p} size="card" className="profile-card-banner" />}
      <span className="profile-card-head">
        <ProfileIcon profile={p} chars={chars} size={44} />
        <span className="profile-card-t">
          {renaming
            ? <NameField value={p.name} label={t("Profile name")} maxLength={60} className="profile-rename" onDone={finish} />
            : <span className="profile-card-name" title={p.name}>{p.name}</span>}
          <span className="profile-card-sub">{p.updatedAt ? tn(p.modCount, "{n} mod on, changed {when}", "{n} mods on, changed {when}", { when: timeAgo(p.updatedAt) })
            : tn(p.modCount, "{n} mod on", "{n} mods on")}</span>
        </span>
        {p.active && <Badge tone="accent" icon="check" title={t("The profile in use. Turning mods on or off saves here")}>{t("On now")}</Badge>}
        {p.hidden && <Badge tone="muted" icon="hide" title={p.active ? t("Hidden again once you switch to another profile") : t("Not in the sidebar, on Home, or in the menu over the game. Right-click to unhide it")}>{t("Hidden")}</Badge>}
      </span>
      {p.description && <span className="profile-card-desc">{p.description}</span>}
    </>
  );

  return (
    <article ref={drop.ref} className={`card profile-card${p.active ? " is-active sel" : p.hidden ? " is-hidden" : ""}${selected ? " is-picked" : ""}${drop.over ? " dnd-over" : ""}`} style={p.color ? ({ "--p-color": p.color } as CSSProperties) : undefined}
      onContextMenu={menuHandler(menu)} {...sort?.item(p.id)}>
      {renaming
        ? <div className="profile-card-main">{body}</div>
        : <button ref={mainRef} type="button" className="profile-card-main" onClick={onOpen} onKeyDown={onKey} aria-pressed={selected || undefined}
            title={t("See and change the mods in {name}. Ctrl+click selects, F2 renames, Del deletes, right-click for more", { name: p.name })}>
            {body}
          </button>}
      <span className="profile-card-a">
        {busy ? <span className="hint">{t("Switching")}</span>
          : p.hotkey && !keysOn ? <button type="button" className="link-btn hint" onClick={openHotkeySettings}
              title={t("Profile hotkeys are turned off, so {key} does nothing. Click to open the setting", { key: p.hotkey })}>{t("{key} (off)", { key: p.hotkey })}</button>
          : p.hotkey ? <button type="button" className="link-btn" onClick={() => askHotkey(p.game, p)} title={t("{key} switches to {name} in game. Click to change it", { key: p.hotkey, name: p.name })}><kbd className="kbd">{p.hotkey}</kbd></button>
          : <button type="button" className="link-btn hint" onClick={() => askHotkey(p.game, p)} title={t("A key combo that switches to it in game, like Ctrl+Alt+1")}>{t("Set a hotkey")}</button>}
        <span className="grow" />
        {!p.active && <Button size="sm" icon="swap" busy={busy} progress={filled} onClick={onPick} title={t("Turns mods on and off to match {name}", { name: p.name })}>{t("Switch")}</Button>}
        <IconButton icon="edit" size="sm" label={t("Edit")} title={t("Edit the name, icon, colour, banner, and hotkey")} onClick={() => onEdit()} />
        <IconButton icon="more" size="sm" label={t("More")} title={t("More (right-click the card works too)")} onClick={(e) => openMenu(e.currentTarget, menu())} />
      </span>
    </article>
  );
}
