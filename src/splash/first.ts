// The first screen: what stands in the window from its first moment until the opening plays. Each opening has its own
// (Intro.first in splash/intros): its first frame, and round the window's middle the name, a turning ring and a tip in its
// type. The words are set here. On Windows the program shows a picture of it that nextStart.ts made at the last start,
// before this page is there (src-tauri firstscreen.rs); where it has none (Linux, a browser, a page loaded again) the page
// shows it itself. Owner: SHELL area.
import { ICONS } from "../ui/icons";
import { atOnce, fade, blank, layAt, pixels, plate, stillOf, TAU, type G, type Steps } from "./draw";
import { living, type Living } from "./living";
import { firstUp, loadIntro, lookNow, startSeed } from "./splash";
import { readTint } from "./tint";
import { pickTip, startTip, type Tip } from "./tips";
import type { First, Font, Layer, View } from "./types";

/** The part of the ring that is lit, and how strong the rest is (kit.css .spin). */
const LIT = 0.32, REST = 0.26, TURN = 0.7;
/** How much of a turn a running light (First.ring `lit`) takes to come up (firstscreen.rs FRONT). */
const FRONT = 0.02;
/** The most room a line of the tip takes, and the words' part of the window either side of its middle (in `u`, like everything about them). */
const ROOM = 544, HALF = 312;

/** The font a theme token gives, as a canvas takes it. */
function family(token: string): string {
  const el = document.createElement("span");
  el.style.fontFamily = `var(${token}, var(--font))`;
  document.body.append(el);
  const f = getComputedStyle(el).fontFamily;
  el.remove();
  return f;
}

/** For an opening without a first screen of its own, and for none at all: the theme's background and text. */
function plain({ W, H }: View): First {
  const { bg, ink } = readTint(), font = family("--font");
  return {
    bg,
    scene(g) { g.fillStyle = bg; g.fillRect(0, 0, W, H); },
    ring: { r: 21, w: 2.6, color: ink },
    name: { font: ["700", 34, family("--font-display")], ink, y: -60 },
    tip: { font: ["400", 17, font], ink: fade(ink, 0.78), y: 52, lead: 28 },
    icon: { size: 24, ink: fade(ink, 0.6), at: "ring" },
    key: { font: ["600", 13, font], ink, h: 21, pad: 6, plate(g, x, y, w, h) { plate(g, x, y, w, h, 5, fade(ink, 0.13), fade(ink, 0.3)); } },
  };
}

// ── the words ──

const css = ([weight, size, fam]: Font) => `${weight} ${size}px ${fam}`;
/** Write in this font from here on. */
function pen(g: G, { font, ink, space = 0 }: { font: Font; ink: string; space?: number }) {
  g.font = css(font);
  g.letterSpacing = `${space * font[1]}px`;
  g.fillStyle = ink;
}

/** A word or a key of the tip and the room it takes. */
interface Bit { text: string; key: boolean; w: number }

/** The tip in as few lines as fit in `most`, each about as long: its words, and its [keys] as caps. */
function lines(g: G, tip: Tip, f: First, most: number): Bit[][] {
  const bits: Bit[] = [];
  for (const part of tip.text.split(/(\[[^\]]+\])/).filter(Boolean)) {
    const key = /^\[.+\]$/.test(part);
    pen(g, key ? f.key : f.tip);
    // Chinese, Japanese and Korean may break after any letter and the marks behind it, the rest at a space
    const pieces = key ? [f.key.caps ? part.slice(1, -1).toUpperCase() : part.slice(1, -1)] : part.match(/[\u3000-\u9fff\uac00-\ud7af\uff00-\uffef][、。，．！？：；）」』】》〉ー…]*|[^\s\u3000-\u9fff\uac00-\ud7af\uff00-\uffef]+\s*|\s+/g) ?? [];
    for (const text of pieces) { const w = g.measureText(text).width; bits.push({ text, key, w: key ? Math.max(w + 2 * f.key.pad, f.key.h) + 5 : w }); }
  }
  const fill = (room: number) => {
    const out: Bit[][] = [[]];
    let x = 0;
    for (const b of bits) {
      if (x + b.w > room && out.at(-1)!.length) { out.push([]); x = 0; if (!b.text.trim()) continue; }
      out.at(-1)!.push(b);
      x += b.w;
    }
    return out;
  };
  let best = fill(most);
  for (let room = most - 8; best.length > 1 && room > most / 3; room -= 8) { const next = fill(room); if (next.length > best.length) break; best = next; }
  // the space a line ends with takes no room
  pen(g, f.tip);
  for (const b of best.flatMap((line) => line.slice(-1))) if (!b.key) { b.text = b.text.trimEnd(); b.w = g.measureText(b.text).width; }
  return best;
}

