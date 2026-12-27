// The silver palace: a hill of a building with one twisted spire in its middle, clusters of towers with the sky between them, a
// lone thin tower with a crescent, a dark broken one at the far left, and torn silver paint at its foot. Everything counts from
// the middle of the window's foot, up, in the game's pixels. Owner: SHELL area.
import { fade, seeded, stops, TAU, type G } from "../../draw";
import { mixHex, rgbOf } from "../../tint";
import { clamp01, Dabs, Filling, near, paintSheet, sprung, Strokes, thin, type Dab, type P, type Pal, type Rnd, type Sheet } from "./brush";
import type { Room } from "./night";
import { noise, type Torn } from "./torn";

/** How high the spire's tip is, where its foot is, and how far the palace goes to each side. */
export const TIP = 355;
const FOOT = 268, WIDE = 430;

/** What a tower wears at its top. */
type Roof = "needle" | "cone" | "dome" | "flat" | "crescent";
/** A tower in steps, each `[half its width, up to where]`, the lowest first, and how high its roof goes. */
interface Tower { x: number; from: number; steps: Array<[half: number, up: number]>; roof: Roof; tip: number }
const T = (x: number, from: number, steps: Array<[number, number]>, roof: Roof, tip: number): Tower => ({ x, from, steps, roof, tip });

/** Far ones, low and dark, then the ones that catch the light. */
const DIM: Tower[] = [
  T(-352, 60, [[34, 128], [22, 152], [15, 176]], "flat", 176), T(-322, 60, [[26, 140], [13, 186], [15, 194]], "flat", 194), T(-296, 60, [[22, 118], [9, 142]], "cone", 158),
  T(-232, 70, [[20, 142], [9, 160]], "needle", 192), T(-206, 70, [[18, 158], [7, 174]], "cone", 194), T(-106, 90, [[12, 186], [6, 200]], "needle", 222),
  T(52, 90, [[9, 196], [5, 206]], "needle", 226), T(128, 90, [[14, 178], [7, 190]], "cone", 208), T(222, 80, [[15, 150], [8, 172]], "needle", 196),
  T(330, 60, [[20, 116], [10, 132]], "cone", 150), T(300, 60, [[26, 130]], "flat", 130), T(366, 50, [[18, 92], [8, 104]], "needle", 128),
];
const LIT: Tower[] = [
  // three stepped turrets
  T(-163, 90, [[12, 210], [8, 224]], "needle", 248), T(-143, 90, [[19, 222], [12, 244], [6.5, 262]], "cone", 290), T(-123, 90, [[12, 200], [7, 216]], "needle", 238),
  // the broad one with the dome
  T(-70, 90, [[29, 232], [23, 243], [17, 256]], "dome", 286), T(-95, 90, [[8, 236], [5, 248]], "needle", 268), T(-46, 90, [[8, 228], [5, 242]], "needle", 260),
  // the slim one
  T(94, 90, [[13, 216], [9, 238], [5.5, 258]], "cone", 288), T(80, 90, [[6, 206]], "needle", 226),
  // the group at the right
  T(146, 90, [[13, 210], [9, 224]], "cone", 250), T(164, 90, [[17, 202], [11, 216]], "flat", 216), T(184, 90, [[9, 222], [7, 242], [4, 254]], "cone", 278), T(202, 90, [[11, 188], [6, 200]], "needle", 220),
  T(258, 60, [[21, 128], [13, 152], [7, 178], [4, 206]], "crescent", 244),
];

