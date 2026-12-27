// How the sun draws in what is round it. Everything is on one stream: it turns as it comes in, along the spirals the blue arms lie on, and is
// the faster the nearer it is. A tendril, a moon and a stroke of paint all go by it, each from its own place. The paint comes in at the
// window's edges, arm after arm: dense as it is on canvas, painted once and laid open lane by lane as each lane's brush gets
// there. The last brushes lay the title's sky open behind them. Over it run live strokes, as long as they are fast. Owner: SHELL area.
import { seeded, TAU, type G } from "../../draw";
import { mixHex } from "../../tint";
import { clamp01, Dabs, Filling, lay, near, paintSheet, Plain, smooth, span, type Dab, type P, type Pal, type Sheet } from "./brush";
import type { Loose, Room } from "./night";
import { drink, DRUNK, rise } from "./time";

/** What comes in gets nearer by e to the power of this for each radian it turns. */
const PITCH = .94;
/** How much faster it is near the sun. */
const HURRY = 1.45;
/** How much of the way sideways to a stroke is sideways to the sun. */
const ACROSS = Math.sin(Math.atan(PITCH));

export class Flow {
  private readonly mid: number;
  /** Something that began here is drunk when `drink` is 1. */
  readonly far: number;
  /** `cx`: the middle of the window. `y`: where the sun's middle is, at the start and at the end. `disc`: the sun's radius at a time. */
  constructor(readonly room: Room, readonly cx: number, private readonly y: readonly [number, number], private readonly disc: (t: number) => number) { this.mid = y[0]; this.far = Math.hypot(room.W, room.H) * .565; }
  /** The sun's middle. */
  sun(t: number) { return this.y[0] + (this.y[1] - this.y[0]) * rise(t); }
  /** How much has to be drunk before something that began at `d` from the sun is there. */
  depth(d: number) { return (d / this.far) ** HURRY; }
  /** How far from the sun something is at `t` that lies `m` deep: 0 when it's drunk. */
  left(m: number, t: number) { const more = m - drink(t); return more <= 0 ? 0 : this.far * more ** (1 / HURRY); }
  dist(d: number, t: number) { return this.left(this.depth(d), t); }
  /** Where something is that began at `d` from the sun at angle `a`, when it's `now` from it. What is near goes up with the sun. */
  at(d: number, a: number, now: number, t: number): P {
    const turn = a - Math.log(d / now) / PITCH, k = 1 / (1 + (now / (300 * this.room.S)) ** 2);
    return [this.cx + Math.cos(turn) * now, this.mid + (this.sun(t) - this.mid) * k + Math.sin(turn) * now];
  }
  /** How far from the sun the spiral that is at angle `a` at `far` comes into the window. */
  edge(a: number, t: number) {
    const { room: { W, H }, far } = this;
    for (let d = far; d > 60; d *= .985) { const [x, y] = this.at(far, a, d, t); if (x > 0 && x < W && y > 0 && y < H) return d * 1.03; }
    return far;
  }
  /** Where the sun is and how large. */
  round(t: number): [x: number, y: number, r: number] { return [this.cx, this.sun(t), this.disc(t)]; }
}

/** The arms: the angle each is at at `far`, how far it goes to a side of that, and how late it comes in. */
const ARMS = [[-2.95, .42, 0], [-1.72, .36, .06], [.12, .34, .025], [1.42, .46, .1]] as const;
/** How far beside the nearest arm angle `a` is (1 its edge), and that arm. */
function beside(a: number): [off: number, arm: typeof ARMS[number]] {
  let most: [number, typeof ARMS[number]] = [99, ARMS[0]];
  for (const arm of ARMS) { const off = a - arm[0], by = Math.abs(Math.atan2(Math.sin(off), Math.cos(off))) / arm[1]; if (by < most[0]) most = [by, arm]; }
  return most;
}

