// The ring of silver the blow sets off. It runs out over the ground as a flat ring. Its near half comes to the window's foot, stands up there
// and goes over the whole window as an arch, and between it and the ground the app is open. One painted strip is all of it, from the ring to
// the arch: it's drawn longer as the arch gets longer, so its strokes run down both sides. Threads trail off it, and a little spray flies
// ahead and falls. Owner: SHELL area.
import { fade, seeded, TAU, type G } from "../../draw";
import { mixHex } from "../../tint";
import { clamp01, near, piece, Plain, pulled, ribbon, smooth, span, type Dab, type P, type Pal, type Ribbon } from "./brush";
import { GREY, LILAC, PALE, silver, VIOLET, WHITE } from "./feathers";
import type { Room } from "./night";
import { HIT, OPEN, ring, rush, wave as gone } from "./time";

/** How high the painted strip is in the game's pixels: its body, and the fringe under that. */
const BODY = 46, FRINGE = 50;
/** How far to each side of its top (an angle) the strip goes. */
const SIDES = 1.5;

/** A thread behind the wave: where it hangs on it (0 the top), how far it goes from there, how many ms its root and its end are late. */
interface Tail { a: number; long: number; root: number; end: number; half: number; row: number; last?: boolean }
/** A line the ring leaves behind it on the ground: how late it is, which part of it is there, and which half. */
interface Trace { late: number; a: number; long: number; half: number; row: number; near: boolean }
interface Spray { a: number; from: number; vx: number; vy: number; size: number; row: number }
export interface Wave { room: Room; strip: Ribbon; plain: Plain; edge: string; tails: Tail[]; traces: Trace[]; bounce: Spray[]; spray: Spray[]; cx: number; hit: number; foot: number; f: number }

/** `cx`, `hit`: where the silver lands. `foot`: the window's foot. */
export function wave(room: Room, c: Pal, q: number, seed: number, cx: number, hit: number, foot: number): Wave {
  const { W, S } = room, r = seeded(seed ^ 0xa5), long = Math.max(1000 * S, W * .98), [white, pale, grey, lilac, violet] = c.silver as [string, string, string, string, string];
  const strip = ribbon(long, (BODY + FRINGE) * S, q, 30, (g) => {
    g.scale(S, S);
    const all: Dab[] = [], wide = long / S, waves = [r() * TAU, r() * TAU, r() * TAU], put = (row: number, y: number, long: number, high: number, a: number, lean = 0) => { all.push({ at: 0, row, x: r() * wide, y, long, wide: high, turn: (r() < .5 ? 0 : TAU / 2) + .02 * near(r) + lean, shape: r(), a }); };
    // the fringe, thinner the farther down, then the body from dark to light, in locks
    for (let i = 0; i < 300; i++) { const d = r() ** 1.5; put(d > .5 ? VIOLET : r() < .6 ? LILAC : GREY, BODY * .8 + d * FRINGE, 60 + 90 * r(), 2 + 5 * (1 - d) * r(), .62 * (1 - d) ** .7); }
    for (let i = 0; i < 190; i++) put(r() < .5 ? LILAC : GREY, 4 + BODY * .84 * r(), 70 + 60 * r(), 9 + 8 * r(), .96);
    for (let i = 0; i < 640; i++) {
      const x = r() * wide, y = 3 + BODY * .95 * r() ** 1.1, light = .74 - .5 * y / BODY + .24 * Math.sin(y * .42 + x / 90 + waves[0]!) + .18 * Math.sin(y * .9 - x / 57 + waves[1]!) + .24 * near(r);
      all.push({ at: 0, row: light > .8 ? WHITE : light > .56 ? PALE : light > .3 ? GREY : light > .1 ? LILAC : VIOLET, x, y, long: 26 + 60 * r(), wide: 1.8 + 3.6 * r(), turn: .025 * near(r) + .05 * Math.sin(x / 60 + waves[2]!), shape: r(), a: .95 });
    }
    for (let i = 0; i < 260; i++) put(r() < .75 ? WHITE : PALE, 1.5 + 5 * r() ** 1.6, 40 + 60 * r(), 2 + 2.6 * r(), 1);
    silver(c).lay(g, all);
  });
  const tails: Tail[] = [];
  for (let i = 0; i < 116; i++) { const side = i % 2 ? 1 : -1, a = side * (.01 + 1.1 * ((i >> 1) + r()) / 58), k = r(); tails.push({ a, long: side * ((k < .42 ? .16 : .09) + .2 * r()), root: 4 * r(), end: 8 + 13 * r() + 18 * r() ** 4, half: k < .42 ? 3.4 + 4.6 * r() : .6 + 1.2 * r(), row: k < .42 ? (r() < .5 ? 6 : 7) : r() < .06 ? 1 : r() < .05 ? 5 : r() < .34 ? 0 : r() < .6 ? 3 : 4 }); }
  // the last ones run out of the upper corners
  for (let i = 0; i < 10; i++) { const side = i % 2 ? 1 : -1; tails.push({ a: side * (.16 + .22 * r()), long: side * (.16 + .16 * r()), root: 6 + 40 * r(), end: 50 + 50 * r(), half: .8 + 1 * r(), row: 3 + i % 2, last: true }); }
  return {
    room, strip, tails, cx, hit, foot, f: r() * TAU, edge: white, plain: new Plain([mixHex(lilac, grey, .4), c.root[1]!, violet, pale, white, c.gold[1]!, fade(lilac, .5), fade(mixHex(grey, lilac, .45), .5)]),
    traces: Array.from({ length: 30 }, (_, i) => ({ late: 5 + 40 * r(), a: 1.35 * (2 * r() - 1), long: .3 + .8 * r(), half: .8 + 1.9 * r(), row: [3, 7, 0, 6][i % 4]!, near: i % 5 > 1 })),
    bounce: Array.from({ length: 38 }, (_, i) => ({ a: 1.45 * (2 * r() - 1) + (i % 4 ? 0 : Math.PI), from: HIT + 8 + 96 * r(), vx: .5 * near(r), vy: .22 + .42 * r(), size: 1.8 + 2.4 * r(), row: r() < .7 ? 4 : 3 })),
    spray: Array.from({ length: 16 }, () => ({ a: .8 * (2 * r() - 1), from: OPEN + 46 + 170 * r(), vx: .5 * near(r), vy: .3 + .7 * r(), size: 1.5 + 1.9 * r(), row: r() < .16 ? 5 : r() < .6 ? 4 : 3 })),
  };
}

