import { describe, expect, it } from "vitest";
import { notLoadedTip, reloadLine, type ModsReload } from "./reloadLine";

const at = (phase: ModsReload["phase"], seconds = 4): ModsReload => ({ game: "zzz", phase, names: [], seconds });

describe("what the menu says about a reload", () => {
  it("names the key only when the player has to press it", () => {
    expect(reloadLine(at("manual"), "F10")).toContain("F10");
    for (const p of ["soon", "later", "loading", "done"] as const) expect(reloadLine(at(p), "F10")).not.toContain("F10");
  });
  it("says how long a load takes, never 0 seconds", () => {
    expect(reloadLine(at("loading"), "F10")).toContain("4 seconds");
    expect(reloadLine(at("loading", 0), "F10")).toContain("1 second.");
  });
  it("is quiet when nothing waits", () => {
    expect(reloadLine(null, "F10")).toBeNull();
    expect(reloadLine(at("nothing"), "F10")).toBeNull();
  });
});

describe("the tip of a skin the game hasn't read", () => {
  it("names the key only when the player has to press it", () => {
    expect(notLoadedTip("Coat", "F10", true)).toBe("The game hasn't loaded Coat yet. Picking it reloads the game");
    expect(notLoadedTip("Coat", "F10", false)).toBe("The game hasn't loaded Coat yet. Pick it, then press F10 in the game");
  });
});
