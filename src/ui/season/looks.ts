// How each theme draws the seasons. The scenes ask for a flake, a bat or a lantern and get it the theme's way: soft
// glass in Default, die-cut stickers in New Eridu, gold-edged ornaments in Teyvat, starlight in Astral Express,
// hairlines in Solaris, survey marks in Talos-II, cut paper in Starsea, marks on a ship's screen in Hyperion,
// lit dots in Dot Matrix, pen strokes in Claude Desktop. A look also says how things move and has one habit of its own
// (`sign`, drift.ts). Owner: SETTINGS/AI area.
import { bake, fade, glow, TAU, type Ctx, type Sprite } from "./kit";
import type { Tones } from "./tones";

export type Shape = "heart" | "petal" | "plum" | "bat" | "pumpkin" | "letter" | "lantern" | "sky" | "bulb" | "spider" | "fleck";
/** body, trim, dark parts, lit parts */
export type Paint = { a: string; b?: string; c?: string; d?: string };
interface Part { role: keyof Paint; path: (g: Ctx) => void; line?: number }

export interface Look {
  /** How much is in the air, sways and turns, against Default. */
  crowd: number; sway: number; spin: number;
  /** Things hang from their sway like paper. */
  swing?: boolean;
  /** Things ride a slow wave that crosses the window, this many px high. */
  wave?: number;
  /** Turns in held poses, this many a second, like frames of a drawn cartoon. */
  poses?: number;
  /** Everything sits on a lattice this many px apart, as lit dots. */
  snap?: number;
  /** Garlands hang their pieces this many times farther apart. */
  loose?: number;
  sign?: "trail" | "ripple" | "track" | "glint";
  flake(r: number, c: Tones): Sprite;
  shape(s: Shape, size: number, p: Paint, c: Tones, f?: number): Sprite;
}

// ── the shapes, one unit from the middle to the edge ──

const poly = (...pts: number[]) => (g: Ctx) => { g.moveTo(pts[0]!, pts[1]!); for (let i = 2; i < pts.length; i += 2) g.lineTo(pts[i]!, pts[i + 1]!); g.closePath(); };
const oval = (x: number, y: number, rx: number, ry: number) => (g: Ctx) => { g.moveTo(x + rx, y); g.ellipse(x, y, rx, ry, 0, 0, TAU); };
const box = (x: number, y: number, w: number, h: number, r = 0) => (g: Ctx) => { g.roundRect(x, y, w, h, r); };
const heartAt = (x: number, y: number, s: number) => (g: Ctx) => {
  const p = (a: number, b: number) => [x + a * s, y + b * s] as const;
  g.moveTo(...p(0, .92));
  g.bezierCurveTo(...p(-1.35, .05), ...p(-1.05, -.85), ...p(-.5, -.85)); g.bezierCurveTo(...p(-.2, -.85), ...p(0, -.62), ...p(0, -.42));
  g.bezierCurveTo(...p(0, -.62), ...p(.2, -.85), ...p(.5, -.85)); g.bezierCurveTo(...p(1.05, -.85), ...p(1.35, .05), ...p(0, .92));
};