/** The outline of a tower: walls with a ledge at each step, points on the ledges, and its roof. */
function tower(s: Strokes, { x, from, steps, roof, tip }: Tower, col: string, r: Rnd) {
  let foot = from;
  steps.forEach(([w, up], i) => {
    s.shape(col, [[x - w, -up], [x + w, -up], [x + w, -foot + 1], [x - w, -foot + 1]]);
    s.rect(col, x - w - 1.1, -up - .4, 2 * w + 2.2, 2.4);
    // teeth and points where the next step stands back
    const next = steps[i + 1]?.[0] ?? (roof === "flat" ? 0 : w * .92);
    if (w - next > 2.4) for (const k of [-1, 1]) { const a = x + k * (w - 1.5), h = 7 + 8 * r(); s.shape(col, [[a, -up - h], [a + 1.9, -up + 1], [a - 1.9, -up + 1]]); s.dot(col, a, -up - h, .75); }
    if (roof === "flat" && i === steps.length - 1) for (let a = x - w; a < x + w - 2; a += 4.4) s.rect(col, a, -up - 2.8 - 1.6 * r(), 2.5, 5);
    foot = up;
  });
  const [w, up] = steps.at(-1)!, tall = tip - up;
  if (roof === "needle" || roof === "cone" || roof === "crescent") {
    // the roof's sides draw in, as a cloth hung from its point
    const line = (k: number): P[] => Array.from({ length: 8 }, (_, i) => { const p = i / 7; return [x + k * (w + 1) * (1 - p) ** (roof === "cone" ? 1.5 : 2.1), -up - tall * p] as P; });
    s.shape(col, [...line(-1), ...line(1).reverse()]);
    if (roof === "cone") for (const k of [.3, .58]) s.rect(col, x - w * (1 - k) ** 1.5 - 1, -up - tall * k, 2 * w * (1 - k) ** 1.5 + 2, 1.5);
  }
  if (roof === "dome") {
    s.shape(col, Array.from({ length: 17 }, (_, i) => { const a = Math.PI * (1 + i / 16); return [x + Math.cos(a) * w * .98, -up + Math.sin(a) * tall * .56] as P; }));
    s.shape(col, [[x - 3.6, -up - tall * .5], [x - 2.6, -up - tall * .76], [x, -tip], [x + 2.6, -up - tall * .76], [x + 3.6, -up - tall * .5]]);
  }
  if (roof === "crescent") {
    // the moon on its point, open to the upper right
    const a = 5.6, y = -tip - a + 1, moon = (d: number, dx: number, back: boolean) => Array.from({ length: 21 }, (_, i) => { const t = -.62 + (TAU - .5) * (back ? 1 - i / 20 : i / 20); return [x + dx + Math.cos(t) * d, y - dx * .7 + Math.sin(t) * d] as P; });
    s.shape(col, [...moon(a, 0, false), ...moon(a * .72, 1.5, true)]);
  }
  if (roof !== "flat" && roof !== "crescent") { s.rect(col, x - .45, -tip - 6, .9, 8); s.dot(col, x, -tip - 1.4, 1.15); }
}

/** The spire's side at `up`, counted from its foot: thin at the tip, with a soft swell, 28 across at the foot. */
const spire = (up: number) => { const p = clamp01((up - FOOT) / (TIP - FOOT)); return 1 + 13 * (1 - p) ** 3.2 + 4.6 * (1 - p) ** .8 * Math.min(1, p * 4); };

/** Paint that has come off in a cloud: violet and grey where it's whole, white at its torn edges, brightest high up. */
function cloud(c: Pal, seed: number, k: number): Sheet {
  const w = 2 * (WIDE - 20), h = 196, r = seeded(seed ^ 0x91), n = noise(r, 64), [bright, , grey, violet, blue] = c.silver.map(rgbOf) as Array<[number, number, number]>;
  return paintSheet(-w / 2, -h, w, h, k, (g) => {
    const { width, height } = g.canvas, d = g.createImageData(width, height);
    for (let y = 0, o = 0; y < height; y++) for (let x = 0; x < width; x++, o += 4) {
      const u = (x / width * 2 - 1), v = 1 - y / height, a = x / k, b = y / k;
      // it billows, and what is torn from it lies along the wind
      const bar = .4 + .55 * Math.max(0, v - .42 + .55 * u * u) + 1.1 * Math.max(0, v - .72) + .8 * Math.max(0, Math.abs(u) - .72), wide = .4 * n(a * .021, b * .034) + .3 * n(a * .055 + b * .02, b * .085);
      if (wide + .3 <= bar) continue;
      const e = wide + .19 * n(a * .16, b * .2) + .11 * n(a * .46, b * .5) - bar;
      if (e <= 0) continue;
      const rim = Math.exp(-e * 22), high = clamp01(v * 1.5 - .1 + .5 * (n(a * .012 + 9, b * .02) - .5)), light = clamp01(rim * (.35 + .9 * high) + .5 * high * (n(a * .09, b * .16 + 7) - .3)), deep = clamp01(1.4 * n(a * .03 + 5, b * .04) - .35);
      for (let i = 0; i < 3; i++) { const body = violet![i]! * (1 - deep) + (deep > .5 ? grey![i]! * .45 + blue![i]! * .55 : blue![i]!) * deep; d.data[o + i] = body + (bright![i]! - body) * light; }
      d.data[o + 3] = 255 * Math.min(1, e * 34) * (.5 + .5 * Math.max(light, high * .8)) * Math.min(1, (h - b) / 60 + .1);
    }
    g.putImageData(d, 0, 0);
  });
}

