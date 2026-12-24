// What a season hangs up: cords along the title bar with something on them, snow that settles, threads. Each theme's
// way of drawing lines goes through here (dots on the lattice in Dot Matrix, bars in Talos-II, ink in New Eridu).
// Owner: SETTINGS/AI area.
import { bake, hash, TAU, type Ctx, type Kit, type Sprite } from "./kit";

const SPAN = 148;

export function dresser(k: Kit) {
  const { snap } = k.look, theme = k.theme;
  const lit = new Map<string, Sprite>();
  /** One lit dot, in Dot Matrix. */
  const dot = (g: Ctx, x: number, y: number, colour: string, alpha: number) => {
    let s = lit.get(colour);
    if (!s) { s = bake(2, (q) => { q.beginPath(); q.arc(0, 0, 1.25, 0, TAU); q.fillStyle = colour; q.fill(); }); lit.set(colour, s); }
    k.put(g, s, x, y, alpha);
  };

  /** A line through points, or the dots nearest to it. */
  const thread = (g: Ctx, pts: Array<[number, number]>, colour: string, alpha: number, width = 1) => {
    if (snap) {
      for (let i = 1; i < pts.length; i++) {
        const [ax, ay] = pts[i - 1]!, [bx, by] = pts[i]!, n = Math.max(1, Math.round(Math.hypot(bx - ax, by - ay) / (snap * 2)));
        for (let j = 0; j < n; j++) dot(g, ax + (bx - ax) * j / n, ay + (by - ay) * j / n, colour, alpha);
      }
      return;
    }
    k.plain(g, alpha); g.strokeStyle = colour; g.lineWidth = width; g.beginPath();
    pts.forEach(([x, y], i) => { if (i) g.lineTo(x, y); else g.moveTo(x, y); });
    g.stroke();
  };

  return {
    dot, thread,
    /** A cord in shallow bows along the title bar's lower edge, with `each` called for everything hung on it, `gap` px
     *  apart. `lean` is how far that one swings just now, in radians. */
    cord(g: Ctx, sag: number, gap: number, width: number, each: (i: number, x: number, y: number, lean: number) => void) {
      const n = Math.ceil(k.w / SPAN), per = Math.round(SPAN / gap / (k.look.loose ?? 1));
      for (let i = 0; i < n; i++) {
        const x0 = i * SPAN, c = k.tones[k.surf(x0 + SPAN / 2, k.ledge + 6)], bow = sag * (1 + (hash(i) - .5) * .5);
        if (snap || theme === "ef") {
          // straight runs between the hooks, as a cable drawn by a machine
          const pts = Array.from({ length: per + 1 }, (_, j) => [x0 + j / per * SPAN, k.ledge + bow * 4 * (j / per) * (1 - j / per)] as [number, number]);
          thread(g, pts, c.cord, snap ? .55 : .9, width);
        } else {
          k.plain(g, .95); g.strokeStyle = c.cord; g.lineWidth = width; g.beginPath(); g.moveTo(x0, k.ledge); g.quadraticCurveTo(x0 + SPAN / 2, k.ledge + bow * 2, x0 + SPAN, k.ledge); g.stroke();
        }
        for (let j = 0; j < per; j++) {
          const u = (j + .5) / per, id = i * per + j;
          each(id, x0 + u * SPAN, k.ledge + bow * 4 * u * (1 - u), k.look.sway ? Math.sin(k.t * 1.3 + id * .7) * .1 * k.look.sway + k.wind * .14 : 0);
        }
      }
    },
    /** Snow lying on something at y, `high(x)` px deep. */
    snow(g: Ctx, y: number, high: (x: number) => number, x0 = 0, x1 = k.w) {
      const c = k.tones[k.surf((x0 + x1) / 2, y - 2)];
      if (snap) { for (let x = x0; x < x1; x += snap) { const n = Math.round(high(x) / snap); for (let j = 0; j < n; j++) dot(g, x, y - 1 - j * snap, c.snow, j === n - 1 ? .6 : .9); } return; }
      k.plain(g, 1);
      if (theme === "ef") { g.fillStyle = c.snow; g.globalAlpha *= .85; for (let x = Math.ceil(x0 / 4) * 4; x < x1; x += 4) { const h = Math.round(high(x)); if (h) g.fillRect(x, y - h, 2, h); } return; }
      g.beginPath(); g.moveTo(x0, y + 1); g.lineTo(x0, y - high(x0));
      for (let x = x0 + 5; x < x1 + 5; x += 5) g.lineTo(Math.min(x, x1), y - high(Math.min(x, x1)));
      g.lineTo(x1, y + 1); g.closePath();
      const pale = c.light ? "#ffffff" : c.snow;
      if (theme === "ww") { g.globalAlpha *= .3; g.fillStyle = pale; g.fill(); g.globalAlpha /= .3; } else { g.fillStyle = pale; g.fill(); }
      g.strokeStyle = c.snowEdge; g.lineWidth = theme === "zzz" ? 1.6 : 1; g.stroke();
    },
  };
}
