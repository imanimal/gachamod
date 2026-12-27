import { describe, expect, it, vi } from "vitest";
vi.mock("./kit", () => ({ behindLayer: () => false }));
vi.mock("../screens/library/useBatched", () => ({ BATCH: 60 }));
const { kept, rowStep } = await import("./gridPick");

describe("moving through a grid of cards", () => {
  // three columns 100 wide; a heading breaks the second row after two cards, and the last row has one
  const at = [[0, 0], [100, 0], [200, 0], [0, 50], [100, 50], [0, 120], [100, 120], [200, 120], [0, 170]].map(([left, top]) => ({ left: left!, top: top! }));
  const step = (i: number, dir: 1 | -1) => rowStep(i, dir, at.length, (n) => at[n]!);
  it("goes to the nearest card of the next row, also after a short row", () => {
    expect([step(1, 1), step(2, 1), step(3, 1), step(4, 1), step(7, 1)]).toEqual([4, 4, 5, 6, 8]);
    expect([step(8, -1), step(7, -1), step(5, -1), step(4, -1)]).toEqual([5, 4, 3, 1]);
  });
  it("stays where it is with no row that way", () => { expect([step(0, -1), step(8, 1)]).toEqual([-1, -1]); });
});

describe("a selection", () => {
  it("only keeps what still shows, and stays the same set when nothing went", () => {
    const s = new Set(["a", "b"]);
    expect(kept(s, ["b", "c", "a"])).toBe(s);
    expect([...kept(s, ["b", "c"])]).toEqual(["b"]);
  });
});
