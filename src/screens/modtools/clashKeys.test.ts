import { describe, expect, it } from "vitest";
import { clashLineKeys } from "./clashKeys";

const line = (ini: string, section = "KeySwap3", index = 0) => ({ modId: "9f3c2a", ini, section, field: "key", index });

describe("the key clash list's row keys", () => {
  it("tell apart the same section in two inis of one mod", () => {
    const keys = clashLineKeys([line("Maid/mod.ini"), line("Bunny/mod.ini")]);
    expect(new Set(keys).size).toBe(2);
    expect(keys[0]).toBe("9f3c2a|Maid/mod.ini|KeySwap3|key|0");
  });

  it("stay unique when an ini repeats a section", () => {
    const keys = clashLineKeys([line("mod.ini"), line("mod.ini"), line("mod.ini", "KeySwap3", 1)]);
    expect(keys).toEqual(["9f3c2a|mod.ini|KeySwap3|key|0", "9f3c2a|mod.ini|KeySwap3|key|0#2", "9f3c2a|mod.ini|KeySwap3|key|1"]);
  });

  it("are the same on every render", () => {
    const lines = [line("a.ini"), line("b.ini"), line("a.ini")];
    expect(clashLineKeys(lines)).toEqual(clashLineKeys(lines.map((l) => ({ ...l }))));
  });
});
