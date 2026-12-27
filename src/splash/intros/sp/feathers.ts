// The big sun and what is round it: its rim of thick silver paint, the wings of silver hair that trail behind it as it rises and open
// when it slows, and the gold that washes out into them. All of it counts from the sun's middle in the game's pixels. As long as the wings move
// they are whole hairs, laid anew each frame; their painting comes over those as they come to rest. Owner: SHELL area.
import { fade, seeded, TAU, type G } from "../../draw";
import { mixHex } from "../../tint";
import { clamp01, dabbing, Dabs, type Filling, near, on, paintSheet, Plain, Strokes, thin, way, type Dab, type P, type Pal, type Sheet } from "./brush";
import type { Room } from "./night";
import { silver as came, unfold } from "./time";

/** The big sun's radius and place in the game's pixels: its middle is `SUN_Y` under the window's top. */
export const BIG = 75, SUN_Y = 88;

/** A strand of the wings, from the end of the neck (0) out to a wing's tip (1). `v`: 0 along the wing's lower edge, 1 up past
 *  the sun's side, 1.5 over the sun. The left wing; the right one is turned round. */
const FAN: Array<[v: number, by: P[]]> = [
  [0, [[-5.4, 246], [-12, 194], [-25, 152], [-52, 112], [-112, 74], [-198, 44], [-300, 28], [-412, -4], [-540, -86]]],
  [.35, [[-4.6, 246], [-9.5, 192], [-19, 150], [-42, 112], [-94, 62], [-166, 20], [-256, -14], [-362, -62], [-460, -140]]],
  [.7, [[-3.4, 246], [-6.5, 190], [-13, 146], [-30, 110], [-82, 54], [-128, -4], [-186, -62], [-250, -112], [-320, -176]]],
  [1, [[-2, 246], [-3.5, 190], [-6, 142], [-18, 102], [-68, 66], [-95, 8], [-108, -46], [-136, -104], [-164, -176]]],
  [1.5, [[0, 246], [-1, 190], [-3, 140], [-10, 98], [-60, 74], [-94, 2], [-74, -62], [-52, -112], [-46, -176]]],
];
type Way = [x: number, y: number, turn: number];
const STEPS = 64;
/** Thousands of marks share a few hundred strands. */
const strands: Way[][] = [];
/** Where strand `at` of the left (-1) or right wing is at `p`, and which way it goes there, outward. */
export function strand(at: number, side: number, p: number): Way {
  const step = Math.round(clamp01(at / 1.5) * 150), key = step * 2 + (side < 0 ? 0 : 1);
  const line = strands[key] ??= (() => {
    const v = step / 100, i = Math.max(1, FAN.findIndex(([from]) => from >= v)), [v0, a] = FAN[i - 1]!, [v1, b] = FAN[i]!, k = (v - v0) / (v1 - v0);
    const pts = a.map(([x, y], n) => [-side * (x + (b[n]![0] - x) * k), y + (b[n]![1] - y) * k] as P);
    return Array.from({ length: STEPS + 1 }, (_, n) => [...on(pts, n / STEPS), way(pts, n / STEPS)] as Way);
  })();
  const s = clamp01(p) * STEPS, i = Math.min(STEPS - 1, Math.floor(s)), t = s - i, [x0, y0, a0] = line[i]!, [x1, y1] = line[i + 1]!;
  return [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, a0];
}
/** From the end of the neck to the tips. */
const BOX = [-600, -200, 1200, 470] as const;
/** Colours for the brush, each with its light and its dark side. */
const sided = (all: string[], lit: string, dim: string) => all.map((c) => [c, mixHex(c, lit, .6), mixHex(c, dim, .34)] as const);
/** The rows of the silver brush. */
export const WHITE = 0, PALE = 1, GREY = 2, LILAC = 3, VIOLET = 4, NAVY = 5, CREAM = 6, TEAL = 7;
let kept: { c: Pal; brush: Dabs } | null = null;
export const silver = (c: Pal) => (kept?.c === c ? kept : kept = { c, brush: new Dabs(sided([...c.silver, c.rim[1]!, mixHex(c.silver[2]!, c.root[4]!, .45)], c.silver[0]!, c.silver[4]!)) }).brush;

