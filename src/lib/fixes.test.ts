// The question before a downloaded fixer runs: one for all the new ones in a run, and what a no does.
import { beforeEach, describe, expect, it, vi } from "vitest";

interface Row { modId: string; status: string; tool: { name: string; url: string } | null; wrong?: number }
const fake = vi.hoisted(() => ({
  /** What the backend and the window did, in order. */
  log: [] as string[],
  toasts: [] as Array<{ text: string; bad: boolean }>,
  /** The buttons of the last toast. */
  buttons: [] as Array<string | undefined>,
  rows: [] as Row[],
  /** Fixers the player said yes to, by file id. The backend refuses the rest, as gacha-core's fixers/consent.rs does. */
  allowed: new Set<number>(),
  asked: [] as Array<{ fixers: Array<{ name: string }>; admin: boolean }>,
  /** What a run of the fixer leaves on a mod: old hashes gachamod can swap itself. */
  leaves: new Set<string>(),
  /** Each step recorded for Undo. */
  steps: [] as Array<{ label: string; undo: () => Promise<void>; redo: () => Promise<void> }>,
  answer: (): boolean | Promise<boolean> => true,
  /** How much is still wrong in a mod's files (screens/fixes/left.ts). */
  left: {} as Record<string, number>,
  /** Fixes the player said don't work, by game (lib/failedFixes.ts). */
  failed: {} as Record<string, Array<{ modId: string; fix: string; over?: boolean }>>,
}));

const REFUSED = "gachamod hasn't asked you about this fixer yet, so it didn't run. Try again";
const idOf = (url: string) => [...url].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 100_000, 7);

vi.mock("./api", () => {
  const fixed = (id: string) => { fake.rows = fake.rows.filter((r) => r.modId !== id); return { modId: id, name: id, backup: { id: `b-${id}` } }; };
  return {
    errorText: (e: unknown) => (e as { message?: string }).message ?? String(e),
    library: { list: async () => [] },
    backups: { restore: async (id: string) => { fake.log.push(`restore ${id}`); return { id: `${id}'` }; } },
    fixes: {
      info: async () => ({ fixer: null }),
      health: async () => fake.rows.map((r) => ({ ...r, name: r.modId, enabled: true, reasons: [], since: null, swaps: r.wrong ? 0 : 1, needsAuthor: false, tried: null, reviewed: true })),
      apply: async (_: string, ids: string[]) => { fake.log.push(`swap ${ids}`); return { changed: ids.map(fixed), skipped: [] }; },
    },
    fixers: {
      list: async () => [],
      github: async (_: string, url: string, tool: string) => { fake.log.push(`get ${tool}`); return { fileId: idOf(url), tool }; },
      download: async (_: string, req: { fileId: number; tool: string }) => { fake.log.push(`get ${req.tool}`); return { fileId: req.fileId, tool: req.tool }; },
      question: async (_: string, fileId: number) => (fake.allowed.has(fileId) ? null : { print: `print-${fileId}`, changed: false, admin: false }),
      allow: async (_: string, fileId: number, print: string) => { if (print === `print-${fileId}`) fake.allowed.add(fileId); },
      run: async (_: string, fileId: number, modId: string) => {
        if (!fake.allowed.has(fileId)) throw { kind: "ask_first", message: REFUSED };
        fake.log.push(`run on ${modId}`);
        const run = { ...fixed(modId), changed: 1, stopped: false, output: "" };
        if (fake.leaves.has(modId)) { fake.rows.push({ modId, status: "broken", tool: null }); return { ...run, backup: { id: `fixer-${modId}` } }; }
        return run;
      },
    },
  };
});
vi.mock("./gamebanana", () => ({
  gbToolId: (url: string) => (url.includes("gamebanana.com") ? Number(url.split("/").pop()) : null),
  toolPage: async (id: number) => ({ name: "Fix All Character Mods!", submitter: { name: "SilentNightSound" }, files: [{ id }] }),
  fixerFile: (page: { files: Array<{ id: number }> }) => ({ ...page.files[0], analysis: "clean", name: "fix.exe", downloadUrl: "", md5: null }),
}));
vi.mock("./history", () => ({ record: (s: (typeof fake.steps)[number]) => { fake.steps.push(s); return { state: "done" }; }, linkToast: () => {}, undo: () => {}, useHistory: () => [] }));
vi.mock("./prefs", () => ({ pref: (_: string, first: unknown) => ({ get: () => first }), jsonPref: (key: string) => ({ ready: Promise.resolve(), get: () => (key === "fixes.failed" ? fake.failed : {}) }) }));
vi.mock("./store", () => ({ currentRoute: () => ({ view: "library" }), emitApp: () => {}, go: () => {}, onApp: () => {} }));
vi.mock("./toastGo", () => ({ viewMod: () => undefined }));
vi.mock("./holds", () => ({ holdsPref: {}, useHolds: () => ({}), holdsNow: () => ({}) }));
vi.mock("../ui/kit", () => ({ timeAgo: () => "" }));
vi.mock("../ui/toast", () => ({ toast: (text: string, bad = false, a?: { label: string }, more?: { label: string }) => { fake.toasts.push({ text, bad }); fake.buttons = [a?.label, more?.label]; return 1; } }));
vi.mock("../screens/tools/FixerConfirm", () => ({
  askFixers: async (fixers: Array<{ name: string }>, admin: boolean) => { fake.log.push("ask"); fake.asked.push({ fixers, admin }); return fake.answer(); },
}));

