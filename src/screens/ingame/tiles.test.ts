import { describe, expect, it } from "vitest";
import { columnsFor, tileMark } from "./OverlayTiles";

// the pane as it is in Zenless at 1920x1200 with 125 %: about 590 by 540 pixels for the tiles
const W = 590, H = 540;

describe("how many mods stand beside each other", () => {
  it("gives a few mods big pictures", () => {
    expect(columnsFor(W, H, 1)).toBeLessThanOrEqual(2);
    expect(columnsFor(W, H, 2)).toBe(2);
    expect(columnsFor(W, H, 4)).toBe(2);
  });
  it("makes them smaller before it makes the player scroll", () => {
    const cols = columnsFor(W, H, 12), wide = (W - 9.6 * (cols - 1)) / cols;
    expect(Math.ceil(12 / cols) * (wide * .75 + 9.6)).toBeLessThanOrEqual(H);
    expect(columnsFor(W, H, 12)).toBeGreaterThan(columnsFor(W, H, 4));
  });
  it("never goes below a readable size", () => {
    expect(columnsFor(W, H, 60)).toBe(4);
    expect(columnsFor(200, H, 60)).toBe(1);
    expect(columnsFor(0, 0, 5)).toBe(1);
  });
});

describe("the word on a mod's picture", () => {
  it("says that a new skin needs a reload rather than that it is new", () => {
    expect(tileMark({ fresh: true, wait: true })).toBe("Next reload");
    expect(tileMark({ fresh: true })).toBe("New");
    expect(tileMark({ still: true })).toBe("Still in game");
    expect(tileMark({ broken: true, wait: true, fresh: true })).toBe("Broken");
    expect(tileMark({ notIn: true, fresh: true })).toBe("Not in game");
    expect(tileMark({ coming: true, fresh: true })).toBe("Loading");
    expect(tileMark({})).toBeNull();
  });
});
