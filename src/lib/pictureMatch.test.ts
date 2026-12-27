import { describe, expect, it } from "vitest";
import { compare, namesTell, printOf, READ } from "./pictureMatch";

/** A picture of soft patches, the same for the same `seed`, read at READ by READ. `cut`: that share of every side is gone;
 *  `noise`: how far each pixel is off, as saving it again does. */
function pixels(seed: number, { cut = 0, noise = 0, patch = 0 } = {}): Uint8ClampedArray {
  let s = seed;
  const rnd = () => ((s = (s * 16807) % 2147483647) / 2147483647);
  const spots = Array.from({ length: 24 }, () => ({ x: rnd(), y: rnd(), r: 0.05 + rnd() * 0.2, c: [rnd() * 255, rnd() * 255, rnd() * 255] }));
  let q = 7;
  const off = () => ((q = (q * 48271) % 2147483647) / 2147483647 - 0.5) * 2 * noise;
  const px = new Uint8ClampedArray(READ * READ * 4);
  for (let y = 0; y < READ; y++) for (let x = 0; x < READ; x++) {
    const u = cut + ((x + 0.5) / READ) * (1 - 2 * cut), v = cut + ((y + 0.5) / READ) * (1 - 2 * cut);
    const c = [90, 90, 100];
    for (const p of spots) { const d = Math.hypot(u - p.x, v - p.y) / p.r; if (d < 1) for (let k = 0; k < 3; k++) c[k] = c[k]! * d + p.c[k]! * (1 - d); }
    // somebody else wearing something else in the same scene
    if (patch && Math.hypot(u - 0.5, v - 0.55) < patch) { c[0] = 230; c[1] = 40; c[2] = 60; }
    for (let k = 0; k < 3; k++) px[(y * READ + x) * 4 + k] = c[k]! + off();
    px[(y * READ + x) * 4 + 3] = 255;
  }
  return px;
}
const print = (px: Uint8ClampedArray, ratio = 1.78) => printOf(px, ratio)!;

describe("compare", () => {
  const a = print(pixels(11));
  it("knows a picture that was made smaller or saved again", () => {
    expect(compare(a, print(pixels(11, { noise: 12 }), 1.786))?.is).toBe("same");
  });
  it("isn't sure of one with its edges cut", () => {
    expect(compare(a, print(pixels(11, { cut: 0.02 })))?.is).toBe("near");
  });
  it("doesn't take another outfit in the same scene for the same picture", () => {
    expect(compare(a, print(pixels(11, { patch: 0.12 })))?.is).not.toBe("same");
  });
  it("tells different pictures and shapes apart", () => {
    for (let s = 20; s < 60; s++) expect(compare(a, print(pixels(s)))).toBeNull();
    expect(compare(a, print(pixels(11), 0.56))).toBeNull();
  });
  it("knows nothing by a plain cover", () => {
    expect(printOf(new Uint8ClampedArray(READ * READ * 4).fill(40), 1)).toBeNull();
  });
});

describe("namesTell", () => {
  const same: Array<[string, string, string | null]> = [
    ["Bakery Ellen", "Bakery-Ellen (+NSFW)", "Ellen Joe"], ["ellen_coca_cola_v2", "Ellen - Coca Cola Collab", "Ellen Joe"], ["Ellen Joe", "Ellen Joe", "Ellen Joe"],
    ["Goth Ellen [Toggles]", "Goth Ellen", "Ellen Joe"], ["雷电将军 泳装", "雷电将军泳装", null], ["CuteComfyCardigan", "Ellen - Cute Comfy Cardigan", "Ellen Joe"],
  ];
  const not: Array<[string, string, string | null]> = [
    ["Ellen Joe", "Goth Ellen", "Ellen Joe"], ["Ellen NSFW mod v2", "Ellen Maid NSFW v2", "Ellen Joe"], ["Beach Walk", "Night Shift", null], ["mod", "Skin", null],
  ];
  it.each(same)("%s is %s", (a, b, who) => expect(namesTell(a, b, who)).toBe(true));
  it.each(not)("%s isn't %s", (a, b, who) => expect(namesTell(a, b, who)).toBe(false));
});
