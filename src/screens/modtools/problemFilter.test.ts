import { describe, expect, it } from "vitest";
import { filtering, filterWords, keptProblems, NO_FILTER, showsPanel, showsSeverity, textMatches, type ProblemFilter } from "./problemFilter";

const f = (p: Partial<ProblemFilter>): ProblemFilter => ({ ...NO_FILTER, ...p });
const problems = [
  { severity: "bad", detail: "Missing texture Body.dds" },
  { severity: "warn", detail: "No ORFix call for the outline" },
];
const text = (p: { detail: string }) => p.detail;

describe("the Problems tab's search", () => {
  it("needs every word, in any case, across the texts", () => {
    expect(textMatches(filterWords(f({ search: "  ellen BODY " })), ["Ellen maid", null, "Missing texture Body.dds"])).toBe(true);
    expect(textMatches(filterWords(f({ search: "ellen hair" })), ["Ellen maid", "Missing texture Body.dds"])).toBe(false);
    expect(textMatches([], [])).toBe(true);
  });

  it("keeps all of a mod's problems when its name or character matches", () => {
    expect(keptProblems(f({ search: "jane" }), ["jane"], "Maid outfit", "Jane Doe", problems, text)).toEqual(problems);
  });

  it("keeps only the problems whose text matches otherwise", () => {
    expect(keptProblems(f({ search: "orfix" }), ["orfix"], "Maid outfit", "Ellen", problems, text)).toEqual([problems[1]]);
    expect(keptProblems(f({ search: "nothing" }), ["nothing"], "Maid outfit", "Ellen", problems, text)).toEqual([]);
  });
});

describe("the Problems tab's filters", () => {
  it("split the Problems panel into broken files and warnings", () => {
    expect(keptProblems(f({ kind: "broken" }), [], "Maid outfit", null, problems, text)).toEqual([problems[0]]);
    expect(keptProblems(f({ kind: "warnings" }), [], "Maid outfit", null, problems, text)).toEqual([problems[1]]);
    expect(showsSeverity(f({ kind: "all" }), "warn")).toBe(true);
  });

  it("show one panel per kind, and every panel with no kind", () => {
    expect(["problems", "fixes", "conflicts", "key-clashes"].every((p) => showsPanel(NO_FILTER, p))).toBe(true);
    expect(showsPanel(f({ kind: "update" }), "fixes")).toBe(true);
    expect(showsPanel(f({ kind: "update" }), "problems")).toBe(false);
    expect(showsPanel(f({ kind: "keys" }), "key-clashes")).toBe(true);
    expect(showsPanel(f({ kind: "broken" }), "conflicts")).toBe(false);
  });

  it("hide what nothing marks fixed under Fixed, and every open problem with it", () => {
    expect(showsPanel(f({ state: "fixed" }), "conflicts")).toBe(false);
    expect(showsPanel(f({ state: "fixed" }), "key-clashes")).toBe(false);
    expect(showsPanel(f({ state: "fixed" }), "fixes")).toBe(true);
    expect(keptProblems(f({ state: "fixed" }), [], "Maid outfit", null, problems, text)).toEqual([]);
  });

  it("count as on only when something narrows the list", () => {
    expect(filtering(NO_FILTER)).toBe(false);
    expect(filtering(f({ search: "   " }))).toBe(false);
    expect(filtering(f({ state: "open" }))).toBe(true);
    expect(filtering(f({ kind: "conflicts" }))).toBe(true);
  });
});
