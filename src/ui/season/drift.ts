// Everything that floats: snow, petals, embers, flying lanterns, scraps of red paper. Each piece has a depth: the far
// ones are small, faint and slow. The wind carries them, the pointer pushes them aside, and they never end: one that
// leaves comes back in on the other side. The habit each theme gives them lives here too (`sign` in looks.ts).
// Owner: SETTINGS/AI area.
import { bake, between, clamp, ease, fade, hash, TAU, type Ctx, type Kit, type Sprite } from "./kit";

export const DEPTHS = 6;
export interface DriftPlan {
  /** How many in a window of 1280 by 820. */
  per: number;
  rise?: boolean;
  /** px a second, the farthest and the nearest. */
  speed: [number, number];
  alpha: [number, number];
  /** How far it swings to each side, px. */
  sway: number;
  /** Radians a second at most. */
  spin?: number;
  /** Turns over as it goes, so it shows its edge. */
  tumble?: boolean;
  /** The pictures: kinds, then depths from far to near, then the one for a dark and for a light surface. */
  kinds: [Sprite, Sprite][][];
  /** A light behind each, breathing. */
  halo?: [Sprite, Sprite];
  /** Something came down on the title bar at x: true keeps it there. */
  land?: (x: number, near: number) => boolean;
}
interface Bit { x: number; y: number; z: number; v: number; kind: number; ph: number; f: number; spin: number; gx: number; gy: number; seen: number }

