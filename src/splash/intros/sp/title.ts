// What is behind the big sun in the game's title picture, painted new: an ultramarine sky with faint spirals and squares, a city
// of little lit houses in mist, and the roots of blue paint that grow over it. Owner: SHELL area.
import { fade, seeded, stops, TAU, type G } from "../../draw";
import { mixHex } from "../../tint";
import { curl, Dabs, Filling, near, on, paintSheet, pick, Strokes, thin, way, type Dab, type P, type Pal, type Rnd, type Sheet } from "./brush";
import { SUN_Y } from "./feathers";
import { tile, type Room } from "./night";

/** The sky goes on this far over the window's top, for the blow lets the picture drop. */
const OVER = 12;
/** The sky with the city in it. */
export function sky({ W, H, S }: Room, c: Pal, q: number, seed: number): Sheet {
  return paintSheet(0, -OVER * S, W, H + OVER * S, q, (g) => {
    const r = seeded(seed ^ 0x61), cx = W / 2, s = new Strokes();
    g.fillStyle = c.sky[1]; g.fillRect(0, -OVER * S, W, H + OVER * S);
    const light = stops(g.createRadialGradient(cx, 200 * S, 0, cx, 200 * S, 680 * S), [[0, c.sky[0], 1], [.34, c.sky[0], .8], [.7, c.sky[0], .3], [1, c.sky[0], 0]]);
    g.fillStyle = light; g.fillRect(0, -OVER * S, W, H + OVER * S);
    // brushed upright, as a canvas is
    const paint = new Dabs([[c.sky[0], mixHex(c.sky[0], c.root[1]!, .4), c.sky[2]], [c.sky[1], c.sky[0], c.sky[2]], [mixHex(c.sky[0], c.root[1]!, .3), mixHex(c.sky[0], c.root[1]!, .6), c.sky[0]]]), broad: Dab[] = [];
    for (let i = 0; i < 140; i++) broad.push({ at: 0, row: Math.floor(3 * r()), x: r() * W, y: r() * H * .9, long: (90 + 180 * r()) * S, wide: (14 + 34 * r()) * S, turn: TAU / 4 + .03 * near(r), shape: r(), a: .08 + .12 * r() });
    paint.lay(g, broad);
    // two large spirals, some small ones, and a group of squares at each side
    const deep = thin([mixHex(c.sky[1], c.sky[0], .3), c.sky[1]], .42), teal = thin([c.root[4]!, c.root[2]!, c.root[1]!], .2);
    for (const [u, y, d] of [[-322, 362, 44], [346, 360, 40], [-360, 206, 24], [452, 446, 34], [258, 238, 20], [-486, 452, 26]] as const) for (let k = 0; k < 3; k++) s.hair(pick(deep, r), (1.8 - k * .4) * S, curl(cx + (u + k * .9) * S, y * S, (d - 3 * k) * S, 3, u, u > 0));
    for (const [u, y, d] of [[-452, 334, 13], [-426, 360, 12], [-580, 290, 20], [-364, 290, 14], [-404, 548, 11], [434, 218, 14], [404, 327, 14], [444, 300, 9], [344, 480, 12], [456, 190, 24], [-560, -90, 18], [520, -130, 16]] as const) { const col = pick(teal, r); s.frame(col, cx + u * S, y * S, d * S, 4 * S); s.frame(col, cx + u * S, y * S, d * .42 * S, 1.6 * S); }
    s.lay(g);

    // the dark hill the city stands on
    const hill = stops(g.createRadialGradient(0, 0, 0, 0, 0, 330 * S), [[0, c.sky[2], 1], [.55, c.sky[2], .92], [1, c.sky[2], 0]]);
    g.save(); g.translate(cx, H - 150 * S); g.scale(1.25, .62); g.fillStyle = hill; g.fillRect(-330 * S, -330 * S, 660 * S, 660 * S); g.restore();
    const drip = thin([c.city[4]!, c.city[5]!, c.sky[0]], .3);
    for (let i = 0; i < 200; i++) { const u = near(r); s.touch(pick(drip, r), cx + u * 340 * S, H - (190 + 90 * (1 - u * u) * r()) * S, (20 + 60 * r()) * S, (1 + 3 * r()) * S, TAU / 4, r); }
    s.lay(g);

    // houses from the back to the front, brightest and most golden in the middle, dark at the sides
    for (let row = 0; row < 5; row++) {
      for (let i = 0; i < 46; i++) {
        const u = (i + .5 * near(r)) / 45 * 2 - 1, hill = Math.exp(-((u / .44) ** 2)), lit = Math.exp(-(((u + .02) / .27) ** 2)), warmth = lit < .1 ? 0 : lit * (row / 4 * .5 + .5);
        const tall = (30 + 34 * r() + 34 * warmth * r() + 40 * r() ** 9 - 7 * row + (Math.abs(u) > .5 ? 26 * r() ** 2 : 0)) * S;
        house(s, cx + u * (500 - 24 * row) * S, H - (112 - 8 * row + 40 * hill * (1 - row / 4.4)) * S, (8 + 16 * r() ** 1.3) * S, tall, warmth, c, r);
        if (i % 6 === 5) s.lay(g);
      }
      // the paint of the sky goes over each row, so it sinks into the picture
      const over = thin([c.sky[2], c.city[4]!, c.city[5]!, c.city[3]!], .3);
      for (let i = 0; i < 150; i++) { const u = near(r); s.touch(pick(over, r), cx + u * 540 * S, H - (120 + 70 * r()) * S, (10 + 46 * r()) * S, (1.5 + 7 * r()) * S, TAU / 4 + .06 * near(r), r); }
      s.lay(g);
    }
    for (const side of [-1, 1]) {
      g.save(); g.translate(cx + side * 620 * S, H - 120 * S); g.scale(1, .5);
      const dark = stops(g.createRadialGradient(0, 0, 0, 0, 0, 470 * S), [[0, c.sky[2], .95], [.4, c.sky[2], .74], [1, c.sky[2], 0]]);
      g.fillStyle = dark; g.fillRect(-470 * S, -470 * S, 940 * S, 940 * S); g.restore();
    }
    const lamp = thin([c.window[0]!, c.window[1]!, c.city[0]!], .7);
    for (let i = 0; i < 150; i++) { const u = near(r); s.frame(pick(lamp, r), cx + u * (i % 9 ? 250 : 500) * S, H - (112 + 70 * r()) * S, (1 + 2.4 * r()) * S, .9 * S); }
    for (let i = 0; i < 90; i++) s.touch(pick(lamp, r), cx + near(r) * 240 * S, H - (108 + 90 * r()) * S, (3 + 9 * r()) * S, (.8 + 1.4 * r()) * S, r() < .6 ? TAU / 4 : 0, r);
    s.lay(g);

    // the round window with the star, cut by the mist
    g.save(); g.translate(cx, H - 92 * S);
    const m = 62 * S;
    g.beginPath(); g.arc(0, 0, m, 0, TAU); g.fillStyle = fade(mixHex(c.city[3]!, c.sky[0], .35), .94); g.fill();
    for (const [k, w, a] of [[1, 2.2, .5], [.9, 1, .4], [.72, 1.2, .36]] as const) s.hair(fade(c.city[0]!, a), w * S, Array.from({ length: 49 }, (_, i) => [Math.cos(i / 48 * TAU) * m * k, Math.sin(i / 48 * TAU) * m * k] as P));
    for (let i = 0; i < 40; i++) { const a = i / 40 * TAU; s.dot(fade(c.city[0]!, .5), Math.cos(a) * m * .81, Math.sin(a) * m * .81, 1.5 * S); }
    s.lay(g);
    for (const [turn, k, col] of [[TAU / 8, .5, mixHex(c.window[2]!, c.city[3]!, .3)], [0, .7, mixHex(c.window[0]!, c.window[2]!, .4)]] as const) {
      g.beginPath();
      for (let i = 0; i < 8; i++) { const a = turn + i / 8 * TAU, d = i % 2 ? m * k * .34 : m * k; g[i ? "lineTo" : "moveTo"](Math.cos(a) * d, Math.sin(a) * d); }
      g.closePath(); g.fillStyle = fade(col, .8); g.fill();
    }
    s.frame(fade(c.city[0]!, .9), 0, 0, 7 * S, 2 * S, TAU / 8); s.lay(g); g.restore();

    // the mist at the foot, which goes over into dots
    const mist = g.createLinearGradient(0, H - 150 * S, 0, H);
    stops(mist, [[0, c.mist[1], 0], [.32, c.mist[1], .42], [.62, c.mist[0], .92], [1, c.mist[0], 1]]);
    g.fillStyle = mist; g.fillRect(0, H - 150 * S, W, 150 * S);
    const grain = thin([c.sky[1], c.sky[2]], .5), white = thin([c.mist[0]], .5);
    for (let i = 0; i < 1500; i++) { const u = near(r), side = r() < .5 ? r() * W * .24 : W - r() * W * .24, up = 96 + 26 * u; s.dot(pick(i % 2 ? grain : white, r), side, H - up * S, (.7 + 1.3 * r()) * S); }
    s.lay(g);
    // gold lamps, and specks round the neck
    for (const [x, y] of [[-322, 352], [-214, 184], [-122, 268], [262, 300], [386, 270], [316, 214], [-150, 446]] as const) {
      g.fillStyle = fade(c.window[2]!, .5); g.beginPath(); g.arc(cx + x * S, y * S, 6.5 * S, 0, TAU); g.fill();
      g.fillStyle = fade(c.window[1]!, .9); g.beginPath(); g.arc(cx + x * S, y * S, 4 * S, 0, TAU); g.fill();
    }
    const speck = thin([c.silver[0]!, c.root[0]!], .7);
    for (let i = 0; i < 150; i++) s.dot(pick(speck, r), cx + near(r) * 130 * S, (190 + 260 * r()) * S, (.5 + .8 * r()) * S);
    s.lay(g);
  }, true);
}