/** The ring's half width and how far its near edge is under the place of the blow. Its foot, where the wave stands, runs on out of the window. */
function ground({ room: { W }, hit, foot }: Wave, t: number): [wide: number, down: number, foot: number] {
  const most = foot - hit, out = ring(t), at = most * out / ring(OPEN);
  return [W / 2 * (.03 + 1.03 * out + 1.5 * pulled(3, (t - OPEN - 20) / 74)), at, at + most * 5 * smooth(span(t, OPEN - 16, OPEN + 130))];
}
/** How thick the silver is, `k` from its sides (0) to its top (1): a line on the ground, thickest as the wave stands up, and thin as it leaves. */
const thick = ({ room: { S } }: Wave, k: number, t: number) => { const up = smooth(span(t, OPEN - 40, OPEN + 100)), worn = 1 - .6 * smooth(span(t, OPEN + 130, OPEN + 340)), on = ring(t); return S * ((3.4 + 9 * k) * Math.min(1, on * 3) * (1 - up) + (13 + 32 * k ** 1.5) * up) * worn; };
/** How far over the place of the blow the wave's edge is. */
const height = (w: Wave, t: number) => { const { hit, room: { S } } = w, [, down] = ground(w, t), high = hit + (w.foot - hit) + 60 * S; return high * 1.1 * gone(t) - down + (t < OPEN ? thick(w, 1, t) : thick(w, 1, OPEN)); };
/** A place on the wave's edge, `a` from its top. */
function crest(w: Wave, a: number, t: number, high = height(w, t), wide = ground(w, t)[0]): P {
  const small = 4 * w.room.S * clamp01(gone(t) * 6) * (Math.sin(5.2 * a + w.f + t / 210) + .5 * Math.sin(11 * a - w.f - t / 150));
  return [w.cx + Math.sin(a) * wide, w.hit - Math.cos(a) * (high + small)];
}
/** How far down the window the picture still shows: to under the wave's edge at its top. */
export const over = (w: Wave, t: number) => (t <= OPEN ? Infinity : w.hit - height(w, t) + .4 * thick(w, 1, t));
/** The wave has left the window: all of the picture is gone. */
export function past(w: Wave, t: number) { if (t < OPEN) return false; const [wide] = ground(w, t), x = w.room.W / 2; return wide > x && crest(w, Math.asin(x / wide), t)[1] < -thick(w, .8, t) - 4 && crest(w, 0, t)[1] < 0; }

