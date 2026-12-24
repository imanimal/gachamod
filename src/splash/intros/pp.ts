// Petit Planet's opening, a drop from the night sky through the clouds. The sky is the one from the official site, with
// small dots and a few honey stars. It slides up and off with a
// band of cream cloud on its bottom edge, and the app rises a little into place under the cloud. Everything moves with
// transforms on the stage; #root only moves. In another theme the sky is that theme's background with its colour for
// the honey and its text for the cream. Owner: SHELL area.
import type { First, Intro, IntroTint, View } from "../types";
import { fade, plate, sheet, stops, TAU, type G } from "../draw";
import { mixHex, rgbOf } from "../tint";

const BG = "#1b2554";
const INK = "#f6f0d8";
const RUBIK = `"Rubik", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;

/** Total length of the opening (ms); every piece runs on this one timeline. */
const T = 1300;
/** When the sky starts to rise, and when it is gone. */
const RISE = 220;
const GONE = 1150;
/** Where the opening starts in it. */
const FROM = RISE - 80;
/** How far the cloud hangs below the sky's edge (px). Keep in step with pp.css (.pp-cloud: 110px tall, 30px of it
    over the sky) plus a little so no puff is left showing. */
const CLOUD = 90;

/** Honey stars: where (as % of the window), size (px) and when each starts its twinkle (s). */
const STARS: Array<[x: number, y: number, s: number, d: number]> = [
  [14, 18, 16, 0], [82, 12, 12, 0.7], [70, 34, 9, 1.3], [24, 70, 11, 0.4], [88, 74, 15, 1.8], [8, 46, 8, 1.1], [52, 10, 8, 2.1],
];

const add = (parent: HTMLElement, cls: string) => {
  const e = document.createElement("div");
  e.className = cls;
  parent.append(e);
  return e;
};

/** The honey star's outline, in a box of 24. */
const STAR = "M12 3.2l2.6 5.4 5.9.8-4.3 4.1 1.1 5.9L12 16.6l-5.3 2.8 1.1-5.9-4.3-4.1 5.9-.8z";
/** The honey star (pp.css --pp-star) in `color`. */
const star = (color: string) => {
  const c = color.replace("#", "%23");
  return `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='${STAR}' fill='${c}' stroke='${c}' stroke-width='2.4' stroke-linejoin='round'/%3E%3C/svg%3E")`;
};

/** The sky's colours: `top` and `low` where it's shaded, `glow` with its opacity below it, the cloud's two (`c1`, `c2`). */
interface Colours { bg: string; ink: string; honey: string; dot: string; dot2: string; glow: [hex: string, a: number]; top: string; low: string; c1: string; c2: string }
/** Its own (as in pp.css), or another theme's. Then the sky is that theme's background, shaded toward its colour at the
    top and bottom with a glow of it below; the dots are its text and the stars its colour. The cloud is a lighter band
    than the sky (on a light background, nearly white) so it shows as it passes over the app. */
function colours(t: IntroTint | null, scheme: "dark" | "light"): Colours {
  if (!t) return { bg: BG, ink: INK, honey: "#fcd46c", dot: "#fffce0", dot2: "#ffecb4", glow: ["#6cc0de", 0.35], top: "#1e2a5e", low: "#24356e", ...(scheme === "dark" ? { c1: "#2a3466", c2: "#222b5a" } : { c1: "#fffce0", c2: "#e8e0c6" }) };
  return {
    bg: t.bg, ink: t.ink, honey: t.mark, dot: t.ink, dot2: mixHex(t.ink, t.mark, 0.5), glow: [t.mark, t.light ? 0.22 : 0.3],
    top: mixHex(t.bg, t.mark, 0.05), low: mixHex(t.bg, t.mark, 0.14),
    c1: t.light ? mixHex(t.bg, "#ffffff", 0.75) : mixHex(t.bg, t.ink, 0.16), c2: t.light ? mixHex(t.bg, t.ink, 0.07) : mixHex(t.bg, t.ink, 0.1),
  };
}

