// Silver Palace's opening; sp-fall.ts has another, and splash.ts picks one of them for each start. It starts as the game's loading picture: a black sun in a circle of moons, silver tendrils, a city in little
// tiles. Then one movement goes through it. The sun draws in all that is round it, the moons, the tendrils and arms of blue paint, and
// rises to the top, its silver trailing behind it. The silver runs down from it, faster and faster, and hits the city: the houses hop, a
// silver palace springs up out of that place, and the knock runs back up the silver to the sun, where gold and blue roots break out. The
// ring of the blow runs out over the ground, stands up at the window's foot, goes over all of it and leaves the app.
// One canvas. What stands still is painted once on sheets (sp/night.ts, sp/title.ts, sp/palace.ts, sp/feathers.ts), what flows is laid
// anew each frame (sp/flow.ts, sp/feathers.ts `trail`, sp/pour.ts, sp/wave.ts), and all of it goes by the curves in sp/time.ts.
// In another theme it takes that theme's ground, ink and colour. Owner: SHELL area.
import { atOnce, TAU, type G, type Steps } from "../draw";
import type { Intro, IntroCtx, View } from "../types";
import { BG, clamp01, INK, lay, MOST, palette, Plain, pulled, smooth, span, type P, type Pal } from "./sp/brush";
import { curls } from "./sp/curls";
import { BIG, gilding, orb, SUN_Y, trail, wings } from "./sp/feathers";
import { Flow, paint, reel, strokes, threads } from "./sp/flow";
import { eclipse, moons, night, paintMoon, roomOf, SMALL, tendrils, WHIRL, type Room } from "./sp/night";
import { GROUND, palace, spring, TIP, twist } from "./sp/palace";
import { fall, KNOCK, neck, pour, splash } from "./sp/pour";
import { answer, DRUNK, END, FAST, flash, grow, HIT, jolt, lift, OPEN, silver } from "./sp/time";
import { glow, hop, roots, sky } from "./sp/title";
import { Torn } from "./sp/torn";
import { wait } from "./sp/wait";
import { behind, over, past, sweep, wave } from "./sp/wave";

type Look = Pick<View, "W" | "H" | "tint" | "seed">;

/** Everything the opening shows, for a window of `k` pixels to a CSS pixel. A sheet is painted when it's first asked for. */
class Painting {
  private readonly room: Room;
  private readonly c: Pal;
  private readonly seed: number;
  /** The middle of the window, its foot, and the sun's middle at the start and at the end, on whole pixels. */
  private readonly cx: number;
  private readonly foot: number;
  private readonly ys: readonly [number, number];
  /** Pixels to a CSS pixel on a sheet of the whole window. */
  private readonly q: number;
  /** The palace's scale: in a wide window there is less room for it under the neck. */
  private readonly P: number;
  /** Where the silver lands. */
  private readonly hit: number;
  /** How large the small sun is for the big one. */
  private readonly small: number;
  private readonly flow: Flow;
  private readonly done = new Map<unknown, unknown>();

  constructor({ W, H, tint, seed }: Look, private readonly k: number) {
    const room = this.room = roomOf(W, H), whole = (v: number) => Math.round(v * k) / k;
    this.c = palette(tint); this.seed = seed;
    this.cx = whole(W / 2); this.foot = whole(H); this.ys = [whole(H / 2), whole(SUN_Y * room.S)];
    this.q = Math.min(k, Math.sqrt(MOST / (W * H)));
    this.P = room.S * Math.max(.4, Math.min(1, (H / room.S - SUN_Y - 215) / TIP)); this.hit = whole(H - GROUND * this.P);
    this.small = 33.4 / 33 * SMALL * room.R / (BIG * room.S);
    this.flow = new Flow(room, this.cx, this.ys, (t) => BIG * room.S * this.size(t));
  }