export function drift(k: Kit, plan: DriftPlan) {
  const { look } = k, bits: Bit[] = [], dir = plan.rise ? -1 : 1, edge = plan.rise ? 40 : 14;
  const fresh = (anywhere: boolean): Bit => {
    const z = Math.random() ** 1.9;
    return { x: between(-30, k.w + 30), y: anywhere ? between(0, k.h) : plan.rise ? k.h + edge : -edge, z, v: (plan.speed[0] + (plan.speed[1] - plan.speed[0]) * z) * between(.85, 1.15),
      kind: Math.floor(Math.random() * plan.kinds.length), ph: Math.random() * TAU, f: between(.35, .8), spin: (plan.spin ?? 0) * look.spin * between(-1, 1), gx: 0, gy: 0, seen: anywhere ? 1 : 0 };
  };
  const at = (b: Bit): [number, number] => {
    const s = Math.sin(k.t * b.f + b.ph) * plan.sway * look.sway * (.4 + .6 * b.z);
    return [b.x + s, b.y + (look.wave ? Math.sin(b.x * .011 - k.t * .9) * look.wave * (.4 + b.z) : 0)];
  };

  // the habits
  const trail = look.sign === "trail" ? k.both((c) => bake(26, (g) => {
    const f = g.createLinearGradient(0, 0, 0, -26); f.addColorStop(0, fade(c.snowEdge, .7)); f.addColorStop(1, fade(c.snowEdge, 0));
    g.fillStyle = f; g.beginPath(); g.moveTo(-1, 0); g.lineTo(0, -26); g.lineTo(1, 0); g.fill();
  })) : null;
  const star = look.sign === "glint" ? k.both((c) => bake(10, (g) => {
    g.beginPath(); g.moveTo(0, -10); for (const [x, y] of [[10, 0], [0, 10], [-10, 0], [0, -10]] as const) g.quadraticCurveTo(0, 0, x, y);
    g.fillStyle = c.light ? c.line : "#fff8e2"; g.fill();
  })) : null;
  const glints: Array<{ x: number; y: number; t: number }> = [];
  const rings: Array<{ x: number; t: number }> = [];
  let next = .6, followed: Bit | null = null, since = 0;

  const habits = (dt: number) => {
    for (const s of glints) s.t += dt;
    while (glints[0] && glints[0].t > .9) glints.shift();
    for (const s of rings) s.t += dt;
    while (rings[0] && rings[0].t > 1.6) rings.shift();
    since += dt;
    if ((next -= dt) > 0) return;
    const b = bits[Math.floor(Math.random() * bits.length)];
    if (!b || b.y < k.ledge || b.y > k.h - 60) { next = .1; return; }
    if (star) { const [x, y] = at(b); glints.push({ x, y, t: 0 }); next = between(.5, 1.3); }
    else if (look.sign === "track" && b.z > .3) { followed = b; since = 0; next = between(5, 8); }
    else next = .2;
  };

  return {
    step(dt: number) {
      const want = Math.round(clamp(plan.per * look.crowd * (k.w * k.h) / 1_050_000, plan.per * .5, plan.per * 2.2));
      while (bits.length < want) bits.push(fresh(true));
      bits.length = want;
      const p = k.pointer, calm = Math.exp(-2.2 * dt);
      for (let i = 0; i < bits.length; i++) {
        const b = bits[i]!, was = b.y;
        const dx = b.x - p.x, dy = b.y - p.y, d2 = dx * dx + dy * dy;
        if (d2 < 14_400) { const push = (1 - Math.sqrt(d2) / 120) * dt * 5; b.gx += p.vx * push; b.gy += p.vy * push * .6; }
        b.gx *= calm; b.gy *= calm;
        b.x += (k.wind * 16 * (.35 + b.z) * (look.sway ? 1 : .35) + b.gx) * dt;
        b.y += (dir * b.v + b.gy) * dt;
        b.seen = Math.min(1, b.seen + dt * 1.4);
        if (plan.land && was < k.ledge && b.y >= k.ledge && plan.land(b.x, b.z)) { bits[i] = fresh(false); continue; }
        if (plan.rise ? b.y < -edge : b.y > k.h + edge) {
          if (look.sign === "ripple" && b.z > .35 && rings.length < 12) rings.push({ x: at(b)[0], t: 0 });
          bits[i] = fresh(false);
        } else if (b.x < -40) b.x = k.w + 38; else if (b.x > k.w + 40) b.x = -38;
      }
      habits(dt);
    },
    draw(g: Ctx) {
      for (const b of bits) {
        const [x, y] = at(b), s = k.surf(x, y), pic = plan.kinds[b.kind]![Math.min(DEPTHS - 1, Math.floor(b.z * DEPTHS))]![s];
        // a flying lantern thins out before it reaches the title bar
        const top = plan.rise ? ease((y - k.ledge) / 160) : 1;
        const a = (plan.alpha[0] + (plan.alpha[1] - plan.alpha[0]) * b.z) * b.seen * top;
        if (a < .02) continue;
        let turn = look.swing ? Math.cos(k.t * b.f + b.ph) * .5 : b.ph + b.spin * k.t;
        // held poses: a few turns a second, each piece on its own beat
        if (look.poses) turn = b.ph + (hash(Math.floor(k.t * look.poses + b.ph * 3) + b.kind) - .5) * .7;
        const wide = plan.tumble ? Math.cos(k.t * (1 + b.f) + b.ph * 2) : 1;
        if (trail && b.z > .45) k.put(g, trail[s], x, y, a * .8, plan.rise ? Math.PI : -Math.atan2(k.wind * 16, b.v) * .8);
        if (plan.halo) k.put(g, plan.halo[s], x, y, a * (.5 + .14 * Math.sin(k.t * 3.1 * b.f + b.ph)), 0, .55 + b.z * .6);
        k.put(g, pic, x, y, a, plan.rise ? Math.sin(k.t * b.f + b.ph) * .09 : turn, Math.abs(wide) < .16 ? .16 : wide);
      }
      if (star) for (const q of glints) { const life = Math.sin(q.t / .9 * Math.PI); k.put(g, star[k.surf(q.x, q.y)], q.x, q.y, life, q.t * .5, .4 + life * .6); }
      if (rings.length) {
        for (const q of rings) { k.plain(g, (1 - q.t / 1.6) ** 1.5 * .7); g.strokeStyle = k.tones[k.surf(q.x, k.h - 4)].snow; g.lineWidth = .9; g.beginPath(); const r = 3 + q.t * 15; g.ellipse(q.x, k.h - 3, r, r * .26, 0, 0, TAU); g.stroke(); }
      }
      if (followed && since < 2.6 && bits.includes(followed)) {
        const [x, y] = at(followed), c = k.tones[k.surf(x, y)], r = 9 + 14 * (1 - ease(since / .35)), n = 4;
        const a = ease(since / .2) * (1 - ease((since - 2.1) / .5));
        k.plain(g, a); g.strokeStyle = c.ember; g.lineWidth = 1; g.beginPath();
        for (const [mx, my] of [[1, 1], [-1, 1], [1, -1], [-1, -1]] as const) { g.moveTo(x + mx * r, y + my * (r - n)); g.lineTo(x + mx * r, y + my * r); g.lineTo(x + mx * (r - n), y + my * r); }
        g.stroke();
      }
    },
  };
}
