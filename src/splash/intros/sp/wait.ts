// What both of Silver Palace's openings stand on before they play: the loading picture, and what lives in it meanwhile. A warm light runs
// round the circle of moons and lights each of them as it passes; the black sun's spiral turns, its rim shimmers, its glow breathes, and a
// few of the lights round it twinkle. Owner: SHELL area.
import { fade, plate, seeded, TAU, type G, type Steps } from "../../draw";
import { rgbOf } from "../../tint";
import type { First, Layer, View } from "../../types";
import { clamp01, curl, MOST, near, palette, pick, smooth, span, Strokes, thin, type P } from "./brush";
import { alive } from "./alive";
import { disc, moons, paintMoon, roomOf } from "./night";

const SERIF = `"Source Serif 4", Georgia, "Segoe UI", serif`;
const SANS = `"Source Sans 3", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;
/** Seconds for one turn of the light. */
const TURN = 2.1;

/** One colour round (x, y), as strong as `a` says so far from there, `far` at most. A canvas gradient's noise would make the kept picture heavy. */
function haze(g: G, x: number, y: number, far: number, color: string, a: (d: number) => number) {
  const k = g.getTransform().a, n = Math.ceil(2 * far * k), c = document.createElement("canvas"), rgb = rgbOf(color);
  c.width = c.height = n;
  const p = c.getContext("2d")!, all = p.createImageData(n, n), px = new Uint32Array(all.data.buffer), ink = rgb[2] << 16 | rgb[1] << 8 | rgb[0];
  // how strong it is at each quarter of a pixel
  const by = Uint32Array.from({ length: 2 * n + 1 }, (_, i) => (i < 4 * far * k ? Math.round(255 * clamp01(a(i / 4 / k))) << 24 : 0));
  for (let i = 0, at = 0; i < n; i++) for (let j = 0, v = (i + .5 - n / 2) ** 2; j < n; j++, at++) {
    const u = j + .5 - n / 2, s = by[Math.round(4 * Math.sqrt(u * u + v))];
    if (s) px[at] = s | ink;
  }
  p.putImageData(all, 0, 0);
  g.drawImage(c, x - n / 2 / k, y - n / 2 / k, n / k, n / k);
}
/** 1 at 0 and ever less from there, `s` where it's down to .6. */
const bell = (d: number, s: number) => Math.exp(-d * d / (2 * s * s));

/** The first screen over the picture that `scene` paints. `sun`: what of it lies on the sun and round it, 0,0 its middle. */
export function wait(v: View, scene: First["scene"], sun: (g: G) => void): First {
  const { W, H, u, tint, seed } = v, c = palette(tint), room = roomOf(W, H), k = devicePixelRatio || 1, whole = (n: number) => Math.round(n * k) / k;
  const R = whole(room.R), e = R / 208, cx = whole(W / 2), cy = whole(H / 2), round = R + 15 * e, light = tint?.light, still = document.documentElement.dataset.motion === "reduced";
  // the light's own colours: its middle, round that, and its glow. On a light ground it's gold leaf
  const [hot, warm, deep] = light ? [c.gold[2]!, c.gold[2]!, c.gold[1]!] : [c.rim[0]!, c.gold[1]!, c.gold[2]!];
  // never smaller than it can be seen in a small window
  const f = Math.max(e, .9), { circle, lights } = moons(room, c, 1, seed), r = seeded(seed ^ 0x58);

  /** What the light shows on its way: a band of brushed gold on the moons' circle, and every moon alight. */
  function* lit(g: G): Steps {
    const wide = 25 * f, s = new Strokes(), gold = thin([warm, warm, hot, deep], .7);
    haze(g, 0, 0, R + wide, deep, (far) => { const d = Math.abs(far - R); return d < wide ? (.4 * bell(d, 11 * f) + .4 * bell(d, 4 * f)) * smooth(1 - d / wide) : 0; });
    yield;
    for (let i = 0; i < 64; i++) {
      const a = r() * TAU, long = .25 + .7 * r(), off = 5.4 * near(r) * f, sway = 1.6 * near(r) * f;
      s.hair(pick(gold, r), (.7 + .9 * r()) * f, Array.from({ length: 13 }, (_, i) => { const p = i / 12, at = a + long * p, d = R + off + sway * Math.sin(p * Math.PI); return [Math.cos(at) * d, Math.sin(at) * d] as P; }));
    }
    s.lay(g);
    yield;
    g.strokeStyle = fade(hot, .95); g.lineWidth = 3.2 * f; g.beginPath(); g.arc(0, 0, R, 0, TAU); g.stroke();
    for (const m of circle) {
      const x = Math.cos(m.a) * R, y = Math.sin(m.a) * R, big = m.half ?? m.size, far = 1.5 * big + 9 * f, grown = 1 + Math.min(.35, 1.2 * f / big);
      haze(g, x, y, far, warm, (d) => .55 * (1 - smooth(d / far)));
      g.save(); g.translate(x, y); g.scale(grown, grown); paintMoon(g, { ...m, ink: hot }); g.restore();
    }
  }

  const life = alive(room, c, Math.min(k, Math.sqrt(MOST / (W * H))), seed, [cx, cy], hot, warm, c.gold[light ? 1 : 3]!, sun);
  const layers: Layer[] = [...life.layers], box = (x: number, y: number, far: number) => ({ x: x - far, y: y - far, w: 2 * far, h: 2 * far });
  // the sun's glow
  const glow = 92 * e;
  layers.push({ ...box(cx, cy, glow), breath: 4.2, draw(g) { haze(g, cx, cy, glow, c.rim[1]!, (d) => .5 * smooth(span(d / e, 33, 42)) * (1 - span(d / e, 40, 92)) ** 1.8); } });
  // its rim: strokes that run round in it, the lighter ones faster
  for (const [n, seconds, ink] of [[34, 11, thin([c.arch[3]!, c.arch[4]!], .5)], [46, 6.5, thin([c.rim[0]!, c.arch[1]!], .9)]] as const) {
    layers.push({ ...box(cx, cy, 55 * e), turn: seconds, draw(g) {
      const s = new Strokes();
      for (let i = 0; i < n; i++) { const a = r() * TAU, long = .3 + 1.1 * r(), d = (35.5 + 15 * r()) * e; s.hair(pick(ink, r), (.7 + r()) * e, Array.from({ length: 9 }, (_, i) => { const at = a + long * i / 8; return [cx + Math.cos(at) * d, cy + Math.sin(at) * d] as P; })); }
      s.lay(g);
    } });
  }
  // its black, whose spiral turns, and on it again the ends of the line of light
  layers.push({ ...box(cx, cy, 36 * e), turn: 13, draw(g) {
    g.translate(cx, cy); disc(g, 33.4 * e, c, r, .2);
    const s = new Strokes();
    for (let i = 0; i < 7; i++) s.hair(fade(c.swirl, .34), (.7 + .5 * r()) * e, curl(0, 0, (29 - 2 * r()) * e, 1.1 + .3 * r(), i / 7 * TAU + .5 * r(), true).slice(3));
    s.lay(g);
  } });
  layers.push({ x: cx - 35 * e, y: cy - 2 * e, w: 70 * e, h: 4 * e, draw(g) {
    g.fillStyle = c.rim[0]!;
    for (const k of [-1, 1]) { g.beginPath(); g.moveTo(cx + k * 34 * e, cy - 1.3 * e); g.lineTo(cx + k * 26 * e, cy); g.lineTo(cx + k * 34 * e, cy + 1.3 * e); g.fill(); }
  } });
  // some of the larger lights twinkle, each in its own time
  const large = lights.filter((l) => l.size > 1.9 * e && Math.hypot(l.x, l.y) > 76 * e);
  for (let i = 0; i < 7 && large.length; i++) {
    const { x, y, size } = large.splice(Math.floor(r() * large.length), 1)[0]!, far = 5 * size;
    layers.push({ ...box(cx + x, cy + y, far), breath: 2.4 + 2.8 * r(), draw(g) {
      g.translate(cx + x, cy + y);
      haze(g, 0, 0, far, hot, (d) => clamp01(1.1 * size - d + .5) + .5 * bell(d / far, .24) * (1 - smooth(span(d / far, .7, 1))));
      // with four fine rays
      g.fillStyle = fade(hot, .75); g.beginPath();
      for (let i = 0; i < 4; i++) { g.lineTo(0, -.8 * far); g.quadraticCurveTo(.02 * far, -.02 * far, .8 * far, 0); g.rotate(TAU / 4); }
      g.fill();
    } });
  }
  // the light itself
  const far = 34 * f;
  layers.push({ ...box(cx, cy - R, far), mid: [cx, cy], turn: TURN, draw(g) {
    haze(g, cx, cy - R, far, deep, (d) => .85 * bell(d, 11 * f) * (1 - smooth(d / far)));
    haze(g, cx, cy - R, far, hot, (d) => clamp01(5.6 * f - d + .5) + .7 * bell(d - 5 * f, 3 * f));
  } });

  return {
    bg: c.bg, scene, layers, cloths: life.cloths, streams: life.streams,
    // (with animations off nothing runs, so a plain ring breathes)
    ring: still ? { r: R / u, w: 2.2, color: c.rim[1]! } : { r: 0, w: 0, color: c.rim[1]!, turn: TURN, lit: { reach: R + 27 * f, tail: .58, draw: lit } },
    name: { font: ["600", 35, SERIF], ink: c.ink, y: -round / u - 36, space: .012 },
    tip: { font: ["500", 16.8, SANS], ink: fade(c.ink, .92), y: round / u + 40, lead: 28 },
    icon: { size: 17, ink: c.gold[1]!, at: "tip" },
    key: {
      font: ["700", 12, SERIF], ink: tint ? tint.bg : "#1a1712", h: 20, pad: 6.5,
      plate(g, x, y, w, h) { plate(g, x, y, w, h, 3, tint ? tint.ink : "#efe9d6"); },
    },
    // the way of the light, all round
    around(g) { if (!still) { g.strokeStyle = fade(c.rim[1]!, .2); g.lineWidth = 1.4; g.beginPath(); g.arc(0, 0, R / u, 0, TAU); g.stroke(); } },
  };
}
