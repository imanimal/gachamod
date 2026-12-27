// Mod fixes: game updates change the hashes and buffer layouts mods target, and the community publishes fixers
// (scripts that rewrite a mod's .ini). The app keeps the fixers' hash tables, knows which hashes a game update broke,
// flags installed mods that still use them and fixes them in one click (with a backup and Undo). A mod that needs
// more than a hash swap (a buffer rewrite) gets the fixer the data names: gachamod downloads it from GameBanana or
// GitHub, asks before it runs for the first time (screens/tools/FixerConfirm.tsx) and runs it on that mod, with a
// backup and Undo per mod. Owner: FIXES area.
// Rust: crates/gacha-core/src/fixes.rs, fixers.rs, fixers/consent.rs.
import { useEffect, useMemo, useSyncExternalStore } from "react";
import { backups, errorText, fixers as fixersApi, fixes as fixesApi, library, type FixAll, type FixTried, type FixerFile, type FixerQuestion, type FixerRun, type FixVotes, type GameId, type ModBackup, type ModHealthRow, type ToolLink } from "./api";
import { fixerFile, gbToolId, toolPage, type GbFile } from "./gamebanana";
import { joins } from "./activity";
import { linkToast, record, undo, useHistory, worked, type Entry } from "./history";
import { jsonPref, pref } from "./prefs";
import { currentGame, currentRoute, emitApp, goIn, onApp } from "./store";
import { viewMod } from "./toastGo";
import { timeAgo } from "../ui/kit";
import { stops, t, tb, tn } from "./i18n";
import { oxford } from "./notes";
import { toast } from "../ui/toast";
import { failedNow, failedPref, isFailed, updateKey } from "./failedFixes";
import { holdsPref, useHolds } from "./holds";
import type { FixerJob, NewFixer } from "../screens/tools/FixerConfirm";

export interface ModHealth {
  /** "broken": uses hashes a game update changed and a fix is known; "unfixable": broken and gachamod can't fix it
   *  (`tool` can); "fixed": the app fixed it; "ok": nothing known wrong. Mods missing from the map are "ok". */
  status: "broken" | "partly" | "unfixable" | "fixed" | "ok";
  /** One line each, plain words ("The mod still points to Ellen's old hair from before 2.0, so that part doesn't show (hash)"). */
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
  /** Changes an earlier gachamod fix got wrong, which a fix takes back. */
  wrong?: number;
  /** Whose hash tables the fix goes by, or went by: named beside it (screens/tools/FixCredits.tsx). */
  credits?: ToolLink[];
  /** The player said this fix doesn't work here (failedFixes.ts): it's one to try again. */
  failed?: boolean;
  /** How the fix went for other players. */
  votes?: FixVotes | null;
}