  private once<V>(what: unknown, make: () => V): V {
    if (!this.done.has(what)) this.done.set(what, make());
    return this.done.get(what) as V;
  }
  private sheet<V>(make: (room: Room, c: Pal, q: number, seed: number) => V): V { return this.once(make, () => make(this.room, this.c, this.q, this.seed)); }
  /** One that is painted in steps. */
  private *painted<V>(make: (room: Room, c: Pal, q: number, seed: number) => Steps<V>): Steps<V> {
    if (!this.done.has(make)) this.done.set(make, yield* make(this.room, this.c, this.q, this.seed));
    return this.done.get(make) as V;
  }
  private night() { return atOnce(this.painted(night)); }
  private tendrils() { return atOnce(this.painted(tendrils)); }
  private paint() { return this.once(paint, () => paint(this.flow, this.c, this.q, this.seed, this.night(), this.sheet(sky))); }
  private pour() { return this.once(pour, () => pour(this.c, this.seed, this.hit)); }
  private wave() { return this.once(wave, () => wave(this.room, this.c, this.q, this.seed, this.cx, this.hit, this.foot)); }
  private silk() { return this.once(threads, () => { const { loose, inks } = this.tendrils(); return { plain: new Plain(inks), all: threads(this.flow, loose) }; }); }
  private stone() {
    return this.once(palace, () => {
      const room = { ...this.room, S: this.P }, of = palace(room, this.c, this.q, this.seed, new Torn(this.room.S * this.q, this.seed)), g = of.c.getContext("2d")!;
      g.setTransform(this.q, 0, 0, this.q, -of.x * this.q, -of.y * this.q); lay(g, twist(room, this.c, this.q).at(1));
      return of;
    });
  }

  /** Paint all there is. */
  ready() { for (const make of [moons, eclipse, orb, wings, roots, gilding, curls, glow]) this.sheet<unknown>(make); this.silk(); this.paint(); this.pour(); this.wave(); this.stone(); }

  /** How large the sun is for the big one (1): it grows by the same part in each step of its way. */
  private readonly size = (t: number) => this.small ** (1 - grow(t));

  /** The picture it starts from. */
  *still(g: G): Steps {
    const near = this.size(0);
    yield* this.painted(night); yield* this.painted(tendrils); this.sheet(eclipse); yield;
    g.globalAlpha = 1;
    lay(g, this.night()); yield g.canvas;
    this.drawnIn(g, 0, 33 / 208 * this.room.R * near / this.small); yield g.canvas;
    this.sun(g, 0, this.flow.sun(0), near);
  }

  /** The sun of that picture, and what lies round it, round 0,0. */
  noon(g: G) { const { arch, sun } = this.sheet(eclipse); lay(g, arch); lay(g, sun); }

  /** The picture at `t` ms, on a canvas that has the window's own unit. */
  frame(g: G, t: number) {
    if (t <= 0) { atOnce(this.still(g)); return; }
    const { room, cx, flow, size, k, hit } = this, { S } = room, near = size(t), e = t - HIT, rim = 33 / 208 * room.R * near / this.small, w = this.wave();
    g.globalAlpha = 1;
    if (past(w, t)) { g.clearRect(0, 0, room.W, room.H); sweep(g, w, t); return; }
    // from the blow on, it's on whole pixels, as the sheets that hang on it then are
    const whole = (v: number) => Math.round(v * k) / k, y = e > 0 ? whole(flow.sun(t)) : flow.sun(t), floor = over(w, t);
    g.save(); g.translate(0, whole(8.4 * S * jolt(t)));
    lay(g, t < DRUNK ? this.paint().ground.at(t) : this.sheet(sky));
    if (e > 0) {
      hop(g, this.sheet(sky), room, cx, e, this.q);
      if (flash(t) > 0) { g.globalAlpha = flash(t); g.translate(cx, hit); lay(g, this.sheet(glow)); g.translate(-cx, -hit); g.globalAlpha = 1; }
      behind(g, w, t);
      g.globalAlpha = .6 + .4 * smooth(span(e, 90, 190)); g.translate(cx, y); lay(g, this.sheet(roots).at(answer(t, KNOCK, 200))); g.translate(-cx, -y); g.globalAlpha = 1;
    }
    if (t < DRUNK) strokes(g, flow, this.paint(), t, rim * .8);
    this.drawnIn(g, t, rim);
    const spire = hit - (TIP - GROUND) * this.P * Math.min(1, e / 60);
    fall(g, this.pour(), flow, size, t, e > 0 ? Math.min(floor, spire + 26 * S) : floor);
    this.sun(g, t, y, near);
    if (e > 0) { g.save(); g.translate(cx, hit - whole(12 * S * pulled(2, (t - OPEN) / 90))); spring(g, this.stone(), this.P, e, floor - hit + 14 * S); g.restore(); }
    splash(g, this.pour(), cx, this.P, t, floor);
    g.restore();
    sweep(g, w, t);
  }

