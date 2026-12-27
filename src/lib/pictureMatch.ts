// Whether two pictures are the same one, however big, however saved. A picture becomes 24 by 24 averaged colours; two are
// compared by how their light and dark go together (the correlation of the grays), by how far their colours are apart, and by
// the few squares that are furthest apart: a recolour is the same shot with one part of it changed.
//
// Measured on 252 pictures of 70 mods from GameBanana (45 of one character, 25 menus), against the 530 copy it shows. Off /
// colours apart / the sixth square from the worst, at most:
//   the same picture in 220 or full size, or saved again at 40% quality   0.0024 / 2.7 / 12.3      in 100   0.0058 / 3.8 / 19.3
//   0.5% cut off every side   half of them 0.004, at worst 0.024          1% cut off   half of them 0.017
//   its middle, a fifth of its width, in other colours   0.003 / 6.9, but the sixth square 26 for half of them
//   different pictures (31,626 pairs)   the closest two mods 0.028 / 5.8 / 64 (two editions in one scene), the next 0.097
// A difference hash of 8 or 16 squares couldn't tell these apart: 0.071 for the same picture, 0.054 for two different ones.
// Owner: BROWSE area.

/** Squares to a side. */
export const SIDE = 24;
/** What the picture is read at, each side: squeezed to it by the browser, then averaged here. */
export const READ = 96;

export interface Print {
  /** Width over height. */
  ratio: number;
  /** The grays around their average, scaled so that two prints multiplied give their correlation. */
  gray: Float32Array;
  rgb: Uint8Array;
}

/** The print of a picture's pixels (RGBA, `READ` by `READ`), or null for one with nothing on it: a plain cover would be the
 *  same as every other plain cover. */
export function printOf(px: ArrayLike<number>, ratio: number): Print | null {
  const k = READ / SIDE, n = SIDE * SIDE, rgb = new Uint8Array(n * 3), gray = new Float32Array(n);
  let mean = 0;
  for (let y = 0; y < SIDE; y++) for (let x = 0; x < SIDE; x++) {
    let r = 0, g = 0, b = 0;
    for (let v = y * k; v < (y + 1) * k; v++) for (let u = x * k; u < (x + 1) * k; u++) { const i = (v * READ + u) * 4; r += px[i]!; g += px[i + 1]!; b += px[i + 2]!; }
    const at = y * SIDE + x, of = k * k;
    rgb[at * 3] = r / of; rgb[at * 3 + 1] = g / of; rgb[at * 3 + 2] = b / of;
    mean += gray[at] = (r * 0.299 + g * 0.587 + b * 0.114) / of;
  }
  mean /= n;
  let sum = 0;
  for (let i = 0; i < n; i++) { gray[i]! -= mean; sum += gray[i]! * gray[i]!; }
  const len = Math.sqrt(sum);
  if (len / Math.sqrt(n) < 5) return null;
  for (let i = 0; i < n; i++) gray[i]! /= len;
  return { ratio, gray, rgb };
}

/** "same": one picture. "near": most likely the same one with its edges cut, or another shot of the same scene, so somebody has
 *  to look. */
export type Match = "same" | "near";

export function compare(a: Print, b: Print): { is: Match; off: number } | null {
  const wide = Math.abs(a.ratio / b.ratio - 1);
  if (wide > 0.08) return null;
  let dot = 0;
  for (let i = 0; i < a.gray.length; i++) dot += a.gray[i]! * b.gray[i]!;
  const off = 1 - dot;
  if (off > 0.045) return null;
  const apart = Array.from(a.gray, (_, i) => [0, 1, 2].reduce((s, k) => s + Math.abs(a.rgb[i * 3 + k]! - b.rgb[i * 3 + k]!), 0) / 3).sort((x, y) => y - x);
  const mean = apart.reduce((x, y) => x + y) / apart.length;
  if (off <= 0.012 && mean <= 4.5 && apart[5]! <= 13 && wide <= 0.03) return { is: "same", off };
  return mean <= 10 ? { is: "near", off } : null;
}

/** Words that say nothing about which mod it is. */
const COMMON = new Set(("a an and the of for with by in on to from or my new v ver version update updated fix fixed final hd 4k 2k 8k mod mods modded skin skins outfit outfits costume "
  + "nsfw sfw toggle toggles toggleable edition edit preview").split(" "));
const words = (s: string) => s.normalize("NFKD").toLowerCase().match(/[\p{L}\p{M}]+|\p{N}+/gu) ?? [];

/** Two names that can be of one mod: what is left of them without the character and the words every mod has is the same, or half
 *  of the shorter one's words are in the other. */
export function namesTell(mine: string, theirs: string, character: string | null | undefined): boolean {
  const who = new Set(words(character ?? ""));
  const own = (s: string) => new Set(words(s).filter((w) => !COMMON.has(w) && !who.has(w) && !/^\p{N}$/u.test(w)));
  const a = own(mine), b = own(theirs);
  if (!a.size || !b.size) return !a.size && !b.size && words(mine).join() === words(theirs).join();
  const both = [...a].filter((w) => b.has(w)).length;
  return both > 0 && both >= Math.min(a.size, b.size) / 2 || [...a].join("") === [...b].join("");
}
