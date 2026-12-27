// The gold curls that unroll from the wings: lines of a pointed brush that swell and thin, light near the sun and bronze far out,
// where they break up into drops. Owner: SHELL area.
import { seeded, TAU } from "../../draw";
import { mixHex } from "../../tint";
import { clamp01, Filling, near, on, paintSheet, span, type P, type Pal } from "./brush";
import type { Room } from "./night";

/** A curl: its stem, then the spiral at its end (middle, radius, which way it turns, how often) or none, when it starts and how long
 *  it takes, 0 to 1, and how wide it gets. In the game's pixels from the big sun's middle. Each one starts in the gold of a wing or on
 *  another curl. */
type Curl = [stem: P[], end: [x: number, y: number, r: number, way: 1 | -1, turns: number] | null, at: number, long: number, wide: number];
const CURLS: Curl[] = [
  // left: down from the neck and up into the first spiral, with a second under it and a tail that runs out
  [[[-62, 100], [-104, 138], [-150, 170], [-196, 178], [-222, 158], [-214, 128]], [-238, 100, 29, -1, 2.6], 0, .5, 5],
  [[[-140, 164], [-162, 184], [-176, 200]], [-206, 226, 36, -1, 3], .2, .42, 5],
  [[[-206, 262], [-262, 268], [-318, 280], [-350, 320], [-366, 362], [-424, 402]], null, .42, .5, 4.2],
  [[[-54, 110], [-90, 142], [-112, 184]], null, .06, .2, 1.8],
  // left, along the wing
  [[[-196, 44], [-246, 70], [-296, 84], [-342, 58], [-384, 26], [-440, 8]], null, .08, .5, 3.8],
  [[[-268, 78], [-312, 92], [-350, 96]], [-372, 114, 15, 1, 1.8], .3, .34, 2.8],
  // right
  [[[56, 104], [72, 116]], [104, 132, 20, 1, 2.3], .02, .34, 4],
  [[[78, 92], [126, 122], [168, 172], [214, 220], [250, 262], [256, 296], [246, 314]], [214, 314, 30, 1, 2.5], .06, .58, 5],
  [[[256, 292], [272, 326], [304, 352], [352, 378], [402, 356], [448, 366]], null, .46, .48, 3.8],
  [[[164, 168], [196, 184], [230, 172], [246, 138], [284, 106], [346, 92], [398, 104], [446, 84]], null, .2, .55, 4.4],
  [[[196, 184], [224, 184]], [212, 156, 24, -1, 2.6], .26, .36, 3.6],
  // little ones at the wings' tips
  [[[-376, -2], [-412, 2], [-440, -10]], [-446, -34, 16, 1, 1.9], .4, .36, 2.8],
  [[[362, 6], [398, 8], [430, -4]], [444, -26, 13, -1, 1.8], .44, .34, 2.6],
];

