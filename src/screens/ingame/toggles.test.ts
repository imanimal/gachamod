import { describe, expect, it } from "vitest";
import type { KeyRow } from "../../lib/api";
import { kindOf, route } from "./toggles";

const row = (over: Partial<KeyRow>) => ({ kind: "cycle", options: 2, can: true, canBack: false, ...over }) as KeyRow;

describe("what a toggle's row offers", () => {
  it("a switch, steps, or a press, by what the key does", () => {
    expect(kindOf(row({}), 1)).toBe("switch");
    expect(kindOf(row({ kind: "toggle" }), 0)).toBe("switch");
    expect(kindOf(row({ options: 5 }), 3)).toBe("steps");
    expect(kindOf(row({ kind: "activate", options: 0 }), null)).toBe("once");
  });
  it("no look when the game doesn't save it, and nothing for a held key or a controller's button", () => {
    expect(kindOf(row({ options: 5 }), null)).toBe("blind");
    expect(kindOf(row({ kind: "hold", options: 0 }), null)).toBe("none");
    expect(kindOf(row({ can: false }), 1)).toBe("none");
  });
});

describe("the way from one look to another", () => {
  it("goes round without a key back", () => {
    expect(route(0, 1, 5, false)).toEqual({ back: false, times: 1 });
    expect(route(1, 0, 5, false)).toEqual({ back: false, times: 4 });
    expect(route(3, 3, 5, false).times).toBe(0);
  });
  it("takes the shorter one with a key back", () => {
    expect(route(1, 0, 5, true)).toEqual({ back: true, times: 1 });
    expect(route(4, 0, 5, true)).toEqual({ back: false, times: 1 });
    for (const back of [true, false]) for (let n = 2; n < 9; n++) for (let a = 0; a < n; a++) for (let b = 0; b < n; b++) {
      const r = route(a, b, n, back);
      expect((((a + (r.back ? -r.times : r.times)) % n) + n) % n).toBe(b);
    }
  });
});
