// Problems in mods (modtools.lint): one result per game that the Problems panel in Mods > Problems, a mod's details
// and the red count on Mods all read, the problems the user chose to ignore, and the one-click fixes. A fix nobody has
// checked on a real mod (POSSIBLE) is offered as a possible fix: never in Fix all, and its Undo stays where it was made
// (tools/MadeFixes.tsx). Owner: MODTOOLS area.
import { useMemo, useSyncExternalStore } from "react";
import { errorKind, errorText, library, modtools, xxmi, type Backup, type GameId, type ModProblems, type Problem, type ProblemFix } from "../../lib/api";
import { archiveFiles, bestFile, modPage, queueModFile } from "../../lib/gamebanana";
import { joins } from "../../lib/activity";
import { holdsNow, holdsPref, releaseMods } from "../../lib/holds";
import { noteFix } from "../../lib/fixes";
import { entries, type Entry } from "../../lib/history";
import { jsonPref } from "../../lib/prefs";
import { emitApp, go } from "../../lib/store";
import { onKeysChanged, recordBackups } from "../../ui/KeyEditor";
import { stops, t, tb, tn } from "../../lib/i18n";
import { toast } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { setOn } from "../library/actions";
import { excludedMods } from "../library/noAutoFix";
import { problemSeenKey } from "./toolsBadge";

// ── ignoring ──

/** Ignored problems by "<game>:<modId>". A problem that changes (another file goes missing) shows again. */
export const ignoredPref = jsonPref<Record<string, string[]>>("problems.ignored", {});
export type Ignored = Record<string, string[]>;
/** The ignored problems; a new object when a mod's problems are set aside from the Mods list too (lib/holds). */
export function useIgnored(): Ignored {
  const ign = ignoredPref.use();
  const holds = holdsPref.use();
  return useMemo(() => ({ ...ign }), [ign, holds]);
}

const problemKey = (p: Problem) => `${p.kind}|${p.ini ?? ""}|${p.detail}`;
const modKey = (game: GameId, modId: string) => `${game}:${modId}`;
const isIgnored = (ign: Ignored, game: GameId, modId: string, p: Problem) =>
  holdsNow(game)[modId]?.kind === "ignore" || !!ign[modKey(game, modId)]?.includes(problemKey(p));

/** What the Problems panel lists for a mod: warnings and worse, not ignored. Notes ("info") only show in the mod's
 *  drawer. */
export const shownProblems = (ign: Ignored, game: GameId, m: ModProblems) =>
  m.problems.filter((p) => p.severity !== "info" && !isIgnored(ign, game, m.modId, p));
/** Problems of a mod the user ignored (warnings and worse). */
export const ignoredProblems = (ign: Ignored, game: GameId, m: ModProblems) =>
  m.problems.filter((p) => p.severity !== "info" && isIgnored(ign, game, m.modId, p));

/** The red count's part: broken parts of mods that are on, not ignored, one key each (toolsBadge.ts). Warnings and
 *  mods that are off don't count. */
export const badgeKeys = (list: ModProblems[], ign: Ignored, game: GameId) =>
  list.flatMap((m) => (m.enabled ? shownProblems(ign, game, m).filter((p) => p.severity === "bad").map((p) => problemSeenKey(m.modId, problemKey(p))) : []));

/** A missing file or broken part with no fix in the mod's files: downloading the mod again may bring the file back. */
export const needsDownload = (shown: Problem[]) => shown.some((p) => !p.fix && (p.severity === "bad" || p.kind === "missing_file"));

export function ignore(game: GameId, m: ModProblems, problems: Problem[]) {
  if (!problems.length) return;
  const all = { ...ignoredPref.get() };
  const k = modKey(game, m.modId);
  all[k] = [...new Set([...(all[k] ?? []), ...problems.map(problemKey)])];
  void ignoredPref.set(all, tn(problems.length, "Ignored {n} problem in {name}", "Ignored {n} problems in {name}", { name: m.name }),
    tn(problems.length, "Ignored {n} problem in the mod", "Ignored {n} problems in the mod"));
}

export function ignoreAll(game: GameId, list: ModProblems[]) {
  const all = { ...ignoredPref.get() };
  let n = 0;
  for (const m of list) {
    const shown = shownProblems(all, game, m);
    if (!shown.length) continue;
    const k = modKey(game, m.modId);
    all[k] = [...new Set([...(all[k] ?? []), ...shown.map(problemKey)])];
    n += shown.length;
  }
  if (n) void ignoredPref.set(all, tn(n, "Ignored {n} problem", "Ignored {n} problems"), true);
}

