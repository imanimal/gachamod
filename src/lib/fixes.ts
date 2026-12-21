// Mod fixes: game updates change the hashes and buffer layouts mods target, and the community publishes fixers
// (scripts that rewrite a mod's .ini). The app keeps the fixers' hash tables, knows which hashes a game update broke,
// flags installed mods that still use them and fixes them in one click (with a backup and Undo). A mod that needs
// more than a hash swap (a buffer rewrite) gets the fixer the data names: gachamod downloads it from GameBanana or
// GitHub and runs it on that mod, with a backup and Undo per mod. Owner: FIXES area.
// Rust: crates/gacha-core/src/fixes.rs, fixers.rs.
import { useEffect, useMemo, useSyncExternalStore } from "react";
import { backups, errorText, fixers as fixersApi, fixes as fixesApi, library, type FixAll, type FixTried, type FixerFile, type FixerRun, type GameId, type ModBackup, type ModHealthRow, type ToolLink } from "./api";
import { gbToolId, newestFile, toolPage, type GbFile } from "./gamebanana";
import { linkToast, record, undo, useHistory, type Entry } from "./history";
import { jsonPref, pref } from "./prefs";
import { currentRoute, emitApp, go, onApp } from "./store";
import { viewMod } from "./toastGo";
import { timeAgo } from "../ui/kit";
import { stops, t, tb, tn } from "./i18n";
import { toast } from "../ui/toast";
import { holdsPref, useHolds } from "./holds";

export interface ModHealth {
  /** "broken": uses hashes a game update changed and a fix is known; "unfixable": broken and gachamod can't fix it
   *  (`tool` can); "fixed": the app fixed it; "ok": nothing known wrong. Mods missing from the map are "ok". */
  status: "broken" | "unfixable" | "fixed" | "ok";
  /** One line each, plain words ("Uses Ellen's hair hash from before 2.0"). */
  reasons: string[];
  /** The game version the broken hashes come from, when known ("1.7"). */
  since?: string | null;
  /** The fixer to run by hand for an "unfixable" mod. */
  tool?: ToolLink | null;
  /** Hash lines a fix changes. */
  swaps?: number;
  /** The game changed the model itself, so no fixer can repair the mod: it needs an update from its author. */
  needsAuthor?: boolean;
  /** The last fixer run on it that left it broken. */
  tried?: FixTried | null;
  /** The fix it gets was checked: reviewed hash data, or a fixer tested on a real mod (fixes.rs). False: it is only a
   *  possible fix, never the main or automatic action, with Undo right where it was made. */
  reviewed?: boolean;
}

