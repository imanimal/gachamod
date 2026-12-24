// Halloween: fog along the floor with embers rising out of it, eyes that open in the dark and shut when the pointer
// comes near, bats crossing now and then, webs in the corners with a spider that climbs away from the pointer, and
// lit pumpkins on the floor. Owner: SETTINGS/AI area.
import { drift, DEPTHS } from "./drift";
import { dresser } from "./dress";
import { between, clamp, ease, glow, hash, TAU, wave, type Ctx, type Kit, type Scene } from "./kit";

const FLAPS = [1, .5, 0, -.5, -1];
interface Bat { x: number; y: number; dir: number; v: number; size: number; ph: number; arc: number }
interface Eyes { x: number; y: number; t: number; life: number; shut: number }

export function halloween(k: Kit): Scene {
  const { thread, dot } = dresser(k), look = k.look, halftone = k.theme === "zzz";
  const embers = drift(k, {
    per: 20, rise: true, speed: [12, 34], alpha: [.35, .9], sway: 20,
    kinds: [Array.from({ length: DEPTHS }, (_, i) => k.both((c) => look.snap ? look.shape("fleck", 1, { a: c.ember }, c) : glow(1.8 + i * .5, c.ember, .3)))],
  });

  const puff = k.both((c) => glow(150, c.fog));
  const puffs = Array.from({ length: 8 }, (_, i) => ({ x: hash(i + 3), v: 5 + 9 * hash(i + 40), low: hash(i + 80), wide: 1.5 + hash(i + 9) }));
  const fog = (g: Ctx) => {
    if (look.snap || halftone) {
      // printed fog: dots that shrink (New Eridu) or dim (Dot Matrix) with height
      const gap = look.snap ? look.snap * 2 : 7;
      for (let row = 0; row < 7; row++) for (let x = (row % 2) * gap / 2; x < k.w; x += gap) {
        const v = wave(x / 90 + k.t * .16) * .75 + wave(x / 31 - k.t * .22) * .35 - row / 7, y = k.h - 2 - row * gap * .8;
        if (v <= .06) continue;
        const c = k.tones[k.surf(x, y)];
        if (look.snap) { dot(g, x, y, c.fog, Math.min(.4, v * .6)); continue; }
        k.plain(g, .5); g.fillStyle = c.fog; g.beginPath(); g.arc(x, y, Math.min(3.2, v * 4.4), 0, TAU); g.fill();
      }
      return;
    }
    for (const p of puffs) {
      const span = k.w + 700, x = ((p.x * span + k.t * p.v + k.wind * 10) % span) - 350, y = k.h + 46 - p.low * 34;
      k.put(g, puff[k.surf(clamp(x, 0, k.w - 1), k.h - 2)], x, y, .24 + .09 * Math.sin(k.t * .3 + p.x * 9), 0, p.wide);
    }
  };

  // bats: a small flock every so often, the first one soon
  const shapes = FLAPS.map((f) => [5.5, 7.5, 10].map((s) => k.both((c) => look.shape("bat", s, { a: c.bat }, c, f))));
  let bats: Bat[] = [], flock = 1.2;
  const flyBats = (dt: number) => {
    if ((flock -= dt) < 0) {
      flock = between(10, 18);
      const dir = Math.random() < .5 ? 1 : -1, y = k.ledge + between(40, k.h * .42), n = Math.floor(between(2, 6));
      for (let i = 0; i < n; i++) bats.push({ x: (dir > 0 ? 0 : k.w) - dir * (30 + i * between(22, 48)), y: y + between(-34, 34), dir, v: between(120, 190), size: Math.floor(Math.random() * 3), ph: Math.random() * TAU, arc: between(16, 46) });
    }
    for (const b of bats) b.x += b.dir * b.v * dt;
    bats = bats.filter((b) => (b.dir > 0 ? b.x < k.w + 40 : b.x > -40));
  };
  const drawBats = (g: Ctx) => {
    for (const b of bats) {
      const y = b.y + Math.sin(b.x * .009 + b.ph) * b.arc + Math.sin(k.t * 9 + b.ph) * 2.5, beat = .5 + .5 * Math.sin(k.t * (look.poses ? 20 : 26 - b.size * 4) + b.ph);
      k.put(g, shapes[Math.round(beat * (FLAPS.length - 1))]![b.size]![k.surf(b.x, y)], b.x, y, .85, b.dir * .12 * Math.cos(b.x * .009 + b.ph));
    }
  };

  // eyes: in the sidebar's empty foot, where nothing has to be read
  const eyes: Eyes[] = [];
  let open = 2.2;
  const watch = (dt: number) => {
    if ((open -= dt) < 0 && eyes.length < 2) {
      const [from, to] = k.pane.x > 60 ? [26, k.pane.x - 26] : [k.pane.x + k.pane.w + 26, k.w - 26];
      eyes.push({ x: between(from, to), y: k.h * between(.68, .84), t: 0, life: between(4, 8), shut: 0 });
      open = between(2.5, 6);
    }
    for (const e of eyes) {
      e.t += dt;
      if (Math.hypot(e.x - k.pointer.x, e.y - k.pointer.y) < 130) e.shut = 1;
      if (e.shut) e.life = Math.min(e.life, e.t + .16);
    }
    for (let i = eyes.length - 1; i >= 0; i--) if (eyes[i]!.t > eyes[i]!.life) eyes.splice(i, 1);
  };
  const drawEyes = (g: Ctx) => {
    for (const e of eyes) {
      const blink = [1.6, 1.95, 3.7].some((at) => Math.abs(e.t - at) < .09) ? .1 : 1;
      const lid = Math.min(ease(e.t / .5), ease((e.life - e.t) / .16)) * blink, c = k.tones[k.surf(e.x, e.y)];
      if (look.snap) { if (lid > .3) { dot(g, e.x - 3.5, e.y, c.eye, 1); dot(g, e.x + 3.5, e.y, c.eye, 1); } continue; }
      for (const m of [-1, 1]) {
        k.plain(g, .92); g.translate(e.x + m * 5.6, e.y); g.rotate(m * .22); g.scale(1, Math.max(.06, lid));
        g.fillStyle = c.eye; g.shadowColor = c.eye; g.shadowBlur = c.light ? 0 : 6 * k.sharp; g.beginPath(); g.ellipse(0, 0, 3.7, 2.7, 0, 0, TAU); g.fill();
        g.shadowBlur = 0; g.fillStyle = "#120805"; g.beginPath(); g.ellipse(0, 0, .8, 2.2, 0, 0, TAU); g.fill();
      }
    }
  };

  // webs, and the spider on its thread
  const bug = k.both((c) => look.shape("spider", 5.5, { a: c.light ? c.bat : c.web, d: c.eye }, c));
  let hang = 26, goal = 58, rest = 5;
  const web = (g: Ctx, x: number, r: number, m: 1 | -1) => {
    const c = k.tones[k.surf(clamp(x, 0, k.w - 1), k.ledge + 8)], y = k.ledge, spokes = [0, .3, .62, .94, 1.25, TAU / 4], alpha = c.light ? .6 : .5;
    const to = (a: number, d: number): [number, number] => [x + m * Math.cos(a) * d, y + Math.sin(a) * d];
    for (const [i, a] of spokes.entries()) thread(g, [[x, y], to(a, r * (.86 + .16 * hash(i + r)))], c.web, alpha, .8);
    for (const ring of [.28, .48, .68, .86]) for (let i = 1; i < spokes.length; i++) {
      const a = spokes[i - 1]!, b = spokes[i]!;
      // each run sags toward the corner
      thread(g, [to(a, r * ring), to((a + b) / 2, r * ring * .88), to(b, r * ring)], c.web, alpha, .7);
    }
  };

  const lamps = [{ at: 0, x: 4, s: 8 }, { at: 1, x: -43, s: 12.5 }, { at: 1, x: -17, s: 8.5 }].map((l) => ({ ...l, pic: k.both((c) => look.shape("pumpkin", l.s, { a: c.pumpkin, b: c.stem, d: c.candle }, c)) }));
  const candle = k.both((c) => glow(34, c.warm));

  return {
    step(dt) {
      embers.step(dt); flyBats(dt); watch(dt);
      const sx = k.pane.x + k.pane.w * .82, near = Math.hypot(sx - k.pointer.x, k.ledge + hang - k.pointer.y) < 110;
      if ((rest -= dt) < 0) { goal = between(18, 92); rest = between(5, 11); }
      hang += ((near ? 9 : goal) - hang) * Math.min(1, dt * (near ? 5 : .7));
    },
    air(g) { fog(g); embers.draw(g); drawEyes(g); drawBats(g); },
    dress(g) {
      web(g, k.w, 66, -1);
      web(g, k.pane.x > 60 ? k.pane.x : 0, 36, 1);
      const sx = k.pane.x + k.pane.w * .82 + (look.snap ? 0 : Math.sin(k.t * .9) * hang * .03), y = k.ledge + hang, s = k.surf(sx, y);
      thread(g, [[k.pane.x + k.pane.w * .82, k.ledge], [sx, y - 4]], k.tones[s].web, .7, .8);
      k.put(g, bug[s], sx, y, 1, look.snap ? 0 : Math.sin(k.t * .9) * .08);
      for (const [i, l] of lamps.entries()) {
        const x = l.at ? k.w + l.x : k.pane.x + l.x, py = k.h - l.s * .8, t = k.surf(clamp(x, 0, k.w - 1), py);
        if (!look.snap && k.theme !== "zzz") k.put(g, candle[t], x, py, .3 + .2 * wave(k.t * 5 + i * 20));
        k.put(g, l.pic[t], x, py, 1, look.snap ? 0 : (i - 1) * .06);
      }
    },
  };
}
