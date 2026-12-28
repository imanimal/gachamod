// What a card in Mods > Problems says names the thing that is wrong: files, versions, parts, mods. Never only that something is.
import { describe, expect, it, vi } from "vitest";
import type { FixVotes, ModHealthRow, Problem } from "../../lib/api";
import type { Card, ModCard } from "./cards";

vi.mock("../../lib/fixes", () => ({ fixerName: (n: string) => n, onlyWrong: (r: ModHealthRow) => !!r.wrong && !r.swaps, votesLine: (v?: FixVotes | null) => (v ? `${v.yes} yes, ${v.no} no` : null) }));
vi.mock("../browse/versions", async () => ({ versionLine: (f: { to: string; inis: string[] }, names?: boolean) => `${f.to}: pick 1 of ${f.inis.length}${names ? `: ${f.inis.join(", ")}` : ""}` }));
vi.mock("../modtools/problems", () => ({}));
const { actWords, cardLine, fileLine, moreLine, updateLine } = await import("./words");

const problem = (over: Partial<Problem>): Problem => ({ kind: "cut_off", severity: "bad", ini: null, detail: "Coat_P.ucas is only partly there", fix: null, ...over }) as Problem;
const row = (over: Partial<ModHealthRow>): ModHealthRow => ({ modId: "a", name: "A", enabled: true, status: "broken", reasons: [], since: null, tool: null, swaps: 1, ...over }) as ModHealthRow;
const version = (to: string, inis: string[]) => problem({ kind: "versions", detail: "x", fix: { kind: "version", ini: inis[0]!, from: null, to, inis } as Problem["fix"] });

describe("what a problem card says", () => {
  it("is the check's own words, with the file", () => { expect(fileLine(problem({}))).toBe("Coat_P.ucas is only partly there"); });
  it("names each choice of a mod with several, and all there is to pick", () => {
    const card = { type: "mod", act: "choose", lint: { problems: [version("Outfit", ["Coat", "NoMask"]), version("Weapon", ["Long", "Big", "Small"])] } } as unknown as ModCard;
    expect(cardLine(card)).toBe("Outfit: pick 1 of 2: Coat, NoMask. Weapon: pick 1 of 3: Long, Big, Small");
    expect(moreLine(card)).toBe(null);
  });
  it("says on the button how the fix went for others, and in the sentence once it failed for most", () => {
    const card = (act: string, votes: FixVotes | null) => ({ type: "mod", act, health: row({ reasons: ["The mod still points to Belle's old hair"], votes }) }) as unknown as ModCard;
    const wrong = "A game update broke it. The mod still points to Belle's old hair", good = { yes: 41, no: 4, own: false, fails: false }, bad = { yes: 12, no: 33, own: false, fails: true };
    expect([cardLine(card("fix", null)), actWords("zzz", card("fix", null)).title]).toEqual([wrong, "Makes the checked fix. Undo puts the files back"]);
    expect([cardLine(card("fix", good)), actWords("zzz", card("fix", good)).title]).toEqual([wrong, "Makes the checked fix. Undo puts the files back. 41 yes, 4 no"]);
    expect([cardLine(card("try", bad)), actWords("zzz", card("try", bad)).title]).toEqual([`${wrong}. The fix didn't work for 33 of 45 players`, "12 yes, 33 no. Undo puts the files back"]);
    // a card about something else says nothing about the fix
    expect(cardLine(card("wait", bad))).toBe(wrong);
  });
  it("counts in words what else is wrong", () => {
    const card = (...problems: Problem[]) => ({ type: "mod", act: "wait", health: row({ status: "unfixable", reasons: ["The 2.5 update changed Jane's model, so this mod needs an update from the author"], needsAuthor: true }), lint: { problems } }) as unknown as ModCard;
    expect(cardLine(card(problem({})))).toBe("The 2.5 update changed Jane's model, so this mod needs an update from the author");
    expect([card(), card(problem({})), card(problem({}), problem({}))].map(moreLine)).toEqual([null, "1 more problem", "2 more problems"]);
  });
  it("says what a game update broke, and counts only what doesn't fit", () => {
    expect(updateLine(row({ since: "2.5", reasons: ["The mod still points to Evelyn's old Body"] }))).toBe("Broken since the 2.5 update. The mod still points to Evelyn's old Body");
    expect(updateLine(row({ status: "partly", reasons: ["2 of the mod's 9 hashes are from before 2.5"] }))).toBe("2 of the mod's 9 hashes are from before 2.5");
    expect(updateLine(row({ since: "2.5", reasons: ["a", "b", "c", "d", "e"] }))).toBe("Broken since the 2.5 update. a. b. c. and 2 more");
  });
  it("names the parts of a conflict, by their hashes when nobody named them", () => {
    const conflict = (parts: string[]) => ({ type: "conflict", act: "choose", mods: [{}, {}], group: { hashes: ["0a1b2c3d", "11223344"], character: "Belle", mods: [{ parts }] } }) as unknown as Card;
    expect(cardLine(conflict(["Hair (0a1b2c3d)", "Body (11223344)"]))).toBe("Only one of these can show right. Both change Hair and Body");
    expect(cardLine(conflict([]))).toBe("Only one of these can show right. They change the same parts of Belle: 0a1b2c3d and 11223344");
  });
  it("says what a key changes in which mod", () => {
    const keys = (fix: "check" | "key", ...labels: string[]) => ({ type: "keys", act: fix === "key" ? "free" : "gate", mods: [{ modId: "a", name: "Coat" }, { modId: "b", name: "Dress" }], clashes: labels.map((label) => ({ label, fix, others: [], keys: [{ what: "Jacket", name: "Coat" }, { what: "Hair", modId: "b", name: "Dress", label, moves: fix === "key", toLabel: fix === "key" ? "Ctrl+F8" : null }] })) }) as unknown as Card;
    expect(cardLine(keys("key", "J"))).toBe("J changes all of these at once: Jacket in Coat and Hair in Dress");
    expect(actWords("zzz", keys("key", "J"))).toMatchObject({ label: "Use a free key", title: "Dress: Ctrl+F8 instead of J. Undo puts the files back" });
    expect(cardLine(keys("check", "J"))).toBe("J also works while somebody else is on screen: Jacket in Coat and Hair in Dress");
    expect(cardLine(keys("check", "J", "K"))).toBe("J and K also work while somebody else is on screen: Coat and Dress");
  });
});
