// The pictures the opening's city is covered with (nte/world.ts): house fronts, roofs, streets, signs, trees. Each is a square
// of 256 pixels that can lie beside itself. Painted here, pixel by pixel, when the opening gets ready. Owner: SHELL area.
import { seeded, TAU, type G } from "../../draw";
import type { Light, Rgb } from "./light";

export const SIZE = 256;
/** Which picture is which. From `tree` on they have holes; in the others the alpha says how much a pixel shines by itself. */
export const T = {
  punched: 0, ribbon: 1, panes: 2, fins: 3, balcony: 4,
  roof: 5, flat: 6, garden: 7,
  avenue: 8, lane: 9, zebra: 10, ground: 11, grass: 12, water: 13, plain: 14, bright: 15,
  signs: 16, tree: 17, crown: 18,
  /** No picture: the glass of the screen the app comes on. */
  glass: 19,
} as const;
export const COUNT = 19;

type Px = (x: number, y: number, w: number, h: number, c: Rgb, shine?: number) => void;

/** The rows of signs, four by four: a ground and what stands on it. No letters. */
const SIGN: Array<[ground: string, ink: string]> = [["#e8203a", "#ffffff"], ["#f7f7fa", "#e3203a"], ["#2b3ee0", "#ffffff"], ["#1d222b", "#a6f2d2"]];

