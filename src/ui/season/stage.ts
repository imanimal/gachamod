// Runs a season's scene on a canvas over the whole window (ui/Seasonal.tsx puts it there), on a thread of its own
// (worker.ts) so a page that is busy drawing doesn't make the snow stutter, nor the other way round. The air moves only
// while somebody looks: without it the scene fades to what is hung up, and the loop stops. Owner: SETTINGS/AI area.
import { clamp, ease, setSharp, type Ctx, type Kit, type Scene, type StageMessage } from "./kit";
import type { Season } from "../../lib/fun";
import { halloween } from "./halloween";
import { lookOf } from "./looks";
import { lunar } from "./lunar";
import { tones } from "./tones";
import { valentine } from "./valentine";
import { winter } from "./winter";

const SCENES = { winter, halloween, valentine, lunar };
/** A bigger canvas than this is drawn softer instead: a 4K window would move 33 MB a frame for snow. */
const MOST = 3_000_000;
const CLEAR = 106;

export function createStage(canvas: OffscreenCanvas | HTMLCanvasElement, gone: () => void) {
  const g = canvas.getContext("2d") as Ctx;
  let scene: Scene | null = null, leaving = false, air = 0, airOn = false, shown = 0, level = 1;
  let raf = 0, last = 0, moved = 0, paneLight = false, light = false, season: Season | null = null;

  const k: Kit = {
    w: 1, h: 1, ledge: 42, pane: { x: 0, y: 0, w: 1, h: 1 }, t: 40, wind: 0, sharp: 1, theme: "default", look: lookOf("default"), tones: [tones("default", false, "#ffffff"), tones("default", false, "#ffffff")],
    surf: (x, y) => { const p = k.pane; return light === paneLight ? (light ? 1 : 0) : (x >= p.x && y >= p.y && x < p.x + p.w ? paneLight : light) ? 1 : 0; },
    both: (make) => { if (light !== paneLight) return [make(k.tones[0]), make(k.tones[1])]; const one = make(k.tones[light ? 1 : 0]); return [one, one]; },
    pointer: { x: -999, y: -999, vx: 0, vy: 0 },
    put(q, s, x, y, alpha, turn = 0, wide = 1) {
      const n = k.sharp, snap = k.look.snap;
      if (snap) {
        // the lattice starts where the theme's own dots do: at the page's corner
        const ox = (k.pane.x + 1) % snap, oy = (k.ledge + 1) % snap;
        x = Math.round((x - ox) / snap) * snap + ox; y = Math.round((y - oy) / snap) * snap + oy; turn = 0; wide = 1;
      }
      q.globalAlpha = clamp(alpha * level);
      if (turn || wide !== 1) { const c = Math.cos(turn) * n, i = Math.sin(turn) * n; q.setTransform(c * wide, i * wide, -i, c, x * n, y * n); } else q.setTransform(n, 0, 0, n, x * n, y * n);
      q.drawImage(s.c, -s.r, -s.r, s.r * 2, s.r * 2);
    },
    plain(q, alpha = 1) { q.setTransform(k.sharp, 0, 0, k.sharp, 0, 0); q.globalAlpha = clamp(alpha * level); },
  };

  // Whatever is being pointed at stays readable: the finished picture thins out around the pointer, so nothing a season
  // draws, hung up or in the air, can be left out. Full again `CLEAR` px away.
  const thin = () => {
    const { x, y } = k.pointer;
    if (x < -CLEAR || y < -CLEAR) return;
    k.plain(g); g.globalAlpha = 1; g.globalCompositeOperation = "destination-out";
    const f = g.createRadialGradient(x, y, 0, x, y, CLEAR);
    for (let i = 0; i <= 10; i++) f.addColorStop(i / 10, `rgb(0 0 0 / ${(.9 * (1 - ease((i / 10 * CLEAR - 26) / (CLEAR - 26)))).toFixed(3)})`);
    g.fillStyle = f; g.fillRect(x - CLEAR, y - CLEAR, CLEAR * 2, CLEAR * 2);
    g.globalCompositeOperation = "source-over";
  };
  const draw = () => {
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, canvas.width, canvas.height);
    if (!scene) return;
    level = shown; scene.dress(g);
    if (air > .004) { level = shown * ease(air); scene.air(g); }
    thin();
  };
  const tick = (now: number) => {
    raf = 0;
    // 50 to 70 frames a second on a fast screen, every frame at 60
    if (last && now - last < 13) { go(); return; }
    const dt = last ? Math.min(.05, (now - last) / 1000) : .016;
    last = now;
    air = clamp(air + (airOn ? dt / 1.2 : -dt / .7));
    shown = clamp(shown + (leaving ? -dt / .35 : dt / .5));
    if (leaving && shown === 0) { scene = null; draw(); gone(); return; }
    const p = k.pointer, fades = Math.exp(-6 * dt);
    p.vx *= fades; p.vy *= fades;
    // it slows to a stop instead of freezing
    const step = dt * ease(air);
    if (step > 0 && scene) {
      k.t += step;
      const gust = Math.max(0, Math.sin(k.t * .083 + 2)) ** 10;
      k.wind = .42 * Math.sin(k.t * .13) + .26 * Math.sin(k.t * .31 + 1.3) + gust * 1.5;
      scene.step(step);
    }
    draw();
    if (airOn || air > 0 || shown < 1 || leaving) go(); else last = 0;
  };
  const go = () => { raf ||= requestAnimationFrame(tick); };

  return (m: StageMessage) => {
    if (m.is === "size") {
      Object.assign(k, { w: m.w, h: m.h, ledge: m.ledge, pane: m.pane });
      const n = Math.min(m.dpr, Math.sqrt(MOST / Math.max(1, m.w * m.h))), w = Math.max(1, Math.round(m.w * n)), h = Math.max(1, Math.round(m.h * n));
      const resharp = Math.abs(n - k.sharp) > .01;
      k.sharp = n; setSharp(n);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      if (resharp) remake();
      if (scene) draw();
    } else if (m.is === "scene") {
      leaving = !m.season;
      if (m.season) {
        light = m.light; paneLight = m.paneLight;
        Object.assign(k, { theme: m.theme, look: lookOf(m.theme), tones: [tones(m.theme, false, m.accent), tones(m.theme, true, m.accent)] });
        season = m.season; shown = scene ? Math.min(shown, .25) : 0;
        remake();
      }
      go();
    } else if (m.is === "air") { airOn = m.on; go(); }
    else if (m.is === "pointer") {
      const p = k.pointer, now = performance.now(), dt = clamp((now - moved) / 1000, .008, .2);
      if (p.x > -900 && m.x > -900) { p.vx = clamp((m.x - p.x) / dt, -900, 900) * .5 + p.vx * .5; p.vy = clamp((m.y - p.y) / dt, -900, 900) * .5 + p.vy * .5; }
      p.x = m.x; p.y = m.y; moved = now;
      // with the air still, what hangs there makes room too
      if (scene) go();
    }
  };

  function remake() { if (season) scene = SCENES[season](k); }
}
