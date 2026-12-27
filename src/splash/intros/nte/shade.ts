// The shades of the opening's city (nte/world.ts) where the sun shines. The sun stands still and so does the city, so what lies in shade is
// worked out once, as a map seen from above: up to what height a place is in shade, which is the sun's way down past the houses' edges.
// The camera (nte/lens.ts) only has to compare. A second, small map holds how high the houses round a place stand, for the corners that see
// little sky. Owner: SHELL area.
import type { P3 } from "./flight";

/** What throws a shade: its outline from above, corner by corner and bulging everywhere, its height, and how far down its shade is followed. */
export interface Caster { at: ReadonlyArray<readonly [x: number, z: number]>; high: number; low?: number }
export interface Shades { w: number; h: number; shade: Uint16Array; rw: number; rh: number; round: Uint8Array; reach: number }

const W = 1280, H = 2048, RW = 384, RH = 320;
/** Where the map begins and ends along the street, and the heights that count as all of a pixel in the two. */
export const FROM = 60, TO = 1130, TOP = 110, ROUND = 60;
/** It's fine along the main street and coarser and coarser to the sides: this many metres from the street by the half. */
export const FINE = 40;
/** How far it goes to each side in a window that sees `wide` times as far as the distance. */
const reachOf = (wide: number) => Math.min(800, wide * TO + 60);

/** How wide and how deep a pixel of the map is at `x`, in metres. */
export const grain = (x: number, wide: number): readonly [number, number] => [Math.hypot(FINE, x) * 2 * Math.asinh(reachOf(wide) / FINE) / W, (TO - FROM) / H];

/** `sun`: the way to it. */
export function shades(casters: readonly Caster[], sun: P3, wide: number): Shades {
  const shade = new Uint16Array(W * H), reach = reachOf(wide), flat = Math.hypot(sun[0], sun[2]), sx = sun[0] / flat, sz = sun[2] / flat, fall = sun[1] / flat, one = 65535 / TOP;
  const k = Math.asinh(reach / FINE), step = (TO - FROM) / H, col = (x: number) => (Math.asinh(x / FINE) / k + 1) * W / 2 - .5, row = (z: number) => (z - FROM) / step - .5, xs = Float64Array.from({ length: W }, (_, i) => FINE * Math.sinh(((i + .5) / W * 2 - 1) * k));
  const high = new Float32Array(RW * RH), rx = RW / (2 * reach), rz = RH / (TO - FROM);
  for (const { at, high: top, low = 0 } of casters) {
    let x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9, turn = 0;
    at.forEach(([x, z], i) => { const [xx, zz] = at[(i + 1) % at.length]!; turn += x * zz - xx * z; x0 = Math.min(x0, x); x1 = Math.max(x1, x); z0 = Math.min(z0, z); z1 = Math.max(z1, z); });
    // on the way to the sun a place comes in through the edges that look away from it and out through the others: how far off each is, by x and z
    const into: number[][] = [], out: number[][] = [];
    at.forEach(([x, z], i) => { const [xx, zz] = at[(i + 1) % at.length]!, s = Math.sign(turn), nx = (zz - z) * s, nz = (x - xx) * s, on = nx * sx + nz * sz; if (Math.abs(on) > 1e-6) (on < 0 ? into : out).push([-nx / on, -nz / on, (nx * x + nz * z) / on]); });
    // it has come in where it stands already, and doesn't go farther than the shade is long
    const far = (top - low) / fall; into.push([0, 0, 0]); out.push([0, 0, far]);
    const n = into.length, a = [0, 0, 0], b = [0, 0, 0];
    for (let r = Math.max(0, Math.ceil(row(z0 + Math.min(0, -sz * far)))), end = Math.min(H - 1, Math.floor(row(z1 + Math.max(0, -sz * far)))); r <= end; r++) {
      const z = FROM + (r + .5) * step, line = r * W; let left = -reach, right = reach;
      for (let i = 0; i < n; i++) { a[i] = into[i]![0]!; b[i] = into[i]![1]! * z + into[i]![2]!; }
      // in shade it is where every way in comes before every way out
      for (let i = 0; i < n; i++) for (const e of out) { const da = a[i]! - e[0]!, db = e[1]! * z + e[2]! - b[i]!; if (Math.abs(da) < 1e-9) { if (db < 0) right = -1e9; } else if (da > 0) right = Math.min(right, db / da); else left = Math.max(left, db / da); }
      if (left > right) continue;
      // (a house comes in over two edges, a tree's crown over three)
      const [a0, a1, a2] = a as [number, number, number], [b0, b1, b2] = b as [number, number, number];
      for (let c = Math.max(0, Math.ceil(col(left))), last = Math.min(W - 1, Math.floor(col(right))); c <= last; c++) {
        const x = xs[c]!, v0 = a0 * x + b0, v1 = a1 * x + b1, v2 = a2 * x + b2; let from = v0 > v1 ? v0 : v1; if (v2 > from) from = v2; if (from < 0) from = 0;
        const v = (top - from * fall) * one;
        if (v > shade[line + c]!) shade[line + c] = v;
      }
    }
    for (let r = Math.max(0, Math.round((z0 - FROM) * rz)), re = Math.min(RH, Math.round((z1 - FROM) * rz)); r < re; r++) for (let c = Math.max(0, Math.round((x0 + reach) * rx)), ce = Math.min(RW, Math.round((x1 + reach) * rx)); c < ce; c++) if (top > high[r * RW + c]!) high[r * RW + c] = top;
  }
  // the heights, spread out over some ten metres
  const soft = (from: Float32Array, n: number, next: number, lines: number, line: number, by: number) => {
    const to = new Float32Array(from.length);
    for (let l = 0; l < lines; l++) { let sum = 0; const at = (i: number) => from[l * line + Math.min(n - 1, Math.max(0, i)) * next]!; for (let i = -by; i <= by; i++) sum += at(i); for (let i = 0; i < n; i++) { to[l * line + i * next] = sum / (2 * by + 1); sum += at(i + by + 1) - at(i - by); } }
    return to;
  };
  let all: Float32Array = high; const bx = Math.max(1, Math.round(4.5 * rx)), bz = Math.max(1, Math.round(4.5 * rz));
  for (let i = 0; i < 2; i++) all = soft(soft(all, RW, 1, RH, RW, bx), RH, RW, RW, 1, bz);
  return { w: W, h: H, shade, rw: RW, rh: RH, round: Uint8Array.from(all, (v) => Math.min(255, v * 255 / ROUND)), reach };
}
