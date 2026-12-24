// What the seasonal scenes are drawn with (stage.ts runs them): small helpers, and the kit each scene gets, with the
// window's measures, the theme's look and `put`, which places a picture the way that look wants it.
// Owner: SETTINGS/AI area.
import type { Season } from "../../lib/fun";
import type { Look } from "./looks";
import type { Tones } from "./tones";

export type Ctx = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
export interface Rect { x: number; y: number; w: number; h: number }

/** What the window tells the stage (ui/Seasonal.tsx). */
export type StageMessage =
  | { is: "canvas"; canvas: OffscreenCanvas }
  | { is: "size"; w: number; h: number; dpr: number; ledge: number; pane: Rect }
  | { is: "scene"; season: Season | null; theme: string; light: boolean; paneLight: boolean; accent: string }
  | { is: "air"; on: boolean }
  | { is: "pointer"; x: number; y: number };

/** A picture drawn once and stamped many times. `r` is half its side in CSS px. */
export interface Sprite { c: CanvasImageSource; r: number }

/** A scene has two parts: what floats in the air (it moves, and leaves while nobody looks
 *  or background motion is off), and what is hung up for the season along the title bar and the floor, which stays. */
export interface Scene {
  step(dt: number): void;
  air(g: Ctx): void;
  dress(g: Ctx): void;
}

export interface Kit {
  w: number; h: number;
  /** The title bar's bottom edge, which things hang from and land on. */
  ledge: number;
  /** The page's area (the rest is sidebar and title bar). */
  pane: Rect;
  /** Seconds of motion so far. It stands still with the air. */
  t: number;
  /** How far the wind blows, about -1 to 1, with a gust now and then. */
  wind: number;
  /** Canvas pixels per CSS px. */
  sharp: number;
  theme: string;
  look: Look;
  /** The colours for a dark and a light surface. The same twice when the whole window is one or the other. */
  tones: [Tones, Tones];
  /** Which of the two is under a point. */
  surf(x: number, y: number): 0 | 1;
  /** One of something for each surface. */
  both<T>(make: (c: Tones) => T): [T, T];
  pointer: { x: number; y: number; vx: number; vy: number };
  put(g: Ctx, s: Sprite, x: number, y: number, alpha: number, turn?: number, wide?: number): void;
  /** Back to plain CSS px, for lines drawn by hand after `put`. */
  plain(g: Ctx, alpha?: number): void;
}

export const TAU = Math.PI * 2;
export const between = (a: number, b: number) => a + Math.random() * (b - a);
export const pick = <T>(list: readonly T[]): T => list[Math.floor(Math.random() * list.length)]!;
export const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const ease = (v: number) => { const x = clamp(v); return x * x * (3 - 2 * x); };
/** The same number between 0 and 1 for the same place every time. */
export const hash = (n: number) => { const s = Math.sin(n * 127.1 + 11.7) * 43758.5453; return s - Math.floor(s); };
/** A smooth line through those numbers. */
export const wave = (x: number) => { const i = Math.floor(x); return hash(i) + (hash(i + 1) - hash(i)) * ease(x - i); };

/** Pictures are drawn at this many pixels per CSS px (the stage sets it before a scene is made). */
let sharp = 1;
export const setSharp = (k: number) => { sharp = k; };

export function bake(r: number, draw: (g: Ctx) => void): Sprite {
  const n = Math.max(2, Math.ceil(r * 2 * sharp));
  let c: OffscreenCanvas | HTMLCanvasElement;
  if (typeof OffscreenCanvas !== "undefined") c = new OffscreenCanvas(n, n);
  else { c = document.createElement("canvas"); c.width = c.height = n; }
  const g = c.getContext("2d") as Ctx;
  g.setTransform(n / (r * 2), 0, 0, n / (r * 2), n / 2, n / 2);
  g.lineJoin = g.lineCap = "round";
  draw(g);
  return { c, r };
}

/** A soft round light. */
export const glow = (r: number, colour: string, core = 0) => bake(r, (g) => {
  const f = g.createRadialGradient(0, 0, r * core, 0, 0, r);
  // eased by hand: a straight fade ends in a visible rim
  for (const [at, a] of [[0, 1], [.25, .62], [.5, .28], [.75, .08], [1, 0]] as const) f.addColorStop(at, fade(colour, a));
  g.fillStyle = f; g.fillRect(-r, -r, r * 2, r * 2);
});

/** A #rrggbb (or rgb()) colour with an alpha. */
export function fade(colour: string, a: number): string {
  const m = /^#([0-9a-f]{6})$/i.exec(colour);
  if (m) { const n = parseInt(m[1]!, 16); return `rgb(${n >> 16} ${(n >> 8) & 255} ${n & 255} / ${a})`; }
  const p = colour.match(/[\d.]+/g);
  return p && p.length >= 3 ? `rgb(${p[0]} ${p[1]} ${p[2]} / ${a})` : colour;
}
