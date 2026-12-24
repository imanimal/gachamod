// Known fixes go in by themselves, each once: an Undo is the player's word.
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ModHealthRow } from "../../lib/api";

const fake = vi.hoisted(() => ({ runs: [] as string[][], saved: {} as Record<string, Record<string, string>>, held: {} as Record<string, unknown>, excluded: new Set<string>(), warn: true, menu: false }));
const ready = Promise.resolve();
vi.mock("../../lib/fixes", () => ({ fixMods: async (_: string, ids: string[]) => { fake.runs.push(ids); return ids.length; }, fixWarningsPref: { ready, get: () => fake.warn }, onHealth: () => {} }));
vi.mock("../../lib/holds", () => ({ holdsNow: () => fake.held, holdsPref: { ready } }));
vi.mock("../../lib/prefs", () => ({ jsonPref: () => ({ ready, get: () => fake.saved, set: async (v: typeof fake.saved) => { fake.saved = v; } }) }));
vi.mock("../../lib/tauri", () => ({ isMenuWindow: () => fake.menu }));
vi.mock("../library/noAutoFix", () => ({ excludedMods: async () => fake.excluded }));
const { fixKnown } = await import("./autoFix");

const row = (modId: string, over: Partial<ModHealthRow> = {}) => ({ modId, name: modId, enabled: true, status: "broken", reasons: ["old hashes"], since: "1.6", tool: null, swaps: 3, needsAuthor: false, tried: null, reviewed: true, auto: true, ...over }) as ModHealthRow;

describe("known fixes", () => {
  beforeEach(() => { Object.assign(fake, { runs: [], saved: {}, held: {}, excluded: new Set(), warn: true, menu: false }); });

  it("go in as one run, without the mods that ask for the player", async () => {
    fake.held = { waits: {} };
    fake.excluded = new Set(["mine"]);
    await fixKnown("zzz", [row("a"), row("few", { status: "partly" }), row("possible", { auto: false, reviewed: false }), row("author", { status: "unfixable", auto: false }), row("failed", { tried: { tool: "x", at: 1, changed: 0 } }),
      row("waits"), row("mine"), row("done", { status: "fixed" })]);
    expect(fake.runs).toEqual([["a", "few"]]);
  });

  it("are made once, so an Undo stays, until another update breaks the mod", async () => {
    await fixKnown("zzz", [row("a")]);
    await fixKnown("zzz", [row("a")]);
    expect(fake.runs).toEqual([["a"]]);
    await fixKnown("zzz", [row("a", { since: "3.5" })]);
    expect(fake.runs).toEqual([["a"], ["a"]]);
  });

  it("wait while the warnings are muted, and never run from the menu over a game", async () => {
    fake.warn = false;
    await fixKnown("zzz", [row("a")]);
    Object.assign(fake, { warn: true, menu: true });
    await fixKnown("zzz", [row("a")]);
    expect(fake.runs).toEqual([]);
  });
});