export function unignore(game: GameId, m: ModProblems) {
  if (holdsNow(game)[m.modId]) void releaseMods(game, [{ id: m.modId, name: m.name }]);
  const all = { ...ignoredPref.get() };
  if (!all[modKey(game, m.modId)]) return;
  delete all[modKey(game, m.modId)];
  void ignoredPref.set(all, t("Showing {name}'s problems again", { name: m.name }), t("Showing the mod's problems again"));
}

// ── the lint result, one per game ──

/** `error`: the last check failed. The list stays the last good one (null when there is none), so a failed check never
 *  reads as "No problems found" or clears the red count. */
type Snap = { game: GameId | null; list: ModProblems[] | null; error: string | null };
let snap: Snap = { game: null, list: null, error: null };
const subs = new Set<() => void>();
const set = (s: Snap) => { snap = s; subs.forEach((f) => f()); };
const loading = new Map<GameId, Promise<void>>();
const queued = new Map<GameId, Promise<void>>();
const useSnap = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => snap);

/** The last lint result for `game`, or null until it has loaded. */
export function useLint(game: GameId | null): ModProblems[] | null {
  const s = useSnap();
  return game && s.game === game ? s.list : null;
}

/** The same, outside a screen. */
export const lintNow = (game: GameId): ModProblems[] | null => (snap.game === game ? snap.list : null);

/** Why the last check of `game` failed, or null. */
export function useLintError(game: GameId | null): string | null {
  const s = useSnap();
  return game && s.game === game ? s.error : null;
}

/** Scan `game`'s mods for problems. A failure is kept for the Problems panel to show; the count stays as it was. `fresh`:
 *  after a change to the mods. A check already running may have read them before it, so its answer is dropped and one more
 *  runs once it is done. */
export function loadLint(game: GameId, fresh = false): Promise<void> {
  const busy = loading.get(game);
  if (busy && !fresh) return joins(busy, { cmd: "lint_scan" });
  if (busy) {
    let next = queued.get(game);
    if (!next) {
      next = busy.then(() => { queued.delete(game); return loadLint(game); });
      queued.set(game, next);
    }
    return joins(next, { cmd: "lint_scan" });
  }
  const job = modtools.lint(game)
    .then((list) => { if (!queued.has(game)) set({ game, list, error: null }); })
    .catch((e) => {
      if (queued.has(game)) return;
      // a build without the command has nothing to check
      if (errorKind(e) === "todo") set({ game, list: [], error: null });
      else set({ game, list: snap.game === game ? snap.list : null, error: errorText(e) });
    })
    .finally(() => loading.delete(game));
  loading.set(game, job);
  return job;
}

// a fix, or its Undo, changed a mod's files: check that game again
onKeysChanged((game) => { if (snap.game === game) void loadLint(game, true); });

const sameFix = (a: ProblemFix, b: ProblemFix) => a === b || (a.kind === b.kind && a.ini === b.ini && a.to === b.to && a.inis.join("|") === b.inis.join("|"));
/** These are fixed: they leave the list at once. The check that follows (a second or two with many mods) says the rest. */
export function fixedNow(game: GameId, made: Array<{ modId: string; fix: ProblemFix }>) {
  if (snap.game !== game || !snap.list || !made.length) return;
  const by = new Map<string, ProblemFix[]>();
  for (const x of made) by.set(x.modId, [...(by.get(x.modId) ?? []), x.fix]);
  set({ ...snap, list: snap.list.flatMap((m) => {
    const done = by.get(m.modId);
    if (!done) return [m];
    const problems = m.problems.filter((p) => !p.fix || !done.some((f) => sameFix(f, p.fix!)));
    return problems.length ? [{ ...m, problems }] : [];
  }) });
}

// ── fixing ──

/** Fix kinds nobody has checked on a real mod yet (docs/testing.md, "Still to check"): the ORFix call, and what the
 *  loader refuses (ini/refused.rs). They show as a possible fix in a quieter button with a line that says so, and Fix
 *  all leaves them out. */
export const POSSIBLE: ReadonlySet<string> = new Set(["orfix", "declare", "endif", "rename"]);
export const isPossibleFix = (f: ProblemFix) => POSSIBLE.has(f.kind);

