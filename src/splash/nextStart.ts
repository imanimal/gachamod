// Keeps the picture that the program shows at the next start before this page is there (src-tauri firstscreen.rs): the
// first screen of the opening that will play then (first.ts), in the look, language and scale on screen now, for the
// window that start opens. Made again a moment after any of that changes, and once after each start, with another tip.
// Owner: SHELL area.
import { about } from "../lib/api";
import { inTauri, isMenuWindow } from "../lib/tauri";
import { subscribeTheme } from "../lib/theme";
import { getZoom } from "../lib/zoom";
import { blank, pixels } from "./draw";
import { drawFirst, moving, paint, type Drawn } from "./first";
import { keepSeed, nextOpening, opened, splashOver } from "./splash";
import { pickTip } from "./tips";

/** The size a start gives the window (tauri.conf.json, nextStart.test.ts compares). */
export const OPENS: [number, number] = [1400, 880];

/** The window the next start opens on this screen: that size, or all the room there is where it doesn't fit (src-tauri lib.rs
 *  `too_big`). `now`: how it came out this time. Neither counts the zoom. */
export function nextWindow(room: { availWidth: number; availHeight: number }, now: [number, number]): [number, number] {
  const size: [number, number] = OPENS[0] > room.availWidth || OPENS[1] > room.availHeight ? [room.availWidth, room.availHeight] : OPENS;
  // the screen's size is rounded to whole CSS pixels
  return size.every((v, i) => Math.abs(v - now[i]!) < 3) ? now : size;
}

const png = (c: HTMLCanvasElement) => new Promise<string>((res, no) => {
  c.toBlob((b) => {
    if (!b) return no(new Error("No picture"));
    const r = new FileReader();
    r.onload = () => res(String(r.result).split(",")[1]!);
    r.onerror = () => no(r.error ?? new Error("No picture"));
    r.readAsDataURL(b);
  });
});

/** The first screen as the program keeps it: the window as the opening finds it, over that the words and what moves, and the
 *  ring. Everything counts in the screen's own pixels. `scale`: the screen's. */
export async function pictures(d: Drawn, scale: number): Promise<Record<string, unknown>> {
  const { W, H, u, k, first: { bg, ring, moves = [] } } = d;
  const parts: Array<Record<string, unknown>> = [{ x: d.at[0], y: d.at[1], w: d.words.width, h: d.words.height, png: await png(d.words) }];
  if (moving()) for (const [i, m] of moves.entries()) {
    // its pictures side by side, line by line
    const [x, y, w, h] = pixels(m, k), across = Math.ceil(Math.sqrt(m.n)), [all, g] = blank(across * w, Math.ceil(m.n / across) * h);
    for (let n = 0; n < m.n; n++) {
      paint(g, m, d.under[i]!, k, n * m.ms, (n % across) * w - x, Math.floor(n / across) * h - y);
      // the page goes on in between
      if (n % 24 === 23) await new Promise((r) => { setTimeout(r); });
    }
    parts.push({ x, y, w, h, n: m.n, ms: m.ms, from: m.from, png: await png(all) });
  }
  return { bg, scale, png: await png(d.all), parts, ring: { ...ring, x: (W / 2) * k, y: (H / 2) * k, r: ring.r * u * k, w: ring.w * u * k, still: !moving() } };
}

async function make(): Promise<void> {
  let tip = pickTip();
  // a link can't be clicked in a picture
  while (tip.link) tip = pickTip();
  const k = devicePixelRatio || 1, zoom = getZoom(), seed = Math.floor(Math.random() * 2 ** 31), [w, h] = nextWindow(screen, opened);
  await about.saveFirst({ tip: tip.id, ...await pictures(await drawFirst(nextOpening(), w / zoom, h / zoom, k, seed, tip), k / zoom) });
  keepSeed(seed);
}

/** Keep the next start's first screen up to date (once, in the main window). */
export function installNextStart() {
  if (!inTauri() || isMenuWindow()) return;
  let timer = 0, going = Promise.resolve();
  // one after the other: the last look is the one that stays
  const soon = () => { clearTimeout(timer); timer = window.setTimeout(() => { going = going.then(make).catch((e: unknown) => console.warn("first screen", e)); }, 1500); };
  void splashOver.then(() => {
    soon();
    subscribeTheme(soon);
    window.addEventListener("gm-intro", soon);
    window.addEventListener("pm-text-size", soon);
    let scale = devicePixelRatio;
    window.addEventListener("resize", () => { if (devicePixelRatio !== scale) { scale = devicePixelRatio; soon(); } });
  });
}
