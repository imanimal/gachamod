// Problems in mods (modtools.lint): one result per game that Mods > Problems, a mod's details and the red count on Mods all
// read, the problems the user chose to ignore, and the one-click fixes. A fix nobody has checked on a real mod
// (fixKinds.ts POSSIBLE) is offered as a possible fix, and its Undo stays in the mod's details (tools/MadeFixes.tsx).
// Owner: MODTOOLS area.
import { keptAs, problemKey } from "./problemKey";
import { useMemo, useSyncExternalStore } from "react";
import { codeMods, errorKind, errorText, library, modtools, queue, xxmi, type Backup, type GameId, type ModProblems, type Problem, type ProblemFix } from "../../lib/api";
import { archiveFiles, bestFile, installOrder, isSourceFile, modPage, queueModFile } from "../../lib/gamebanana";
import { joins } from "../../lib/activity";
import { background } from "../../lib/clickWait";
import { holdsNow, holdsPref } from "../../lib/holds";
import { noteFix } from "../../lib/fixes";
import { entries, toastUndo, undo, worked } from "../../lib/history";
import { jsonPref } from "../../lib/prefs";
import { emitApp, go } from "../../lib/store";
import { onKeysChanged, recordBackups } from "../../ui/KeyEditor";
import { t, tb, tn } from "../../lib/i18n";
import { retoast, toast } from "../../ui/toast";
import { showDownloads } from "../../lib/toastGo";
import { openVersionPicker } from "../browse/cardQueue";
import { showCodeAsk } from "../library/codeAskOpen";
import { setOn } from "../library/actions";
import { leftIn, oneFixed, seeLeft } from "../fixes/left";
import type { IconName } from "../../ui/Icon";
import { fileKey, isPossibleFix } from "./fixKinds";
import { bindingLabel } from "./keyNames";
import { withXxmi } from "./libraries";
import { problemSeenKey } from "./toolsBadge";

// ── ignoring ──

/** Ignored problems by "<game>:<modId>". A problem that changes (another file goes missing) shows again. */
export const ignoredPref = jsonPref<Record<string, string[]>>("problems.ignored", {});
export type Ignored = Record<string, string[]>;
export { problemKey };
/** The ignored problems; a new object when a mod's problems are set aside from the Mods list too (lib/holds). */
export function useIgnored(): Ignored {
  const ign = ignoredPref.use();
  const holds = holdsPref.use();
  return useMemo(() => ({ ...ign }), [ign, holds]);
}

export const modKey = (game: GameId, modId: string) => `${game}:${modId}`;
export const isIgnored = (ign: Ignored, game: GameId, modId: string, p: Problem) =>
  holdsNow(game)[modId]?.kind === "ignore" || !!ign[modKey(game, modId)]?.some((k) => keptAs(k) === problemKey(p));

/** What Mods > Problems lists for a mod: warnings and worse, not ignored. Notes ("info") only show in the mod's drawer. */
export const shownProblems = (ign: Ignored, game: GameId, m: ModProblems) =>
  m.problems.filter((p) => p.severity !== "info" && !isIgnored(ign, game, m.modId, p));
/** The red count's part: broken parts of mods that are on, not ignored, one key each (toolsBadge.ts). Warnings and
 *  mods that are off don't count. */
export const badgeKeys = (list: ModProblems[], ign: Ignored, game: GameId) =>
  list.flatMap((m) => (m.enabled ? shownProblems(ign, game, m).filter((p) => p.severity === "bad").map((p) => problemSeenKey(m.modId, problemKey(p))) : []));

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

/** Scan `game`'s mods for problems. A failure is kept for Mods > Problems to show; the count stays as it was. `fresh`:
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
    .then((list) => { if (!queued.has(game)) set({ game, list: list.map((m) => ({ ...m, problems: m.problems.map((p) => (p.fix && leadsNowhere(p.fix, m) ? { ...p, fix: null } : p)) })), error: null }); })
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

const sameFix = (a: ProblemFix, b: ProblemFix) => a === b || (a.kind === b.kind && a.ini === b.ini && (a.to === b.to || a.kind === "key") && a.inis.join("|") === b.inis.join("|"));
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

/** Its page would help, and the mod has none: looking for one by name is a guess, so it isn't offered as a fix. */
export const leadsNowhere = (f: ProblemFix, m: ModProblems) => f.kind === "page" && !m.source;