/** Short button text for a fix ("Use RegularRaiden/x.buf", "Keep 1/Yelan.ini on"). `m` is the mod, for "page". */
export function fixLabel(f: ProblemFix, m?: ModProblems): string {
  if (f.kind === "page") return m?.source ? t("View mod page") : t("Find on GameBanana");
  if (f.kind === "on") return t("Turn on {name}", { name: f.to ?? "" });
  if (f.kind === "find") return t("Find {name}", { name: f.to ?? "" });
  if (f.kind === "orfix") return t("Possible fix: add ORFix call");
  if (f.kind === "declare") return t("Possible fix: add the variables");
  if (f.kind === "endif") return t("Possible fix: close the if");
  if (f.kind === "rename") return t("Possible fix: rename the second");
  if (f.kind === "loader") return t("Open XXMI Launcher");
  if (f.kind === "keep") { const ini = f.ini ?? f.inis[0]; return ini ? t("Keep {ini} on", { ini }) : t("Keep one on"); }
  if (f.kind === "off") return t("Turn this copy off");
  if (f.kind === "copies") return tn(f.inis.length, "Turn off {n} copy", "Turn off {n} copies");
  const to = (f.to ?? "").replace(/\\/g, "/").replace(/^\.\//, "");
  return t("Use {file}", { file: to });
}

export function fixHint(f: ProblemFix, m?: ModProblems): string {
  if (f.kind === "page") {
    return m?.source ? t("Opens the mod's page on GameBanana. An add-on's page says which mod it goes into")
      : t("This mod isn't linked to GameBanana. Search for it there by name");
  }
  if (f.kind === "on") return t("Turns on {name}, which this mod needs. Undo turns it off again", { name: f.to ?? "" });
  if (f.kind === "find") return t("Search GameBanana for {name}", { name: f.to ?? "" });
  if (f.kind === "orfix") return t("Adds the missing ORFix call to each part that needs it, which should fix wrong outline and reflection colors. It hasn't been checked on a real mod yet. A backup is kept and Undo puts it back");
  if (f.kind === "declare") return t("Adds the missing variables to {ini}, so the loader reads the lines that use them. Not checked on a real mod yet. A backup is kept and Undo puts the old file back", { ini: f.ini ?? "" });
  if (f.kind === "endif") return t("Adds the missing endif to {ini}, so the condition counts again. Not checked on a real mod yet. A backup is kept and Undo puts the old file back", { ini: f.ini ?? "" });
  if (f.kind === "rename") return t("Gives the second section in {ini} another name, so the loader reads both. Not checked on a real mod yet. A backup is kept and Undo puts the old file back", { ini: f.ini ?? "" });
  if (f.kind === "loader") return t("Opens XXMI Launcher, which updates {name} when it starts", { name: f.to ?? "" });
  if (f.kind === "keep") return t("Turn off the others by renaming them DISABLED_. Undo puts them back");
  if (f.kind === "off") return t("Renames {ini} DISABLED_, so the loader uses the other copy. Undo puts it back", { ini: f.ini ?? "" });
  if (f.kind === "copies") return t("Puts DISABLED_ in front of the copies, so the game skips them. No file is deleted. Undo brings the old names back");
  return t("Changes {ini} to load {file}, which is in the mod. Undo puts the old line back", { file: (f.to ?? "").replace(/\\/g, "/"), ini: f.ini ?? "" });
}

/** Turn on the library an "on" fix names, with Undo (the toggle's own). True when it's on. */
async function turnOnLibrary(game: GameId, fix: ProblemFix): Promise<boolean> {
  try {
    const all = await library.list(game);
    const lib = all.find((x) => x.id === fix.modId);
    // removed since the check; the check runs again below
    if (!lib) { toast(t("{name} isn't in your mods any more", { name: fix.to ?? "" }), true); return false; }
    return await setOn(game, [lib], true, all, null, true);
  } catch (e) {
    toast(errorText(e), true);
    return false;
  } finally {
    void loadLint(game, true);
  }
}

/** Which fix of a mod a lint fix is, for its Undo line: "lint:<severity>:<kind>:<ini>". */
export const lintFixKey = (severity: string, f: ProblemFix) => `lint:${severity}:${f.kind}:${f.ini ?? ""}`;

const severityOf = (m: ModProblems, fix: ProblemFix) => m.problems.find((p) => p.fix === fix || (p.fix?.kind === fix.kind && p.fix?.ini === fix.ini))?.severity ?? "warn";

/** Make a fix, with Undo. True when it worked. The Undo also stays where the fix was made (tools/MadeFixes.tsx). */
export async function applyFix(game: GameId, m: ModProblems, fix: ProblemFix): Promise<boolean> {
  if (fix.kind === "find") { go({ view: "browse", search: fix.to ?? "" }); return true; }
  if (fix.kind === "page") { if (m.source) go({ view: "browse", modId: m.source.modId }); else findOnline(m); return true; }
  if (fix.kind === "on") return turnOnLibrary(game, fix);
  if (fix.kind === "loader") return xxmi.open().then(() => true, (e) => { toast(errorText(e), true); return false; });
  try {
    const backup = await modtools.fix(game, m.modId, fix);
    const label = t("{name}: {what}", { name: m.name, what: tb(backup.label) });
    recordBackups(label, [{ game, modId: m.modId, backup }], { brief: t("Fixed the problem in the mod") });
    // the entry recordBackups just made, for the Undo beside where the fix was
    const entry = entries()[0];
    if (entry?.label === label) noteFix(game, m.modId, { key: lintFixKey(severityOf(m, fix), fix), name: m.name, label: tb(backup.label), possible: isPossibleFix(fix), entry });
    fixedNow(game, [{ modId: m.modId, fix }]);
    return true;
  } catch (e) {
    toast(errorText(e), true);
    return false;
  } finally {
    emitApp({ type: "library-refresh", game });
    void loadLint(game, true);
  }
}

/** Fixes "Fix all" makes: every one that needs no choice ("keep" asks which variant stays) and that was checked. A
 *  possible fix ("orfix", POSSIBLE) stays out: it is only ever made by its own button. Mods in `skip` (excluded from
 *  automatic fixes) are left out; their own fix buttons still work. */
export const autoFixes = (list: ModProblems[], ign: Ignored, game: GameId, skip: ReadonlySet<string> = NO_SKIP) =>
  list.flatMap((m) => (skip.has(m.modId) ? [] : shownProblems(ign, game, m).filter((p) => p.fix && !NOT_AUTO.has(p.fix.kind) && !POSSIBLE.has(p.fix.kind)).map((p) => ({ m, fix: p.fix! }))));
const NO_SKIP: ReadonlySet<string> = new Set();
/** Fixes "Fix all" leaves to a click of their own: "keep" asks which variant stays, "find" and "page" open Browse, "loader" opens XXMI Launcher, "on"
 *  turns on another mod, which changes the whole game (RabbitFX also removes the censor), and "copies" has one button
 *  for every mod (turnOffCopies). */
const NOT_AUTO = new Set(["keep", "find", "page", "loader", "on", "copies"]);
type Todo = Array<{ m: ModProblems; fix: ProblemFix }>;

/** Make these fixes one after the other. A mod that can't be changed doesn't stop the rest. */
async function makeAll(game: GameId, todo: Todo, onStep?: (done: number, total: number) => void) {
  const taken: Array<{ game: string; modId: string; backup: Backup; m: ModProblems; fix: ProblemFix }> = [];
  let failed = 0;
  let reason: unknown = null;
  for (const [i, { m, fix }] of todo.entries()) {
    onStep?.(i, todo.length);
    try { taken.push({ game, modId: m.modId, backup: await modtools.fix(game, m.modId, fix), m, fix }); } catch (e) { failed++; reason ??= e; }
  }
  fixedNow(game, taken);
  return { taken, failed, reason };
}
/** Say what couldn't be made, and check the mods again. */
function endAll(game: GameId, failed: number, reason: unknown) {
  if (failed === 1) toast(errorText(reason), true);
  else if (failed) toast(t("Couldn't make {n} of the fixes. The first one failed with: {error}", { n: failed, error: errorText(reason) }), true);
  emitApp({ type: "library-refresh", game });
  void loadLint(game, true);
}

/** Make every automatic fix, as one Undo step, which each fixed mod's row under Fixed offers too. `onStep` hears how many of how many are made, for the button's fill. */
export async function fixAll(game: GameId, list: ModProblems[], ign: Ignored, onStep?: (done: number, total: number) => void) {
  // read now, not from the list on screen: a mod excluded a moment ago is never changed
  let skip: ReadonlySet<string>;
  try { skip = await excludedMods(game); } catch (e) { toast(errorText(e), true); return; }
  const todo = autoFixes(list, ign, game, skip);
  const left = new Set(autoFixes(list, ign, game).filter((x) => skip.has(x.m.modId)).map((x) => x.m.modId)).size;
  const { taken, failed, reason } = await makeAll(game, todo, onStep);
  const leftNote = left ? tn(left, "Left out {n} mod excluded from automatic fixes", "Left out {n} mods excluded from automatic fixes") : null;
  if (taken.length) {
    const fixed = tn(taken.length, "Fixed {n} problem", "Fixed {n} problems");
    const label = taken.length === 1 ? tb(taken[0]!.backup.label) : fixed;
    recordBackups(label, taken, { brief: leftNote ? stops([fixed, leftNote]) : fixed });
    const entry = entries()[0];
    if (entry?.label === label) {
      for (const { m, fix, backup } of taken) {
        noteFix(game, m.modId, { key: lintFixKey(severityOf(m, fix), fix), name: m.name, label: tb(backup.label), possible: false, entry, of: taken.length > 1 ? taken.length : undefined });
      }
    }
  } else if (leftNote && !failed) toast(leftNote);
  endAll(game, failed, reason);
}

// ── old copies of inis ──

/** An ini a fixer or Explorer copied, which the game reads beside the one it was made from (ini/copies.rs). */
export const isOldCopy = (p: Problem) => p.kind === "old_copy" && !!p.fix;

const copiesOff = new Map<GameId, { entry: Entry; label: string }>();
/** The copies turned off this session, while Undo can still name them back. Read it again when the history changes. */
export function copiesTurnedOff(game: GameId) {
  const c = copiesOff.get(game);
  return c?.entry.state === "done" ? c : null;
}

/** Turn off the old copies in all of these mods, as one step to undo. */
export async function turnOffCopies(game: GameId, list: ModProblems[], onStep?: (done: number, total: number) => void) {
  const { taken, failed, reason } = await makeAll(game, list.flatMap((m) => m.problems.filter(isOldCopy).map((p) => ({ m, fix: p.fix! }))), onStep);
  if (taken.length) {
    const label = tn(taken.reduce((n, x) => n + x.backup.created.length, 0), "Turned off {n} old copy", "Turned off {n} old copies");
    recordBackups(label, taken);
    const entry = entries()[0];
    if (entry?.label === label) copiesOff.set(game, { entry, label });
  }
  endAll(game, failed, reason);
}

/** Download the mod's GameBanana file again (the same file when it is still there, else the newest). Its settings
 *  stay, like any update. When the only reason is missing files and GameBanana's list of the download has none of
 *  them, it says so instead: the author shipped the mod without them, and a new download changes nothing. */
export async function downloadAgain(game: GameId, m: ModProblems, shown: Problem[] = []) {
  const s = m.source;
  if (!s) return;
  try {
    const mod = await modPage(s.modId);
    if (!mod) { toast(t("Couldn't find the mod on GameBanana"), true); return; }
    const same = mod.files.find((f) => f.id === s.fileId);
    const file = same ?? bestFile(mod);
    if (!file) { toast(t("The mod has no file to download on GameBanana"), true); return; }
    const reasons = shown.filter((p) => !p.fix && (p.severity === "bad" || p.kind === "missing_file"));
    const wanted = reasons.flatMap((p) => p.files ?? []);
    if (wanted.length && reasons.every((p) => p.kind === "missing_file" && p.files?.length)) {
      const inside = await archiveFiles(file.id).catch(() => null);
      if (inside && !wanted.some((f) => inside.has(f.toLowerCase()))) {
        const text = wanted.length === 1
          ? t("{file} isn't in the GameBanana download either. Only the mod's author can fix this", { file: wanted[0]! })
          : t("The missing files aren't in the GameBanana download either. Only the mod's author can fix this");
        toast(text, true, { label: t("View mod"), run: () => go({ view: "browse", modId: s.modId }) });
        return;
      }
    }
    await queueModFile(game, mod, file, m.modId, !same);
    toast(t("Downloading the mod again"), false, showDownloads());
  } catch (e) { toast(errorText(e), true); }
}

/** Look for the mod on GameBanana by name (it isn't linked to a page). */
export const findOnline = (m: ModProblems) => go({ view: "browse", search: m.name });
