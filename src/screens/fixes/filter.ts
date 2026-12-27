// The search and the kind of problem picked at the top of Mods > Problems. Owner: FIXES area.

/** "broken": files that stop a mod from showing right; "warnings": the rest of what the files say; "update": broken by a
 *  game update; "conflicts": mods that change the same parts; "keys": mods on the same key. */
export type ProblemKind = "all" | "broken" | "warnings" | "update" | "conflicts" | "keys";
export interface ProblemFilter { search: string; kind: ProblemKind }
export const NO_FILTER: ProblemFilter = { search: "", kind: "all" };

/** Whether anything is filtered, so an empty view says that the filters hid it and not that nothing is wrong. */
export const filtering = (f: ProblemFilter) => !!f.search.trim() || f.kind !== "all";

/** The search's words, lowercased. */
export const filterWords = (f: ProblemFilter) => f.search.trim().toLowerCase().split(/\s+/).filter(Boolean);

/** Whether every word is somewhere in these texts (a mod's name, character, a problem's text). */
export function textMatches(words: string[], texts: Array<string | null | undefined>): boolean {
  if (!words.length) return true;
  const hay = texts.filter(Boolean).join(" ").toLowerCase();
  return words.every((w) => hay.includes(w));
}

export const showsKind = (f: ProblemFilter, kind: ProblemKind) => f.kind === "all" || f.kind === kind;

/** One mod's problems that the filters keep: each problem matches the search with the mod's name and character, and its
 *  severity matches the kind. All of them when the mod's own name or character matches. */
export function keptProblems<P extends { severity: string }>(
  f: ProblemFilter, words: string[], name: string, character: string | null | undefined, problems: P[], text: (p: P) => string,
): P[] {
  const byKind = problems.filter((p) => showsKind(f, p.severity === "bad" ? "broken" : "warnings"));
  if (textMatches(words, [name, character])) return byKind;
  return byKind.filter((p) => textMatches(words, [name, character, text(p)]));
}
