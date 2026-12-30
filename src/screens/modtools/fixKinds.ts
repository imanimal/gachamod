// The kinds of fix the check of a mod's files offers (modtools.lint), sorted by who has to decide. Owner: MODTOOLS area.
import type { Problem, ProblemFix } from "../../lib/api";

/** Kinds nobody has checked on a real mod yet (docs/testing.md, "Still to check"): the ORFix call, and what the loader
 *  refuses (ini/refused.rs). They are only ever tried: "Try a fix" and Try all, never Fix all. */
export const POSSIBLE: ReadonlySet<string> = new Set(["orfix", "declare", "endif", "rename"]);
export const isPossibleFix = (f: ProblemFix) => POSSIBLE.has(f.kind);
/** The player picks which file or version stays, or says whether a program goes into the game. */
export const CHOICE: ReadonlySet<string> = new Set(["keep", "version", "first", "mine", "allow"]);
/** What helps is somewhere else: another download ("find"), Browse ("page"), XXMI Launcher ("loader"), or another mod to turn on ("on"), which
 *  changes the whole game (RabbitFX also removes the censor). */
export const ELSEWHERE: ReadonlySet<string> = new Set(["on", "find", "page", "loader"]);

/** What can be done about a problem: a checked fix gachamod makes, one nobody checked, a choice for the player, a way
 *  elsewhere, one to try again (it didn't work here before), or nothing. */
export type FixState = "fix" | "try" | "choose" | "go" | "again" | "none";
export function fileFix(p: Problem, failed = false): FixState {
  if (!p.fix) return "none";
  if (failed) return "again";
  // no key it was surely meant to be: the player presses one
  if (p.fix.kind === "key" && !p.fix.to) return "choose";
  // one that didn't work for most players is only tried, whoever checked it
  return isPossibleFix(p.fix) ? "try" : CHOICE.has(p.fix.kind) ? "choose" : ELSEWHERE.has(p.fix.kind) ? "go" : p.votes?.fails ? "try" : "fix";
}

/** Which fix of a mod's files it is, for the ones that don't work (lib/failedFixes.ts). `fixes/made.ts` reads the same key
 *  from what a backup says was done. */
export const fileKey = (f: ProblemFix) => `${f.kind}:${f.kind === "copies" || f.kind === "orfix" ? "" : f.ini ?? ""}`;

/** A missing file or broken part with no fix in the mod's files: downloading the mod again may bring the file back. */
export const needsDownload = (shown: Problem[]) => shown.some((p) => !p.fix && (p.severity === "bad" || p.kind === "missing_file"));
