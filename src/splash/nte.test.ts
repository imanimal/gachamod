import { describe, expect, it, vi } from "vitest";
import { dot, halfWide, near, onScreen, OUT, poseAt, RIGHT, SCREEN, seen, sub, TALL, unit, UP, type P3 } from "./intros/nte/flight";
import { DAY, NIGHT } from "./intros/nte/light";
import { FINE, FROM, shades, TO, TOP } from "./intros/nte/shade";
import { build } from "./intros/nte/world";
import { layAt, TAU } from "./draw";

// drawn with, never in here
vi.stubGlobal("Path2D", class {});
const { intro } = await import("./intros/nte");

const WINDOWS = [[1280, 760], [1920, 1080], [700, 1100]] as const, SIDES = [[-1, 1], [1, 1], [1, -1], [-1, -1]] as const;
/** The corners of the screen in the window at `x`, as the city's camera sees them. */
const corners = (x: number, W: number, H: number) => SIDES.map(([a, b]) => {
  const wide = TALL * W / H, p = SCREEN.mid.map((m, i) => m + RIGHT[i]! * a * halfWide(wide) + UP[i]! * b * SCREEN.h / 2) as unknown as P3, [right, up, ahead] = seen(poseAt(near(x)), wide, p);
  return [(1 + right / ahead) * W / 2, (1 - up / ahead) * H / 2] as const;
});
/** How far off square the viewer sees it, in degrees. */
const askew = (x: number) => Math.acos(Math.min(1, dot(unit(sub(poseAt(near(x)).eye, SCREEN.mid)), OUT))) * 180 / Math.PI;

describe("the way to the screen in Neverness to Everness' opening", () => {
  it("ends square in front of it, with its corners in the window's", () => {
    expect(askew(0)).toBeGreaterThan(35);
    expect(askew(.6)).toBeGreaterThan(25);
    expect(askew(1)).toBeLessThan(.01);
    for (const [W, H] of WINDOWS) corners(1, W, H).forEach(([x, y], i) => { expect(x).toBeCloseTo(SIDES[i]![0] < 0 ? 0 : W, 1); expect(y).toBeCloseTo(SIDES[i]![1] > 0 ? 0 : H, 1); });
  });

  it("only ever turns towards it, without a jerk", () => {
    const FRAMES = 70, at = Array.from({ length: FRAMES + 1 }, (_, i) => corners(i / FRAMES, 1280, 760));
    for (let i = 1; i <= FRAMES; i++) expect(askew(i / FRAMES)).toBeLessThanOrEqual(askew((i - 1) / FRAMES) + 1e-9);
    // how much a corner's step changes from one frame to the next, in pixels
    for (let i = 1; i < FRAMES; i++) for (let k = 0; k < 4; k++) for (const j of [0, 1]) expect(Math.abs(at[i + 1]![k]![j]! - 2 * at[i]![k]![j]! + at[i - 1]![k]![j]!)).toBeLessThan(6);
  });

  it("lays the app on the glass corner for corner", () => {
    for (const [W, H] of WINDOWS) for (const x of [.2, .45, .6, .7, .85, 1]) {
      const m = onScreen(poseAt(near(x)), W, H).slice(9, -1).split(",").map(Number), want = corners(x, W, H);
      SIDES.forEach(([a, b], i) => {
        const px = a * W / 2, py = -b * H / 2, part = (k: number) => m[k]! * px + m[4 + k]! * py + m[12 + k]!;
        expect(Math.abs(part(0) / part(3) + W / 2 - want[i]![0])).toBeLessThan(.05);
        expect(Math.abs(part(1) / part(3) + H / 2 - want[i]![1])).toBeLessThan(.05);
      });
    }
  });

  it("lays a house's shade beside it, as long as the sun is low", () => {
    // the sun stands in the left as high as it is far: a house of 30 m throws 30 m of shade to its right
    const { w, h, shade, round, rw, rh, reach } = shades([{ at: [[-10, 500], [0, 500], [0, 520], [-10, 520]], high: 30 }], [-Math.SQRT1_2, Math.SQRT1_2, 0], .64);
    const up = (x: number, z: number) => shade[Math.floor((z - FROM) / (TO - FROM) * h) * w + Math.floor((Math.asinh(x / FINE) / Math.asinh(reach / FINE) + 1) / 2 * w)]! * TOP / 65535;
    for (const [x, high] of [[-5, 30], [10, 20], [25, 5], [32, 0], [-12, 0]] as const) expect(Math.abs(up(x, 510) - high)).toBeLessThan(.6);
    expect([up(10, 498), up(10, 522)]).toEqual([0, 0]);
    // and what stands close to it sees less sky than what is far off
    const near = (x: number) => round[Math.floor((510 - FROM) / (TO - FROM) * rh) * rw + Math.floor((x / reach + 1) / 2 * rw)]!;
    expect(near(4)).toBeGreaterThan(20); expect(near(60)).toBe(0);
  });

  it("throws shades by day only, and none from the cars", () => {
    const { casters } = build(DAY, .64);
    expect(casters.length).toBeGreaterThan(1000);
    expect(casters.filter(({ high }) => high === 1.05 || high === 1.65)).toEqual([]);
    expect(build(NIGHT, .64).casters).toEqual([]);
  });

  it("has room for the whole city in any window", () => {
    // world.ts leaves out what comes after this many corners
    for (const wide of [.25, .67, .95, 1.42]) for (const light of [NIGHT, DAY]) expect(build(light, wide).corners).toBeLessThan(60000);
  });
});

