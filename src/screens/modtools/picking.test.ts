import { describe, expect, it } from "vitest";
import { clicked, found, inverted, itemsOf, put, type PickMod } from "./picking";

const mod = (key: string, character: string | null = null, usable = true, game = "zzz"): PickMod => ({ key, game, name: `Mod ${key}`, character, usable });
const shown = ["a", "b", "c", "d", "e"];
const all = (s: ReadonlySet<string>) => [...s].sort().join("");

describe("picking mods in a .gmod window", () => {
  it("gives a Shift+click's run the state the clicked row gets, up and down", () => {
    const off = clicked(new Set(shown), shown, "b", null, false);
    expect(all(off)).toBe("acde");
    expect(all(clicked(off, shown, "d", "b", true))).toBe("ae");
    expect(all(clicked(new Set(["d"]), shown, "b", "d", true))).toBe("bcd");
    // the row that was clicked before isn't shown any more: only this one
    expect(all(clicked(new Set(), shown, "c", "gone", true))).toBe("c");
  });
  it("leaves rows that aren't shown alone", () => {
    expect(all(inverted(new Set(["a", "x"]), ["a", "b"]))).toBe("bx");
    expect(all(put(new Set(["x"]), ["a", "b"], true))).toBe("abx");
  });
  it("groups by character, and by game when there are several", () => {
    const list = [mod("1", "Miyabi"), mod("2"), mod("3", "Ellen Joe", false), mod("4", "miyabi")];
    expect(itemsOf(list).map((i) => (i.kind === "char" ? `${i.name}:${i.keys.join("")}` : i.id))).toEqual(["Ellen Joe:", "3", "Miyabi:14", "1", "4", "null:2", "2"]);
    expect(itemsOf([...list, mod("5", null, true, "gi")]).filter((i) => i.kind === "game").map((i) => i.id)).toEqual(["game zzz", "game gi"]);
  });
  it("finds a mod by its name or its character's other names", () => {
    const list = [mod("1", "Alexandrina Sebastiane"), mod("2", "Ellen Joe")];
    expect(found(list, "rina").map((m) => m.key)).toEqual(["1"]);
    expect(found(list, "mod 2").map((m) => m.key)).toEqual(["2"]);
    expect(found(list, " ")).toEqual(list);
  });
});
