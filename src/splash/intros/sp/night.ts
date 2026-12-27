// The game's loading picture, painted new: a black sun with an arch of light over it and a line of light through it, in a
// circle of moons, silver tendrils from the sides, and a city in little coloured tiles that ends in the dark. The night with its
// city is one sheet. What the sun draws in is here in pieces that can go: each tendril straightened out, each moon, each light, the
// arch, and the sun. Owner: SHELL area.
import { fade, seeded, stops, TAU, type G, type Steps } from "../../draw";
import { mixHex } from "../../tint";
import { clamp01, curl, Dabs, near, on, paintSheet, pick, sheetSteps, Strokes, thin, wash, way, type Dab, type P, type Pal, type Rnd, type Sheet } from "./brush";

/** The window as the loading picture lies in it: `S` CSS pixels to one of the game's (1280 x 720), `R` how far the moons are
 *  from the sun, which is in the window's middle. */
export interface Room { W: number; H: number; S: number; R: number }
export const roomOf = (W: number, H: number): Room => ({ W, H, S: Math.max(W / 1280, H / 720), R: Math.min(W * 208 / 1280, H * .27) });
/** The small sun's radius for moons at `R`. */
export const SMALL = 33 / 208;

/** A tile of the city: a square of colour with one of the patterns the old painters put in theirs. */
export function tile(s: Strokes, x: number, y: number, w: number, h: number, base: string, marks: string[], r: Rnd) {
  s.rect(base, x, y, w - .6, h - .6);
  const kind = r(), m = pick(marks, r), n = pick(marks, r), d = Math.min(w, h);
  if (kind < .17) { // a square in a square
    s.rect(m, x + w * .18, y + h * .18, w * .64, h * .64); s.rect(n, x + w * .34, y + h * .34, w * .32, h * .32);
  } else if (kind < .36) { // triangles
    const down = r() < .5, half = r() < .4 ? 2 : 1;
    for (let i = 0; i < half; i++) {
      const a = x + (w / half) * i, b = a + w / half - .6;
      s.shape(m, down ? [[a, y], [b, y], [(a + b) / 2, y + h * .92]] : [[(a + b) / 2, y + h * .08], [b, y + h - .6], [a, y + h - .6]]);
    }
  } else if (kind < .46) { // a disc, cut in two
    s.dot(m, x + w / 2, y + h / 2, d * .38); s.rect(base, x + w / 2 - d * .03, y + h / 2 - d * .4, d * .06, d * .8);
  } else if (kind < .62) { // stripes
    for (let a = x + w * .14; a < x + w * .88; a += 2.6 + w * .07) s.rect(m, a, y + h * .1, 1, h * .78);
  } else if (kind < .7) { // a chequer
    const k = d / 4; for (let i = 0; i < 4; i++) for (let j = i % 2; j < 4; j += 2) s.rect(m, x + i * k, y + j * k, k, k);
  } else if (kind < .78) { // a zigzag
    const pts: P[] = Array.from({ length: 7 }, (_, i) => [x + w * (.08 + i * .14), y + h * (i % 2 ? .35 : .65)] as P);
    s.hair(m, 1.1, pts);
  } else if (kind < .86) s.hair(m, 1, curl(x + w / 2, y + h / 2, d * .36, 2, r() * TAU));
}