export function palace({ S }: Room, c: Pal, q: number, seed: number, torn: Torn): Sheet {
  const tall = TIP + 12;
  return paintSheet(-WIDE * S, -tall * S, 2 * WIDE * S, tall * S, q, (g) => {
    const r = seeded(seed ^ 0x90), s = new Strokes(), [white, pale, grey, dusk] = c.palace as [string, string, string, string], deep = c.mist[0];
    g.scale(S, S);
    /** The colour goes down over what was just painted. */
    const light = (list: Array<[up: number, col: string, a: number]>) => {
      g.globalCompositeOperation = "source-atop";
      const top = list[0]![0]; g.fillStyle = stops(g.createLinearGradient(0, -top, 0, 0), list.map(([up, col, a]) => [1 - up / top, col, a])); g.fillRect(-WIDE, -tall, 2 * WIDE, tall);
      g.globalCompositeOperation = "source-over";
    };
    for (const t of DIM) tower(s, t, dusk, r);
    s.lay(g);
    // torn where the wind has been at them
    g.save(); torn.onto(g);
    for (const [x, up, n] of [[-322, 196, 7], [-354, 176, 7], [-300, 132, 4], [300, 130, 4]] as const) for (let i = 0; i < n; i++) torn.lay(0, r(), x + 17 * near(r), -up + 13 * near(r), .1 + .12 * r(), dusk);
    g.globalCompositeOperation = "destination-out";
    for (let i = 0; i < 46; i++) { const x = (i % 3 ? -325 : 325) + 46 * near(r); torn.lay(0, r(), x, -(96 + 100 * r()), .06 + .1 * r()); }
    for (let i = 0; i < 26; i++) torn.lay(0, r(), (i % 2 ? -1 : 1) * (398 - 34 * r() ** 2), -(20 + 120 * r()), .3 + .3 * r());
    g.restore();
    light([[230, mixHex(dusk, deep, .2), 1], [180, mixHex(dusk, deep, .5), 1], [110, mixHex(deep, c.sky[2], .3), 1], [0, deep, 1]]);

    g.globalCompositeOperation = "destination-out"; g.fillStyle = stops(g.createLinearGradient(0, -140, 0, -56), [[0, "#000000", 0], [1, "#000000", 1]]); g.fillRect(-WIDE, -140, 2 * WIDE, 140); g.globalCompositeOperation = "source-over";

    // the ones in the light on their own sheet, so theirs doesn't fall on the dark ones
    const lit = paintSheet(-WIDE, -tall, 2 * WIDE, tall, S * q, (h) => {
      for (const t of LIT) tower(s, t, white, r);
      // the great building: its spire, two needles close by, shoulders that widen to the ground, and the buttresses that lean on it
      s.shape(white, [[0, -TIP], ...Array.from({ length: 24 }, (_, i) => { const up = TIP - 2 - (TIP - 2 - FOOT) * i / 23; return [spire(up), -up] as P; }), [17, -262], [21, -240], [29, -214], [42, -186], [52, -150], [52, -60], [-52, -60], [-52, -150], [-42, -186], [-29, -214], [-21, -240], [-17, -262], ...Array.from({ length: 24 }, (_, i) => { const up = FOOT + (TIP - 2 - FOOT) * i / 23; return [-spire(up), -up] as P; })]);
      for (const k of [-1, 1]) {
        const turn = (pts: P[]) => (k < 0 ? pts.map(([x, y]) => [-x, y] as P).reverse() : pts);
        tower(s, T(k * 18, 200, [[5.5, 258], [4, 270]], "needle", 296), white, r);
        tower(s, T(k * 60, 90, [[7.5, 190], [5, 200]], "needle", 224), white, r);
        const bow = (a: number): P[] => Array.from({ length: 12 }, (_, i) => { const p = i / 11; return [21 + 38 * p, -(246 - a) + 62 * p ** .62] as P; });
        s.shape(white, turn([...bow(0), ...bow(5.5).reverse()]));
        s.shape(white, turn([[26, -196], [60, -178], [104, -172], [140, -166], [176, -158], [206, -150], [206, -60], [26, -60]]));
      }
      for (let i = 0; i < 46; i++) { const x = 205 * near(r), up = 168 + 20 * r() - Math.abs(x) * .1, w = 2.5 + 5 * r(); s.shape(white, [[x, -up - w * (1.2 + 2.6 * r())], [x + w, -up], [x + w, -90], [x - w, -90], [x - w, -up]]); }
      s.lay(h);
      h.globalCompositeOperation = "source-atop";
      h.fillStyle = stops(h.createLinearGradient(0, -TIP, 0, -60), [[0, white, 1], [.29, white, 1], [.4, pale, 1], [.56, grey, 1], [.74, dusk, 1], [1, deep, 1]]);
      h.fillRect(-WIDE, -tall, 2 * WIDE, tall);
      // brushed down the walls, light on their left side, windows as small dark slots, arches in the big one
      const wall = new Dabs([[white, white, pale], [pale, white, grey], [grey, pale, dusk], [dusk, grey, deep]]), strokes: Dab[] = [];
      for (let i = 0; i < 900; i++) { const up = 90 + 180 * r() ** 1.2, high = clamp01((up - 110) / 150); strokes.push({ at: 0, row: Math.max(0, Math.min(3, Math.floor(3.2 - 3 * high + 1.6 * near(r)))), x: 225 * near(r), y: -up, long: 10 + 26 * r(), wide: 1.4 + 3.4 * r(), turn: TAU / 4 + .05 * near(r), shape: r(), a: .34 + .3 * r() }); }
      wall.lay(h, strokes);
      const slot = fade(dusk, .75), edge = fade(white, .7), bows = fade(pale, .5);
      for (const { x, from, steps } of LIT) steps.forEach(([w, up], i) => {
        const low = Math.max(i ? steps[i - 1]![1] : from, up - 62);
        s.rect(edge, x - w + .4, -up + 2, 1.1, up - low); s.rect(fade(dusk, .3), x + w * .35, -up + 2, w * .65, up - low);
        for (let y = -up + 6; y < -low - 5; y += 8.5) for (let a = -w + 3.4; a < w - 2; a += 4.6) if (r() < .55) s.rect(slot, x + a, y, 1.3, 3.6);
      });
      for (const w of [33, 25, 17, 9]) s.hair(bows, 1.1, Array.from({ length: 21 }, (_, i) => { const a = Math.PI * i / 20; return [Math.cos(a) * w, -96 - Math.sin(a) * w * 2.7] as P; }));
      for (const k of [-1, 1]) for (const w of [40, 30, 20]) s.hair(fade(pale, .32), 1.2, Array.from({ length: 21 }, (_, i) => { const a = Math.PI * i / 20; return [k * 118 + Math.cos(a) * w * 1.7, -92 - Math.sin(a) * w] as P; }));
      s.lay(h);
      // the weather has eaten its edges
      h.globalCompositeOperation = "destination-out";
      for (let i = 0; i < 420; i++) { const x = 270 * near(r), up = 96 + 120 * r() ** 1.6; s.touch("rgba(0, 0, 0, .5)", x, -up, 1.5 + 5 * r(), .8 + 2.2 * r(), TAU / 4 + .5 * near(r), r); }
      s.lay(h);
      h.fillStyle = stops(h.createLinearGradient(0, -168, 0, -84), [[0, "#000000", 0], [.55, "#000000", .3], [1, "#000000", .8]]); h.fillRect(-WIDE, -168, 2 * WIDE, 168);
    });
    g.drawImage(lit.c, lit.x, lit.y, lit.w, lit.h);

    // the foot: torn silver and violet paint, light along its edges, and streaks that run down from it
    const [bright, , , violet] = c.silver as [string, string, string, string], from = cloud(c, seed, Math.min(1, S * q * .55));
    g.drawImage(from.c, from.x, from.y, from.w, from.h);
    g.save(); torn.onto(g);
    for (let i = 0; i < 60; i++) { const u = 1.35 * near(r); g.globalAlpha = .8; torn.lay(1, r(), u * 285, -(132 - 60 * u * u + 56 * near(r)), .2 + .3 * r(), i % 3 ? bright : mixHex(violet, bright, .5)); }
    g.restore();
    const run = thin([bright, violet, grey], .4);
    for (let i = 0; i < 90; i++) { const x = 360 * near(r) * 1.2; s.touch(run[i % 3]!, x, -(16 + 90 * r()), 12 + 40 * r(), .8 + 2 * r(), TAU / 4, r); }
    s.lay(g);
    // the mist takes it
    g.globalCompositeOperation = "destination-out";
    g.fillStyle = stops(g.createLinearGradient(0, -100, 0, 0), [[0, "#000000", 0], [.5, "#000000", .25], [1, "#000000", 1]]); g.fillRect(-WIDE, -100, 2 * WIDE, 101);
    for (const k of [-1, 1]) { g.fillStyle = stops(g.createLinearGradient(k * WIDE, 0, k * (WIDE - 70), 0), [[0, "#000000", 1], [1, "#000000", 0]]); g.fillRect(k < 0 ? -WIDE : WIDE - 70, -tall, 70, tall); }
  });
}