type Tried = Pick<ModHealth, "tried" | "needsAuthor" | "reviewed">;
/** A fixer's name without what the fix data adds in brackets ("ZZZ Mod Fixer"). */
export const fixerName = (tool: string) => tool.replace(/\s*\(.*$/, "").replace(/[\s!.?]+$/, "") || tool;
const short = fixerName;
/** What a mod most likely needs when a fixer didn't repair it. */
const NEEDS = t("It likely needs an update from the author, or a fix posted for this mod");

/** The fix button's words. Nothing is promised, a fix nobody checked is only a possible one, and after a run that
 *  didn't help it is a retry. `busy`: the mod is being fixed now. */
export const fixLabel = (h: Tried, busy?: boolean) =>
  (busy ? t("Fixing") : h.tried ? t("Try again") : h.reviewed === false ? t("Possible fix") : t("Attempt fix"));

/** The line beside a possible fix: nobody checked it, and Undo is there if it goes wrong. */
export const possibleFixNote = () => t("Not tested on this mod yet. If it goes wrong, Undo puts the files back");

// ── fixes just made, with their Undo where they were made ──

/** A fix made this session, for the Undo beside where it was made. `key` tells fixes of one mod apart: "health" for
 *  a game update fix, "lint:..." for a problem in its files. `name`: the mod's, for the Problems tab's search. */
export interface MadeFix { key: string; name: string; label: string; possible: boolean; entry: Entry }
const made = new Map<string, MadeFix[]>();
let madeTick = 0;
const madeKey = (game: GameId, modId: string) => `${game}:${modId}`;

/** Remember a fix made on one mod, so its place keeps an Undo after the problem it fixed is gone. */
export function noteFix(game: GameId, modId: string, fix: MadeFix) {
  made.set(madeKey(game, modId), [...(made.get(madeKey(game, modId)) ?? []).filter((x) => x.key !== fix.key), fix]);
  madeTick++;
  notify();
}

/** The fixes made on a mod that can still be undone. */
export const madeFixesNow = (game: GameId, modId: string): MadeFix[] =>
  (made.get(madeKey(game, modId)) ?? []).filter((x) => x.entry.state === "done");

/** Every mod of a game with fixes made this session that can still be undone, for "Fixed" on the Problems tab. */
export function madeFixesIn(game: GameId): Array<{ modId: string; fixes: MadeFix[] }> {
  const out: Array<{ modId: string; fixes: MadeFix[] }> = [];
  for (const k of made.keys()) {
    if (!k.startsWith(`${game}:`)) continue;
    const modId = k.slice(game.length + 1);
    const fixes = madeFixesNow(game, modId);
    if (fixes.length) out.push({ modId, fixes });
  }
  return out;
}

/** Re-renders when a fix is made, undone or redone; read madeFixesNow after. */
export function useMadeFixes(): number {
  useHistory();
  return useSyncExternalStore(subscribe, () => madeTick);
}

/** A mod that is still broken after a fixer ran on it: what the fixer did, and what the mod likely needs. */
export function triedNote(h: Tried): string | null {
  const run = h.tried;
  if (!run) return null;
  const p = { tool: short(run.tool), when: timeAgo(run.at) };
  const did = run.changed
    ? tn(run.changed, "{tool} changed {n} file {when} and the mod is still broken", "{tool} changed {n} files {when} and the mod is still broken", p)
    : t("{tool} ran {when} and changed no files in this mod", p);
  return h.needsAuthor ? did : t("{note}. {needs}", { note: did, needs: NEEDS });
}

const EMPTY = new Map<string, ModHealth>();
const NO_ROWS: ModHealthRow[] = [];
const maps = new Map<GameId, Map<string, ModHealth>>();
const lists = new Map<GameId, ModHealthRow[]>();
const loading = new Map<GameId, Promise<void>>();
const subs = new Set<() => void>();
const notify = () => subs.forEach((f) => f());
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

const queued = new Map<GameId, Promise<void>>();
const checkFailed = new Map<GameId, unknown>();

/** Check a game's mods again. Errors stay quiet: health is a hint, not something to interrupt for. `fresh` is for
 *  after a change to the mods: a check already running may have read them before the change, so one more runs
 *  once it is done (shared by everyone who asked meanwhile). */
export function reloadHealth(game: GameId, fresh = false): Promise<void> {
  const busy = loading.get(game);
  if (busy && !fresh) return busy;
  if (busy) {
    let next = queued.get(game);
    if (!next) {
      next = busy.then(() => { queued.delete(game); return reloadHealth(game); });
      queued.set(game, next);
    }
    return next;
  }
  const p = fixesApi.health(game).then((rows) => {
    checkFailed.delete(game);
    lists.set(game, rows);
    maps.set(game, new Map(rows.map((r) => [r.modId, { status: r.status, reasons: r.reasons.map((x) => tb(x)), since: r.since, tool: r.tool, swaps: r.swaps, needsAuthor: r.needsAuthor, tried: r.tried, reviewed: r.reviewed }])));
    notify();
    healthListeners.forEach((f) => f(game, rows));
  }).catch((e) => { checkFailed.set(game, e); }).finally(() => { loading.delete(game); notify(); });
  loading.set(game, p);
  notify();
  return p;
}

/** Whether a check of the game's mods is running or waiting to run (Check again under Fixes in Mods > Problems). */
export function useCheckingHealth(game: GameId): boolean {
  return useSyncExternalStore(subscribe, () => loading.has(game) || queued.has(game));
}

/** Check again because someone asked: a check that fails says so, since an unchanged list would read as "all fine". */
export async function checkHealth(game: GameId): Promise<void> {
  await reloadHealth(game, true);
  const e = checkFailed.get(game);
  if (e) toast(t("Couldn't check the mods: {error}", { error: errorText(e) }), true);
}

// a scan, an install or an undo changed a game's mods: check that game again (once things settle)
const timers = new Map<GameId, number>();
onApp((e) => {
  if (e.type !== "library-refresh" || !maps.has(e.game)) return;
  clearTimeout(timers.get(e.game));
  timers.set(e.game, window.setTimeout(() => void reloadHealth(e.game, true), 700));
});

/** Off mutes the broken-mod warnings: mod cards and a mod's details stop showing them, and the Fixes panel (Mods >
 *  Problems) folds its list away. The Mute button there and Settings > Mods a game update broke share it. */
export const fixWarningsPref = pref<boolean>("fixes.warn", true, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));

