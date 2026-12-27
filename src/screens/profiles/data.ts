// Profiles for the screens that show them (Profiles, Home, the sidebar): the list, a bus so they stay in step, the
// last list per game (for menus and search, which are built at once), the game's character portraits for
// "char:<Name>" icons, and switching with Undo. Owner: HOME/PROFILES area.
import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { characters, errorEnglish, errorText, library, profiles, settings, skinMenu, type Character, type DeletedProfile, type GameId, type Profile, type SwitchReport } from "../../lib/api";
import { record } from "../../lib/history";
import { stops, t, tb } from "../../lib/i18n";
import { held, isMenuWindow } from "../../lib/tauri";
import { go, onApp } from "../../lib/store";
import { toast } from "../../ui/toast";
import { briefNotes, publish, stillHere, summarize } from "../library/data";
import { sayF10 } from "../../lib/elevation";
import { note as noteUsage } from "../../lib/telemetry";
import { describeCall } from "../../lib/activity";
import { background, clickWork, stillBusy } from "../../lib/clickWait";

const subs = new Set<(game: GameId) => void>();
const lastLists = new Map<GameId, Profile[]>();
const listSubs = new Set<(game: GameId, list: Profile[]) => void>();
let reads = 0;
const lastRead = new Map<GameId, number>();
/** Tell every profile list for this game to reload. */
export function profilesChanged(game: GameId) { lastLists.delete(game); subs.forEach((f) => f(game)); }
/** Hears everything that changes a game's profiles: profilesChanged, a library-refresh (another manager's presets
 *  brought in, its Undo and Redo), and the backend's library-changed, for switches made by an in-game hotkey. */
export function onProfilesChanged(game: GameId, reload: () => void): () => void {
  const f = (g: GameId) => { if (g === game) reload(); };
  subs.add(f);
  const offApp = onApp((e) => { if (e.type === "library-refresh") f(e.game); });
  const offLibrary = held(library.onChanged((p) => f(p.game)));
  return () => { subs.delete(f); offApp(); offLibrary(); };
}

/** The list loaded last for a game (null before any), and a fresh one on the way. */
export function knownProfiles(game: GameId): Profile[] | null {
  const l = lastLists.get(game);
  if (!l) void loadProfiles(game).catch(() => {});
  return l ?? null;
}
export async function loadProfiles(game: GameId): Promise<Profile[]> {
  const n = ++reads;
  const [l] = await Promise.all([profiles.list(game), readHotkeysOn()]);
  // an older answer that comes late says nothing any more
  if (n > (lastRead.get(game) ?? 0)) { lastRead.set(game, n); lastLists.set(game, l); listSubs.forEach((f) => f(game, l)); }
  return l;
}

// Settings > Hotkeys > "Switch profiles with hotkeys". When it is off a profile's key does nothing, so every place
// that shows the key says so. Read again whenever a profile list loads, so menus (built at once) know it too.
let hotkeysOnNow = true;
const hotkeySubs = new Set<() => void>();
async function readHotkeysOn(): Promise<void> {
  try {
    const on = (await settings.get("hotkeys.enabled")) !== "0";
    if (on !== hotkeysOnNow) { hotkeysOnNow = on; hotkeySubs.forEach((f) => f()); }
  } catch { /* keep the last value */ }
}
/** Whether the profile hotkeys are switched on (as last read). */
export const hotkeysOn = () => hotkeysOnNow;
/** The same, for a component: updates when the switch changes. */
export function useHotkeysOn(): boolean {
  useEffect(() => { void readHotkeysOn(); }, []);
  return useSyncExternalStore((f) => { hotkeySubs.add(f); return () => { hotkeySubs.delete(f); }; }, hotkeysOn);
}
/** Open Settings at the hotkey switch. */
export const openHotkeySettings = () => go({ view: "settings", section: "hotkeys" });