type Tried = Pick<ModHealth, "tried" | "needsAuthor" | "reviewed" | "wrong" | "swaps" | "failed">;
/** All there is to do is take back what an earlier fix got wrong. */
export const onlyWrong = (h: Pick<ModHealth, "wrong" | "swaps"> | undefined) => !!h?.wrong && !h.swaps;
/** A fixer's name without what the fix data adds in brackets ("ZZZ Mod Fixer"). */
export const fixerName = (tool: string) => tool.replace(/\s*\(.*$/, "").replace(/[\s!.?]+$/, "") || tool;
const short = fixerName;
/** What a mod most likely needs when a fixer didn't repair it. */
const NEEDS = t("The mod likely needs an update from the author, or a posted fix");

/** The fix button's words. Nothing is promised, a fix nobody checked is only a possible one, and after a run that
 *  didn't help it is a retry. `busy`: the mod is being fixed now. */
export const fixLabel = (h: Tried, busy?: boolean) =>
  (busy ? t("Fixing") : h.tried || h.failed ? t("Try again") : h.reviewed === false ? t("Try a fix") : onlyWrong(h) ? t("Take back") : t("Fix"));

/** What the "Take back" button does. */
export const takeBackNote = () => t("Take back undoes only that fix. The rest of the mod stays as it is, and a backup is kept");

/** For how many players a fix worked. Null while too few said so, and then nothing is said at all (gacha-core votes.rs). */
export function votesLine(v: FixVotes | null | undefined): string | null {
  if (!v) return null;
  const n = v.yes + v.no;
  if (v.fails) return v.own ? tn(n, "Didn't work on this mod for {no} of {n} player", "Didn't work on this mod for {no} of {n} players", { no: v.no }) : tn(n, "Didn't work for {no} of {n} player", "Didn't work for {no} of {n} players", { no: v.no });
  return v.own ? tn(n, "Worked on this mod for {yes} of {n} player", "Worked on this mod for {yes} of {n} players", { yes: v.yes }) : tn(n, "Worked for {yes} of {n} player", "Worked for {yes} of {n} players", { yes: v.yes });
}

/** The line beside a possible fix: nobody checked it, or it didn't work for most players, and Undo is there if it goes wrong. */
export const possibleFixNote = (v?: FixVotes | null) => (v?.fails ? t("{text}. Undo puts the files back", { text: votesLine(v)! }) : t("Not tested on this mod yet. If it goes wrong, Undo puts the files back"));

// ── fixes just made, with their Undo where they were made ──

/** A fix made this session, for the Undo in the mod's details. `key` tells fixes of one mod apart: "health" for
 *  a game update fix, "lint:..." for a problem in its files. `of`: how many fixes one step made, which Undo puts back
 *  together. `tool`: the fixer that made it. */
export interface MadeFix { key: string; label: string; possible: boolean; entry: Entry; of?: number; tool?: ToolLink }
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

const fixerOf = new Map<GameId, ToolLink | null>();
/** A game's own fixer, which can also run on a mod nothing is known about. Null until the game's mods were checked, and for a
 *  game without one. */
export const gameFixer = (game: GameId): ToolLink | null => fixerOf.get(game) ?? null;
export const useGameFixer = (game: GameId): ToolLink | null => useSyncExternalStore(subscribe, () => gameFixer(game));
function readGameFixer(game: GameId) {
  if (fixerOf.has(game)) return;
  fixerOf.set(game, null);
  fixesApi.info(game).then((i) => { fixerOf.set(game, i.fixer ?? null); notify(); }).catch(() => { fixerOf.delete(game); });
}

const queued = new Map<GameId, Promise<void>>();
const checkFailed = new Map<GameId, unknown>();

/** Check a game's mods again. Errors stay quiet: health is a hint, not something to interrupt for. `fresh` is for
 *  after a change to the mods: a check already running may have read them before the change, so one more runs
 *  once it is done (shared by everyone who asked meanwhile). */
export function reloadHealth(game: GameId, fresh = false): Promise<void> {
  const busy = loading.get(game);
  if (busy && !fresh) return joins(busy, { cmd: "fixes_health" });
  if (busy) {
    let next = queued.get(game);
    if (!next) {
      next = busy.then(() => { queued.delete(game); return reloadHealth(game); });
      queued.set(game, next);
    }
    return joins(next, { cmd: "fixes_health" });
  }
  readGameFixer(game);
  const p = Promise.all([fixesApi.health(game), failedPref.ready]).then(([found]) => {
    checkFailed.delete(game);
    const failed = failedNow(game);
    const rows = found.map((r) => ((r.status === "broken" || r.status === "partly") && isFailed(failed, r.modId, updateKey(r.swaps)) ? { ...r, failed: true, reviewed: false, auto: false } : r));
    lists.set(game, rows);
    maps.set(game, new Map(rows.map((r) => [r.modId, { status: r.status, reasons: r.reasons.map((x) => tb(x)), since: r.since, tool: r.tool, swaps: r.swaps, needsAuthor: r.needsAuthor, tried: r.tried, reviewed: r.reviewed, wrong: r.wrong, credits: r.credits, failed: r.failed, votes: r.votes }])));
    notify();
    healthListeners.forEach((f) => f(game, rows));
  }).catch((e) => { checkFailed.set(game, e); }).finally(() => { loading.delete(game); notify(); });
  loading.set(game, p);
  notify();
  return p;
}

/** Check the games checked so far again: the app learned what a game update changed (lib/patches.ts). */
export const recheckHealth = () => { for (const game of maps.keys()) void reloadHealth(game, true); };

/** Whether a check of the game's mods is running or waiting to run (Check again in Mods > Problems). */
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

/** Off mutes the broken-mod warnings: mod cards, a mod's details and Mods > Problems stop showing them. The switch is
 *  under Tools there. */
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

/** The mods a game update broke (and the ones gachamod fixed), with their names, for Mods > Problems. null until the
 *  first check is done. */
export function useHealthRows(game: GameId): ModHealthRow[] | null {
  const rows = useSyncExternalStore(subscribe, () => (maps.has(game) ? lists.get(game) ?? NO_ROWS : null));
  useEffect(() => { if (!maps.has(game)) void reloadHealth(game); }, [game]);
  return rows;
}

/** Why the last check of a game's mods failed, or null once one works. */
export function useHealthError(game: GameId): string | null {
  const e = useSyncExternalStore(subscribe, () => (checkFailed.has(game) ? checkFailed.get(game) ?? "" : null));
  return useMemo(() => (e === null ? null : errorText(e)), [e]);
}

/** Mods a game update broke that are on and not set aside (holds.ts), for the red count on Mods: only the ones that need
 *  a fixer or the author. Old hashes gachamod can swap itself are no more than a warning, which never adds to a badge. Empty while the warnings are muted, null until the first check is done. */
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
 *  carries the Undo button. `after` runs once the files are back (or changed again). */
export function recordFixes(game: GameId, label: string, brief: string | undefined, changed: ModBackup[], after?: () => void) {
  let next = changed.slice();
  const flip = async () => {
    const out: ModBackup[] = [];
    let failed: unknown = null;
    // last one first: a mod can have two, the fixer's and then gachamod's
    for (const c of next.slice().reverse()) {
      try { out.push({ ...c, backup: await backups.restore(c.backup.id) }); } catch (e) { failed ??= e; out.push(c); }
    }
    next = out;
    emitApp({ type: "library-refresh", game });
    void reloadHealth(game, true);
    after?.();
    if (failed) throw failed;
  };
  return record({ label, brief, undo: flip, redo: flip }, true);
}

/** Of `game`: a fix can take minutes, and the player may look at another game by the time its message comes. */
export const viewFixes = (game: GameId) => ({ label: t("View problems"), run: () => goIn(game, { view: "library", tab: "problems", section: "fixes" }) });
/** Where every fix that was made is listed, with its Undo. */
export const viewMade = (game: GameId) => ({ label: t("View history"), run: () => goIn(game, { view: "library", tab: "problems", section: "history" }) });

/** Why a fix run left mods alone, each reason once ("The mod's folder isn't there any more"). Only a single mod's
 *  toast shows it, so it names no mods. */
function skippedNote(r: FixAll): string {
  if (!r.skipped.length) return "";
  const parts = [...new Set(r.skipped.map((s) => tb(s.reason)))];
  return parts.length > 3
    ? tn(parts.length - 3, "{notes}. And {n} more reason", "{notes}. And {n} more reasons", { notes: stops(parts.slice(0, 3)) })
    : stops(parts);
}

/** What a run of game update fixes did, before anything is said about it. */
interface UpdateRun {
  ids: string[];
  /** What the check said about the mods before the run. */
  before: Map<string, ModHealth>;
  out: FixOutcome;
  /** The check after the run failed, so nothing is known about the changed mods. */
  checkError: string | null;
  /** The mods that changed and nothing is wrong with now, and the ones still broken. */
  fixed: string[]; still: string[];
  /** Lines about what else happened: other mods the fixer changed, mods left out. */
  extra: string[];
  /** The same thing can go wrong on each mod (no Python): said once. */
  errors: string[];
  /** Every backup, in the order the files changed. */
  undoable: ModBackup[];
}
interface RunOpts { byHand?: boolean; ask?: AskFixers; tool?: ToolLink; pressed?: Element | null }

/** Swap outdated hashes in these mods, and run the fixer on the ones that need more. Says nothing and records nothing. A
 *  text instead of a result: why nothing ran. `byHand`, `ask` and `tool` are fixMods'. */
export async function runUpdates(game: GameId, ids: string[], { byHand = ids.length === 1, ask, tool, pressed = null }: RunOpts = {}): Promise<UpdateRun | string> {
  if (!maps.has(game)) await reloadHealth(game);
  const health = healthNow(game);
  // read now, not from a list on screen: a mod excluded a moment ago is never changed
  const all = await library.list(game), excluded: ReadonlySet<string> = new Set(all.filter((m) => m.noAutoFix).map((m) => m.id));
  const hand = byHand && ids.length === 1 ? ids[0] : undefined;
  const left = hand ? 0 : ids.filter((id) => excluded.has(id)).length;
  const leftLine = left ? tn(left, "Left out {n} mod excluded from automatic fixes", "Left out {n} mods excluded from automatic fixes") : null;
  if (left) ids = ids.filter((id) => !excluded.has(id));
  if (!ids.length) return leftLine!;
  // a mod being fixed already (asked twice) is left to that run
  const asked = ids.length;
  ids = ids.filter((id) => !fixerBusy.has(`mod:${id}`));
  if (!ids.length) return asked === 1 ? t("That mod is being fixed already") : t("Those mods are being fixed already");
  const toolFor = (id: string) => tool ?? (health.get(id)?.status === "unfixable" ? health.get(id)!.tool : null);
  const needFixer = ids.filter(toolFor);
  const swap = ids.filter((id) => !needFixer.includes(id));
  const names = new Map([...(lists.get(game) ?? []).map((r) => [r.modId, r.name] as const), ...all.map((m) => [m.id, m.name] as const)]);
  const out: FixOutcome = { pressed, ask, names, changed: [], notes: [], errors: [], untouched: 0, declined: 0, skipped: [], also: [], after: [], putBack: 0, unsaved: 0 };
  // every mod in the run reads as being fixed (useFixerBusy's "mod:<id>") until the check after it, so its fix button
  // can't start it again meanwhile. `held` gains the mods a fixer's window goes through too
  const held = [...ids];
  setBusyMods(held, true);
  try {
    if (swap.length) await swapHashes(game, swap, out);
    if (needFixer.length) await runFixers(game, needFixer.map((id) => ({ modId: id, tool: toolFor(id)! })), out, held, excluded, hand);
    if (out.changed.length || out.also.length || out.putBack) emitApp({ type: "library-refresh", game });
    await reloadHealth(game, true);
    // a fixer brings a mod up to the update it was written for. Hashes that changed since are gachamod's own to swap
    const rest = out.changed.filter((c) => c.tool && ["broken", "partly"].includes(healthNow(game).get(c.b.modId)?.status ?? "")).map((c) => c.b.modId);
    if (rest.length) {
      const swapped: FixOutcome = { ...out, changed: [] };
      await swapHashes(game, rest, swapped);
      out.after = swapped.changed.map((c) => c.b);
      if (out.after.length) emitApp({ type: "library-refresh", game });
      await reloadHealth(game, true);
    }
  } finally {
    setBusyMods(held, false);
  }
  const after = healthNow(game);
  // the check after the fix failed: the health is from before it, so nothing is known about the changed mods
  const checkError = checkFailed.has(game) ? errorText(checkFailed.get(game)) : null;
  const broken = (id: string) => ["broken", "unfixable"].includes(after.get(id)?.status ?? "");
  const touched = checkError ? [] : out.changed.map((c) => c.b.modId);
  // what a fixer's window did to mods outside the run, and the mods left out of it
  const alsoLine = out.also.length ? tn(out.also.length, "The fixer also changed {n} other mod", "The fixer also changed {n} other mods") : null;
  const extra = [
    alsoLine,
    out.putBack ? tn(out.putBack, "Put back {n} excluded mod the fixer changed", "Put back {n} excluded mods the fixer changed") : null,
    out.unsaved ? tn(out.unsaved, "The fixer changed {n} file gachamod had no copy of, so Undo can't put it back", "The fixer changed {n} files gachamod had no copy of, so Undo can't put them back") : null,
    out.declined ? tn(out.declined, "Left {n} mod as it was, because the fixer didn't run", "Left {n} mods as they were, because the fixer didn't run") : null,
    leftLine,
  ].filter((x): x is string => !!x);
  return {
    ids, before: health, out, checkError, extra, errors: [...new Set(out.errors)],
    fixed: touched.filter((id) => !broken(id)), still: touched.filter(broken),
    undoable: [...out.changed.map((c) => c.b), ...out.also, ...out.after],
  };
}

/** Try to fix these mods: outdated hashes are swapped here, and a mod that needs more gets its fixer run on it.
 *  Resolves to how many were changed. The whole run is one Undo step and one toast. A fixer that leaves a mod broken
 *  is remembered (health's `tried`), and the mod can always be tried again. `byHand`: the player started this fix on
 *  the one mod, so it runs even when the mod is excluded from automatic fixes. Any other run leaves those mods out. `ask`:
 *  who answers for a fixer that never ran before, in place of the window's question (the command line, which takes the yes
 *  with the command). `tool`: run this fixer on them, whatever the check says. */
export async function fixMods(game: GameId, asked: string[], byHand = asked.length === 1, ask?: AskFixers, tool?: ToolLink): Promise<number> {
  if (!asked.length) return 0;
  // read first: the button loses focus as it goes busy
  const pressed = globalThis.document?.activeElement ?? null;
  let r: UpdateRun | string;
  try { r = await runUpdates(game, asked, { byHand, ask, tool, pressed }); } catch (e) { toast(errorText(e), true); return 0; }
  if (typeof r === "string") { toast(r); return 0; }
  const { ids, before: health, out, checkError, extra, errors, undoable } = r;
  const still = (id: string) => r.still.includes(id);
  const changed = out.changed.map((c) => c.b);
  const took = ids.every((id) => onlyWrong(health.get(id)));
  const fixedN = r.fixed.length, stillN = r.still.length + out.untouched, skippedN = out.skipped.length;
  const alsoLine = out.also.length ? extra[0]! : null;
  let entry: ReturnType<typeof recordFixes> | null = null;
  if (!changed.length && alsoLine) entry = recordFixes(game, alsoLine, alsoLine, undoable);
  else if (changed.length) {
    const one = out.changed.length === 1 ? out.changed[0]! : null;
    const label = one
      ? (one.tool
        ? (tool || checkError || still(one.b.modId) ? t("Ran {tool} on {name}", { tool: one.tool, name: one.b.name }) : t("Fixed {name} with {tool}", { tool: one.tool, name: one.b.name }))
        : took ? t("Took back the wrong fix in {name}", { name: one.b.name })
        : checkError ? t("Swapped the outdated hashes in {name}", { name: one.b.name }) : t("Fixed {name} for the game update", { name: one.b.name }))
      : took ? tn(changed.length, "Took back the wrong fix in {n} mod", "Took back the wrong fix in {n} mods")
      : !checkError && fixedN === changed.length
        ? tn(changed.length, "Fixed {n} mod for the game update", "Fixed {n} mods for the game update")
        : tn(changed.length, "Tried to fix {n} mod", "Tried to fix {n} mods");
    const brief = one ? (one.tool && (tool || checkError || still(one.b.modId)) ? t("Ran the fixer on the mod") : took ? t("Took back the wrong fix") : checkError ? t("Swapped the outdated hashes") : t("Fixed the mod")) : undefined;
    entry = recordFixes(game, label, brief, undoable);
    // a fix started on one mod keeps its Undo in the mod's details once the mod reads as fixed
    const only = ids.length === 1 ? ids[0]! : "", was = health.get(only);
    if (out.changed.some((c) => c.b.modId === only)) {
      noteFix(game, only, { key: "health", label, possible: !!tool || was?.reviewed === false, entry, tool: tool ?? (was?.status === "unfixable" ? was.tool ?? undefined : undefined) });
    }
  }
  // (it goes by the health here, so it's read when it's needed)
  const { leftIn, manyFixed, oneFixed, seeLeft } = await import("../screens/fixes/left");
  // one toast: a single mod gets its own story, several get a count and the way to the list
  const lines: string[] = [];
  // no way to where the user is already: Mods > Problems, or the details of the one mod
  const at = currentRoute();
  let view: { label: string; run: () => void } | undefined = at.view === "library" && at.tab === "problems" && currentGame()?.id === game ? undefined : (fixedN && !stillN ? viewMade : viewFixes)(game);
  if (ids.length === 1) {
    const id = ids[0]!;
    const c = out.changed.find((x) => x.b.modId === id), left = leftIn(game, id);
    if (c && checkError) lines.push(t("Changed the mod's files, but couldn't check it after: {error}", { error: checkError }));
    // nothing was known to be wrong with it, so nothing says it's fixed
    else if (c && tool) lines.push(tn(c.files ?? 1, "The fixer changed {n} file. See how the mod looks in game", "The fixer changed {n} files. See how the mod looks in game"));
    else if (c && !still(id)) lines.push(took ? t("Put the mod back as before the wrong fix") : oneFixed(1, left));
    else if (c) {
      const did = c.tool
        ? tn(c.files ?? 1, "The fixer changed {n} file and the mod is still broken", "The fixer changed {n} files and the mod is still broken")
        : t("Swapped the outdated hashes and the mod is still broken");
      lines.push(t("{note}. {needs}", { note: did, needs: NEEDS }));
    }
    lines.push(...out.notes, ...extra, ...errors);
    view = (!tool && fixedN && seeLeft(game, id, left)) || viewMod(game, id);
  } else {
    if (checkError && changed.length) {
      lines.push(t("Changed {mods}, but couldn't check them after: {error}", { mods: oxford(changed.map((c) => c.name), 4), error: checkError }));
    }
    const fixedLine = took ? tn(fixedN, "Put {n} mod back as before", "Put {n} mods back the way they were") : manyFixed(game, r.fixed), stillLine = stillBroken(r.still.flatMap((id) => out.changed.find((c) => c.b.modId === id)?.b.name ?? []), stillN);
    if (fixedN && stillN) lines.push(t("{fixed}, {still}", { fixed: fixedLine, still: stillLine }));
    else if (fixedN) lines.push(fixedLine);
    else if (stillN) lines.push(stillLine);
    if (skippedN) lines.push(skippedLine(out.skipped));
    lines.push(...extra, ...errors);
  }
  if (!lines.length) { lines.push(t("Nothing there could be fixed automatically")); view = undefined; }
  // the toast's Undo is the entry's: undoing from anywhere turns this toast into Redo
  let tid = 0;
  const undoRun = entry && { label: t("Undo"), run: () => worked(undo(entry, tid)) };
  const bad = !fixedN && (stillN > 0 || skippedN > 0 || out.errors.length > 0 || !!checkError);
  // after taking a fix back, "Undo puts the files back" would read as the same thing twice: there only the button says Undo
  tid = toast(undoable.length && !took ? t("{text}. Undo puts the files back", { text: stops(lines) }) : stops(lines), bad,
    (took ? undoRun ?? view : view ?? undoRun) ?? undefined, !took && view && undoRun ? undoRun : undefined);
  if (entry) linkToast(entry, tid);
  return changed.length;
}

/** Whether these fixers may run on these mods. */
export type AskFixers = (fixers: NewFixer[], admin: boolean, on: FixerJob) => Promise<boolean>;

/** What one run did, gathered for its one Undo step and one toast. */
interface FixOutcome {
  /** The control the fix was started from, for the question before a new fixer runs. */
  pressed: Element | null;
  ask?: AskFixers;
  /** The mods' names, for that question. */
  names: ReadonlyMap<string, string>;
  /** Mods that changed, with the fixer's name when one ran. */
  changed: Array<{ b: ModBackup; tool?: string; files?: number }>;
  /** Plain lines about mods left as they were, for a single mod's toast. */
  notes: string[];
  /** What went wrong getting or running a fixer. */
  errors: string[];
  /** Mods asked about that nothing changed. */
  untouched: number;
  /** Mods whose fixer the player said no to. Not counted as still broken: nothing was tried. */
  declined: number;
  /** Mods the backend left alone, with why (a file in use, the folder gone). Not counted as still broken. */
  skipped: FixAll["skipped"];
  /** Other mods a fixer's window changed while it went through the whole Mods folder. Undo puts them back too. */
  also: ModBackup[];
  /** The hash swaps gachamod made in mods of `changed` once their fixer was done. */
  after: ModBackup[];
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

/** The mods a run left broken, by name. `n` of them, when some have no name here. */
export const stillBroken = (names: string[], n: number) => (names.length === n && n ? t("Still broken: {mods}", { mods: oxford(names, 4) }) : tn(n, "{n} still broken", "{n} still broken"));

/** Several mods' toast: the skipped ones, up to three by name with why, then a count. */
export function skippedLine(skipped: FixAll["skipped"]): string {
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
    toast(t("Deleted {tool}. gachamod downloads it again when a mod needs it", { tool: f.tool }));
  } catch (e) {
    toast(errorText(e), true);
  } finally {
    setBusy(key, false);
  }
}

/** Download a tool's newest file (the one-click Download under Tools in Mods > Problems). */
export async function downloadNewestFixer(game: GameId, toolId: number): Promise<FixerFile | null> {
  const key = `tool:${toolId}`;
  if (fixerBusy.has(key)) return null;
  setBusy(key, true);
  try {
    const tool = await toolPage(toolId);
    const file = tool && fixerFile(tool);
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

/** Who posted a fixer and where, for the question before it first runs. */
type FixerOrigin = Pick<NewFixer, "by" | "site" | "url" | "page" | "support">;

/** The fixer a link names, ready to run: the newest program on its GameBanana page (once GameBanana's virus check passed
 *  it), or the newest release of a GitHub project. A copy already downloaded is used when it's still the newest. */
async function getFixer(game: GameId, tool: ToolLink): Promise<{ f: FixerFile; from: FixerOrigin }> {
  const id = gbToolId(tool.url);
  let f: FixerFile;
  let from: FixerOrigin;
  if (id === null) {
    f = await fixersApi.github(game, tool.url, tool.name);
    const [, owner = "", repo = ""] = new URL(tool.url).pathname.split("/");
    from = { by: owner, site: "GitHub", url: tool.url, page: `github.com/${owner}/${repo}`, support: tool.support };
  } else {
    const page = await toolPage(id);
    const file = page && fixerFile(page);
    if (!page || !file) throw new Error(page ? t("GameBanana has no file for {name}", { name: tool.name }) : t("GameBanana didn't send {name}'s page", { name: tool.name }));
    if (file.analysis === "pending") throw new Error(t("GameBanana is still checking {name}'s newest file for viruses. Try again in a few minutes", { name: tool.name }));
    if (file.analysis && file.analysis !== "clean") throw new Error(t("GameBanana's virus check flagged {name}'s newest file, so gachamod won't run it", { name: tool.name }));
    const have = (fixerLists.get(game) ?? (await fixersApi.list(game))).find((x) => x.fileId === file.id);
    f = have ?? await fixersApi.download(game, { toolId: id, fileId: file.id, tool: page.name || tool.name, file: file.name, url: file.downloadUrl, md5: file.md5 });
    from = { by: page.submitter?.name ?? null, site: "GameBanana", url: tool.url, page: `gamebanana.com/tools/${id}`, support: tool.support };
  }
  fixerLists.set(game, [...(fixerLists.get(game) ?? []).filter((x) => x.fileId !== f.fileId), f]);
  notify();
  return { f, from };
}

/** A downloaded fixer and the mods of a run that need it. */
interface Ready { tool: ToolLink; ids: string[]; f: FixerFile; from: FixerOrigin }

let asking: Promise<unknown> = Promise.resolve();
/** The fixers of a run that may start: the ones the player said yes to before, and the new ones once they say yes to
 *  the one question about all of them. A no leaves those mods as they are. Two runs never ask at the same time: the
 *  second waits, since the first answer may cover its fixer too. */
function allowFixers(game: GameId, got: Ready[], out: FixOutcome): Promise<Ready[]> {
  const turn = asking.then(async () => {
    const ready: Ready[] = [];
    const fresh: Array<{ g: Ready; q: FixerQuestion }> = [];
    const lost = (g: Ready, e: unknown) => { out.errors.push(errorText(e)); out.untouched += g.ids.length; };
    for (const g of got) {
      try { const q = await fixersApi.question(game, g.f.fileId); if (q) fresh.push({ g, q }); else ready.push(g); } catch (e) { lost(g, e); }
    }
    if (!fresh.length) return ready;
    const news = fresh.map(({ g, q }) => ({ name: short(g.f.tool), ...g.from, changed: q.changed, votes: q.votes })), asAdmin = fresh.some(({ q }) => q.admin);
    const ids = [...new Set(fresh.flatMap(({ g }) => g.ids))], since = new Set(ids.map((id) => healthNow(game).get(id)?.since ?? ""));
    const on: FixerJob = { mods: ids.map((id) => out.names.get(id) ?? id), version: since.size === 1 ? [...since][0]! : "" };
    const yes = out.ask ? await out.ask(news, asAdmin, on) : await (await import("../screens/tools/FixerConfirm")).askFixers(news, asAdmin, on, out.pressed);
    for (const { g, q } of fresh) {
      if (!yes) { out.declined += g.ids.length; continue; }
      try { await fixersApi.allow(game, g.f.fileId, q.print); ready.push(g); } catch (e) { lost(g, e); }
    }
    return ready;
  });
  asking = turn.catch(() => {});
  return turn;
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
  const got: Ready[] = [];
  for (const { tool, ids } of byTool.values()) {
    try { got.push({ tool, ids, ...await getFixer(game, tool) }); }
    catch (e) { out.errors.push(t("Couldn't get {name}: {error}", { name: tool.name, error: errorText(e) })); out.untouched += ids.length; }
  }
  for (const { tool, ids, f } of await allowFixers(game, got, out)) {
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
      ? t("The fixer was still running after 2 minutes, so gachamod stopped it. No files changed")
      // a fixer the player picked for a mod nothing is known about says nothing about what the mod needs
      : healthNow(game).has(r.modId) ? t("{note}. {needs}", { note: t("The fixer changed no files in the mod"), needs: NEEDS }) : t("The fixer changed no files in the mod"));
  }
}