/** What can light up in the night: tiles of the city (`a`: how strongly each is painted) and stars, in CSS pixels from the window's corner. */
export interface Seen { tiles: Array<{ x: number; y: number; w: number; h: number; a: number }>; stars: P[] }
/** The sky and the city. */
export function* night({ W, H, S }: Room, c: Pal, q: number, seed: number, seen?: Seen): Steps<Sheet> {
  return yield* sheetSteps(0, 0, W, H, q, function* (g) {
    const r = seeded(seed ^ 0x51), cx = W / 2, [top, mid, low] = c.night, s = new Strokes();
    wash(g, q, [0, 0, W, H], true, [[0, top, 1], [.2, top, 1], [.47, mid, 1], [.7, low, 1], [1, mid, 1]]);
    yield;

    // the paint of it: broad upright strokes with their bristles, brighter toward the city, olive where the city is
    const paint = new Dabs([[c.patch, mixHex(c.patch, low, .5), low], [low, c.patch, mid], [top, mid, top], [mixHex(c.ochre[2]!, low, .3), c.ochre[1]!, mid]]), broad: Dab[] = [];
    for (let i = 0; i < 90; i++) {
      const y = H * (.14 + .8 * r() ** .7), olive = y > H * .8 && r() < .3;
      broad.push({ at: 0, row: olive ? 3 : y > .42 * H || r() < .4 ? Math.floor(2 * r()) : 2, x: r() * W, y, long: (90 + 170 * r()) * S, wide: (16 + 34 * r()) * S, turn: TAU / 4 + .03 * near(r), shape: r(), a: olive ? .1 : .07 + .1 * r() });
    }
    yield;
    while (broad.length) { paint.lay(g, broad.splice(0, 15)); yield; }
    // a few faint spirals and squares, in two groups at the sides
    for (let i = 0; i < 20; i++) {
      const side = i % 2 ? 1 : -1, x = cx + side * (330 + 200 * near(r) + (i % 3 ? 0 : 90)) * S, y = H / 2 + (i % 3 ? -20 + 120 * near(r) : 30 + 70 * near(r)) * S, col = pick(thin([c.patch, c.hair[4]!, c.night[0]], .26), r);
      if (i % 3) s.hair(col, 1.1 * S, curl(x, y, (12 + 20 * r()) * S, 2.6, r() * TAU, r() < .5));
      else { const a = (5 + 8 * r()) * S; s.frame(col, x, y, a, 3 * S); s.frame(col, x, y, a * .45, 1.6 * S); }
    }
    s.lay(g);

    // the city: one band of little tiles over the whole width, highest at two places, low and faint in the middle where the tip stands.
    // Mostly blue and violet, ochre low down round the two heights
    const high = (u: number) => Math.exp(-(((u + 318) / 128) ** 2)) + .92 * Math.exp(-(((u - 322) / 112) ** 2)), quiet = (u: number) => 1 - .66 * Math.exp(-((u / 210) ** 4));
    const cool = [...c.tile, c.patch].map((t) => mixHex(t, low, .2)), warm = [c.ochre[2]!, c.ochre[1]!, c.ochre[2]!, c.ochre[0]!, c.ochre[2]!, c.ochre[3]!].map((t) => mixHex(t, low, .14)), marks = [...c.tile.slice(0, 4), c.ochre[2]!, c.ochre[1]!, low, c.tile[4]!, c.tile[5]!], base = H / S - 34, edge = W / 2 / S + 20;
    let columns = 0;
    for (let x = -edge; x < edge;) {
      const w = 7 + 9 * r() + (r() < .22 ? 13 * r() : 0), up = high(x + w / 2), dim = quiet(x + w / 2), tip = base - 74 - 92 * up - 26 * near(r);
      for (let y = tip - (r() < .3 ? 30 * r() : 0); y < base + 8;) {
        const h = Math.min(26, w * (.6 + .9 * r())), deep = (y - tip) / (base - tip), hot = r() < .04 + (.1 + .4 * up) * clamp01(deep * 2 - .3) ** .7, t = new Strokes();
        // some lie over their neighbour, some lack a side, some are left out: the sky shows through
        if (r() < .9 - .35 * clamp01(.3 - deep)) {
          const at = [(cx / S + x + near(r) * 1.6) * S, (y + near(r) * 1.4) * S, (w + 3 * r() * r()) * S, h * S] as const;
          tile(t, ...at, hot ? pick(warm, r) : pick(cool, r), marks, r);
          const a = clamp01(.24 + deep * 1.9) * (hot ? .86 : .72) * (.55 + .45 * r()) * dim;
          t.lay(g, a);
          seen?.tiles.push({ x: at[0], y: at[1], w: at[2], h: at[3], a });
        }
        y += h;
      }
      x += w;
      if (++columns % 10 === 0) yield;
    }
    // brushed over in thin blue and olive, so their edges run into each other
    const glaze: Dab[] = [];
    for (let i = 0; i < 300; i++) {
      const u = edge * (2 * r() - 1), up = high(u), y = base - (80 + 84 * up) * r() - 6, warmth = r() < .08 + .3 * up * (y > base - 60 ? 1 : .2);
      glaze.push({ at: 0, row: warmth ? 3 : r() < .6 ? 0 : 1, x: cx + u * S, y: y * S, long: (16 + 44 * r()) * S, wide: (4 + 12 * r()) * S, turn: TAU / 4 + .05 * near(r), shape: r(), a: (.11 + .18 * r()) * quiet(u) });
    }
    while (glaze.length) { paint.lay(g, glaze.splice(0, 100)); yield; }
    // the dark comes up over its foot, and the edges go into the colour round the picture, for a window bigger than it
    const whole = (v: number) => Math.round(v * q) / q, side = whole(150 * S), foot = whole(H - 176 * S), { bg } = c;
    wash(g, q, [0, foot, W, H - foot], true, [[0, bg, 0], [.34, bg, .18], [.7, bg, .8], [.95, bg, 1], [1, bg, 1]]);
    wash(g, q, [0, 0, side, H], false, [[0, bg, .75], [.4, bg, .3], [1, bg, 0]]);
    wash(g, q, [whole(W - side), 0, side, H], false, [[0, bg, 0], [.6, bg, .3], [1, bg, .75]]);
    // stars
    const star = thin([c.moon[0], c.moon[1], c.moon[1]], .7);
    for (let i = 0; i < 130; i++) { const col = pick(star, r), x = r() * W, y = H * .74 * r(); s.dot(col, x, y, (.35 + .55 * r() ** 3) * S); seen?.stars.push([x, y]); }
    // two small squares beside the whirl
    s.frame(fade(mixHex(c.moon[1], c.ochre[3]!, .5), .5), cx - 278 * S, H / 2 - 292 * S, 3.6 * S, 2.6 * S, TAU / 8); s.frame(fade(c.moon[1], .42), cx - 262 * S, H / 2 - 128 * S, 5.4 * S, 4 * S, .12);
    s.lay(g);
  }, true);
}

