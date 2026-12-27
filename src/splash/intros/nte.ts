// Neverness to Everness' opening, after what the game shows when it starts: on pure black a white mark (gachamod's own) in the
// middle of dark brush arcs, then the title's view from beside a glass tower over the city by the sea. While gachamod loads the arcs turn,
// each at its own pace and wide ones out to the window's edges, and the mark opens a little and closes. From there it's one flight. The
// arcs come closer and open like an iris, the city comes out of the black behind them, the viewer leaves the tower, dives to the main
// street and along it to the big screen on the corner house at its end, seen from the side, and swings round in front of it. The
// app is what that screen shows, in the city's own perspective, until its glass is the window.
// nte/lens.ts draws the city (WebGL) from nte/world.ts, nte/tiles.ts, nte/sky.ts and nte/light.ts, all of it painted by code, as
// seen on the way in nte/flight.ts. The mark, the arcs and the black round the iris are on a canvas over it. Where no graphics card can draw the city the iris opens on
// the app. In another theme it takes that theme's ground, ink and colour. Owner: SHELL area.
import { atOnce, fade, layAt, plate, seeded, TAU, type G, type Steps } from "../draw";
import { mixHex } from "../tint";
import type { First, Intro, IntroCtx, IntroTint, Layer, View } from "../types";
import { near, onScreen, poseAt } from "./nte/flight";
import { DAY, lightAt, NIGHT } from "./nte/light";
import { Lens } from "./nte/lens";