/** The far half of the ring, which the palace stands in front of. */
export function behind(g: G, w: Wave, t: number) {
  if (t <= HIT || t > OPEN + 60) return;
  w.plain.on(g);
  const [wide, down] = ground(w, t), n = 36, X = new Float64Array(n + 1), Y = new Float64Array(n + 1);
  for (let i = 0; i <= n; i++) { const a = 1.67 * (i / n * 2 - 1); X[i] = w.cx + Math.sin(a) * wide; Y[i] = w.hit - Math.cos(a) * down * .9; }
  g.globalAlpha = 1 - smooth(span(t, OPEN - 60, OPEN + 40));
  w.plain.hair(0, X, Y, n + 1, 2.6 * w.room.S, .2, .2); w.plain.hair(3, X, Y, n + 1, 1.1 * w.room.S, .06, .06);
  traces(w, t, false);
  w.plain.lay(g); g.globalAlpha = 1;
}
/** What the ring leaves on the ground for a moment, and the drops that jump up from it. */
function traces(w: Wave, t: number, near: boolean) {
  const { plain, traces: all, bounce, room: { S }, cx, hit } = w, X = new Float64Array(9), Y = new Float64Array(9), gone = 1 - smooth(span(t, OPEN - 90, OPEN - 10));
  for (const { late, a, long, half, row, near: there } of all) {
    if (there !== near || t - late * 1.6 <= HIT) continue;
    for (let i = 0; i < 9; i++) { const s = i / 8, [wide, down] = ground(w, t - late * (1 + .6 * s)), b = a + long * (s - .5) * Math.sign(a); X[i] = cx + Math.sin(b) * wide; Y[i] = hit + Math.cos(b) * down * (near ? 1 : -.9); }
    plain.hair(row, X, Y, 9, half * gone * S, .3, .5);
  }
  for (const { a, from, vx, vy, size, row } of bounce) {
    const e = t - from, behind = Math.cos(a) < 0, up = vy * e - .0032 * e * e;
    if (behind === near || e <= 0 || up < 0) continue;
    const [wide, down] = ground(w, from), x = cx + Math.sin(a) * wide + (vx + 1.1 * Math.sin(a)) * 60 * (1 - Math.exp(-e / 60)) * S, y = hit + Math.cos(a) * down * (behind ? .9 : 1) - up * S;
    plain.mark(row, x, y, (4 + 14 * Math.abs(vy - .0064 * e)) * S, size * (behind ? .7 : 1) * S, Math.atan2(-(vy - .0064 * e), vx + 1.1 * Math.sin(a) * Math.exp(-e / 60)));
  }
}

