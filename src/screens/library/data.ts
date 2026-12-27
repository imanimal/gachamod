// The library's data for the screens that show mods (Mods and its character pages): the list at once, a scan when the last one
// is older than 30 seconds (only the first one each session while Mods folders are watched: the backend rescans a
// folder when it changes and sends library-changed), re-lists on backend and app events, and changes from actions
// applied in place.
// Owner: LIBRARY area.
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { errorKind, errorText, library, queue, type GameId, type ModChange, type ModEntry, type ModState, type ModStates, type StateChange } from "../../lib/api";
import { writtenOut } from "../../lib/shortForms";
import { held } from "../../lib/tauri";
import { UPDATE_CHECK, lookForUpdates, queueLatest, type UpdateCheck } from "../../lib/gamebanana";
import { allGames, currentGame, currentRoute, goIn, noteMods, onApp, recountMods } from "../../lib/store";
import { learnRatings } from "../../lib/adult";
import { modAdult } from "./Preview";
import { background } from "../../lib/clickWait";
import { HOLD, joins, track } from "../../lib/activity";
import { oneAtATime } from "../../lib/rerun";
import { scanMods, scanningMods, scanStartedBy, scannedAt, scanFresh, useScanning } from "../../lib/scan";
import { Gone, record, toastUndo, type Entry } from "../../lib/history";
import { toast, type ToastAction } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { stops, t, tn } from "../../lib/i18n";
import { notesText, oxford } from "../../lib/notes";
import { trashDaysPref, unsourcedPref } from "../settings/automatic";
import { confirmDelete } from "./confirmDelete";
import { sayF10 } from "../../lib/elevation";
import { note as noteUsage } from "../../lib/telemetry";

const count = (n: number) => tn(n, "{n} mod", "{n} mods");

/** A search's words, lowercased. */
export const searchWords = (q: string) => q.trim().toLowerCase().split(/\s+/).filter(Boolean);
// each mod's search text, built once per entry (entries are replaced, never changed in place)
const hays = new WeakMap<ModEntry, string>();
/** Whether a mod has every word of a search in its name, character, tags, creator or folder. */
export function modMatches(m: ModEntry, words: string[]): boolean {
  if (!words.length) return true;
  const hay = hays.get(m) ?? hayOf(m);
  return words.every((w) => hay.includes(w) || writtenOut(w).some((x) => x.every((y) => hay.includes(y))));
}
function hayOf(m: ModEntry): string {
  const hay = [m.name, m.character ?? "", m.tags.join(" "), m.source?.submitter ?? "", m.folder].join(" ").toLowerCase();
  hays.set(m, hay);
  return hay;
}

let purged = false;

// ── reads of the Mods folder (lib/scan.ts) and update checks running now, one of each per game ──
// Every button, menu entry and command that starts one shows it from here, and asking again while one runs joins it.

export { scanMods, scanningMods, useScanning };

const checks = new Map<GameId, Promise<void>>();
const busySubs = new Set<() => void>();
const busyChanged = () => busySubs.forEach((f) => f());
const onBusy = (f: () => void) => { busySubs.add(f); return () => { busySubs.delete(f); }; };

/** Whether a game's mods are being checked for updates on GameBanana now. */
export const checkingUpdates = (game: GameId | null | undefined) => !!game && checks.has(game);
export const useCheckingUpdates = (game: GameId | null | undefined) => useSyncExternalStore(onBusy, () => checkingUpdates(game));

/** Run a game's update check, or wait for the one already running (which says the result). */
export function updateCheck(game: GameId, job: () => Promise<void>): Promise<void> {
  const running = checks.get(game);
  const what = t("Checking for mod updates");
  if (running) return joins(running, { what, hold: HOLD.gb, cmd: UPDATE_CHECK });
  const p = track(job(), what, HOLD.gb, UPDATE_CHECK).finally(() => { checks.delete(game); busyChanged(); });
  checks.set(game, p);
  busyChanged();
  return p;
}

/** Each game's last update check this session, so Mods' Updates tab knows whether one ran and how it went. */
const lastChecks = new Map<GameId, UpdateCheck>();
export const useLastCheck = (game: GameId) => useSyncExternalStore(onBusy, () => lastChecks.get(game) ?? null);

