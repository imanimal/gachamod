// What Silver Palace's opening paints with: its colours, sheets that are painted once, and strokes, which are gathered by
// colour and laid on a sheet together. Owner: SHELL area.
import { atOnce, fade, seeded, TAU, type G, type Steps } from "../../draw";
import { mixHex } from "../../tint";
import type { IntroTint } from "../../types";

export type P = readonly [x: number, y: number];
export type Rnd = () => number;

export const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
export const span = (t: number, a: number, b: number) => clamp01((t - a) / (b - a));
export const smooth = (p: number) => p * p * (3 - 2 * p);

/** Every colour in it, light before dark. */
export interface Pal {
  bg: string; ink: string;
  /** The loading picture's sky: its top, its middle, over the city, and patches of paint in it. */
  night: [string, string, string]; patch: string;
  moon: [bright: string, dim: string];
  rim: string[]; arch: string[]; hair: string[]; tile: string[]; ochre: string[];
  arm: string[];
  /** The sun: its middle, its edge, the dark strokes in it. The pale ones are `swirl`. */
  sun: [string, string, string]; swirl: string;
  silver: string[]; gold: string[]; root: string[];
}

export const BG = "#03031c";
export const INK = "#f1eae8";

const OWN: Pal = {
  bg: BG, ink: INK,
  night: ["#03031c", "#0f0f52", "#171d7a"], patch: "#2222bc",
  moon: ["#fbf3dc", "#8192d9"],
  rim: ["#fffaea", "#f6ecce", "#dfd7c0"],
  arch: ["#fbf0c4", "#efd98e", "#dfd7c0", "#baada2", "#8a7690", "#5b4a68", "#4a2f38"],
  hair: ["#f3e9e4", "#cdbfc3", "#aa9ba3", "#8f9ccf", "#5f77b5", "#31387c", "#a5854f"],
  tile: ["#5a64a0", "#4b5373", "#3e3557", "#31375c", "#2733b0", "#1f2a8c", "#26437e"], ochre: ["#d09a2a", "#b87a1e", "#8f7a1e", "#a8601c"],
  arm: ["#6fa6e8", "#3f7fdc", "#2f66cc", "#2450b4", "#1a3894", "#132a74"],
  sun: ["#1a1a24", "#10104e", "#0c0c1f"], swirl: "#a9adbf",
  silver: ["#ffffff", "#e6e6f0", "#bec0d2", "#8f93c8", "#666cb2", "#262a5c"],
  gold: ["#fff3bd", "#f8da62", "#f0b83a", "#e08e2a"],
  root: ["#9cc4f4", "#5fa0ea", "#496ac1", "#3562c7", "#2f8fd0", "#6d66c8"],
};

/** Another theme's colours: its ground, its colour for the blues, its ink for the silver, and gold that leans to its colour, so
 *  the paint, the silver and the gold stay three things. On a light ground the silver turns to strokes of ink and colour. */
