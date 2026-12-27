// Hethereau for the opening (nte.ts), built from nothing but this code, after how the game's title shows it: one long street
// straight away from the viewer with red and white signs, low houses on both sides, at its end a corner house with the big
// screen the app comes on (flight.ts says where it hangs), a wooded hill behind, a skyline with a needle and a tower with a red
// crown, the bay with a bridge on the right. Metres: x to the right, y up, z away from the viewer. The viewer only ever comes
// along the street, so no wall is built that faces away from it. Owner: SHELL area.
import { seeded } from "../../draw";
import { cross, dot, halfWide, OUT, RIGHT, SCREEN, sub, unit, UP, type P3 } from "./flight";
import type { Light, Rgb } from "./light";
import { grain, type Caster } from "./shade";
import { T } from "./tiles";

/** Corners of the mesh: place, place in the picture, colour and how much of the street's light it takes, which picture, how much of the sun
 *  falls on it (of 255), and how far before it the shade is looked up, so no wall lies in its own (metres times 4, 128 is none). */
export const STRIDE = 28;
const MOST = 60000;

export interface World {
  mesh: ArrayBuffer; corners: number;
  /** So many of the first of them are the ground. */
  ground: number;
  /** Lamps, windows and beacons that glow, seven numbers each: place, size (m), colour. */
  lights: Float32Array;
  /** What throws a shade, if the sun shines. */
  casters: Caster[];
}

/** How far a tree's crown reaches from its trunk, as a part of its height. */
const CROWN = .34;

const mul = (a: Rgb, b: Rgb, k = 1): Rgb => [a[0] * b[0] * k, a[1] * b[1] * k, a[2] * b[2] * k];
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

const SHORE: Array<[z: number, x: number]> = [[0, 540], [400, 440], [600, 345], [800, 285], [950, 228], [1050, 130], [1150, 20], [1250, -70], [1370, -110], [1430, 40], [1470, 470], [1600, 700], [1900, 720], [2120, 520], [2300, 380], [5000, 300]];
/** How far the land goes to the right. */
export function shore(z: number): number {
  const i = Math.max(1, SHORE.findIndex(([at]) => at > z)), [z0, x0] = SHORE[i - 1]!, [z1, x1] = SHORE[i]!, t = (z - z0) / (z1 - z0);
  return lerp(x0, x1, t * t * (3 - 2 * t));
}

