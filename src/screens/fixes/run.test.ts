// A run over several cards in Mods > Problems: one Undo step, one message, and each card's step on the way.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ModProblems, Problem } from "../../lib/api";
import type { Card, ModCard } from "./cards";
import type { Made } from "./made";

const fake = vi.hoisted(() => ({
  log: [] as string[],
  toasts: [] as Array<{ text: string; buttons: Array<string | undefined>; bad?: boolean; press?: () => void }>,
  steps: [] as Array<{ label: string; quiet?: boolean; undo: () => Promise<unknown>; redo: () => Promise<unknown> }>,
  noted: [] as Array<{ modId: string; key: string; possible: boolean; of?: number }>,
  excluded: new Set<string>(), held: new Set<string>(), still: new Set<string>(),
  runs: [] as string[][], prefs: {} as Record<string, unknown>,
  /** What is still wrong in a mod's files after a fix. */
  left: {} as Record<string, number>, opened: [] as string[],
}));
vi.mock("../../lib/api", () => ({
  errorText: (e: Error) => e.message, errorKind: () => "",
  backups: { restore: async (id: string) => { if (fake.held.has(id)) throw new Error("in use"); fake.log.push(`restore ${id}`); return { id: `${id}'` }; } },
  modKeys: { rebindMany: async (_: string, id: string, moves: Array<{ target: { section: string }; binding: string }>) => {
    if (fake.held.has(id)) throw new Error("in use");
    fake.log.push(`keys ${id} ${moves.map((m) => `${m.target.section}=${m.binding}`)}`);
    return { backup: { id: `k-${id}`, label: "x" }, note: null };
  } },
  modtools: { ignoreConflicts: async (_: string, groups: string[][], on: boolean) => { fake.log.push(`conflicts ${JSON.stringify(groups)} ${on}`); } }, library: {},
}));
vi.mock("../../lib/fixes", () => ({
  fixMods: async (_: string, ids: string[]) => { fake.log.push(`fixMods ${ids}`); return 1; },
  runUpdates: async (_: string, ids: string[]) => {
    fake.log.push(`update ${ids}`);
    const changed = ids.map((modId) => ({ b: { modId, name: modId, backup: { id: `u-${modId}`, label: `Fixed ${modId}` } } }));
    return { ids, before: new Map(), out: { changed, untouched: 0, skipped: [] }, checkError: null, fixed: ids.filter((i) => !fake.still.has(i)), still: ids.filter((i) => fake.still.has(i)), extra: [], errors: [], undoable: changed.map((c) => c.b) };
  },
  recordFixes: (_: string, label: string, __: unknown, changed: Array<{ backup: { id: string } }>) => { const e = { label, undo: async () => { fake.log.push(`undo ${changed.map((c) => c.backup.id)}`); }, redo: async () => {} }; fake.steps.push(e); return e; },
  noteFix: (_: string, modId: string, f: { key: string; possible: boolean; of?: number }) => { fake.noted.push({ modId, key: f.key, possible: f.possible, of: f.of }); },
  healthNow: () => new Map(), fixWarningsPref: { get: () => true },
  reloadHealth: async () => {}, skippedLine: () => "", viewMade: () => ({ label: "View history", run: () => {} }),
  stillBroken: (names: string[], n: number) => (names.length === n && n ? `Still broken: ${names.join(", ")}` : `${n} still broken`),
}));
vi.mock("../../lib/holds", () => ({ holdsNow: () => ({}), holdMods: async (_: string, mods: Array<{ id: string }>, kind: string) => { fake.log.push(`hold ${mods.map((m) => m.id)} ${kind}`); return { undo: async () => { fake.log.push("unhold"); }, redo: async () => {} }; }, releaseMods: async () => null }));
vi.mock("../../lib/history", () => ({ linkToast: () => {}, worked: (p: unknown) => p, undo: async (e: { undo: () => Promise<unknown> }) => e.undo(), record: (op: (typeof fake.steps)[number], quiet?: boolean) => { fake.steps.push({ ...op, quiet }); return op; } }));
vi.mock("../../lib/store", () => ({ emitApp: () => {} }));
vi.mock("../../ui/toast", () => ({ toast: (text: string, bad?: boolean, a?: { label: string }, b?: { label: string; run: () => void }) => { fake.toasts.push({ text, bad, buttons: [a?.label, b?.label], press: b?.run as (() => void) | undefined }); return 1; } }));
vi.mock("../../ui/KeyEditor", () => ({ keysChanged: () => {}, recordBackups: (label: string, taken: Array<{ backup: { id: string } }>, o?: { brief?: string }) => { fake.log.push(`one step: ${label} | ${o?.brief} | ${taken.map((x) => x.backup.id)}`); } }));
vi.mock("../library/data", () => ({}));
vi.mock("../library/actions", () => ({ keysOnlyOnScreen: async (_: string, list: Array<{ id: string }>, cant: string[]) => { fake.log.push(`gate ${list.map((m) => m.id)}, not ${cant}`); } }));
vi.mock("../library/problemsPlace", () => ({ problemsPlace: () => undefined, openProblemOf: (id: string) => { fake.opened.push(id); } }));
vi.mock("../library/noAutoFix", () => ({ excludedMods: async () => fake.excluded }));
vi.mock("../modtools/problems", () => ({
  applyFix: async (_: string, m: ModProblems, f: { ini: string }) => { fake.log.push(`apply ${m.modId} ${f.ini}`); return true; },
  makeFiles: async (_: string, todo: Array<{ m: ModProblems; fix: { ini: string } }>, onStep: (id: string) => void) => {
    const taken = [];
    for (const { m, fix } of todo) { onStep(m.modId); fake.log.push(`make ${m.modId} ${fix.ini}`); taken.push({ modId: m.modId, name: m.modId, fix, backup: { id: `f-${m.modId}-${fix.ini}`, label: "x" } }); }
    return { taken, failed: 0, reason: null };
  },
  lintNow: () => Object.entries(fake.left).map(([modId, n]) => ({ modId, problems: Array(n).fill({}) })), shownProblems: (_: unknown, __: string, m: { problems: unknown[] }) => m.problems,
  noteFiles: () => {}, loadLint: async () => {}, modKey: (g: string, id: string) => `${g}:${id}`, problemKey: (p: Problem) => p.detail,
  ignoredPref: { get: () => (fake.prefs.ignored ?? {}) as Record<string, string[]>, set: async (v: unknown) => { fake.prefs.ignored = v; } },
}));
vi.mock("./data", () => ({
  conflictList: { change: () => {} }, clashList: { read: async () => { fake.log.push("clashes"); } }, madeStore: { read: async () => {} }, noteRun: async (_: string, ids: string[]) => { fake.runs.push(ids); },
  ignoredClashesPref: { get: () => (fake.prefs.clashes ?? {}) as Record<string, string[]>, set: async (v: unknown) => { fake.prefs.clashes = v; } },
}));
const { fixCards, runAgain, freeKeys, gateKeys, ignoreCards, turnMade } = await import("./run");
const { stepNow } = await import("./steps");