export function palette(tint: IntroTint | null): Pal {
  if (!tint) return OWN;
  const { bg, ink, mark, light } = tint, m = mixHex;
  const deep = m(mark, light ? ink : bg, .45), pale = m(mark, light ? bg : ink, .55), gilt = m(mark, light ? "#96650f" : "#efc45a", .62);
  return {
    bg, ink,
    night: [bg, m(bg, mark, .1), m(bg, mark, .24)], patch: m(bg, mark, .4),
    moon: light ? [m(mark, ink, .35), m(mark, bg, .45)] : [m(ink, mark, .12), m(mark, bg, .3)],
    rim: light ? [m(ink, bg, .12), m(ink, mark, .35), m(ink, bg, .4)] : [ink, m(ink, mark, .2), m(ink, mark, .4)],
    arch: [pale, m(ink, mark, .3), m(mark, ink, .5), mark, m(mark, bg, .35), m(mark, bg, .55), m(mark, bg, .72)],
    hair: [m(ink, mark, .15), m(ink, mark, .4), m(ink, bg, .4), mark, m(mark, bg, .35), m(mark, bg, .6), pale],
    tile: [m(bg, mark, .5), m(bg, ink, .3), m(bg, ink, .2), m(bg, mark, .25), m(bg, mark, .38), m(bg, mark, .3), m(bg, ink, .14)],
    ochre: [mark, m(mark, bg, .2), m(mark, bg, .4), deep],
    arm: [m(mark, light ? bg : ink, .3), mark, m(mark, bg, .2), m(mark, bg, .36), m(mark, bg, .52), m(mark, bg, .66)],
    sun: light ? [m(ink, "#000000", .3), m(ink, mark, .12), m(ink, "#000000", .5)] : [m(bg, "#000000", .5), m(bg, mark, .14), m(bg, "#000000", .7)],
    swirl: light ? m(ink, bg, .55) : m(ink, bg, .3),
    silver: light ? [m(ink, bg, .12), m(ink, mark, .35), m(mark, ink, .3), m(mark, bg, .25), m(mark, bg, .5), m(bg, mark, .12)] : [ink, m(ink, mark, .1), m(ink, bg, .25), m(ink, mark, .45), m(mark, bg, .35), m(bg, mark, .22)],
    gold: light ? [m(gilt, bg, .3), m(gilt, bg, .12), gilt, m(gilt, ink, .4)] : [m(gilt, ink, .6), m(gilt, ink, .22), gilt, m(gilt, "#b0601c", .45)],
    root: [m(bg, mark, .74), m(bg, mark, .62), m(bg, mark, .48), m(bg, mark, .42), m(m(bg, mark, .5), ink, .12), m(bg, ink, .34)],
  };
}

/** What was painted, and where it goes: `w` by `h` CSS pixels from (x, y), which count from the middle of the thing on it. */
export interface Sheet { c: HTMLCanvasElement; x: number; y: number; w: number; h: number }

/** Paint a part of the window on a sheet, `q` pixels to a CSS pixel. It begins at a whole pixel, so a sheet that isn't turned or
 *  stretched lies on the window's own, which costs next to nothing. */
export const paintSheet = (x: number, y: number, w: number, h: number, q: number, paint: (g: G) => void, solid = false) => atOnce(sheetSteps(x, y, w, h, q, function* (g) { paint(g); }, solid));
/** The same for `paint` that does it in steps. */
export function* sheetSteps(x: number, y: number, w: number, h: number, q: number, paint: (g: G) => Steps, solid = false): Steps<Sheet> {
  const c = document.createElement("canvas"), left = Math.floor(x * q), top = Math.floor(y * q);
  c.width = Math.max(1, Math.ceil((x + w) * q) - left); c.height = Math.max(1, Math.ceil((y + h) * q) - top);
  const g = c.getContext("2d", { alpha: !solid })!;
  g.setTransform(q, 0, 0, q, -left, -top);
  for (const _ of paint(g)) yield c;
  return { c, x: left / q, y: top / q, w: c.width / q, h: c.height / q };
}
export const lay = (g: G, s: Sheet) => { g.drawImage(s.c, s.x, s.y, s.w, s.h); };

/** A wash that goes over from one colour ([where, colour, opacity]) to the next, down or across a box, `q` strips to a CSS
 *  pixel. A canvas gradient is strewn with noise, which makes the picture kept for the next start several times as heavy. */
export function wash(g: G, q: number, [x, y, w, h]: readonly [number, number, number, number], down: boolean, list: ReadonlyArray<readonly [at: number, hex: string, a: number]>) {
  const n = Math.ceil((down ? h : w) * q);
  let k = 0;
  for (let i = 0; i < n; i++) {
    const p = (i + .5) / n;
    while (k < list.length - 2 && p > list[k + 1]![0]) k++;
    const [p0, c0, a0] = list[k]!, [p1, c1, a1] = list[k + 1]!, f = clamp01((p - p0) / (p1 - p0));
    g.fillStyle = fade(c0 === c1 ? c0 : mixHex(c0, c1, f), a0 + (a1 - a0) * f);
    if (down) g.fillRect(x, y + i / q, w, 1 / q); else g.fillRect(x + i / q, y, 1 / q, h);
  }
}