/** One house: painted tiles on each other as in the loading picture's city, with a roof, a point or a dome on them. */
function house(s: Strokes, x: number, foot: number, w: number, tall: number, warmth: number, c: Pal, r: Rnd) {
  const hot = r() < .03 + .42 * warmth, [, , , deep, navy, night] = c.city as [string, string, string, string, string, string], l = x - w / 2;
  const wall = !warmth ? pick([navy, night, night, deep], r) : hot ? mixHex(pick(c.window, r), navy, .22 + .3 * r()) : pick(r() < .25 + .4 * warmth ? c.city.slice(1, 5) : [deep, navy, night, navy], r), marks = !warmth ? [deep, navy, night, c.city[2]!] : [...c.city, ...(r() < .2 + .6 * warmth ? c.window : [])];
  let y = foot + 6;
  while (foot - y < tall) { const h = Math.max(5, w * (.5 + .8 * r())); y -= h; tile(s, l, y, w + .6, h + .6, mixHex(wall, r() < .5 ? night : navy, .3 * r()), marks, r); }
  const kind = r(), roof = hot || !warmth || r() < .75 ? pick([deep, navy, night, c.city[2]!], r) : mixHex(c.window[2]!, navy, .2);
  if (kind < .4) s.shape(roof, [[x, y - w * (.35 + .5 * r())], [l + w + 1, y], [l - 1, y]]);
  else if (kind < .55) { const k = w * .24, up = w * (.6 + .8 * r()); s.rect(wall, x - k, y - up, 2 * k, up + 1); s.shape(roof, [[x, y - up - w * .9], [x + k * 1.3, y - up], [x - k * 1.3, y - up]]); }
  else if (kind < .63) { s.dot(roof, x, y, w * .4); s.rect(roof, x - .8, y - w * .75, 1.6, w * .5); }
}

