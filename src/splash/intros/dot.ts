// Dot Matrix's opening, a dot display lighting up: on black with a fine grid of faint dots a scan column runs across the
// grid and lights its dots to spell "gachamod", and the signal dot
// after the word blinks once, in the colour picked for Dot Matrix (red unless another is picked, the game's colour
// with "Game colour"). Then the picture breaks into the grid: from that dot outward every cell becomes a disc that
// shrinks away, carrying its dot with it, a ring of lit dots runs ahead of the break, and the app shows between them.
// The light scheme is the same in black on white. Everything is drawn on one canvas; #root
// only scales. In another theme's colours (IntroCtx.tint) the ground, the dots and the signal dot take its background,
// text and own colour. Owner: SHELL area.
import { fade, plate, TAU, type G } from "../draw";
import { rgbOf } from "../tint";
import type { First, Intro, IntroCtx, View } from "../types";

const GROTESK = `"Space Grotesk", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;

/** Total length of the opening (ms). */
const T = 1540;
/** The scan column crosses the window between these times. */
const SWEEP_IN = 100;
const SWEEP_OUT = 520;
/** How long a dot takes to light, and how fast the scan's trail fades. */
const LIT_IN = 140;
const TRAIL = 70;
/** The signal dot: on, off, on again, then gone. */
const RED_ON = 580;
const RED_OFF = 680;
const RED_BACK = 740;
const RED_GO = 1260;
const RED_END = 1400;
/** When the picture breaks up, how long the ripple takes to reach the farthest corner, and how long one disc shrinks. */
const BREAK = 820;
const SPREAD = 420;
const SHRINK = 300;
/** The ring of lit dots that runs just ahead of the break: how far ahead (ms) and how wide. */
const RING_LEAD = 30;
const RING_W = 80;

/** "gachamod" in a dot font five wide: rows 0 and 1 hold the tall strokes, 2 to 6 the body, 7 and 8 the tail of the g. */
const GLYPHS: Record<string, string[]> = {
  g: [".....", ".....", ".####", "#...#", "#...#", "#...#", ".####", "....#", ".###."],
  a: [".....", ".....", ".###.", "....#", ".####", "#...#", ".####"],
  c: [".....", ".....", ".####", "#....", "#....", "#....", ".####"],
  h: ["#....", "#....", "#.##.", "##..#", "#...#", "#...#", "#...#"],
  m: [".....", ".....", "##.#.", "#.#.#", "#.#.#", "#.#.#", "#.#.#"],
  o: [".....", ".....", ".###.", "#...#", "#...#", "#...#", ".###."],
  d: ["....#", "....#", ".####", "#...#", "#...#", "#...#", ".####"],
};
const WORD = "gachamod";
/** The word is 47 columns, then a gap and the signal dot: 49 columns by 9 rows, centred on the window's middle dot. */
const COLS = WORD.length * 6 + 1;
const MID_C = (COLS - 1) / 2;
const MID_R = 4;
const RED_C = COLS - 1;
const RED_R = 6;

/** The signal dot when another theme is showing and the intro keeps its own colours (it can be picked for any theme). */
const RED = "#e8231d";
/** The signal dot's colour: Dot Matrix's --sig, which follows the accent picked in Settings, Appearance. */
function signalColor(): string {
  const r = document.documentElement;
  return (r.dataset.theme === "dot" && getComputedStyle(r).getPropertyValue("--sig").trim()) || RED;
}
const SCHEMES = {
  dark: { ground: "#000", ink: "#fff", field: "255 255 255" },
  light: { ground: "#fff", ink: "#000", field: "0 0 0" },
};
/** The colours to draw in: the theme's background and text when tinted, else black and white by scheme. */
const colors = ({ scheme, tint }: Pick<IntroCtx, "scheme" | "tint">) =>
  tint ? { ground: tint.bg, ink: tint.ink, field: rgbOf(tint.ink).join(" ") } : SCHEMES[scheme];
/** A faint dot's opacity, and how much the scan column adds at most. */
const FIELD_A = 0.14;
const SCAN_A = 0.4;
/** The scan's brightness is drawn in this many steps (one path each). */
const STEPS = 6;

/** The grid's pitch (px): the word and its signal dot take about 60% of the width, at most 30% of the height. */
const pitch = (w: number, h: number) => Math.max(8, Math.min(22, Math.round(Math.min((w * 0.6) / COLS, (h * 0.3) / 9))));
/** A faint dot's radius at a pitch. */
const fieldR = (p: number) => Math.max(1, p * 0.1);

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
const smooth = (v: number) => v * v * (3 - 2 * v);
const out3 = (v: number) => 1 - (1 - v) ** 3;

type Key = [ms: number, frame: Keyframe];
/** One element's part, as keyframes at absolute times on the shared timeline; the last one holds to the end. */
const track = (target: Element, keys: Key[]) => {
  const frames: Keyframe[] = keys.map(([ms, f]) => ({ ...f, offset: ms / T }));
  const last = keys[keys.length - 1];
  if (last && last[0] < T) frames.push({ ...last[1], easing: "linear", offset: 1 });
  return target.animate(frames, { duration: T, fill: "both" });
};

/** The signal dot's radius at time t, for a full radius of `r`: it pops in, blinks off and back, then swells and goes. */
function redRadius(t: number, r: number) {
  if (t < RED_ON || (t >= RED_OFF && t < RED_BACK) || t >= RED_END) return 0;
  if (t < RED_OFF) {
    const u = clamp01((t - RED_ON) / 100);
    return r * (u < 0.5 ? 1.25 * out3(u / 0.5) : 1.25 - 0.25 * smooth((u - 0.5) / 0.5));
  }
  if (t < RED_GO) return r;
  const u = (t - RED_GO) / (RED_END - RED_GO);
  if (u < 0.3) return r * (1 + 0.15 * smooth(u / 0.3));
  const v = (u - 0.3) / 0.7;
  return r * 1.15 * (1 - v * v);
}

/** The grid's dots round its middle one that the first screen's ring is made of, in their order round it. */
const ROUND = [[0, -2], [1, -2], [2, -1], [2, 0], [2, 1], [1, 2], [0, 2], [-1, 2], [-2, 1], [-2, 0], [-2, -1], [-1, -2]] as const;
/** One light round it (ms), in this many steps. */
const TURN = 960;
const TURN_STEPS = 24;

/** Before it plays: the grid at rest, and twelve of its dots round the tip's icon lighting up one after the other. */
function first(v: View): First {
  const { W, H, u } = v, own = colors(v), hex = (c: string) => (c.length === 4 ? c.replace(/[0-9a-f]/g, "$&$&") : c), ink = hex(own.ink), P = pitch(W, H), FR = fieldR(P), reach = 2 * P + P * 0.4;
  const dot = (g: G, x: number, y: number, r: number) => { g.moveTo(x + r, y); g.arc(x, y, r, 0, TAU); };
  return {
    bg: hex(own.ground),
    scene(g) {
      g.fillStyle = own.ground;
      g.fillRect(0, 0, W, H);
      g.beginPath();
      for (let j = -Math.ceil(H / 2 / P) - 1; j <= Math.ceil(H / 2 / P) + 1; j++) for (let i = -Math.ceil(W / 2 / P) - 1; i <= Math.ceil(W / 2 / P) + 1; i++) dot(g, W / 2 + i * P, H / 2 + j * P, FR);
      g.fillStyle = `rgb(${own.field} / ${FIELD_A})`;
      g.fill();
    },
    moves: [{
      x: W / 2 - reach, y: H / 2 - reach, w: 2 * reach, h: 2 * reach, n: TURN_STEPS, ms: TURN / TURN_STEPS, from: 0,
      draw(g, t) {
        if (t === null) return;
        ROUND.forEach(([i, j], k) => {
          const since = (t / TURN - k / ROUND.length + 1) % 1, b = (1 - since) ** 2;
          g.beginPath(); dot(g, W / 2 + i * P, H / 2 + j * P, FR + (P * 0.26 - FR) * b);
          g.fillStyle = fade(ink, 0.12 + 0.88 * b); g.fill();
        });
      },
    }],
    // (with animations off the dots stand still, so a plain ring says that something is going on)
    ring: document.documentElement.dataset.motion === "reduced" ? { r: 21, w: 1.8, color: ink } : { r: 0, w: 0, color: ink },
    // (the grid's size goes by the window's)
    name: { font: ["700", 40, `"Doto", ${GROTESK}`], ink, y: -reach / u - 34, space: 0.02 },
    tip: { font: ["400", 17, GROTESK], ink: fade(ink, 0.86), y: reach / u + 32, lead: 30 },
    icon: { size: 22, ink: fade(ink, 0.6), at: "ring" },
    key: {
      font: ["400", 11.5, `"Space Mono", ui-monospace, monospace`], ink: fade(ink, 0.86), space: 0.1, caps: true, h: 19, pad: 8.5,
      plate(g, x, y, w, h) { plate(g, x, y, w, h, h / 2, null, fade(ink, 0.45)); },
    },
    // a dotted rule
    around(g, last) {
      g.fillStyle = fade(ink, 0.42);
      for (let x = -56; x <= 56; x += 8) { g.beginPath(); g.arc(x, last + 36, 1.45, 0, TAU); g.fill(); }
    },
  };
}

export const intro: Intro = {
  length: T,
  from: SWEEP_IN - 60,
  first,

  build(ctx) {
    const { stage } = ctx;
    const c = colors(ctx);
    stage.style.setProperty("--splash-bg", c.ground);
    stage.style.setProperty("--splash-ink", c.ink);
  },

  async play(ctx) {
    const { stage, app, signal } = ctx;
    const c = colors(ctx);
    const sig = ctx.tint?.mark ?? signalColor();
    const W = innerWidth;
    const H = innerHeight;
    const P = pitch(W, H);
    const FR = fieldR(P);
    const LR = P * 0.36; // a lit dot
    const RR = P * 0.4; // the signal dot
    const R0 = P * Math.SQRT1_2 + 1.2; // a disc that still covers its cell, overlapping its neighbours so no seam shows
    const cx = W / 2;
    const cy = H / 2;

    const canvas = document.createElement("canvas");
    canvas.className = "dot-grid";
    const dpr = devicePixelRatio || 1;
    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round(H * dpr);
    const g = canvas.getContext("2d");
    if (!g) {
      await stage.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 240, easing: "ease-out", fill: "forwards" }).finished.catch(() => {});
      return;
    }
    g.setTransform(dpr, 0, 0, dpr, 0, 0);

    // every cell on screen plus a ring outside it: its centre, when the scan passes it, when its disc starts to
    // shrink (by distance from the signal dot), and whether it's part of the word
    const i0 = -Math.ceil(cx / P) - 1;
    const i1 = Math.ceil(cx / P) + 1;
    const j0 = -Math.ceil(cy / P) - 1;
    const j1 = Math.ceil(cy / P) + 1;
    const nx = i1 - i0 + 1;
    const n = nx * (j1 - j0 + 1);
    const at = (i: number, j: number) => (j - j0) * nx + (i - i0);
    const xs = new Float32Array(n);
    const ys = new Float32Array(n);
    const pass = new Float32Array(n);
    const wait = new Float32Array(n);
    const lit = new Uint8Array(n);
    const size = new Float32Array(n);
    const rx = cx + (RED_C - MID_C) * P;
    const ry = cy + (RED_R - MID_R) * P;
    const red = at(RED_C - MID_C, RED_R - MID_R);
    const far = Math.max(Math.hypot(rx, ry), Math.hypot(W - rx, ry), Math.hypot(rx, H - ry), Math.hypot(W - rx, H - ry));
    const span = W + 4 * P;
    for (let j = j0; j <= j1; j++) {
      for (let i = i0; i <= i1; i++) {
        const k = at(i, j);
        const x = cx + i * P;
        const y = cy + j * P;
        xs[k] = x;
        ys[k] = y;
        pass[k] = SWEEP_IN + ((x + 2 * P) / span) * (SWEEP_OUT - SWEEP_IN);
        wait[k] = BREAK + (Math.hypot(x - rx, y - ry) / far) * SPREAD;
      }
    }
    [...WORD].forEach((ch, l) => (GLYPHS[ch] ?? []).forEach((row, r) => [...row].forEach((d, col) => {
      if (d === "#") lit[at(l * 6 + col - MID_C, r - MID_R)] = 1;
    })));

    const dot = (p: Path2D, x: number, y: number, r: number) => { p.moveTo(x + r, y); p.arc(x, y, r, 0, TAU); };
    const draw = (t: number) => {
      g.clearRect(0, 0, W, H);
      // each cell's disc: whole until the ripple reaches it, then shrinking to nothing
      for (let k = 0; k < n; k++) size[k] = 1 - smooth(clamp01((t - wait[k]) / SHRINK));
      g.fillStyle = c.ground;
      if (t < BREAK) g.fillRect(0, 0, W, H);
      else {
        const ground = new Path2D();
        for (let k = 0; k < n; k++) if (size[k] > 0) dot(ground, xs[k], ys[k], R0 * size[k]);
        g.fill(ground);
      }

      // the faint dots, brighter at the scan column and fading behind it; the word's dots light as it passes
      const head = -2 * P + span * clamp01((t - SWEEP_IN) / (SWEEP_OUT - SWEEP_IN));
      const rr = redRadius(t, RR);
      const field = Array.from({ length: STEPS }, () => new Path2D());
      const on = new Path2D();
      for (let k = 0; k < n; k++) {
        const s = size[k];
        if (s <= 0) continue;
        const x = xs[k];
        const y = ys[k];
        const p = pass[k];
        if (lit[k] && t >= p) {
          const u = (t - p) / LIT_IN;
          const r = u >= 1 ? LR : u < 0.45 ? FR + (LR * 1.22 - FR) * out3(u / 0.45) : LR * (1.22 - 0.22 * smooth((u - 0.45) / 0.55));
          dot(on, x, y, Math.min(r, R0 * s * 0.78));
          continue;
        }
        if (k === red && rr > 0) continue;
        const scan = t < SWEEP_IN ? 0 : t >= p ? Math.exp(-(t - p) / TRAIL) : Math.exp(-(((head - x) / (1.2 * P)) ** 2));
        const ring = t < BREAK - RING_W ? 0 : Math.exp(-(((t - wait[k] + RING_LEAD) / RING_W) ** 2));
        const b = Math.max(scan, ring);
        dot(field[Math.min(STEPS - 1, Math.round(b * (STEPS - 1)))], x, y, FR * s);
      }
      field.forEach((p, i) => {
        g.fillStyle = `rgb(${c.field} / ${FIELD_A + (SCAN_A * i) / (STEPS - 1)})`;
        g.fill(p);
      });
      g.fillStyle = c.ink;
      g.fill(on);
      if (rr > 0) {
        g.fillStyle = sig;
        g.beginPath();
        g.arc(rx, ry, rr, 0, TAU);
        g.fill();
      }
    };

    draw(0);
    stage.append(canvas);
    stage.dataset.on = "";

    const all: Animation[] = [];
    // the app settles from a little close as the discs shrink off it
    all.push(track(app, [
      [0, { transform: "scale(1.02)" }],
      [BREAK, { transform: "scale(1.02)", easing: "cubic-bezier(.2,.7,.2,1)" }],
      [T, { transform: "none" }],
    ]));

    await new Promise<void>((res) => {
      let raf = 0;
      const tick = () => {
        if (signal.aborted) return res();
        const t = ctx.now();
        draw(Math.min(t, T));
        if (t >= T) return res();
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
      signal.addEventListener("abort", () => { cancelAnimationFrame(raf); res(); }, { once: true });
    });
    if (!signal.aborted) await Promise.all(all.map((a) => a.finished.catch(() => {})));
  },
};