  /** The tendrils, the moons and the lights on their way into the sun. */
  private drawnIn(g: G, t: number, rim: number) {
    const { flow, cx, room: { S, R } } = this, silk = this.tendrils(), { circle, lights } = this.sheet(moons);
    if (t > 400) return;
    const moved = (x: number, y: number, late = 0): { p: P; k: number; fast: number; way: number } | null => {
      const d = Math.hypot(x, y), a = Math.atan2(y, x), now = flow.dist(d, t - late);
      if (now <= rim * .8) return null;
      const p = flow.at(d, a, now, t), [x0, y0] = flow.at(d, a, flow.dist(d, Math.max(0, t - late - 34)), Math.max(0, t - 34));
      return { p, k: now / d, fast: Math.hypot(p[0] - x0, p[1] - y0), way: Math.atan2(p[1] - y0, p[0] - x0) };
    };
    // the painting of them goes over into single hairs before they have moved
    const live = smooth(span(t, 20, 96)), seen = live * (1 - smooth(span(t, 200, 285)));
    if (live < 1) { g.save(); g.globalAlpha = 1 - live; g.translate(cx, this.ys[0]); lay(g, silk.still); g.restore(); }
    if (seen > 0) { const { plain, all } = this.silk(); g.globalAlpha = seen; reel(g, flow, plain, all, t, rim * .8); g.globalAlpha = 1; }
    if (seen > 0) {
      const m = moved(WHIRL[0] * S, WHIRL[1] * S);
      if (m) { g.save(); g.globalAlpha = seen; g.translate(...m.p); g.rotate(-1.6 * (1 - m.k)); g.scale(m.k, m.k); lay(g, silk.whirl); g.restore(); }
    }
    // the moons go one after the other, as beads on a string
    for (const moon of circle) {
      const m = moved(Math.cos(moon.a) * R, Math.sin(moon.a) * R, 9 * (((moon.a + 1.02) % TAU + TAU) % TAU));
      if (!m) continue;
      const long = 1 + m.fast / (7 * moon.size + 6 * S), k = Math.min(1, .35 + .65 * m.k);
      g.save(); g.translate(...m.p); g.rotate(m.way); g.scale(long * k, k / Math.sqrt(long)); g.rotate(-m.way); paintMoon(g, moon); g.restore();
    }
    // the lights: dots at first, then as long as they are fast
    const paths = new Map<string, Path2D>();
    for (const { x, y, size, ink } of lights) {
      const m = moved(x, y, 20 + 40 * ((x * 13 + y * 7) % 1 + 1) / 2);
      if (!m) continue;
      let to = paths.get(ink); if (!to) paths.set(ink, to = new Path2D());
      const w = size / Math.sqrt(1 + m.fast / (14 * S)), [px, py] = m.p, a = m.way + TAU / 4;
      to.moveTo(px + Math.cos(a) * w, py + Math.sin(a) * w); to.arc(px - Math.cos(m.way) * m.fast, py - Math.sin(m.way) * m.fast, w, a, a + TAU / 2); to.arc(px, py, w, a + TAU / 2, a + TAU);
    }
    for (const [ink, to] of paths) { g.fillStyle = ink; g.fill(to); }
  }