/** Roots of blue paint that grow from under the wings and the neck: knotty ribbons with light scored across them, like twine.
 *  They count from the sun's middle. */
export function roots({ W, H, S }: Room, c: Pal, q: number, seed: number): Filling {
  const r = seeded(seed ^ 0x62), all: Dab[] = [], rows = c.root.length;
  const root = (x: number, y: number, a: number, len: number, wide: number, row: number, start: number, deep: number) => {
    const wave = r() * TAU, sway = (.02 + .035 * r()) * len, often = 1.4 + 2 * r(), fall = .1 + .3 * r(), twine = r() * TAU;
    const pts: P[] = Array.from({ length: 27 }, (_, i) => {
      const p = i / 26, d = p * len, k = (sway * Math.sin(p * often * Math.PI + wave) + .42 * sway * Math.sin(p * often * 9 + wave * 2)) * Math.min(1, p * 3);
      return [x + Math.cos(a) * d - Math.sin(a) * k, y + Math.sin(a) * d + Math.cos(a) * k + fall * p * p * len * .5];
    });
    for (let d = 0; d < len; d += 4.6) {
      const p = d / len, [px, py] = on(pts, p), t = way(pts, p), thick = wide * ((1 - p) ** .75 * (.68 + .32 * Math.sin(p * 17 + wave)) + .1), at = start + d / 470, far = 1 - .5 * p;
      all.push({ at, row, x: px, y: py, long: 13, wide: thick * 1.25, turn: t, shape: r(), a: (deep ? .6 : .95) * far });
      // light along one side of it, and scored across it
      if (r() < .4) all.push({ at: at + .004, row: rows + (r() < .6 ? 0 : 1), x: px + Math.sin(t) * thick * .3, y: py - Math.cos(t) * thick * .3, long: 8 + 6 * r(), wide: .8 + thick * .16, turn: t, shape: r(), a: .8 * far });
      if (Math.sin(p * 10 + twine) > -.25) for (const e of [0, 2.3]) all.push({ at: at + .006, row: rows + (r() < .7 ? 1 : 0), x: px + Math.cos(t) * e, y: py + Math.sin(t) * e, long: thick * 1.2 + 1, wide: .75, turn: t + .95, shape: r(), a: .55 * far });
    }
    if (deep < 1) for (let b = 0; b < 2; b++) { const p = .22 + .5 * r(), [bx, by] = on(pts, p); root(bx, by, a + (r() < .5 ? -1 : 1) * (.25 + .35 * r()), len * (.25 + .3 * r()), wide * .55, row, start + p * len / 470, 1); }
  };
  for (const side of [-1, 1]) for (let i = 0; i < 12; i++) {
    const k = i / 11, down = .1 + 1.3 * k + .07 * near(r), a = side < 0 ? Math.PI - down : down;
    // the flat ones start far out along the wing, the steep ones at the neck, where they are violet
    root(side * (176 - 158 * k ** .7), 44 + 106 * k ** 1.1, a, (400 - 130 * k) * (.72 + .45 * r()), 5 + 5.5 * r(), k > .55 && r() < .55 ? rows - 1 : 1 + Math.floor(r() * (rows - 2)), .1 * r(), 0);
  }
  const dark = c.sky[1], brush = new Dabs([...c.root.map((col) => [mixHex(col, c.sky[0], .18), mixHex(col, c.root[0]!, .5), mixHex(col, dark, .45)] as const), [c.root[0]!, c.silver[0]!, c.root[1]!], [c.silver[1]!, c.silver[0]!, c.root[0]!]]);
  const most = all.reduce((m, d) => Math.max(m, d.at), 0);
  for (const d of all) d.at /= most;
  // painted whole here, and then each touch of the brush is only taken over from it, which costs next to nothing
  const box = [-W / 2, -SUN_Y * S, W, Math.min(H, 560 * S)] as const, whole = paintSheet(...box, q, (g) => { g.scale(S, S); brush.lay(g, all.slice().sort((a, b) => a.at - b.at)); }), 
    // first a thin line of each, then all of its width: so it grows with a point
    body = all.filter((d) => d.row < rows).flatMap(({ at, x, y, wide }, i) => [{ at: at * .95, x, y, half: wide * .2 + 2.4 }, ...(i % 2 ? [] : [{ at: at * .95 + .05, x, y, half: wide * .7 + 9 }])]).sort((a, b) => a.at - b.at);
  let i = 0;
  return new Filling(paintSheet(...box, q, () => {}), (g, from, to) => {
    if (!from) i = 0;
    g.save(); g.setTransform(1, 0, 0, 1, 0, 0);
    for (; i < body.length && body[i]!.at <= to; i++) {
      const { x, y, half: wide } = body[i]!, half = Math.ceil(wide * S * q), left = Math.round((x * S - whole.x) * q) - half, top = Math.round((y * S - whole.y) * q) - half;
      g.clearRect(left, top, 2 * half, 2 * half); g.drawImage(whole.c, left, top, 2 * half, 2 * half, left, top, 2 * half, 2 * half);
    }
    g.restore();
  });
}