vi.mock("../screens/library/problemsPlace", () => ({ openProblemOf: () => {} }));
vi.mock("../screens/modtools/problems", () => ({
  ignoredPref: { get: () => ({}) }, lintNow: () => Object.entries(fake.left).map(([modId, n]) => ({ modId, problems: Array(n).fill({}) })), shownProblems: (_: unknown, __: string, m: { problems: unknown[] }) => m.problems,
}));

import { fixMods, healthNow, madeFixesNow, possibleFixNote, reloadHealth, votesLine } from "./fixes";

const ZZZ = { name: "ZZZ Mod Fixer (Community Update)", url: "https://github.com/Vonksdesu/ZZZ-Mod-Fixer" };
const HSR = { name: "HSR Fix", url: "https://github.com/petrascyll/hsr-scripts/blob/main/hsr-fix/hsr_fix.py" };
const GI = { name: "Fix All Character Mods! (gifixversion72)", url: "https://gamebanana.com/tools/16433" };
const needs = (modId: string, tool: Row["tool"]): Row => ({ modId, status: tool ? "unfixable" : "broken", tool });
let n = 0;
/** A game of its own for each test: a game's health is kept between runs. */
const game = () => `g${n}`;

describe("the question before a new fixer runs", () => {
  beforeEach(() => {
    n++;
    fake.log = [];
    fake.toasts = [];
    fake.asked = [];
    fake.allowed.clear();
    fake.answer = () => true;
  });

  it("is asked once for every new fixer of a run, before any of them starts", async () => {
    fake.rows = [needs("Ellen", ZZZ), needs("Belle", ZZZ), needs("Welt", HSR), needs("Raiden", GI), needs("Anby", null)];
    await fixMods(game(), ["Ellen", "Belle", "Welt", "Raiden", "Anby"], false);
    expect(fake.asked).toEqual([{ admin: false, fixers: [
      { name: "ZZZ Mod Fixer", by: "Vonksdesu", site: "GitHub", url: ZZZ.url, page: "github.com/Vonksdesu/ZZZ-Mod-Fixer", changed: false },
      { name: "HSR Fix", by: "petrascyll", site: "GitHub", url: HSR.url, page: "github.com/petrascyll/hsr-scripts", changed: false },
      { name: "Fix All Character Mods", by: "SilentNightSound", site: "GameBanana", url: GI.url, page: "gamebanana.com/tools/16433", changed: false },
    ] }]);
    expect(fake.log.findIndex((x) => x.startsWith("run"))).toBeGreaterThan(fake.log.indexOf("ask"));
    expect(fake.log.filter((x) => x.startsWith("run"))).toEqual(["run on Ellen", "run on Belle", "run on Welt", "run on Raiden"]);
    expect(fake.toasts).toEqual([{ text: "Fixed 5 mods. Undo puts the files back", bad: false }]);
  });

  it("leaves the mods alone on a no, says so once, and still fixes the rest", async () => {
    fake.allowed.add(idOf(HSR.url));
    fake.answer = () => false;
    fake.rows = [needs("Ellen", ZZZ), needs("Belle", ZZZ), needs("Raiden", GI), needs("Welt", HSR), needs("Anby", null)];
    await fixMods(game(), ["Ellen", "Belle", "Raiden", "Welt", "Anby"], false);
    expect(fake.asked.map((a) => a.fixers.map((f) => f.name))).toEqual([["ZZZ Mod Fixer", "Fix All Character Mods"]]);
    expect(fake.log.filter((x) => /^(run|swap)/.test(x))).toEqual(["swap Anby", "run on Welt"]);
    expect(fake.toasts).toEqual([{ text: "Fixed 2 mods. Left 3 mods as they were, because the fixer didn't run. Undo puts the files back", bad: false }]);
    expect([...fake.allowed]).toEqual([idOf(HSR.url)]);
  });

  it("isn't an error for one mod either", async () => {
    fake.answer = () => false;
    fake.rows = [needs("Ellen", ZZZ)];
    await fixMods(game(), ["Ellen"]);
    expect(fake.toasts).toEqual([{ text: "Left 1 mod as it was, because the fixer didn't run", bad: false }]);
  });

  it("isn't asked for a fixer the player said yes to, or for gachamod's own fixes", async () => {
    fake.allowed.add(idOf(ZZZ.url));
    fake.rows = [needs("Ellen", ZZZ), needs("Anby", null)];
    await fixMods(game(), ["Ellen", "Anby"], false);
    expect(fake.asked).toEqual([]);
    expect(fake.log).toEqual(["swap Anby", "get ZZZ Mod Fixer (Community Update)", "run on Ellen"]);
  });

  it("comes one at a time, and a second run goes by the first one's answer", async () => {
    let open = 0, most = 0;
    fake.answer = async () => { most = Math.max(most, ++open); await new Promise((r) => setTimeout(r, 5)); open--; return true; };
    fake.rows = [needs("Ellen", ZZZ), needs("Belle", ZZZ), needs("Welt", HSR)];
    await Promise.all([fixMods(game(), ["Ellen"]), fixMods(game(), ["Belle"]), fixMods(game(), ["Welt"])]);
    expect(most).toBe(1);
    expect(fake.asked.map((a) => a.fixers.map((f) => f.name))).toEqual([["ZZZ Mod Fixer"], ["HSR Fix"]]);
    expect(fake.log.filter((x) => x.startsWith("run")).sort()).toEqual(["run on Belle", "run on Ellen", "run on Welt"]);
  });

  it("says once that the backend refused a fixer that changed after the yes", async () => {
    const add = vi.spyOn(fake.allowed, "add").mockReturnValue(fake.allowed);
    fake.rows = [needs("Ellen", ZZZ), needs("Belle", ZZZ)];
    await fixMods(game(), ["Ellen", "Belle"], false);
    add.mockRestore();
    expect(fake.toasts).toEqual([{ text: `2 still broken. ${REFUSED}`, bad: true }]);
  });
});