/** Brushed silver along a curve: how far its hairs spread from it, at even places from its start to its end, how many there are, how
 *  strong it is, and how much ochre is in it where it's wide. Points from the sun, in the game's pixels. */
export interface Bundle { by: P[]; wide: number[]; n: number; light?: number; ochre?: number }
export const BUNDLES: Bundle[] = [
  // from the upper left in to the moons and under the sun, and what joins it
  { by: [[-524, -440], [-502, -340], [-478, -250], [-440, -182], [-392, -132], [-332, -98], [-262, -76], [-212, -40], [-176, 2], [-132, 36], [-70, 55], [4, 46]], wide: [74, 62, 46, 30, 15, 6, 6, 11, 15, 15, 9, 3], n: 62, ochre: .5 },
  { by: [[-720, 4], [-640, -16], [-560, -62], [-480, -90], [-400, -100], [-322, -96]], wide: [34, 26, 17, 11, 7, 3], n: 36 },
  { by: [[-590, 74], [-548, 14], [-506, -40], [-450, -78], [-372, -97]], wide: [14, 16, 11, 7, 3], n: 20, light: .8 },
  { by: [[-286, -440], [-296, -344], [-328, -276], [-352, -220], [-348, -160], [-312, -104]], wide: [20, 12, 9, 9, 7, 2], n: 20, light: .8 },
  { by: [[-352, -214], [-326, -214], [-296, -224], [-268, -246]], wide: [2, 5, 6, 2], n: 9, light: .7 },
  { by: [[-318, 1], [-246, 6], [-216, 24], [-184, 52]], wide: [1, 5, 4, 1], n: 10, light: .9 },
  // from the upper right down to the line
  { by: [[360, -440], [388, -324], [420, -240], [446, -172], [440, -118], [408, -74], [376, -32], [350, 2]], wide: [64, 50, 36, 22, 12, 7, 6, 2], n: 46, ochre: .4 },
  { by: [[470, -440], [502, -304], [496, -212], [470, -142], [424, -92], [396, -58]], wide: [48, 38, 26, 15, 7, 2], n: 30, light: .9, ochre: .7 },
  { by: [[240, -440], [276, -306], [338, -246], [378, -180], [394, -112], [394, -60]], wide: [18, 11, 9, 8, 6, 2], n: 17, light: .7 },
  { by: [[104, -440], [138, -304], [168, -240], [196, -198], [234, -160]], wide: [22, 18, 14, 8, 1], n: 20, light: .7, ochre: .6 },
  // in from the right along the line of light, then a fan down to the left under the sun
  { by: [[706, -350], [632, -240], [576, -138], [508, -70], [424, -20], [318, 9], [222, 22], [150, 50], [90, 100], [46, 160], [16, 226]], wide: [14, 11, 9, 8, 6, 4, 12, 28, 44, 56, 66], n: 92, ochre: .3 },
];

/** The arm that sets out across another, to the little whirl, and the box the two are in. */
export const ACROSS = 4, SIDE = [-372, -300, 184, 116] as const;

