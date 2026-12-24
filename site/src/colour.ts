// Colours by how light, how vivid and which hue they are (OKLCH, Björn Ottosson). Mixed that way, one goes to another round the
// colour wheel and stays as vivid as both are. Mixed as red, green and blue, orange goes to violet through grey.
export type Lch = [light: number, vivid: number, hue: number];
const line = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4), curve = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);

export function toLch(hex: string): Lch {
  const [r, g, b] = [1, 3, 5].map((i) => line(parseInt(hex.slice(i, i + 2), 16) / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, Math.hypot(A, B), Math.atan2(B, A)];
}
/** Red, green and blue, 0 to 1. */
export function toRgb([L, C, h]: Lch): number[] {
  const A = C * Math.cos(h), B = C * Math.sin(h);
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3, m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3, s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s].map((v) => curve(Math.max(0, Math.min(1, v))));
}
/** A part `k` (0 to 1) of the way from one to the other. A colour that's nearly grey has no hue of its own: it takes the other's. */
export function towards(a: Lch, b: Lch, k: number): Lch {
  const from = a[1] < 0.02 ? b[2] : a[2], to = b[1] < 0.02 ? from : b[2], turn = Math.atan2(Math.sin(to - from), Math.cos(to - from));
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, from + turn * k];
}
