// The sky over the opening's city, as a flat picture far behind it: air, clouds, stars, the mountain with its mast at the left and
// the islands at the right. Owner: SHELL area.
import { seeded, TAU } from "../../draw";
import type { Light, Rgb } from "./light";

/** The picture in the city's metres: how far away, how wide, from what height to what height. */
export const SKY = { z: 5000, x: 4900, low: -300, high: 1900 } as const;
const W = 2048, H = 464;

const css = ([r, g, b]: Rgb, a = 1) => `rgba(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)}, ${a})`;
const mix = (a: Rgb, b: Rgb, t: number): Rgb => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

export function sky(light: Light): HTMLCanvasElement {
  const c = document.createElement("canvas"); c.width = W; c.height = H;
  const g = c.getContext("2d")!, rnd = seeded(5);
  const px = W / (2 * SKY.x), X = (x: number) => (x + SKY.x) * px, Y = (y: number) => H - (y - SKY.low) * H / (SKY.high - SKY.low), sy = H / (SKY.high - SKY.low);
  const air = (list: readonly [Rgb, Rgb, Rgb]) => { const l = g.createLinearGradient(0, Y(1650), 0, Y(60)); l.addColorStop(0, css(list[0])); l.addColorStop(.55, css(list[1])); l.addColorStop(1, css(list[2])); return l; };
  g.fillStyle = air(light.skyL); g.fillRect(0, 0, W, H);
  /** Something for the right side only, stronger and stronger from the middle on. */
  const right = document.createElement("canvas"); right.width = W; right.height = H;
  const r = right.getContext("2d")!;
  const toRight = (fill: CanvasGradient, top: number) => {
    r.globalCompositeOperation = "copy"; r.fillStyle = fill; r.fillRect(0, top, W, H);
    const veil = r.createLinearGradient(W * .3, 0, W * .74, 0); veil.addColorStop(0, "rgba(0,0,0,0)"); veil.addColorStop(1, "#000");
    r.globalCompositeOperation = "destination-in"; r.fillStyle = veil; r.fillRect(0, 0, W, H);
    g.drawImage(right, 0, 0);
  };
  toRight(air(light.skyR), 0);

  if (light.stars) for (let i = 0; i < 420; i++) {
    const x = rnd() * W, y = rnd() ** 1.4 * Y(500), big = rnd() < .05;
    g.fillStyle = css([.6 + rnd() * .3, .86, 1], (.25 + rnd() * .75) * light.stars);
    g.beginPath(); g.arc(x, y, big ? 1.5 : .5 + rnd() * .5, 0, TAU); g.fill();
    if (big) { const l = g.createRadialGradient(x, y, 0, x, y, 7); l.addColorStop(0, css([.3, .8, 1], .5)); l.addColorStop(1, css([.3, .8, 1], 0)); g.fillStyle = l; g.fillRect(x - 7, y - 7, 14, 14); }
  }

  // clouds: heaps of round puffs, light above and shaded below, flat at the foot
  const [bright, shade, strong] = light.cloud;
  const heap = (x: number, y: number, w: number, h: number, a: number) => {
    const p = document.createElement("canvas"); p.width = Math.ceil(w * .65); p.height = Math.ceil(h * .675);
    // soft as they are, half the pixels do
    const q = p.getContext("2d")!; q.scale(.5, .5); q.translate(w * .15, h * 1.25);
    const puffs = Array.from({ length: 48 }, () => { const u = rnd(), high = Math.sin(u * Math.PI) ** .8 * (.55 + .45 * Math.sin(u * 9 + x)); return [u * w, -rnd() * high * h * .82, h * (.1 + .2 * rnd()) * (.5 + high * .7)] as const; }).sort((m, n) => m[1] - n[1]);
    for (const [cx, cy, s] of puffs) { const l = q.createRadialGradient(cx + s * .25, cy - s * .4, s * .15, cx, cy, s); const low = Math.min(1, Math.max(0, 1 + cy / (h * .7))), lit = mix(bright, shade, low * .75); l.addColorStop(0, css(lit)); l.addColorStop(.55, css(mix(lit, shade, .3), .92)); l.addColorStop(1, css(mix(lit, shade, .6), 0)); q.fillStyle = l; q.beginPath(); q.arc(cx, cy, s, 0, TAU); q.fill(); }
    q.globalCompositeOperation = "destination-out"; const foot = q.createLinearGradient(0, -h * .34, 0, h * .06); foot.addColorStop(0, "rgba(0,0,0,0)"); foot.addColorStop(1, "#000"); q.fillStyle = foot; q.fillRect(-w, -h * .34, w * 3, h);
    g.globalAlpha = a; g.drawImage(p, x - w * .15, y - h * 1.25, p.width * 2, p.height * 2); g.globalAlpha = 1;
  };
  for (const [x, y, w, h, a] of [[-2700, 700, 900, 560, .8], [-1250, 380, 1150, 560, .95], [-300, 330, 1000, 700, .9], [900, 330, 1250, 640, .95], [2050, 420, 1500, 1050, 1], [3500, 420, 1300, 760, .9], [-4300, 520, 1400, 700, .8]] as const) heap(X(x), Y(y), w * px, h * sy, a * strong);

  // the slanting light: long thin streaks high up
  if (!light.stars) { g.save(); g.lineCap = "round"; for (const [x, y, len, w, a] of [[-1500, 1720, 1500, 26, .6], [-300, 1760, 700, 12, .4], [450, 1760, 1000, 14, .5], [1000, 1760, 500, 9, .4]] as const) { const l = g.createLinearGradient(X(x), Y(y), X(x + len), Y(y - len * .62)); l.addColorStop(0, css(bright, 0)); l.addColorStop(.4, css(bright, a * strong)); l.addColorStop(1, css(bright, 0)); g.strokeStyle = l; g.lineWidth = w * px * 1.4; g.beginPath(); g.moveTo(X(x), Y(y)); g.lineTo(X(x + len), Y(y - len * .62)); g.stroke(); } g.restore(); }

  // mountains: ridges out of a few waves, lit from above, deeper in haze towards their feet
  const ridge = (from: number, to: number, peak: number, high: number, rough: number, top: Rgb, foot: Rgb, seed: number) => {
    const at = (x: number) => { const u = (x - from) / (to - from), m = u < peak ? u / peak : (1 - u) / (1 - peak), s = m * m * (3 - 2 * m); return high * (s + rough * s * (Math.sin(x * .0061 + seed) * .5 + Math.sin(x * .0137 + seed * 2.3) * .3 + Math.sin(x * .033 + seed * 4.1) * .16 + Math.sin(x * .078 + seed) * .06)); };
    const shape = () => { g.beginPath(); g.moveTo(X(from), Y(-200)); for (let x = from; x <= to; x += 24) g.lineTo(X(x), Y(at(x))); g.lineTo(X(to), Y(-200)); g.closePath(); };
    const l = g.createLinearGradient(0, Y(high), 0, Y(0)); l.addColorStop(0, css(top)); l.addColorStop(1, css(foot)); g.fillStyle = l; shape(); g.fill();
    // lower ridges in front of it, one after the other
    g.save(); shape(); g.clip();
    for (let i = 1; i < 5; i++) {
      const low = 1 - i * .17, deep = mix(top, i % 2 ? mix(top, bright, .22) : [0, 0, 0], .2), l = g.createLinearGradient(0, Y(high * low), 0, Y(high * (low - .5)));
      l.addColorStop(0, css(deep, .55)); l.addColorStop(1, css(deep, 0)); g.fillStyle = l;
      g.beginPath(); g.moveTo(X(from), Y(-200)); for (let x = from; x <= to; x += 24) g.lineTo(X(x), Y(at(x) * low * (.9 + .16 * Math.sin(x * .0041 * (1 + i * .3) + i * 2.4) + .07 * Math.sin(x * .017 + i * 5) + .03 * Math.sin(x * .061 + i)))); g.lineTo(X(to), Y(-200)); g.fill();
    }
    g.restore();
    return at;
  };
  const [far, near] = light.hills, airAt = (x: number) => mix(light.skyL[2], light.skyR[2], Math.max(0, Math.min(1, (x / SKY.x + .4) / .88)));
  ridge(-4900, -3000, .5, 620, .16, mix(far, airAt(-4000), .2), airAt(-4000), 1);
  ridge(-900, 1500, .3, 460, .3, mix(far, airAt(0), .25), airAt(0), 4);
  ridge(1500, 4700, .42, 520, .12, mix(far, airAt(2600), .35), airAt(2600), 7);
  const main = ridge(-3650, 150, .5, 760, .12, near, mix(near, airAt(-2000), .75), 2), mx = -1700;
  // its mast
  g.fillStyle = css(mix(near, bright, .16)); g.beginPath(); g.moveTo(X(mx - 34), Y(main(mx) - 30)); g.lineTo(X(mx - 20), Y(main(mx) + 330)); g.lineTo(X(mx + 20), Y(main(mx) + 330)); g.lineTo(X(mx + 34), Y(main(mx) - 30)); g.fill(); g.fillRect(X(mx - 34), Y(main(mx) + 350), 68 * px, 24 * sy); g.fillRect(X(mx - 5), Y(main(mx) + 440), 10 * px, 90 * sy);
  // the castle on its island at the right
  const isle = mix(far, near, .5); ridge(2850, 4200, .5, 130, .3, isle, airAt(3400), 9);
  g.fillStyle = css(isle); for (const [x, h, w] of [[3360, 250, 60], [3430, 330, 70], [3490, 430, 60], [3550, 300, 74], [3620, 240, 60], [3300, 180, 60]] as const) { g.fillRect(X(x - w / 2), Y(h), w * px, h * sy); g.beginPath(); g.moveTo(X(x - w / 2), Y(h)); g.lineTo(X(x), Y(h + 130)); g.lineTo(X(x + w / 2), Y(h)); g.fill(); }
  // haze lies on the land and the water, in the colour of the air there
  const mist = (c: Rgb) => { const l = g.createLinearGradient(0, Y(330), 0, Y(90)); l.addColorStop(0, css(c, 0)); l.addColorStop(1, css(c, .8)); return l; };
  g.fillStyle = mist(light.airL); g.fillRect(0, 0, W, H); toRight(mist(light.airR), 0);
  return c;
}