export function useProfiles(game: GameId | undefined) {
  const [list, setList] = useState<Profile[] | null>(() => (game ? lastLists.get(game) ?? null : null));
  // why the last load failed, so the Profiles page can say so instead of "No profiles yet"
  const [error, setError] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  const reload = useCallback(() => setTick((n) => n + 1), []);
  useEffect(() => {
    if (!game) { setList(null); setError(null); return; }
    let live = true;
    const heard = (g: GameId, l: Profile[]) => { if (g === game) { setList(l); setError(null); } };
    listSubs.add(heard);
    loadProfiles(game).catch((e) => {
      if (!live) return;
      const msg = errorText(e);
      setList((x) => x ?? []);
      setError(msg);
      toast(msg, true);
    });
    return () => { live = false; listSubs.delete(heard); };
  }, [game, tick]);
  useEffect(() => (game ? onProfilesChanged(game, reload) : undefined), [game, reload]);
  // a new game's list replaces the old one only when it arrives (at once when it was loaded before)
  useEffect(() => { setList(game ? lastLists.get(game) ?? null : null); setError(null); }, [game]);
  return { list, reload, error };
}

/** The profiles the sidebar, Home and the menu over the game list: not the hidden ones, except the one in use. */
export const shownProfiles = (list: Profile[] | null) => list?.filter((p) => !p.hidden || p.active) ?? null;

/** Deleted profiles that can still be restored, the last one deleted first. Null until they're read. */
export function useDeletedProfiles(game: GameId): DeletedProfile[] | null {
  const [list, setList] = useState<DeletedProfile[] | null>(null);
  useEffect(() => {
    let live = true;
    const read = () => void profiles.deleted(game).then((l) => { if (live) setList(l); }).catch((e) => {
      // a window from source can be newer than its backend
      if (live && !/command \S+ not found/i.test(errorEnglish(e))) toast(errorText(e), true);
    });
    setList(null);
    read();
    const off = onProfilesChanged(game, read);
    return () => { live = false; off(); };
  }, [game]);
  return list;
}

/** `next`, the new order of the profiles a list shows, with the ones it leaves out (`all` has them) in their places. */
export function fullOrder(all: number[], next: number[]): number[] {
  const moved = next.filter((id) => all.includes(id));
  let i = 0;
  return all.map((id) => (moved.includes(id) ? moved[i++]! : id));
}

/** A loaded profile list in the order the user drags it into, and `move` that saves a new order (with Undo, no
 *  toast: the list shows it). A dragged order shows at once; the saved list takes over when it comes back in that
 *  order. */
export function useProfileOrder(game: GameId, loaded: Profile[] | null) {
  const [order, setOrder] = useState<number[] | null>(null);
  useEffect(() => { setOrder(null); }, [game]);
  const list = useMemo(() => {
    if (!loaded || !order) return loaded;
    const at = (p: Profile) => { const i = order.indexOf(p.id); return i < 0 ? order.length : i; };
    return [...loaded].sort((a, b) => at(a) - at(b));
  }, [loaded, order]);
  useEffect(() => { if (order && loaded && loaded.map((p) => p.id).join() === order.join()) setOrder(null); }, [loaded, order]);
  const save = async (ids: number[]) => {
    setOrder(ids);
    try { await profiles.reorder(game, ids); profilesChanged(game); } catch (e) { setOrder(null); toast(errorText(e), true); throw e; }
  };
  const move = (shown: number[], id: number) => {
    const before = (list ?? []).map((p) => p.id);
    const next = fullOrder(before, shown);
    const name = list?.find((p) => p.id === id)?.name ?? "";
    void save(next).then(() => record({ label: t("Moved {name}", { name }), brief: t("Moved a profile"), undo: () => save(before), redo: () => save(next) }, true)).catch(() => {});
  };
  return { list, move };
}

// character portraits per game, loaded once per session
const portraits = new Map<GameId, Promise<Character[]>>();
export function useCharacters(game: GameId | undefined): Character[] {
  const [chars, setChars] = useState<Character[]>([]);
  useEffect(() => {
    if (!game) return;
    let live = true;
    let p = portraits.get(game);
    if (!p) { p = characters.list(game).catch(() => []); portraits.set(game, p); }
    void p.then((c) => {
      if (!live) return;
      setChars(c);
      // nothing with icons yet (the Characters screen fills them): ask again next time
      if (!c.some((x) => x.icon)) portraits.delete(game);
    });
    return () => { live = false; };
  }, [game]);
  return chars;
}

/** Switch to a profile. The menu over the game sends its skins to the running game at once (overlay.rs overlay_profile). */
export const activateNow = (game: GameId, id: number): Promise<SwitchReport> => (isMenuWindow() ? skinMenu.profile(game, id) : profiles.activate(id));