/** A single hair of the tendrils, for when they move: its points from the sun, half its width and its colour's place in the list. */
export interface Loose { pts: P[]; half: number; row: number }
/** The middle of the little whirl. */
export const WHIRL: P = [-226, -250];
/** Brushed silver from the sides: a thin bright spine where a bundle is narrow, which opens to single broken hairs that fade. All of it
 *  as it stands, and the hairs it turns into when the sun pulls at it, on the same lines but whole. `over`: so far beyond the window's sides
 *  and its top, and without the little whirl and the arm that runs to it from another: those are on a sheet of their own, `side`, but for its round,
 *  which is on one for turning, `eddy`. */
export function* tendrils({ W, H, S }: Room, c: Pal, q: number, seed: number, over = 0): Steps<{ still: Sheet; loose: Loose[]; inks: string[]; whirl: Sheet; side?: Sheet; eddy?: Sheet }> {
  const loose: Loose[] = [], pulls = seeded(seed ^ 0x57);
  let whirl!: Sheet, eddy: Sheet | undefined;
  const side = over ? paintSheet(SIDE[0] * S, SIDE[1] * S, SIDE[2] * S, SIDE[3] * S, q, () => {}) : undefined;
  const still = yield* sheetSteps(-W / 2 - over, -H / 2 - over, W + 2 * over, H + over, q, function* (g) {
    const r = seeded(seed ^ 0x52), s = new Strokes(), [cream, rose, grey, sky, blue, navy, ochre] = c.hair as [string, string, string, string, string, string, string];
    const hues = [cream, rose, grey, sky, blue, navy, ochre, mixHex(sky, c.root[4]!, .6)], brush = new Dabs(hues.map((col) => [col, mixHex(col, cream, .5), mixHex(col, c.night[0], .5)] as const));
    g.scale(S, S);
    yield;
    // it's gone before the words under the moons
    const end = Math.min(190, (H * .27 + 44) / S);
    const main = g, apart = side?.c.getContext("2d") ?? g;
    if (side) apart.scale(S, S);
    for (const bundle of BUNDLES) {
      const { by, wide, n, light = 1, ochre: gold = 0 } = bundle, g = bundle === BUNDLES[ACROSS] ? apart : main;
      const long = by.reduce((l, [x, y], i) => (i ? l + Math.hypot(x - by[i - 1]![0], y - by[i - 1]![1]) : 0), 0), room = (p: number) => { const at = p * (wide.length - 1), i = Math.min(wide.length - 2, Math.floor(at)); return wide[i]! + (wide[i + 1]! - wide[i]!) * (at - i); };
      const twist = [r() * TAU, r() * TAU], turns = long / 62, flecks: Dab[] = [];
      for (let i = 0; i < n * 1.2; i++) {
        if (i % 40 === 39) yield;
        const lock = i % 3, off = near(r) * 1.2, wave = r() * TAU, often = 3 + 5 * r(), gaps = 9 + 16 * r(), tone = r(), row = tone < .1 ? 0 : tone < .3 ? 1 : tone < .56 ? 2 : tone < .74 ? 3 : tone < .88 ? 7 : 4;
        for (let d = 24 * r(); d < long;) {
          const p = d / long, a = room(p), open = clamp01((a - 7) / 40), len = 10 + 15 * r() - 5 * open;
          d += len * (.62 + .3 * open);
          // the wider it is, the more of a hair is missing
          if (Math.sin(p * gaps + wave) + .7 * near(r) < -.6 + 1.05 * open) continue;
          // three locks that wind round each other, with the night between them
          const [x, y] = on(by, p), t = way(by, p), k = a * (.62 * Math.sin(p * turns + twist[0]! + lock * 2.1) + off * (.34 + .3 * open) + .12 * Math.sin(p * often + wave)), py = y + Math.cos(t) * k, ends = clamp01(p * 9) * clamp01((1 - p) * 7) * clamp01((end - py) / 60), spine = lock === 0 && Math.abs(off) < .4 && a < 14 && r() < .55;
          if (ends <= 0) continue;
          const turn = t + (.05 + .12 * open) * near(r), px = x - Math.sin(t) * k;
          if (r() < gold * open) { flecks.push({ at: 0, row: 6, x: px, y: py, long: 4 + 7 * r(), wide: 1.4 + 1.8 * r(), turn, shape: r(), a: light * ends * (.25 + .3 * r()) }); continue; }
          const a10 = Math.round(10 * light * ends * (spine ? .82 : (.5 - .16 * open) * (.62 + .38 * Math.sin(p * turns * 1.6 + twist[1]! + lock * 1.7))) * (.6 + .5 * r())), lx = Math.cos(turn) * len * .62, ly = Math.sin(turn) * len * .62;
          if (a10 <= 0) continue;
          const col = fade(hues[spine ? 0 : row]!, a10 / 10), w = (.55 + .7 * r()) * (1 + .4 * open), off0 = .5 * near(r);
          s.hair(col, w, [[px - lx, py - ly], [px, py + off0], [px + lx, py + ly]]);
        }
      }
      // hairs that have come loose
      for (let i = 0; i < n * .18; i++) { const from = .75 * r(), to = Math.min(1, from + (60 + 90 * r()) / long), side = r() < .5 ? -1 : 1, away = 4 + 13 * r(), w = room(from) * .6; if (on(by, to)[1] >= end - 50) continue;
        const col = fade([rose, sky, grey, blue][i % 4]!, .4 * light), thick = .4 + .5 * r(), at = Array.from({ length: 9 }, (_, j) => [from + (to - from) * j / 8, side * (w + away * (j / 8) ** 2)] as const);
        s.hair(col, thick, at.map(([p, k]) => { const [x, y] = on(by, p), t = way(by, p); return [x - Math.sin(t) * k, y + Math.cos(t) * k] as P; }));
      }
      // the breath of paint they lie in goes first, the flecks last
      const breath: Dab[] = [];
      for (let i = 0; i < long / 9; i++) { const p = r(), a = room(p), [x, y] = on(by, p), t = way(by, p), k = a * near(r) * .8; breath.push({ at: 0, row: [4, 5, 7, 3][i % 4]!, x: x - Math.sin(t) * k, y: y + Math.cos(t) * k, long: 40 + 50 * r(), wide: 3 + a * .5 * r(), turn: t, shape: r(), a: .13 * light * clamp01((end - y) / 60) }); }
      brush.lay(g, breath); yield; yield* s.laying(g); brush.lay(g, flecks);
      yield;
      // the same locks as whole hairs, a few broad and faint, most of them fine
      for (let i = 0; i < 6 + n; i++) {
        const broad = i < 6, lock = i % 3, off = near(pulls) * 1.2, wave = pulls() * TAU, often = 3 + 5 * pulls(), from = broad ? .1 * pulls() : .72 * pulls() ** 1.3, to = Math.min(1, from + (broad ? .9 : .16 + .5 * pulls() ** 1.6)), pts: P[] = [];
        for (let j = 0, m = Math.max(4, Math.ceil((to - from) * long / 34)); j <= m; j++) {
          const p = from + (to - from) * j / m, a = room(p), [x, y] = on(by, p), t = way(by, p), k = a * (.62 * Math.sin(p * turns + twist[0]! + lock * 2.1) + off * (.34 + .3 * clamp01((a - 7) / 40)) + .12 * Math.sin(p * often + wave));
          if (y + Math.cos(t) * k < end - 24) pts.push([x - Math.sin(t) * k, y + Math.cos(t) * k]);
        }
        if (pts.length > 3) loose.push({ pts, half: broad ? 2 + 4 * pulls() : .3 + .3 * pulls(), row: broad ? 0 : lock === 0 && Math.abs(off) < .4 && pulls() < .6 ? 6 : pulls() < .08 + .5 * gold ? 1 : 2 + Math.floor(4 * pulls()) });
      }
    }
    // the little whirl, clear of the name, with the hairs that run into it from the left
    const [wx, wy] = WHIRL, mid = thin([grey, sky, rose, blue], .36), lit = thin([cream, rose], .56), own = new Strokes(), round = new Strokes(), both = (col: string, w: number, pts: P[], to = s) => { to.hair(col, w, pts); own.hair(col, w, pts); };
    for (let i = 0; i < 40; i++) both(pick(i % 3 ? mid : lit, r), .5 + .6 * r(), curl(wx, wy, 7 + 19 * r(), .4 + .5 * r(), r() * TAU, true, 14).slice(5).map(([x, y]) => [x, wy + (y - wy) * 1.12] as P), over ? round : s);
    for (let i = 0; i < 24; i++) { const k = near(r) * 5, arm = curl(wx, wy, 25 + k * .7, .7 + .3 * r(), -TAU / 4 - .25, true, 16).slice(4); both(pick(i % 3 ? mid : lit, r), .5 + .4 * r(), [...arm, [wx - 38, wy - 26 + k], [wx - 66 - 12 * r(), wy - 28 + k * 2]]); }
    s.lay(apart);
    const eye = g.createRadialGradient(wx, wy, 0, wx, wy, 10);
    eye.addColorStop(0, fade(c.rim[1]!, .7)); eye.addColorStop(.6, fade(c.ochre[0]!, .34)); eye.addColorStop(1, fade(c.ochre[0]!, 0));
    if (over) eddy = paintSheet(-31 * S, -31 * S, 62 * S, 62 * S, q, (h) => { h.scale(S, S); h.translate(-wx, -wy); round.lay(h); h.fillStyle = eye; h.fillRect(wx - 10, wy - 10, 20, 20); });
    else { g.fillStyle = eye; g.fillRect(wx - 10, wy - 10, 20, 20); }
    whirl = paintSheet(-84 * S, -50 * S, 130 * S, 100 * S, q, (h) => { h.scale(S, S); h.translate(-wx, -wy); own.lay(h); h.fillStyle = eye; h.fillRect(wx - 10, wy - 10, 20, 20); });
  });
  const [cream, rose, grey, sky, blue, , ochre] = c.hair as [string, string, string, string, string, string, string];
  return { still, loose, whirl, side, eddy, inks: [fade(blue, .2), fade(ochre, .5), fade(blue, .62), fade(sky, .55), fade(grey, .55), fade(rose, .6), fade(cream, .85)] };
}

