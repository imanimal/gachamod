// Silver Palace's other opening (sp.ts has the first; splash.ts picks one for each start): a fall into the black sun. The first screen is the game's own loading picture, painted new. It begins to
// turn, slowly, and is drawn along spirals into the sun, the nearer the faster; the sun comes nearer all the while, its rim passes the
// window's edges, and in its black is the app, which comes up out of the dark and settles as the last strokes leave the corners.
// One movement from the first frame to the last: sp-fall/fall.ts has its curves. The sheets are painted once (sp-fall/night.ts, sp-fall/rim.ts); sp-fall/glass.ts
// draws them as they fall. In another theme it takes that theme's ground, ink and colour. Owner: SHELL area.
import { atOnce, type G, type Steps } from "../draw";
import type { Intro, IntroCtx, View } from "../types";
import { rgbOf } from "../tint";
import { BG, clamp01, INK, lay, palette, sheetSteps, smooth, span, type Pal, type Sheet } from "./sp-fall/brush";
import { come, fall, falling, lean, LONG, nearer, pull, turned, WIND } from "./sp-fall/fall";
import { glass, pane } from "./sp-fall/glass";
import { arch, beyond, BLACK, moons, night, roomOf, sun, tendrils, type Room } from "./sp-fall/night";
import { rim, trail, wall } from "./sp-fall/rim";
import { wait } from "./sp/wait";


/** The shell plays every opening this much faster than written (splash.ts RATE); everything in here is in real milliseconds. */
const RATE = 1.25;
/** Sheets of the whole window have no more pixels than this, however large and sharp it is. */
const MOST = 3.8e6;
/** How far out the picture is drawn in in the end, in the moons' radius. */
const DRAWN = 1.9;
/** How large the sun's black is in the end, from the window's middle to its corner, so the last hairs behind the rim are out too. */
const END = 1.32;
/** How far off the app is at first, in log scale, and how large it is `t` ms after the start. */
const OFF = .37;
const sizeOf = (t: number) => (t >= LONG ? 1 : Math.exp(-OFF * (1 - come(t))));
/** How wide the dark is that lies round the app, for the shorter half of the window, while the app is .85 of its size. */
const SOFT = .4;
/** How long the shutter is open (ms). */
const OPEN = 27;
/** When the strokes begin to lie as they lay down, not as the picture did. */
const LAID = 500;
/** The fall's highest speed. */
const FASTEST = Math.max(...Array.from({ length: 146 }, (_, i) => falling(i * 8)));
/** One colour on its way to another, for the graphics card. */
const between = (a: string, b: string, p: number) => { const x = rgbOf(a), y = rgbOf(b); return x.map((v, i) => (v + (y[i]! - v) * p) / 255) as [number, number, number]; };

type Look = Pick<View, "W" | "H" | "tint" | "seed">;

/** The paintings for a window of `k` pixels to a CSS pixel. */
class Painting {
  readonly room: Room;
  readonly c: Pal;
  /** It is in the game's own colours. */
  readonly own: boolean;
  /** The middle of the window, on whole pixels. */
  readonly mid: [number, number];
  /** Pixels to a CSS pixel. */
  readonly q: number;
  /** On how many stages it is. */
  shown = 0;
  private readonly seed: number;
  private readonly done = new Map<unknown, unknown>();

