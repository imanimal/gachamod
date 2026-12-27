// What the openings (splash/intros) and the first screen (first.ts) draw with on a canvas. Owner: SHELL area.
import { mixHex, rgbOf } from "./tint";
import type { Cloth, First, Layer } from "./types";

export type G = CanvasRenderingContext2D;
export const TAU = Math.PI * 2;

/** Work that stops every few milliseconds, so a page in use can go on in between, with the canvas it was painting on. */
export type Steps<T = void> = Generator<HTMLCanvasElement | void, T>;
/** All of it at once. */
export function atOnce<T>(steps: Steps<T>): T { for (;;) { const s = steps.next(); if (s.done) return s.value; } }

/** The same row of numbers (0 to 1) every time for one seed. */
export function seeded(seed: number): () => number {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** "#rrggbb" at an opacity. */
export function fade(hex: string, a: number): string {
  const [r, g, b] = rgbOf(hex);
  return `rgba(${r}, ${g}, ${b}, ${a})`;
}

/** A gradient's stops ([where, "#rrggbb", opacity]) mixed as CSS mixes them: each colour counts by its opacity. */
export function stops(gr: CanvasGradient, list: Array<[at: number, hex: string, a: number]>): CanvasGradient {
  list.forEach(([at, hex, a], i) => {
    gr.addColorStop(at, fade(hex, a));
    const next = list[i + 1];
    if (!next || (next[1] === hex)) return;
    for (let k = 1; k < 8; k++) {
      const p = k / 8, sum = a + (next[2] - a) * p;
      gr.addColorStop(at + (next[0] - at) * p, fade(mixHex(hex, next[1], sum ? (next[2] * p) / sum : p), sum));
    }
  });
  return gr;
}

/** A plate with round corners (`r` for all, or one each from the top left): its fill, and a line just inside its edge. */
export function plate(g: G, x: number, y: number, w: number, h: number, r: number | number[], fill: string | null, line?: string, lw = 1) {
  if (fill) { g.beginPath(); g.roundRect(x, y, w, h, r); g.fillStyle = fill; g.fill(); }
  if (!line) return;
  const by = lw / 2, inner = Array.isArray(r) ? r.map((v) => Math.max(0, v - by)) : Math.max(0, r - by);
  g.beginPath(); g.roundRect(x + by, y + by, w - lw, h - lw, inner);
  g.lineWidth = lw; g.strokeStyle = line; g.stroke();
}

let pad: HTMLCanvasElement | undefined;
/** What `paint` draws in a box, laid on `g` as one sheet: with one opacity and one glow for all of it. `g` is only scaled
 *  and moved, and the sheet lies on its pixels exactly. */
export function sheet(g: G, x: number, y: number, w: number, h: number, paint: (p: G) => void, how: { alpha?: number; glow?: [color: string, blur: number] } = {}) {
  const { a: k, e, f } = g.getTransform(), left = Math.floor(x * k + e), top = Math.floor(y * k + f);
  pad ??= document.createElement("canvas");
  pad.width = Math.ceil((x + w) * k + e) - left;
  pad.height = Math.ceil((y + h) * k + f) - top;
  const p = pad.getContext("2d", { willReadFrequently: true })!;
  p.setTransform(k, 0, 0, k, e - left, f - top);
  paint(p);
  g.save();
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.globalAlpha = how.alpha ?? 1;
  if (how.glow) { g.shadowColor = how.glow[0]; g.shadowBlur = how.glow[1] * k; }
  g.drawImage(pad, left, top);
  g.restore();
}

/** The net of a cloth (First.cloths): how it lies at each knot, line by line, as 13 whole numbers. Sway and crawl count in 16ths of a pixel
 *  (`k` to a CSS pixel), shine in 256ths, and where crawl and shine begin in 65536ths of a turn. */
export function netOf({ x, y, w, h, step = 1, bend }: Cloth, k: number): { cols: number; rows: number; net: Int16Array } {
  const cols = Math.floor(w / step) + 2, rows = Math.floor(h / step) + 2, net = new Int16Array(cols * rows * 13);
  for (let j = 0, at = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
    const { sway = [], crawl = [0, 0], crawlAt = 0, shine = 0, shineAt = 0 } = bend!(x + i * step, y + j * step);
    for (const n of [0, 1]) for (const v of sway[n] ?? [0, 0, 0, 0]) net[at++] = Math.round(16 * k * v);
    for (const v of crawl) net[at++] = Math.round(16 * k * v);
    net[at++] = Math.round(65536 * crawlAt); net[at++] = Math.round(256 * shine); net[at++] = Math.round(65536 * shineAt);
  }
  return { cols, rows, net };
}

/** A canvas of so many pixels for pictures that are read back or laid on others: drawn without the graphics card. `alpha`: it
 *  can have holes. Without them it weighs less, but letters get the coloured edges Windows gives them. */
export function blank(w: number, h: number, alpha = false): [HTMLCanvasElement, G] {
  const c = document.createElement("canvas");
  c.width = w; c.height = h;
  return [c, c.getContext("2d", { willReadFrequently: true, alpha })!];
}

/** Where a part of the window lies in a picture of it with `k` pixels to a CSS pixel: left, top, width, height. */
export function pixels({ x, y, w, h }: { x: number; y: number; w: number; h: number }, k: number): [number, number, number, number] {
  const left = Math.floor(x * k), top = Math.floor(y * k);
  return [left, top, Math.ceil((x + w) * k) - left, Math.ceil((y + h) * k) - top];
}

/** How a picture that moves is after `s` seconds (gacha-paint lib.rs has the same): how far it has turned, how far off its place it is, and how
 *  much of it shows. */
export function layAt({ turn, drift, breath, share = 1, at = 0 }: Pick<Layer, "turn" | "drift" | "breath" | "share" | "at">, s: number): { angle: number; x: number; y: number; a: number } {
  const p = breath ? ((s / breath + at) % 1) / share : .5, far = drift ? .5 - .5 * Math.cos(s / drift[2] * TAU) : 0;
  return { angle: turn ? (s / turn % 1) * TAU : 0, x: far * (drift?.[0] ?? 0), y: far * (drift?.[1] ?? 0), a: p < 1 ? .5 - .5 * Math.cos(p * TAU) : 0 };
}

/** A first screen without its words in a window of W x H, as the opening finds it, and what is under each thing that
 *  moves in it. `rest`: with what stands in it and moves, as it is before it does. */
export function* stillOf(f: First, W: number, H: number, k: number, rest = false): Steps<{ all: HTMLCanvasElement; under: HTMLCanvasElement[] }> {
  const [all, g] = blank(Math.round(W * k), Math.round(H * k));
  g.setTransform(k, 0, 0, k, 0, 0);
  yield* f.scene(g) ?? [];
  if (rest) for (const l of f.layers ?? []) if (l.stands) { g.save(); g.globalAlpha = layAt(l, 0).a; yield* l.draw(g) ?? []; g.restore(); }
  const under = (f.moves ?? []).map((m) => {
    const [x, y, w, h] = pixels(m, k), [part, p] = blank(w, h);
    p.drawImage(all, -x, -y);
    return part;
  });
  g.setTransform(k, 0, 0, k, 0, 0);
  for (const m of f.moves ?? []) { g.save(); m.draw(g, null); g.restore(); }
  return { all, under };
}