/** The room an icon before the tip takes. */
const before = (f: First) => (f.icon?.at === "tip" ? f.icon.size + 9 : 0);

/** The name, the tip and what goes with them. `g`'s 0,0 is the window's middle, and its unit is `u`. */
function write(g: G, f: First, tip: Bit[][], icon: string) {
  g.textBaseline = "alphabetic";
  g.save();
  f.around?.(g, f.tip.y + (tip.length - 1) * f.tip.lead);
  g.restore();
  g.textAlign = "center";
  pen(g, f.name);
  g.fillText("gachamod", 0, f.name.y + f.name.font[1] * 0.27);
  g.textAlign = "left";
  const wide = tip.map((l) => l.reduce((n, b) => n + b.w, 0)), most = Math.max(...wide), room = before(f);
  if (f.icon) {
    const { size, ink } = f.icon;
    g.save();
    if (room) g.translate((size - most - room) / 2, f.tip.y);
    g.scale(size / 256, size / 256); g.translate(-128, -128);
    g.fillStyle = ink; g.fill(new Path2D(icon));
    g.restore();
  }
  tip.forEach((line, i) => {
    let x = (room ? room - most : -wide[i]!) / 2;
    const y = f.tip.y + i * f.tip.lead;
    for (const b of line) {
      if (b.key) {
        g.save();
        f.key.plate(g, x + 2.5, y - f.key.h / 2, b.w - 5, f.key.h);
        g.restore();
        pen(g, f.key);
        g.fillText(b.text, x + b.w / 2 - (g.measureText(b.text).width - (f.key.space ?? 0) * f.key.font[1]) / 2, y + f.key.font[1] * 0.35);
      } else {
        pen(g, f.tip);
        g.fillText(b.text, x, y + f.tip.font[1] * 0.33);
      }
      x += b.w;
    }
  });
}

/** An opening's first screen, drawn for a window. */
export interface Drawn {
  first: First; W: number; H: number; u: number;
  /** Pixels to a CSS pixel. */
  k: number;
  /** The window as the opening finds it, what is under each thing that moves, and the part with the words, whose left top corner is at `at`. */
  all: HTMLCanvasElement; under: HTMLCanvasElement[]; words: HTMLCanvasElement; at: [number, number];
  /** What lies over them all: the pictures that turn and breathe, and what the running light shows. None with animations off. */
  layers: Array<Over & { of: Layer }>; lit?: Over;
  /** The painting in its parts, and the marks that go over it (`enliven`). Where there are to be any the words are on nothing. */
  cloths: Over[]; streams: HTMLCanvasElement[];
}
/** A picture with holes and its box in the window, in the screen's pixels. */
export interface Over { pic: HTMLCanvasElement; box: [x: number, y: number, w: number, h: number] }

/** One step after the other, each a task of its own, with what it painted on its canvas before the next begins. */
async function paced<T>(steps: Steps<T>): Promise<T> {
  for (;;) {
    const s = steps.next();
    if (s.done) return s.value;
    if (s.value) (await createImageBitmap(s.value, 0, 0, 1, 1)).close();
    await new Promise((r) => { setTimeout(r); });
  }
}

/** A cloth's picture has no more pixels than one of the whole window with this many: in a very sharp window it's drawn larger than it is. */
const MOST = 3.8e6;

/** What a part of it paints in its box, on a picture of its own. `q`: pixels to a CSS pixel on that, if it isn't the window's. */
function* over(b: Pick<Layer, "x" | "y" | "w" | "h" | "draw">, k: number, q = k): Steps<Over> {
  const box = pixels(b, k), [pic, p] = blank(Math.ceil(box[2] * q / k), Math.ceil(box[3] * q / k), true);
  p.setTransform(q, 0, 0, q, -box[0] * q / k, -box[1] * q / k);
  for (const _ of b.draw(p) ?? []) yield pic;
  yield pic;
  return { pic, box };
}