// ── dead ends: broken mods no fix here will help ──

/** A broken mod nothing in gachamod is likely to fix: the game changed its model, no fixer is known for it, or its
 *  fixer already ran and left it broken. It needs an update from its author. */
export const isDeadEnd = (h: Pick<ModHealth, "status" | "needsAuthor" | "tool" | "tried">) =>
  h.status === "unfixable" && (!!h.needsAuthor || !h.tool || !!h.tried);

/** Mutes from before holds.ts, per game, as "<modId>#<what's wrong>". Read once to move them into holds. */
const mutedPref = jsonPref<Record<string, string[]>>("fixes.muted", {});
let moved = false;
/** Old mutes become waits for an update (holds.ts), which take the mod's version the next time the list loads. */
async function moveMutes() {
  if (moved) return;
  moved = true;
  await Promise.all([mutedPref.ready, holdsPref.ready]);
  const old = mutedPref.get();
  if (!Object.values(old).some((l) => l.length)) return;
  const all = { ...holdsPref.get() };
  for (const [game, keys] of Object.entries(old)) {
    const mine = { ...(all[game] ?? {}) };
    for (const k of keys) { const id = k.split("#")[0]!; mine[id] ??= { kind: "update", at: Date.now() }; }
    all[game] = mine;
  }
  await holdsPref.set(all);
  await mutedPref.set({});
}
/** Turn off and mute dead ends as soon as a check finds them. Off by default. */
export const autoMutePref = pref<boolean>("fixes.autoMute", false, (r) => (r === "1" ? true : r === "0" ? false : undefined), (v) => (v ? "1" : "0"));


/** Called after each check with the game's rows (tools/deadEnds.ts turns dead ends off when autoMutePref is on). */
const healthListeners = new Set<(game: GameId, rows: ModHealthRow[]) => void>();
export function onHealth(f: (game: GameId, rows: ModHealthRow[]) => void) { healthListeners.add(f); return () => { healthListeners.delete(f); }; }

/** Health of every installed mod of a game, keyed by mod id. Updates when a scan or fix finishes. Empty while the
 *  warnings are muted, and leaves out the mods whose problems were set aside (holds.ts). */
export function useModHealth(game: GameId | null | undefined): Map<string, ModHealth> {
  const warn = fixWarningsPref.use();
  const holds = useHolds(game);
  const map = useSyncExternalStore(subscribe, () => (game && warn ? maps.get(game) ?? EMPTY : EMPTY));
  useEffect(() => { if (game && warn && !maps.has(game)) void reloadHealth(game); }, [game, warn]);
  useEffect(() => { void moveMutes(); }, []);
  return useMemo(() => {
    if (!game || !Object.keys(holds).length) return map;
    return new Map([...map].filter(([id]) => !holds[id]));
  }, [map, holds, game]);
}

/** The mods a game update broke (and the ones gachamod fixed), with their names, for the Fixes panel. null until the
 *  first check is done. */
export function useHealthRows(game: GameId): ModHealthRow[] | null {
  const rows = useSyncExternalStore(subscribe, () => (maps.has(game) ? lists.get(game) ?? NO_ROWS : null));
  useEffect(() => { if (!maps.has(game)) void reloadHealth(game); }, [game]);
  return rows;
}

/** Why the last check of a game's mods failed, or null once one works. The Fixes panel says it in place of the list
 *  while no check has worked yet, so a failed first check doesn't wait forever. */
export function useHealthError(game: GameId): string | null {
  const e = useSyncExternalStore(subscribe, () => (checkFailed.has(game) ? checkFailed.get(game) ?? "" : null));
  return useMemo(() => (e === null ? null : errorText(e)), [e]);
}

/** Mods a game update broke that are on and not set aside (holds.ts), for the red count on Mods: only the ones the
 *  Fixes panel draws as broken (they need a fixer or the author). Old hashes gachamod can swap itself show as a
 *  warning there, and a warning never adds to a badge. Empty while the warnings are muted, null until the first check is done. */