const SHAPES: Record<Shape, (f: number) => Part[]> = {
  heart: () => [{ role: "a", path: heartAt(0, 0, 1) }],
  // a rose petal, wider than it is long, with a turned edge
  petal: () => [
    { role: "a", path: (g) => { g.moveTo(0, .95); g.bezierCurveTo(-.95, .7, -1.05, -.45, -.5, -.82); g.bezierCurveTo(-.2, -1, .3, -.72, .62, -.8); g.bezierCurveTo(1.05, -.4, .9, .65, 0, .95); } },
    { role: "b", line: .09, path: (g) => { g.moveTo(0, .8); g.quadraticCurveTo(-.1, .1, .12, -.5); } },
  ],
  // a plum blossom's petal: round, with a notch
  plum: () => [{ role: "a", path: (g) => { g.moveTo(0, .95); g.bezierCurveTo(-.9, .45, -.95, -.75, -.28, -.92); g.quadraticCurveTo(-.06, -.9, 0, -.66); g.quadraticCurveTo(.06, -.9, .28, -.92); g.bezierCurveTo(.95, -.75, .9, .45, 0, .95); } }],
  // f: 1 wings up, -1 wings down
  bat: (f) => {
    const half = (m: number) => (g: Ctx) => {
      g.moveTo(0, -.12); g.lineTo(.05 * m, -.36); g.lineTo(.15 * m, -.18);
      g.quadraticCurveTo(.42 * m, -.2 - .34 * f, 1.12 * m, -.06 - .62 * f);
      g.quadraticCurveTo(.92 * m, .1 - .3 * f, .84 * m, .34 - .3 * f);
      g.quadraticCurveTo(.68 * m, .1 - .2 * f, .5 * m, .36 - .1 * f);
      g.quadraticCurveTo(.34 * m, .12, .15 * m, .34); g.lineTo(0, .5); g.closePath();
    };
    return [{ role: "a", path: (g) => { half(1)(g); half(-1)(g); } }];
  },
  pumpkin: () => [
    { role: "b", path: (g) => { g.moveTo(-.12, -.5); g.quadraticCurveTo(-.1, -.86, .16, -1); g.lineTo(.3, -.86); g.quadraticCurveTo(.12, -.76, .14, -.5); g.closePath(); } },
    { role: "a", path: (g) => { oval(-.5, .14, .5, .62)(g); oval(.5, .14, .5, .62)(g); oval(0, .14, .52, .7)(g); } },
    { role: "d", path: (g) => { poly(-.56, .1, -.2, .1, -.36, -.2)(g); poly(.56, .1, .2, .1, .36, -.2)(g);
      poly(-.62, .3, -.36, .36, -.24, .28, -.1, .4, .06, .3, .2, .4, .34, .28, .62, .3, .36, .62, .18, .54, .02, .66, -.16, .54, -.34, .62)(g); } },
  ],
  letter: () => [
    { role: "a", path: box(-1, -.66, 2, 1.32, .12) },
    { role: "b", line: .1, path: (g) => { g.moveTo(-.94, -.56); g.lineTo(0, .16); g.lineTo(.94, -.56); } },
    { role: "d", path: heartAt(0, .12, .32) },
  ],
  lantern: () => [
    { role: "b", line: .09, path: (g) => { g.moveTo(0, -1.05); g.lineTo(0, -.7); g.moveTo(0, .72); g.lineTo(0, 1.02); } },
    { role: "b", path: poly(-.1, 1, .1, 1, .17, 1.55, -.17, 1.55) },
    { role: "a", path: oval(0, 0, .98, .64) },
    { role: "c", line: .07, path: (g) => { oval(0, 0, .62, .62)(g); oval(0, 0, .22, .62)(g); } },
    { role: "b", path: (g) => { box(-.42, -.74, .84, .19, .05)(g); box(-.42, .55, .84, .19, .05)(g); } },
  ],
  // a paper lantern that flies: open at the bottom, where the flame is
  sky: () => [
    { role: "a", path: (g) => { g.moveTo(-.5, .9); g.bezierCurveTo(-.62, .3, -.86, -.1, -.74, -.56); g.quadraticCurveTo(-.6, -.98, 0, -.98); g.quadraticCurveTo(.6, -.98, .74, -.56); g.bezierCurveTo(.86, -.1, .62, .3, .5, .9); g.closePath(); } },
    { role: "d", path: oval(0, .72, .3, .17) },
  ],
  bulb: () => [
    { role: "b", path: box(-.26, -1, .52, .44, .08) },
    { role: "a", path: (g) => { g.moveTo(-.3, -.56); g.bezierCurveTo(-1.02, .1, -.6, 1, 0, 1); g.bezierCurveTo(.6, 1, 1.02, .1, .3, -.56); g.closePath(); } },
  ],
  spider: () => [
    { role: "a", line: .1, path: (g) => { for (const m of [1, -1]) for (const [y, kx, ky, ex, ey] of [[-.12, .6, -.62, .74, -.98], [0, .78, -.28, 1.05, .1], [.12, .74, .02, .98, .56], [.22, .5, .3, .62, .95]] as const) {
      g.moveTo(0, y); g.quadraticCurveTo(kx * m, ky, ex * m, ey); } } },
    { role: "a", path: (g) => { oval(0, .2, .36, .42)(g); oval(0, -.26, .22, .2)(g); } },
    { role: "d", path: (g) => { oval(-.09, -.3, .055, .055)(g); oval(.09, -.3, .055, .055)(g); } },
  ],
  fleck: () => [{ role: "a", path: box(-.5, -.85, 1, 1.7, .12) }],
};
const REACH: Partial<Record<Shape, number>> = { lantern: 1.6, bat: 1.2 };