/** Build it for a window that sees `wide` times as far to each side as the distance. */
export function build(light: Light, wide: number): World {
  const buf = new ArrayBuffer(STRIDE * MOST), f = new Float32Array(buf), b = new Uint8Array(buf), pick = <V>(list: readonly V[]) => list[Math.floor(rnd() * list.length)]!;
  // every lot throws its own dice, so the same houses stand along the street in a window of any shape
  let n = 0, rnd = seeded(23);
  const lights: number[] = [], casters: Caster[] = [], { sun } = light, sunward: P3 = sun ? unit([sun.to[0], 0, sun.to[2]]) : [0, 0, 0];
  /** How much sun falls on what is drawn now, and how far before it its shade is looked up. */
  let lit = 0, offX = 0, offZ = 0;
  /** A corner; colours count up to 1.25 so that sunlit walls can be brighter than their paint. */
  const corner = (x: number, y: number, z: number, u: number, v: number, layer: number, c: Rgb, street: number) => {
    const i = n * 7, j = n * STRIDE + 20;
    f[i] = x; f[i + 1] = y; f[i + 2] = z; f[i + 3] = u; f[i + 4] = v;
    b[j] = Math.min(255, c[0] * 204); b[j + 1] = Math.min(255, c[1] * 204); b[j + 2] = Math.min(255, c[2] * 204); b[j + 3] = street * 255;
    b[j + 4] = layer; b[j + 5] = lit * 255; b[j + 6] = 128.5 + offX * 4; b[j + 7] = 128.5 + offZ * 4;
    n++;
  };
  const half = halfWide(wide), area = half * 2 * SCREEN.h;
  /** What the screen at the end of the street throws on a place that faces `way`. */
  const shine = (p: P3, way: P3): number => {
    const to = sub(SCREEN.mid, p), d2 = dot(to, to), out = -dot(OUT, to), on = dot(way, to);
    return out <= 0 || on <= 0 || d2 > 14000 ? 0 : light.screen * out * on / d2 * area / (area + 2 * d2);
  };
  /** Four corners in turn, the first at u0, v0 of its picture and the third at u1, v1. */
  const quad = (p: P3, q: P3, r: P3, s: P3, uv: readonly [number, number, number, number], layer: number, c: Rgb, street = 0) => {
    if (n + 4 > MOST) return;
    const [u0, v0, u1, v1] = uv;
    let by = (_: P3) => c, mid: number | null = null;
    lit = offX = offZ = 0;
    if (sun && layer === T.tree) {
      // all of a tree lies in shade or none of it: its picture is flat, an edge across it would show that
      const r = (s[1] - p[1]) * CROWN + 1;
      mid = p[0] + Math.round((q[0] - p[0]) * 2 + sunward[0] * r * 4) / 4; lit = 1; offZ = sunward[2] * r;
    } else if (sun && layer !== T.bright && layer !== T.glass && layer !== T.water) {
      const flat = unit(cross(sub(q, p), sub(s, p))), up = Math.abs(flat[1]) > .7, side = up ? Math.sign(flat[1]) : Math.sign(dot(flat, sub([4, 60, p[2] - 60], p))) || 1, [gx, gz] = grain(p[0], wide);
      lit = Math.max(0, dot(flat, sun.to) * side);
      if (!up) { offX = flat[0] * side * (gx + .2); offZ = flat[2] * side * (gz + .2); }
    }
    if (Math.abs(p[2] - SCREEN.mid[2]) < 130 && layer !== T.bright && layer !== T.glass) {
      // it faces the side it's seen from: the street
      const flat = unit(cross(sub(q, p), sub(s, p))), way: P3 = dot(flat, sub([4, 60, p[2] - 60], p)) < 0 ? [-flat[0], -flat[1], -flat[2]] : flat;
      by = (at) => { const k = shine(at, way); return [c[0] + k * .82, c[1] + k * .9, c[2] + k]; };
    }
    const put = (at: P3, u: number, v: number) => { if (mid !== null) offX = mid - at[0]; corner(...at, u, v, layer, by(at), street); };
    put(p, u0, v0); put(q, u1, v0); put(r, u1, v1); put(s, u0, v1);
  };
  const floor = (x0: number, x1: number, z0: number, z1: number, y: number, layer: number, c: Rgb, w = 24, h = w) => quad([x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1], [x0 / w, z0 / h, x1 / w, z1 / h], layer, c);
  const seen = (x: number, z: number) => Math.abs(x) < wide * z + 20;

  /** What a house is: its front, its roof, its paint, and how many metres its front's picture covers. */
  interface Look { front: number; roof?: number; paint: Rgb; span?: number; street?: number }
  /** A house: its front, its roof and the side that can be seen from the street. */
  const house = (x0: number, x1: number, z0: number, z1: number, y0: number, y1: number, { front, roof = T.roof, paint, span = 24, street = 1 }: Look) => {
    // (not what hangs in the air)
    if (sun && still && (y0 < 1 || Math.min(x1 - x0, z1 - z0) > 1.5)) casters.push({ at: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]], high: y1 });
    const k = 1 / span, up = 1.1 * k, at = Math.floor(rnd() * 8) / 8, v0 = Math.floor(rnd() * 8) / 8, v1 = v0 + (y1 - y0) * k / up * k * 1.1;
    quad([x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [at, v0, at + Math.max(1, Math.round((x1 - x0) * k * 8)) / 8, v1], front, mul(paint, light.front), street);
    if (x0 > 0) quad([x0, y0, z1], [x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [at + .5, v0, at + .5 + Math.max(1, Math.round((z1 - z0) * k * 8)) / 8, v1], front, mul(paint, light.left), street);
    if (x1 < 0) quad([x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0], [at + .25, v0, at + .25 + Math.max(1, Math.round((z1 - z0) * k * 8)) / 8, v1], front, mul(paint, light.right), street);
    // (in the sun a roof keeps more of its paint, or it would be white)
    const own = sun ? roof === T.plain ? .8 : .5 : .35;
    quad([x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1], [0, 0, 1, 1], roof, mul([lerp(1, paint[0], own), lerp(1, paint[1], own), lerp(1, paint[2], own)], light.top));
  };
  /** A block without windows. */
  const block = (x0: number, x1: number, z0: number, z1: number, y0: number, y1: number, paint: Rgb) => house(x0, x1, z0, z1, y0, y1, { front: T.plain, roof: sun && Math.min(x1 - x0, z1 - z0) > 12 ? T.flat : T.plain, paint, street: .5 });
  let still = true;
  const glow = (x: number, y: number, z: number, size: number, [r, g, bl]: Rgb, k = 1) => { if (seen(x, z)) lights.push(x, y, z, size, r * k, g * k, bl * k); };
  const isNight = light.lamps > .5;
  /** A sign: one of sixteen, on a front that looks at the viewer, or on the side of a house towards the street. */
  const sign = (x: number, y: number, z: number, w: number, h: number, row: number, col: number, side = 0) => {
    const uv = [col / 4 + .004, 1 - (row + 1) / 4 + .004, (col + 1) / 4 - .004, 1 - row / 4 - .004] as const, on: Rgb = isNight ? [.8, .82, .88] : light.lamps ? [.9, .78, .78] : [.86, .88, .92];
    const layer = T.signs, c = on;
    if (side) quad([x, y, z], [x, y, z + side * w], [x, y + h, z + side * w], [x, y + h, z], uv, layer, c, 0);
    else quad([x - w / 2, y, z], [x + w / 2, y, z], [x + w / 2, y + h, z], [x - w / 2, y + h, z], uv, layer, c, 0);
    if (isNight) glow(x, y + h / 2, z - .5, Math.max(w, h) * 1.2, row === 0 ? [.9, .1, .16] : row === 2 ? [.16, .24, .95] : row === 1 ? [.7, .72, .8] : [.2, .5, .42], .16);
  };
  const tree = (x: number, z: number, size: number, c: Rgb, y = 0) => { const flip = rnd() < .5; if (sun) size = Math.round(size * 4) / 4; if (sun && seen(x, z)) { const r = size * CROWN; casters.push({ at: [0, 1, 2, 3, 4, 5].map((i) => [x + Math.cos(i * Math.PI / 3) * r, z + Math.sin(i * Math.PI / 3) * r] as const), high: y + size * .84, low: y }); } if (seen(x, z)) quad([x - size / 2, y, z], [x + size / 2, y, z], [x + size / 2, y + size, z], [x - size / 2, y + size, z], flip && !sun ? [0, 0, 1, 1] : [1, 0, 0, 1], T.tree, c, .5); };
  const leaf = (): Rgb => mul(light.leaf, [.8 + rnd() * .45, .84 + rnd() * .34, .7 + rnd() * .5]);
  const bloom = (): Rgb => mul(light.blossom, [.9 + rnd() * .2, .85 + rnd() * .25, .94 + rnd() * .12]);

  // ── the ground ──
  const soil = mul([1, 1, 1], light.top), sand = mul([.98, .92, .8], light.top), sea = mul(light.water, [1, 1, 1], 1);
  for (let z = 60, step = 0; z < 5200; z += step) {
    step = z < 1500 ? 45 : z < 2400 ? 90 : 700;
    const a = shore(z), c = shore(z + step), far = 5200;
    quad([-far, 0, z], [a, 0, z], [c, 0, z + step], [-far, 0, z + step], [-far / 90, z / 90, a / 90, (z + step) / 90], T.ground, soil);
    quad([a, 0, z], [a + 7, -.6, z], [c + 7, -.6, z + step], [c, 0, z + step], [0, 0, 1, 1], T.plain, sand);
    quad([a + 7, -.6, z], [far, -.6, z], [far, -.6, z + step], [c + 7, -.6, z + step], [a / 130, z / 60, far / 130, (z + step) / 60], T.water, sea);
  }

  // ── the streets ──
  const road = mul([1, 1, 1], light.top), CROSS: number[] = [];
  for (let z = 128; z < 880; z += 74) CROSS.push(z);
  quad([-15, .1, 60], [15, .1, 60], [15, .1, 1008], [-15, .1, 1008], [0, 60 / 24, 1, 1008 / 24], T.avenue, road);
  for (const z of CROSS) {
    const far = Math.min(shore(z) - 14, wide * z + 40);
    quad([-wide * z - 40, .06, z - 6], [far, .06, z - 6], [far, .06, z + 6], [-wide * z - 40, .06, z + 6], [0, 0, 0, 0], T.lane, road);
    // along the street its picture lies crosswise
    const i = n - 4, set = (k: number, u: number, v: number) => { f[(i + k) * 7 + 3] = u; f[(i + k) * 7 + 4] = v; };
    set(0, 0, -wide * z / 24); set(1, 0, far / 24); set(2, 1, far / 24); set(3, 1, -wide * z / 24);
    for (const s of [-1, 1]) quad([-15, .16, z + s * 9 - 2.6], [15, .16, z + s * 9 - 2.6], [15, .16, z + s * 9 + 2.6], [-15, .16, z + s * 9 + 2.6], [0, 0, 1, 1], T.zebra, road);
  }

  const ground = n;

  // ── the houses ──
  const PAINT: Rgb[] = [[.95, .95, .96], [.86, .87, .9], [.74, .77, .82], [.9, .86, .8], [.62, .65, .71], [.98, .98, .98], [.8, .74, .7], [.5, .54, .62]];
  const FRONT = [T.punched, T.punched, T.ribbon, T.balcony, T.balcony, T.panes, T.fins];
  /** Houses that stand for themselves: nothing else is built on their ground. */
  const taken: Array<[number, number, number, number]> = [];
  const own = (x0: number, x1: number, z0: number, z1: number) => { taken.push([x0 - 1, x1 + 1, z0 - 1, z1 + 1]); };
  const free = (x0: number, x1: number, z0: number, z1: number) => taken.every(([a, c, d, e]) => x1 < a || x0 > c || z1 < d || z0 > e);

  // the ones the street is known by
  const red: Rgb = [.94, .16, .2];
  house(-60, -17, 440, 474, 0, 31, { front: T.punched, roof: T.flat, paint: red }); own(-60, -17, 440, 474);
  house(-48, -24, 448, 470, 31, 37, { front: T.fins, paint: red });
  house(-118, -86, 470, 496, 0, 50, { front: T.fins, paint: [.98, .98, .98] }); own(-118, -86, 470, 496);
  block(-119, -85, 469, 497, 50, 57, [.22, .26, .9]); sign(-102, 50.6, 468.6, 22, 6, 2, 0);
  house(-150, -112, 560, 596, 0, 66, { front: T.ribbon, roof: T.flat, paint: [.42, .5, .5] }); own(-150, -112, 560, 596);
  house(-66, -38, 652, 684, 0, 32, { front: T.fins, paint: [.8, .82, .86] }); own(-66, -38, 652, 684); block(-63, -41, 654, 680, 32, 45, [.7, .72, .76]); sign(-52, 32.6, 653.4, 26, 12, 0, 0);
  house(38, 64, 590, 622, 0, 39, { front: T.ribbon, paint: [.92, .82, .52] }); own(38, 64, 590, 622); block(41, 61, 594, 618, 39, 52, [.95, .95, .96]); sign(51, 39.6, 593.4, 24, 12, 1, 1); sign(50, 24, 589.4, 15, 13, 0, 2);
  house(72, 116, 556, 592, 0, 48, { front: T.ribbon, roof: T.flat, paint: [.86, .56, .42] }); own(72, 116, 556, 592);
  house(-66, -17, 372, 404, 0, 26, { front: T.balcony, roof: T.garden, paint: [.9, .9, .92] }); own(-66, -17, 372, 404); block(-46, -20, 376, 398, 26, 41, [.2, .23, .26]); sign(-33, 27.5, 375.4, 22, 12, 3, 3);
  house(17, 58, 446, 476, 0, 34, { front: T.ribbon, paint: [.92, .92, .94] }); own(17, 58, 446, 476); block(16.6, 59, 445, 477, 34, 38, red);
  house(17, 60, 508, 540, 0, 40, { front: T.panes, roof: T.flat, paint: [.7, .74, .8] }); own(17, 60, 508, 540); sign(38, 41, 512, 20, 9, 0, 3);
  house(-58, -17, 516, 548, 0, 44, { front: T.punched, paint: [.55, .5, .52] }); own(-58, -17, 516, 548); sign(-16.6, 14, 520, 9, 28, 0, 3, 1); sign(-36, 45, 517, 18, 8, 3, 1);
  // where the street ends, the corner house with the screen
  own(-Math.max(46, half * .77 + 30), 6, 866, 944);
  // gardens between them
  const lawn = (x0: number, x1: number, z0: number, z1: number, many: number, c = leaf) => { own(x0, x1, z0, z1); floor(x0, x1, z0, z1, .3, T.grass, mul([1, 1.05, .9], light.top), 40); for (let i = 0; i < many; i++) tree(lerp(x0, x1, rnd()), lerp(z0, z1, rnd()), 13 + rnd() * 9, c()); };
  lawn(76, 112, 446, 490, 9); lawn(-330, -200, 470, 610, 70); lawn(178, 268, 640, 760, 60);
  own(48, 74, 318, 344); tree(60, 326, 27, bloom()); tree(70, 334, 19, bloom()); tree(52, 336, 17, bloom());

  for (let row = 0; row < CROSS.length; row++) {
    const z0 = (CROSS[row] ?? 0) + 7, z1 = z0 + 60;
    for (const side of [-1, 1]) for (let x = 16, across = 0; x < Math.min(760, wide * z1 + 60); x += 66, across++) {
      const key = (row * 16 + across) * 2 + (side > 0 ? 1 : 0); rnd = seeded(key);
      const deep = x < 20 ? 2 : 3, depth = 54 / deep, lots = 3 + Math.floor(rnd() * 2) + (deep > 2 ? 1 : 0);
      for (let col = 0; col < deep; col++) for (let i = 0; i < lots; i++) {
        rnd = seeded(1000 + key * 16 + col * 5 + i);
        const a = x + col * depth + rnd() * 1.2, c = x + (col + 1) * depth - 1 - rnd() * 3, w0 = lerp(z0, z1, i / lots) + .6, w1 = lerp(z0, z1, (i + 1) / lots) - 1 - rnd() * 2;
        const x0 = side < 0 ? -c : a, x1 = side < 0 ? -a : c, mid = (x0 + x1) / 2;
        if (!seen(side < 0 ? x1 : x0, w1) || (side > 0 && x1 > shore(w1) - 16) || !free(x0, x1, w0, w1)) continue;
        const dice = rnd(), front = x < 20 && !col;
        if (dice < .1 && !front) { const c = rnd() < .5 ? leaf : bloom; for (let k = 0; k < 4; k++) tree(lerp(x0, x1, rnd()), lerp(w0, w1, rnd()), 9 + rnd() * 8, c()); continue; }
        // along the street they're about as high, more so towards its end, where the viewer is down between them: no single one
        // may cut off the sky for a moment as it passes
        const near = Math.max(0, 1 - Math.abs(mid) / 260), high = front ? (z0 < 620 ? 22 + rnd() * 10 : 29.5 + rnd() * 1.6) : 8 + (rnd() ** 2.4) * (16 + 26 * near) + near * 5;
        const paint = dice > .965 ? [.86, .3, .3] as Rgb : pick(PAINT), look = { front: front && rnd() < .4 ? T.ribbon : pick(FRONT), roof: rnd() < .14 ? T.garden : rnd() < .5 ? T.roof : T.flat, paint };
        house(x0, x1, w0, w1, 0, high, look);
        // what stands on the roof
        if (rnd() < .62) { const rx = lerp(x0 + 2, x1 - 9, rnd()), rz = lerp(w0 + 2, w1 - 8, rnd()); block(rx, rx + 5 + rnd() * 3, rz, rz + 4 + rnd() * 3, high, high + 2.6 + rnd() * 2.4, [.64, .65, .69]); }
        if (front && z0 < 720 && rnd() < .42) sign(side * 16.4, 6 + rnd() * 6, w0 + 2, 3.4, 9 + rnd() * 6, Math.floor(rnd() * 4), 3, 1);
        if (rnd() < (front && z0 < 620 ? .22 : .035)) sign(mid, high + .3, w0 + .6, 12 + rnd() * 6, 5 + rnd() * 2, Math.floor(rnd() * 4), Math.floor(rnd() * 3));
        if (isNight && rnd() < .3) glow(mid + (rnd() - .5) * 14, 2 + rnd() * 3, w0 - 1.5, 1.7, pick([[1, .8, .5], [1, .86, .62], [.8, .9, 1]] as Rgb[]), .8);
      }
    }
  }

  // ── along the street ──
  rnd = seeded(41);
  for (let z = 72; z < 884; z += 12) for (const s of [-1, 1]) {
    block(s * 11.9 - .12, s * 11.9 + .12, z, z + .3, 0, 8.4, [.4, .42, .46]);
    if (light.lamps) glow(s * 11.2, 8.4, z, 1.5, [1, .8, .52], light.lamps * (isNight ? 1.25 : 1.6));
    if (z < 830 && rnd() < .8) tree(s * 13.2, z + 12, 6 + rnd() * 1.6, leaf());
  }
  still = false;
  for (let i = 0; i < 52; i++) {
    const lane = pick([-9.4, -5.6, -2, 2, 5.6, 9.4]), z = 90 + i * 15.1 + rnd() * 6, away = lane > 0;
    const paint = pick([[.95, .95, .97], [.2, .22, .26], [.7, .72, .76], [.8, .2, .2], [.95, .8, .3]] as Rgb[]);
    // (its shade is a part of it, since the map of shades keeps still)
    if (sun) quad([lane - 1, .13, z], [lane + 1.9, .13, z + .7], [lane + 1.9, .13, z + 5], [lane - 1, .13, z + 4.4], [0, 0, 1, 1], T.bright, mul([.3, .32, .37], sun.sky));
    block(lane - .95, lane + .95, z, z + 4.4, .3, 1.05, paint); block(lane - .8, lane + .8, z + 1, z + 3.5, 1.05, 1.65, mul(paint, [.5, .55, .62]));
    if (light.lamps) for (const s of [-.7, .7]) glow(lane + s, .8, away ? z - .1 : z - .1, away ? .55 : .8, away ? [1, .12, .1] : [1, .95, .84], isNight ? 1.2 : .7);
  }

  still = true;

  // ── the corner house where the street ends, and the screen on its front: what the app comes on ──
  rnd = seeded(12);
  /** A place on the house: along its front to the right, up from the ground, and out from the screen's middle towards the street. */
  const onHouse = (u: number, y: number, w: number): P3 => [SCREEN.mid[0] + RIGHT[0] * u + RIGHT[2] * w, y, SCREEN.mid[2] + RIGHT[2] * u - RIGHT[0] * w];
  /** A place on the screen, which leans: from its middle to the right, up it and out of it. */
  const onPane = (u: number, v: number, w: number): P3 => { const { mid } = SCREEN, at = (i: 0 | 1 | 2) => mid[i] + RIGHT[i] * u + UP[i] * v + OUT[i] * w; return [at(0), at(1), at(2)]; };
  const [cc, ss] = [RIGHT[0] ** 2, RIGHT[2] ** 2], both = (a: Rgb, b: Rgb): Rgb => [a[0] * cc + b[0] * ss, a[1] * cc + b[1] * ss, a[2] * cc + b[2] * ss];
  const facing = both(light.front, light.right), aside = both(light.left, light.front), below = mul(light.front, [.4, .4, .42]);
  /** A box that stands turned like the house. Its front and its left end have windows if it's covered with a house's front. */
  const box = (at: (u: number, v: number, w: number) => P3, u0: number, u1: number, v0: number, v1: number, w0: number, w1: number, paint: Rgb, look = T.plain as number, street = 0) => {
    const uv = (m: number) => look === T.plain || look === T.bright ? [0, 0, 1, 1] as const : [0, 0, Math.round(m / 3) / 8, Math.round((v1 - v0) / 3.3) / 8] as const, lit = (by: Rgb) => look === T.bright ? paint : mul(paint, by);
    quad(at(u0, v0, w1), at(u1, v0, w1), at(u1, v1, w1), at(u0, v1, w1), uv(u1 - u0), look, lit(facing), street);
    quad(at(u0, v0, w0), at(u0, v0, w1), at(u0, v1, w1), at(u0, v1, w0), uv(w1 - w0), look, lit(aside), street);
    const flat = look === T.bright ? look : T.plain;
    if (sun && Math.min(u1 - u0, w1 - w0) > 1.5) casters.push({ at: ([[u0, w0], [u1, w0], [u1, w1], [u0, w1]] as const).map(([u, w]) => { const [x, , z] = at(u, v1, w); return [x, z] as const; }), high: at(0, v1, 0)[1] });
    quad(at(u1, v0, w1), at(u1, v0, w0), at(u1, v1, w0), at(u1, v1, w1), [0, 0, 1, 1], flat, lit(facing), street);
    quad(at(u0, v1, w1), at(u1, v1, w1), at(u1, v1, w0), at(u0, v1, w0), [0, 0, 1, 1], flat, lit(light.top));
    quad(at(u0, v0, w0), at(u1, v0, w0), at(u1, v0, w1), at(u0, v0, w1), [0, 0, 1, 1], flat, lit(below));
  };
  const steel: Rgb = [.3, .32, .37], black: Rgb = [.13, .14, .165], tall = SCREEN.h / 2, side = half + 4.2, wall = -3.6;
  // the house: a glazed ground floor under a canopy, dark floors over it, a red sign on the roof
  box(onHouse, -side, side, 5.2, 32, wall - 24, wall, [.5, .53, .6], T.ribbon, .7);
  box(onHouse, -side + .8, side - .8, 0, 5.2, wall - 23, wall - .8, [.2, .22, .26]);
  for (let u = -side + 1.6; u + 4 < side; u += 4.8) box(onHouse, u, u + 4, .5, 4, wall - 1, wall - .7, isNight ? [1.02, .84, .6] : light.lamps ? [.95, .72, .5] : [.5, .62, .72], T.bright);
  box(onHouse, -side - .3, side + .3, 4.7, 5.3, wall - 2, wall + 3, [.62, .64, .7]);
  box(onHouse, -side - .3, side + .3, 32, 33, wall - 24.3, wall + .3, [.75, .76, .8]);
  box(onHouse, -side + 3, -side + 11, 33, 36.5, wall - 18, wall - 9, [.6, .62, .67]); box(onHouse, side - 5, side - 4.8, 33, 43, wall - 6, wall - 5.8, [.6, .62, .67]);
  if (light.lamps) glow(...onHouse(side - 4.9, 43, wall - 6), 2.4, [1, .12, .16], .8);
  quad(onHouse(-side + 2, 33.6, wall - 2), onHouse(-side + 15, 33.6, wall - 2), onHouse(-side + 15, 39.6, wall - 2), onHouse(-side + 2, 39.6, wall - 2), [.004, .754, .246, .996], T.signs, isNight ? [.8, .82, .88] : [.86, .86, .9]);
  // the screen: a steel box on brackets, a lip round its glass, a line of light on the lip, a walk under it and lamps over it
  for (const v of [-tall * .7, 0, tall * .7]) for (const u of [-half + .5, 0, half - .5]) box(onPane, u - .25, u + .25, v - .25, v + .25, -4.6, -2.2, steel);
  const lip = 1, deep = -2.2, out = .4;
  quad(onPane(-half, -tall, 0), onPane(half, -tall, 0), onPane(half, tall, 0), onPane(-half, tall, 0), [0, 0, 1, 1], T.glass, [1, 1, 1]);
  for (const s of [-1, 1]) {
    const [u0, u1] = s < 0 ? [-half - lip, -half] : [half, half + lip], [v0, v1] = s < 0 ? [-tall - lip * 1.3, -tall] : [tall, tall + lip];
    box(onPane, u0, u1, -tall - lip * 1.3, tall + lip, deep, out, black);
    box(onPane, -half, half, v0, v1, deep, out, black);
    const [a, b] = s < 0 ? [-half - .2, -half] : [half, half + .2], [d, e] = s < 0 ? [-tall - .2, -tall] : [tall, tall + .2], line: Rgb = isNight ? [1.05, 1.1, 1.2] : [1, 1.02, 1.06];
    box(onPane, a, b, -tall - .2, tall + .2, .02, out + .03, line, T.bright); box(onPane, -half, half, d, e, .02, out + .03, line, T.bright);
  }
  box(onPane, -half - lip, half + lip, -tall - 2.1, -tall - 1.9, -3.4, 1.7, [.5, .52, .56]);
  for (const v of [-1.35, -.85]) box(onPane, -half - lip, half + lip, -tall + v - .05, -tall + v + .05, 1.6, 1.7, [.55, .57, .62]);
  for (let u = -half - lip; u < half + lip + .1; u += (2 * half + 2 * lip) / 10) box(onPane, u - .05, u + .05, -tall - 2, -tall - .8, 1.6, 1.7, [.55, .57, .62]);
  const lamps = Math.max(2, Math.round(half * 2 / 4.6));
  for (let i = 0; i < lamps; i++) {
    const u = lerp(-half + 1.5, half - 1.5, i / (lamps - 1)), at = onPane(u, tall + 1.9, 2.7);
    box(onPane, u - .07, u + .07, tall + 1, tall + 2.1, -1, 2.6, steel); box(onPane, u - .45, u + .45, tall + 1.75, tall + 2.15, 2.3, 3, [.5, .52, .56]);
    if (light.lamps) glow(...at, 1.5, [.86, .93, 1], light.lamps);
  }
  // its light: round it on the wall, and on the street before it, which mirrors it a little
  if (light.lamps) for (const s of [-1, 1]) for (const v of [-.8, 0, .8]) { glow(...onHouse(s * (half + 1.5), SCREEN.mid[1] + v * tall, wall + .6), 8, [.6, .74, 1], light.lamps * .2); glow(...onHouse(v * half, SCREEN.mid[1] + s * (tall + 1.8), wall + .6), 8, [.6, .74, 1], light.lamps * .2); }
  const from: P3 = [6, 22, 790], soft = (v: number, a: number, b: number) => { const t = Math.min(1, Math.max(0, (b - Math.abs(v)) / (b - a))); return t * t * (3 - 2 * t); };
  /** How bright the street mirrors the screen at a place, for one who comes along it. */
  const mirrored = (p: P3): number => {
    const way = sub([p[0], -p[1], p[2]], [from[0], -from[1], from[2]]), k = dot(OUT, sub(SCREEN.mid, p)) / dot(OUT, way);
    if (k <= 0) return 0;
    const at = sub([p[0] + way[0] * k, p[1] + way[1] * k, p[2] + way[2] * k], SCREEN.mid);
    return light.screen * .42 * soft(dot(RIGHT, at) / half, .7, 1.15) * soft(dot(UP, at) / tall + .7, .7, 1.7);
  };
  // the last piece of the street once more, in small squares that can each be as bright as they need to
  for (let x = -15; x < 15; x += 2) for (let z = 806; z < 910; z += 4) {
    const at: [P3, P3, P3, P3] = [[x, .12, z], [x + 2, .12, z], [x + 2, .12, z + 4], [x, .12, z + 4]], i = n;
    quad(...at, [(x + 15) / 30, z / 24, (x + 17) / 30, (z + 4) / 24], T.avenue, road);
    for (let j = 0; j < 4; j++) { const k = mirrored(at[j]!) * 204, o = (i + j) * STRIDE + 20; [.42, .56, 1].forEach((part, m) => { b[o + m] = Math.min(255, b[o + m]! + k * part); }); }
  }
  // what hangs and stands before it as the viewer comes: cables from house to house with a lamp on them, signs, trees
  for (const [z, high, low] of [[772, 29, 26.4], [776, 29.4, 27], [809, 27.6, 23.6], [813, 28, 24.4], [841, 27, 21.3], [870.6, 20, 18.4], [871, 20.5, 18.9], [871.4, 20, 18.2]] as const) {
    const y = (x: number) => low + (high - low) * (x / 16.5) ** 2;
    for (let x = -16.5; x < 16; x += 3) quad([x, y(x) - .07, z], [x + 3, y(x + 3) - .07, z], [x + 3, y(x + 3) + .07, z], [x, y(x) + .07, z], [0, 0, 1, 1], T.plain, mul(light.front, !sun ? [.3, .32, .36] : z < 780 ? [.85, .87, .92] : [.5, .52, .57]));
  }
  for (const [x, y, z] of [[-3.4, 25.5, 772], [-2.6, 22.6, 809], [-4.4, 20.4, 841]] as const) { block(x - .05, x + .05, z, z + .1, y, y + 1, [.3, .32, .36]); block(x - .45, x + .45, z - .3, z + .3, y - .25, y + .15, [.62, .64, .7]); if (light.lamps) glow(x, y - .3, z, 1.1, [1, .84, .56], light.lamps); }
  for (const s of [-1, 1]) { block(s * 14.6 - .2, s * 14.6 + .2, 870.8, 871.2, 0, 21.6, [.42, .43, .46]); block(s * 14.6 - .1, s * 14.6 + .1, 869.9, 872.1, 19.9, 20.15, [.42, .43, .46]); block(s * 14.6 - .5, s * 14.6 + .5, 870.2, 870.8, 16.6, 18, [.6, .62, .66]); }
  block(-4.4, -.6, 858, 870, .1, .5, [.7, .71, .74]); block(-2.65, -2.35, 864, 864.3, 0, 15.4, [.42, .44, .5]); block(-5.3, .3, 864, 864.2, 15.2, 15.45, [.42, .44, .5]);
  for (const x of [-4.9, -.1]) { block(x - .7, x + .7, 863.8, 864.4, 14.95, 15.25, [.66, .68, .74]); if (light.lamps) glow(x, 14.8, 864, 1.5, [1, .84, .56], light.lamps); }
  sign(-14.3, 11, 846, 3, 14, 0, 3); sign(14.4, 9, 834, 3, 12, 2, 3); sign(-14.4, 13, 792, 3, 12, 1, 3);
  for (const [x, z, size, c] of [[-15.5, 877, 11, bloom()], [-20, 872, 12, leaf()], [-24, 879, 12.5, bloom()], [12.6, 862, 8.5, leaf()], [13.4, 884, 9, bloom()]] as const) tree(x, z, size, c);

  // ── behind the end of the street: the hill, the town along the shore, the skyline ──
  rnd = seeded(7);
  const wood: Array<[number, number, number, number]> = [];
  for (let i = 0; i < 360; i++) {
    const a = rnd() * Math.PI * 2, r = Math.sqrt(rnd()), x = -120 + Math.cos(a) * r * 260, z = 1080 + Math.sin(a) * r * 125;
    if (x < shore(z) - 20) wood.push([x, z, 24 + rnd() * 15, 64 * (1 - r * r) ** .8]);
  }
  for (const [x, z, s, y] of wood) tree(x, z, s, rnd() < .06 && y < 24 ? bloom() : leaf(), y - 6);
  for (let i = 0; i < 90; i++) { const z = 925 + rnd() * 330, x = lerp(-60, shore(z) - 10, rnd()); if (x > 20) tree(x, z, 9 + rnd() * 9, rnd() < .5 ? bloom() : leaf()); }
  for (let i = 0; i < 300; i++) {
    const z = 960 + rnd() * 480, left = -wide * z - 40, x = lerp(left, -260, rnd() ** .8), w = 16 + rnd() * 24;
    if (x + w < shore(z)) house(x, x + w, z, z + 18, 0, 12 + rnd() ** 2 * 46, { front: pick(FRONT), roof: T.roof, paint: pick(PAINT), span: 30, street: .4 });
  }
  for (let i = 0; i < 120; i++) { const z = 930 + rnd() * 160, x = lerp(20, shore(z) - 20, rnd()); if (x > 20) house(x, x + 12 + rnd() * 8, z, z + 12, 0, 7 + rnd() * 9, { front: pick(FRONT), roof: pick([T.roof, T.flat]), paint: pick(PAINT), street: .5 }); }

  const tower = (x: number, z: number, w: number, high: number, look: Partial<Look> = {}) => house(x - w / 2, x + w / 2, z, z + w * .9, 0, high, { front: pick([T.ribbon, T.panes, T.fins, T.punched]), roof: T.flat, paint: pick(PAINT), span: 52, street: .35, ...look });
  for (let i = 0; i < 230; i++) {
    const z = 1500 + rnd() * 560, x = lerp(-900, Math.min(690, shore(z) - 40), rnd() ** .72), mid = Math.exp(-(((x - 240) / 330) ** 2));
    tower(x, z, 26 + rnd() * 26, 34 + rnd() * 44 + mid * (30 + rnd() ** 1.6 * 150));
  }
  // a tall one with a stepped, pointed head
  tower(222, 1600, 46, 268, { front: T.fins, paint: [.8, .84, .92] }); tower(222, 1604, 36, 286, { front: T.fins, paint: [.8, .84, .92] }); tower(222, 1608, 24, 302, { front: T.plain, paint: [.7, .74, .82] }); block(220, 224, 1612, 1616, 302, 330, [.7, .72, .8]);
  // the needle: a mast with a round cabin
  block(65, 71, 1690, 1696, 0, 356, [.86, .88, .94]); block(56, 80, 1682, 1704, 258, 268, [.8, .82, .9]); block(52, 84, 1680, 1706, 268, 276, [.7, .74, .84]); block(60, 76, 1684, 1700, 276, 284, [.8, .82, .9]); block(66.8, 69.2, 1690, 1693, 356, 404, [.86, .88, .94]);
  // the one with the red crown, its edges red
  const crimson: Rgb = isNight ? [1, .12, .3] : light.lamps ? [.74, .24, .24] : [.86, .2, .32], edge = isNight ? T.bright : T.plain;
  tower(378, 1580, 54, 236, { front: T.panes, paint: [.5, .5, .6] }); tower(378, 1584, 40, 262, { front: T.panes, paint: [.5, .5, .6] });
  for (const x of [350, 377, 404]) quad([x - 1.8, 0, 1579], [x + 1.8, 0, 1579], [x + 1.8, 236, 1579], [x - 1.8, 236, 1579], [0, 0, 1, 1], edge, crimson, 0);
  for (let y = 14; y < 236; y += 24) quad([350, y, 1578.6], [404, y, 1578.6], [404, y + 2.6, 1578.6], [350, y + 2.6, 1578.6], [0, 0, 1, 1], edge, mul(crimson, [.7, .7, .7]), 0);
  quad([306, 250, 1583], [450, 250, 1583], [450, 356, 1583], [306, 356, 1583], [0, 0, 1, 1], T.crown, crimson, 0);
  if (isNight) { glow(378, 300, 1582, 62, [.8, .06, .18], .42); glow(378, 120, 1577, 70, [.8, .06, .2], .22); }

  // ── the bridge, and what glows far away ──
  const deck = (x0: number, x1: number, z: number) => { block(x0, x1, z, z + 15, 17, 21.5, [.72, .74, .78]); for (let x = x0 + 30; x < x1; x += 62) block(x - 3, x + 3, z + 4, z + 11, -1, 17, [.6, .62, .67]); if (light.lamps) for (let x = x0; x < x1; x += 20) glow(x, 25, z - .4, 1.8, [1, .76, .44], light.lamps); };
  deck(330, 1400, 640); block(512, 528, 636, 640, 0, 58, [.6, .62, .67]); block(504, 536, 635, 639, 46, 50, [.6, .62, .67]);
  if (light.lamps) { glow(520, 60, 634, 9, [1, .08, .12], .9); glow(68, 408, 1690, 9, [1, .16, .2], .7); }
  // the low sun on the water
  if (light.lamps && !isNight) {
    glow(560, 0, 1000, 210, [1, .6, .26], .2);
    for (let i = 0; i < 420; i++) { const z = 560 + rnd() ** .8 * 900, x = .47 * z + (rnd() + rnd() - 1) * (50 + z * .15), w = 2 + rnd() * 7; if (x > shore(z) + 14) floor(x, x + w, z, z + 1.4 + rnd() * 2, -.4, T.bright, [1.1, .92, .62]); }
  }
  if (isNight) {
    for (let i = 0; i < 260; i++) { const z = 980 + rnd() * 980, x = lerp(-wide * z, Math.min(shore(z) - 10, wide * z), rnd()); glow(x, 3 + rnd() * 12, z - 12, 2.2 + rnd() * 2.4, pick([[1, .78, .5], [.5, .78, 1], [.86, .93, 1], [1, .5, .5]] as Rgb[]), .55); }
    // what the skyline leaves on the water, and the haze its light hangs in
    for (let i = 0; i < 12; i++) glow(100 + i * 32, 10, 1478, 36 + rnd() * 20, pick([[.2, .5, .85], [.7, .34, .4], [.3, .55, .9], [.85, .6, .42]] as Rgb[]), .11);
    for (let i = 0; i < 14; i++) glow(-760 + i * 62, 14, 1490, 60 + rnd() * 30, [.13, .42, .78], .16);
    for (let z = 200; z < 900; z += 50) glow(0, 3, z, 26, [1, .7, .42], .06);
  }

  return { mesh: buf.slice(0, n * STRIDE), corners: n, ground, lights: new Float32Array(lights), casters };
}