/** An extension that switches: its name for the messages, and its own call, which the backend checks. */
export interface SwitchedBy { name: string; activate: (id: number) => Promise<SwitchReport> }

// The profile each game is on its way to, shared so the card, Home, the sidebar and the menu all show it. The last click
// counts: one during a switch has the ring at once, and the game goes on to that profile when the switch that runs is
// through. One switch runs at a time, whichever game it's for.
export interface Switching { game: GameId; id: number; name: string }
interface Wish extends Switching { to: Profile; by?: SwitchedBy; end: (ok?: boolean, error?: unknown) => void }
const wishes = new Map<GameId, Wish>();
const under = new Map<GameId, Promise<void>>();
let line: Promise<unknown> = Promise.resolve();
const switchSubs = new Set<() => void>();
const wish = (game: GameId, w: Wish | null) => { if (w) wishes.set(game, w); else wishes.delete(game); switchSubs.forEach((f) => f()); };
/** The profile the game is being switched to right now, if any. Without a game: any game's. */
export const switchingNow = (game?: GameId): Switching | null => (game ? wishes.get(game) : [...wishes.values()][0]) ?? null;
export const useSwitching = (game: GameId | undefined) => useSyncExternalStore((f) => { switchSubs.add(f); return () => { switchSubs.delete(f); }; }, () => (game ? switchingNow(game) : null));

/** Switch to a profile, show what changed, and offer Undo (switch back). During another switch of the game it takes that
 *  one's place, and both are done when the game is there. */
export function switchProfile(game: GameId, to: Profile, from: Profile | null, by?: SwitchedBy): Promise<void> {
  const before = wishes.get(game);
  if (before?.id === to.id) stillBusy();
  else {
    const [what, hold] = describeCall("profile_activate")!;
    const end = clickWork({ what, hold, cmd: "profile_activate" });
    wish(game, { game, id: to.id, name: to.name, to, by, end });
    before?.end();
  }
  if (before) return under.get(game)!;
  const run = line.then(() => reach(game, from));
  line = run.catch(() => {});
  under.set(game, run);
  return run;
}

/** Bring the game to the profile asked for last. */
async function reach(game: GameId, from: Profile | null) {
  let at = from, last: SwitchReport | null = null;
  for (;;) {
    const w = wishes.get(game)!;
    let failed: unknown = null;
    if (w.id !== at?.id) {
      try {
        // the ring is the wish's own: this call is what an older click started, or nobody's
        last = await background(() => (w.by ? w.by.activate(w.id) : activateNow(game, w.id)));
        at = w.to;
        publish(game, last.change);
      } catch (e) { failed = e ?? new Error(); }
      if (wishes.get(game) !== w) continue;
      // the lists show it before the ring goes, so a click right after it finds the right one in use
      profilesChanged(game);
      await background(() => loadProfiles(game)).catch(() => {});
      if (wishes.get(game) !== w) continue;
    }
    wish(game, null);
    under.delete(game);
    w.end(!failed, failed ?? undefined);
    if (failed) throw failed;
    if (last) saySwitched(game, w.to, from, last, w.by);
    return;
  }
}

function saySwitched(game: GameId, to: Profile, from: Profile | null, r: SwitchReport, by?: SwitchedBy) {
  noteUsage("profile switched", { game });
  // the undo list names the profile and the mods, the toast counts
  const notes = sayF10(r.change.notes);
  const changed = (names: boolean) => (r.change.changed.length ? summarize(r.change, names) : t("No mods needed changing"));
  const parts = [by ? t("{name} switched to {profile}", { name: by.name, profile: to.name }) : t("Switched to {name}", { name: to.name }), changed(true), ...notes.map(tb)];
  const brief = [by ? t("{name} switched profiles", { name: by.name }) : t("Switched profiles"), changed(false), ...briefNotes(notes).map(tb)];
  if (from && from.id !== to.id) {
    const again = async (p: Profile) => {
      publish(game, (await activateNow(game, p.id)).change);
      profilesChanged(game);
      await stillHere(game, r.change.changed);
    };
    record({ named: !!by, label: stops(parts), brief: stops(brief), undo: () => again(from), redo: () => again(to) });
  } else if (from) {
    // there and back in one go: what the last step changed isn't what came of it
    toast(t("Switched to {name}", { name: to.name }));
  } else {
    toast(stops(brief, true));
  }
}