type Finish = (g: Ctx, parts: Part[], s: number, p: Paint, c: Tones) => void;
const trace = (g: Ctx, part: Part, s: number) => { g.save(); g.scale(s, s); g.beginPath(); part.path(g); g.restore(); };
/** Fills or strokes a part in its colour. */
const paint = (g: Ctx, part: Part, s: number, p: Paint, colour = p[part.role] ?? p.a) => {
  trace(g, part, s);
  if (part.line) { g.lineWidth = Math.max(.7, part.line * s); g.strokeStyle = colour; g.stroke(); } else { g.fillStyle = colour; g.fill(); }
};
const drawn = (pad: number, finish: Finish): Look["shape"] => (name, size, p, c, f = 0) =>
  bake(size * (REACH[name] ?? 1.1) + pad, (g) => finish(g, SHAPES[name](f), size, p, c));

/** Six arms with `twigs` pairs of side twigs each. */
function arms(g: Ctx, r: number, twigs: number, n = 6) {
  g.beginPath();
  for (let i = 0; i < n; i++) {
    const a = i / n * TAU - Math.PI / 2, x = Math.cos(a), y = Math.sin(a);
    g.moveTo(0, 0); g.lineTo(x * r, y * r);
    for (let k = 1; k <= twigs; k++) {
      const at = r * (.35 + .5 * k / (twigs + 1)), len = r * (.36 - .06 * k);
      for (const m of [1, -1]) { g.moveTo(x * at, y * at); g.lineTo(x * at + Math.cos(a + m * .9) * len, y * at + Math.sin(a + m * .9) * len); }
    }
  }
}
/** A star with four long, hollow-sided points. */
function spark(g: Ctx, r: number, waist = .16) {
  g.beginPath(); g.moveTo(0, -r);
  for (let i = 0; i < 4; i++) { const a = i * TAU / 4, b = a - TAU / 8, e = a; g.quadraticCurveTo(Math.cos(b) * r * waist, Math.sin(b) * r * waist, Math.cos(e) * r, Math.sin(e) * r); }
  g.closePath();
}
const disc = (r: number, colour: string) => bake(r + 1, (g) => { g.beginPath(); g.arc(0, 0, r, 0, TAU); g.fillStyle = colour; g.fill(); });

// ── Dot Matrix: pictures as rows of dots (a, b, c, d are the paints; a space is unlit) ──

const PITCH = 3.5;
const DOTS: Record<Shape, string[][]> = {
  heart: [["aa aa", "aaaaa", " aaa ", "  a  "]],
  petal: [["aa", " a"]],
  plum: [["aa"]],
  bat: [["a       a", "aa a a aa", "aaaaaaaaa", "   aaa   ", "    a    "], ["   a a   ", "  aaaaa  ", " aaaaaaa ", "aa  a  aa", "a       a"]],
  pumpkin: [["   b   ", " aaaaa ", "a d d a", "aaaaaaa", "a ddd a", " aaaaa "]],
  letter: [["aaaaaaa", "ab   ba", "a b b a", "a  d  a", "aaaaaaa"]],
  lantern: [["  b  ", " aaa ", "aaaaa", " aaa ", "  b  ", "  b  "]],
  sky: [[" aa ", "aaaa", "aaaa", " dd "]],
  bulb: [["a"]],
  spider: [["a a a", " aaa ", "aaaaa", " aaa ", "a   a"]],
  fleck: [["a"]],
};
const FLAKES = [["a"], [" a ", "a a", " a "], ["  a  ", " a a ", "a a a", " a a ", "  a  "]];
function dots(rows: string[], p: Paint): Sprite {
  const w = Math.max(...rows.map((r) => r.length)), n = Math.max(w, rows.length), r = (n + (n % 2 ? 0 : 1)) * PITCH / 2;
  // the middle dot sits in the middle of the picture, so every picture falls on the same lattice
  const x0 = -Math.floor(w / 2) * PITCH, y0 = -Math.floor(rows.length / 2) * PITCH;
  return bake(r + PITCH, (g) => rows.forEach((row, j) => [...row].forEach((ch, i) => {
    if (ch === " ") return;
    g.beginPath(); g.arc(x0 + i * PITCH, y0 + j * PITCH, 1.25, 0, TAU); g.fillStyle = p[ch as keyof Paint] ?? p.a; g.fill();
  })));
}

// ── the looks ──

const marked = drawn(3, (g, parts, s, p, c) => { g.lineJoin = "miter"; for (const q of parts) {
  paint(g, q, s, p);
  if (q.role === "a" && !q.line) { trace(g, q, s); g.lineWidth = 1; g.strokeStyle = c.line; g.stroke(); }
} });