/** A moon: where it is on the circle, how large, its colour, and which kind it is: seen from the side (`tilt`, `half` its length), a ring
 *  (its `line`, with a `core`) or whole. */
export interface Moon { a: number; size: number; ink: string; half?: number; tilt?: number; line?: number; core?: boolean }
export interface Light { x: number; y: number; size: number; ink: string }
/** The circle of moons, dim lavender on the left and bright cream at the lower right, and the lights strewn within it. */
export function moons({ R }: Room, c: Pal, _q: number, seed: number): { circle: Moon[]; lights: Light[] } {
  const e = R / 208, r = seeded(seed ^ 0x53), circle: Moon[] = [], strewn: Light[] = [];
  // they grow brighter and larger down the right side, the largest at four o'clock, and lie in groups with room between them
  const bright = (a: number) => .5 + .5 * Math.cos(a - .4);
  let left = 6 + Math.floor(4 * r());
  for (let a = -1.02; a < TAU - 1.2;) {
    const grown = clamp01(1 - Math.abs(a - .46) / .34), kind = r(), size = (1.3 + 4.6 * r() ** 1.5 * (.6 + .5 * bright(a)) + 10 * grown * (.45 + .55 * r())) * e, half = kind < .3 ? size * (1.5 + r()) : size;
    a += half / R;
    const k = bright(a), ink = fade(mixHex(c.moon[1], c.moon[0], k ** .7), .62 + .38 * k);
    if (kind < .3) circle.push({ a, size, ink, half, tilt: a + TAU / 4 + .7 * near(r) });
    else if (kind < .54 && size > 3 * e) circle.push({ a, size, ink, line: size * (r() < .5 ? .5 : .22), core: r() < .5 });
    else circle.push({ a, size, ink });
    a += (half + (1.6 + 5 * r()) * e) / R;
    if (--left <= 0 && Math.abs(a - .4) > .5) { left = 4 + Math.floor(6 * r()); a += .1 + .22 * r(); }
  }
  // the lights: some over the sun, most to its right and under it
  const lights = [thin([c.moon[0]], .95), thin([c.moon[0], c.moon[1]], .55), thin([c.moon[1]], .3)];
  for (let i = 0; i < 150; i++) {
    const a = i % 3 ? -.9 + 3.3 * r() : r() * TAU, d = (58 + 128 * r() ** .8) * e, ux = Math.cos(a) * d, uy = Math.sin(a) * d;
    // none on the arch
    if (uy < 0 && Math.abs(ux) < 112 * e && uy > -98 * e) continue;
    strewn.push({ ink: pick(lights[i % 3 ? (r() < .6 ? 0 : 1) : 2]!, r), x: ux, y: uy, size: (.8 + 1.9 * r() ** 1.5) * e });
  }
  return { circle, lights: strewn };
}
/** Paint a moon round 0,0. */
export function paintMoon(g: G, { size, ink, half, tilt = 0, line, core }: Moon) {
  g.fillStyle = g.strokeStyle = ink; g.beginPath();
  if (half) {
    const u = [Math.cos(tilt) * half, Math.sin(tilt) * half], n = [-Math.sin(tilt) * size, Math.cos(tilt) * size];
    g.moveTo(-u[0]!, -u[1]!); g.quadraticCurveTo(n[0]!, n[1]!, u[0]!, u[1]!); g.quadraticCurveTo(-n[0]!, -n[1]!, -u[0]!, -u[1]!); g.fill();
  } else if (line) {
    g.lineWidth = line; g.arc(0, 0, size * .85, 0, TAU); g.stroke();
    if (core) { g.beginPath(); g.arc(0, 0, size * .3, 0, TAU); g.fill(); }
  } else { g.arc(0, 0, size * .9, 0, TAU); g.fill(); }
}