/** Ask GameBanana which of these mods have a newer file (lib/gamebanana.ts), and keep how it went. */
export async function findUpdates(game: GameId, mods: ModEntry[]): Promise<UpdateCheck> {
  const r = await lookForUpdates(mods);
  lastChecks.set(game, r);
  busyChanged();
  return r;
}

/** "Checked 40 of 52 mods. GameBanana didn't answer for the rest", or null when it answered for every one. */
export const partlyChecked = (r: UpdateCheck) => (r.failed && r.failed < r.tracked
  ? t("Checked {checked} of {total} mods. GameBanana didn't answer for the rest", { checked: r.tracked - r.failed, total: r.tracked }) : null);

/** The way to what a check found, in the game it was for: the player may look at another one by then. Not on that list itself. */
export function seeUpdates(game: GameId, r: UpdateCheck): ToastAction | undefined {
  const at = currentRoute();
  if (!r.ids.length || (at.view === "library" && at.tab === "updates" && currentGame()?.id === game)) return undefined;
  return { label: t("View updates"), run: () => goIn(game, { view: "library", tab: "updates" }) };
}

/** A whole game's update check said in a toast. `bad` when GameBanana answered for none of the mods. */
export function updatesText(r: UpdateCheck): { text: string; bad: boolean } {
  if (!r.tracked) return { text: t("None of your mods are from GameBanana"), bad: false };
  if (r.failed >= r.tracked) return { text: t("Couldn't check for updates: {error}", { error: errorText(r.error) }), bad: true };
  const part = partlyChecked(r);
  const found = r.ids.length ? tn(r.ids.length, "{n} mod has an update", "{n} mods have an update") : part ? null : t("Every mod is up to date");
  return { text: stops([found, part].filter((x): x is string => !!x)), bad: false };
}

// ── changes made anywhere (actions, undo, profile switches) reach every screen showing that game's mods ──

type Listener = (game: GameId, change: ModChange) => void;
const listeners = new Set<Listener>();
/** Games with a loaded mod list on screen (useMods): that list keeps the game's counts, so a change needn't read the
 *  library again for them. */
const counting = new Map<GameId, number>();
export function publish(game: GameId, change: ModChange) {
  // what they read again to keep up isn't what the press that made the change waits for
  background(() => listeners.forEach((f) => f(game, change)));
  if (!counting.get(game)) recountMods(game);
}
/** Hear every published change (live switching keeps its picks in step with the library). */
export function onPublish(f: Listener) { listeners.add(f); return () => { listeners.delete(f); }; }

/** A list with a change applied: changed entries replaced (or added), removed ones dropped, moved Conflict counts set. */
export function applyChange(list: ModEntry[], change: ModChange): ModEntry[] {
  const gone = new Set(change.removed);
  const byId = new Map(change.changed.map((m) => [m.id, m]));
  const counts = new Map((change.recounted ?? []).map((r) => [r.id, r.conflicts]));
  const known = new Set(list.map((m) => m.id));
  const out = list.filter((m) => !gone.has(m.id)).map((m) => {
    const now = byId.get(m.id);
    if (now) return now;
    const conflicts = counts.get(m.id);
    return conflicts === undefined || conflicts === m.conflicts ? m : { ...m, conflicts };
  });
  return [...change.changed.filter((m) => !known.has(m.id) && !gone.has(m.id)), ...out];
}

/** A fresh list with the entries that didn't change kept as the same objects, so their cards don't render again. */
export function reuse(prev: ModEntry[], next: ModEntry[]): ModEntry[] {
  if (!prev.length) return next;
  const old = new Map(prev.map((m) => [m.id, m]));
  let same = prev.length === next.length;
  const out = next.map((m, i) => {
    const o = old.get(m.id);
    const keep = o && JSON.stringify(o) === JSON.stringify(m) ? o : m;
    if (keep !== prev[i]) same = false;
    return keep;
  });
  return same ? prev : out;
}

/** Why the list couldn't be read. `kind` is the backend's: "not_set_up" when the game's Mods folder is missing. */
export interface ModsError { kind: string; text: string }

/** The last list of each game, so coming back to a screen shows it at once while the folder is read again. */
const lastList = new Map<GameId, ModEntry[]>();

