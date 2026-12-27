// How the loading picture lives while it stands (sp/wait.ts), as if it lay in slow water. The silver arms sway in waves that run along them
// to the sun, more the farther out, their paint crawls the same way, and light and small strokes run in with it. Curtains of light drift
// over the night, windows light up in the city and gold dust rises from it, the little whirl turns, the moons bob. Owner: SHELL area.
import { fade, seeded, TAU, type G } from "../../draw";
import { mixHex } from "../../tint";
import type { Bend, Cloth, Layer, Stream } from "../../types";
import { lay, on, smooth, span, Strokes, way, type P, type Pal, type Sheet } from "./brush";
import { ACROSS, BUNDLES, moons, night, paintMoon, SIDE, tendrils, tile, WHIRL, type Bundle, type Room, type Seen } from "./night";

/** The arms, and as the last of them the hairs that run into the little whirl and round it. */
const [wx, wy] = WHIRL, ARMS: Array<Pick<Bundle, "by" | "wide">> = [...BUNDLES, { by: [[wx - 84, wy - 29], [wx - 40, wy - 27], [wx - 4, wy - 27], [wx + 20, wy - 17], [wx + 26, wy + 4], [wx + 14, wy + 23], [wx - 8, wy + 26], [wx - 25, wy + 12]], wide: [4, 3, 3, 3, 3, 3, 3, 3] }];
/** Which arm each arm runs into, by its place in that list. */
const INTO = [-1, 0, 1, 0, -1, 0, 10, 6, 6, -1, -1, -1], ROUND = 11;
/** How far the arms' ends go to each side, in the game's pixels. */
const SWAY = 14;

/** A place on an arm: where, which way the arm goes there, how wide it is, how far it still is to the sun along it. */
interface Spot { at: P; turn: number; wide: number; left: number }
/** Every arm as a row of places from its outer end in. */
function arms(): Spot[][] {
  const all: Spot[][] = [];
  const walk = (i: number): Spot[] => {
    if (all[i]) return all[i];
    const { by, wide } = ARMS[i]!, n = 60, pts = Array.from({ length: n + 1 }, (_, j) => on(by, j / n)), into = INTO[i]!, end = pts[n]!;
    // it goes on in the one it runs into, from the place nearest to its end
    let left = into < 0 ? 0 : walk(into).reduce((best, s) => { const d = Math.hypot(s.at[0] - end[0], s.at[1] - end[1]); return d < best[0] ? [d, s.left] : best; }, [1e9, 0])[1]!;
    const out: Spot[] = [];
    for (let j = n; j >= 0; j--) {
      if (j < n) left += Math.hypot(pts[j]![0] - pts[j + 1]![0], pts[j]![1] - pts[j + 1]![1]);
      const w = j / n * (wide.length - 1), k = Math.min(wide.length - 2, Math.floor(w));
      out.unshift({ at: pts[j]!, turn: way(by, j / n), wide: wide[k]! + (wide[k + 1]! - wide[k]!) * (w - k), left });
    }
    return all[i] = out;
  };
  ARMS.forEach((_, i) => walk(i));
  return all;
}

/** Everything the living picture is made of. `sun` paints what lies on the sun and round it, `hot` and `warm` are the colours of light,
 *  `halo` that round a lit window. */