/** Does its painting live, once it's there in parts? */
const lives = (f: First) => moving() && !!f.cloths?.length;
/** Does something move under the words? Then they are a picture with holes. */
export const underWords = (f: First) => lives(f) || (moving() && !!f.layers?.some((l) => l.stands));

/** The painting in its parts, for one that lives. It takes long, so the picture is up before. */
export async function enliven(d: Drawn, calm = false): Promise<void> {
  const { first: { cloths = [], streams = [], layers = [] }, k } = d, work = calm ? paced : atOnce, q = Math.min(k, Math.sqrt(MOST / (d.W * d.H)));
  if (!lives(d.first)) return;
  const parts: Over[] = [];
  for (const c of cloths) parts.push(await work(over(c, k, c.solid ? k : q)));
  for (const l of layers) if (l.on !== undefined) d.layers.push({ ...await work(over(l, k)), of: l });
  d.streams = streams.map((s) => { const [pic, p] = blank(Math.ceil(s.w * k) * s.kinds, Math.ceil(s.h * k), true); p.setTransform(k, 0, 0, k, 0, 0); s.draw(p); return pic; });
  d.cloths = parts;
}

/** Draw the first screen before opening `id` (null: none) for a window of W x H. `calm`: the page is in use and goes on meanwhile. */
export async function drawFirst(id: string | null, W: number, H: number, k: number, seed: number, tip: Tip, calm = false): Promise<Drawn> {
  const v: View = { W, H, ...lookNow(id), seed }, { u } = v, f = (id ? (await loadIntro(id, seed)).first : undefined)?.(v) ?? plain(v);
  await Promise.all([[f.name.font, "gachamod"], [f.tip.font, tip.text], [f.key.font, tip.text]].map(([font, text]) => document.fonts.load(css(font as Font), text as string))).catch(() => {});
  const work = calm ? paced : atOnce, { all, under } = await work(stillOf(f, W, H, k, !moving()));
  // in the page while the words are set, whose language picks the fonts for Chinese, Japanese and Korean
  const desk = document.createElement("div"), [ruled, ruler] = blank(1, 1, true);
  desk.hidden = true;
  desk.append(ruled);
  document.body.append(desk);
  const tipLines = lines(ruler, tip, f, Math.min(ROOM, (W - 32) / u) - before(f));
  const half = Math.min(HALF * u, W / 2), top = Math.max(0, H / 2 + (f.name.y - 34) * u), bottom = Math.min(H, H / 2 + (f.tip.y + (tipLines.length - 1) * f.tip.lead + 50) * u);
  const [x, y, w, h] = pixels({ x: W / 2 - half, y: top, w: 2 * half, h: bottom - top }, k), [words, g] = blank(w, h, true);
  desk.append(words);
  if (!underWords(f)) g.drawImage(all, -x, -y);
  // what moves lies over the words, and is there as it starts
  const parts = (f.moves ?? []).map((m, i) => ({ m, below: under[i]!, box: pixels(m, k) }));
  for (const { below, box: [left, top] } of parts) g.drawImage(below, left - x, top - y);
  g.setTransform(k * u, 0, 0, k * u, (W / 2) * k - x, (H / 2) * k - y);
  write(g, f, tipLines, ICONS[tip.icon]);
  desk.remove();
  for (const { below, box: [left, top] } of parts) below.getContext("2d")!.drawImage(words, x - left, y - top);
  for (const { m, below } of parts) paint(g, m, below, k, moving() ? 0 : null, -x, -y);
  const d: Drawn = { first: f, W, H, u, k, all, under, words, at: [x, y], layers: [], cloths: [], streams: [] };
  if (!moving()) return d;
  const { layers = [], ring: { lit } } = f;
  for (const l of layers) if (l.on === undefined) d.layers.push({ ...await work(over(l, k)), of: l });
  if (lit) d.lit = await work(over({ x: W / 2 - lit.reach, y: H / 2 - lit.reach, w: 2 * lit.reach, h: 2 * lit.reach, draw(p) { p.translate(W / 2, H / 2); return lit.draw(p); } }, k));
  return d;
}

/** With animations off nothing moves in it. */
export const moving = () => document.documentElement.dataset.motion !== "reduced";

