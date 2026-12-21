// The library's data for the screens that show mods (Mods and its character pages): the list at once, a scan when the last one
// is older than 30 seconds (only the first one each session while Mods folders are watched: the backend rescans a
// folder when it changes and sends library-changed), re-lists on backend and app events, and changes from actions
// applied in place.
// Owner: LIBRARY area.
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { errorKind, errorText, library, type GameId, type ModChange, type ModEntry } from "../../lib/api";
import { held } from "../../lib/tauri";
import { lookForUpdates, queueLatest, type UpdateCheck } from "../../lib/gamebanana";
import { noteMods, onApp, recountMods } from "../../lib/store";
import { oneAtATime } from "../../lib/rerun";
import { scanMods, scanningMods, scanStartedBy, scannedAt, scanFresh, useScanning } from "../../lib/scan";
import { record, undo } from "../../lib/history";
import { toast } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { stops, t, tn } from "../../lib/i18n";
import { notesText } from "../../lib/notes";
import { autoRescanPref, trashDaysPref, unsourcedPref, watchModsPref } from "../settings/automatic";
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
  return words.every((w) => hay.includes(w));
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
  if (running) return running;
  const p = job().finally(() => { checks.delete(game); busyChanged(); });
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
  listeners.forEach((f) => f(game, change));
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
  useEffect(() => { if (counts) { lastList.set(game, mods); noteMods(game, mods); } }, [counts, game, mods]);
  useEffect(() => {
    if (!counts) return;
    counting.set(game, (counting.get(game) ?? 0) + 1);
    return () => { const n = (counting.get(game) ?? 1) - 1; if (n > 0) counting.set(game, n); else counting.delete(game); };
  }, [counts, game]);

  const fail = useCallback((e: unknown) => {
    const err = { kind: errorKind(e), text: errorText(e) };
    setError(err);
    setLoaded(true);
    // a missing Mods folder is drawn by the screen in place of the list, even when an old list was showing
    if (!showsErrors || (err.kind !== "not_set_up" && listRef.current.length > 0)) toast(err.text, true);
  }, [showsErrors]);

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
          toast(said.text, said.bad, said.bad ? again : undefined);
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
      // a watched Mods folder is scanned by the backend when it changes: only the session's first visit scans here
      if (!scanFresh(game)) void Promise.all([autoRescanPref.ready, watchModsPref.ready]).then(() => {
        if (!live) return;
        if (watchModsPref.get() && scannedAt(game) !== undefined && l.length) setLoaded(true);
        else if (autoRescanPref.get() || !l.length) void rescan(true);
        else setLoaded(true);
      });
      else setLoaded(true);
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

const nameOf = (list: ModEntry[], names = true) => (names && list.length === 1 ? list[0]!.name : count(list.length));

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
const OPTIONS_NOTE = /^Options for .+ come back after you close the game\.?$/;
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
    ...(options ? [tn(options, "The mod's options come back after you close the game", "Options for {n} mods come back after you close the game")] : []),
    ...(hidden ? [t("That skin isn't the one showing in the game")] : []),
    ...(beside ? [tn(beside, "The mod is on next to the skin showing. It doesn't switch in game any more, so the game shows it after it reloads mods",
      "{n} mods are on next to the skins showing. They don't switch in game any more, so the game shows them after it reloads mods")] : []),
    ...rest,
  ];
}

