import { describe, expect, it } from "vitest";
import { inView, staysUp } from "./toast";

describe("toasts that came while nobody looked", () => {
  const t = (id: number, unseen = false, leaving = false) => ({ id, unseen, leaving });
  const ids = (l: Array<{ id: number }>) => l.map((x) => x.id);
  it("wait their turn, the oldest first, and a new one shows at once", () => {
    const six = [1, 2, 3, 4, 5, 6].map((i) => t(i, true));
    expect(ids(inView(six, 4))).toEqual([1, 2, 3, 4]);
    expect(ids(inView([...six.slice(1), t(7)], 4))).toEqual([2, 3, 4, 7]);
    expect(ids(inView([t(1, true, true), ...six.slice(1)], 4))).toEqual([1, 2, 3, 4, 5]);
  });
  it("change nothing for the others", () => { expect(ids(inView([t(1), t(2), t(3), t(4)], 4))).toEqual([1, 2, 3, 4]); });
});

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
