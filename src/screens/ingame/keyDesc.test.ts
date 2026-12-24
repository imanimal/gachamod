import { describe, expect, it } from "vitest";
import type { KeyRow } from "../../lib/api";
import { descName, rowNames } from "./keyDesc";

const row = (keys: string[], labels: string[] = keys): KeyRow => ({
  keys, what: "Switches", kind: "cycle", options: 2, onScreen: false, ini: "a.ini", section: "KeySwap", can: true, canBack: false,
  lines: labels.map((label, index) => ({ field: "key", index, value: label, label, original: null, originalLabel: null, off: false, pad: false })),
});

describe("descName", () => {
  const desc = [{ keys: "Alt+Num 1", action: "Legwear (default/thighhighs)" }, { keys: "H", action: "Toggle hairstyle" }, { keys: "] / [", action: "Toggle" }];

  it("names a row by the description's line for one of its keys", () => {
    expect(descName(row(["Alt+Numpad 1"]), desc)).toBe("Legwear (default/thighhighs)");
    expect(descName(row(["["]), desc)).toBe("Toggle");
    expect(descName(row(["J"]), desc)).toBeNull();
    expect(descName(row(["H"]), undefined)).toBeNull();
  });

  it("matches the author's key when gachamod moved it", () => {
    const r = row(["Ctrl+H"]);
    r.lines[0]!.originalLabel = "H";
    expect(descName(r, desc)).toBe("Toggle hairstyle");
  });

  it("trims a long line", () => {
    const long = "x".repeat(90);
    expect(descName(row(["H"]), [{ keys: "H", action: long }])).toBe(`${"x".repeat(68)}…`);
  });
});

describe("rowNames, for the key list the game draws", () => {
  const desc = [{ keys: "H", action: "Toggle hairstyle" }, { keys: "F6", action: "Jacket" }];

  it("names each row the description names, by its ini and section", () => {
    const hair = { ...row(["H"]), ini: "Maid/mod.ini", section: "KeySwap3" };
    const coat = { ...row(["F6"]), ini: "Bunny/mod.ini", section: "KeySwap3" };
    expect(rowNames({ rows: [hair, coat, row(["J"])] }, desc)).toEqual({ "Maid/mod.ini|KeySwap3": "Toggle hairstyle", "Bunny/mod.ini|KeySwap3": "Jacket" });
  });

  it("is empty when the description names none of the keys", () => {
    expect(rowNames({ rows: [row(["J"])] }, desc)).toEqual({});
  });
});
