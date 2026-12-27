// The silver that runs down: out from under the sun into a neck, off the neck's end and down to the city, faster and faster, as anything
// falls: a heavy drop with a thread behind it that thins the faster it is. And what it throws up where it hits, and the knock that runs up
// it from there. All of it moves, so it's plain shapes. Owner: SHELL area.
import { seeded, TAU, type G } from "../../draw";
import { mixHex } from "../../tint";
import { clamp01, near, Plain, smooth, span, type Pal } from "./brush";
import { GREY, hair, LILAC, NAVY, PALE, strand, VIOLET, WHITE, type Flowing } from "./feathers";
import type { Flow } from "./flow";
import { FALL, HIT, silver as came } from "./time";

/** Where the neck begins and ends on a strand, once it's all there. */
const TOP = .43, END = .1;
/** How fast the silver is when it lets go (px of the game a ms), how heavy what it throws up is, and how soon the air stops that. */
const LEAVE = .12, HEAVY = .0024, AIR = 58;
/** How long the knock takes from the ground up to the neck. */
export const KNOCK = 60;

/** A drop that has come loose: when it let go, how far to a side it is, how long and wide. */
interface Falling { from: number; side: number; row: number; long: number; wide: number }
/** What is thrown up: from when, where, how fast, for how long, and as a tongue so many ms long or as a drop. */
interface Thrown { from: number; x: number; vx: number; vy: number; row: number; half: number; tail: number; life: number }
export interface Pour { plain: Plain; neck: Flowing[]; drops: Falling[]; thrown: Thrown[]; tones: [body: string, mid: string, light: string]; hit: number }
/** The rows of the silver brush, dark ones first. */
const ROWS = [NAVY, VIOLET, LILAC, GREY, PALE, WHITE], at = (row: number) => Math.max(0, ROWS.indexOf(row));
/** `hit`: how far down the window the silver lands. */
export function pour(c: Pal, seed: number, hit: number): Pour {
  const r = seeded(seed ^ 0x72), all = hair(seed).neck, tongue = (k: number, broad: boolean): Thrown => ({
    from: HIT + 9 * r(), x: 40 * k, vx: k * (2.2 + 1.5 * r()), vy: -(4.2 - 2.3 * Math.abs(k) ** 1.6) * (.45 + .6 * r()), row: at(broad ? PALE : r() < .7 ? WHITE : GREY), half: broad ? 2.4 + 1.8 * r() : .9 + 1.8 * r() ** 1.4, tail: broad ? 20 + 14 * r() : 9 + 22 * r(), life: 190 + 120 * r(),
  });
  return {
    plain: new Plain(ROWS.map((i) => c.silver[i]!)), hit, tones: [mixHex(c.silver[3]!, c.silver[2]!, .55), c.silver[1]!, c.silver[0]!],
    // the broad ones under it, then the fine ones: fewer than in a picture that stands still, for these move
    neck: [...all.slice(0, 30), ...all.slice(260, 400)].map((d) => ({ ...d, row: at(d.row === NAVY ? VIOLET : d.row) })),
    drops: Array.from({ length: 13 }, (_, i) => ({ from: FALL + 22 + 17 * i + 9 * r(), side: (r() < .5 ? -1 : 1) * (5 + 9 * r()), row: at(r() < .7 ? WHITE : PALE), long: .5 + .7 * r(), wide: 2.4 + 2.6 * r() })),
    thrown: [...Array.from({ length: 9 }, (_, i) => tongue(((i + r()) / 9 * 2 - 1) * .95, true)), ...Array.from({ length: 34 }, (_, i) => tongue((i + r()) / 34 * 2 - 1, false)),
      ...Array.from({ length: 34 }, (): Thrown => { const k = 1.15 * near(r); return { from: HIT + 26 * r(), x: 14 * k, vx: k * (2.6 + 3 * r()), vy: -(2.2 + 2.9 * r()) * (1.1 - .6 * Math.abs(k)), row: at(r() < .7 ? WHITE : PALE), half: 1.2 + 2 * r() ** 2, tail: 0, life: 180 + 160 * r() }; })],
  };
}

