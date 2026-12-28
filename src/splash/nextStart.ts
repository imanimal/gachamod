// Keeps the picture that the program shows at the next start before this page is there (src-tauri firstscreen.rs): the
// first screen of the opening that will play then (first.ts), in the look, language and scale on screen now, for the
// window that start opens. Made again a moment after any of that changes, and once after each start, with another tip.
// art.json: which edition of its picture an opening has. Raise it when the picture changes: the program (firstscreen.rs) then leaves
// the one an older gachamod made alone, instead of showing it once more before an opening that starts from another.
// Owner: SHELL area.
import ART from "./art.json";
import { about } from "../lib/api";
import { inTauri, isMenuWindow } from "../lib/tauri";
import { subscribeTheme } from "../lib/theme";
import { getZoom } from "../lib/zoom";
import { blank, netOf, pixels } from "./draw";
import { drawFirst, enliven, moving, paint, underWords, type Drawn, type Over } from "./first";
import { keepSeed, lookNow, nextOpening, opened, splashOver } from "./splash";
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

const base64 = (a: ArrayBufferView) => { const b = new Uint8Array(a.buffer); let s = ""; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };

/** The ground without what is the same in the still picture, which the program has: a good half of it. */
async function rest(ground: HTMLCanvasElement, still: HTMLCanvasElement): Promise<HTMLCanvasElement> {
  const { width: w, height: h } = ground, [out, o] = blank(w, h, true), a = ground.getContext("2d")!, b = still.getContext("2d")!;
  for (let y = 0; y < h; y += 64) {
    const mine = a.getImageData(0, y, w, Math.min(64, h - y)), px = new Uint32Array(mine.data.buffer), its = b.getImageData(0, y, w, mine.height).data, p = mine.data;
    for (let i = 0, at = 0; i < px.length; i++, at += 4) if (Math.abs(p[at]! - its[at]!) < 2 && Math.abs(p[at + 1]! - its[at + 1]!) < 2 && Math.abs(p[at + 2]! - its[at + 2]!) < 2) px[i] = 0;
    o.putImageData(mine, 0, y);
    await new Promise((r) => { setTimeout(r); });
  }
  return out;
}

/** The most a painting that lives may add. Past that (a very sharp screen) it stands still, and everything else goes on. */
const HEAVY = 6e6;

/** The first screen as the program keeps it: the window as the opening finds it, over that the words and what moves, and the
 *  ring. Everything counts in the screen's own pixels. `scale`: the screen's. */
export async function pictures(d: Drawn, scale: number): Promise<Record<string, unknown>> {
  const { W, H, u, k, first: { bg, ring, moves = [], cloths = [], streams = [] } } = d, { lit, ...round } = ring;
  const parts: Array<Record<string, unknown>> = [{ x: d.at[0], y: d.at[1], w: d.words.width, h: d.words.height, png: await png(d.words), holes: underWords(d.first) }];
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
  // the browser packs a picture when it has nothing else to do, so these wait for that together
  const boxed = async ({ pic, box: [x, y, w, h] }: Over) => ({ x, y, w, h, png: await png(pic) });
  const over = await Promise.all(d.layers.map(async (l) => { const { turn, mid, breath, share, at, on, drift, stands } = l.of; return { ...await boxed(l), turn, mid: mid?.map((v) => v * k), breath, share, at, on, drift: drift && [drift[0] * k, drift[1] * k, drift[2]], stands }; }));
  const parted: Array<Record<string, unknown>> = [];
  for (const [i, { pic, box }] of d.cloths.entries()) {
    const { bend, solid, step = 1, periods, crawl, shine, light } = cloths[i]!, { net, ...knots } = bend ? netOf(cloths[i]!, k) : {};
    parted.push({ ...await boxed({ pic: solid ? await rest(pic, d.all) : pic, box }), solid, step: step * k, periods, crawl, shine, light, ...knots, net: net && base64(net) });
  }
  const marks = await Promise.all(d.streams.map(async (pic, i) => { const { way, n, seconds, a, on, turned, kinds } = streams[i]!; return { way: way.map((p) => p.map((v) => Math.round(v * k * 10) / 10)), n, seconds, a, on, turned, kinds, w: pic.width / kinds, h: pic.height, png: await png(pic) }; }));
  const light = parted.reduce((n, c) => n + (c.png as string).length, 0) < HEAVY;
  return {
    bg, scale, png: await png(d.all), parts, layers: light ? over : over.filter((l) => l.on === undefined), cloths: light ? parted : [], streams: light ? marks : [],
    ring: { ...round, x: (W / 2) * k, y: (H / 2) * k, r: ring.r * u * k, w: ring.w * u * k, still: !moving(), lit: lit && d.lit ? { ...await boxed(d.lit), tail: lit.tail } : undefined },
  };
}

/** What the picture has to be the same in as the start that shows it. */
export function lookKey(id: string | null): string {
  const { scheme, accent, tint, u } = lookNow(id);
  return JSON.stringify([scheme, tint ? accent : 0, tint ?? 0, u, devicePixelRatio || 1, getZoom(), document.documentElement.lang]);
}

async function make(): Promise<void> {
  let tip = pickTip();
  // a link can't be clicked in a picture
  while (tip.link) tip = pickTip();
  const k = devicePixelRatio || 1, zoom = getZoom(), seed = Math.floor(Math.random() * 2 ** 31), [w, h] = nextWindow(screen, opened);
  const id = nextOpening();
  const look = lookKey(id);
  const d = await drawFirst(id, w / zoom, h / zoom, k, seed, tip, true);
  await enliven(d, true);
  await about.saveFirst({ tip: tip.id, opening: id, look, art: (ART as Record<string, number>)[id ?? ""], ...await pictures(d, k / zoom) });
  keepSeed(id, seed);
}

/** Keep the next start's first screen up to date (once, in the main window). */
export function installNextStart() {
  if (!inTauri() || isMenuWindow()) return;
  let timer = 0, going = Promise.resolve();
  // one after the other: the last look is the one that stays
  const soon = () => {
    // at once: the window may close before the picture is painted (a game switched to and played)
    const id = nextOpening();
    void about.nextFirst(id, lookKey(id)).catch(() => {});
    clearTimeout(timer); timer = window.setTimeout(() => { going = going.then(make).catch((e: unknown) => console.warn("first screen", e)); }, 1500);
  };
  void splashOver.then(() => {
    soon();
    subscribeTheme(soon);
    window.addEventListener("gm-intro", soon);
    window.addEventListener("pm-text-size", soon);
    let scale = devicePixelRatio;
    window.addEventListener("resize", () => { if (devicePixelRatio !== scale) { scale = devicePixelRatio; soon(); } });
  });
}