/** Strokes of any number, laid down colour by colour in the order the colours first came. A call to `lay` puts them on the
 *  sheet, so the next ones go over them. */
export class Strokes {
  private readonly of = new Map<string, Array<Path2D | undefined>>();
  /** The path of one colour and width. Widths go by quarters of a pixel, so few paths hold all the hairs. */
  private path(color: string, w: number): Path2D {
    let all = this.of.get(color);
    if (!all) this.of.set(color, all = []);
    return all[w && Math.max(1, Math.round(w * 4))] ??= new Path2D();
  }
  /** A hair through points, `w` wide. */
  hair(color: string, w: number, pts: P[]) {
    const p = this.path(color, w);
    let [x, y] = pts[0]!;
    p.moveTo(x, y);
    for (let i = 1; i < pts.length; i++) { const [nx, ny] = pts[i]!; p.quadraticCurveTo(x, y, (x + nx) / 2, (y + ny) / 2); x = nx; y = ny; }
    p.lineTo(x, y);
  }
  /** A square's outline, `a` from its middle to its sides. */
  frame(color: string, x: number, y: number, a: number, w: number, turn = 0) {
    const p = this.path(color, w), c = Math.cos(turn) * a, s = Math.sin(turn) * a;
    p.moveTo(x - c + s, y - s - c); p.lineTo(x + c + s, y + s - c); p.lineTo(x + c - s, y + s + c); p.lineTo(x - c - s, y - s + c); p.closePath();
  }
  dot(color: string, x: number, y: number, r: number) { const p = this.path(color, 0); p.moveTo(x + r, y); p.arc(x, y, r, 0, TAU); }
  rect(color: string, x: number, y: number, w: number, h: number) { this.path(color, 0).rect(x, y, w, h); }
  /** Corners in turn, the way a clock goes: shapes of one colour that lie on each other stay whole. */
  shape(color: string, pts: P[]) { const p = this.path(color, 0); pts.forEach(([x, y], i) => { if (i) p.lineTo(x, y); else p.moveTo(x, y); }); p.closePath(); }
  lay(g: G, alpha = 1) { atOnce(this.laying(g, alpha)); }
  /** The same in steps. */
  *laying(g: G, alpha = 1): Steps {
    let n = 0;
    g.globalAlpha = alpha; g.lineCap = "round"; g.lineJoin = "round";
    for (const [color, all] of this.of) {
      g.fillStyle = g.strokeStyle = color;
      all.forEach((p, w) => { if (!p) return; n++; if (w) { g.lineWidth = w / 4; g.stroke(p); } else g.fill(p); });
      if (n > 30) { n = 0; yield; }
    }
    this.of.clear();
    g.globalAlpha = 1;
  }
}

/** One mark of the brush: which colour, where, how long and wide, which way, which of its shapes, how strong. */
export interface Dab { row: number; x: number; y: number; long: number; wide: number; turn: number; shape: number; a: number }
const LONG = 80, HIGH = 28, SHAPES = 7;
/** Marks of a flat brush with its bristles in them, light along one edge and dark along the other: a line of them for each
 *  colour, painted once and laid by the thousand. */
