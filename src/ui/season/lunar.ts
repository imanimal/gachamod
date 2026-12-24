// Lunar New Year: paper lanterns fly up from the floor, scraps of red and gold paper come down as after firecrackers,
// and red lanterns hang under the title bar. Owner: SETTINGS/AI area.
import { drift, DEPTHS } from "./drift";
import { dresser } from "./dress";
import { glow, hash, TAU, type Kit, type Scene } from "./kit";

const SKY = [5, 6.5, 8.5, 10.5, 13, 16], BITS = [1.4, 1.8, 2.3, 2.8, 3.3, 4];

export function lunar(k: Kit): Scene {
  const { look } = k, { cord, thread } = dresser(k);
  const sky = drift(k, {
    per: 15, rise: true, speed: [8, 24], alpha: [.45, .92], sway: 14,
    kinds: [Array.from({ length: DEPTHS }, (_, i) => k.both((c) => look.shape("sky", SKY[i]!, { a: c.warm, d: c.light ? "#fff3c4" : "#fff6d0" }, c)))],
    ...(look.snap ? {} : { halo: k.both((c) => glow(34, c.warm)) }),
  });
  const paper = drift(k, {
    per: 26, speed: [16, 42], alpha: [.45, .9], sway: 16, spin: 1.4, tumble: true,
    kinds: k.tones[0].flecks.map((_, n) => Array.from({ length: DEPTHS }, (_x, i) => k.both((c) => look.shape("fleck", BITS[i]!, { a: c.flecks[n]! }, c)))),
  });
  const small = k.both((c) => look.shape("lantern", 5, { a: c.red, b: c.gold, c: "rgb(255 210 120 / .55)" }, c));
  const big = k.both((c) => look.shape("lantern", 11, { a: c.red, b: c.gold, c: "rgb(255 210 120 / .5)" }, c));
  const light = k.both((c) => glow(16, c.warm)), wide = k.both((c) => glow(34, c.red));

  return {
    step(dt) { sky.step(dt); paper.step(dt); },
    air(g) { sky.draw(g); paper.draw(g); },
    dress(g) {
      cord(g, 4, 49.3, 1, (i, x, y, lean) => {
        const s = k.surf(x, y + 6), on = .5 + .5 * Math.sin(k.t * .7 + hash(i) * TAU);
        if (!look.snap) k.put(g, light[s], x, y + 7, .3 + .3 * on);
        k.put(g, small[s], x - lean * 7, y + 6.5, 1, lean * 1.4);
      });
      // a pair at the page's two ends
      for (const [i, x] of [k.pane.x + 2, k.w - 26].entries()) {
        const lean = look.sway ? Math.sin(k.t * .8 + i * 2) * .07 + k.wind * .08 : 0, y = k.ledge + 24, s = k.surf(x + 4, y);
        if (!look.snap) k.put(g, wide[s], x, y, .45);
        thread(g, [[x, k.ledge], [x - lean * 12, y - 10]], k.tones[s].gold, 1, 1);
        k.put(g, big[s], x - lean * 22, y, 1, lean);
      }
    },
  };
}
