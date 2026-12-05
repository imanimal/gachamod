import { describe, expect, it, vi } from "vitest";

vi.mock("../../ui/toast", () => ({ onToastShown: () => () => {} }));
vi.mock("../../lib/tauri", () => ({ inTauri: () => false, onCallDone: () => () => {}, held: () => () => {} }));

const { show } = await import("./log");

describe("show", () => {
  it("writes small values in full", () => {
    expect(show({ a: 1, b: [1, 2, 3], c: "x" })).toBe('{"a":1,"b":[1,2,3],"c":"x"}');
  });

  it("keeps the first items of a long array and counts the rest", () => {
    const s = show(Array.from({ length: 2000 }, (_, i) => i), 100_000);
    expect(s.startsWith("[0,1,2,")).toBe(true);
    expect(s.endsWith(',49,"(+1950 more)"]')).toBe(true);
  });

  it("cuts a long array before walking it", () => {
    const big = new Array<number>(5_000_000).fill(7);
    const t0 = performance.now();
    const s = show({ data: big }, 200);
    expect(performance.now() - t0).toBeLessThan(50);
    expect(s.length).toBeLessThanOrEqual(201);
  });

  it("names byte arrays instead of writing them out", () => {
    expect(show({ data: new Uint8Array(1024) })).toBe('{"data":"[Uint8Array, 1024 bytes]"}');
  });

  it("stops at the budget for wide objects", () => {
    const wide = Object.fromEntries(Array.from({ length: 50_000 }, (_, i) => [`key${i}`, { name: `mod ${i}`, on: true }]));
    const s = show(wide, 2000);
    expect(s.length).toBeLessThanOrEqual(2001);
    expect(s).toContain("…");
  });

  it("cuts an array past the budget without adding nulls", () => {
    const ids = Array.from({ length: 30 }, (_, i) => `mod-${i}-abcdef`);
    const s = show({ game: "zzz", ids }, 200);
    expect(s).not.toContain("null");
    expect(s.endsWith("…")).toBe(true);
    expect(s.startsWith('{"game":"zzz","ids":["mod-0-abcdef"')).toBe(true);
  });

  it("shortens long strings inside values", () => {
    expect(show({ t: "a".repeat(1000) })).toBe(`{"t":"${"a".repeat(300)}…"}`);
  });
});