/** Open the window as far as the wave has come, and lay the wave on the edge of that. */
export function sweep(g: G, w: Wave, t: number) {
  if (t <= HIT) return;
  w.plain.on(g);
  const { room: { W, H, S }, strip, plain, tails, spray, cx, hit } = w, [wide, , foot] = ground(w, t), high = height(w, t), side = Math.min(SIDES, wide > W / 2 ? Math.asin(W / 2 / wide) + .12 : 9), all = SIDES * 2 / strip.n;
  const at = (a: number, by = 0): P => { const [x, y] = crest(w, a, t, high, wide); return by ? [x - by * Math.sin(a) * Math.sign(high) * .4, y + by] : [x, y]; };
  if (t > OPEN && !past(w, t)) {
    // what lies wholly under it is cleared in blocks, which costs nothing, the rest along the edge
    const n = 28, m = .42, up = (a: number) => at(a, thick(w, Math.cos(a), t) * m)[1], cols: number[] = [];
    g.globalCompositeOperation = "destination-out"; g.fillStyle = "#000"; g.beginPath();
    for (let i = 0; i <= 2 * n; i++) { const a = side * (i / n - 1); g.lineTo(at(a)[0], up(a)); }
    if (hit + foot * Math.cos(side) < H) for (let i = 2 * n; i >= 0; i--) { const a = side * (i / n - 1); g.lineTo(cx + Math.sin(a) * wide, hit + Math.cos(a) * foot); }
    else {
      for (let i = 0; i < n; i++) { const x = (i + .5) / n * W, half = W / n / 2, y = Math.max(...[x - half, x, x + half].map((v) => up(Math.asin(Math.max(-1, Math.min(1, (v - cx) / wide)))))); cols.push(Math.ceil(y + 3)); }
      for (let i = n - 1; i >= 0; i--) { g.lineTo((i + 1) / n * W + 1, Math.min(H, cols[i]! + 2)); g.lineTo(i / n * W - 1, Math.min(H, cols[i]! + 2)); }
    }
    g.fill(); g.globalCompositeOperation = "source-over";
    cols.forEach((y, i) => { const x = Math.floor(i / n * W); g.clearRect(x, y, Math.ceil((i + 1) / n * W) - x, H - y); });
    // the thin line that stays on the ground
    if (hit + foot * Math.cos(side) < H) { const X: number[] = [], Y: number[] = []; for (let i = 0; i <= 24; i++) { const a = side * (i / 12 - 1); X.push(cx + Math.sin(a) * wide); Y.push(hit + Math.cos(a) * foot); } plain.hair(3, X, Y, 25, 1.6 * S * (1 - span(t, OPEN, OPEN + 60)), .3, .3); }
  }
  // threads behind it: where the wave was a moment ago, their ends longer ago than their roots
  if (t > OPEN + 12) {
    const X = new Float64Array(10), Y = new Float64Array(10), m = .5;
    for (const { a, long, root: root0, end: end0, half, row, last } of tails) {
      if (Math.abs(a) > side + .1) continue;
      const late = last ? smooth(span(t, OPEN + 170, OPEN + 300)) : 1, root = root0 * late, end = end0 * late;
      let gap = 0;
      for (let i = 0; i < 10; i++) { const s = i / 9, ago = Math.max(OPEN, t - root - (end - root) * s ** 1.4), b = a + long * s, [x, y] = crest(w, b, ago); X[i] = x; Y[i] = y + m * thick(w, Math.cos(b), t); if (i === 9) gap = Y[i]! - at(b)[1]; }
      plain.hair(row, X, Y, 10, half * S * clamp01(gap / (34 * S)), .12, .8);
    }
    plain.lay(g);
  }
  // the strip itself, and the light along its edge
  const part = (BODY + FRINGE * smooth(span(t, OPEN + 10, OPEN + 90))) / (BODY + FRINGE);
  if (!past(w, t)) for (let i = 0; i < strip.n; i++) {
    const a = -SIDES + i * all, b = a + all;
    if (a > side || b < -side) continue;
    const [x, y] = at(a), [x1, y1] = at(b), k = Math.cos((a + b) / 2);
    piece(g, strip, i, x, y, x1, y1, thick(w, k, t) * (BODY + FRINGE) / BODY, part);
  }
  const n = 48, X = new Float64Array(n + 1), Y = new Float64Array(n + 1), bright = Math.min(1, ring(t) * 4) * (1 + 1.5 * smooth(span(t, OPEN - 20, OPEN + 80)) * (1 - .7 * span(t, OPEN + 130, OPEN + 340)));
  for (let i = 0; i <= n; i++) { [X[i], Y[i]] = at(Math.min(side, SIDES) * (i / n * 2 - 1)); }
  plain.hair(4, X, Y, n + 1, 1.15 * S * bright, .3, .3, -.4 * S);
  // spray: thrown ahead of it, and falling
  for (const { a, from, vx, vy, size, row } of spray) {
    const e = t - from, p = e / 140;
    if (e <= 0 || p >= 1) continue;
    const [x0, y0] = crest(w, a, from), v = 3 * rush(from), fly = (e: number): P => { const k = 70 * (1 - Math.exp(-e / 70)); return [x0 + (vx + 1.4 * a * v) * k * S, y0 - (vy + v * 1.25) * k * S + .002 * e * e * S]; }, [x, y] = fly(e), [x1, y1] = fly(Math.max(0, e - 6));
    // none is left over the app
    if (y > at(a)[1] + 3 * S) continue;
    plain.mark(row, x, y, Math.max(3 * size * S, Math.hypot(x - x1, y - y1)) * (1 - p ** 3), size * S * (1 - p * p), Math.atan2(y - y1, x - x1));
  }
  plain.lay(g);
}