/** One thing that moves, as it is after `t` ms, on `g`: a picture of the window with its left top corner at (x, y). */
export function paint(g: G, m: NonNullable<First["moves"]>[number], under: HTMLCanvasElement, k: number, t: number | null, x = 0, y = 0) {
  const [left, top, w, h] = pixels(m, k);
  g.save();
  g.setTransform(1, 0, 0, 1, x, y);
  g.beginPath(); g.rect(left, top, w, h); g.clip();
  g.drawImage(under, left, top);
  g.setTransform(k, 0, 0, k, x, y);
  m.draw(g, t);
  g.restore();
}

// ── on the page ──

/** Show the first screen before opening `id` over the page, unless `gone` ends it first. Answers with what takes it off. */
export async function showFirst(id: string | null, gone: AbortSignal): Promise<() => Promise<void>> {
  let tip = startTip();
  // a link can't be clicked in a picture
  while (tip.link) tip = pickTip();
  const box = document.createElement("div"), screen = document.createElement("canvas"), spin = document.createElement("span");
  box.className = "start-wait";
  box.setAttribute("role", "status");
  box.setAttribute("aria-label", `gachamod. ${tip.text.replace(/[[\]]/g, "")}`);
  box.append(screen, spin);
  let d: Drawn | undefined, alive: Alive | null = null, leaving = 0;
  const t0 = performance.now();
  firstUp();
  const draw = async () => {
    const k = devicePixelRatio || 1, next = await drawFirst(id, innerWidth, innerHeight, k, startSeed, tip);
    screen.width = next.all.width; screen.height = next.all.height;
    const g = screen.getContext("2d")!, { ring } = next.first, wide = (2 * ring.r + ring.w) * next.u;
    g.drawImage(next.all, 0, 0);
    g.drawImage(next.words, ...next.at);
    spin.className = ring.r && !ring.sides ? "spin" : "";
    spin.style.cssText = `width: ${wide}px; height: ${wide}px; --hole: calc(100% - ${ring.w * next.u}px); animation-duration: ${ring.turn ?? TURN}s; background: conic-gradient(${ring.color} ${LIT}turn, color-mix(in srgb, ${ring.color} ${(ring.rest ?? REST) * 100}%, transparent) 0)`;
    d = next;
    alive?.it.drop(); alive = null;
  };
  /** Its painting comes to life as soon as it's there in parts. */
  const wake = async () => { const of = d!; await enliven(of, true); const it = of === d && !gone.aborted ? living(of) : null; if (it) alive = { it, since: performance.now() - t0 }; };
  await draw();
  if (gone.aborted) return async () => {};
  document.body.append(box);
  void wake().catch(() => {});
  window.addEventListener("resize", () => { void draw().then(wake).catch(() => {}); }, { signal: gone });
  const step = () => {
    if (!box.isConnected) return;
    const now = performance.now();
    if (d && moving()) turn(screen.getContext("2d")!, d, now - t0, alive, leaving && (now - leaving) / FADE);
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
  return async () => {
    leaving = performance.now();
    await box.animate([{ opacity: 1 }, { opacity: 0 }], { duration: FADE, fill: "forwards" }).finished.catch(() => {});
    box.remove(); alive?.it.drop();
  };
}

/** How long it takes to go, and how long its painting takes from rest to moving (firstscreen.rs FADE, WAKING). */
const FADE = 110, WAKING = 700;
/** A painting that lives, and since when. */
interface Alive { it: Living; since: number }

let veil: HTMLCanvasElement | undefined;
/** The running light and the pictures that turn and breathe, as they are after `t` ms. `stands`: those under the words instead. */
function above(g: G, { first: { ring }, layers, lit, k }: Drawn, t: number, alive: Alive | null, ease: number, stands = false) {
  const s = t / 1000, since = alive ? s - alive.since / 1000 : 0;
  g.save();
  g.setTransform(1, 0, 0, 1, 0, 0);
  if (lit && !stands) {
    const { pic, box: [x, y, w, h] } = lit, tail = ring.lit!.tail, turned = s / (ring.turn ?? TURN);
    veil ??= document.createElement("canvas");
    veil.width = w; veil.height = h;
    const v = veil.getContext("2d")!, light = v.createConicGradient((turned % 1 - 0.25) * TAU, w / 2, h / 2);
    for (let i = 0; i <= 24; i++) { const p = i / 24; light.addColorStop(1 - p * tail, `rgba(0, 0, 0, ${(1 - p) ** 2})`); light.addColorStop(p * FRONT, `rgba(0, 0, 0, ${1 - p * p * (3 - 2 * p)})`); }
    v.fillStyle = light; v.fillRect(0, 0, w, h);
    v.globalCompositeOperation = "source-in"; v.drawImage(pic, 0, 0);
    g.drawImage(veil, x, y);
  }
  for (const { pic, box: [x, y, w, h], of } of layers) {
    const { turn: seconds, mid, breath, drift, on } = of;
    if (!!of.stands !== stands) continue;
    // those of the painting begin at rest with it
    if (on !== undefined && !alive) continue;
    const time = on === undefined ? s : since, [mx, my] = mid ? [mid[0] * k, mid[1] * k] : [x + w / 2, y + h / 2], [ox, oy] = on === undefined ? [0, 0] : alive!.it.off(on, mx, my), now = layAt(of, time);
    g.save();
    if (breath) g.globalAlpha = now.a * (on === undefined ? 1 : ease);
    g.translate(mx + ox + now.x * k, my + oy + now.y * k);
    if (seconds || drift) { g.rotate(now.angle); g.beginPath(); g.arc(x + w / 2 - mx, y + h / 2 - my, Math.min(w, h) / 2, 0, TAU); g.clip(); }
    g.drawImage(pic, x - mx, y - my);
    g.restore();
  }
  g.restore();
}

/** The page's own first screen after `t` ms, all but the plain round ring, which is a .spin. `left`: how far it has gone. */
export function turn(g: G, d: Drawn, t: number, alive: Alive | null = null, left = 0) {
  const { first: f, k } = d, { color, sides, rest = REST, turn: seconds = TURN } = f.ring, r = f.ring.r * d.u, w = f.ring.w * d.u;
  const smooth = (p: number) => { const x = Math.max(0, Math.min(1, p)); return x * x * (3 - 2 * x); }, ease = alive ? smooth((t - alive.since) / WAKING) * smooth(1 - 1.25 * left) : 0;
  g.save();
  g.setTransform(1, 0, 0, 1, 0, 0);
  if (alive) { alive.it.draw((t - alive.since) / 1000, ease); g.drawImage(alive.it.canvas, 0, 0); }
  else {
    g.beginPath();
    for (const { box } of d.lit ? [...d.layers, d.lit] : d.layers) g.rect(...box);
    g.clip();
    g.drawImage(d.all, 0, 0); above(g, d, t, null, 0, true); g.setTransform(1, 0, 0, 1, 0, 0); g.drawImage(d.words, ...d.at);
  }
  g.restore();
  f.moves?.forEach((m, i) => { const ms = t < m.from * m.ms ? t : m.from * m.ms + ((t - m.from * m.ms) % ((m.n - m.from) * m.ms)); paint(g, m, d.under[i]!, k, ms); });
  above(g, d, t, alive, ease);
  if (alive) { g.save(); g.setTransform(1, 0, 0, 1, 0, 0); g.drawImage(d.words, ...d.at); g.restore(); }
  if (!sides) return;
  // a light that runs along a polygon
  g.save();
  g.setTransform(k, 0, 0, k, 0, 0);
  const by = r + w + 1;
  g.beginPath(); g.rect(d.W / 2 - by, d.H / 2 - by, 2 * by, 2 * by); g.clip();
  g.drawImage(d.words, d.at[0] / k, d.at[1] / k, d.words.width / k, d.words.height / k);
  const light = g.createConicGradient((t / 1000 / seconds) * TAU - TAU / 4, d.W / 2, d.H / 2);
  for (const [at, a] of [[0, 1], [LIT, 1], [LIT + 0.001, rest], [0.999, rest]] as const) light.addColorStop(at, fade(color, a));
  g.beginPath();
  for (let i = 0; i < sides; i++) g.lineTo(d.W / 2 + Math.cos((i / sides) * TAU) * r, d.H / 2 + Math.sin((i / sides) * TAU) * r);
  g.closePath();
  g.strokeStyle = light; g.lineWidth = w; g.stroke();
  g.restore();
}