/** The black sun with its rim, and what is round it on a sheet of its own: the arch of light over it, the line of light through it
 *  and the rays under it. */
export function eclipse({ R }: Room, c: Pal, q: number, seed: number): { arch: Sheet; sun: Sheet } {
  const e = R / 208, wide = 412 * e, up = 112 * e, r = seeded(seed ^ 0x54), s = new Strokes();
  const arch = paintSheet(-wide, -up, 2 * wide, 2.2 * up, q, (g) => {
    // a breath of light behind it
    const air = stops(g.createRadialGradient(0, 0, 30 * e, 0, 0, 108 * e), [[0, c.arch[2]!, .34], [.4, c.arch[4]!, .16], [1, c.arch[4]!, 0]]);
    g.fillStyle = air; g.fillRect(-up, -up, 2 * up, 2 * up);
    // rays, longest straight down
    const ray = thin([c.rim[0]!, c.rim[2]!, c.moon[1]], .62), faint = thin([c.rim[2]!, c.moon[1]], .26);
    for (let i = 0; i < 88; i++) {
      const a = .06 * TAU / 2 + (i / 88) * .94 * TAU / 2 + .04 * near(r), down = Math.sin(a), from = (51 + 9 * r()) * e, len = (7 + (r() < .36 ? 66 : 22) * r() * (.35 + .65 * down)) * e;
      const x = Math.cos(a), y = Math.sin(a);
      s.hair(pick(len > 24 * e ? ray : faint, r), (.6 + .5 * r()) * e, [[x * from, y * from], [x * (from + len), y * (from + len)]]);
      if (len > 40 * e && r() < .5) s.dot(ray[0]!, x * (from + len), y * (from + len), 1.7 * e);
    }
    for (let i = 0; i < 34; i++) { const a = -Math.PI * (.08 + .84 * r()), from = (84 + 6 * r()) * e, len = 20 * r() * e; s.hair(faint[0]!, .6 * e, [[Math.cos(a) * from, Math.sin(a) * from], [Math.cos(a) * (from + len), Math.sin(a) * (from + len)]]); }
    s.lay(g);

    // the arch: a few bands of cream with dark violet between them that stand up from the line, go over the sun and sweep into the line
    // again. `k`: 0 its outermost, 1 on the sun's own ring
    const bow = (col: string, w: number, k: number, from = 0, to = 1) => {
      const a = 73 - 27 * k, h = 87 - 38 * k, sweep = (52 + 26 * near(r)) * (1 - .5 * k), low = 7 + 4 * (1 - k), wave = r() * TAU, m = 34;
      s.hair(col, w * e, Array.from({ length: m + 1 }, (_, i) => {
        const t = Math.PI * (from + (to - from) * i / m), x = Math.cos(t), y = Math.sin(t) ** .86 * h * (1 + .014 * Math.sin(t * 5 + wave));
        return [-Math.sign(x) * (Math.abs(x) ** .8 * a + sweep * Math.exp(-y / low)) * e, -y * e] as P;
      }));
    };
    const dusk = mixHex(c.arch[6]!, c.arch[4]!, .3), violet = mixHex(c.arch[5]!, c.sun[1], .35);
    for (let i = 0; i < 26; i++) bow(fade(i < 7 ? dusk : violet, i < 7 ? .5 : .62), 3.4, i / 25);
    s.lay(g);
    // each band lies where the light is, thicker and lighter toward the sun, some broken off
    for (const [at, wide] of [[.13, .02], [.27, .05], [.42, .045], [.57, .075], [.73, .05], [.88, .09]] as const) for (let i = 0; i < 13; i++) {
      const part = i % 13 > 9, start = part ? .5 * r() : 0, tone = r() - .25 * at;
      bow(fade(tone < .5 ? c.arch[0]! : tone < .72 ? c.rim[1]! : tone < .9 ? c.arch[2]! : c.arch[3]!, .34 + .4 * at + .2 * r()), .5 + 1.2 * r(), at + wide * near(r), start, part ? start + .3 + .3 * r() : 1);
    }
    for (let i = 0; i < 16; i++) { const start = r() * .8; bow(fade(i % 3 ? violet : c.arch[4]!, .7), .5 + .6 * r(), .06 + .9 * r(), start, start + .08 + .22 * r()); }
    s.lay(g);

    // the line of light
    const line = (h: number, a: number, len: number) => {
      const l = stops(g.createLinearGradient(-len, 0, len, 0), [[0, c.arch[1]!, 0], [.12, c.arch[1]!, a * .5], [.42, c.rim[0]!, a], [.58, c.rim[0]!, a], [.88, c.arch[1]!, a * .5], [1, c.arch[1]!, 0]]);
      g.fillStyle = l; g.beginPath(); g.moveTo(-len, 0); g.quadraticCurveTo(-len * .3, -h, 0, -h); g.quadraticCurveTo(len * .3, -h, len, 0); g.quadraticCurveTo(len * .3, h, 0, h); g.quadraticCurveTo(-len * .3, h, -len, 0); g.fill();
    };
    line(4.4 * e, .22, 330 * e); line(1.5 * e, .95, 408 * e);
  });
  const sun = paintSheet(-58 * e, -58 * e, 116 * e, 116 * e, q, (g) => {
    // the rim, laid on in turns of the brush, and the sun in it
    const glow = stops(g.createRadialGradient(0, 0, 32 * e, 0, 0, 56 * e), [[0, c.rim[0]!, 1], [.45, c.rim[1]!, .95], [.72, c.rim[2]!, .4], [1, c.rim[2]!, 0]]);
    g.fillStyle = glow; g.beginPath(); g.arc(0, 0, 56 * e, 0, TAU); g.fill();
    for (const [set, n, w] of [[thin([c.arch[3]!, c.arch[4]!], .5), 46, 1.1], [thin([c.rim[0]!, c.rim[1]!, c.arch[0]!], .9), 80, 1.3]] as const) {
      for (let i = 0; i < n; i++) {
        const a = r() * TAU, l = .5 + 1.4 * r(), d = (35.5 + 14.5 * r()) * e, sway = 1.6 * near(r) * e;
        s.hair(pick(set, r), w * (.5 + r()) * e, Array.from({ length: 9 }, (_, k) => { const t = a + l * (k / 8), m = d + sway * Math.sin((k / 8) * Math.PI); return [Math.cos(t) * m, Math.sin(t) * m] as P; }));
      }
      s.lay(g);
    }
    disc(g, 33.4 * e, c, r);
    // the line cuts a little way into it from both sides
    g.fillStyle = c.rim[0]!;
    for (const k of [-1, 1]) { g.beginPath(); g.moveTo(k * 34 * e, -1.3 * e); g.lineTo(k * 26 * e, 0); g.lineTo(k * 34 * e, 1.3 * e); g.fill(); }
  });
  return { arch, sun };
}

