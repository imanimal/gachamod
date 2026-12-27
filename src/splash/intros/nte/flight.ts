// The way through the opening's city (nte.ts) in numbers: where the screen hangs that the app comes on, and from where and which
// way the viewer looks at every moment. The city (lens.ts) and the app's own picture in the screen (nte.ts) are both laid out from
// the same view here, so they lie on each other corner for corner. Metres: x to the right, y up, z away from the viewer, who
// starts at z 0 or so. Owner: SHELL area.

export type P3 = readonly [number, number, number];
export const sub = (a: P3, b: P3): P3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const dot = (a: P3, b: P3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: P3, b: P3): P3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const unit = (a: P3): P3 => { const l = Math.hypot(...a); return [a[0] / l, a[1] / l, a[2] / l]; };

/** How far up the camera sees for each metre ahead. */
export const TALL = .4;
/** The screen: its middle, its height, how far it's turned from the street towards the right (its house stands on the corner where
 *  the street ends) and how far its top leans out over the street, both in radians. It's as wide as the window is for its height. */
export const SCREEN = { mid: [-8, 15, 900] as P3, h: 17, turn: .7, lean: .075 } as const;
const c = Math.cos(SCREEN.turn), s = Math.sin(SCREEN.turn), cl = Math.cos(SCREEN.lean), sl = Math.sin(SCREEN.lean);
/** Along the screen to the right, up it, and out of it to who looks at it. */
export const RIGHT: P3 = [c, 0, s], UP: P3 = [s * sl, cl, -c * sl], OUT: P3 = [s * cl, -sl, -c * cl];
/** Half the screen's width in a window that sees `wide` times as far to each side as the distance. */
export const halfWide = (wide: number) => SCREEN.h / 2 * wide / TALL;

/** The one speed everything goes by: nothing at the start, most a little after the middle, a long way down to nothing. Its sum
 *  from 0 to `x`, as a part of the whole. */
const SUMS = (() => { const n = 1024, sums = new Float64Array(n + 1); for (let i = 1; i <= n; i++) { const x = (i - .5) / n; sums[i] = sums[i - 1]! + x ** 3.3 * (1 - x) ** 2.85; } return sums.map((v) => v / sums[n]!); })();
function gone(x: number): number { const p = Math.min(1, Math.max(0, x)) * (SUMS.length - 1), i = Math.min(SUMS.length - 2, Math.floor(p)); return SUMS[i]! + (SUMS[i + 1]! - SUMS[i]!) * (p - i); }
/** Where the viewer starts, in metres from the screen, and where it fills the window. */
const FAR = 900, NEAR = SCREEN.h / 2 / TALL;
/** The size of the screen in the window at `x` (0 to 1 of the opening), 1 in the end: it grows by equal parts at equal speed. */
export const near = (x: number) => (NEAR / FAR) ** (1 - gone(x));

/** A look at the city: from where, and what is to the right, up and ahead. */
export interface Pose { eye: P3; x: P3; y: P3; z: P3 }
/** The look at the moment the screen is `size` large. High over the roofs at first, soon down in the street and straight along its
 *  right side. So the screen is seen from its left and from above, with its own side showing, and only on the last metres the
 *  viewer swings round in front of it. */
export function poseAt(size: number): Pose {
  const d = NEAR / size, far = d / FAR, there = size ** 3;
  const round = SCREEN.turn * size - .022 * far ** .6 * (1 - there), over = Math.asin(138 / FAR * far ** .42) * (1 - there) - SCREEN.lean * there;
  const eye: P3 = [SCREEN.mid[0] + Math.sin(round) * Math.cos(over) * d, SCREEN.mid[1] + Math.sin(over) * d, SCREEN.mid[2] - Math.cos(round) * Math.cos(over) * d];
  const z = unit(sub(SCREEN.mid, eye)), x = unit(cross([0, 1, 0], z));
  return { eye, x, y: cross(z, x), z };
}

/** A place as `pose` sees it: how far to the right and up it is in the window, from -1 to 1 times how far ahead it is, and that. */
export function seen({ eye, x, y, z }: Pose, wide: number, p: P3): P3 { const v = sub(p, eye); return [dot(v, x) / wide, dot(v, y) / TALL, dot(v, z)]; }

/** The window (W x H, laid out from its middle) onto the screen as `pose` sees it, as a CSS transform. */
export function onScreen(pose: Pose, W: number, H: number): string {
  const wide = TALL * W / H, mid = seen(pose, wide, SCREEN.mid), px = SCREEN.h / H, turned: Pose = { ...pose, eye: [0, 0, 0] };
  const col = (v: P3, k: number) => [v[0] * W / 2 * k, -v[1] * H / 2 * k, 0, v[2] * k];
  const k = 1 / mid[2], right = col(seen(turned, wide, RIGHT), px * k), down = col(seen(turned, wide, UP), -px * k);
  return `matrix3d(${[...right, ...down, 0, 0, 1, 0, ...col(mid, k)].map((v) => v.toFixed(9)).join(",")})`;
}