  constructor({ W, H, tint, seed }: Look, k: number) {
    this.room = roomOf(W, H); this.c = palette(tint); this.own = !tint; this.seed = seed;
    this.q = Math.min(k, Math.sqrt(MOST / (W * H)));
    this.mid = [Math.round(W / 2 * this.q) / this.q, Math.round(H / 2 * this.q) / this.q];
  }
  private once<V>(what: unknown, make: () => V): V {
    if (!this.done.has(what)) this.done.set(what, make());
    return this.done.get(what) as V;
  }
  private sheet(make: (room: Room, c: Pal, q: number, seed: number) => Sheet): Sheet { return this.once(make, () => make(this.room, this.c, this.q, this.seed)); }
  /** One that is painted in steps. */
  private *steps(what: unknown, make: () => Steps<Sheet>): Steps<Sheet> {
    if (!this.done.has(what)) this.done.set(what, yield* make());
    return this.done.get(what) as Sheet;
  }
  /** The whole painting without the sun, as it stands in the window and a little beyond it. Past the window the night goes on as in a mirror. */
  private *painted(): Steps<Sheet> {
    const { room, room: { W, H, S }, c, q, seed, mid } = this, [x, y] = beyond(W, S);
    return yield* this.steps("painting", function* () {
      const sky = yield* night(room, c, q, seed), silk = yield* tendrils(room, c, q, seed);
      return yield* sheetSteps(-x, -y, W + 2 * x, H + y, q, function* (g) {
        for (const [mx, my, to, up] of [[-1, 1, 0, 0], [-1, 1, 2 * W, 0], [1, -1, 0, 0], [-1, -1, 0, 0], [-1, -1, 2 * W, 0], [1, 1, 0, 0]] as const) { g.save(); g.translate(to, up); g.scale(mx, my); lay(g, sky); g.restore(); yield; }
        g.translate(...mid); lay(g, silk); yield; for (const make of [moons, arch]) { lay(g, make(room, c, q, seed)); yield; }
      }, true);
    });
  }

  /** The first picture. */
  *still(g: G): Steps { lay(g, yield* this.painted()); yield g.canvas; g.save(); g.translate(...this.mid); lay(g, this.sheet(sun)); g.restore(); }

  /** The sun of that picture, and what lies round it, round 0,0. */
  noon(g: G) { lay(g, this.sheet(arch)); lay(g, this.sheet(sun)); }

  /** The canvas it plays on. */
  glass() {
    return this.once(glass, () => {
      const { q, room: { W, H, R } } = this, a0 = BLACK * R / 208, small = this.sheet(sun), painting = atOnce(this.painted()), paint = (make: typeof rim) => this.once(make, () => make(this.c, this.seed));
      const place = { w: Math.round(W * q), h: Math.round(H * q), mid: [this.mid[0] * q, this.mid[1] * q], box: [-painting.x * q, -painting.y * q, painting.c.width, painting.c.height], a0: a0 * q, smallBox: small.w / 2 / a0, most: (DRAWN * R * q) ** 2, wind: WIND } as const;
      const paints = { painting, small, sharp: sun(this.room, this.c, Math.min(6, 700 / small.w), this.seed, false) };
      return glass(place, { ...paints, rim: paint(rim), wall: paint(wall), trail: paint(trail) }) ?? pane(place, paints);
    });
  }
  /** The picture `t` ms after the start. */
  draw(t: number) {
    const { W, H, R } = this.room, { q, c } = this, a0 = BLACK * R / 208 * q, far = Math.log(END * Math.hypot(W, H) / 2 * q / a0), L = far * fall(t), a = a0 * Math.exp(L), was = Math.max(0, t - OPEN);
    const drawn = (at: number) => (DRAWN * R * q * pull(at)) ** 2, near = (at: number) => Math.exp(far * nearer(at));
    // how fast it falls, 1 at its fastest
    const rush = clamp01(falling(t) / FASTEST), size = sizeOf(t), edge = 1 - size, laid = 1.3 * span(t, 330, 566) ** 1.25;
    this.glass().draw({
      a, drawn: [drawn(t), drawn(was)], zoom: [Math.sqrt(near(t)), Math.sqrt(near(was))], nearer: near(t), lean: lean(t), phase: far * turned(t) - WIND * Math.log(a0),
      grown: smooth(span(L, 0, .22)), bare: smooth(span(L, .4, .6)), night: smooth(span(t, 400, 530)), high: between(c.night[0], c.night[0], 0), low: between(c.night[1], c.night[2], .6),
      stream: 1.7 * smooth(span(t, 60, 400)) + 2.6 * smooth(span(t, 330, 480)), laid, over: smooth(span(laid, .5, .8)), since: drawn(LAID), fresh: drawn(LAID),
      lip: smooth(span(L, .1, .6)), spread: 1 + .25 * smooth(span(L, .5, 2.6)), twist: .5 * rush + .9 * smooth(span(L, .5, 3)), spin: 1.3 * pull(t) + .4 * fall(t),
      quiet: smooth(span(t, 270, 460)), hole: between(c.sun[2], this.own ? c.sun[2] : c.bg, smooth(span(t, 600, 760))), open: smooth(span(t, 570, 690)), pool: .2 + .55 * smooth(span(t, 560, 740)),
      app: [W / 2 * q * size, H / 2 * q * size], soft: Math.max(.5, SOFT * Math.min(W, H) / 2 * q * (edge / .15) ** .65), whole: smooth(span(size, .9985, .9998)),
      tail: .3 * Math.sqrt(rush) * smooth(span(t, 520, 640)),
    });
  }
  drop() { (this.done.get(glass) as ReturnType<typeof glass> | undefined)?.drop(); }
}