/** The arms painted over the night, as thick as paint gets, and thin between them. */
function coat(flow: Flow, c: Pal, q: number, seed: number, under: Sheet): Sheet {
  const { room: { W, H, S }, far } = flow, t = 285;
  return paintSheet(0, 0, W, H, q, (g) => {
    const r = seeded(seed ^ 0xa1), all: Dab[] = [], step = 1.02;
    lay(g, under); g.globalAlpha = .72; g.fillStyle = mixHex(c.arm[5]!, c.night[1], .35); g.fillRect(0, 0, W, H); g.globalAlpha = 1;
    const put = (d: number, a: number, long: number, wide: number, row: number, lean = 0, strong = 1) => {
      const [x, y] = flow.at(far, a, d, t);
      if (x < -long || x > W + long || y < -long || y > H + long) return;
      const [x1, y1] = flow.at(far, a, d * step, t);
      all.push({ at: 0, row, x, y, long, wide, turn: Math.atan2(y1 - y, x1 - x) + lean, shape: r(), a: strong });
    };
    // between the arms the night is brushed over too, darker
    for (let i = 0; i < 620; i++) { const d = far * (.12 + .95 * r() ** .8), a = r() * TAU, D = d / S; if (beside(a)[0] > .8) put(d, a, (20 + .13 * D) * S, (5 + .024 * D) * S, r() < .55 ? 5 : r() < .7 ? 4 : 3, .1 * near(r), .8); }
    for (const [from, wide] of ARMS) {
      const over = wide, wave = r() * TAU;
      // the ground of the arm, then the marks that bend with it, in streaks that run along it
      g.beginPath();
      for (const side of [-1, 1]) for (let i = 0; i <= 40; i++) { const p = side < 0 ? i / 40 : 1 - i / 40, d = far * 1.1 * (40 * S / far) ** p; g.lineTo(...flow.at(far, from + side * over * (.86 + .1 * Math.sin(p * 17 + side + wave)), d, t)); }
      g.fillStyle = c.arm[4]!; g.fill();
      for (let d = far * 1.05; d > 44 * S;) {
        const D = d / S, long = (12 + .082 * D) * S, thick = (3 + .0165 * D) * S, half = d * over * ACROSS, run = Math.log(far / d);
        for (let k = 0; k < half * 2 / (thick * .95); k++) {
          const off = 2 * r() - 1, streak = Math.sin(off * 8 + wave + run * 1.7) + .7 * Math.sin(off * 19 - run * 2.6 + wave * 3), light = .62 - .27 * streak - .25 * (1 - Math.abs(off)) + .3 * near(r) + .3 * Math.max(0, -off) ** 2;
          const gold = r() < .075 * (1 - Math.abs(off + .1)) ** 1.2 * clamp01(streak + 1.1);
          put(d * (1 + .05 * near(r)), from + off * over, long * (gold ? .8 : .75 + .7 * r()), thick * (gold ? .7 : .75 + .5 * r()), gold ? (r() < .6 ? 6 : r() < .5 ? 7 : 8) : Math.max(0, Math.min(5, Math.floor(light * 5))), .12 * near(r) + .06 * Math.sin(run * 9 + off * 5));
        }
        // tongues along its edges
        for (const side of [-1, 1]) if (r() < .8) put(d, from + side * over * (1 + .24 * r() ** 1.6), long * (1.1 + r()), thick * (1.3 - .5 * r()), 2 + Math.floor(3 * r()), .1 * near(r));
        d -= long * .58 * ACROSS;
      }
    }
    const side = (i: number) => c.arm[Math.max(0, Math.min(c.arm.length - 1, i))]!;
    new Dabs([...c.arm.map((col, i) => [col, side(i - 1), side(i + 1)] as const), ...c.fleck.map((col) => [col, mixHex(col, c.rim[0]!, .35), mixHex(col, c.gold[3]!, .4)] as const)]).lay(g, all);
  }, true);
}

/** A lane of the stream: its spiral, how far it goes to a side of that, where it comes into the window, and how deep the brush lies that is on
 *  its way in it. `nose`: how far that is ahead in the middle. */
interface Lane { a: number; half: number; out: number; m: number; nose: number }
/** A live stroke: how deep it lies, its spiral, how wide it is, its colour and its dice. */
interface Stroke { m: number; a: number; wide: number; row: number; dice: number }
export interface Paint { plain: Plain; all: Stroke[]; ground: Filling }