const never = () => false;
const problem = (ini: string, kind = "point"): Problem => ({ kind: "missing_file", severity: "warn", detail: ini, ini, fix: { kind, ini, from: null, to: null, inis: [] } });
const card = (id: string, act: ModCard["act"], inis: string[], update = false): ModCard => ({
  type: "mod", id: `m:${id}`, modId: id, name: id, on: true, newer: false, act, view: "fix",
  lint: inis.length ? { modId: id, name: id, enabled: true, source: null, problems: inis.map((i) => problem(i, act === "try" ? "orfix" : "point")) } : null,
  health: update ? { modId: id, name: id, enabled: true, status: "broken", reasons: [], since: null, tool: null, swaps: 1, needsAuthor: false, tried: null, reviewed: act !== "try" } : null,
});
beforeEach(() => { Object.assign(fake, { log: [], toasts: [], steps: [], noted: [], excluded: new Set(), held: new Set(), still: new Set(), runs: [], prefs: {}, left: {}, opened: [] }); });

describe("a run over several mods", () => {
  it("makes files and game update fixes as one step with one message", async () => {
    await fixCards("zzz", [card("a", "fix", ["x.ini", "y.ini"], true), card("b", "fix", [], true), card("c", "fix", ["z.ini"])], "fix", never);
    expect(fake.log).toEqual(["make a x.ini", "make a y.ini", "make c z.ini", "update a,b"]);
    expect(fake.toasts).toMatchObject([{ text: "Fixed 3 mods. Undo puts the files back", bad: false, buttons: ["Undo", "View history"] }]);
    expect(fake.steps.map((s) => s.label)).toEqual(["Fixed 3 mods"]);
    await fake.steps[0]!.undo();
    expect(fake.log.at(-1)).toBe("undo f-a-x.ini,f-a-y.ini,f-c-z.ini,u-a,u-b");
    // remembered, so History can undo it as one later
    expect(fake.runs).toEqual([["f-a-x.ini", "f-a-y.ini", "f-c-z.ini", "u-a", "u-b"]]);
    expect(["a", "b", "c"].map((id) => stepNow(`m:${id}`))).toEqual(["done", "done", "done"]);
  });

  it("never counts a mod as fixed whose card stays", async () => {
    Object.assign(fake.left, { b: 1, c: 2 });
    const all = ["a", "b", "c"].map((id) => card(id, "fix", [`${id}.ini`]));
    await fixCards("zzz", all, "fix", never);
    expect(fake.toasts[0]!.text).toBe("Fixed 1 mod. 2 more still have another problem. Undo puts the files back");
    expect(fake.steps[0]!.label).toBe("Fixed problems in 3 mods");
    await fixCards("zzz", all.slice(1), "fix", never);
    expect(fake.toasts[1]!.text).toBe("Fixed a problem in 2 mods, and something else is still wrong there. Undo puts the files back");
  });

  it("says how many of one mod's problems are fixed, with a way to the rest", async () => {
    fake.left.a = 1;
    await fixCards("zzz", [card("a", "fix", ["x.ini", "y.ini"])], "fix", never);
    expect(fake.toasts[0]).toMatchObject({ text: "Fixed 2 of 3 problems in the mod. Undo puts the files back", buttons: ["Undo", "See the other one"] });
    fake.toasts[0]!.press!();
    expect(fake.opened).toEqual(["a"]);
    fake.left.a = 0;
    await fixCards("zzz", [card("a", "fix", ["x.ini", "y.ini"])], "fix", never);
    expect(fake.toasts[1]).toMatchObject({ text: "Fixed the mod. Undo puts the files back", buttons: ["Undo", "View history"] });
  });

  it("says a fix nobody checked was only tried, and which are still broken", async () => {
    fake.still.add("b");
    await fixCards("zzz", [card("a", "try", ["x.ini"]), card("b", "try", [], true)], "try", never);
    expect(fake.toasts[0]!.text).toBe("Tried a fix on 1 mod. Look at it in game. Still broken: b. Undo puts the files back");
    expect(fake.noted).toEqual([{ modId: "b", key: "health", possible: true, of: 2 }]);
  });

  it("leaves out mods excluded from automatic fixes and says so", async () => {
    fake.excluded.add("a");
    await fixCards("zzz", [card("a", "fix", ["x.ini"]), card("b", "fix", ["y.ini"]), card("c", "fix", ["z.ini"])], "fix", never);
    expect(fake.log).toEqual(["make b y.ini", "make c z.ini"]);
    expect(fake.toasts[0]!.text).toContain("Left out 1 mod excluded from automatic fixes");
    // the same mod by hand
    await fixCards("zzz", [card("a", "fix", ["x.ini"])], "fix", never);
    expect(fake.log.at(-1)).toBe("apply a x.ini");
  });

  it("tries the selected ones that didn't help once more, and says which it left out", async () => {
    const all = ["a", "b", "c"].map((id) => card(id, "again", [`${id}.ini`])), failed = () => true;
    fake.excluded.add("a");
    await runAgain("zzz", all, failed);
    expect(fake.log).toEqual(["make b b.ini", "make c c.ini"]);
    expect(fake.toasts[0]!.text).toContain("Tried a fix on 2 mods. Look at them in game. Left out 1 mod excluded from automatic fixes");
    // one alone is by hand, and a run with nothing but left out ones says so
    await runAgain("zzz", [all[0]!], failed);
    expect(fake.log.at(-1)).toBe("apply a a.ini");
    fake.excluded.add("b");
    await runAgain("zzz", all.slice(0, 2), failed);
    expect(fake.toasts.at(-1)!.text).toBe("Left out 2 mods excluded from automatic fixes");
    expect(fake.log.length).toBe(3);
  });

  it("does nothing it wasn't asked: Fix leaves cards that only have something to try", async () => {
    await fixCards("zzz", [card("a", "try", ["x.ini"], true)], "fix", never);
    expect(fake.log).toEqual([]);
  });

  it("comes one after the other when pressed twice", async () => {
    await Promise.all([fixCards("zzz", [card("a", "fix", ["x.ini"])], "fix", never), fixCards("zzz", [card("b", "fix", [], true)], "fix", never)]);
    expect(fake.log).toEqual(["apply a x.ini", "fixMods b"]);
  });
});