describe("the loading picture before it", () => {
  const f = intro.first!({ W: 1400, H: 880, scheme: "dark", accent: "#fe478f", tint: null, seed: 40, u: 1 }), stands = f.layers!.filter((l) => l.stands);

  it("keeps moving: arcs that turn both ways, a mark that opens, and stars that go with the words", () => {
    const turns = stands.filter((l) => l.turn).map((l) => l.turn!);
    expect(turns.length).toBeGreaterThan(5);
    expect([turns.some((t) => t > 0), turns.some((t) => t < 0)]).toEqual([true, true]);
    // slow enough to be calm at the window's edge, fast enough to be seen: pixels a second at the end of each
    for (const l of stands) if (l.turn) { const pace = l.w / 2 * TAU / Math.abs(l.turn); expect(pace).toBeGreaterThan(35); expect(pace).toBeLessThan(110); }
    expect(stands.filter((l) => l.drift).length).toBe(2);
    expect(f.layers!.length).toBeGreaterThan(stands.length + 5);
  });

  it("turns round the window's middle, in boxes that hold a whole turn", () => {
    for (const l of stands) if (l.turn || l.drift) expect(l.w).toBeCloseTo(l.h, 6);
    for (const l of stands) if (l.turn) expect([l.x + l.w / 2, l.y + l.h / 2].map(Math.round)).toEqual([700, 440]);
  });

  it("moves as the program moves it", () => {
    // crates/gacha-paint lib.rs, and firstscreen.rs `what_stands_in_the_scene_stays_when_the_words_go`
    expect(layAt({ turn: 4 }, 1).angle).toBeCloseTo(TAU / 4);
    expect(layAt({ turn: -4 }, 1).angle).toBeCloseTo(-TAU / 4);
    expect([0, .5, 1, 2].map((t) => Math.round(layAt({ drift: [10, 0, 2] }, t).x))).toEqual([0, 5, 10, 0]);
    expect([0, .5, 1, 2].map((t) => Math.round(layAt({ breath: 2 }, t).a * 100))).toEqual([0, 50, 100, 0]);
    expect(layAt({ breath: 2, at: .5 }, 0).a).toBeCloseTo(1);
    expect(layAt({}, 3)).toEqual({ angle: 0, x: 0, y: 0, a: 1 });
  });
});
