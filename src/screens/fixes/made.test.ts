// History in Mods > Problems: how a fix went, which one it was, what an Undo takes along, and the headings.
import { describe, expect, it } from "vitest";
import type { FixMade, ModEntry, ModHealthRow, ProblemFix } from "../../lib/api";
import type { FailedFix } from "../../lib/failedFixes";
import { fileKey } from "../modtools/fixKinds";
import { canRedo, canSay, canUndo, doneLine, fixKey, madeList, partsOf, saidOf, undoChain, whatWasDone } from "./made";

let id = 0;
const made = (modId: string, at: number, over: Partial<FixMade> = {}): FixMade => ({ id: ++id, modId, name: modId, at, what: `Fixed ${modId} for the game update (3 hashes)`, tool: "", files: 1, backup: `b${id}`, gone: false, undone: false, moved: false, redo: null, touched: ["mod.ini"], ...over });
const mods = new Map(["a", "b", "c"].map((m) => [m, { id: m, name: m, installedAt: 10 } as unknown as ModEntry]));
const broken = new Map([["a", { status: "unfixable" }], ["b", { status: "partly" }]]) as unknown as Map<string, ModHealthRow>;
const list = (l: FixMade[], failed: FailedFix[] = [], health = new Map<string, ModHealthRow>()) => madeList([...l].sort((x, y) => y.at - x.at || y.id - x.id), mods, health, failed);

describe("an entry", () => {
  it("says how the fix went", () => {
    const l = [made("a", 100), made("a", 90), made("b", 80), made("c", 70, { undone: true, redo: "r" }), made("c", 60, { backup: null, tool: "ZZZ Mod Fixer", files: 0 }), made("c", 50)];
    const said = [{ entry: l[5]!.id, modId: "c", fix: "hashes:3", mark: "", at: 1 }];
    // only the newest fix of a mod that is still broken can be why
    expect(list(l, said, broken).map((m) => m.outcome)).toEqual(["still", "worked", "worked", "undone", "nothing", "wrong"]);
    // a repair of the files has nothing to do with the game update
    expect(list([made("a", 100, { what: "mod.ini now uses Body.dds" })], [], broken)[0]!.outcome).toBe("worked");
  });

  it("names each file once", () => {
    const line = (what: string, touched: string[]) => doneLine(list([made("a", 100, { what, touched })])[0]!);
    expect(line("Closed the open if in Hair/Tea.ini", ["Hair/Tea.ini"])).toBe("Closed the open if in Hair/Tea.ini");
    expect(line("Fixed a for the game update (3 hashes)", ["Hair/Tea.ini", "Body.ini"])).toBe("Swapped 3 outdated hashes in Tea.ini and Body.ini");
    expect(line("Turned off the old copy BACKUP_x.ini", ["BACKUP_x.ini", "DISABLED_BACKUP_x.ini"])).toBe("Turned off the old copy BACKUP_x.ini");
  });

  it("knows what the player said, also from before answers were kept", () => {
    const l = [made("c", 100, { vote: true }), made("c", 90, { vote: false }), made("c", 80), made("c", 70), made("c", 60, { vote: false, undone: true })];
    const said = list(l, [{ entry: l[3]!.id, modId: "c", fix: "hashes:3", mark: "", at: 1 }]);
    expect(said.map(saidOf)).toEqual([true, false, null, false, false]);
    expect(said.map((m) => m.outcome)).toEqual(["worked", "wrong", "worked", "wrong", "undone"]);
  });

  it("says why it can't be undone instead of offering it", () => {
    const [gone, moved, updated, removed, fine] = list([made("a", 104, { gone: true }), made("a", 103, { moved: true }), made("a", 5), made("x", 4), made("b", 200)]).sort((x, y) => x.id - y.id);
    expect([gone, moved, updated, removed, fine].map((m) => [m!.noUndo, canUndo(m!)])).toEqual([["gone", false], ["moved", false], ["updated", false], ["removed", false], [undefined, true]]);
    expect([gone, moved, updated, removed, fine].map((m) => canSay(m!))).toEqual([true, true, false, false, true]);
  });

  it("can be made again once undone, while its files still fit", () => {
    const [back, stale] = list([made("a", 100, { undone: true, redo: "r" }), made("a", 5, { undone: true, redo: "r" })]);
    expect([canRedo(back!), canUndo(back!), canRedo(stale!)]).toEqual([true, false, false]);
  });

  it("reads which fix it was from what the backup says, the way the check names it", () => {
    const f = (kind: string, ini: string): ProblemFix => ({ kind, ini, from: null, to: null, inis: [] });
    const key = (what: string, tool = "") => fixKey({ what, tool });
    expect(key("Fixed Maid (v2) for the game update (3 hashes)")).toBe("hashes:3");
    expect(key("Fixed Maid for the game update (1 hash)")).toBe("hashes:1");
    expect(key("Fixed Maid for the game update")).toBe("hashes:0");
    expect(key("1/merged.ini now uses Textures/Body.dds")).toBe(fileKey(f("point", "1/merged.ini")));
    expect(key("Turned off ORFix.ini")).toBe(fileKey(f("off", "ORFix.ini")));
    expect(key("Turned off the old copy BACKUP_x.ini")).toBe(fileKey(f("copies", "BACKUP_x.ini")));
    expect(key("Turned off 3 old copies")).toBe(fileKey(f("copies", "x.ini")));
    expect(key("Added the ORFix call to 2 inis")).toBe(fileKey(f("orfix", "x.ini")));
    expect(key("Closed the open if in a.ini")).toBe(fileKey(f("endif", "a.ini")));
    expect(key("Set up the missing variables in a.ini")).toBe(fileKey(f("declare", "a.ini")));
    expect(key("Gave the second sections in a.ini their own names")).toBe(fileKey(f("rename", "a.ini")));
    expect(key("Changed the key of [KeySwapBracelet] in 1/merged.ini from _ to -")).toBe(fileKey(f("key", "1/merged.ini")));
    expect(key("Kept 1/a.ini on and turned off 2 others")).toBe(fileKey(f("keep", "1/a.ini")));
    // the check remembers a fixer's run itself, and files from another download were picked by hand
    expect([key("Ran ZZZ Mod Fixer on Maid", "ZZZ Mod Fixer"), key("Put 2 inis from Fix into the mod")]).toEqual([null, null]);
  });

  it("says what was done without the mod's name", () => {
    expect(whatWasDone(made("Maid", 1))).toBe("Swapped 3 outdated hashes");
    expect(whatWasDone(made("Maid", 1, { what: "Ran ZZZ Mod Fixer on Maid", tool: "ZZZ Mod Fixer" }))).toBe("Ran ZZZ Mod Fixer");
    expect(whatWasDone(made("Maid", 1, { what: "Took back the wrong fix in Maid" }))).toBe("Took back a wrong fix");
  });
});

