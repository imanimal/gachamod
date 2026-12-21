// The search and filters at the top of Mods' Problems tab (library/Problems.tsx): words to find (a mod's name, its
// character, the problem's text), which kind of problem to show, and fixed or not. The game is the tab's own game,
// switched from the same row. Every panel on the tab reads them through ProblemFilterContext. Owner: MODTOOLS area.
import { createContext, useContext } from "react";

/** Which panel's problems show: broken files and warnings (Problems), mods a game update broke (Fixes), conflicts,
 *  key clashes, or all of them. */
export type ProblemKind = "all" | "broken" | "warnings" | "update" | "conflicts" | "keys";
/** "open": what still needs fixing; "fixed": what was fixed (a game update fix, or a fix made this session, with its
 *  Undo); "all": both. */
export type ProblemState = "all" | "open" | "fixed";
export interface ProblemFilter { search: string; kind: ProblemKind; state: ProblemState }

export const NO_FILTER: ProblemFilter = { search: "", kind: "all", state: "all" };
export const ProblemFilterContext = createContext<ProblemFilter>(NO_FILTER);
export const useProblemFilter = () => useContext(ProblemFilterContext);

/** Whether any filter is on, so a panel with nothing left says that the filters hid it, not that nothing is wrong. */
export const filtering = (f: ProblemFilter) => !!f.search.trim() || f.kind !== "all" || f.state !== "all";

/** The search's words, lowercased. */
export const filterWords = (f: ProblemFilter) => f.search.trim().toLowerCase().split(/\s+/).filter(Boolean);

/** Whether every word is somewhere in these texts (a mod's name, character, a problem's text). */
export function textMatches(words: string[], texts: Array<string | null | undefined>): boolean {
  if (!words.length) return true;
  const hay = texts.filter(Boolean).join(" ").toLowerCase();
  return words.every((w) => hay.includes(w));
}

/** Panels a kind shows. "broken" and "warnings" are the two halves of the Problems panel. */
const PANELS: Record<ProblemKind, ReadonlyArray<string>> = {
  all: ["problems", "fixes", "conflicts", "key-clashes"],
  broken: ["problems"],
  warnings: ["problems"],
  update: ["fixes"],
  conflicts: ["conflicts"],
  keys: ["key-clashes"],
};
/** Whether a panel shows under the filters. Conflicts and key clashes have nothing gachamod marks fixed, so "Fixed"
 *  hides them. */
export const showsPanel = (f: ProblemFilter, panel: string) =>
  PANELS[f.kind].includes(panel) && !(f.state === "fixed" && (panel === "conflicts" || panel === "key-clashes"));

/** Whether a problem of this severity shows in the Problems panel: "broken" is "bad", "warnings" the rest. */
export const showsSeverity = (f: ProblemFilter, severity: string) =>
  f.kind === "broken" ? severity === "bad" : f.kind === "warnings" ? severity !== "bad" : true;

/** One mod's problems that the filters keep: each problem matches the search with the mod's name and character, and
 *  its severity matches the kind. All of them when the mod's own name or character matches. */
export function keptProblems<P extends { severity: string; detail: string }>(
  f: ProblemFilter, words: string[], name: string, character: string | null | undefined, problems: P[], detailText: (p: P) => string,
): P[] {
  if (f.state === "fixed") return [];
  const byKind = problems.filter((p) => showsSeverity(f, p.severity));
  if (textMatches(words, [name, character])) return byKind;
  return byKind.filter((p) => textMatches(words, [name, character, detailText(p)]));
}