const BG = "#000000";
const INK = "#f7f7f9";
const SANS = `"Figtree", "Manrope", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;

/** By its own timings, in ms: the shell plays it a quarter faster. */
const END = 1460;
/** Until then something of the mark or the black round it shows, as a part of the whole. */
const LIDDED = .42;

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
const smooth = (p: number) => p * p * (3 - 2 * p);
const span = (x: number, a: number, b: number) => clamp01((x - a) / (b - a));

// ── the mark and what turns round it ──

interface Paint { bg: string; ink: string; arc: string; disc: string; line: string }
const paint = (tint: IntroTint | null): Paint => tint
  ? { bg: tint.bg, ink: tint.ink, arc: mixHex(tint.bg, tint.ink, .24), disc: mixHex(tint.bg, tint.ink, .1), line: mixHex(tint.bg, tint.ink, .3) }
  : { bg: BG, ink: INK, arc: "#37373a", disc: "#1a1a1c", line: "#454549" };

/** One stroke of a dry brush along a circle: thick in the first half, thin at its end, where it falls apart into hairs. */
function stroke(r: number, from: number, sweep: number, wide: number, seed: number): Path2D {
  const p = new Path2D(), rnd = seeded(seed), n = 56, rough = Array.from({ length: n + 1 }, () => rnd() - .5);
  const at = (u: number, off: number): [number, number] => { const a = from + sweep * u; return [Math.cos(a) * (r + off), Math.sin(a) * (r + off)]; };
  const body = (u: number) => wide * Math.min(1, u * 9) ** .6 * (1 - u) ** .55;
  for (let i = 0; i <= n; i++) p.lineTo(...at(i / n, body(i / n) * .5 + rough[i]! * wide * .06));
  for (let i = n; i >= 0; i--) p.lineTo(...at(i / n, -body(i / n) * .5 - rough[n - i]! * wide * .1));
  p.closePath();
  for (let k = 0; k < 3; k++) {
    const off = (k - 1) * wide * .36, a = .5 + rnd() * .16, b = 1 + rnd() * .1, w = wide * (.04 + rnd() * .05);
    for (let i = 0; i <= 20; i++) { const u = a + (b - a) * i / 20, [x, y] = at(u, off * (1.1 - .5 * u) + w * Math.sin(i / 20 * Math.PI)); if (i) p.lineTo(x, y); else p.moveTo(x, y); }
    for (let i = 20; i >= 0; i--) p.lineTo(...at(a + (b - a) * i / 20, off * (1.1 - .5 * (a + (b - a) * i / 20)) - w * Math.sin(i / 20 * Math.PI)));
    p.closePath();
  }
  return p;
}
/** The same brush drawn wide, hair by hair: each begins and ends in its own place, and towards the end it only touches the paper now and then. */
function* sweepOf(g: G, r: number, from: number, sweep: number, wide: number, hairs: number, seed: number, color: string): Steps {
  const rnd = seeded(seed), back = sweep < 0;
  g.strokeStyle = color;
  for (let i = 0; i < hairs; i++) {
    const v = i / (hairs - 1) * 2 - 1, body = 1 - Math.abs(v) ** 3, far = r + v * wide / 2, a = from + sweep * ((1 - body) * .1 + rnd() * .03), long = sweep * (.5 + .45 * body * rnd() ** .5 + rnd() * .05);
    const piece = (p: number, q: number) => { g.beginPath(); g.arc(0, 0, far, a + long * p, a + long * Math.min(1, q), back); g.stroke(); };
    g.globalAlpha = .4 + .6 * rnd(); g.lineWidth = wide / hairs * (.7 + rnd() * 1.1);
    let at = .42 + rnd() * .25;
    piece(0, at);
    while (at < .97) { at += .008 + rnd() * .05; const on = .015 + rnd() * .12; if (at < 1) piece(at, at + on); at += on; }
    if (i % 6 === 5) yield;
  }
  g.globalAlpha = 1;
}

/** What goes round the mark. All lengths count in the mark's own radius (`reach`), 0,0 is its middle. `half`: how far it goes. `turn`: seconds
 *  for one turn while gachamod loads, below 0 against the clock. `speed`: how fast it comes closer as the opening begins (what is nearer
 *  passes sooner), `spin`: how far it turns then. */
interface Round { half: number; turn: number; speed: number; spin: number; draw(g: G): Steps | void }
let strokes: { outer: Path2D[]; inner: Path2D[] } | null = null;
const nearest = () => (strokes ??= { outer: [stroke(.95, -2.86, 1.92, .1, 3), stroke(.95, .28, 1.92, .1, 8)], inner: [stroke(.745, 4, -1.5, .075, 5), stroke(.745, 4 + Math.PI, -1.5, .075, 12)] });
/** The farthest first. The wide ones reach past the window's edges. */
function roundsOf(c: Paint): Round[] {
  const dark = (a: number) => mixHex(c.bg, c.arc, a);
  const wide = (r: number, thick: number, hairs: number, tone: number, turn: number, speed: number, strokes: Array<[from: number, sweep: number, off: number]>): Round => ({
    half: r + thick, turn, speed, spin: Math.sign(turn) * 1.1,
    // the thick end goes ahead
    *draw(g) { for (const [i, [from, sweep, off]] of strokes.entries()) yield* sweepOf(g, r + off, from, -Math.sign(turn) * sweep, thick, hairs, Math.round(r * 100) + i * 7, dark(tone)); },
  });
  const line = (r: number, from: number, sweep: number, turn: number, speed: number, tone: string, dot: number): Round => ({
    half: r + .08, turn, speed, spin: Math.sign(turn) * 1.4,
    draw(g) {
      g.lineWidth = .012; g.strokeStyle = tone; g.beginPath(); g.arc(0, 0, r, from, from + sweep); g.stroke();
      if (dot) { const a = turn > 0 ? from + sweep : from; g.fillStyle = c.line; g.beginPath(); g.arc(Math.cos(a) * r, Math.sin(a) * r, dot, 0, TAU); g.fill(); }
    },
  });
  return [
    wide(5.15, .62, 46, .46, 64, 1.9, [[.2, 1.05, 0], [2.5, .7, .1], [3.75, 1.2, -.05], [5.5, .55, .12]]),
    wide(3.55, .4, 34, .62, -44, 1.76, [[-.5, 1.25, 0], [1.75, .8, .06], [3.1, 1.35, -.04]]),
    line(2.78, 1.1, 2.5, 30, 1.68, dark(.8), .03),
    wide(2.2, .22, 22, .82, 27, 1.62, [[.35, 1.15, 0], [2.7, 1.5, .02], [5.1, .7, -.03]]),
    line(1.62, 3.4, 1.9, -19, 1.56, dark(.9), .026),
    { half: 1.03, turn: -13, speed: 1.5, spin: -1.5, draw(g) { g.fillStyle = c.arc; for (const p of nearest().outer) g.fill(p); } },
    { half: .82, turn: 9, speed: 1.24, spin: 2.6, draw(g) { g.fillStyle = c.arc; for (const p of nearest().inner) g.fill(p); } },
    { half: .63, turn: -6, speed: 1.08, spin: -1.4, draw(g) { g.lineWidth = .012; g.strokeStyle = c.line; for (const [a, b] of [[-.4, 4.6], [4.9, 5.7]] as const) { g.beginPath(); g.arc(0, 0, .6, a, b); g.stroke(); } } },
  ];
}
function* none(): Steps {}
/** Those of one look, each a picture of its own at the window's size: the opening turns and scales them. */
let drawn: { key: string; rounds: Array<Round & { pic: HTMLCanvasElement }> } | null = null;
function picturesOf(c: Paint, px: number) {
  const key = `${c.bg}${c.ink}${px}`;
  if (drawn?.key !== key) drawn = { key, rounds: roundsOf(c).map((r) => { const pic = document.createElement("canvas"), g = pic.getContext("2d")!; pic.width = pic.height = Math.ceil(2 * r.half * px); g.translate(pic.width / 2, pic.width / 2); g.scale(px, px); atOnce(r.draw(g) ?? none()); return { ...r, pic }; }) };
  return drawn.rounds;
}

/** One unit of the mark, 156 of which go across it. */
const M = .0061;
/** While gachamod loads the mark opens a little and closes again, over so many seconds, and light comes out of it. */
const LIFTS = 3.4, UP = [-2.5, -11] as const, DOWN = [.5, 7] as const;
/** The halves of gachamod's capsule in one colour, its middle at 0,0. `open`: how far they have moved apart. */
function upper(g: G, c: Paint, open: number) {
  g.save(); g.translate(0, -open * 34); g.translate(-9.97, -29.74); g.rotate(-.4355 - open * .5);
  g.fillStyle = c.line; g.beginPath(); g.ellipse(0, 0, 77, 21.4, 0, 0, TAU); g.fill();
  g.fillStyle = c.ink; g.beginPath(); g.arc(0, 0, 78, Math.PI, 0); g.ellipse(0, 0, 78, 21.4, 0, 0, Math.PI, true); g.fill();
  g.restore();
}
function lower(g: G, c: Paint, open: number) {
  g.save(); g.translate(0, 16 + open * 46);
  g.fillStyle = c.line; g.beginPath(); g.ellipse(0, 0, 77, 12, 0, 0, TAU); g.fill();
  g.fillStyle = c.ink; g.beginPath(); g.arc(0, 0, 78, 0, Math.PI); g.ellipse(0, 0, 78, 12, 0, Math.PI, 0, true); g.fill();
  g.restore();
}
/** The light between them. */
function glow(g: G, c: Paint) {
  g.save(); g.translate(8, -4); g.rotate(-.2); g.scale(1, .42);
  const l = g.createRadialGradient(0, 0, 0, 0, 0, 104); l.addColorStop(0, fade(c.ink, .95)); l.addColorStop(.45, fade(c.ink, .5)); l.addColorStop(.75, fade(c.ink, .14)); l.addColorStop(1, fade(c.ink, 0));
  g.fillStyle = l; g.beginPath(); g.arc(0, 0, 104, 0, TAU); g.fill(); g.restore();
}
/** Its star. */
function star(g: G, x: number, y: number, r: number, color: string) {
  const q = r * .14;
  g.fillStyle = color; g.beginPath(); g.moveTo(x, y - r); g.quadraticCurveTo(x + q, y - q, x + r, y); g.quadraticCurveTo(x + q, y + q, x, y + r); g.quadraticCurveTo(x - q, y + q, x - r, y); g.quadraticCurveTo(x - q, y - q, x, y - r); g.fill();
}
const STAR = { x: 40, y: -8.2, r: 21 } as const, SMALL = { x: 77, y: -36, r: 8, breath: 2.3, at: .5 } as const;

/** Half the width of the mark with the arcs next to it. */
const reach = (W: number, H: number) => Math.min(W * .082, H * .135);

/** The black with the mark on it at `x`, after `s` seconds of waiting, and the hole in it that opens on the city. `px`: the canvas' pixels to
 *  one of the window. `stay`: how long the star is there. */
function lid(g: G, W: number, H: number, px: number, c: Paint, x: number, s: number, stay = LIDDED) {
  const R = reach(W, H), way = 3 * (x / .185) ** 2, k = (speed: number) => Math.exp(way * speed);
  g.save(); g.translate(W / 2, H / 2);
  const disc = R * .53 * k(1), hole = disc * smooth(clamp01(x / .11)) * .985, corner = Math.hypot(W, H) / 2;
  if (hole < corner * 1.3) {
    // the hole has five sides that round off as it opens, like a shutter's, and turns
    const turn = x * 11, side = .16 * (1 - span(x, .03, .17));
    g.beginPath(); g.rect(-W / 2 - 1, -H / 2 - 1, W + 2, H + 2);
    if (hole > .3) {
      for (let i = 0; i < 90; i++) {
        const a = i / 90 * TAU, b = ((a - turn) % (TAU / 5) + TAU) % (TAU / 5) - TAU / 10, r = hole * (1 - side + side / Math.cos(b) * .9);
        if (i) g.lineTo(Math.cos(a) * r, Math.sin(a) * r); else g.moveTo(Math.cos(a) * r, Math.sin(a) * r);
      }
      g.closePath();
    }
    g.fillStyle = c.bg; g.fill("evenodd");
    // the disc is what is left of it round the hole
    if (disc < corner * 1.3) { g.beginPath(); g.arc(0, 0, disc, 0, TAU); if (hole > .3) g.arc(0, 0, Math.min(disc, hole * 1.01), 0, TAU, true); g.fillStyle = c.disc; g.fill(); }
  }
  for (const { half, turn, speed, spin, pic } of picturesOf(c, R * px)) {
    const near = R * k(speed);
    if (near * half * .7 > corner * (half > 2 ? 2.4 : 1)) continue;
    g.save(); g.rotate(layAt({ turn }, s).angle + spin * (x / .2) ** 1.7); g.scale(near, near); g.drawImage(pic, -half, -half, 2 * half, 2 * half); g.restore();
  }
  // the mark is nearest but one: its halves part, and it's gone before it's large
  const m = k(1.36), seen = 1 - smooth(clamp01((m - 1) / 1.9)), open = clamp01((m - 1) / 2), lift = layAt({ drift: [0, 1, LIFTS] }, s).y;
  if (seen > 0) {
    const u = R * M * m, half = (by: readonly [number, number], f: () => void) => { g.save(); g.scale(u, u); g.translate(by[0] * lift, by[1] * lift); f(); g.restore(); };
    g.save(); g.globalAlpha = seen * lift; g.scale(u, u); glow(g, c); g.restore();
    g.save(); g.globalAlpha = seen; half(DOWN, () => lower(g, c, open)); half(UP, () => upper(g, c, open)); g.restore();
  }
  // its star stays: the light at the end of the street
  const to = smooth(clamp01(x / .125)), lit = 1 - smooth(span(x, stay / 2, stay));
  if (lit > 0) {
    const u = R * M;
    g.globalAlpha = lit; star(g, STAR.x * u * (1 - to), STAR.y * u * (1 - to), STAR.r * u * (1 + .35 * to), c.ink);
    if (x < .1) { g.globalAlpha = (1 - x / .1) * layAt(SMALL, s).a; star(g, SMALL.x * u, SMALL.y * u, SMALL.r * u, c.ink); }
  }
  g.restore();
}

/** Before it plays: the mark on black, and round it the arcs turn, the mark opens and closes, small stars come and go. The ring runs round it,
 *  with the name over it and the tip under it. */
function first({ W, H, u, tint, seed }: View): First {
  const c = paint(tint), R = reach(W, H), r = R / u, round = r + 17, m = R * M, rnd = seeded(seed);
  /** Its box round (x, y), which is so many pixels off the window's middle. */
  const box = (half: number, x = 0, y = 0) => ({ x: W / 2 + x - half, y: H / 2 + y - half, w: 2 * half, h: 2 * half });
  const at = (g: G, by: number, x = 0, y = 0) => { g.translate(W / 2 + x, H / 2 + y); g.scale(by, by); };
  const small: Layer[] = [[-4.9, -2.1], [-3.3, .9], [-2.5, -1.5], [2.6, 1.05], [3.1, -1.9], [4.4, .4], [5.2, -2.6], [-4.3, 2.7], [3.9, 2.6]].map(([x, y]) => {
    const size = R * (.055 + rnd() * .06), px = x! * R * .98, py = y! * R * .98;
    return { ...box(size + 1, px, py), breath: 2.6 + rnd() * 1.8, share: .5, at: rnd(), draw(g: G) { at(g, 1, px, py); star(g, 0, 0, size, c.ink); } };
  });
  return {
    bg: c.bg,
    scene(g) { g.fillStyle = c.bg; g.fillRect(0, 0, W, H); g.fillStyle = c.disc; g.beginPath(); g.arc(W / 2, H / 2, R * .53, 0, TAU); g.fill(); },
    layers: [
      ...roundsOf(c).map(({ half, turn, draw }): Layer => ({ ...box(half * R), turn, stands: true, draw(g) { at(g, R); return draw(g); } })),
      { ...box(108 * m), breath: LIFTS, stands: true, draw(g) { at(g, m); glow(g, c); } },
      { ...box(96 * m), drift: [DOWN[0] * m, DOWN[1] * m, LIFTS], stands: true, draw(g) { at(g, m); lower(g, c, 0); } },
      { ...box(112 * m), drift: [UP[0] * m, UP[1] * m, LIFTS], stands: true, draw(g) { at(g, m); upper(g, c, 0); } },
      { ...box((STAR.r + 3) * m, STAR.x * m, STAR.y * m), stands: true, draw(g) { at(g, m, STAR.x * m, STAR.y * m); star(g, 0, 0, STAR.r, c.ink); } },
      { ...box((SMALL.r + 2) * m, SMALL.x * m, SMALL.y * m), breath: SMALL.breath, at: SMALL.at, stands: true, draw(g) { at(g, m, SMALL.x * m, SMALL.y * m); star(g, 0, 0, SMALL.r, c.ink); } },
      ...small,
    ],
    ring: { r: round, w: 1.6, color: c.ink, rest: .13, turn: 1.6 },
    name: { font: ["italic 800", 33, SANS], ink: c.ink, y: -round - 36 },
    tip: { font: ["500", 16.5, SANS], ink: fade(c.ink, .88), y: round + 42, lead: 28 },
    icon: { size: 17, ink: fade(c.ink, .75), at: "tip" },
    key: { font: ["700", 12, SANS], ink: tint ? tint.bg : "#1b1b1d", h: 20, pad: 8, plate(g, x, y, w, h) { plate(g, x, y, w, h, h / 2, tint ? tint.ink : "#e3e3e5"); } },
  };
}

// ── playing it ──

/** The city as it was last built: the opening that was drawn once unseen and the one that plays are the same. */
let kept: { key: string; lens: Lens | null } | null = null, clean = 0;
function lensOf(W: number, H: number, k: number, tint: IntroTint | null): Lens | null {
  // the game shows its title by day, at dusk and at night: here the clock picks. On a light ground the city is a drawing by day
  const light = tint ? (tint.light ? DAY : NIGHT) : lightAt(new Date().getHours()), key = JSON.stringify([W, H, k, tint, light.stars, light.lit]);
  if (kept?.key !== key) { kept?.lens?.close(); kept = { key, lens: Lens.open(W, H, k, light, tint, poseAt(near(0))) }; }
  clearTimeout(clean);
  return kept.lens;
}
/** Soon after an opening nothing needs it any more. */
const letGo = () => { clearTimeout(clean); clean = window.setTimeout(() => { kept?.lens?.close(); kept = null; }, 8000); };

export const intro: Intro = {
  bg: BG,
  ink: INK,
  length: END,
  from: 0,
  first,

  play({ stage, app, tint, signal, now, waited }: IntroCtx) {
    const W = stage.clientWidth, H = stage.clientHeight, k = Math.min(2, window.devicePixelRatio || 1), c = paint(tint), lens = lensOf(W, H, k, tint);
    const over = document.createElement("canvas");
    over.setAttribute("aria-hidden", "true"); over.className = "nte-lid";
    over.width = Math.round(W * k); over.height = Math.round(H * k);
    const g = over.getContext("2d")!;
    if (lens) { lens.canvas.className = "nte-city"; stage.append(lens.canvas); }
    stage.append(over);
    // the time runs on an animation, which the shell can hold, hurry and jump
    const time = stage.animate([{ opacity: 1 }, { opacity: 1 }], { duration: END, fill: "forwards" });
    const FRAME = 1000 / 60 * 1.25;

    // the app lies on the screen's glass, put there with each picture of the city. The outline, which nothing shows, keeps that off
    // the thread the browser moves pictures on by itself: it would run a frame ahead of the canvas. Its picture is made once, at
    // its full size
    app.style.willChange = "transform";
    const place = app.animate([], { duration: END, fill: "both" }).effect as KeyframeEffect;

    const draw = (t: number) => {
      const x = clamp01(t / END), pose = poseAt(near(x));
      const lies = x === 1 ? "none" : lens ? onScreen(pose, W, H) : `scale(${1 - .14 * (1 - clamp01(x / .8)) ** 3})`;
      place.setKeyframes({ transform: [lies, lies], outlineOffset: ["0px", "0px"] });
      const lidded = x < LIDDED;
      over.style.display = lidded ? "" : "none";
      if (lidded) { g.setTransform(k, 0, 0, k, 0, 0); g.clearRect(0, 0, W, H); lid(g, W, H, k, c, x, waited(), lens ? LIDDED : .2); }
      if (lens) lens.canvas.style.display = x === 1 ? "none" : "";
      if (!lens || x === 1) return;
      // a picture is open for a part of a frame: short over the city, all of it in the dive, so the lamps are one line, and short
      // again as the screen is near
      const was = poseAt(near(Math.max(0, x - FRAME / END * (.12 + .88 * smooth(span(x, .2, .42)) - .6 * smooth(span(x, .52, .7))))));
      lens.draw({ now: pose, was, soft: .014 * (1 - smooth(span(x, .05, .235))), open: smooth(span(x, .02, .2)), ring: t / 900, veil: 1 - smooth(span(x, .2, .5)) });
    };

    return new Promise<void>((resolve) => {
      let raf = 0, shown = 0;
      signal.addEventListener("abort", () => { cancelAnimationFrame(raf); letGo(); resolve(); }, { once: true });
      void time.finished.then(() => resolve(), () => resolve());
      const tick = () => {
        if (signal.aborted) return;
        const t = now();
        // from here the canvases are all there is of the black
        stage.style.background = t > 0 ? "transparent" : "";
        // while the shell holds it only what turned on the first screen goes on
        if (t !== shown || t <= 0) { shown = t; draw(t); }
        if (t >= END) { resolve(); return; }
        raf = requestAnimationFrame(tick);
      };
      draw(0);
      raf = requestAnimationFrame(tick);
    });
  },
};