/** Another theme's colours on the stage. */
function paint(stage: HTMLElement, c: Colours) {
  const set = (k: string, v: string) => stage.style.setProperty(k, v);
  set("--pp-bg", c.bg);
  set("--pp-ink", c.ink);
  set("--pp-honey", c.honey);
  set("--pp-star", star(c.honey));
  set("--pp-dot", c.dot);
  set("--pp-dot-2", c.dot2);
  set("--pp-glow", fade(...c.glow));
  set("--pp-sky-t", c.top);
  set("--pp-sky-b", c.low);
  set("--pp-c1", c.c1);
  set("--pp-c2", c.c2);
}

// ── the first screen: the same sky with its stars twinkling, before it slides off ──

/** The dots of pp.css: the size of the tile each kind repeats in, its place there, radius of its core and its edge, opacity. */
const DOTS = [[130, 110, 0.22, 0.3, 1, 1.6, 0.75], [170, 150, 0.7, 0.64, 0.9, 1.4, 0.5], [230, 190, 0.4, 0.8, 1.2, 1.8, 0.45]] as const;

/** The sky of pp.css (.pp-sky, .pp-cloud) on a canvas. */
function drawSky(g: G, { W, H, u }: View, c: Colours) {
  const sky = g.createLinearGradient(0, 0, 0, H);
  sky.addColorStop(0, c.top); sky.addColorStop(0.45, c.bg); sky.addColorStop(1, c.low);
  g.fillStyle = sky;
  g.fillRect(0, 0, W, H);
  g.save();
  g.translate(W / 2, H * 1.15); g.scale(1120 * u, 480 * u);
  g.fillStyle = stops(g.createRadialGradient(0, 0, 0, 0, 0, 1), [[0, ...c.glow], [0.7, c.glow[0], 0]]);
  g.fillRect(-1, -1, 2, 2);
  g.restore();
  for (const [w, h, u, v, core, edge, a] of [...DOTS].reverse()) {
    const hex = w === 230 ? c.dot2 : c.dot;
    for (let y = v * h; y < H + edge; y += h) for (let x = u * w; x < W + edge; x += w) {
      g.fillStyle = stops(g.createRadialGradient(x, y, 0, x, y, edge), [[0, hex, a], [core / edge, hex, a], [1, hex, 0]]);
      g.fillRect(x - edge, y - edge, 2 * edge, 2 * edge);
    }
  }
  g.fillStyle = c.c1;
  for (let i = 0; 2 + 42 * i < W + 30; i++) { g.beginPath(); g.arc(2 + 42 * i, H, i % 2 ? 19.25 : 28.25, 0, TAU); g.fill(); }
}

/** A honey star round 0,0, `s` px wide. */
function drawStar(g: G, color: string, s: number) {
  g.scale(s / 24, s / 24); g.translate(-12, -12);
  g.fillStyle = g.strokeStyle = color; g.lineWidth = 2.4; g.lineJoin = "round";
  const path = new Path2D(STAR);
  g.fill(path); g.stroke(path);
}
/** One twinkle there or back (ms). */
const TWINKLE = 2600;