const listSubs = new Set<(game: GameId, mods: ModEntry[]) => void>();
/** Hear the list of a game each time a screen that shows it has another one. */
export function onList(f: (game: GameId, mods: ModEntry[]) => void) { listSubs.add(f); return () => { listSubs.delete(f); }; }

/** `showsErrors`: the screen draws `error` itself, so a failure is toasted only while a list stays on screen. */
export function useMods(game: GameId, { showsErrors = false }: { showsErrors?: boolean } = {}) {
  const [mods, setMods] = useState<ModEntry[]>(() => lastList.get(game) ?? []);
  const [loaded, setLoaded] = useState(() => lastList.has(game));
  const [error, setError] = useState<ModsError | null>(null);
  const scanning = useScanning(game);
  // another game: start from its last list (or nothing) in this same render, so the old game's cards never show
  const [owner, setOwner] = useState(game);
  // the list came from a read made here, not only from lastList (which can be behind: installs while Mods was closed)
  const [readHere, setReadHere] = useState(false);
  if (owner !== game) {
    setOwner(game);
    setMods(lastList.get(game) ?? []);
    setLoaded(lastList.has(game));
    setError(null);
    setReadHere(false);
  }
  const alive = useRef(true);
  // the game on screen now: an answer for another game (a scan still running across a switch) is dropped
  const gameRef = useRef(game);
  gameRef.current = game;
  const listRef = useRef(mods);
  listRef.current = mods;

  // a list read here is the truth for the game's counts (the game card, the corner, the Mods badge)
  const counts = owner === game && loaded && !error && readHere;
  useEffect(() => { if (counts) { lastList.set(game, mods); listSubs.forEach((f) => f(game, mods)); noteMods(game, mods); learnRatings(mods.map(modAdult)); } }, [counts, game, mods]);
  useEffect(() => {
    if (!counts) return;
    counting.set(game, (counting.get(game) ?? 0) + 1);
    return () => { const n = (counting.get(game) ?? 1) - 1; if (n > 0) counting.set(game, n); else counting.delete(game); };
  }, [counts, game]);

  const fail = useCallback((e: unknown) => {
    const err = { kind: errorKind(e), text: errorText(e) };
    // a game that was never set up has no mods, which is no error: Mods and Play offer to set it up (lib/needs.ts)
    if (err.kind === "not_set_up" && !allGames().find((g) => g.id === game)?.modsDir) { setError(null); setLoaded(true); return; }
    setError(err);
    setLoaded(true);
    // a missing Mods folder is drawn by the screen in place of the list, even when an old list was showing
    if (!showsErrors || (err.kind !== "not_set_up" && listRef.current.length > 0)) toast(err.text, true);
  }, [showsErrors, game]);

  // events that come together (an install sends library-changed and library-refresh) read the list twice at most
  const relist = useMemo(() => oneAtATime(async () => {
    try {
      const l = await library.list(game);
      // list only reads the database, so it can't tell the Mods folder is back: only a scan clears that error
      if (alive.current && gameRef.current === game) { setMods((was) => reuse(was, l)); setReadHere(true); setLoaded(true); setError((e) => (e?.kind === "not_set_up" ? e : null)); }
    } catch (e) { if (alive.current && gameRef.current === game) fail(e); }
  }), [game, fail]);

  const rescan = useCallback(async (quiet = false) => {
    // a read started elsewhere (the sidebar, Home, another screen) is joined: its list shows here, and whoever started
    // it says what it found. The startup read says nothing, so a Rescan that joins it still reports
    const joined = scanningMods(game) && scanStartedBy(game) !== "warmup";
    const mine = () => alive.current && gameRef.current === game;
    try {
      const l = await scanMods(game);
      if (mine()) { setMods((was) => reuse(was, l)); setReadHere(true); setLoaded(true); setError(null); }
      if (quiet || joined) return;
      // asked for by hand: also look for updates now, whatever the automatic check is set to
      const linked = l.filter((m) => m.source);
      if (!linked.length) { toast(tn(l.length, "Found {n} mod", "Found {n} mods")); return; }
      toast(linked.length === l.length
        ? tn(l.length, "Found {n} mod. Checking it for updates on GameBanana", "Found {n} mods. Checking them for updates on GameBanana")
        : t("Found {found}. Checking {linked} for updates on GameBanana", { found: count(l.length), linked: count(linked.length) }));
      const check = (list: ModEntry[]): Promise<void> => updateCheck(game, async () => {
        const again = { label: t("Try again"), run: () => void library.list(game).then(check, (e) => toast(errorText(e), true)) };
        try {
          const r = await findUpdates(game, list);
          const said = updatesText(r);
          if (r.failed < r.tracked) {
            await library.markUpdates(game, r.ids);
            const want = new Set(r.ids);
            if (mine()) setMods((now) => now.map((m) => (m.updateAvailable === want.has(m.id) ? m : { ...m, updateAvailable: want.has(m.id) })));
            recountMods(game);
          }
          toast(said.text, said.bad, said.bad ? again : seeUpdates(game, r));
        } catch (e) { toast(t("Couldn't check for updates: {error}", { error: errorText(e) }), true, again); }
      });
      await check(l);
    } catch (e) {
      if (!mine()) { if (!joined) toast(errorText(e), true); }
      else if (joined) { setError({ kind: errorKind(e), text: errorText(e) }); setLoaded(true); }
      else fail(e);
    }
  }, [game, fail]);

  useEffect(() => {
    alive.current = true;
    let live = true;
    library.list(game).then((l) => {
      if (!live) return;
      setMods((was) => reuse(was, l));
      setReadHere(true);
      setError(null);
      // an empty list waits for the scan below, so a first visit doesn't flash "No mods yet"
      setLoaded(l.length > 0);
      // the backend scans the Mods folder when it changes: only the session's first visit scans here
      if (scanFresh(game) || (scannedAt(game) !== undefined && l.length)) setLoaded(true); else void rescan(true);
    }).catch((e) => { if (live) fail(e); });
    if (!purged) { purged = true; library.trashPurge(null).catch(() => {}); }
    const onChange: Listener = (g, change) => {
      if (g !== game || !live) return;
      const was = new Map(listRef.current.map((m) => [m.id, m.enabled]));
      setMods((l) => applyChange(l, change));
      // a mod turned on, off or removed changes the Conflict tag on the mods it shares parts with: read them again
      // when the change doesn't carry their new counts
      if (!change.recounted && (change.removed.length || change.changed.some((m) => was.get(m.id) !== m.enabled))) void relist();
    };
    listeners.add(onChange);
    const offBackend = held(library.onChanged((p) => { if (p.game === game && live) void relist(); }));
    const offApp = onApp((e) => { if (e.type === "library-refresh" && e.game === game && live) void relist(); });
    return () => { live = false; alive.current = false; listeners.delete(onChange); offBackend(); offApp(); };
  }, [game, relist, rescan, fail]);

  return { mods, setMods, loaded, error, scanning, rescan, relist };
}

