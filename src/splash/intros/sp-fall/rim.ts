// What the viewer falls through, painted once with a flat brush and laid round the sun over and over: the sun's rim, strokes of silver, cream and
// gold that run round it, and the hair of silver and blue paint that streams from it, the wall of the fall. Both sheets are rolled out: across
// is the way round the sun, down is the way out from it, so they are as sharp at any size of the sun. Owner: SHELL area.
import { fade, seeded, TAU, type G } from "../../draw";
import { mixHex } from "../../tint";
import { clamp01, Dabs, near, paintSheet, type Dab, type Pal, type Sheet } from "./brush";

/** Colours for the brush, each with its light and its dark side. */
const sided = (all: string[], lit: string, dim: string) => all.map((c) => [c, mixHex(c, lit, .6), mixHex(c, dim, .34)] as const);
/** The brush's colours. */
const WHITE = 0, PALE = 1, GREY = 2, LILAC = 3, VIOLET = 4, NAVY = 5, CREAM = 6, TEAL = 7, BLUE = 8, DEEP = 9, GOLD = 10, AMBER = 11;
const brush = (c: Pal) => new Dabs(sided([...c.silver, c.rim[1]!, mixHex(c.silver[2]!, c.root[4]!, .45), c.arm[1]!, c.arm[4]!, c.gold[1]!, c.gold[2]!], c.silver[0]!, c.silver[4]!));

/** Lay marks on a sheet that goes on at its right end where it starts at its left, and with `both` below as above. */
function round(g: G, b: Dabs, all: Dab[], W: number, H: number, both: boolean) {
  const more: Dab[] = [];
  for (const d of all) {
    const reach = d.long * .6 + d.wide, xs = [d.x, ...(d.x < reach ? [d.x + W] : d.x > W - reach ? [d.x - W] : [])], ys = [d.y, ...(!both ? [] : d.y < reach ? [d.y + H] : d.y > H - reach ? [d.y - H] : [])];
    for (const x of xs) for (const y of ys) more.push({ ...d, x, y });
  }
  b.lay(g, more);
}

/** The rim's sheet: once round is `RW`, and it goes from `IN` to `OUT` times the black's radius. */
export const RW = 4096, RH = 288, IN = .93, OUT = 1.5;
export function rim(c: Pal, seed: number): Sheet {
  return paintSheet(0, 0, RW, RH, 1, (g) => {
    const r = seeded(seed ^ 0x70), all: Dab[] = [], u = RW / TAU / 75, down = RH / ((OUT - IN) * 75), y0 = (1 - IN) * 75 * down, heap = [r() * TAU, r() * TAU];
    // thick as it comes from the tube and nowhere the same width: lavender and grey under it, heaps of white, dark gaps between them, gold
    // in it, and strokes that break over the black's edge
    for (const [many, from, deep, rows, long, wide, a, cross] of [
      [230, 4, 33, [LILAC, GREY, LILAC, VIOLET], 30, 8, .8, .16], [230, 2, 25, [PALE, GREY, LILAC, CREAM], 24, 6.4, .95, .14], [60, 5, 26, [NAVY, VIOLET, BLUE], 24, 2.4, .8, .1], [30, 6, 22, [TEAL], 14, 3.6, .8, .14],
      [250, 0, 19, [WHITE, CREAM, PALE, CREAM], 22, 4.6, 1, .12], [90, 1, 24, [GOLD, AMBER, CREAM], 18, 2.6, .95, .1], [150, -2, 30, [WHITE, LILAC, CREAM], 38, 1.3, .9, .07],
    ] as const) for (let i = 0; i < many; i++) {
      const t = r() * TAU, thick = .66 + .3 * Math.sin(t * 5 + heap[0]!) * Math.sin(t * 3 + heap[1]!), d = from + deep * thick * r() ** 1.1;
      all.push({ row: rows[Math.floor(r() * rows.length)]!, x: t / TAU * RW, y: y0 + d * down, long: long * (.6 + .8 * r()) * u, wide: wide * (.6 + .7 * r()) * down, turn: cross * near(r), shape: r(), a });
    }
    round(g, brush(c), all, RW, RH, false);
  });
}

