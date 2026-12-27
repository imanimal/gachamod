import { beforeEach, describe, expect, it, vi } from "vitest";

const game = vi.hoisted(() => ({ at: {} as Record<string, number>, start: {} as Record<string, number>, options: {} as Record<string, number>, refuses: "" }));
vi.mock("../../lib/api", () => ({
  errorText: String,
  errorEnglish: String,
  report: { log: async () => {} },
  keyList: { starts: async () => ({ m: { ...game.start } }), values: async () => ({ m: { ...game.at } }) },
  skinMenu: {
    toggle: async (_g: string, _id: string, r: { ini: string; section: string }, back: boolean, times: number) => {
      const k = `${r.ini}|${r.section}`;
      if (r.section === game.refuses) return { took: false, why: "Not now" };
      const n = game.options[k]!;
      game.at[k] = (((game.at[k]! + (back ? -times : times)) % n) + n) % n;
      return { took: true, why: null };
    },
  },
}));
vi.stubGlobal("window", { dispatchEvent: () => true });
vi.stubGlobal("CustomEvent", class { constructor(public type: string) {} });
const { moveToggles, offStart } = await import("./toggles");

const row = (section: string, options: number, can = true) => ({ ini: "a.ini", section, what: section, keys: ["K"], options, can, canBack: false, kind: "cycle" });
const mod = { modId: "m", rows: [row("Jacket", 2), row("Colour", 5), row("Hat", 2), row("Held", 2, false)] } as never;

describe("Reset toggles", () => {
  beforeEach(() => {
    game.start = { "a.ini|Jacket": 1, "a.ini|Colour": 0, "a.ini|Hat": 0, "a.ini|Held": 0 };
    game.at = { "a.ini|Jacket": 0, "a.ini|Colour": 3, "a.ini|Hat": 0, "a.ini|Held": 1 };
    game.options = { "a.ini|Jacket": 2, "a.ini|Colour": 5, "a.ini|Hat": 2, "a.ini|Held": 2 };
    game.refuses = "";
  });
  it("asks about exactly the toggles that would move", async () => {
    expect(await offStart("zzz", mod)).toEqual({ "a.ini|Jacket": 1, "a.ini|Colour": 0 });
  });
  it("goes to the start, and Undo brings back every look", async () => {
    const before = { ...game.at };
    const { was, why } = await moveToggles("zzz", mod, await offStart("zzz", mod));
    expect(why).toBeNull();
    expect(game.at).toEqual({ ...game.start, "a.ini|Held": 1 });
    await moveToggles("zzz", mod, was);
    expect(game.at).toEqual(before);
  });
  it("can still be undone when the game stops taking them halfway", async () => {
    const before = { ...game.at };
    game.refuses = "Colour";
    const { was, why } = await moveToggles("zzz", mod, await offStart("zzz", mod));
    expect(why).toBe("Not now");
    expect(was).toEqual({ "a.ini|Jacket": 0 });
    game.refuses = "";
    await moveToggles("zzz", mod, was);
    expect(game.at).toEqual(before);
  });
});