// ── actions with Undo ──

export const nameOf = (list: ModEntry[], names = true) => (names && list.length === 1 ? list[0]!.name : count(list.length));

/** "Turned on 2, turned off Coca Cola" style summary of a change. `names` false counts every side, for a toast
 *  ("Turned on 2 mods, turned off 1 mod"). */
export function summarize(change: ModChange, names = true): string {
  const on = change.changed.filter((m) => m.enabled), off = change.changed.filter((m) => !m.enabled);
  if (on.length && off.length) return t("Turned on {on}, turned off {off}", { on: nameOf(on, names), off: nameOf(off, names) });
  if (on.length) return t("Turned on {mods}", { mods: nameOf(on, names) });
  if (off.length) return t("Turned off {mods}", { mods: nameOf(off, names) });
  return t("Nothing changed");
}

// backend notes that name the mods a switch reached through sub-mod links: the count of other mods says it
const FAMILY_NOTE = /^Turned (on .+ too, since .+ is a sub-mod|the sub-mod .+ back on|off the sub-mod .+ too)\.?$/;
const OPTIONS_NOTE = /^Options for .+ come back the next time the game starts\.?$/;
// live switching: a skin turned off that the game wasn't showing, and a mod left on beside the skin it shows
const NOT_SHOWING_NOTE = /^.+ isn't showing\. .+ (wears .+|is vanilla) in the game\.?$/;
const NEXT_TO_NOTE = /^.+ is on next to .+\. It doesn't switch in game any more, so the game shows it after it reloads mods\.?$/;