describe("Only while on screen", () => {
  it("does the mods that can take it, and names the ones that can't", async () => {
    const key = (modId: string, fixable: boolean, onScreen = false) => ({ modId, name: modId.toUpperCase(), fixable, onScreen });
    const card = { type: "keys", mods: ["a", "b", "c"].map((id) => ({ modId: id, name: id, mod: { id } })), clashes: [{ label: "F6", keys: [key("a", true), key("b", false)] }, { label: "F7", keys: [key("a", true), key("b", false), key("c", true, true)] }] };
    await gateKeys("zzz", card as unknown as Parameters<typeof gateKeys>[1]);
    expect(fake.log).toEqual(["gate a, not B", "clashes"]);
  });
});

describe("Use a free key", () => {
  const key = (modId: string, section: string, label: string, to: string | null, moves = true) => ({ modId, name: modId.toUpperCase(), ini: "m.ini", section, field: "key", index: 0, label, moves, to, toLabel: to && to.replace("ctrl VK_", "Ctrl+") });
  const card = { type: "keys", mods: [{ modId: "a", name: "A" }, { modId: "b", name: "B" }], clashes: [
    { label: "J", fix: "key", keys: [key("a", "KeyTop", "J", null, false), key("b", "KeyHat", "J", "ctrl VK_F8")] },
    { label: "K", fix: "key", keys: [key("a", "KeyLeg", "K", null, false), key("b", "KeyBow", "K", "ctrl VK_F9")] },
    { label: "LB", fix: "key", keys: [key("a", "KeyPad", "LB", null, false), key("b", "KeyPad", "LB", null)] },
  ] } as unknown as Parameters<typeof freeKeys>[1];
  it("moves every key it found a free one for as one step, and leaves the first mod and what has none", async () => {
    await freeKeys("zzz", card);
    const said = "B: Ctrl+F8 instead of J and Ctrl+F9 instead of K";
    expect(fake.log).toEqual(["keys b KeyHat=ctrl VK_F8,KeyBow=ctrl VK_F9", `one step: ${said} | ${said} | k-b`, "clashes"]);
  });
  it("says why nothing happened when the game holds the files", async () => {
    fake.held.add("b");
    await freeKeys("zzz", card);
    expect([fake.log, fake.toasts.map((x) => x.text)]).toEqual([["clashes"], ["in use"]]);
  });
});