/** The wall's sheet: once round is `WW`, and all of it is `FAR` in the log of how far out it is. */
export const WW = 2048, WH = 1024, FAR = Math.PI;
export function wall(c: Pal, seed: number): Sheet {
  return paintSheet(0, 0, WW, WH, 1, (g) => {
    const r = seeded(seed ^ 0x73), all: Dab[] = [], wave = [r() * TAU, r() * TAU, r() * TAU], k = WW / TAU;
    /** The locks the hair lies in: how light it is at the angle `t`, `v` out. */
    const lock = (t: number, v: number) => .5 + .3 * Math.sin(t * 13 + wave[0]! + 1.2 * Math.sin(v * 2)) + .26 * Math.sin(t * 29 + wave[1]! + Math.sin(v * 4 + 1)) + .1 * Math.sin(t * 61 + wave[2]!);
    const lay = (row: number, t: number, v: number, long: number, wide: number, a: number) => { all.push({ row, x: t * k, y: v * k, long: long * k, wide: wide * k, turn: TAU / 4 + .05 * near(r), shape: r(), a }); };
    for (let i = 0; i < 620; i++) { const t = r() * TAU, v = r() * FAR, l = lock(t, v); if (l > .24) lay(l > .72 ? GREY : l > .5 ? LILAC : l > .36 ? VIOLET : DEEP, t, v, .3 + .3 * r(), .03 + .05 * r(), .45 + .4 * r()); }
    for (let i = 0; i < 2600; i++) {
      const t = r() * TAU, v = r() * FAR, l = lock(t, v) + .16 * near(r);
      if (l < .3 && r() < .75) continue;
      lay(l > .84 ? WHITE : l > .7 ? PALE : l > .54 ? GREY : l > .4 ? LILAC : r() < .5 ? BLUE : NAVY, t, v, .14 + .32 * r() ** 1.5, .005 + .011 * r(), clamp01(.55 + .5 * l));
    }
    // threads of cream and gold, few and thin
    for (let i = 0; i < 240; i++) { const t = r() * TAU, v = r() * FAR; lay(r() < .4 ? CREAM : r() < .6 ? GOLD : AMBER, t, v, .12 + .3 * r(), .003 + .006 * r(), .95); }
    round(g, brush(c), all, WW, WH, true);
  });
}

/** What the rim draws after it over the black: thin hairs all the way round, with uneven gaps between them. Down is how far behind the
 *  rim they are. */
export const TW = 4096, TH = 256;
export function trail(c: Pal, seed: number): Sheet {
  return paintSheet(0, 0, TW, TH, 1, (g) => {
    const r = seeded(seed ^ 0x75), tones = [c.silver[0]!, c.silver[1]!, c.rim[1]!, c.silver[2]!, c.silver[3]!, c.arm[1]!, c.gold[1]!, c.gold[2]!];
    for (let i = 0; i < 300; i++) {
      // they lie closer in some places than in others; many are short, few reach far
      const t = (i + 1.9 * r()) / 300, x = (t + .02 * Math.sin(t * TAU * 3 + 1) + .012 * Math.sin(t * TAU * 7)) * TW, long = (.16 + .84 * r() ** 2.2) * TH * .98, wide = 1.2 + 3 * r() ** 2;
      g.fillStyle = fade(tones[Math.floor(r() * tones.length)]!, .6 + .4 * r());
      for (const at of [x % TW, x % TW - TW]) { g.beginPath(); g.moveTo(at - wide, 0); g.quadraticCurveTo(at - wide * .5, long * .6, at, long); g.quadraticCurveTo(at + wide * .5, long * .6, at + wide, 0); g.fill(); }
    }
  });
}