export function useBrokenOn(game: GameId | null | undefined): string[] | null {
  const warn = fixWarningsPref.use();
  const holds = useHolds(game);
  const rows = useSyncExternalStore(subscribe, () => (game && maps.has(game) ? lists.get(game) ?? NO_ROWS : null));
  useEffect(() => { if (game && warn && !maps.has(game)) void reloadHealth(game); }, [game, warn]);
  return useMemo(() => {
    if (!rows) return null;
    if (!warn) return [];
    return rows.filter((r) => r.enabled && r.status === "unfixable" && !holds[r.modId]).map((r) => r.modId);
  }, [rows, warn, holds]);
}

/** The last known health of a game's mods (for menus and panels outside React's tree). */
export const healthNow = (game: GameId) => maps.get(game) ?? EMPTY;

/** Record fixes so Undo restores every changed mod (and Redo makes the fixes again). Quiet: the run's own toast
 *  carries the Undo button. */
function recordFixes(game: GameId, label: string, brief: string | undefined, changed: ModBackup[]) {
  let next = changed.slice();
  const flip = async () => {
    const out: ModBackup[] = [];
    let failed: unknown = null;
    for (const c of next) {
      try { out.push({ ...c, backup: await backups.restore(c.backup.id) }); } catch (e) { failed ??= e; out.push(c); }
    }
    next = out;
    emitApp({ type: "library-refresh", game });
    void reloadHealth(game, true);
    if (failed) throw failed;
  };
  return record({ label, brief, undo: flip, redo: flip }, true);
}

const VIEW_FIXES = { label: t("View in Fixes"), run: () => go({ view: "library", tab: "problems", section: "fixes" }) };

/** Why a fix run left mods alone, each reason once ("The mod's folder isn't there any more"). Only a single mod's
 *  toast shows it, so it names no mods. */
function skippedNote(r: FixAll): string {
  if (!r.skipped.length) return "";
  const parts = [...new Set(r.skipped.map((s) => tb(s.reason)))];
  return parts.length > 3
    ? tn(parts.length - 3, "{notes}. And {n} more reason", "{notes}. And {n} more reasons", { notes: stops(parts.slice(0, 3)) })
    : stops(parts);
}

/** Try to fix these mods: outdated hashes are swapped here, and a mod that needs more gets its fixer run on it.
 *  Resolves to how many were changed. The whole run is one Undo step and one toast. A fixer that leaves a mod broken
 *  is remembered (health's `tried`), and the mod can always be tried again. `byHand`: the player started this fix on
 *  the one mod, so it runs even when the mod is excluded from automatic fixes. Any other run leaves those mods out. */