/** The backend's notes for a toast, which never lists names: the sub-mod notes go (the count of other mods says
 *  it), and the options and live switching notes are said without names and counted. Errors keep their names, since
 *  nothing else says which mod failed. */
export function briefNotes(notes: string[]): string[] {
  const options = notes.filter((n) => OPTIONS_NOTE.test(n)).length;
  const hidden = notes.filter((n) => NOT_SHOWING_NOTE.test(n)).length;
  const beside = notes.filter((n) => NEXT_TO_NOTE.test(n)).length;
  const rest = notes.filter((n) => !FAMILY_NOTE.test(n) && !OPTIONS_NOTE.test(n) && !NOT_SHOWING_NOTE.test(n) && !NEXT_TO_NOTE.test(n));
  return [
    ...(options ? [tn(options, "The mod's options come back the next time the game starts", "Options for {n} mods come back the next time the game starts")] : []),
    ...(hidden ? [t("That skin isn't the one showing in the game")] : []),
    ...(beside ? [tn(beside, "The mod is on next to the skin showing. It doesn't switch in game any more, so the game shows it after it reloads mods",
      "{n} mods are on next to the skins showing. They don't switch in game any more, so the game shows them after it reloads mods")] : []),
    ...rest,
  ];
}

/** What a switch changed besides the mods asked for, counted: "Turned off 1 other mod for this character". */
export function othersText(change: ModChange, asked: Set<string>, before: Map<string, boolean>, prior: ModEntry[], sayOffs = true): string[] {
  const others = change.changed.filter((m) => !asked.has(m.id) && before.get(m.id) !== m.enabled && (sayOffs || m.enabled));
  if (!others.length) return [];
  const on = others.filter((m) => m.enabled), off = others.filter((m) => !m.enabled);
  const who = new Set([...prior.filter((m) => asked.has(m.id)), ...others].map((m) => (m.character ?? "").toLowerCase()));
  const one = who.size === 1 && !who.has("");
  const out: string[] = [];
  if (off.length) out.push(one ? tn(off.length, "Turned off {n} other mod for this character", "Turned off {n} other mods for this character")
    : tn(off.length, "Turned off {n} other mod", "Turned off {n} other mods"));
  if (on.length) out.push(tn(on.length, "Also turned on {n} other mod", "Also turned on {n} other mods"));
  return out;
}

// ── Undo and Redo of what turned mods on or off ──
// The backend says how every mod it touched was before and after (`ModChange.states`), and takes either back: those mods
// go back to exactly that, and no other mod changes. Turning them on or off again the usual way would turn the
// character's other skins off, or take a skin out of in-game switching. So every step that switches mods records `flips`.

/** An error for an Undo to throw: with what it would put back gone for good (`Error::Gone`), the step leaves the list
 *  instead of staying in the way of the ones before it. */
export const orGone = (e: unknown) => (errorKind(e) === "gone" ? new Gone(errorText(e)) : e);

/** Put mods back to how a change found them (`states.was`) or left them (`states.now`). A mod whose folder is gone since
 *  is said once and the rest still go back; with none left the step can never work. */
export async function putStates(game: GameId, states: ModStates | undefined): Promise<void> {
  if (!states?.mods.length && states?.liveAll === undefined) return;
  let change: ModChange;
  try { change = await library.putStates(game, states!); }
  catch (e) { throw orGone(e); }
  publish(game, change);
  const rest = briefNotes(sayF10(change.notes));
  if (rest.length) toast(notesText(rest), rest.some((n) => /couldn't|can't|any more$/i.test(n)));
}

/** The Undo and Redo of a change, for `record`. */
export const flips = (game: GameId, c: { states?: StateChange }) => ({ undo: () => putStates(game, c.states?.was), redo: () => putStates(game, c.states?.now) });

/** The mods of a step on a profile that are still in the library, for its Undo and Redo. The ones that are gone since
 *  are said once. */
export async function stillHere(game: GameId, mods: ModEntry[]): Promise<ModEntry[]> {
  const ids = new Set((await library.list(game)).map((m) => m.id));
  const gone = mods.filter((m) => !ids.has(m.id)).map((m) => m.name);
  if (gone.length) toast(gone.length === 1 ? t("{mod} isn't in the Mods folder any more", { mod: gone[0]! }) : t("{mods} aren't in the Mods folder any more", { mods: oxford(gone, 4) }), true);
  return mods.filter((m) => ids.has(m.id));
}