/** What a switch changed besides the mods asked for, counted: "Turned off 1 other mod for this character". */
function othersText(change: ModChange, asked: Set<string>, before: Map<string, boolean>, prior: ModEntry[], sayOffs = true): string[] {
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

/** Put mods back to earlier on/off states (undo). Offs first so the one-skin rule never undoes the ons. */
export async function restoreStates(game: GameId, prior: Map<string, boolean>, ids: string[]) {
  const offs = ids.filter((id) => prior.get(id) === false);
  const ons = ids.filter((id) => prior.get(id) === true);
  if (offs.length) publish(game, await library.setEnabled(game, offs, false));
  if (ons.length) publish(game, await library.setEnabled(game, ons, true));
}

/** Turn mods on or off with an Undo step. `prior` is every mod's state before. A switch shows its own new state, so
 *  only several mods at once, mods it changed besides the ones asked for, and notes get a toast.
 *  `turnOffOthers`: the user's answer about the character's other mods (overlap.ts). `sayOffs` false: the cards of the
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
  record({
    label: notesText([main, ...rest]),
    brief: brief || undefined,
    undo: () => restoreStates(game, before, changedIds),
    redo: async () => { publish(game, await library.setEnabled(game, ids, on, turnOffOthers)); },
  }, !brief);
  return change;
}

/** Turn some mods off and others on as one action with one Undo ("Wear", "Default outfit"). `label` is for the undo
 *  list; the toast says `brief` (no names), or the label when it's left out, plus what changed besides and notes.
 *  `brief` null keeps it quiet unless something else changed. `asked`: the mods the user picked, when that's not every
 *  mod in `ons` and `offs` (Wear picks one; the others it turns off are counted as other mods). */
export async function changeStates(game: GameId, label: string, ons: string[], offs: string[], prior: ModEntry[], brief?: string | null,
  asked: string[] = [...ons, ...offs]): Promise<ModChange> {
  const merged: ModChange = { changed: [], removed: [], notes: [] };
  const add = (c: ModChange) => {
    for (const m of c.changed) { const i = merged.changed.findIndex((x) => x.id === m.id); if (i >= 0) merged.changed[i] = m; else merged.changed.push(m); }
    merged.notes.push(...c.notes);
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
  record({
    label: notesText([label, ...rest]),
    brief: said || undefined,
    undo: () => restoreStates(game, before, changedIds),
    redo: async () => {
      if (offs.length) publish(game, await library.setEnabled(game, offs, false));
      if (ons.length) publish(game, await library.setEnabled(game, ons, true));
    },
  }, !said || failed);
  if (failed) throw error;
  return merged;
}

/** Send mods to the trash with Undo (restores them from the trash, or downloads them again). When the trash keeps no
 *  files, the files of mods with no GameBanana link go to the Recycle Bin, or with "trash.unsourced" at "delete"
 *  they're deleted for good and can't come back, so that is asked first. */
export async function removeMods(game: GameId, list: ModEntry[]): Promise<ModChange> {
  await unsourcedPref.ready;
  const binned = unsourcedPref.get() !== "delete";
  const lost = trashDaysPref.get() > 0 || binned ? [] : list.filter((m) => !m.source);
  if (lost.length && !(await confirmDelete(lost, list.length))) return { changed: [], removed: [], notes: [] };
  const ids = list.map((m) => m.id);
  const change = await library.remove(game, ids);
  publish(game, change);
  if (change.notes.length) toast(notesText(change.notes), true);
  if (!change.removed.length) return change;
  const removedNames = list.filter((m) => change.removed.includes(m.id));
  let gone = change.removed;
  const many = removedNames.length >= 50;
  const entry = record({
    label: t("Removed {mods}", { mods: nameOf(removedNames) }),
    brief: removedNames.length === 1 ? t("Removed the mod") : t("Removed {n} mods", { n: removedNames.length }),
    undo: async () => {
      const trash = await library.trash(game);
      const back: string[] = [];
      const fetch: ModEntry[] = [];
      const stuck: string[] = [];
      for (const id of gone) {
        const tr = trash.find((x) => x.modId === id);
        if (tr) {
          const ch = await library.trashRestore(tr.id);
          publish(game, ch);
          back.push(...ch.changed.map((m) => m.id));
          continue;
        }
        // its files were deleted (Keep removed mods' files is off): download it again, its settings come back
        const m = list.find((x) => x.id === id);
        if (m?.source) fetch.push(m);
        else stuck.push(m?.name ?? id);
      }
      // only what went into the queue is counted: a mod whose page has no file left, or a download that couldn't be
      // queued, is said apart
      let queued = 0, failed = 0, firstError: unknown = null;
      const noFile: string[] = [];
      for (const m of fetch) {
        try { if (await queueLatest(game, m.source!.modId)) queued++; else noFile.push(m.name); }
        catch (e) { if (!failed++) firstError = e; }
      }
      const namesOf = (list: string[]) => {
        const first = list.slice(0, 3).join(", ");
        return list.length > 3 ? t("{names}, and {n} more", { names: first, n: list.length - 3 }) : first;
      };
      if (queued) toast(tn(queued, "Downloading {n} mod again. Settings come back when they install", "Downloading {n} mods again. Settings come back when they install"), false, showDownloads());
      if (noFile.length) toast(t("Couldn't find a file of {names} on GameBanana", { names: namesOf(noFile) }), true);
      if (failed) toast(tn(failed, "Couldn't download {n} mod again: {error}", "Couldn't download {n} mods again: {error}", { error: errorText(firstError) }), true);
      if (stuck.length) {
        const names = namesOf(stuck);
        toast(binned
          ? stuck.length === 1
            ? t("Couldn't bring back {names}. There's no GameBanana link, but the files are in the Recycle Bin", { names })
            : t("Couldn't bring back {names}. They have no GameBanana link, but their files are in the Recycle Bin", { names })
          : stuck.length === 1
            ? t("Couldn't bring back {names}. The files were deleted and there's no GameBanana link", { names })
            : t("Couldn't bring back {names}. Their files were deleted and they have no GameBanana link", { names }), true);
      }
      gone = back;
    },
    redo: async () => {
      const ch = await library.remove(game, gone);
      publish(game, ch);
      gone = ch.removed;
    },
  }, many);
  if (many) toast(t("Removed {n} mods", { n: removedNames.length }), false, { label: t("Undo"), run: () => void undo(entry) });
  return change;
}