/** A mark in a wing: beside which strand it lies, and where along it. */
interface Feather extends Dab { side: number; v: number; p: number }
/** A mark in the neck: how far to a side (-1 to 1) and up it. */
export interface Flowing extends Dab { k: number; p: number }
interface Hair { seed: number; wings: Feather[]; under: Dab[]; neck: Flowing[]; rim: Dab[] }
let last: Hair | null = null;
/** The marks of the wings, of what is right under the sun, of the neck and the rim, each in the order they are laid. */
export function hair(seed: number): Hair {
  if (last?.seed === seed) return last;
  const r = seeded(seed ^ 0x70), wings: Feather[] = [], under: Dab[] = [], neck: Flowing[] = [], rim: Dab[] = [];
  const one = (row: number, x: number, y: number, long: number, wide: number, turn: number, a = 1): Dab => ({ at: 0, row, x, y, long, wide, turn, shape: r(), a });
  /** Beside strand `v` at `p`: the farther out, the farther it may be off it. */
  const beside = (row: number, v: number, side: number, p: number, long: number, wide: number, a = 1, loose = 1, lean = 0) => {
    const [x, y, turn] = strand(v, side, p), k = (1 + 26 * clamp01(p - .45) ** 1.8) * loose;
    // the sun and its rim lie over it there
    if (Math.hypot(x, y) < BIG + 9) return;
    wings.push({ ...one(row, x + near(r) * k, y + near(r) * k, long, wide, turn + .14 * near(r) * loose + lean, a), side, v, p });
  };
  /** The outer part of a wing goes into a few wisps: 1 in the middle of one, 0 between them. */
  const part = (v: number, side: number) => clamp01(.5 + .75 * Math.sin(v * 25 + (side < 0 ? 1.2 : 3.4)) + .3 * Math.sin(v * 61));
  /** The locks the hair lies in: how light it is at `v` and `p`. */
  const wave = [r() * TAU, r() * TAU, r() * TAU, r() * TAU];
  const lock = (v: number, p: number, side: number) => .5 + .3 * Math.sin(v * 21 + wave[side < 0 ? 0 : 1]! + p * 3) + .22 * Math.sin(v * 47 - p * 5 + wave[side < 0 ? 2 : 3]!);

  // a body of lavender grey under it all, closed at the sun, which parts toward the tips
  for (let i = 0; i < 560; i++) {
    const side = i % 2 ? 1 : -1, p = .36 + .58 * r() ** 1.2, v = .1 + 1.4 * r(), k = lock(v, p, side), far = clamp01((p - .58) / .42);
    if (r() < far * 1.5 * (1 - part(v, side))) continue;
    beside(k > .62 ? GREY : k > .3 ? LILAC : VIOLET, v, side, p, 26 + 60 * p * r() * clamp01(v * 2) + 16 * r(), (10 + 15 * r()) * (1 - .45 * far), (.86 - .56 * far ** .8) * (.62 + .42 * r()));
  }
  // the locks: silver where they are light, the dark of the sky between them, strokes that cross and flick up
  for (let i = 0; i < 3600; i++) {
    const side = i % 2 ? 1 : -1, p = .3 + .68 * r() ** 1.12, v = r() < .3 ? .4 * r() ** 1.6 : 1.5 * r(), low = v < .2, k = lock(v, p, side) + .22 * near(r) + (low ? .16 * Math.sin(p * 90 + v * 60) : 0), far = clamp01((p - .56) / .44);
    if (r() < far * 1.7 * (1.05 - part(v, side))) continue;
    const row = k > .74 - (low ? .14 : 0) + .16 * far ? WHITE : k > .6 ? PALE : k > .42 ? GREY : k > .24 ? LILAC : k > .1 ? VIOLET : NAVY;
    beside(row, v, side, p, (6 + 15 * r()) * (1 + .5 * far), (1.5 + 2.9 * r()) * (1 - .5 * far), (row === NAVY ? .7 : .96) - .46 * far, .9, r() < .3 ? side * (.25 + .4 * r()) * (1 - far) : 0);
  }
  // the bright lower edge: short white marks with lilac between them
  for (let i = 0; i < 900; i++) {
    const side = i % 2 ? 1 : -1, p = .24 + .5 * r(), v = .16 * r() ** 1.5;
    beside(r() < .3 ? LILAC : r() < .75 ? WHITE : PALE, v, side, p, 6 + 10 * r(), 1.3 + 1.9 * r(), .95, .55);
  }
  // the neck, from side to side: grey and lavender with no gap in them up to the rim, then rough white dabs, most of them downward
  for (let i = 0; i < 260; i++) { const p = .43 * r() ** .8, k = 1.7 * r() - .85, [x, y] = strand(0, k < 0 ? -1 : 1, p); neck.push({ ...one(r() < .5 ? GREY : r() < .7 ? PALE : LILAC, x * Math.abs(k), y - 26 * p * (1 - Math.abs(k)), 12 + 14 * r(), 3 + 5 * r(), TAU / 4 + .5 * near(r), .9), k, p }); }
  for (let i = 0; i < 160; i++) { const k = near(r); under.push(one(r() < .55 ? WHITE : r() < .5 ? PALE : GREY, 62 * k, 96 + 34 * r() - 26 * k * k, 6 + 9 * r(), 2.4 + 2.6 * r(), TAU / 4 + 1.1 * near(r), .9)); }
  for (let i = 0; i < 1100; i++) {
    const p = .43 * r() ** .9, k = near(r) * 1.08, [x, y, turn] = strand(0, k < 0 ? -1 : 1, p), dark = r() < .28, up = -TAU / 4;
    neck.push({ ...one(dark ? (r() < .5 ? VIOLET : NAVY) : r() < .56 ? WHITE : r() < .5 ? PALE : GREY, x * Math.abs(k), y - 9 * p * (1 - Math.abs(k)), (7 + 10 * r()) * (dark ? .8 : 1), (1.1 + 1.8 * r()) * (dark ? .8 : 1), up + Math.atan2(Math.sin(turn - up), Math.cos(turn - up)) * Math.abs(k) + .1 * near(r), dark ? .75 : .95), k, p });
  }
  // the rim, thick as it comes from the tube and nowhere the same width, widest at the lower left and right: lavender and grey under
  // it, heaps of white, dark gaps between them, a little teal, and strokes that break over the sun's edge
  const heap = [r() * TAU, r() * TAU];
  for (const [many, from, deep, rows, long, wide, a, cross] of [
    [170, 5, 31, [LILAC, GREY, LILAC, VIOLET], 28, 9, .8, .3], [210, 2, 25, [PALE, GREY, LILAC, PALE], 22, 7.4, .95, .3], [44, 5, 24, [NAVY, VIOLET], 19, 2.6, .8, .2], [34, 6, 20, [TEAL], 12, 4.4, .8, .3], [250, -1, 21, [WHITE, WHITE, PALE, CREAM], 19, 6, 1, .34], [100, -2, 28, [WHITE, LILAC, GREY], 34, 1.6, .85, .16],
  ] as const) for (let i = 0; i < many; i++) {
    const t = r() * TAU, thick = .56 + .5 * Math.max(0, Math.sin(t)) * Math.abs(Math.cos(t)) * 2 + .3 * Math.sin(t * 5 + heap[0]!) * Math.sin(t * 3 + heap[1]!), d = BIG + from + deep * thick * r() ** 1.1;
    rim.push(one(rows[Math.floor(r() * rows.length)]!, Math.cos(t) * d, Math.sin(t) * d, long * (.6 + .8 * r()), wide * (.6 + .7 * r()), t + TAU / 4 + cross * near(r), a));
  }
  return last = { seed, wings, under, neck, rim };
}
/** Pieces a strand bends in, where along itself it comes out from under the sun, and how many strands from the wing's lower edge to over
 *  the sun are bent: the hairs lie between two of them each. */