const LOOKS: Record<string, Look> = {
  // soft glass: round flakes in and out of focus, shapes with a light from above and no edges
  default: {
    crowd: 1, sway: 1, spin: 1,
    flake: (r, c) => r > 4.6 ? glow(r * 1.5, c.snow, .1) : r > 2.6
      ? bake(r + 1, (g) => { g.strokeStyle = c.snow; g.lineWidth = Math.max(.85, r * .2); arms(g, r, 2); g.stroke(); })
      : glow(r * 1.35, c.snow, .35),
    shape: drawn(3, (g, parts, s, p) => { for (const q of parts) {
      if (q.role === "d") { g.shadowColor = p.d ?? p.a; g.shadowBlur = s * .8; }
      paint(g, q, s, p); g.shadowBlur = 0;
      if (q.role === "a" && !q.line) { const f = g.createLinearGradient(0, -s, 0, s); f.addColorStop(0, "rgb(255 255 255 / .3)"); f.addColorStop(.5, "rgb(255 255 255 / 0)"); f.addColorStop(1, "rgb(0 0 0 / .16)"); trace(g, q, s); g.fillStyle = f; g.fill(); }
    } }),
  },
  // die-cut stickers: a white rim, a black outline, flat colour, held poses
  zzz: {
    crowd: .72, sway: .8, spin: 1, poses: 3, loose: 1.55,
    flake: (r, c) => r < 2.2 ? bake(r + 1.6, (g) => { g.rotate(.785); g.fillStyle = c.snowEdge; g.fillRect(-r - .8, -r - .8, r * 2 + 1.6, r * 2 + 1.6); g.fillStyle = c.snow; g.fillRect(-r * .8, -r * .8, r * 1.6, r * 1.6); })
      : bake(r * 1.15 + 3, (g) => { g.lineCap = "butt"; for (const [w, l, col] of [[r * .42 + 3.2, r * 1.15 + 1.6, c.snowEdge], [r * .42, r * 1.15, c.snow]] as const) { g.lineWidth = w; g.strokeStyle = col; arms(g, l, 0); g.stroke(); } }),
    shape: drawn(4.5, (g, parts, s, p, c) => {
      for (const [grow, col] of [[6, "#ffffff"], [3, c.line]] as const) for (const q of parts) { trace(g, q, s); g.lineWidth = grow + (q.line ?? 0) * s; g.strokeStyle = col; g.stroke(); }
      for (const q of parts) { paint(g, q, s, p); if (!q.line && q.role !== "d" && s > 4) { trace(g, q, s); g.lineWidth = 1.1; g.strokeStyle = c.line; g.stroke(); } }
    }),
  },
  // jewellery: fine crystals and gold edges that catch the light
  gi: {
    crowd: .85, sway: 1.1, spin: 1, sign: "glint",
    flake: (r, c) => r < 2 ? bake(r * 1.7, (g) => { spark(g, r * 1.6, .3); g.fillStyle = c.snow; g.fill(); })
      : bake(r * 1.25 + 1, (g) => { const k = r * 1.2; g.strokeStyle = c.snowEdge; g.lineWidth = Math.max(1.1, k * .2); arms(g, k, 2); g.stroke(); g.strokeStyle = c.snow; g.lineWidth = Math.max(.6, k * .1); arms(g, k, 2); g.stroke();
        g.rotate(TAU / 8); spark(g, k * .34, .5); g.fillStyle = c.line; g.fill(); }),
    shape: drawn(2, (g, parts, s, p, c) => { for (const q of parts) {
      paint(g, q, s, p);
      if (q.role !== "a" || q.line) continue;
      const f = g.createRadialGradient(-s * .3, -s * .4, 0, 0, 0, s * 1.2); f.addColorStop(0, "rgb(255 255 255 / .42)"); f.addColorStop(.6, "rgb(255 255 255 / 0)");
      trace(g, q, s); g.fillStyle = f; g.fill(); g.lineWidth = .9; g.strokeStyle = c.line; g.stroke();
    } }),
  },
  // starlight: everything is a star or edged with light, and leaves a short trail
  hsr: {
    crowd: .95, sway: .7, spin: .5, sign: "trail",
    flake: (r, c) => r < 1.5 ? glow(r * 1.5, c.snow, .3) : bake(r * 1.9, (g) => { const k = r * 1.8, f = g.createRadialGradient(0, 0, 0, 0, 0, k * .62); f.addColorStop(0, fade(c.snowEdge, .55)); f.addColorStop(1, fade(c.snowEdge, 0)); g.fillStyle = f; g.fillRect(-k, -k, k * 2, k * 2); spark(g, k); g.fillStyle = c.snow; g.fill(); }),
    shape: drawn(4, (g, parts, s, p, c) => { for (const q of parts) {
      if (q.line || q.role !== "a") { paint(g, q, s, p); continue; }
      g.globalAlpha = c.light ? .75 : .5; paint(g, q, s, p); g.globalAlpha = 1;
      trace(g, q, s); g.shadowColor = p.a; g.shadowBlur = 4; g.lineWidth = 1; g.strokeStyle = c.line; g.stroke(); g.shadowBlur = 0;
    } }),
  },
  // hairlines on a sound wave: thin, sharp, and a ring spreads where something lands
  ww: {
    crowd: .9, sway: .5, spin: .35, wave: 10, sign: "ripple",
    flake: (r, c) => r < 2 ? bake(r * 2, (g) => { g.beginPath(); g.moveTo(0, -r * 1.7); g.lineTo(r * .55, 0); g.lineTo(0, r * 1.7); g.lineTo(-r * .55, 0); g.closePath(); g.fillStyle = c.snow; g.fill(); })
      : bake(r * 1.3 + 1, (g) => { g.strokeStyle = c.snow; g.lineWidth = .75; arms(g, r * 1.25, 1); g.stroke(); g.beginPath(); g.arc(0, 0, r * .42, 0, TAU); g.stroke(); }),
    shape: drawn(2, (g, parts, s, p) => { for (const q of parts) {
      if (q.role === "d") { paint(g, q, s, p); continue; }
      const col = p[q.role] ?? p.a;
      if (!q.line) { g.globalAlpha = .34; paint(g, q, s, p); g.globalAlpha = 1; }
      trace(g, q, s); g.lineWidth = .85; g.strokeStyle = col; g.stroke();
    } }),
  },
  // survey marks: crosses and hexagons that fall in straight lines while the scanner follows one
  ef: {
    crowd: .8, sway: 0, spin: 0, loose: 1.5, sign: "track",
    flake: (r, c) => bake(r * 1.25 + 1, (g) => {
      g.lineCap = "butt"; g.lineJoin = "miter"; g.strokeStyle = g.fillStyle = c.snow;
      if (r < 1.6) { g.fillRect(-r * .75, -r * .75, r * 1.5, r * 1.5); return; }
      g.lineWidth = 1;
      if (r < 3.4) { g.beginPath(); g.moveTo(-r, 0); g.lineTo(r, 0); g.moveTo(0, -r); g.lineTo(0, r); g.stroke(); return; }
      g.beginPath(); for (let i = 0; i < 6; i++) { const a = i / 6 * TAU - Math.PI / 2; g[i ? "lineTo" : "moveTo"](Math.cos(a) * r, Math.sin(a) * r); } g.closePath(); g.stroke();
      arms(g, r * .55, 0); g.stroke();
    }),
    // its bulbs are status lights: flat bars
    shape: (name, size, p, c, f) => name === "bulb" ? bake(6, (g) => { g.fillStyle = p.a; g.fillRect(-4.5, -2.5, 9, 3); }) : marked(name, size, p, c, f),
  },
  // cut paper: round, matte, a small shadow under each piece, swinging as it falls
  pp: {
    crowd: .7, sway: 1.9, spin: 1, swing: true,
    flake: (r, c) => bake(r * 1.35 + 3, (g) => {
      const k = r * 1.25; g.shadowColor = c.light ? "rgb(90 70 50 / .3)" : "rgb(4 6 24 / .45)"; g.shadowBlur = 2; g.shadowOffsetY = 1; g.fillStyle = c.snow; g.beginPath();
      if (r < 2) g.arc(0, 0, k * .85, 0, TAU);
      else { for (let i = 0; i < 6; i++) { const a = i / 6 * TAU; oval(Math.cos(a) * k * .62, Math.sin(a) * k * .62, k * .36, k * .36)(g); } oval(0, 0, k * .5, k * .5)(g); }
      g.fill(); g.shadowColor = "transparent";
      if (r >= 3) { g.fillStyle = c.snowEdge; g.beginPath(); g.arc(0, 0, k * .22, 0, TAU); g.fill(); }
    }),
    shape: drawn(4, (g, parts, s, p, c) => {
      g.shadowColor = c.light ? "rgb(90 70 50 / .32)" : "rgb(4 6 24 / .5)"; g.shadowBlur = 2.5; g.shadowOffsetY = 1.2;
      for (const q of parts) { if (q.role === "d" || q.role === "c") g.shadowColor = "transparent"; paint(g, q, s, p); }
      g.shadowColor = "transparent";
      const a = parts.find((q) => q.role === "a" && !q.line);
      if (a && s > 4) { trace(g, a, s * .8); g.setLineDash([2, 1.8]); g.lineWidth = .7; g.strokeStyle = "rgb(255 255 255 / .55)"; g.stroke(); g.setLineDash([]); }
    }),
  },
  // marks on a ship's screen: flat white glass with a bright rim, flakes are hexagons with a broken outline
  hi3: {
    crowd: .85, sway: .45, spin: .3, loose: 1.3, sign: "glint",
    flake: (r, c) => r < 1.8 ? bake(r * 1.2 + 1, (g) => { g.rotate(TAU / 8); g.fillStyle = c.snow; g.fillRect(-r * .8, -r * .8, r * 1.6, r * 1.6); })
      : bake(r * 1.4 + 2, (g) => {
        const hex = (k: number, from: number, to: number) => { g.beginPath(); for (let i = from; i <= to; i++) { const a = i / 6 * TAU - Math.PI / 2; g[i > from ? "lineTo" : "moveTo"](Math.cos(a) * k, Math.sin(a) * k); } };
        g.lineCap = "butt"; g.lineJoin = "miter"; g.lineWidth = 1; g.strokeStyle = c.snowEdge;
        hex(r * 1.3, 0, 2); g.stroke(); hex(r * 1.3, 3, 5); g.stroke();
        hex(r * .8, 0, 6); g.globalAlpha = .35; g.fillStyle = c.snow; g.fill(); g.globalAlpha = 1; g.strokeStyle = c.snow; g.stroke();
        if (r > 3.2) { arms(g, r * .55, 0); g.stroke(); }
      }),
    shape: drawn(4, (g, parts, s, p, c) => {
      for (const q of parts) {
        if (q.line || q.role !== "a") { paint(g, q, s, p); continue; }
        g.globalAlpha = .82; paint(g, q, s, p); g.globalAlpha = 1;
        trace(g, q, s); g.lineWidth = 1.2; g.strokeStyle = c.line; g.stroke();
        if (s > 5) { trace(g, q, s + 2.4); g.setLineDash([s * .9, s * .5]); g.lineWidth = .8; g.strokeStyle = c.snowEdge; g.stroke(); g.setLineDash([]); }
      }
    }),
  },
  // a dot-matrix screen: all of it lit dots on one lattice, moving a dot at a time
  dot: {
    crowd: .8, sway: .8, spin: 0, snap: PITCH, loose: 1.5,
    flake: (r, c) => dots(FLAKES[r < 3 ? 0 : r < 5.4 ? 1 : 2]!, { a: c.snow }),
    shape: (name, _size, p, _c, f = 0) => dots(DOTS[name][f < 0 ? DOTS[name].length - 1 : 0]!, p),
  },
  // a pen on paper: few, uneven, unhurried
  clay: {
    crowd: .5, sway: 1.2, spin: .6,
    flake: (r, c) => r < 2 ? disc(r * .85, c.snow) : bake(r * 1.2 + 1, (g) => {
      g.strokeStyle = c.snow; g.lineWidth = Math.max(1, r * .24); g.beginPath();
      for (let i = 0; i < 3; i++) { const a = i / 3 * Math.PI + .2, u = r * (1 + (i % 2) * .16), v = r * (1.12 - i * .1); g.moveTo(Math.cos(a) * u, Math.sin(a) * u); g.quadraticCurveTo(r * .1, -r * .08, -Math.cos(a) * v, -Math.sin(a) * v); }
      g.stroke();
    }),
    shape: drawn(2, (g, parts, s, p, c) => { for (const q of parts) {
      if (q.role === "a" && !q.line) { g.save(); g.translate(s * .07, s * .05); g.globalAlpha = .8; paint(g, q, s, p); g.restore(); trace(g, q, s); g.lineWidth = s < 6 ? .6 : 1.05; g.strokeStyle = c.line; g.stroke(); } else paint(g, q, s, p);
    } }),
  },
};

export const lookOf = (theme: string): Look => LOOKS[theme] ?? LOOKS.default!;