/** The light the blow throws on the sky and the ground: strongest where it hit, which is its middle. */
export function glow({ S }: Room, c: Pal, q: number): Sheet {
  const a = 520 * S, b = 300 * S;
  return paintSheet(-a, -b, 2 * a, 2 * b, q, (g) => {
    g.scale(1, b / a);
    const light = stops(g.createRadialGradient(0, 0, 0, 0, 0, a), [[0, c.silver[0]!, .95], [.16, c.root[0]!, .8], [.5, c.root[1]!, .38], [1, c.root[2]!, 0]]);
    g.fillStyle = light; g.fillRect(-a, -a, 2 * a, 2 * a);
  });
}
/** The houses hop as the ring of the blow runs under them: `e` ms after it, the near ones first and highest. */
export function hop(g: G, of: Sheet, { W, H, S }: Room, cx: number, e: number, q: number) {
  const foot = H - 104 * S, top = H - 330 * S, wide = Math.max(1, Math.round(12 * S * q)) / q;
  for (let x = Math.round((cx - 560 * S) * q) / q; x < Math.min(W, cx + 560 * S); x += wide) {
    if (x < 0) continue;
    const far = Math.abs(x + wide / 2 - cx) / S, p = (e - .24 * far) / 150;
    if (p <= 0 || p >= 1) continue;
    const up = (4 + 13 * Math.exp(-far / 170)) * S * 4 * p * (1 - p);
    if (up * q < .6) continue;
    g.drawImage(of.c, (x - of.x) * q, (top - of.y) * q, wide * q, (foot - top) * q, x, top - up, wide, foot - top + up);
  }
}