export async function fixMods(game: GameId, ids: string[], byHand = ids.length === 1): Promise<number> {
  if (!ids.length) return 0;
  if (!maps.has(game)) await reloadHealth(game);
  const health = healthNow(game);
  // read now, not from a list on screen: a mod excluded a moment ago is never changed
  let excluded: ReadonlySet<string>;
  try { excluded = new Set((await library.list(game)).filter((m) => m.noAutoFix).map((m) => m.id)); } catch (e) { toast(errorText(e), true); return 0; }
  const hand = byHand && ids.length === 1 ? ids[0] : undefined;
  const left = hand ? 0 : ids.filter((id) => excluded.has(id)).length;
  const leftLine = left ? tn(left, "Left out {n} mod excluded from automatic fixes", "Left out {n} mods excluded from automatic fixes") : null;
  if (left) ids = ids.filter((id) => !excluded.has(id));
  if (!ids.length) { toast(leftLine!); return 0; }
  // a mod being fixed already (asked twice) is left to that run
  const asked = ids.length;
  ids = ids.filter((id) => !fixerBusy.has(`mod:${id}`));
  if (!ids.length) { toast(asked === 1 ? t("That mod is being fixed already") : t("Those mods are being fixed already")); return 0; }
  const needFixer = ids.filter((id) => health.get(id)?.status === "unfixable" && health.get(id)?.tool);
  const swap = ids.filter((id) => !needFixer.includes(id));
  const out: FixOutcome = { changed: [], notes: [], errors: [], untouched: 0, skipped: [], also: [], putBack: 0, unsaved: 0 };
  // every mod in the run reads as being fixed (useFixerBusy's "mod:<id>") until the check after it, so its fix button
  // can't start it again meanwhile. `held` gains the mods a fixer's window goes through too
  const held = [...ids];
  setBusyMods(held, true);
  try {
    if (swap.length) await swapHashes(game, swap, out);
    if (needFixer.length) await runFixers(game, needFixer.map((id) => ({ modId: id, tool: health.get(id)!.tool! })), out, held, excluded, hand);
    if (out.changed.length || out.also.length || out.putBack) emitApp({ type: "library-refresh", game });
    await reloadHealth(game, true);
  } finally {
    setBusyMods(held, false);
  }
  const after = healthNow(game);
  // the check after the fix failed: the health is from before it, so nothing is known about the changed mods
  const checkError = checkFailed.has(game) ? errorText(checkFailed.get(game)) : null;
  const still = (id: string) => ["broken", "unfixable"].includes(after.get(id)?.status ?? "");
  const changed = out.changed.map((c) => c.b);
  const fixedN = checkError ? 0 : out.changed.filter((c) => !still(c.b.modId)).length;
  const stillN = (checkError ? 0 : out.changed.length - fixedN) + out.untouched;
  const skippedN = out.skipped.length;
  // what a fixer's window did to mods outside the run, and the mods left out of it
  const alsoLine = out.also.length ? tn(out.also.length, "The fixer also changed {n} other mod", "The fixer also changed {n} other mods") : null;
  const extra = [
    alsoLine,
    out.putBack ? tn(out.putBack, "Put back {n} excluded mod the fixer changed", "Put back {n} excluded mods the fixer changed") : null,
    out.unsaved ? tn(out.unsaved, "The fixer changed {n} file gachamod had no copy of, so Undo can't put it back", "The fixer changed {n} files gachamod had no copy of, so Undo can't put them back") : null,
    leftLine,
  ].filter((x): x is string => !!x);
  const undoable = [...changed, ...out.also];
  let entry: ReturnType<typeof recordFixes> | null = null;
  if (!changed.length && alsoLine) entry = recordFixes(game, alsoLine, alsoLine, undoable);
  else if (changed.length) {
    const one = out.changed.length === 1 ? out.changed[0]! : null;
    const label = one
      ? (one.tool
        ? (checkError || still(one.b.modId) ? t("Ran {tool} on {name}", { tool: one.tool, name: one.b.name }) : t("Fixed {name} with {tool}", { tool: one.tool, name: one.b.name }))
        : checkError ? t("Swapped the outdated hashes in {name}", { name: one.b.name }) : t("Fixed {name} for the game update", { name: one.b.name }))
      : !checkError && fixedN === changed.length
        ? tn(changed.length, "Fixed {n} mod for the game update", "Fixed {n} mods for the game update")
        : tn(changed.length, "Tried to fix {n} mod", "Tried to fix {n} mods");
    const brief = one ? (one.tool && (checkError || still(one.b.modId)) ? t("Ran the fixer on the mod") : checkError ? t("Swapped the outdated hashes") : t("Fixed the mod")) : undefined;
    entry = recordFixes(game, label, brief, undoable);
    // a fix started on one mod keeps its Undo there (the drawer, its row under Fixes) once the mod reads as fixed
    if (ids.length === 1 && out.changed.some((c) => c.b.modId === ids[0])) {
      noteFix(game, ids[0]!, { key: "health", name: out.changed.find((c) => c.b.modId === ids[0])!.b.name, label, possible: health.get(ids[0]!)?.reviewed === false, entry });
    }
  }
  // one toast: a single mod gets its own story, several get a count and the way to the list
  const lines: string[] = [];
  // no way to where the user is already: the Fixes list, or the details of the one mod
  const r = currentRoute();
  let view: { label: string; run: () => void } | undefined = r.view === "library" && r.tab === "problems" ? undefined : VIEW_FIXES;
  if (ids.length === 1) {
    const id = ids[0]!;
    const c = out.changed.find((x) => x.b.modId === id);
    if (c && checkError) lines.push(t("Changed the mod's files, but couldn't check it after: {error}", { error: checkError }));
    else if (c && !still(id)) lines.push(t("Fixed the mod"));
    else if (c) {
      const did = c.tool
        ? tn(c.files ?? 1, "The fixer changed {n} file and the mod is still broken", "The fixer changed {n} files and the mod is still broken")
        : t("Swapped the outdated hashes and the mod is still broken");
      lines.push(t("{note}. {needs}", { note: did, needs: NEEDS }));
    }
    lines.push(...out.notes, ...extra, ...out.errors);
    view = viewMod(game, id);
  } else {
    if (checkError && changed.length) {
      lines.push(tn(changed.length, "Changed {n} mod, but couldn't check it after: {error}", "Changed {n} mods, but couldn't check them after: {error}", { error: checkError }));
    }
    const fixedLine = tn(fixedN, "Fixed {n} mod", "Fixed {n} mods"), stillLine = tn(stillN, "{n} still broken", "{n} still broken");
    if (fixedN && stillN) lines.push(t("{fixed}, {still}", { fixed: fixedLine, still: stillLine }));
    else if (fixedN) lines.push(fixedLine);
    else if (stillN) lines.push(stillLine);
    if (skippedN) lines.push(skippedLine(out.skipped));
    lines.push(...extra, ...out.errors);
  }
  if (!lines.length) { lines.push(t("Nothing there could be fixed automatically")); view = undefined; }
  // the toast's Undo is the entry's: undoing from anywhere turns this toast into Redo
  let tid = 0;
  const undoRun = entry && { label: t("Undo"), run: () => { void undo(entry, tid); } };
  const bad = !fixedN && (stillN > 0 || skippedN > 0 || out.errors.length > 0 || !!checkError);
  tid = toast(undoable.length ? t("{text}. Undo puts the files back", { text: stops(lines) }) : stops(lines), bad, view ?? undoRun ?? undefined, view && undoRun ? undoRun : undefined);
  if (entry) linkToast(entry, tid);
  return changed.length;
}