describe("Undo", () => {
  it("takes the later fixes of the same files along, newest first", () => {
    const first = made("a", 100), other = made("a", 110, { touched: ["other.ini"] }), second = made("a", 120, { touched: ["mod.ini", "Body.buf"] }), third = made("a", 130, { touched: ["Body.buf"] }), b = made("b", 140);
    const all = list([first, other, second, third, b]);
    const chain = (...ids: number[]) => undoChain(all.filter((m) => ids.includes(m.id)), all).map((m) => m.id);
    expect(chain(first.id)).toEqual([third.id, second.id, first.id]);
    expect(chain(third.id)).toEqual([third.id]);
    expect(chain(other.id, b.id)).toEqual([b.id, other.id]);
  });

  it("leaves out what is undone already or has no backup", () => {
    const first = made("a", 100), undone = made("a", 110, { undone: true }), none = made("a", 120, { backup: null });
    const all = list([first, undone, none]);
    expect(undoChain(all, all).map((m) => m.id)).toEqual([first.id]);
  });
});

describe("the headings", () => {
  const day = (at: number) => (at >= 100 ? "Today" : "Earlier");
  it("are one for each time and one for each run over several mods", () => {
    const l = [made("a", 130), made("a", 120, { backup: "r1" }), made("b", 119, { backup: "r2" }), made("c", 110), made("b", 50)];
    const parts = partsOf(list(l), [["r1", "r2"]], day);
    expect(parts.map((p) => [p.title, p.run, p.list.length])).toEqual([["Today", false, 1], ["2 mods in one go", true, 2], ["Today", false, 1], ["Earlier", false, 1]]);
  });
  it("drop a run whose other fixes are filtered out", () => {
    expect(partsOf(list([made("a", 120, { backup: "r1" })]), [["r1", "r2"]], day).map((p) => p.run)).toEqual([false]);
  });
});
