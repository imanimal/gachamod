// Profiles for the screens that show them (Profiles, Home, the sidebar): the list, a bus so they stay in step, the
// last list per game (for menus and search, which are built at once), the game's character portraits for
// "char:<Name>" icons, and switching with Undo. Owner: HOME/PROFILES area.
import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { characters, errorText, library, profiles, settings, type Character, type GameId, type Profile, type SwitchReport } from "../../lib/api";
import { record } from "../../lib/history";
import { stops, t, tb } from "../../lib/i18n";
import { held } from "../../lib/tauri";
import { go, onApp } from "../../lib/store";
import { toast } from "../../ui/toast";
import { briefNotes, publish, stillHere, summarize } from "../library/data";
import { sayF10 } from "../../lib/elevation";
import { note as noteUsage } from "../../lib/telemetry";

const subs = new Set<(game: GameId) => void>();
const lastLists = new Map<GameId, Profile[]>();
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
  const [l] = await Promise.all([profiles.list(game), readHotkeysOn()]);
  lastLists.set(game, l);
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
    loadProfiles(game).then((l) => { if (live) { setList(l); setError(null); } }).catch((e) => {
      if (!live) return;
      const msg = errorText(e);
      setList((x) => x ?? []);
      setError(msg);
      toast(msg, true);
    });
    return () => { live = false; };
  }, [game, tick]);
  useEffect(() => (game ? onProfilesChanged(game, reload) : undefined), [game, reload]);
  // a new game's list replaces the old one only when it arrives (at once when it was loaded before)
  useEffect(() => { setList(game ? lastLists.get(game) ?? null : null); setError(null); }, [game]);
  return { list, reload, error };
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
  const move = (next: number[], id: number) => {
    const before = (list ?? []).map((p) => p.id);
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

// the switch under way, shared so the card, Home, the sidebar and the menu all show it and a second can't start
export type Switching = { game: GameId; id: number; name: string };
let switching: Switching | null = null;
const switchSubs = new Set<() => void>();
const setSwitching = (s: Switching | null) => { switching = s; switchSubs.forEach((f) => f()); };
/** The profile being switched to right now, if any. */
export const switchingNow = () => switching;
export const useSwitching = () => useSyncExternalStore((f) => { switchSubs.add(f); return () => { switchSubs.delete(f); }; }, () => switching);

/** An extension that switches: its name for the messages, and its own call, which the backend checks. */
export interface SwitchedBy { name: string; activate: (id: number) => Promise<SwitchReport> }

/** Switch to a profile, show what changed, and offer Undo (switch back). Does nothing while another switch runs. */
export async function switchProfile(game: GameId, to: Profile, from: Profile | null, by?: SwitchedBy): Promise<void> {
  if (switching) return;
  setSwitching({ game, id: to.id, name: to.name });
  try { await switchNow(game, to, from, by); } finally { setSwitching(null); }
}

async function switchNow(game: GameId, to: Profile, from: Profile | null, by?: SwitchedBy): Promise<void> {
  const go = async (p: Profile, activate = profiles.activate) => {
    const r = await activate(p.id);
    publish(game, r.change);
    profilesChanged(game);
    return r;
  };
  const r = await go(to, by?.activate);
  noteUsage("profile switched", { game });
  // the undo list names the profile and the mods, the toast counts
  const notes = sayF10(r.change.notes);
  const after = r.varsPending ? [t("Mod options apply after you close the game")] : [];
  const changed = (names: boolean) => (r.change.changed.length ? summarize(r.change, names) : t("No mods needed changing"));
  const parts = [by ? t("{name} switched to {profile}", { name: by.name, profile: to.name }) : t("Switched to {name}", { name: to.name }), changed(true), ...after, ...notes.map(tb)];
  const brief = [by ? t("{name} switched profiles", { name: by.name }) : t("Switched profiles"), changed(false), ...after, ...briefNotes(notes).map(tb)];
  if (from && from.id !== to.id) {
    const again = async (p: Profile) => { await go(p); await stillHere(game, r.change.changed); };
    record({ named: !!by, label: stops(parts), brief: stops(brief), undo: () => again(from), redo: () => again(to) });
  } else {
    toast(stops(brief, true));
  }
}
