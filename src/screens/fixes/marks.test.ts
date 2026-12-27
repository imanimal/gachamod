// What stands on a mod's own tile in the menu over a game: the worst thing about it, and only what matters there.
import { describe, expect, it, vi } from "vitest";
import type { ConflictGroup, KeyClash, ModEntry, ModHealthRow, ModProblems, Problem } from "../../lib/api";

vi.mock("../../lib/store", () => ({ onApp: () => () => {}, go: () => {}, currentGame: () => null, allGames: () => [], useGames: () => [], reloadKeyOf: () => "F10", emitApp: () => {} }));

import { buildCards, type Found } from "./cards";
import { NO_FILTER } from "./filter";
import { marksOf } from "./marks";

const mod = (id: string, enabled = true) => ({ id, name: id, enabled, character: "Ellen", updateAvailable: false, source: { site: "gamebanana", modId: 1 } }) as unknown as ModEntry;
const problem = (kind: string, severity: string, fix: unknown = null) => ({ kind, severity, detail: `${kind} in mod.ini`, ini: "mod.ini", fix }) as Problem;
const lint = (modId: string, enabled: boolean, ...problems: Problem[]): ModProblems => ({ modId, name: modId, enabled, source: null, problems });
const row = (modId: string, over: Partial<ModHealthRow> = {}): ModHealthRow => ({ modId, name: modId, enabled: true, status: "broken", reasons: ["Its hair is from before 2.5"], since: "2.5", swaps: 1, wrong: 0, needsAuthor: false, reviewed: true, auto: true, tool: null, tried: null, credits: [], votes: null, ...over }) as unknown as ModHealthRow;
const pair = (a: string, b: string) => ({ character: "Ellen", hashes: ["00112233"], names: [], ignored: false, mods: [a, b].map((modId) => ({ modId, name: modId, enabled: true })) }) as unknown as ConflictGroup;
const marks = (f: Partial<Found>, mods: ModEntry[]) =>
  marksOf(buildCards({ mods: new Map(mods.map((m) => [m.id, m])), lint: [], health: [], conflicts: [], clashes: [] as KeyClash[], ...f }, { holds: {}, file: () => false, clash: () => false }, NO_FILTER, [], () => false, (s) => s));

describe("the marks on the mods", () => {
  it("say what broke a mod, and lead to its card", () => {
    const m = marks({ health: [row("a")] }, [mod("a")]).get("a")!;
    expect([m.tone, m.word, m.to]).toEqual(["bad", "Broken", { view: "library", tab: "problems", section: "mod:a" }]);
    expect(m.line).toContain("Its hair is from before 2.5");
  });
  it("name the other mod of a conflict, on both", () => {
    const m = marks({ conflicts: [pair("a", "b")] }, [mod("a"), mod("b")]);
    expect([m.get("a")!.word, m.get("a")!.line.startsWith("Changes the same parts as b"), m.get("b")!.line.startsWith("Changes the same parts as a"), m.get("a")!.tone]).toEqual(["Conflict", true, true, "warn"]);
  });
  it("show the worst thing when there are several", () => {
    expect(marks({ health: [row("a")], conflicts: [pair("a", "b")] }, [mod("a"), mod("b")]).get("a")!.word).toBe("Broken");
  });
  it("leave a mod alone that is off or only has something small without a fix", () => {
    const m = marks({ lint: [lint("off", false, problem("bad_ini", "bad")), lint("small", true, problem("global_trigger", "warn"))] }, [mod("off", false), mod("small")]);
    expect([...m.keys()]).toEqual([]);
  });
  it("still say it of one that is off when a game update broke it", () => {
    expect(marks({ health: [row("off", { enabled: false })] }, [mod("off", false)]).get("off")?.word).toBe("Broken");
  });
});