const PIECES = 14, ROOT = .4, BENT = 10;
/** A strand that bends: from which side, its root, where that hangs before the wing opens (from the middle, 0, `out` to the side, 1), how long
 *  each piece is and which way it goes once the wing is open, and how much longer or shorter it hangs. `pts`: as it is now, x and y in turn. */
interface Bent { side: number; root: P; hung: P; long: number[]; turn: number[]; out: number; hangs: number; pts: Float64Array }
/** A hair of the wings as long as it moves: after which bent strand it lies, how far on to the next, from which piece to which, how wide it is, its
 *  colour, and how far it's off its line there. */
interface Whole { at: number; k: number; from: number; to: number; half: number; row: number; off: number; wave: number }
export interface Wings { bent: Bent[]; hairs: Whole[]; plain: Plain; open: Sheet; under: Sheet; rim: Sheet }
/** The wings: painted as they stand open, what is right under the sun, its rim, and the hairs that open to them. */
export function wings({ S }: Room, c: Pal, q: number, seed: number): Wings {
  const all = hair(seed), brush = silver(c), r = seeded(seed ^ 0x71), [white, pale, grey, lilac, violet] = c.silver as [string, string, string, string, string];
  const bent = [-1, 1].flatMap((side) => Array.from({ length: BENT }, (_, j): Bent => {
    const v = j / (BENT - 1) * 1.5, pts = Array.from({ length: PIECES + 1 }, (_, i) => strand(v, side, ROOT + (1 - ROOT) * i / PIECES)), long: number[] = [], turn: number[] = [];
    for (let i = 0; i < PIECES; i++) {
      const dx = pts[i + 1]![0] - pts[i]![0], dy = pts[i + 1]![1] - pts[i]![1];
      // from straight down outward and up, never the other way round
      long.push(Math.hypot(dx, dy)); turn.push((Math.atan2(side * dx, dy) + .6 + TAU) % TAU - .6);
    }
    const out = v / 1.5, low = .12 + 1.2 * out;
    return { side, root: [pts[0]![0], pts[0]![1]], hung: [side * Math.sin(low) * BIG * .96, Math.cos(low) * BIG * .96], long, turn, out, hangs: .84 + .3 * r() + (side < 0 ? .06 : -.06), pts: new Float64Array(2 * PIECES + 2) };
  }));
  // broad soft ones, then the locks from dark to light, then the bright lower edge
  const hairs: Whole[] = [], one = (side: number, v: number, from: number, to: number, half: number, row: number, off: number) => {
    const j = Math.min(BENT - 1.001, Math.max(0, v / 1.5 * (BENT - 1))), i = Math.floor(j);
    hairs.push({ at: (side < 0 ? 0 : BENT) + i, k: j - i, from: Math.round(from * PIECES), to: Math.min(PIECES, Math.max(Math.round(from * PIECES) + 4, Math.round(to * PIECES))), half, row, off, wave: r() * TAU });
  };
  for (const side of [-1, 1]) {
    for (let i = 0; i < 36; i++) one(side, .04 + 1.42 * (i + r()) / 36, .1 * r(), .55 + .4 * r(), 5 + 6 * r(), i % 3 ? 0 : 1, 0);
    for (let i = 0; i < 150; i++) {
      const v = 1.5 * ((i + r()) / 150) ** 1.15, light = .5 + .34 * Math.sin(v * 21 + side) + .26 * Math.sin(v * 47 + 2 * side) + .5 * near(r), from = .62 * r() ** 1.7;
      one(side, v, from, from + .34 + .6 * r(), r() < .62 ? .5 : .8 + .9 * r(), light > .78 ? 5 : light > .52 ? 4 : light > .3 ? 3 : 2, 9 * near(r));
    }
    for (let i = 0; i < 16; i++) { const from = .5 * r(); one(side, .11 * r() ** 1.4, from, from + .4 + .5 * r(), .7 + .9 * r(), i % 4 ? 5 : 3, 2.5 * near(r)); }
  }
  // the dry ends: single hairs that gather in the wisps the wings part into, and turn up like smoke
  const [x0, y0, w0, h0] = BOX, dry = ([[thin([violet, lilac], .5), 90, 1.8], [thin([lilac, grey, pale], .62), 170, .9], [thin([white, pale], .8), 80, .7]] as const).map(([set, n, w]) => Array.from({ length: n }, (_, i) => {
    const side = i % 2 ? 1 : -1, v = clamp01(Math.floor(7 * r() ** 1.2) / 6 * 1.05 + .05 * near(r)), from = .5 + .34 * r(), to = Math.min(1 - .16 * r(), from + .14 + .3 * r()), part = 11 * near(r) - 17 * r() ** 2, f = r() * TAU, sway = 7 * r();
    return { col: set[Math.floor(r() * set.length)]!, w: w * (.6 + .8 * r()), pts: Array.from({ length: 12 }, (_, j) => { const e = j / 11, [x, y, a] = strand(v, side, from + (to - from) * e), off = (part * e ** 1.6 + sway * e * Math.sin(e * 6 + f)) * side; return [x - Math.sin(a) * off, y + Math.cos(a) * off] as P; }) };
  }));
  const b = BIG + 46;
  return {
    bent, hairs, plain: new Plain([fade(lilac, .42), fade(grey, .42), fade(violet, .62), fade(lilac, .8), fade(grey, .88), fade(mixHex(pale, white, .6), .94)]),
    open: paintSheet(x0 * S, y0 * S, w0 * S, h0 * S, q, (g) => { g.scale(S, S); brush.lay(g, all.wings); for (const set of dry) { const s = new Strokes(); for (const { col, w, pts } of set) s.hair(col, w, pts); s.lay(g); } }),
    under: paintSheet(-80 * S, 40 * S, 160 * S, 120 * S, q, (g) => { g.scale(S, S); brush.lay(g, all.under); }),
    rim: paintSheet(-b * S, -b * S, 2 * b * S, 2 * b * S, q, (g) => { g.scale(S, S); brush.lay(g, all.rim); }),
  };
}
const X = new Float64Array(PIECES + 1), Y = new Float64Array(PIECES + 1);
/** The wings as they move, round the sun's middle in the game's pixels. They hang down behind the sun as it goes up, one veil from side to side
 *  that draws together at its end; when it slows down they open from their roots to their tips, the outermost first. */