describe("a fixer and gachamod's own fixes on one mod", () => {
  beforeEach(() => { n++; fake.log = []; fake.toasts = []; fake.steps = []; fake.leaves.clear(); fake.allowed = new Set([16433]); });

  it("swaps the hashes that changed since the fixer was written, as one step that undoes backwards", async () => {
    fake.leaves.add("Xiao");
    fake.rows = [needs("Xiao", GI)];
    await fixMods(game(), ["Xiao"]);
    expect(fake.log).toEqual(["get Fix All Character Mods!", "run on Xiao", "swap Xiao"]);
    expect(fake.toasts).toEqual([{ text: "Fixed the mod. Undo puts the files back", bad: false }]);
    expect(fake.steps).toHaveLength(1);
    fake.log = [];
    await fake.steps[0]!.undo();
    expect(fake.log).toEqual(["restore b-Xiao", "restore fixer-Xiao"]);
    fake.log = [];
    await fake.steps[0]!.redo();
    expect(fake.log).toEqual(["restore fixer-Xiao'", "restore b-Xiao'"]);
  });

  it("runs the fixer the player picked on a mod nothing is known about, and never calls that fixed", async () => {
    fake.rows = [];
    await fixMods(game(), ["Tartaglia"], true, undefined, GI);
    expect(fake.log).toEqual(["get Fix All Character Mods!", "run on Tartaglia"]);
    expect(fake.toasts).toEqual([{ text: "The fixer changed 1 file. See how the mod looks in game. Undo puts the files back", bad: false }]);
    expect(fake.steps[0]!.label).toBe("Ran Fix All Character Mods on Tartaglia");
    expect(madeFixesNow(game(), "Tartaglia")).toMatchObject([{ possible: true, tool: { url: GI.url } }]);
  });
});