describe("Ignore", () => {
  it("sets every kind of card aside as one step", async () => {
    const conflict = { type: "conflict", id: "c:a+b", group: { mods: [{ modId: "a" }, { modId: "b" }] } } as unknown as Card;
    const keys = { type: "keys", id: "k:F6|a+b", clashes: [{ label: "F6", keys: [{ modId: "b" }, { modId: "a" }] }] } as unknown as Card;
    await ignoreCards("zzz", [card("a", "fix", ["x.ini"], true), conflict, keys]);
    expect(fake.prefs).toEqual({ ignored: { "zzz:a": ["x.ini"] }, clashes: { zzz: ["F6|a+b"] } });
    expect(fake.log).toEqual(["hold a update", 'conflicts [["a","b"]] true']);
    expect(fake.steps.map((s) => s.label)).toEqual(["Ignored 3 problems"]);
    await fake.steps[0]!.undo();
    expect(fake.prefs).toEqual({ ignored: {}, clashes: {} });
    expect(fake.log.slice(2)).toEqual(['conflicts [["a","b"]] false', "unhold"]);
  });
});

describe("Undo in History", () => {
  const entry = (id: number, modId: string, over: Partial<Made> = {}) => ({ id, modId, name: modId, at: id, what: "", tool: "", files: 1, backup: `b${id}`, gone: false, undone: false, moved: false, redo: null, touched: ["mod.ini"], outcome: "worked", ...over }) as Made;
  it("restores newest first, takes later fixes of the same files along, and is one quiet step", async () => {
    const all = [entry(3, "a"), entry(2, "b"), entry(1, "a")];
    await turnMade("zzz", [all[2]!, all[1]!], all);
    expect(fake.log).toEqual(["restore b3", "restore b2", "restore b1"]);
    expect(fake.toasts).toEqual([]);
    expect(fake.steps.map((s) => [s.label, s.quiet])).toEqual([["Took back 3 fixes", true]]);
    await fake.steps[0]!.undo();
    expect(fake.log.slice(3)).toEqual(["restore b1'", "restore b2'", "restore b3'"]);
  });

  it("goes on when one can't be put back, and says so once", async () => {
    fake.held.add("b2");
    const all = [entry(2, "b"), entry(1, "a")];
    await turnMade("zzz", all, all);
    expect(fake.log).toEqual(["restore b1"]);
    expect(fake.toasts.map((t) => t.text)).toEqual(["Couldn't undo. in use"]);
  });

  it("makes undone fixes again oldest first, from the copies their undo took", async () => {
    const all = [entry(2, "a", { undone: true, redo: "r2" }), entry(1, "a", { undone: true, redo: "r1" })];
    await turnMade("zzz", all, all, true);
    expect(fake.log).toEqual(["restore r1", "restore r2"]);
  });
});