/** The paint, from the `night` it goes over to the `day` it leaves behind. */
export function paint(flow: Flow, c: Pal, q: number, seed: number, night: Sheet, day: Sheet): Paint {
  const { room: { W, H, S }, far } = flow, r = seeded(seed ^ 0xa3), most = drink(DRUNK - 12);
  /** The brushes of one coat: `many` lanes side by side, a few of them each time one broad brush with a ragged front. */
  const lanes = (many: number, over: number, ragged: number, nose: number, when: (deep: number, off: number, late: number) => number): Lane[] => {
    // how deep the window begins on each spiral jumps at its corners: the brushes side by side go over that evenly, and none starts within it
    const angle = (i: number) => (i + .5) / many * TAU, wide0 = Math.round(many / 22), about = (list: number[], of: (all: number[]) => number) => list.map((_, i) => of(Array.from({ length: 2 * wide0 + 1 }, (_, j) => list[(i + j - wide0 + many) % many]!)));
    const deep = about(about(Array.from({ length: many }, (_, i) => flow.depth(flow.edge(angle(i), 100))), (all) => Math.max(...all)), (all) => all.reduce((n, v) => n + v, 0) / all.length);
    let left = 0, ahead = 0, k = 0, wide = 1;
    return Array.from({ length: many }, (_, i) => {
      const a = angle(i), [off, [, , late]] = beside(a), out = Math.max(flow.edge(a, 100), flow.edge(a, 260), flow.edge(a, 460)) * 1.03;
      if (!left) { left = wide = 3 + Math.floor(4 * r()); ahead = ragged * near(r); k = 0; }
      left--; k++;
      return { a, half: TAU / many * over, out, nose, m: when(deep[i]!, off, late) + ahead + .5 * ragged * ((2 * k / (wide + 1) - 1) ** 2 + .7 * r()) };
    });
  };
  const gap = (off: number) => clamp01((off - 1) / 1.1), coats: ReadonlyArray<readonly [Sheet, Lane[], CanvasPattern[]]> = [
    [coat(flow, c, q, seed, night), lanes(132, .56, .05, .9, (deep, off, late) => deep + .02 + late + .05 * Math.min(1, off) ** 2 + .16 * gap(off)), []],
    [day, lanes(136, .64, .11, 2.4, (deep, off, late) => Math.min(most - .16, .8 * deep + .87 + late * 1.6 + .1 * Math.max(0, 1 - off))), []],
  ];
  const ground = new Filling(paintSheet(0, 0, W, H, q, () => {}, true), (g, before, to) => {
    if (!before) lay(g, night);
    const from = before, end = 26 * S;
    for (const [sheet, all, kept] of coats) {
      let fill = kept[0];
      if (!fill) { fill = kept[0] = g.createPattern(sheet.c, "no-repeat")!; fill.setTransform(new DOMMatrix().translate(sheet.x, sheet.y).scale(1 / q)); }
      g.fillStyle = fill;
      let way = new Path2D(), n = 0, drunk = false;
      for (const { a, half, out, m, nose } of all) {
        const d1 = Math.max(end, flow.left(m, to)), last = d1 <= end && flow.left(m, before) > end, d0 = last && sheet === day ? out : Math.min(out, flow.left(m, from) + 26 * S);
        drunk ||= d1 <= end;
        // the last time it goes over all of its lane once more, or slivers would stay between two of them
        if (d1 >= out || (d0 <= end && !last)) continue;
        const steps = Math.max(1, Math.ceil(Math.log(d0 / d1) / PITCH / .16)), at = (i: number, side: number) => flow.at(far, a + side * half, d0 * (d1 / d0) ** (i / steps), to);
        way.moveTo(...at(0, -1));
        for (let i = 1; i <= steps; i++) way.lineTo(...at(i, -1));
        const tip = flow.at(far, a, Math.max(.6 * end, d1 * (1 - nose * half)), to);
        way.quadraticCurveTo(...tip, ...at(steps, 1));
        for (let i = steps - 1; i >= 0; i--) way.lineTo(...at(i, 1));
        way.closePath();
        if (!(++n % 40)) { g.fill(way); way = new Path2D(); }
      }
      // what the sun stands on now shows when it has moved on
      if (drunk) { const [x, y, d] = flow.round(to); way.moveTo(x + d, y); way.arc(x, y, d, 0, TAU); }
      g.fill(way);
    }
  });
  const side = (list: string[], i: number) => list[Math.max(0, Math.min(list.length - 1, i))]!, all: Stroke[] = [];
  // dark ones first, and each colour in three tones for the bristles of a stroke
  const plain = new Plain([...c.arm.map((col, i) => [mixHex(col, side(c.arm, i + 1), .6), col, mixHex(col, side(c.arm, i - 1), i ? .6 : 0)]).reverse(), ...c.fleck.map((col) => [mixHex(col, c.gold[3]!, .3), col, mixHex(col, c.rim[0]!, .4)])].flat());
  while (all.length < 148) {
    const a = r() * TAU, [off, [, , late]] = beside(a), m = flow.depth(flow.edge(a, 100)) + .02 + late + 1.55 * r();
    if (m > most || r() < .8 * gap(off)) continue;
    const light = .2 + .62 * r() + .3 * near(r) + .3 * gap(off);
    const gold = r() < .07;
    all.push({ m, a, wide: (4 + 11 * r() ** 1.4) * (gold ? .55 : 1) * S, row: gold ? 6 + Math.floor(3 * r()) : Math.max(0, Math.min(4, Math.floor(5 * light))), dice: r() });
  }
  return { plain, all, ground };
}