/** What one Attempt fix did, gathered for its one Undo step and one toast. */
interface FixOutcome {
  /** Mods that changed, with the fixer's name when one ran. */
  changed: Array<{ b: ModBackup; tool?: string; files?: number }>;
  /** Plain lines about mods left as they were, for a single mod's toast. */
  notes: string[];
  /** What went wrong getting or running a fixer. */
  errors: string[];
  /** Mods asked about that nothing changed. */
  untouched: number;
  /** Mods the backend left alone, with why (a file in use, the folder gone). Not counted as still broken. */
  skipped: FixAll["skipped"];
  /** Other mods a fixer's window changed while it went through the whole Mods folder. Undo puts them back too. */
  also: ModBackup[];
  /** Mods excluded from automatic fixes that a fixer's window changed, put back right after. */
  putBack: number;
  /** Files a fixer's window changed in other mods that gachamod had no copy of. */
  unsaved: number;
}

async function swapHashes(game: GameId, ids: string[], out: FixOutcome) {
  let r: FixAll;
  try { r = await fixesApi.apply(game, ids); } catch (e) { out.errors.push(errorText(e)); return; }
  for (const b of r.changed) out.changed.push({ b });
  if (r.skipped.length) { out.notes.push(skippedNote(r)); out.skipped.push(...r.skipped); }
}

/** Several mods' toast: the skipped ones, up to three by name with why, then a count. */
function skippedLine(skipped: FixAll["skipped"]): string {
  const why = stops([...skipped.slice(0, 3).map((s) => t("{name}: {error}", { name: s.name, error: tb(s.reason) })),
    ...(skipped.length > 3 ? [tn(skipped.length - 3, "And {n} more", "And {n} more")] : [])]);
  return tn(skipped.length, "Skipped {n} mod. {why}", "Skipped {n} mods. {why}", { why });
}

// ── fixers downloaded from GameBanana ──

const NO_FILES: FixerFile[] = [];
const fixerLists = new Map<GameId, FixerFile[]>();
const fixerLoading = new Set<GameId>();
/** "tool:<id>" and "file:<id>" while a download runs, "remove:<id>" while one is deleted, "mod:<id>" while a mod is
 *  being fixed (hash swap or fixer), "waiting" while a fixer's window is watched. */
let fixerBusy: ReadonlySet<string> = new Set();
const setBusy = (key: string, on: boolean) => {
  const next = new Set(fixerBusy);
  if (on) next.add(key); else next.delete(key);
  fixerBusy = next;
  notify();
};
const setBusyMods = (ids: string[], on: boolean) => {
  if (!ids.length) return;
  const next = new Set(fixerBusy);
  for (const id of ids) { if (on) next.add(`mod:${id}`); else next.delete(`mod:${id}`); }
  fixerBusy = next;
  notify();
};