  /** The sun and what hangs on it. */
  private sun(g: G, t: number, y: number, near: number) {
    const { room: { S }, cx } = this, { arch, sun } = this.sheet(eclipse), big = clamp01(silver(t) * 1.6), spin = 1.9 * (1 - pulled(3, t / 120)) - .2 * (1 - t / END), own = near / this.small, s = near * S, wing = () => this.sheet(wings);
    const sheet = (what: Parameters<typeof lay>[1], alpha = 1, turn = 0) => { g.save(); g.scale(near, near); if (turn) g.rotate(turn); g.globalAlpha = alpha; lay(g, what); g.restore(); };
    g.save(); g.translate(cx, y);
    // the arch and the line of light go into it first
    const left = 1 - pulled(3, t / 58);
    if (left > .02) { g.save(); g.scale(own * left, own * (.35 + .65 * left)); lay(g, arch); g.restore(); }
    // the painting of the wings comes over the hairs as they come to rest, and then the hairs go
    const rest = smooth(span(t, 456, HIT)), loose = 1 - smooth(span(t, HIT - 8, HIT + 50));
    if (t > 0 && loose > 0) { g.save(); g.scale(s, s); g.globalAlpha = loose; trail(g, wing(), t); g.restore(); }
    if (rest > 0) sheet(wing().open, rest);
    if (t > 0) { g.save(); g.scale(s, s); neck(g, this.pour(), t); g.restore(); }
    if (big > 0) sheet(wing().under, big);
    if (big < 1) { g.save(); g.scale(own, own); lay(g, sun); g.restore(); }
    if (big > 0) sheet(wing().rim, big, spin * .7);
    if (t > HIT + KNOCK) { sheet(this.sheet(gilding).at(answer(t, KNOCK + 26, 240))); sheet(this.sheet(curls).at(answer(t, KNOCK + 50, 230)), .6 + .4 * smooth(span(t, OPEN - 40, OPEN + 50))); }
    if (big > 0) sheet(this.sheet(orb), big, spin);
    g.restore();
  }
}

/** The last painting: the opening that was drawn once unseen and the one that plays are the same. */
let kept: { key: string; it: Painting } | null = null, clean = 0;
function paintingOf({ W, H, tint, seed }: Look, k: number): Painting {
  const key = JSON.stringify([W, H, tint, seed, k]);
  if (kept?.key !== key) kept = { key, it: new Painting({ W, H, tint, seed }, k) };
  clearTimeout(clean); clean = window.setTimeout(() => { kept = null; }, 8000);
  return kept.it;
}

/** Before it plays: the loading picture. */
const first = (v: View) => wait(v, (g) => paintingOf(v, g.getTransform().a).still(g), (g) => { paintingOf(v, g.getTransform().a).noon(g); });

const plays = new WeakMap<HTMLElement, (t: number) => void>();

export const intro: Intro = {
  bg: BG,
  ink: INK,
  length: END * FAST,
  from: 0,
  first,

  build({ stage, tint, seed }: IntroCtx) {
    const W = innerWidth, H = innerHeight, k = Math.min(2, devicePixelRatio || 1);
    const cv = document.createElement("canvas");
    cv.className = "sp-picture";
    cv.setAttribute("aria-hidden", "true");
    cv.width = Math.round(W * k); cv.height = Math.round(H * k);
    const g = cv.getContext("2d")!, it = paintingOf({ W, H, tint, seed }, k);
    stage.append(cv);
    it.ready();
    const draw = (t: number) => { g.setTransform(k, 0, 0, k, 0, 0); it.frame(g, t); };
    draw(0);
    plays.set(stage, draw);
  },

  play({ stage, app, signal, now }: IntroCtx) {
    const draw = plays.get(stage)!, from = OPEN * FAST;
    // the time runs on animations, which the shell can hold, hurry and jump
    const time = stage.animate([{ opacity: 1 }, { opacity: 1 }], { duration: END * FAST, fill: "forwards" });
    // the wave lifts the app into its place. Its top never leaves the window's
    app.animate(Array.from({ length: 31 }, (_, i) => { const k = lift(OPEN + (END - OPEN) * i / 30); return { transform: `translateY(${(2.9 * k).toFixed(3)}%) scale(${(1 + .06 * k).toFixed(5)})` }; }), { delay: from, duration: END * FAST - from, fill: "backwards" });
    return new Promise<void>((resolve) => {
      let raf = 0, open = false;
      signal.addEventListener("abort", () => { cancelAnimationFrame(raf); resolve(); }, { once: true });
      void time.finished.then(() => resolve(), () => resolve());
      const tick = () => {
        if (signal.aborted) return;
        const t = now();
        // from here the canvas is all there is of the picture
        if (open !== t >= from) { open = t >= from; stage.style.background = open ? "transparent" : ""; }
        draw(t / FAST);
        if (t >= END * FAST) { resolve(); return; }
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
    });
  },
};