/** The states of two changes made one after the other, as one step: how a mod was before the first that touched it, and
 *  how the last one left it. */
export function bothStates(a: StateChange | undefined, b: StateChange | undefined): StateChange | undefined {
  if (!a || !b) return a ?? b;
  const one = (first: ModStates, then: ModStates, firstWins: boolean): ModStates => {
    const byId = new Map<string, ModState>();
    for (const m of firstWins ? [...then.mods, ...first.mods] : [...first.mods, ...then.mods]) {
      // its place in in-game switching is there only in the one that moved it
      byId.set(m.id, { ...m, live: m.live ?? byId.get(m.id)?.live });
    }
    return { mods: [...byId.values()], liveAll: firstWins ? first.liveAll ?? then.liveAll : then.liveAll ?? first.liveAll };
  };
  return { was: one(a.was, b.was, true), now: one(a.now, b.now, false) };
}

/** Turn mods on or off with an Undo step. `prior` is every mod's state before. A switch shows its own new state, so
 *  only several mods at once, mods it changed besides the ones asked for, and notes get a toast.
 *  `turnOffOthers`: the user's answer about the character's other mods (overlap.ts). `sayOffs` false, for one mod: the cards of the
 *  mods a swap turned off offer Keep both (actions.ts noteSwap), so the toast doesn't count them. Throws on failure
 *  (the caller shows it and undoes its optimistic change). */
export async function toggleMods(game: GameId, ids: string[], on: boolean, prior: ModEntry[], turnOffOthers?: boolean, sayOffs = true): Promise<ModChange> {
  const change = await library.setEnabled(game, ids, on, turnOffOthers);
  noteUsage("mods toggled", { game, on, count: ids.length });
  publish(game, change);
  const before = new Map(prior.map((m) => [m.id, m.enabled]));
  const changedIds = change.changed.map((m) => m.id);
  if (!changedIds.length) {
    const rest = briefNotes(sayF10(change.notes));
    if (rest.length) toast(notesText(rest));
    return change;
  }
  // the undo list names everything that changed, so a skin the one-skin rule turned off shows up too ("Turned on X,
  // turned off Y"); the toast counts
  const main = summarize(change);
  const rest = sayF10(change.notes);
  const asked = new Set(ids);
  const mine = change.changed.filter((m) => asked.has(m.id) && before.get(m.id) !== m.enabled);
  const brief = notesText([...(mine.length > 1 ? [summarize({ ...change, changed: mine }, false)] : []), ...othersText(change, asked, before, prior, sayOffs), ...briefNotes(rest)]);
  record({ label: notesText([main, ...rest]), brief: brief || undefined, ...flips(game, change) }, !brief);
  return change;
}

/** Turn some mods off and others on as one action with one Undo ("Wear", "Turn all off"). `label` is for the undo
 *  list; the toast says `brief` (no names), or the label when it's left out, plus what changed besides and notes.
 *  `brief` null keeps it quiet unless something else changed. `asked`: the mods the user picked, when that's not every
 *  mod in `ons` and `offs` (Wear picks one; the others it turns off are counted as other mods). */
/** Offer Undo for a step recorded quietly in a toast that says `lead` before what the step did (`brief`): a drop that
 *  installed the mod first says so, while Undo and Redo still say only the step. */
export function undoToast(e: Entry, lead: string, brief: string) {
  toastUndo(e, t("{label}.", { label: stops([lead, brief]) }));
}