describe("a fix the player said doesn't work", () => {
  it("is offered as one to try again, until the mod is updated or another update breaks it", async () => {
    n++;
    fake.rows = [needs("Ben", null), needs("Anby", null), needs("Grace", null)];
    fake.failed = { [game()]: [{ modId: "Ben", fix: "hashes:1" }, { modId: "Anby", fix: "hashes:1", over: true }, { modId: "Grace", fix: "hashes:4" }] };
    await reloadHealth(game());
    expect([...healthNow(game())].map(([id, h]) => [id, !!h.failed, h.reviewed])).toEqual([["Ben", true, false], ["Anby", false, true], ["Grace", false, true]]);
  });
});

describe("taking back what an earlier fix got wrong", () => {
  beforeEach(() => { n++; fake.toasts = []; fake.log = []; });

  it("says the mods are as they were, with Undo as the only button", async () => {
    fake.rows = [{ ...needs("Ben", null), wrong: 2 }, { ...needs("Grace", null), wrong: 1 }];
    await fixMods(game(), ["Ben", "Grace"], false);
    expect(fake.toasts).toEqual([{ text: "Put 2 mods back the way they were", bad: false }]);
    expect(fake.buttons).toEqual(["Undo", undefined]);
  });

  it("stays an ordinary fix when another mod is only outdated", async () => {
    fake.rows = [{ ...needs("Ben", null), wrong: 2 }, needs("Anby", null)];
    await fixMods(game(), ["Ben", "Anby"], false);
    expect(fake.toasts).toEqual([{ text: "Fixed 2 mods. Undo puts the files back", bad: false }]);
  });
});

describe("what is said about a fix after other players had it", () => {
  const v = (yes: number, no: number, own = false) => ({ yes, no, own, fails: no > yes });
  it("counts who it worked for, and nothing before enough of them said so", () => {
    // (the backend gives none for 0 or 9 answers, gacha-core votes.rs)
    expect([votesLine(null), votesLine(undefined)]).toEqual([null, null]);
    expect([votesLine(v(10, 0)), votesLine(v(41, 4)), votesLine(v(41, 4, true))]).toEqual(["Worked for 10 of 10 players", "Worked for 41 of 45 players", "Worked on this mod for 41 of 45 players"]);
  });
  it("says it the other way round when it failed for most", () => {
    expect([votesLine(v(4, 41)), votesLine(v(4, 41, true))]).toEqual(["Didn't work for 41 of 45 players", "Didn't work on this mod for 41 of 45 players"]);
    expect([possibleFixNote(v(4, 41)), possibleFixNote(v(41, 4))]).toEqual(["Didn't work for 41 of 45 players. Undo puts the files back", "Not tested on this mod yet. If it goes wrong, Undo puts the files back"]);
  });
});
