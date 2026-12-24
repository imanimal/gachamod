import { describe, expect, it } from "vitest";
import { staysUp } from "./toast";

describe("a toast", () => {
  const why = (...w: string[]) => new Set(w);
  it("stays while its button's work runs, with the pointer long gone", () => {
    expect(staysUp(why("busy"), false)).toBe(true);
    expect(staysUp(why(), false)).toBe(false);
  });
  it("stays under the pointer, opened, and with keyboard or controller focus, but not for focus a click left behind", () => {
    expect(staysUp(why("hover"), false)).toBe(true);
    expect(staysUp(why("open"), false)).toBe(true);
    expect(staysUp(why("focus"), true)).toBe(true);
    expect(staysUp(why("focus"), false)).toBe(false);
  });
});