export function alive(room: Room, c: Pal, q: number, seed: number, [cx, cy]: P, hot: string, warm: string, halo: string, sun: (g: G) => void): { cloths: Cloth[]; streams: Stream[]; layers: Layer[] } {
  const { W, H, S, R } = room, r = seeded(seed ^ 0x59), rows = arms(), own = rows.map(() => ({ late: r() * TAU, long: 430 + 190 * r(), back: r() * TAU })), over = 60, seen: Seen = { tiles: [], stars: [] };
  let eddy: Sheet | undefined, side: Sheet | undefined;

  /** How the arms go at a point (from the sun, in the game's pixels): as the one that is there, and between two as both. `whirl`: those that
   *  run to the little whirl, or all the others. */
  const arm = (x: number, y: number, whirl = false): Bend => {
    const far = SWAY * smooth(span(Math.hypot(x, y), 70, 600)) * S, sway = [[0, 0, 0, 0], [0, 0, 0, 0]], crawl = [0, 0];
    let all = 0, at = 0, shineAt = 0, by = 0;
    rows.forEach((row, i) => {
      if ((i === ACROSS || i === ROUND) !== whirl) return;
      let best = 1e9, s = row[0]!;
      for (const spot of row) { const d = Math.hypot(spot.at[0] - x, spot.at[1] - y); if (d < best) { best = d; s = spot; } }
      const off = Math.max(0, best - s.wide), k = Math.exp(-((off / (whirl ? 9 : 34)) ** 2)) + 1e-5 * Math.exp(-off / 90), { late, long, back } = own[i]!, nx = -Math.sin(s.turn), ny = Math.cos(s.turn);
      // a long wave and a shorter one over it, both on their way in
      for (const [n, a, p] of [[0, 1, s.left / long * TAU + late], [1, .4, s.left / (long * .47) * TAU + back]] as const) { const o = sway[n]!, m = k * a * far; o[0]! += m * nx * Math.sin(p); o[1]! += m * ny * Math.sin(p); o[2]! += m * nx * Math.cos(p); o[3]! += m * ny * Math.cos(p); }
      crawl[0]! += k * Math.cos(s.turn); crawl[1]! += k * Math.sin(s.turn); at -= k * (s.left / 330 + late); shineAt -= k * (s.left / 360 + late / TAU);
      all += k; by = Math.max(by, k);
    });
    const n = 1 / all, fast = (whirl ? 32 : 50) * S / Math.max(.25, Math.hypot(...crawl) * n);
    return { sway: sway.map(([a, b, d, e]) => [a! * n, b! * n, d! * n, e! * n] as const), crawl: [crawl[0]! * n * fast, crawl[1]! * n * fast], crawlAt: at * n, shine: .75 * Math.min(1, by), shineAt: shineAt * n };
  };

  // the night: its paint drifts to and fro down to the city, and curtains of light go over it
  const column = Array.from({ length: 200 }, () => [r() ** 1.6, r()] as const), city = H - 236 * S, deep = (y: number) => 1 - smooth(span(y, city - 170 * S, city));
  const sky = (x: number, y: number): Bend => {
    const a = deep(y) * smooth(span(x, 0, 90)) * smooth(span(W - x, 0, 90)) * S, p = x / (640 * S) * TAU + y / (900 * S) * TAU, o = -x / (300 * S) * TAU + y / (520 * S) * TAU, i = Math.max(0, Math.round(x / 40)) % 200, [strong, late] = column[i]!;
    return { sway: [[15 * a * Math.sin(p), 0, 15 * a * Math.cos(p), 0], [6 * a * Math.sin(o), 0, 6 * a * Math.cos(o), 0]], shine: .62 * strong * a / S * smooth(span(y, -40, H * .5)), shineAt: late + x / (900 * S) - y / (1500 * S) };
  };
  // the moons and the lights: a pixel or two
  const bob = (x: number, y: number): Bend => { const a = Math.atan2(y - cy, x - cx), m = 1.7 * S; return { sway: [[0, m * Math.sin(3 * a), 0, m * Math.cos(3 * a)], [m * .6 * Math.sin(5 * a + 1), 0, m * .6 * Math.cos(5 * a + 1), 0]] }; };

  // windows in the city, one here and one there: tiles that turn gold for a while. Which there are is known once the night is painted
  const lit = seeded(seed ^ 0x5a), windows: Layer[] = Array.from({ length: 64 }, () => ({ x: 0, y: 0, w: 0, h: 0, breath: 5 + 7 * lit(), share: .3 + .2 * lit(), at: lit(), on: 0, draw() {} }));
  // and stars, clear of the ring, the words and the arms
  const stars: Layer[] = Array.from({ length: 16 }, () => ({ x: 0, y: 0, w: 0, h: 0, breath: 2.6 + 3.4 * lit(), share: .6 + .4 * lit(), at: lit(), on: 0, draw() {} }));
  const open = () => {
    const some = seen.tiles.filter((t) => t.a > .26 && t.w > 8.5 * S && t.h > 7.5 * S && t.x > 0 && t.x + t.w < W && t.y + t.h < H - 70 * S), r = seeded(seed ^ 0x5b);
    windows.forEach((win, i) => {
      const { x, y, w, h } = some[Math.floor((i + r()) / windows.length * some.length)]!, glow = 9 * S, own = seeded(seed + i);
      Object.assign(win, { x: x - glow, y: y - glow, w: w + 2 * glow, h: h + 2 * glow, draw(g: G) {
        // the light round it falls off in even steps, which pack better than a gradient
        for (let k = 9; k > 0; k--) { const by = k / 9 * glow; g.fillStyle = fade(halo, .05); g.beginPath(); g.roundRect(x - by, y - by, w + 2 * by, h + 2 * by, by); g.fill(); }
        const s = new Strokes();
        tile(s, x, y, w, h, c.gold[2]!, [c.gold[0]!, c.gold[1]!, c.gold[3]!, c.gold[1]!], own); s.lay(g, .95);
      } });
    });
    const sky = seen.stars.filter(([x, y]) => x > 40 * S && x < W - 40 * S && y > 20 * S && y < city - 90 * S && Math.hypot(x - cx, y - cy) > R + 70 * S && (Math.abs(x - cx) > 130 * S || y > cy)
      && rows.every((row) => row.every((s) => Math.hypot(cx + s.at[0] * S - x, cy + s.at[1] * S - y) > (s.wide + 30) * S)));
    stars.forEach((star, i) => {
      const [x, y] = sky[Math.floor((i + r()) / stars.length * sky.length)]!, far = (5 + 6 * r()) * S;
      Object.assign(star, { x: x - far, y: y - far, w: 2 * far, h: 2 * far, draw(g: G) {
        g.translate(x, y); g.fillStyle = c.moon[0]; g.beginPath();
        for (let k = 0; k < 4; k++) { g.lineTo(0, -.92 * far); g.quadraticCurveTo(.03 * far, -.03 * far, .92 * far, 0); g.rotate(TAU / 4); }
        g.fill(); g.beginPath(); g.arc(0, 0, 1.3 * S, 0, TAU); g.fill();
      } });
    });
  };

  const reach = R + 20 * R / 208, cloths: Cloth[] = [
    { x: 0, y: 0, w: W, h: H, solid: true, step: 40, periods: [9.5, 6.1], shine: 5.6, light: mixHex(c.patch, c.arm[1]!, .4), bend: sky, *draw(g) { seen.tiles.length = seen.stars.length = 0; lay(g, yield* night(room, c, q, seed, seen)); open(); } },
    { x: -over, y: -over, w: W + 2 * over, h: H * .87 + over, step: 40, periods: [6.8, 4.3], crawl: 2.7, shine: 3.4, light: hot, bend: (x, y) => arm((x - cx) / S, (y - cy) / S), *draw(g) {
      const all = yield* tendrils(room, c, q, seed, over);
      ({ side, eddy } = all); g.translate(cx, cy); lay(g, all.still);
    } },
    // the little whirl goes where the arms beside it go
    { x: cx + SIDE[0] * S, y: cy + SIDE[1] * S, w: SIDE[2] * S, h: SIDE[3] * S, step: 12 * S, periods: [6.8, 4.3], crawl: 3.1, shine: 3.4, light: hot, bend: (x, y) => { const at = [(x - cx) / S, (y - cy) / S] as const; return { ...arm(...at, true), sway: arm(...at).sway }; }, draw(g) { g.translate(cx, cy); lay(g, side!); } },
    { x: cx - reach, y: cy - reach, w: 2 * reach, h: 2 * reach, step: 40, periods: [3.9, 5.3], bend: bob, draw(g) {
      const { circle, lights } = moons(room, c, q, seed);
      g.translate(cx, cy);
      for (const m of circle) { g.save(); g.translate(Math.cos(m.a) * R, Math.sin(m.a) * R); paintMoon(g, m); g.restore(); }
      for (const { x, y, size, ink } of lights) { g.fillStyle = ink; g.beginPath(); g.arc(x, y, size, 0, TAU); g.fill(); }
    } },
    { x: cx - 416 * R / 208, y: cy - 114 * R / 208, w: 832 * R / 208, h: 250 * R / 208, draw(g) { g.translate(cx, cy); sun(g); } },
  ];

  // strokes of light that run in along the arms, more on the long and wide ones
  const streams: Stream[] = rows.slice(0, BUNDLES.length).map((row, i) => {
    const long = row[0]!.left - row.at(-1)!.left, spots = row.filter((_, j) => j % 3 === 0);
    return { way: spots.map(({ at: [x, y], wide }) => [cx + x * S, cy + y * S, .9 * wide * S] as const), n: Math.round(long * (.022 + .0011 * Math.max(...spots.map((s) => s.wide)))), seconds: long / 92, a: .9, on: i === ACROSS ? 2 : 1, turned: true, w: 26 * S, h: 6 * S, kinds: 3, draw(g) {
      [hot, c.arch[1]!, c.hair[3]!].forEach((ink, k) => { const s = new Strokes(), y = 3 * S; for (const [from, w, a] of [[3, 1.9, .5], [9, 1.6, .7], [15, 1.3, .9]] as const) s.hair(fade(ink, a), (k === 2 ? 1.5 : 1) * w * S, [[(26 * k + from) * S, y], [(26 * k + 23) * S, y]]); s.lay(g); });
    } };
  });
  // gold dust over the two heights of the city
  for (const x of [-318, 322]) streams.push({ way: [[cx + x * S, H - 120 * S, 150 * S], [cx + (x + 24) * S, H - 230 * S, 170 * S], [cx + (x - 14) * S, H - 340 * S, 200 * S], [cx + (x + 30) * S, H - 470 * S, 230 * S]], n: 46, seconds: 11, a: .95, on: 0, w: 9 * S, h: 9 * S, kinds: 3, draw(g) {
    [.8, 1.2, 1.7].forEach((size, k) => { const at = [(9 * k + 4.5) * S, 4.5 * S] as const; for (const [far, a] of [[2.1, .16], [1.55, .24], [1, 1]] as const) { g.fillStyle = fade(k % 2 ? warm : c.gold[2]!, a); g.beginPath(); g.arc(...at, size * far * S, 0, TAU); g.fill(); } });
  } });

  const layers: Layer[] = [];
  const mid = [cx + WHIRL[0] * S, cy + WHIRL[1] * S] as const, wide = 30 * S;
  layers.push({ x: mid[0] - wide, y: mid[1] - wide, w: 2 * wide, h: 2 * wide, turn: 7, on: 2, draw(g) { g.translate(...mid); lay(g, eddy!); } });
  layers.push(...windows, ...stars);
  return { cloths, streams, layers };
}