function loadFixers(game: GameId) {
  if (fixerLoading.has(game)) return;
  fixerLoading.add(game);
  fixersApi.list(game).then((l) => { fixerLists.set(game, l); notify(); }).catch(() => {}).finally(() => fixerLoading.delete(game));
}

/** The fixer files downloaded for a game. */
export function useFixerFiles(game: GameId | null | undefined): FixerFile[] {
  const list = useSyncExternalStore(subscribe, () => (game ? fixerLists.get(game) ?? NO_FILES : NO_FILES));
  useEffect(() => { if (game && !fixerLists.has(game)) loadFixers(game); }, [game]);
  return list;
}

/** Downloads and fixes running now ("tool:<id>", "file:<id>", "mod:<id>", "waiting"). */
export function useFixerBusy(): ReadonlySet<string> {
  return useSyncExternalStore(subscribe, () => fixerBusy);
}

/** Whether a mod is being fixed now, for menus built outside React's tree. */
export const fixingNow = (modId: string) => fixerBusy.has(`mod:${modId}`);

/** Download one file of a GameBanana tool into the fixers folder, and say so in a toast. */
export async function downloadFixer(game: GameId, tool: { id: number; name: string }, file: GbFile): Promise<FixerFile | null> {
  const key = `file:${file.id}`;
  if (fixerBusy.has(key)) return null;
  setBusy(key, true);
  try {
    const f = await fixersApi.download(game, { toolId: tool.id, fileId: file.id, tool: tool.name, file: file.name, url: file.downloadUrl, md5: file.md5 });
    fixerLists.set(game, [...(fixerLists.get(game) ?? []).filter((x) => x.fileId !== f.fileId), f]);
    toast(t("Downloaded the fixer"));
    return f;
  } catch (e) {
    toast(errorText(e), true);
    return null;
  } finally {
    setBusy(key, false);
  }
}

/** Delete a downloaded fixer's folder, and say so in a toast. A mod that needs it downloads it again. */
export async function removeFixer(game: GameId, f: FixerFile): Promise<void> {
  const key = `remove:${f.fileId}`;
  if (fixerBusy.has(key)) return;
  setBusy(key, true);
  try {
    await fixersApi.remove(game, f.fileId);
    fixerLists.set(game, (fixerLists.get(game) ?? []).filter((x) => x.fileId !== f.fileId));
    notify();
    toast(t("Deleted {tool}. It's downloaded again when a mod needs it", { tool: f.tool }));
  } catch (e) {
    toast(errorText(e), true);
  } finally {
    setBusy(key, false);
  }
}

/** Download a tool's newest file (the one-click Download in the Fixes panel). */
export async function downloadNewestFixer(game: GameId, toolId: number): Promise<FixerFile | null> {
  const key = `tool:${toolId}`;
  if (fixerBusy.has(key)) return null;
  setBusy(key, true);
  try {
    const tool = await toolPage(toolId);
    const file = tool && newestFile(tool);
    if (!tool || !file) { toast(tool ? t("{name} has no file to download on GameBanana", { name: tool.name }) : t("GameBanana didn't send this fixer's page"), true); return null; }
    return await downloadFixer(game, tool, file);
  } catch (e) {
    toast(errorText(e), true);
    return null;
  } finally {
    setBusy(key, false);
  }
}

// ── running a fixer on the mods that need it ──

/** The fixer a link names, ready to run: GameBanana's newest file for the tool (once GameBanana's virus check passed
 *  it), or the newest release of a GitHub project. A copy already downloaded is used when it's still the newest. */