export function trail(g: G, { bent, hairs, plain }: Wings, t: number) {
  const grown = came(t);
  if (grown < .01) return;
  for (const { side, root, hung, long, turn, out, hangs, pts } of bent) {
    const from = unfold(t, 0, out, side);
    let x = pts[0] = hung[0] + (root[0] - hung[0]) * from, y = pts[1] = hung[1] + (root[1] - hung[1]) * from;
    for (let i = 0; i < PIECES; i++) {
      // its end hangs behind: the sun turns as it drinks
      const s = (i + .5) / PIECES, open = unfold(t, s, out, side), down = out * (.62 - 1.4 * s) - side * .5 * s ** 1.4 + .14 * Math.sin(5 * s - t / 52 + 4 * out) * s, a = down + (turn[i]! - down) * open, l = long[i]! * grown * (hangs + (1 - hangs) * open);
      pts[2 * i + 2] = x += side * Math.sin(a) * l; pts[2 * i + 3] = y += Math.cos(a) * l;
    }
  }
  const thick = .4 + .6 * grown;
  plain.on(g);
  for (const { at, k, from, to, half, row, off, wave } of hairs) {
    const a = bent[at]!.pts, b = bent[at + 1]!.pts;
    let n = 0;
    for (let i = from; i <= to; i++, n++) { const by = off * (i / PIECES) ** 1.3 * (1 + .4 * Math.sin(i * .8 + wave)); X[n] = a[2 * i]! + (b[2 * i]! - a[2 * i]!) * k + by * .5; Y[n] = a[2 * i + 1]! + (b[2 * i + 1]! - a[2 * i + 1]!) * k + by; }
    plain.hair(row, X, Y, n, half * thick, .3, .62);
  }
  plain.lay(g);
}