/** Short button text for a fix ("Use RegularRaiden/x.buf", "Keep 1/Yelan.ini on"). */
export function fixLabel(game: GameId, f: ProblemFix): string {
  if (f.kind === "loader" || (f.kind === "find" && withXxmi(game, f.to))) return t("Update XXMI");
  if (f.kind === "find") return t("Get {name}", { name: f.to ?? "" });
  if (f.kind === "page") return t("View mod page");
  if (f.kind === "on") return t("Turn on {name}", { name: f.to ?? "" });
  if (f.kind === "orfix") return t("Try a fix: add ORFix call");
  if (f.kind === "declare") return t("Try a fix: add the variables");
  if (f.kind === "endif") return t("Try a fix: close the if");
  if (f.kind === "rename") return t("Try a fix: rename the second");
  if (f.kind === "key") return t("Change to {key}", { key: bindingLabel(f.to ?? "") });
  if (f.kind === "version") return t("Pick a version");
  if (f.kind === "allow") return t("Set up mod loader");
  if (f.kind === "mine") return t("Use it anyway");
  if (f.kind === "first") return t("Use this one");
  if (f.kind === "off") return t("Turn this copy off");
  if (f.kind === "copies") return tn(f.inis.length, "Turn off {n} copy", "Turn off {n} copies");
  const to = (f.to ?? "").replace(/\\/g, "/").replace(/^\.\//, "");
  return t("Use {file}", { file: to });
}

export function fixHint(game: GameId, f: ProblemFix): string {
  const name = f.to ?? "";
  if (f.kind === "find" && withXxmi(game, name)) return t("{name} comes with XXMI. Opens XXMI Launcher, which updates itself when it starts", { name });
  if (f.kind === "find") return t("Finds {name} on the mod's page or elsewhere on GameBanana, and installs it", { name });
  if (f.kind === "page") return t("Opens the mod's page on GameBanana. An add-on's page says which mod it goes into");
  if (f.kind === "on") return t("Turns on {name}, which this mod needs. Undo turns it off again", { name });
  if (f.kind === "orfix") return t("Adds the missing ORFix call to each part that needs it, which should fix wrong outline and reflection colors. Not checked on a real mod yet. A backup is kept and Undo puts it back");
  if (f.kind === "declare") return t("Adds the missing variables to {ini}, so the loader reads the lines that use them. Not checked on a real mod yet. A backup is kept and Undo puts the old file back", { ini: f.ini ?? "" });
  if (f.kind === "endif") return t("Adds the missing endif to {ini}, so the condition counts again. Not checked on a real mod yet. A backup is kept and Undo puts the old file back", { ini: f.ini ?? "" });
  if (f.kind === "rename") return t("Gives the second section in {ini} another name, so the loader reads both. Not checked on a real mod yet. A backup is kept and Undo puts the old file back", { ini: f.ini ?? "" });
  if (f.kind === "loader") return t("Opens XXMI Launcher, which updates {name} when it starts", { name });
  if (f.kind === "key") return f.to ? t("Changes the key from {old} to {key} in {ini}. Undo puts the old line back", { old: f.from ?? "", key: bindingLabel(f.to), ini: f.ini ?? "" }) : t("Press the key you want for this toggle, and gachamod writes it into {ini}. Undo puts the old line back", { ini: f.ini ?? "" });
  if (f.kind === "version") return t("Shows the versions in this mod. The one you pick goes into the game");
  if (f.kind === "allow") return t("Sets it up once for all mods like this");
  if (f.kind === "mine") return t("Only if you know where the program came from");
  if (f.kind === "first") return t("Puts this mod's file into the game and takes the other mod out of it. Both stay on");
  if (f.kind === "off") return t("Renames {ini} DISABLED_, so the loader uses the other copy. Undo puts it back", { ini: f.ini ?? "" });
  if (f.kind === "copies") return t("Puts DISABLED_ in front of the copies, so the game skips them. No file is deleted. Undo brings the old names back");
  return t("Changes {ini} to load {file}, which is in the mod. Undo puts the old line back", { file: (f.to ?? "").replace(/\\/g, "/"), ini: f.ini ?? "" });
}

export function fixIcon(game: GameId, f: ProblemFix): IconName {
  if (f.kind === "loader" || (f.kind === "find" && withXxmi(game, f.to))) return "external";
  if (f.kind === "find") return "install";
  if (f.kind === "page") return "browse";
  return f.kind === "on" ? "power" : f.kind === "version" ? "layers" : f.kind === "key" ? "keyboard" : "wand";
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

/** Download the library a "find" fix names. The mod's page is the next place to look when GameBanana has no file with it. */
async function getLibrary(game: GameId, m: ModProblems, name: string): Promise<boolean> {
  try {
    if (await queue.getLibrary(game, m.modId, name)) { toast(t("Getting {name}", { name }), false, showDownloads()); return true; }
    const page = m.source?.modId;
    toast(t("Couldn't find {name} on GameBanana. The mod's page may say where to get it", { name }), true, page ? { label: t("View mod page"), run: () => go({ view: "browse", modId: page }) } : undefined);
  } catch (e) { toast(errorText(e), true); }
  return false;
}

/** Which fix of a mod a lint fix is, for its Undo line. */
const lintFixKey = (f: ProblemFix) => `lint:${fileKey(f)}`;

/** Make a fix, with Undo. True when it worked. The Undo also stays in the mod's details (tools/MadeFixes.tsx). */
export async function applyFix(game: GameId, m: ModProblems, fix: ProblemFix): Promise<boolean> {
  if (fix.kind === "loader" || (fix.kind === "find" && withXxmi(game, fix.to))) return xxmi.open().then(() => true, (e) => { toast(errorText(e), true); return false; });
  if (fix.kind === "find") return getLibrary(game, m, fix.to ?? "");
  if (fix.kind === "page") { if (m.source) go({ view: "browse", modId: m.source.modId }); return true; }
  if (fix.kind === "on") return turnOnLibrary(game, fix);
  if (fix.kind === "allow") { showCodeAsk(game); return true; }
  if (fix.kind === "mine" || fix.kind === "first") {
    // the game's folder follows a moment later, and says so by itself (library/CodeAsk.tsx)
    try { await (fix.kind === "mine" ? codeMods.mine : codeMods.prefer)(game, m.modId); return true; } catch (e) { toast(errorText(e), true); return false; }
  }
  if (fix.kind === "version") { openVersionPicker({ game, modId: m.modId, name: m.name, all: fix.inis, now: fix.ini ?? "" }); return true; }
  const again = () => background(() => { emitApp({ type: "library-refresh", game }); return loadLint(game, true); });
  try {
    const backup = await modtools.fix(game, m.modId, fix);
    const label = t("{name}: {what}", { name: m.name, what: tb(backup.label) }), brief = t("Fixed the problem in the mod");
    recordBackups(label, [{ game, modId: m.modId, backup }], { brief, quiet: true });
    fixedNow(game, [{ modId: m.modId, fix }]);
    // the entry recordBackups just made, for the Undo beside where the fix was
    const entry = entries()[0], checked = again();
    if (entry?.label !== label) return true;
    noteFix(game, m.modId, { key: lintFixKey(fix), label: tb(backup.label), possible: isPossibleFix(fix), entry });
    const left = leftIn(game, m.modId), say = (n: number) => t("{label}.", { label: oneFixed(1, n, brief) });
    const id = toastUndo(entry, say(left), seeLeft(game, m.modId, left));
    // the check that follows can find something the fix brought up
    void checked.then(() => {
      const now = leftIn(game, m.modId);
      if (now !== left && entry.state === "done") retoast(id, say(now), { label: t("Undo"), run: () => worked(undo(entry, id)) }, false, seeLeft(game, m.modId, now) ?? null);
    });
    return true;
  } catch (e) {
    toast(errorText(e), true);
    void again();
    return false;
  }
}

interface MadeFiles { taken: Array<{ modId: string; name: string; fix: ProblemFix; backup: Backup }>; failed: number; reason: unknown }

/** Make these fixes one after the other, for a run over several mods (screens/fixes/run.ts), which records its Undo and says
 *  how it went. A mod that can't be changed doesn't stop the rest. Each leaves the list as soon as it's made. */
export async function makeFiles(game: GameId, todo: Array<{ m: ModProblems; fix: ProblemFix }>, onStep?: (modId: string) => void): Promise<MadeFiles> {
  const out: MadeFiles = { taken: [], failed: 0, reason: null };
  for (const { m, fix } of todo) {
    onStep?.(m.modId);
    try {
      out.taken.push({ modId: m.modId, name: m.name, fix, backup: await modtools.fix(game, m.modId, fix) });
      fixedNow(game, [{ modId: m.modId, fix }]);
    } catch (e) { out.failed++; out.reason ??= e; }
  }
  return out;
}
/** Leave the Undo of a run's fixes of a mod's files in the details of each mod. */
export function noteFiles(game: GameId, made: MadeFiles, of: number) {
  const entry = entries()[0];
  if (entry) for (const { modId, fix, backup } of made.taken) noteFix(game, modId, { key: lintFixKey(fix), label: tb(backup.label), possible: isPossibleFix(fix), entry, of: of > 1 ? of : undefined });
}

/** Download the mod's GameBanana file again (the same file when it is still there, else the newest). Its settings
 *  stay, like any update. When the only reason is missing files and GameBanana's list of the download has none of
 *  them, it says so instead: a new download changes nothing. Another file of the page may have them (an add-on was
 *  installed without the mod it goes over); on a page without one the author shipped the mod like that. */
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
        const others = installOrder(mod).some((f) => f.id !== file.id && !f.flagged && !isSourceFile(f)), one = wanted.length === 1 ? wanted[0]! : null;
        const text = others
          ? (one ? t("This file of the mod doesn't have {file} either. Another file on the mod's page may", { file: one }) : t("This file of the mod doesn't have them. Another file on the mod's page may"))
          : one ? t("{file} isn't in the GameBanana download either. Only the mod's author can fix this", { file: one })
          : t("The missing files aren't in the GameBanana download either. Only the mod's author can fix this");
        toast(text, true, { label: others ? t("See the other files") : t("View mod"), run: () => go({ view: "browse", modId: s.modId }) });
        return;
      }
    }
    await queueModFile(game, mod, file, m.modId, !same);
    toast(t("Downloading the mod again"), false, showDownloads());
  } catch (e) { toast(errorText(e), true); }
}