/** The end of the neck on its strand at `t`. */
const end = (t: number) => TOP - (TOP - END) * came(t);
/** How much still runs out of the sun: less once it has hit, down to a thread. */
const supply = (t: number) => .12 + .88 / (1 + Math.exp((t - HIT + 30) / 30));

/** The neck, round the sun's middle in the game's pixels: its marks run down it. */
export function neck(g: G, { plain, neck: all, tones: [body, mid, light] }: Pour, t: number) {
  const low = end(t), run = .0011 * Math.max(0, t - 60), long = TOP - END, thick = .45 + .55 * came(t), up = -TAU / 4, knock = 1 + .2 * Math.exp(-(((t - HIT - KNOCK - 12) / 22) ** 2));
  // when less comes, it draws together where it lets go
  const drawn = (p: number) => thick * knock * (1 - .72 * (1 - supply(t)) * (1 - clamp01((p - low) / .17)) ** 1.5);
  g.beginPath();
  for (const side of [-1, 1]) for (let i = 0; i <= 8; i++) { const p = low + (TOP - low) * (side < 0 ? i : 8 - i) / 8, [x, y] = strand(0, side, p); g.lineTo(x * .8 * drawn(p), y); }
  g.fillStyle = body; g.fill();
  // where it lets go, the light on the thread begins as a point
  if (t > FALL) for (const [k, by, tone] of [[.7, .16, mid], [.34, .3, light]] as const) {
    g.beginPath();
    for (const side of [-1, 1]) for (let i = 0; i <= 6; i++) { const j = side < 0 ? i : 6 - i, p = low + .15 * j / 6, [x, y] = strand(0, 1, p), w = Math.abs(x) * .9 * drawn(p) * (1 - j / 6) ** .7; g.lineTo(w * (side * k - by), y); }
    g.fillStyle = tone; g.fill();
  }
  for (const d of all) {
    const p = END + (((d.p - END - run) % long) + long) % long;
    if (p < low) continue;
    // it grows as it comes out and thins as it goes
    const [x, y, turn] = strand(0, d.k < 0 ? -1 : 1, p), k = Math.abs(d.k), ends = Math.min(1, (p - low) * 16 + .25) * Math.min(1, (TOP - p) * 14);
    plain.mark(d.row, x * k * drawn(p), y - 14 * p * (1 - k), d.long * 1.3 * ends, d.wide * (.6 + 1.4 * p) * ends, up + Math.atan2(Math.sin(turn - up), Math.cos(turn - up)) * k);
  }
  plain.lay(g);
}