/** The black of the sun: dark paint laid in rings, with a few broken rings of light in it, brightest low down, over the edge of the rim
 *  here and there. */
export function orb({ S }: Room, c: Pal, q: number, seed: number): Sheet {
  const a = (BIG + 5) * S, r = seeded(seed ^ 0x81), [body, rim, dark] = c.sun;
  return paintSheet(-a, -a, 2 * a, 2 * a, q, (g) => {
    g.scale(S, S);
    const grey = mixHex(body, c.swirl, .1), dusk = mixHex(rim, body, .55), brush = new Dabs([[body, grey, dark], [mixHex(body, dark, .6), body, dark], [grey, mixHex(grey, c.swirl, .2), body], [dusk, mixHex(dusk, c.swirl, .18), dark], [mixHex(body, c.swirl, .5), c.swirl, grey], [mixHex(c.swirl, c.silver[0]!, .55), c.silver[0]!, c.swirl]]), all: Dab[] = [];
    const lay = (row: number, t: number, d: number, long: number, wide: number, a: number, lean = 0) => { all.push({ at: 0, row, x: Math.cos(t) * d, y: Math.sin(t) * d, long, wide, turn: t + TAU / 4 + lean, shape: r(), a }); };
    g.fillStyle = body; g.beginPath(); g.arc(0, 0, BIG, 0, TAU); g.fill();
    for (let i = 0; i < 420; i++) { const d = BIG * Math.sqrt(r()) * .98, ring = Math.sin(d * .21 + 2) * .7 + 1.1 * near(r); lay(ring > .9 ? 2 : ring < -.9 ? 1 : d > 58 && r() < .6 ? 3 : 0, r() * TAU, d, Math.min(d * .9 + 4, 14 + 20 * r()), 4 + 5 * r(), .85, .12); }
    // its edge, a little ragged
    for (let i = 0; i < 120; i++) lay(r() < .5 ? 3 : r() < .6 ? 1 : 0, r() * TAU, BIG - 1.4 + 1.6 * near(r), 9 + 11 * r(), 3 + 2.4 * r(), .95);
    for (const [ring, arcs] of [[15, 4], [27, 6], [38, 8], [48, 9], [57, 8], [66, 6]] as const) for (let i = 0; i < arcs; i++) {
      const from = i % 3 ? .1 + 2.6 * r() : r() * TAU, long = .25 + .85 * r(), low = .5 + .5 * Math.sin(from + long / 2), f = r() * TAU, wet = r() < .2 + .3 * low;
      for (let a = 0; a < long; a += 3.4 / ring) { const p = a / long, thin = Math.sin(p * Math.PI); lay(wet && p > .3 && p < .7 ? 5 : 4, from + a, ring + 2.2 * Math.sin(p * 4 + f) + .5 * near(r), 7.5, .4 + (.7 + 1.1 * low) * thin * (.6 + .5 * r()), (.16 + .6 * low) * (wet ? 1 : .7) * (.4 + .6 * thin), .04 * near(r)); }
    }
    brush.lay(g, all);
  });
}

