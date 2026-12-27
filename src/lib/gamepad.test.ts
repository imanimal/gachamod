// Where the controller's focus goes from a control, by where things are on screen.
import { describe, expect, it } from "vitest";
import { nearestBox } from "./gamepad";

const at = (left: number, top: number, width: number, height: number) => ({ left, top, right: left + width, bottom: top + height });

describe("the nearest thing in a direction", () => {
  it("is the wide row right under a small filter, not the list beside the page", () => {
    // Settings > Storage: a filter, the settings pages on the left, the mods below
    const filter = at(420, 300, 120, 32), pages = [at(230, 330, 160, 34), at(230, 370, 160, 34)], rows = [at(420, 350, 900, 56), at(420, 410, 900, 56)];
    expect(nearestBox(filter, [...pages, ...rows], 0, 1)).toBe(2);
    // and back up from the row
    expect(nearestBox(rows[0]!, [...pages, filter, rows[1]!], 0, -1)).toBe(2);
  });

  it("stays in a grid's column and row", () => {
    const grid = [0, 1, 2].flatMap((row) => [0, 1, 2].map((col) => at(100 + col * 212, 100 + row * 172, 200, 160)));
    const from = (i: number, dx: number, dy: number) => { const rest = grid.map((_, n) => n).filter((n) => n !== i); return rest[nearestBox(grid[i]!, rest.map((n) => grid[n]!), dx, dy)] ?? -1; };
    expect([from(4, 0, 1), from(4, 0, -1), from(4, 1, 0), from(4, -1, 0)]).toEqual([7, 1, 5, 3]);
    expect([from(8, 0, 1), from(8, 1, 0)]).toEqual([-1, -1]);
  });

  it("goes from a tall card to the next row, not to the list beside it", () => {
    const card = at(235, 274, 164, 102), beside = at(8, 314, 204, 32), below = at(235, 440, 164, 102);
    expect(nearestBox(card, [beside, below], 0, 1)).toBe(1);
    expect(nearestBox(card, [beside, below], -1, 0)).toBe(0);
  });

  it("goes down a list of its own before anything beside it", () => {
    const list = [0, 1, 2].map((n) => at(20, 100 + n * 40, 180, 36));
    expect(nearestBox(list[0]!, [at(240, 120, 900, 60), list[1]!, list[2]!], 0, 1)).toBe(1);
  });
});