/** The twist of the spire: three strands that wind up round it from its foot and fade toward the tip. */
export function twist({ S }: Room, c: Pal, q: number): Filling {
  const [, , , dusk] = c.palace as [string, string, string, string], line = mixHex(dusk, c.sky[0], .35), n = 60;
  return new Filling(paintSheet(-20 * S, -(TIP + 2) * S, 40 * S, (TIP - FOOT + 16) * S, q, (g) => g.scale(S, S)), (g, from, to) => {
    g.lineCap = "round";
    for (let i = Math.floor(from * n); i < Math.min(n, Math.floor(to * n)); i++) for (let k = 0; k < 3; k++) {
      const at = (e: number): [number, number, number] => { const p = (i + e) / n, up = FOOT - 8 + (TIP - FOOT - 6) * p, a = p * 8.4 + k * TAU / 3; return [Math.sin(a) * spire(up) * .97, -up + Math.cos(a) * 1.6, Math.cos(a)]; };
      const [x, y, front] = at(0), [x1, y1] = at(1);
      if (front < -.05) continue;
      g.strokeStyle = fade(line, .85 * (1 - (i / n) ** 1.6)); g.lineWidth = 1.5 * (1 - .55 * i / n);
      g.beginPath(); g.moveTo(x, y); g.lineTo(x1, y1); g.stroke();
    }
  });
}