export function tiles(light: Light): Uint8Array {
  const all = new Uint8Array(SIZE * SIZE * 4 * COUNT), whole = new Uint32Array(all.buffer), rnd = seeded(11);
  const px = (layer: number): Px => (x, y, w, h, [r, g, b], shine = 0) => {
    // four bytes at once, the lowest first
    const c = ((shine * 255) << 24 | (Math.min(1, b) * 255) << 16 | (Math.min(1, g) * 255) << 8 | (Math.min(1, r) * 255)) >>> 0, from = Math.round(x), end = Math.round(x + w);
    for (let j = Math.round(y), to = Math.round(y + h); j < to; j++) {
      const row = layer * SIZE * SIZE + (j & 255) * SIZE;
      whole.fill(c, row + Math.max(0, from), row + Math.min(SIZE, end));
      // what sticks out at one side goes on at the other
      if (end > SIZE) whole.fill(c, row, row + end - SIZE); else if (from < 0) whole.fill(c, row + SIZE + from, row + SIZE);
    }
  };
  const grain = (layer: number, by: number) => {
    const dust = Float32Array.from({ length: 1021 }, () => 1 - rnd() * by);
    for (let at = layer * SIZE * SIZE * 4, to = at + SIZE * SIZE * 4, i = 0; at < to; at += 4, i = i === 1020 ? 0 : i + 1) { const n = dust[i]!; all[at]! *= n; all[at + 1]! *= n; all[at + 2]! *= n; }
  };
  const grey = (v: number): Rgb => [v, v, v * 1.01];
  const { lit, pane } = light, scale = 1 / Math.max(light.front[0], light.front[1], light.front[2]);
  /** A dark window: what it mirrors, whatever light falls on the wall round it. */
  const dark = (k = 1): Rgb => { const n = k * (.85 + rnd() * .3); return [Math.min(1, pane[0] * n * scale), Math.min(1, pane[1] * n * scale), Math.min(1, pane[2] * n * scale)]; };
  // where the sun shines the few bright windows are those that throw it back
  const LAMP: Rgb[] = light.sun ? [[1, .97, .88], [1, .98, .92], [.94, .98, 1], [1, 1, 1], [.88, .97, 1]] : [[1, .84, .58], [1, .9, .7], [.86, .95, 1], [.95, .97, 1], [.6, .95, .93]];
  const lamp = (): Rgb => LAMP[Math.floor(rnd() * rnd() * 5)]!;

  // eight windows across, eight floors up; the first row is the lowest
  const fronts: Array<[number, (p: Px, x: number, y: number, on: boolean) => void]> = [
    [T.punched, (p, x, y, on) => { p(x + 7, y + 8, 18, 17, on ? lamp() : dark(), on ? .55 + rnd() * .45 : 0); p(x + 6, y + 6, 20, 2, grey(.98)); if (on) p(x + 7, y + 20, 18, 5, dark(1.2), .25); }],
    [T.ribbon, (p, x, y, on) => { p(x, y + 9, 32, 15, on ? lamp() : dark(), on ? .8 : 0); p(x, y + 9, 1, 15, grey(.5)); p(x + 16, y + 9, 1, 15, grey(.55)); p(x, y + 6, 32, 2, grey(.98)); p(x, y, 32, 3, grey(.66)); }],
    [T.panes, (p, x, y, on) => { for (const i of [0, 16]) p(x + i + 1, y + 1, 15, 28, on ? lamp() : dark(1.15), on ? .62 : 0); p(x, y + 28, 32, 4, grey(.42)); p(x, y, 1, 32, grey(.4)); p(x + 16, y, 1, 32, grey(.4)); }],
    [T.fins, (p, x, y, on) => { p(x, y, 32, 32, grey(.94)); for (const i of [4, 20]) { p(x + i, y, 9, 27, on ? lamp() : dark(.85), on ? .75 : 0); p(x + i, y + 27, 9, 5, grey(.36)); } }],
    [T.balcony, (p, x, y, on) => { p(x, y + 11, 29, 16, on ? lamp() : dark(.8), on ? .6 : 0); p(x, y + 2, 30, 10, grey(.9)); p(x, y + 12, 30, 1, grey(.98)); p(x, y, 32, 2, grey(.55)); p(x + 29, y, 3, 32, grey(.8)); }],
  ];
  for (const [layer, cell] of fronts) {
    const p = px(layer);
    p(0, 0, SIZE, SIZE, grey(.84));
    for (let j = 0; j < 8; j++) {
      // in an office a whole floor is lit or none of it
      const floor = rnd() < lit * .9, wide = layer === T.ribbon || layer === T.panes;
      for (let i = 0; i < 8; i++) cell(p, i * 32, j * 32, wide ? floor && rnd() < .86 : rnd() < lit);
    }
    grain(layer, .07);
  }

  // roofs: one house each, a wall round them, what stands on them and its shade
  for (const [layer, base] of [[T.roof, [.72, .74, .77]], [T.flat, [.5, .53, .58]], [T.garden, [.34, .52, .3]]] as Array<[number, Rgb]>) {
    const p = px(layer);
    p(0, 0, SIZE, SIZE, grey(.96)); p(9, 9, 238, 238, grey(.36)); p(9, 9, 230, 230, base);
    for (let i = 0; i < 7; i++) p(20 + rnd() * 190, 20 + rnd() * 190, 18 + rnd() * 30, 14 + rnd() * 24, [base[0] * (.8 + rnd() * .36), base[1] * (.8 + rnd() * .36), base[2] * (.8 + rnd() * .36)]);
    for (let i = 0; i < 5; i++) { const x = 24 + rnd() * 180, y = 24 + rnd() * 180, w = 14 + rnd() * 26, h = 12 + rnd() * 18; p(x + 6, y - 6, w, h, grey(.3)); p(x, y, w, h, grey(.82 + rnd() * .16)); p(x + 3, y + 3, w - 6, h - 6, grey(.6)); }
    grain(layer, .1);
  }

  // the main street, 30 m wide and 24 m long: pavements, six lanes, and at night the pools of light under its lamps
  const warm = light.lamps;
  const road = (layer: number, width: number, walk: number, lines: (p: Px, u: number) => void) => {
    const p = px(layer), u = SIZE / width;
    p(0, 0, SIZE, SIZE, [.3, .32, .37]);
    p(0, 0, walk * u, SIZE, [.66, .66, .68]); p(SIZE - walk * u, 0, walk * u, SIZE, [.66, .66, .68]);
    for (let y = 0; y < SIZE; y += 16) { p(0, y, walk * u, 1, grey(.54)); p(SIZE - walk * u, y, walk * u, 1, grey(.54)); }
    p(walk * u - 2, 0, 3, SIZE, grey(.86)); p(SIZE - walk * u - 1, 0, 3, SIZE, grey(.86));
    lines(p, u);
    grain(layer, .09);
    if (!warm) return;
    for (let y = 0; y < SIZE; y++) for (let x = 0; x < SIZE; x++) {
      const at = (layer * SIZE * SIZE + y * SIZE + x) * 4, dx = (Math.min(x, SIZE - x) / u - walk) / (width * .3), dy = (y - 128) / 118;
      const pool = Math.max(0, 1 - Math.sqrt(dx * dx * .8 + dy * dy)), k = Math.min(1, (.42 + .4 * pool * pool) * warm);
      const v = all[at]! / 255;
      all[at] = Math.min(255, 255 * (v * 1.1 + .1)); all[at + 1] = Math.min(255, 255 * (v * .98 + .075)); all[at + 2] = Math.min(255, 255 * (v * .86 + .045)); all[at + 3] = 255 * k * .82;
    }
  };
  road(T.avenue, 30, 4, (p, u) => {
    p(128 - 3, 0, 2, SIZE, [.95, .8, .4]); p(128 + 2, 0, 2, SIZE, [.95, .8, .4]);
    for (const x of [7.7, 11.3, 18.7, 22.3]) for (let y = 10; y < SIZE; y += 64) p(x * u - 1, y, 2, 30, grey(.95));
  });
  road(T.lane, 12, 2, (p) => { for (let y = 10; y < SIZE; y += 64) p(126, y, 4, 34, grey(.92)); });
  road(T.zebra, 30, 4, (p, u) => { for (let x = 4.6; x < 25.4; x += 1.3) p(x * u, 40, .72 * u, 176, grey(.8)); });

  {
    const p = px(T.ground);
    p(0, 0, SIZE, SIZE, [.5, .51, .54]);
    for (let i = 0; i < 90; i++) { const v = .36 + rnd() * .34; p(rnd() * SIZE, rnd() * SIZE, 8 + rnd() * 34, 6 + rnd() * 26, [v, v, v * 1.05]); }
    grain(T.ground, .1);
    if (warm) for (let i = 0; i < 26; i++) { const x = rnd() * SIZE, y = rnd() * SIZE; for (let r = 5; r > 0; r--) p(x - r, y - r, 2 * r, 2 * r, [1, .78, .5], warm * (r > 3 ? .12 : r > 1 ? .4 : 1)); }
    const q = px(T.grass);
    q(0, 0, SIZE, SIZE, [.36, .52, .24]);
    for (let i = 0; i < 260; i++) { const v = .8 + rnd() * .5; q(rnd() * SIZE, rnd() * SIZE, 6 + rnd() * 18, 4 + rnd() * 14, [.34 * v, .5 * v, .22 * v]); }
    grain(T.grass, .2);
    const w = px(T.water);
    w(0, 0, SIZE, SIZE, [.8, .8, .8]);
    for (let i = 0; i < 420; i++) { const v = .66 + rnd() * .34; w(rnd() * SIZE, rnd() * SIZE, 12 + rnd() * 46, 1 + rnd() * 2.4, [v, v, v]); }
    px(T.plain)(0, 0, SIZE, SIZE, [1, 1, 1]);
    px(T.bright)(0, 0, SIZE, SIZE, [1, 1, 1], 1);
  }

  // what has round shapes is painted on a canvas
  const c = document.createElement("canvas"); c.width = c.height = SIZE;
  const g = c.getContext("2d", { willReadFrequently: true })!;
  const paint = (layer: number, f: (g: G) => void, solid = false) => {
    g.clearRect(0, 0, SIZE, SIZE); g.save(); f(g); g.restore();
    const { data } = g.getImageData(0, 0, SIZE, SIZE), at = layer * SIZE * SIZE * 4;
    // the first row is the lowest
    for (let y = 0; y < SIZE; y++) all.set(data.subarray((SIZE - 1 - y) * SIZE * 4, (SIZE - y) * SIZE * 4), at + y * SIZE * 4);
    if (solid) for (let i = 3; i < SIZE * SIZE * 4; i += 4) all[at + i] = 255;
  };
  paint(T.signs, (g) => {
    for (let j = 0; j < 4; j++) for (let i = 0; i < 4; i++) {
      const [ground, ink] = SIGN[j]!;
      g.save(); g.translate(i * 64, j * 64); g.fillStyle = ground; g.fillRect(0, 0, 64, 64); g.fillStyle = g.strokeStyle = ink; g.lineWidth = 5;
      if (i === 0) { g.beginPath(); g.roundRect(9, 20, 46, 24, 12); g.stroke(); g.fillRect(21, 29.5, 22, 5); }
      if (i === 1) { g.beginPath(); g.arc(19, 32, 9, .7, TAU - .3); g.stroke(); g.fillRect(34, 24, 21, 5); g.fillRect(34, 35, 14, 5); }
      if (i === 2) { g.beginPath(); g.moveTo(32, 8); g.lineTo(52, 30); g.lineTo(12, 30); g.fill(); g.fillRect(12, 38, 40, 5); g.fillRect(20, 48, 24, 5); }
      if (i === 3) for (let k = 0; k < 4; k++) g.fillRect(12 + (k % 2) * 4, 8 + k * 13, 40 - (k % 3) * 9, 7);
      g.restore();
    }
  }, true);
  paint(T.tree, (g) => {
    // round tufts, the lower and hinder ones first and darker
    const tufts = Array.from({ length: 74 }, () => { const a = rnd() * TAU, r = Math.sqrt(rnd()); return { x: 128 + Math.cos(a) * r * 88, y: 122 + Math.sin(a) * r * 84, s: 17 + rnd() * 17 }; }).sort((a, b) => b.y - a.y);
    g.fillStyle = "#5a5a5a"; g.fillRect(118, 170, 20, 86);
    for (const { x, y, s } of tufts) {
      const v = .5 + .5 * (1 - (y - 34) / 190), n = Math.round(255 * Math.min(1, v * (.86 + rnd() * .2)));
      const l = g.createRadialGradient(x + s * .3, y - s * .45, s * .1, x, y, s);
      l.addColorStop(0, `rgb(${Math.min(255, n * 1.18)}, ${Math.min(255, n * 1.18)}, ${Math.min(255, n * 1.1)})`); l.addColorStop(.5, `rgb(${n * .9}, ${n * .9}, ${n * .92})`); l.addColorStop(1, `rgb(${n * .7}, ${n * .72}, ${n * .78})`);
      g.fillStyle = l; g.beginPath(); g.arc(x, y, s, 0, TAU); g.fill();
    }
  });
  paint(T.crown, (g) => {
    // the red tower's antennas: arms that branch out flat to both sides over a mast
    g.strokeStyle = "#ffffff"; g.lineCap = "round"; g.lineJoin = "round";
    const twig = (x: number, y: number, a: number, len: number, w: number) => {
      if (len < 9) return;
      const x1 = x + Math.cos(a) * len, y1 = y + Math.sin(a) * len * .62;
      g.lineWidth = w; g.beginPath(); g.moveTo(x, y); g.lineTo(x1, y1); g.stroke();
      const side = Math.cos(a) < 0 ? Math.PI : 0;
      twig(x1, y1, a + (side - a) * .5 + (rnd() - .5) * .5, len * .74, w * .74);
      if (rnd() < .8) twig(x1, y1, a + (rnd() < .5 ? 1 : -1) * (.5 + rnd() * .6), len * .52, w * .6);
    };
    g.lineWidth = 12; g.beginPath(); g.moveTo(128, 256); g.lineTo(128, 92); g.stroke();
    for (const [y, a, len] of [[150, -.5, 46], [150, Math.PI + .5, 46], [112, -.35, 54], [112, Math.PI + .35, 54], [96, -.85, 40], [96, Math.PI + .85, 40], [186, -.6, 30], [186, Math.PI + .6, 30], [92, -1.5, 30]] as const) twig(128, y, a, len, 8.5);
  });
  return all;
}
