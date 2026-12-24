// Valentine's Day: rose petals turning over as they come down, a garland of hearts under the title bar, and a love
// letter that flies past now and then with a dotted line behind it. Owner: SETTINGS/AI area.
import { drift, DEPTHS } from "./drift";
import { dresser } from "./dress";
import { bake, between, TAU, type Kit, type Scene } from "./kit";

const SIZES = [2.6, 3.4, 4.4, 5.6, 7, 8.8];
interface Mail { x: number; y: number; dir: number; t: number; path: Array<[number, number]> }

export function valentine(k: Kit): Scene {
  const { look } = k, { cord } = dresser(k);
  const petals = drift(k, {
    per: 34, speed: [15, 40], alpha: [.45, .9], sway: 30, spin: .9, tumble: true,
    kinds: k.tones[0].petals.map((_, n) => Array.from({ length: DEPTHS }, (_x, i) => k.both((c) => look.shape("petal", SIZES[i]!, { a: c.petals[n]!, b: c.light ? "rgb(120 20 50 / .35)" : "rgb(255 255 255 / .45)" }, c)))),
  });
  const hearts = k.tones[0].petals.map((_, n) => k.both((c) => look.shape("heart", n === 1 ? 4.6 : 3.6, { a: n === 1 ? c.heart : c.petals[n]! }, c)));
  const letter = k.both((c) => look.shape("letter", 11, { a: c.letter, b: c.letterEdge, d: c.seal }, c));
  const mark = k.both((c) => bake(2, (g) => { g.beginPath(); g.arc(0, 0, 1.1, 0, TAU); g.fillStyle = c.heart; g.fill(); }));
  let mail: Mail | null = null, next = 1.6, gap = 0;

  return {
    step(dt) {
      petals.step(dt);
      if (!mail && (next -= dt) < 0) { const dir = Math.random() < .5 ? 1 : -1; mail = { x: dir > 0 ? -24 : k.w + 24, y: k.ledge + between(70, k.h * .5), dir, t: 0, path: [] }; }
      if (!mail) return;
      mail.t += dt; mail.x += mail.dir * dt * (92 + 34 * Math.sin(mail.t * 1.4));
      if ((gap -= dt) < 0) { gap = .11; mail.path.push([mail.x, mail.y + Math.sin(mail.t * 1.4) * 30]); if (mail.path.length > 20) mail.path.shift(); }
      if (mail.x < -260 || mail.x > k.w + 260) { mail = null; next = between(12, 22); }
    },
    air(g) {
      petals.draw(g);
      if (!mail) return;
      mail.path.forEach(([x, y], i) => k.put(g, mark[k.surf(x, y)], x, y, i / mail!.path.length * .7));
      const y = mail.y + Math.sin(mail.t * 1.4) * 30;
      k.put(g, letter[k.surf(mail.x, y)], mail.x, y, 1, Math.cos(mail.t * 1.4) * .3 * mail.dir - .08);
    },
    dress(g) {
      cord(g, 5, 29.6, 1, (i, x, y, lean) => { const s = k.surf(x, y + 6); k.put(g, hearts[i % hearts.length]![s], x - lean * 5, y + 4, 1, lean * 1.6); });
    },
  };
}