async function getFixer(game: GameId, tool: ToolLink): Promise<FixerFile> {
  const id = gbToolId(tool.url);
  let f: FixerFile;
  if (id === null) {
    f = await fixersApi.github(game, tool.url, tool.name);
  } else {
    const page = await toolPage(id);
    const file = page && newestFile(page);
    if (!page || !file) throw new Error(page ? t("GameBanana has no file for {name}", { name: tool.name }) : t("GameBanana didn't send {name}'s page", { name: tool.name }));
    if (file.analysis === "pending") throw new Error(t("GameBanana is still checking {name}'s newest file for viruses. Try again in a few minutes", { name: tool.name }));
    if (file.analysis && file.analysis !== "clean") throw new Error(t("GameBanana's virus check flagged {name}'s newest file, so gachamod won't run it", { name: tool.name }));
    const have = (fixerLists.get(game) ?? (await fixersApi.list(game))).find((x) => x.fileId === file.id);
    f = have ?? await fixersApi.download(game, { toolId: id, fileId: file.id, tool: page.name || tool.name, file: file.name, url: file.downloadUrl, md5: file.md5 });
  }
  fixerLists.set(game, [...(fixerLists.get(game) ?? []).filter((x) => x.fileId !== f.fileId), f]);
  notify();
  return f;
}

/** A fixer's window is being watched (useFixerBusy has "waiting"): stop, and go by what it changed so far. */
export const stopWaiting = () => { void fixersApi.stopWaiting().catch(() => {}); };

/** Run the fixer each mod needs on it, adding what happened to `out`. The mods asked about are marked busy by
 *  fixMods; others a fixer's window goes through are marked here and added to `held`, which fixMods clears. Mods in
 *  `excluded` never join a window's run unless asked about, and only `hand` (a fix started on that one mod) runs on
 *  an excluded one. */
async function runFixers(game: GameId, rows: Array<{ modId: string; tool: ToolLink }>, out: FixOutcome, held: string[], excluded: ReadonlySet<string>, hand: string | undefined) {
  const byTool = new Map<string, { tool: ToolLink; ids: string[] }>();
  for (const r of rows) byTool.set(r.tool.url, { tool: r.tool, ids: [...(byTool.get(r.tool.url)?.ids ?? []), r.modId] });
  /** `quiet`: a mod nobody asked about that the fixer's one run covered too. Its result shows on the mod, not in a toast. */
  const done: Array<{ run: FixerRun; tool: string; quiet?: boolean }> = [];
  const named = short;
  for (const { tool, ids } of byTool.values()) {
    let f: FixerFile;
    try { f = await getFixer(game, tool); } catch (e) { out.errors.push(t("Couldn't get {name}: {error}", { name: tool.name, error: errorText(e) })); out.untouched += ids.length; continue; }
    if (f.window) {
      // it opens its own window and goes through the whole Mods folder there: one run covers every mod that
      // needs it, so the window doesn't come back for each of them
      const rest = [...healthNow(game)].filter(([id, h]) => h.status === "unfixable" && h.tool?.url === tool.url && !ids.includes(id) && !excluded.has(id) && !fixerBusy.has(`mod:${id}`)).map(([id]) => id);
      setBusyMods(rest, true);
      held.push(...rest);
      setBusy("waiting", true);
      toast(t("The fixer opened in another window. Run it there. You don't need to close it"), false, { label: t("Stop waiting"), run: stopWaiting });
      try {
        const runs = await fixersApi.runAll(game, f.fileId, [...ids, ...rest], hand);
        for (const run of runs) done.push({ run, tool: named(f.tool), quiet: !ids.includes(run.modId) });
      } catch (e) { out.errors.push(errorText(e)); }
      finally { setBusy("waiting", false); }
      continue;
    }
    for (const id of ids) {
      try { done.push({ run: await fixersApi.run(game, f.fileId, id), tool: named(f.tool) }); }
      catch (e) { out.errors.push(errorText(e)); out.untouched++; }
    }
  }
  for (const { run: r, tool, quiet } of done) {
    out.unsaved += r.unsaved ?? 0;
    // the window changed a mod outside the run: an excluded one is put back already, any other undoes with the run
    if (r.putBack) { out.putBack++; continue; }
    if (r.other) { if (r.backup) out.also.push({ modId: r.modId, name: r.name, backup: r.backup }); continue; }
    if (r.backup) { out.changed.push({ b: { modId: r.modId, name: r.name, backup: r.backup }, tool, files: r.changed }); continue; }
    if (quiet) continue;
    out.untouched++;
    // notes show only in a single mod's toast, so they name neither the mod nor the fixer
    out.notes.push(r.stopped
      ? t("The fixer was still running after 2 minutes, so gachamod stopped it. It changed no files")
      : t("{note}. {needs}", { note: t("The fixer changed no files in the mod"), needs: NEEDS }));
  }
}
