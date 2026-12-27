import { describe, expect, it, vi } from "vitest";
import type { Intro } from "./types";
import { introRate, loadIntro, versionOf } from "./splash";

// drawn with, never in here
vi.stubGlobal("Path2D", class {});
const intros = import.meta.glob<{ intro: Intro }>("./intros/*.ts");

describe("the intros", () => {
  it("each play in 1.2 seconds or less, no slower than a quarter faster than written", async () => {
    expect(Object.keys(intros)).toContain("./intros/zzz.ts");
    for (const [file, load] of Object.entries(intros)) {
      const { intro } = await load();
      const rate = introRate(intro);
      expect(rate, file).toBeGreaterThanOrEqual(1.25);
      expect(((intro.length ?? 0) - (intro.from ?? 0)) / rate, file).toBeLessThanOrEqual(1200);
      // every one but the fade says how long it is, so the shell can fit it
      if (!file.endsWith("/plain.ts")) expect(intro.length, file).toBeGreaterThan(500);
    }
  });

  it("picks one of Silver Palace's two by the start's dice, and the same one for the picture before it", async () => {
    const [a, b] = await Promise.all([loadIntro("sp", 40), loadIntro("sp", 41)]);
    expect(a).not.toBe(b);
    expect(a).toBe((await intros["./intros/sp.ts"]!()).intro);
    expect(b).toBe((await intros["./intros/sp-fall.ts"]!()).intro);
    expect(await loadIntro("sp", 1234567891)).toBe(b);
    // both stand on the same colours, which index.html paints before either is there
    expect([a.bg, a.ink]).toEqual([b.bg, b.ink]);
    expect([versionOf("zzz", 41), versionOf("gi", 40)]).toEqual([0, 0]);
  });

  it("starts any intro at least a quarter faster, and a long one faster still", () => {
    expect(introRate({ length: 1000 })).toBe(1.25);
    expect(introRate({ length: 2340 })).toBe(2);
    expect(introRate({ length: 2340, from: 1170 })).toBe(1.25);
  });
});