/** How far over the window's foot the silver lands: the palace grows out of there. */
export const GROUND = 118;
/** Where the palace is cut into pillars: at the gaps between its towers. */
const CUTS = [-WIDE, -386, -338, -309, -274, -250, -219, -184, -156, -129, -103, -57, -33, 0, 33, 71, 107, 131, 157, 178, 213, 235, 280, 318, 350, WIDE];
/** The palace shooting up out of the place the silver hit, `e` ms after it: pillar by pillar, the middle first and the outer ones right after, each a
 *  little too high before it stands. `g` counts from that place. `under`: from where on down nobody sees it. */
export function spring(g: G, of: Sheet, P: number, e: number, under: number) {
  const q = of.c.width / of.w, tall = of.h, base = GROUND * P;
  if (e > 170) { const h = Math.min(tall, under - of.y - base); if (h > 0) g.drawImage(of.c, 0, 0, of.c.width, h * q, of.x, of.y + base, of.w, h); return; }
  for (let i = 0; i < CUTS.length - 1; i++) {
    const from = Math.round((CUTS[i]! * P - of.x) * q), to = Math.round((CUTS[i + 1]! * P - of.x) * q), mid = Math.abs(CUTS[i]! + CUTS[i + 1]!) / 2, up = sprung((e - 2 - 46 * Math.min(1, mid / 360) - 7 * ((i * .618) % 1)) / 25, 1, .55);
    if (up <= 0 || to <= from) continue;
    const top = (of.y + base) * up, h = tall * up, part = Math.min(1, (under - top) / h);
    if (part > 0) g.drawImage(of.c, from, 0, to - from, of.c.height * part, of.x + from / q, top, (to - from) / q, h * part);
  }
}
