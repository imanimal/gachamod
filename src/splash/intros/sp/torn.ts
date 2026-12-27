// Torn paint: patches with an edge as paint has where it comes off a wall, and the same patches as grains, in a few variants each. Painted
// once and laid by the dozen where the palace is weathered. Owner: SHELL area.
import { seeded, TAU, type G } from "../../draw";
import { clamp01, paintSheet, type Rnd } from "./brush";

/** How large one is in the game's pixels, and how many different ones there are. */
export const PATCH = 124;
const KINDS = 6;

/** Smooth noise, 0 to 1, which goes on without a seam after `n`. */
export function noise(r: Rnd, n: number) {
  const v = Float32Array.from({ length: n * n }, r), at = (i: number, j: number) => v[((j % n + n) % n) * n + ((i % n) + n) % n]!;
  return (x: number, y: number) => {
    const i = Math.floor(x), j = Math.floor(y), a = x - i, b = y - j, u = a * a * (3 - 2 * a), w = b * b * (3 - 2 * b);
    return (at(i, j) * (1 - u) + at(i + 1, j) * u) * (1 - w) + (at(i, j + 1) * (1 - u) + at(i + 1, j + 1) * u) * w;
  };
}

/** Patches: a line of whole ones and one of the same in grains. */
export type Tear = 0 | 1;
/** Where the pieces on a picture are laid from: whole pixels of it, so a piece at its own size is only copied, never stretched. */
class Onto {
  private g!: G; private k = 1; private left = 0; private top = 0;
  /** The next pieces go on `g`, in the unit it has now. */
  onto(g: G): this { const { a, e, f } = g.getTransform(); this.g = g; this.k = a; this.left = e; this.top = f; g.setTransform(1, 0, 0, 1, 0, 0); return this; }
  protected put(c: HTMLCanvasElement, i: number, j: number, cell: number, x: number, y: number, size: number) {
    let a = Math.round(PATCH * size * this.k);
    if (Math.abs(a - cell) < 3) a = cell;
    this.g.drawImage(c, i * cell, j * cell, cell, cell, Math.round(x * this.k + this.left - a / 2), Math.round(y * this.k + this.top - a / 2), a, a);
  }
}
export class Torn extends Onto {
  private readonly c: HTMLCanvasElement;
  private readonly cell: number;
  private readonly dyed = new Map<string, HTMLCanvasElement>();
  /** For `u` pixels to one of the game's. */
  constructor(u: number, seed: number) {
    super();
    const cell = this.cell = Math.max(48, Math.min(270, Math.round(PATCH * u))), r = seeded(seed ^ 0x7e), n = noise(r, 32), k = cell / PATCH;
    /** How far inside patch `i` a point is (0 its edge). */
    const inside = (i: number, x: number, y: number) => {
      const a = x + i * 7.3, b = y + i * 3.1, rough = .55 - (x * x + y * y) ** .8 * .92 + (.5 * n(a * 2.6, b * 2.6) - .5) * 1.45;
      // where the finer noise can't change a thing it isn't asked for
      if (rough < -.725 || rough > .1) return rough + .36;
      return rough + (.3 * n(a * 6.1, b * 6.1) + .2 * n(a * 14, b * 14)) * 1.45;
    };
    this.c = paintSheet(0, 0, cell * KINDS, cell * 2, 1, (g) => {
      // worked out at half the size, which takes a quarter of the time
      const half = Math.ceil(cell / 2), rough = document.createElement("canvas"), h = rough.getContext("2d")!;
      rough.width = rough.height = half;
      for (let i = 0; i < KINDS; i++) {
        const d = h.createImageData(half, half);
        for (let y = 0, o = 0; y < half; y++) for (let x = 0; x < half; x++, o += 4) {
          const u = 2 * (x + .5) / half - 1, v = 2 * (y + .5) / half - 1;
          // clear of the cell's own edge
          const a = clamp01(inside(i, u, v) * cell * .15) * clamp01((1 - Math.max(Math.abs(u), Math.abs(v))) * cell * .25);
          d.data[o] = d.data[o + 1] = d.data[o + 2] = 255; d.data[o + 3] = 255 * a;
        }
        h.putImageData(d, 0, 0); g.drawImage(rough, i * cell, 0, cell, cell);
        g.fillStyle = "#ffffff";
        g.beginPath();
        for (let j = 0; j < 2600; j++) {
          const u = 1.94 * r() - .97, v = 1.94 * r() - .97;
          if (r() > (inside(i, u, v) + .2) * 1.5) continue;
          const x = (i + .5 + u / 2) * cell, y = (1.5 + v / 2) * cell, size = (.36 + .95 * r() ** 2.5) * k;
          g.moveTo(x + size, y); g.arc(x, y, size, 0, TAU);
        }
        g.fill();
      }
    }).c;
  }
  /** One with its middle at (x, y), `size` times as large as in the game's pixels, in a colour or white. */
  lay(tear: Tear, kind: number, x: number, y: number, size: number, color?: string) {
    let from = color ? this.dyed.get(color) : this.c;
    if (!from) { from = paintSheet(0, 0, this.c.width, this.c.height, 1, (p) => { p.drawImage(this.c, 0, 0); p.globalCompositeOperation = "source-in"; p.fillStyle = color!; p.fillRect(0, 0, this.c.width, this.c.height); }).c; this.dyed.set(color!, from); }
    this.put(from, Math.floor(kind * KINDS), tear, this.cell, x, y, size);
  }
}