/** A piece of a line: when it's laid, which of the colours, from where to where, how wide. A dot has no length. */
type Piece = [at: number, tone: number, x: number, y: number, x1: number, y1: number, wide: number];
const TONES = 10;
function pieces([stem, end, start, long, wide]: Curl, r: () => number, out: Piece[]) {
  const line = [...stem];
  // the stem runs into the spiral where it touches it, going the spiral's way
  let a = 0;
  if (end) { const [x, y, d, turn] = end, [lx, ly] = line.at(-1)!; a = Math.atan2(ly - y, lx - x) + turn * Math.acos(Math.min(1, d / Math.hypot(lx - x, ly - y))); line.push([x + Math.cos(a) * d, y + Math.sin(a) * d]); }
  const n = 10 * line.length, pts: P[] = Array.from({ length: n + 1 }, (_, i) => on(line, i / n));
  if (end) { const [x, y, d, turn, turns] = end, m = Math.round(turns * 22); for (let i = 1; i <= m; i++) { const p = i / m, t = a + turn * p * turns * TAU, k = d * (1 - p) ** .85; pts.push([x + Math.cos(t) * k, y + Math.sin(t) * k * .96]); } }
  const sum = [0];
  for (let i = 1; i < pts.length; i++) sum.push(sum[i - 1]! + Math.hypot(pts[i]![0] - pts[i - 1]![0], pts[i]![1] - pts[i - 1]![1]));
  const all = sum.at(-1)!, f = r() * TAU, gap = r() * TAU;
  let i = 1;
  const at = (d: number): P => { while (i < sum.length - 1 && sum[i]! < d) i++; const [x0, y0] = pts[i - 1]!, [x1, y1] = pts[i]!, k = (d - sum[i - 1]!) / (sum[i]! - sum[i - 1]! || 1); return [x0 + (x1 - x0) * k, y0 + (y1 - y0) * k]; };
  let [x, y] = at(0);
  for (let d = 2.6; d < all; d += 2.6) {
    const p = d / all, [x1, y1] = at(d), far = clamp01((Math.hypot(x1, y1) - 120) / 330);
    // from a hair to full, a slow swell, and to a point
    const w = wide * Math.min(1, .2 + p * 5) * (.72 + .28 * Math.sin(d * .055 + f)) * (1 - p) ** (end ? .5 : .75) + .5;
    // a line without a spiral breaks up in its last third
    const whole = end || p < .62 || Math.sin(d * .3 + gap) > -1 + 2.6 * (p - .62) / .38;
    if (whole) {
      const tone = Math.min(TONES - 1, Math.floor((far * .85 + .1 * Math.sin(d * .11 + gap) + .08) * TONES)), t = start + long * p, nx = (y1 - y) / 2.6, ny = -(x1 - x) / 2.6;
      out.push([t, tone + TONES, x + .5, y + .7, x1 + .5, y1 + .7, w + .5], [t, tone, x, y, x1, y1, w]);
      // the light on its upper side, broken as a dry brush leaves it
      if (w > 1.7 && Math.sin(d * .19 + f * 2) + .5 * near(r) > -.35) out.push([t + .004, 2 * TONES + tone, x + nx * w * .2, y + ny * w * .2, x1 + nx * w * .2, y1 + ny * w * .2, w * .34]);
    } else if (r() < .62) out.push([start + long * p, Math.min(TONES - 1, 4 + Math.floor(5 * r())), x1 + 3 * near(r), y1 + 3 * near(r), NaN, 0, .9 + 1.5 * r()]);
    if (p > .3 && r() < .02 + (end ? 0 : .09 * p)) out.push([start + long * p + .02, Math.floor((far * .7 + .3 * r()) * (TONES - 1)), x1 + 13 * near(r), y1 + 13 * near(r), NaN, 0, 1 + 2.4 * r() ** 2]);
    x = x1; y = y1;
  }
}

/** The curls, unrolled as far as they are asked for. They count from the big sun's middle. */
export function curls({ S }: Room, c: Pal, q: number, seed: number): Filling {
  const r = seeded(seed ^ 0xa2), all: Piece[] = [], [cream, yellow, gold, amber] = c.gold as [string, string, string, string], bronze = mixHex(amber, c.sky[1], .28);
  // colour runs along the line: cream at the sun, gold, bronze far out, where the sky takes some of it
  const run = Array.from({ length: TONES }, (_, i) => { const p = i / (TONES - 1), k = p * 3, way = [mixHex(cream, yellow, .35), mixHex(yellow, gold, .5), mixHex(gold, amber, .5), bronze]; return mixHex(mixHex(way[Math.floor(k)]!, way[Math.min(3, Math.floor(k) + 1)]!, k % 1), c.sky[0], .3 * p); });
  const tones = [...run, ...run.map((t) => mixHex(t, mixHex(bronze, c.sky[1], .5), .62)), ...run.map((t) => mixHex(t, cream, .62))];
  for (const curl of CURLS) pieces(curl, r, all);
  all.sort((a, b) => a[0] - b[0]);
  let i = 0;
  const sheet = paintSheet(-490 * S, -60 * S, 980 * S, 490 * S, q, (g) => { g.scale(S, S); g.lineCap = "round"; });
  return new Filling(sheet, (g, from, to) => {
    if (!from) i = 0;
    const first = i;
    while (i < all.length && span(all[i]![0], 0, 1) <= to) i++;
    // shade, line and light, so none covers a piece of the line beside it
    for (const layer of [1, 0, 2]) for (let k = first; k < i; k++) {
      const [, tone, x, y, x1, y1, wide] = all[k]!;
      if (Math.floor(tone / TONES) !== layer) continue;
      if (Number.isNaN(x1)) { g.fillStyle = tones[tone]!; g.beginPath(); g.arc(x, y, wide, 0, TAU); g.fill(); } else { g.strokeStyle = tones[tone]!; g.lineWidth = wide; g.beginPath(); g.moveTo(x, y); g.lineTo(x1, y1); g.stroke(); }
    }
  });
}