function first(v: View): First {
  const { W, H } = v, c = colours(v.tint, v.scheme);
  return {
    bg: c.bg,
    scene: (g) => drawSky(g, v, c),
    moves: STARS.map(([left, top, s, d]) => {
      const cx = (left / 100) * W + s / 2, cy = (top / 100) * H + s / 2, box = [cx - s * 0.65, cy - s * 0.65, s * 1.3, s * 1.3] as const, ms = 50;
      return {
        x: box[0], y: box[1], w: box[2], h: box[3], ms, n: (2 * TWINKLE) / ms, from: 0,
        draw(g, t) {
          const k = (((t ?? FROM) + d * 1000) / TWINKLE) % 2, p = k < 1 ? k : 2 - k, e = p * p * (3 - 2 * p);
          sheet(g, ...box, (q) => { q.translate(cx, cy); q.scale(0.82 + 0.18 * e, 0.82 + 0.18 * e); q.rotate(((14 * e - 8) * Math.PI) / 180); drawStar(q, c.honey, s); }, { alpha: 0.35 + 0.65 * e });
        },
      };
    }),
    ring: { r: 21, w: 2.6, color: c.honey },
    name: { font: ["700", 34, RUBIK], ink: c.ink, y: -60 },
    tip: { font: ["400", 17.6, RUBIK], ink: fade(c.ink, 0.92), y: 52, lead: 30, space: 0.005 },
    icon: { size: 23, ink: fade(c.honey, 0.95), at: "ring" },
    key: {
      font: ["600", 13.4, RUBIK], ink: c.bg, h: 21, pad: 8,
      plate(g, x, y, w, h) { plate(g, x, y + 2, w, h, h / 2, "rgba(0, 0, 0, .25)"); plate(g, x, y, w, h, h / 2, c.ink); },
    },
    // a dotted line with a honey star in its middle
    around(g, last) {
      g.translate(0, last + 38);
      g.fillStyle = fade(c.ink, 0.5);
      for (let x = 13.5; x < 64; x += 7) for (const side of [-1, 1]) { g.beginPath(); g.arc(side * x, 0, 1.35, 0, TAU); g.fill(); }
      drawStar(g, c.honey, 12);
    },
  };
}

type Key = [ms: number, frame: Keyframe];
/** One element's part, as keyframes at absolute times on the shared timeline; the last one holds to the end. */
const track = (target: Element, keys: Key[]) => {
  const frames: Keyframe[] = keys.map(([ms, f]) => ({ ...f, offset: ms / T }));
  const last = keys[keys.length - 1];
  if (last && last[0] < T) frames.push({ ...last[1], easing: "linear", offset: 1 });
  return target.animate(frames, { duration: T, fill: "both" });
};

export const intro: Intro = {
  bg: BG,
  ink: INK,
  length: T,
  from: FROM,
  first,

  build({ stage, scheme, tint }) {
    stage.dataset.scheme = scheme;
    if (tint) paint(stage, colours(tint, scheme));
    const sky = add(stage, "pp-sky");
    add(sky, "pp-cloud");
    for (const [x, y, s] of STARS) {
      const star = add(sky, "pp-star");
      star.style.setProperty("--x", `${x}%`);
      star.style.setProperty("--y", `${y}%`);
      star.style.setProperty("--s", `${s}px`);
    }
  },

  async play({ stage, app, tint }) {
    const bg = tint?.bg ?? BG;
    const all: Animation[] = [];
    const sky = stage.querySelector<HTMLElement>(".pp-sky");

    // the stars go on twinkling, each on its own time
    stage.querySelectorAll(".pp-star").forEach((el, i) => el.animate(
      [{ opacity: 0.35, transform: "scale(.82) rotate(-8deg)", easing: "ease-in-out" }, { opacity: 1, transform: "scale(1) rotate(6deg)" }],
      { duration: TWINKLE, delay: -STARS[i]![3] * 1000, direction: "alternate", iterations: Infinity }));

    // from here the sky sheet is all that covers the app
    all.push(track(stage, [
      [0, { backgroundColor: bg, easing: "step-end" }],
      [1, { backgroundColor: `rgb(${rgbOf(bg).join(" ")} / 0)` }],
    ]));

    // the sky rises off the top, the cloud on its edge passing over the app
    if (sky) all.push(track(sky, [
      [0, { transform: "translateY(0)" }],
      [RISE, { transform: "translateY(0)", easing: "cubic-bezier(.6,0,.25,1)" }],
      [GONE, { transform: `translateY(calc(-100% - ${CLOUD}px))` }],
    ]));

    // the app comes up a little into place as the cloud clears it
    all.push(track(app, [
      [0, { transform: "translateY(18px)" }],
      [RISE + 200, { transform: "translateY(18px)", easing: "cubic-bezier(.2,.8,.3,1)" }],
      [T - 60, { transform: "none" }],
    ]));

    await Promise.all(all.map((a) => a.finished.catch(() => {})));
  },
};