const N = 52, L = new Float64Array(N + 2), DOWN = new Float64Array(N + 2);
/** The fall, in the window's own pixels. `size`: how large the sun is at a time (1 the big one). `floor`: what is under that nobody sees. */
export function fall(g: G, { plain, drops, tones, hit }: Pour, flow: Flow, size: (t: number) => number, t: number, floor: number) {
  if (t <= FALL) return;
  const { cx, room: { S } } = flow, out = (from: number) => { const [x, y] = strand(0, 1, end(from)); return [Math.abs(x) * size(from) * S, flow.sun(from) + y * size(from) * S] as const; };
  // as heavy as it takes to be down at HIT, whatever the window's size
  const v0 = LEAVE * S, [, top] = out(FALL), heavy = 2 * (hit - top - v0 * (HIT - FALL)) / (HIT - FALL) ** 2, low = Math.min(hit, floor), after = t - HIT;
  const y = (from: number) => { const e = t - from; return out(from)[1] + v0 * e + heavy * e * e / 2; };
  const tip = y(FALL), [lip, mouth] = out(t), way = tip - mouth, full = smooth(clamp01((t - FALL) / 130)), fast = v0 + heavy * (t - FALL);
  // the drop: rounder at first, then drawn out by its speed. Behind it the thread, thin right behind the drop and wide at the neck
  const long = (30 + 17 * fast / S) * S, fat = (6 + 8 * full) * S, tear = span(t, HIT - 125, HIT - 20), knock = hit + (mouth - hit) * clamp01(after / KNOCK), blown = after > 0 && after < KNOCK + 40 ? 1.5 * Math.min(1, after / 14, (KNOCK + 40 - after) / 40) : 0;
  const half = (from: number, at: number) => {
    const p = clamp01((at - mouth) / Math.max(1, way)), u = (tip - at) / long, drop = u < 0 || u > 1 ? 0 : fat * Math.sqrt(clamp01(u / .3)) * (u < .3 ? 1 : (1 - smooth((u - .3) / .7)) ** .8);
    let thread = (3.1 * S + (Math.max(lip * .9, 3.1 * S) - 3.1 * S) * (1 - p) ** 2.4) * Math.min(1, clamp01(u / .3) + .001) ** .5;
    // short breaks in it just before it lands
    for (const [gone, wide] of [[31, 5], [52, 4], [83, 7]] as const) thread *= 1 - tear * Math.exp(-(((from - FALL - gone) / wide) ** 2));
    return Math.max(drop, thread) * supply(from) ** .6 * (1 + blown * Math.exp(-(((at - knock) / (30 * S)) ** 2)));
  };
  let n = 0;
  for (let i = 0; i <= N; i++) {
    // closest together at its tip, where it's fastest
    const from = FALL + (Math.min(t, HIT + 400) - FALL) * (i / N) ** 1.7, at = y(from);
    if (at > low) continue;
    // on the palace's tip it ends in a point
    L[n] = half(from, at) * (after > 0 ? clamp01((low - at) / (44 * S)) ** .6 : 1); DOWN[n++] = at;
  }
  // it comes out of the neck, which lies over it
  if (n) { L[n] = lip * .62; DOWN[n++] = mouth - 20 * S; }
  // three tones of it, the light a little to the left
  if (n > 1) for (const [j, k] of [[0, 1], [1, .7], [2, .34]] as const) {
    const by = (i: number) => -L[i]! * [0, .16, .3][j]!;
    g.beginPath(); for (let i = 0; i < n; i++) g.lineTo(cx + by(i) - L[i]! * k, DOWN[i]!);
    for (let i = n - 1; i >= 0; i--) g.lineTo(cx + by(i) + L[i]! * k, DOWN[i]!);
    g.fillStyle = tones[j]!; g.fill();
  }
  for (const { from, side, row, long: k, wide } of drops) {
    if (from >= t || after > 60) continue;
    const e = t - from, at = y(from), v = v0 + heavy * e;
    if (at < low) plain.mark(row, cx + side * S * Math.min(1, e / 90), at, Math.max(5 * S, v * 26) * k, wide * S, TAU / 4);
  }
  plain.lay(g);
}

const X = new Float64Array(8), Y = new Float64Array(8);
/** What the blow throws up: tongues that hang on the ground at first and then fly, and drops. `S`: the palace's scale, for they belong together. */
export function splash(g: G, { plain, thrown, hit }: Pour, cx: number, S: number, t: number, floor: number) {
  if (t <= HIT || t > HIT + 340) return;
  plain.on(g);
  for (const { from, x, vx, vy, row, half, tail, life } of thrown) {
    const e = t - from, p = e / life;
    if (e <= 0 || p >= 1) continue;
    const at = (e: number) => { const k = AIR * (1 - Math.exp(-e / AIR)); return [cx + (x + vx * 44 * (1 - Math.exp(-e / 44))) * S, hit + (vy * k + HEAVY * e * e) * S] as const; }, thin = (1 - p ** 2.2) * S, [x1, y1] = at(e);
    if (y1 > floor + 6 * S) continue;
    if (!tail) { const [x0, y0] = at(Math.max(0, e - 12)); plain.mark(row, x1, y1, Math.max(2.6 * half * thin, Math.hypot(x1 - x0, y1 - y0)), 2 * half * thin, Math.atan2(y1 - y0, x1 - x0)); continue; }
    for (let i = 0; i < 8; i++) [X[i], Y[i]] = at(Math.max(0, e - tail * (1 - i / 7)));
    plain.hair(row, X, Y, 8, half * thin, .92, .1, 0, true);
  }
  plain.lay(g);
}