/** `lead`: words for the toast before what changed (undoToast). */
export async function changeStates(game: GameId, label: string, ons: string[], offs: string[], prior: ModEntry[], brief?: string | null,
  asked: string[] = [...ons, ...offs], lead?: string): Promise<ModChange> {
  const merged: ModChange = { changed: [], removed: [], notes: [] };
  const add = (c: ModChange) => {
    for (const m of c.changed) { const i = merged.changed.findIndex((x) => x.id === m.id); if (i >= 0) merged.changed[i] = m; else merged.changed.push(m); }
    merged.notes.push(...c.notes);
    merged.states = bothStates(merged.states, c.states);
  };
  if (offs.length) add(await library.setEnabled(game, offs, false));
  // offs already done when the ons fail still reach the screens and get an Undo; the caller shows the error
  let failed = false, error: unknown;
  if (ons.length) { try { add(await library.setEnabled(game, ons, true)); } catch (e) { failed = true; error = e; } }
  publish(game, merged);
  const before = new Map(prior.map((m) => [m.id, m.enabled]));
  const changedIds = merged.changed.map((m) => m.id);
  if (!changedIds.length) {
    if (failed) throw error;
    const rest = briefNotes(sayF10(merged.notes));
    // nothing changed: the switches and checkmarks show that already, so only notes are said
    if (rest.length) toast(notesText(rest));
    return merged;
  }
  const rest = sayF10(merged.notes);
  const said = notesText([...(brief === undefined ? [label] : brief ? [brief] : []), ...othersText(merged, new Set(asked), before, prior), ...briefNotes(rest)]);
  const e = record({ label: notesText([label, ...rest]), brief: said || undefined, ...flips(game, merged) }, !said || failed || !!lead);
  if (said && !failed && lead) undoToast(e, lead, said);
  if (failed) throw error;
  return merged;
}

/** Removed mods an Undo is downloading again (`row` in the queue), as they were when they went: the install puts them
 *  back that way (afterInstall.ts) instead of turning them on as new mods. */
const awaited = new Map<string, { row: number; was: ModState }>();
export async function takeAwaited(ids: string[]): Promise<ModStates | undefined> {
  const mine = ids.flatMap((id) => awaited.get(id) ?? []);
  for (const id of ids) awaited.delete(id);
  if (!mine.length) return undefined;
  // that download was cancelled and the player installed the mod again since: it's a new one
  const rows = (await queue.get().catch(() => null))?.items ?? [];
  const mods = mine.filter((a) => rows.find((i) => i.id === a.row)?.state !== "cancelled").map((a) => a.was);
  return mods.length ? { mods } : undefined;
}

/** Send mods to the trash with Undo (restores them from the trash, or downloads them again once their files are gone, each
 *  on or off and in its place in game as it was). When the trash keeps no files, they still wait 10 minutes for Undo; then the
 *  ones with no GameBanana link go to the Recycle Bin. With "trash.unsourced" at "delete" those are deleted for good at once, so that is
 *  asked first: Undo covers the others, and the toast says how many stay gone. `asked`: that question was answered already
 *  (the command line says what goes for good and takes a yes with the command). */