const X = new Float64Array(16), Y = new Float64Array(16);
/** The live strokes at `t`: each as long as the way it has come in the last moment, its heavy end toward the sun, dry behind. */
export function strokes(g: G, flow: Flow, { plain, all }: Paint, t: number, rim: number) {
  const { room: { W, H, S }, far } = flow, ago = Math.max(0, t - 54);
  plain.on(g);
  for (const { m, a, wide, row, dice } of all) {
    const d0 = flow.left(m, ago), d1 = Math.max(rim, flow.left(m, t));
    if (d0 <= rim * 1.1 || d1 > far * 1.02) continue;
    const n = Math.max(5, Math.min(14, Math.ceil(Math.log(d0 / d1) / PITCH / .085)));
    let seen = false;
    for (let i = 0; i <= n; i++) { const p = i / n, [x, y] = flow.at(far, a, d0 * (d1 / d0) ** p, ago + (t - ago) * p); X[i] = x; Y[i] = y; seen ||= x > -wide && x < W + wide && y > -wide && y < H + wide; }
    const long = Math.hypot(X[n]! - X[0]!, Y[n]! - Y[0]!);
    if (!seen || long < 12 * S) continue;
    const half = Math.min(wide, long * .13) * Math.min(1, .28 + d1 / (380 * S)), at = 3 * (row < 6 ? 5 - row : row), some = (k: number) => (dice * k) % 1;
    plain.hair(at + 1, X, Y, n + 1, half, .55, .1, 0, true);
    // its bristles: lighter and darker, each begins where it likes. A broad stroke has two broad ones
    if (half > 2.2 * S) for (let j = 0, many = half > 5 * S ? 5 : 3; j < many; j++) {
      const i = Math.floor(some(37 + 9 * j) * n * .45), off = ((j + .5) / many * 2 - 1) * .8 * half;
      plain.hair(at + (j + (dice > .5 ? 1 : 0)) % 2 * 2, X.subarray(i), Y.subarray(i), n + 1 - i, half > 7 * S && j % 2 ? half * (.12 + .12 * some(53 + j)) : .5, .5, .12, off);
    }
  }
  plain.lay(g);
}

/** A hair of the tendrils on the stream: how deep each of its points lies and on which spiral. */
export interface Thread { m: Float64Array; a: Float64Array; far: number; half: number; row: number }
export const threads = (flow: Flow, all: readonly Loose[]): Thread[] => all.map(({ pts, half, row }) => {
  const S = flow.room.S, d = pts.map(([x, y]) => Math.hypot(x, y) * S);
  return { half: half * S, row, far: Math.max(...d), m: Float64Array.from(d, (v) => flow.depth(v)), a: Float64Array.from(pts, ([x, y], i) => Math.atan2(y, x) + Math.log(flow.far / d[i]!) / PITCH) };
});
const XL = new Float64Array(64), YL = new Float64Array(64);
/** The tendrils as they are reeled in, fewer and thinner the more of them is: what is in the sun is gone. */
export function reel(g: G, flow: Flow, plain: Plain, all: readonly Thread[], t: number, rim: number) {
  plain.on(g);
  for (const { m, a, far, half: full, row } of all) {
    const left = smooth(span(flow.dist(far, t) / far, .42, .92)), half = full * left;
    // a fine one can't get finer: they go one after the other
    if (left <= Math.abs(a[0]! * 97) % 1) continue;
    let n = 0, turn = a[0]!;
    const done = () => { if (n > 2) plain.hair(row, XL, YL, n, half, .3, .3); n = 0; };
    for (let i = 0; i < m.length; i++) {
      const d = flow.left(m[i]!, t);
      if (d <= rim && !n) { turn = a[i]!; continue; }
      if (!n && i) [XL[0], YL[0]] = flow.at(flow.far, turn, rim, t), n = 1;
      [XL[n], YL[n]] = flow.at(flow.far, a[i]!, Math.max(rim, d), t); n++; turn = a[i]!;
      if (d <= rim) done();
    }
    done();
  }
  plain.lay(g);
}