/** The sun itself: near black, with faint broken rings of pale strokes in it. */
export function disc(g: G, rad: number, c: Pal, r: Rnd, pale = .16) {
  const s = new Strokes(), e = rad / 75, [body, rim, dark] = c.sun;
  g.fillStyle = body; g.beginPath(); g.arc(0, 0, rad, 0, TAU); g.fill();
  for (let i = 0; i < 150; i++) {
    const a = r() * TAU, l = .2 + 1.1 * r() ** 1.6, d = (8 + 60 * Math.sqrt(r())) * e, inward = 3 * r() * e, lit = i > 44, strong = i > 128, wave = 1.1 * near(r) * e;
    s.hair(lit ? fade(c.swirl, strong ? pale * 3.6 : pale * (.3 + r())) : fade(dark, .5), (lit ? (strong ? .6 + 1.2 * r() : .8 + 3.4 * r() ** 2) : 3 + 6 * r()) * e,
      Array.from({ length: 9 }, (_, k) => { const t = a + l * (k / 8), m = d - inward * (k / 8) + wave * Math.sin(k); return [Math.cos(t) * m, Math.sin(t) * m] as P; }));
    if (i === 44) s.lay(g);
  }
  s.lay(g);
  const edge = g.createRadialGradient(0, 0, rad * .62, 0, 0, rad);
  edge.addColorStop(0, fade(rim, 0)); edge.addColorStop(1, fade(rim, .75));
  g.fillStyle = edge; g.beginPath(); g.arc(0, 0, rad, 0, TAU); g.fill();
}