export async function removeMods(game: GameId, list: ModEntry[], asked = false): Promise<ModChange> {
  await unsourcedPref.ready;
  const keeps = trashDaysPref.get() > 0, binned = unsourcedPref.get() !== "delete";
  const lost = keeps || binned ? [] : list.filter((m) => !m.source);
  if (lost.length && !asked && !(await confirmDelete(lost, list.length))) return { changed: [], removed: [], notes: [] };
  const change = await library.remove(game, list.map((m) => m.id));
  publish(game, change);
  if (change.notes.length) toast(notesText(change.notes), true);
  const gone = list.filter((m) => change.removed.includes(m.id));
  if (!gone.length) return change;
  // with no link to download a mod again, only files the trash still has bring it back
  const kept = keeps || gone.every((m) => m.source) ? null : new Set((await library.trash(game).catch(() => [])).map((x) => x.modId));
  const back = kept ? gone.filter((m) => m.source || kept.has(m.id)) : gone;
  const stay = gone.length - back.length;
  if (!back.length) {
    toast(binned ? (stay === 1 ? t("Moved the mod to the Recycle Bin") : tn(stay, "Moved {n} mod to the Recycle Bin", "Moved {n} mods to the Recycle Bin"))
      : stay === 1 ? t("Deleted the mod") : tn(stay, "Deleted {n} mod", "Deleted {n} mods"));
    return change;
  }
  // each mod's id now (one restored beside another copy gets a new one), and the downloads Undo started
  const ids = new Map(back.map((m) => [m.id, m.id]));
  const was = new Map(change.states?.was.mods.map((s) => [s.id, s]));
  let rows: number[] = [];
  const idsHere = async () => new Set((await library.list(game)).map((m) => m.id));
  const entry = record({
    label: t("Removed {mods}", { mods: nameOf(back) }),
    brief: back.length === 1 ? t("Removed the mod") : t("Removed {n} mods", { n: back.length }),
    undo: async () => {
      const [trash, have] = await Promise.all([library.trash(game), idsHere()]);
      let restored = 0;
      const fetch: ModEntry[] = [];
      const stuck: string[] = [];
      // one that came back beside another copy is a mod of its own, on or off as its folder says
      const states: ModState[] = [];
      const here = (m: ModEntry) => { const s = was.get(m.id); restored++; if (s && ids.get(m.id) === m.id) states.push(s); };
      for (const m of back) {
        // an Undo that stopped partway goes on with the rest
        if (have.has(ids.get(m.id)!)) { here(m); continue; }
        const tr = trash.find((x) => x.modId === ids.get(m.id));
        if (tr) {
          const ch = await library.trashRestore(tr.id);
          publish(game, ch);
          if (ch.changed[0]) ids.set(m.id, ch.changed[0].id);
          here(m);
        }
        // its files are gone by now (Keep removed mods' files is off): download it again, its settings come back
        else if (m.source) fetch.push(m);
        else stuck.push(m.name);
      }
      // a skin that showed in game shows again
      if (states.length) await putStates(game, { mods: states });
      // only what went into the queue is counted: a mod whose page has no file left, or a download that couldn't be
      // queued, is said apart
      rows = [];
      let failed = 0, firstError: unknown = null;
      const noFile: string[] = [];
      for (const m of fetch) {
        try {
          const row = await queueLatest(game, m.source!.modId, undefined, m.source!.fileName);
          if (!row) { noFile.push(m.name); continue; }
          rows.push(row.id);
          if (was.has(m.id)) awaited.set(m.id, { row: row.id, was: was.get(m.id)! });
        } catch (e) { if (!failed++) firstError = e; }
      }
      const namesOf = (list: string[]) => {
        const first = list.slice(0, 3).join(", ");
        return list.length > 3 ? t("{names}, and {n} more", { names: first, n: list.length - 3 }) : first;
      };
      const never = [
        noFile.length && t("Couldn't find a file of {names} on GameBanana", { names: namesOf(noFile) }),
        stuck.length === 1 && (binned ? t("Couldn't bring back {names}. There's no GameBanana link, but the files are in the Recycle Bin", { names: stuck[0]! })
          : t("Couldn't bring back {names}. The files were deleted and there's no GameBanana link", { names: stuck[0]! })),
        stuck.length > 1 && (binned ? t("Couldn't bring back {names}. They have no GameBanana link, but their files are in the Recycle Bin", { names: namesOf(stuck) })
          : t("Couldn't bring back {names}. Their files were deleted and they have no GameBanana link", { names: namesOf(stuck) })),
      ].filter((x): x is string => !!x);
      // nothing came back, so there is nothing to redo: it can be tried again, or never works
      if (!restored && !rows.length) throw failed ? firstError : new Gone(stops(never));
      if (rows.length) toast(tn(rows.length, "Downloading {n} mod again. Settings come back when they install", "Downloading {n} mods again. Settings come back when they install"), false, showDownloads());
      for (const why of never) toast(why, true);
      if (failed) toast(tn(failed, "Couldn't download {n} mod again: {error}", "Couldn't download {n} mods again: {error}", { error: errorText(firstError) }), true);
    },
    redo: async () => {
      for (const m of back) awaited.delete(m.id);
      // the downloads Undo started stop, and the ones that are in go again
      for (const i of (await queue.get()).items) {
        if (rows.includes(i.id) && i.state !== "done" && i.state !== "failed" && i.state !== "cancelled") await queue.cancel(i.id);
      }
      const have = await idsHere();
      const now = [...ids.values()].filter((id) => have.has(id));
      if (now.length) publish(game, await library.remove(game, now));
    },
  }, stay > 0);
  if (stay) toastUndo(entry, tn(stay, "Removed {all} mods. Undo can't bring back {n}, which isn't on GameBanana", "Removed {all} mods. Undo can't bring back {n}, which aren't on GameBanana", { all: gone.length }));
  return change;
}
