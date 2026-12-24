import { describe, expect, it } from "vitest";
import type { LiveInfo, ModEntry, ModKeyList } from "../../lib/api";
import { hereBefore, hereNow, keylessHits, keylessOf, keyParts } from "./keyParts";

const mod = (modId: string, character: string | null, showing = true) => ({ modId, name: modId, character, showing }) as ModKeyList;
const info = (over: Partial<LiveInfo>) => ({
  running: true, onScreenSure: true, onScreen: [2, 1],
  groups: [{ group: 1, character: "Ellen Joe" }, { group: 2, character: "Cissia" }, { group: 3, character: "Seed" }], ...over,
}) as LiveInfo;

describe("who is on screen", () => {
  it("is the game's answer, the last to come first", () => expect(hereNow(info({}))).toEqual(["Cissia", "Ellen Joe"]));
  it("is nobody while the answer may be old, or the game is closed", () => {
    expect(hereNow(info({ onScreenSure: false }))).toEqual([]);
    expect(hereNow(info({ running: false }))).toEqual([]);
    expect(hereNow(null)).toEqual([]);
  });
  it("is an older answer with its time while the game can't say, for an hour at most", () => {
    const old = info({ onScreenSure: false, onScreenAt: 1_000_000 });
    expect(hereBefore(old, 1_060_000)).toEqual({ names: ["Cissia", "Ellen Joe"], at: 1_000_000 });
    expect(hereBefore(old, 1_000_000 + 3_600_001)).toBeNull();
    expect(hereBefore(info({ onScreenAt: 1_000_000 }), 1_060_000)).toBeNull();
    expect(hereBefore(info({ onScreenSure: false, onScreenAt: 1_000_000, onScreen: [] }), 1_060_000)).toBeNull();
    expect(hereBefore(info({ onScreenSure: false, onScreenAt: 1_000_000, running: false }), 1_060_000)).toBeNull();
  });
  it("leaves out a group that's gone", () => expect(hereNow(info({ onScreen: [9, 1] }))).toEqual(["Ellen Joe"]));
});

describe("a mod that is on can never be missing", () => {
  const on = [mod("maid", "Ellen Joe"), mod("bottom heavy", "Cissia"), mod("hud", null), mod("coat", "cissia")];
  it("whoever is on screen, every mod is in one of the parts", () => {
    for (const here of [[], ["Ellen Joe"], ["Cissia"], ["Someone else"], ["Ellen Joe", "Cissia"]]) {
      const p = keyParts(on, here);
      expect([...p.here, ...p.also].map((m) => m.modId).sort()).toEqual(on.map((m) => m.modId).sort());
    }
  });
  it("puts the characters on screen first, however their name is written", () => {
    const p = keyParts(on, ["Cissia"]);
    expect(p.here.map((m) => m.modId)).toEqual(["bottom heavy", "coat"]);
    expect(p.also.map((m) => m.modId)).toEqual(["maid", "hud"]);
  });
  it("names the ones that are on but have no keys", () => {
    const mods = [{ id: "plain", name: "Plain Cissia", character: "Cissia", enabled: true }, { id: "coat", name: "Coat", character: "Cissia", enabled: true },
      { id: "off", name: "Off Cissia", character: "Cissia", enabled: false }] as ModEntry[];
    const k = keylessOf(mods, on);
    expect(k.map((m) => m.modId)).toEqual(["plain"]);
    expect(keylessHits(k, "ciss").map((m) => m.modId)).toEqual(["plain"]);
    expect(keylessHits(k, "")).toEqual([]);
    expect(keylessOf(null, on)).toEqual([]);
  });
});
