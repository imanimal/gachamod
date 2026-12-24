// Winter: snow falls the whole time, settles on the title bar and the floor, deeper the longer the window is open, and
// a string of lights glows under the title bar. Owner: SETTINGS/AI area.
import { drift, DEPTHS } from "./drift";
import { dresser } from "./dress";
import { clamp, glow, hash, TAU, wave, type Kit, type Scene } from "./kit";

const SIZES = [1, 1.3, 1.8, 2.8, 4.2, 5.8];

export function winter(k: Kit): Scene {
  const { cord, snow } = dresser(k);
  // some lies there from the start, and it's full depth after about three minutes
  let deep = .6;
  const fell = new Float32Array(2048);
  const flakes = drift(k, {
    per: 88, speed: [13, 46], alpha: [.46, .88], sway: 15, spin: .5,
    kinds: [Array.from({ length: DEPTHS }, (_, i) => k.both((c) => k.look.flake(SIZES[i]!, c)))],
    land: (x, near) => {
      const i = Math.floor(clamp(x, 0, k.w) / 8);
      if (near < .25 || hash(x + near) > .4) return false;
      fell[i] = Math.min(1.8, fell[i]! + .5);
      return true;
    },
  });
  const ledge = (x: number) => {
    const at = x / 8, i = Math.floor(at), extra = fell[i]! + ((fell[i + 1] ?? 0) - fell[i]!) * (at - i);
    return (.4 + 7 * wave(x / 58) ** 1.3 * (.62 + .38 * wave(x / 17 + 50))) * deep + extra * .6;
  };
  const floor = (x: number) => (2 + 13 * wave(x / 170 + 9) ** 1.5 + 1.8 * wave(x / 34)) * deep;

  const count = k.tones[0].bulbs.length;
  const bulbs = Array.from({ length: count }, (_, i) => k.both((c) => k.look.shape("bulb", 3.7, { a: c.bulbs[i]!, b: c.cord }, c)));
  const halos = Array.from({ length: count }, (_, i) => k.both((c) => glow(12, c.bulbs[i]!)));

  return {
    step(dt) {
      deep = Math.min(1, deep + dt / 450);
      for (let i = 0; i < fell.length; i++) fell[i]! *= 1 - dt * .012;
      flakes.step(dt);
    },
    air: flakes.draw,
    dress(g) {
      snow(g, k.h, floor);
      snow(g, k.ledge, ledge);
      cord(g, 4.5, 24.6, 1, (i, x, y, lean) => {
        const s = k.surf(x, y + 6), n = i % count, on = .5 + .5 * Math.sin(k.t * .8 + hash(i) * TAU);
        if (!k.look.snap) k.put(g, halos[n]![s], x, y + 5, (.16 + .5 * on) * (k.tones[s].light ? .7 : 1));
        k.put(g, bulbs[n]![s], x - lean * 5, y + (k.look.snap ? 4 : 3.6), k.look.snap ? .35 + .65 * on : .72 + .28 * on, lean);
      });
    },
  };
}