/** The gold: it breaks out at the sun, nearly white, and runs out along the strands, yellower and then amber on its way, and
 *  flies off their ends in drops. */
export function gilding({ S }: Room, c: Pal, q: number, seed: number): Filling {
  const r = seeded(seed ^ 0x80), all: Dab[] = [], [cream, yellow, gold, amber] = c.gold as [string, string, string, string], wave = [r() * TAU, r() * TAU];
  const mark = (at: number, row: number, x: number, y: number, long: number, wide: number, turn: number, a = 1) => { all.push({ at, row, x, y, long, wide, turn, shape: r(), a }); };
  // thick patches in the wings and little anywhere else: the rest of them stays silver
  const PATCHES = [[-176, 14, 86, 25], [-262, -8, 78, 19], [-150, -42, 44, 13], [-318, 12, 44, 12], [168, -4, 74, 25], [232, -34, 60, 17], [122, 34, 34, 13]] as const;
  const thickness = (x: number, y: number) => PATCHES.reduce((most, [px, py, a, b]) => { const u = x - px, w = y - py - u * Math.sign(px) * -.16; return Math.max(most, 1 - (u / a) ** 2 - (w / b) ** 2); }, -1);
  for (const splash of [true, false]) for (let i = 0; i < (splash ? 1700 : 3900); i++) {
    const side = i % 2 ? 1 : -1, out = r(), p = .42 + .46 * out, v = .06 + 1.34 * r(), [x, y, turn] = strand(v, side, p), thick = thickness(x, y), lane = Math.sin(v * 23 + wave[side < 0 ? 0 : 1]! + p * 4) + .6 * Math.sin(v * 51 - p * 9) + .7 * near(r);
    if (thick < .1 + .5 * r() - .3 * lane && (thick < -.6 || r() > .05)) continue;
    const k = 2 + 16 * out ** 2, hot = lane * .4 + .5 * thick + .5 * near(r);
    mark((splash ? .02 : .17) + .7 * out + .1 * r(), splash ? 0 : hot > .75 ? 0 : hot > .1 ? 1 : hot > -.35 ? 2 : 3, x + near(r) * k, y + near(r) * k * .8, (splash ? 9 + 12 * r() : 5 + 13 * r() ** 1.5) * (1 - .25 * out), (splash ? 3 + 3 * r() : 2 + 3.6 * r()) * (1 - .2 * out), turn + .4 * near(r), .95);
  }
  // on the rim it's gold at the left and the right, and cream under the sun
  for (const [n, rows, wide, a] of [[150, [3, 2, 2], 6, .95], [170, [1, 2, 1, 0], 4.8, .95], [90, [0], 3, .9]] as const) for (let i = 0; i < n; i++) {
    const t = r() * TAU, d = BIG + 1 + 19 * r(), under = Math.sin(t), side = Math.abs(Math.cos(t));
    if (r() > side ** 1.6 * 1.15 + (under > 0 ? .1 : .3)) continue;
    mark(.2 * r() + .04 * i / n, under > .72 ? 0 : rows[Math.floor(r() * rows.length)]!, Math.cos(t) * d, Math.sin(t) * d, 6 + 13 * r(), wide * (.6 + .7 * r()), t + TAU / 4 + .3 * near(r), a);
  }
  // drops, larger and rounder the farther they flew
  for (let i = 0; i < 210; i++) {
    const side = i % 2 ? 1 : -1, p = .68 + .32 * r(), [x, y, turn] = strand(1.05 * r(), side, p), k = 14 + 40 * (p - .6), d = 1.4 + 5 * r() ** 2.6;
    mark(.62 + .9 * (p - .68) + .1 * r(), r() < .55 ? 3 : r() < .6 ? 2 : 1, x + near(r) * k, y + near(r) * k, d * (1.1 + .5 * r()), d, turn, .95);
  }
  const [x, y, w, h] = BOX, dim = mixHex(amber, c.sky[2], .35);
  return dabbing(paintSheet(x * S, y * S, w * S, h * S, q, () => {}), S, new Dabs([[cream, c.silver[0]!, yellow], [yellow, cream, gold], [gold, yellow, amber], [amber, gold, dim]]), all);
}