export class Dabs {
  /** Whole, half and a quarter as large: a small mark comes from a small one, or its bristles turn to steps. */
  private readonly c: HTMLCanvasElement[];
  constructor(sets: ReadonlyArray<readonly [body: string, lit: string, dim: string]>) {
    const whole = paintSheet(0, 0, LONG * SHAPES, HIGH * sets.length, 1, (g) => {
      const r = seeded(5);
      g.lineCap = "round";
      sets.forEach(([body, lit, dim], row) => {
        // the paint, then the bristles in it: two that are light, two that are dark
        const paint = new Path2D(), tones = [lit, mixHex(body, lit, .22), mixHex(body, dim, .22), dim].map((c) => fade(c, .85)), fine = tones.map(() => [new Path2D(), new Path2D()]);
        for (let i = 0; i < SHAPES; i++) {
          const x = (i + .5) * LONG, y = (row + .5) * HIGH, bend = 3 * near(r);
          for (let j = 0; j < 13; j++) {
            const k = (j - 6) / 6, h = y + k * HIGH * .33, a = x - LONG / 2 + 4 + 5 * Math.abs(k) ** 3 + 13 * r() ** 2.4, b = x + LONG / 2 - 3 - 6 * Math.abs(k) ** 3 - 24 * r() ** 2.2, t = r(), tone = k + .7 * near(r);
            const line = (p: Path2D, from: number, to: number) => { p.moveTo(from, h); p.quadraticCurveTo((from + to) / 2, h + bend, to, h + bend * .4); };
            line(paint, a, b); line(fine[tone < -.45 ? 0 : tone > .5 ? 3 : t < .5 ? 1 : 2]![r() < .5 ? 0 : 1]!, a + 14 * r() * t, b - 20 * r() * t);
          }
        }
        g.strokeStyle = body; g.lineWidth = 2.6; g.stroke(paint);
        [1, 2, 0, 3].forEach((t) => fine[t]!.forEach((p, w) => { g.strokeStyle = tones[t]!; g.lineWidth = w ? 1.6 : 1; g.stroke(p); }));
      });
    }).c;
    this.c = [whole];
    for (const _ of [1, 2]) { const from = this.c.at(-1)!; this.c.push(paintSheet(0, 0, from.width / 2, from.height / 2, 1, (g) => { g.drawImage(from, 0, 0, from.width / 2, from.height / 2); }).c); }
  }
  /** Lay these on `g`, which is only scaled and moved. */
  lay(g: G, all: Iterable<Dab>) {
    const { a: k, e: left, f: top } = g.getTransform();
    g.save();
    for (const { row, x, y, long, wide, turn, shape, a } of all) {
      const c = Math.cos(turn) * k, s = Math.sin(turn) * k, u = long / (LONG * .82), v = wide / (HIGH * .8), small = v * k < .3 ? 2 : v * k < .6 ? 1 : 0, l = LONG >> small, h = HIGH / 2 ** small;
      g.globalAlpha = a;
      g.setTransform(c * u, s * u, -s * v, c * v, x * k + left, y * k + top);
      g.drawImage(this.c[small]!, Math.floor(shape * SHAPES) * l, row * h, l, h, -LONG / 2, -HIGH / 2, LONG, HIGH);
    }
    g.restore();
  }
}

/** Where a curve through points is at `s` (0 the first, 1 the last), in even steps from point to point. */
export function on(pts: readonly P[], s: number): [number, number] {
  const n = pts.length - 1, at = clamp01(s) * n, i = Math.min(n - 1, Math.floor(at)), t = at - i;
  const a = pts[Math.max(0, i - 1)]!, b = pts[i]!, c = pts[i + 1]!, d = pts[Math.min(n, i + 2)]!;
  const f = (k: 0 | 1) => .5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t ** 3);
  return [f(0), f(1)];
}
/** The way a curve goes at `s`, as an angle. */
export const way = (pts: readonly P[], s: number) => { const a = on(pts, Math.max(0, s - .01)), b = on(pts, Math.min(1, s + .01)); return Math.atan2(b[1] - a[1], b[0] - a[0]); };

/** A spiral from its middle out: `turns` turns to radius `r`, ending at angle `end`. */
export function curl(x: number, y: number, r: number, turns: number, end: number, back = false, n = Math.ceil(turns * 16)): P[] {
  return Array.from({ length: n + 1 }, (_, i) => { const p = i / n, a = end + (back ? 1 : -1) * (1 - p) * turns * TAU, d = r * p ** .9; return [x + Math.cos(a) * d, y + Math.sin(a) * d] as P; });
}

export const pick = <T,>(list: readonly T[], r: Rnd): T => list[Math.floor(r() * list.length)]!;
/** Around 0, seldom far from it (within -1 and 1). */
export const near = (r: Rnd) => (r() + r() + r()) / 1.5 - 1;
export const thin = (colors: readonly string[], a: number) => colors.map((c) => fade(c, a));