/** The last painting: the opening that was drawn once unseen and the one that plays are the same. It goes a while after nothing shows it any more. */
let kept: { key: string; it: Painting } | null = null, clean = 0;
const away = () => { if (!kept?.it.shown) kept?.it.drop(); kept = null; };
const later = () => { clearTimeout(clean); clean = window.setTimeout(() => { if (kept?.it.shown) later(); else away(); }, 8000); };
function paintingOf({ W, H, tint, seed }: Look, k: number): Painting {
  const key = JSON.stringify([W, H, tint, seed, k]);
  if (kept?.key !== key) { away(); kept = { key, it: new Painting({ W, H, tint, seed }, k) }; }
  later();
  return kept!.it;
}

/** Before it plays: the loading picture. */
const first = (v: View) => wait(v, (g) => paintingOf(v, g.getTransform().a).still(g), (g) => { paintingOf(v, g.getTransform().a).noon(g); });

const plays = new WeakMap<HTMLElement, (t: number) => void>();

export const intro: Intro = {
  bg: BG,
  ink: INK,
  length: LONG * RATE,
  from: 0,
  first,

  build({ stage, tint, seed, signal }: IntroCtx) {
    const W = innerWidth, H = innerHeight, it = paintingOf({ W, H, tint, seed }, Math.min(2, devicePixelRatio || 1)), { canvas } = it.glass();
    canvas.className = "sp-picture"; canvas.setAttribute("aria-hidden", "true");
    stage.append(canvas);
    it.draw(0);
    it.shown++;
    signal.addEventListener("abort", () => { it.shown--; if (kept?.it !== it) it.drop(); }, { once: true });
    plays.set(stage, (t) => { it.draw(t); });
  },

  play({ stage, app, signal, now }: IntroCtx) {
    const draw = plays.get(stage)!, END = LONG * RATE;
    // the time runs on animations, which the shell can hold, hurry and jump
    const time = stage.animate([{ opacity: 1 }, { opacity: 1 }], { duration: END, fill: "forwards" });
    app.animate(Array.from({ length: 41 }, (_, i) => ({ transform: i === 40 ? "none" : `scale(${sizeOf(i / 40 * LONG)})` })), { duration: END, fill: "backwards" });
    return new Promise<void>((resolve) => {
      let raf = 0, open = false;
      signal.addEventListener("abort", () => { cancelAnimationFrame(raf); resolve(); }, { once: true });
      void time.finished.then(() => resolve(), () => resolve());
      const tick = () => {
        if (signal.aborted) return;
        const t = now();
        // the canvas covers the window by itself until its black opens
        if (open !== t > 0) { open = t > 0; stage.style.background = open ? "transparent" : ""; }
        draw(t / RATE);
        if (t >= END) { resolve(); return; }
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
    });
  },
};
