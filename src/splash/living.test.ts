import { expect, it, vi } from "vitest";
import { netOf } from "./draw";
import { dice } from "./living";
import type { Cloth } from "./types";

vi.stubGlobal("Path2D", class {});

it("throws the same dice as the program", () => {
  // crates/gacha-paint/src/living.rs has the same numbers
  expect([[0, 1], [7, 2], [7919, 3], [55440, 18]].map(([a, b]) => dice(a!, b!) * 16777216)).toEqual([4608125, 2634080, 16381542, 4301878]);
});

it("counts a cloth's net the way the program reads it", () => {
  const cloth: Cloth = { x: 10, y: 0, w: 60, h: 30, step: 40, draw() {}, bend: (x, y) => ({ sway: [[1, y / 40, 0, -2], [0, 0, 0.5, 0]], crawl: [x, 0], crawlAt: 1.25, shine: 0.5, shineAt: -0.25 }) };
  const { cols, rows, net } = netOf(cloth, 1.5);
  // a knot past the edge at each side
  expect([cols, rows, net.length]).toEqual([3, 2, 78]);
  // 16ths of a screen pixel, 256ths, and 65536ths of a turn as 16 bits hold them
  expect([...net.subarray(13, 26)]).toEqual([24, 0, 0, -48, 0, 0, 12, 0, 1200, 0, 16384, 128, -16384]);
  expect(net[3 * 13 + 1]).toBe(24);
});
