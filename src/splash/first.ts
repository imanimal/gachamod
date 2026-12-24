// The first screen: what stands in the window from its first moment until the opening plays. Each opening has its own
// (Intro.first in splash/intros): its first frame, and round the window's middle the name, a turning ring and a tip in its
// type. The words are set here. On Windows the program shows a picture of it that nextStart.ts made at the last start,
// before this page is there (src-tauri firstscreen.rs); where it has none (Linux, a browser, a page loaded again) the page
// shows it itself. Owner: SHELL area.
import { ICONS } from "../ui/icons";
import { fade, blank, pixels, plate, stillOf, TAU, type G } from "./draw";
import { loadIntro, lookNow, startSeed } from "./splash";
import { readTint } from "./tint";
import { pickTip, startTip, type Tip } from "./tips";
import type { First, Font, View } from "./types";

/** The part of the ring that is lit, and how strong the rest is (kit.css .spin). */
const LIT = 0.32, REST = 0.26;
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
}

/** Draw the first screen before opening `id` (null: none) for a window of W x H. */
export async function drawFirst(id: string | null, W: number, H: number, k: number, seed: number, tip: Tip): Promise<Drawn> {
  const v: View = { W, H, ...lookNow(id), seed }, { u } = v, f = (id ? (await loadIntro(id)).first : undefined)?.(v) ?? plain(v);
  await Promise.all([[f.name.font, "gachamod"], [f.tip.font, tip.text], [f.key.font, tip.text]].map(([font, text]) => document.fonts.load(css(font as Font), text as string))).catch(() => {});
  const { all, under } = stillOf(f, W, H, k);
  // in the page while the words are set, whose language picks the fonts for Chinese, Japanese and Korean
  const desk = document.createElement("div"), [ruled, ruler] = blank(1, 1, true);
  desk.hidden = true;
  desk.append(ruled);
  document.body.append(desk);
  const tipLines = lines(ruler, tip, f, Math.min(ROOM, (W - 32) / u) - before(f));
  const half = Math.min(HALF * u, W / 2), top = Math.max(0, H / 2 + (f.name.y - 34) * u), bottom = Math.min(H, H / 2 + (f.tip.y + (tipLines.length - 1) * f.tip.lead + 50) * u);
  const [x, y, w, h] = pixels({ x: W / 2 - half, y: top, w: 2 * half, h: bottom - top }, k), [words, g] = blank(w, h, true);
  desk.append(words);
  g.drawImage(all, -x, -y);
  // what moves lies over the words, and is there as it starts
  const parts = (f.moves ?? []).map((m, i) => ({ m, below: under[i]!, box: pixels(m, k) }));
  for (const { below, box: [left, top] } of parts) g.drawImage(below, left - x, top - y);
  g.setTransform(k * u, 0, 0, k * u, (W / 2) * k - x, (H / 2) * k - y);
  write(g, f, tipLines, ICONS[tip.icon]);
  desk.remove();
  for (const { below, box: [left, top] } of parts) below.getContext("2d")!.drawImage(words, x - left, y - top);
  for (const { m, below } of parts) paint(g, m, below, k, moving() ? 0 : null, -x, -y);
  return { first: f, W, H, u, k, all, under, words, at: [x, y] };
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
  let d: Drawn | undefined;
  const draw = async () => {
    const k = devicePixelRatio || 1, next = await drawFirst(id, innerWidth, innerHeight, k, startSeed, tip);
    screen.width = next.all.width; screen.height = next.all.height;
    const g = screen.getContext("2d")!, { ring } = next.first, wide = (2 * ring.r + ring.w) * next.u;
    g.drawImage(next.all, 0, 0);
    g.drawImage(next.words, ...next.at);
    spin.className = ring.r && !ring.sides ? "spin" : "";
    spin.style.cssText = `width: ${wide}px; height: ${wide}px; --hole: calc(100% - ${ring.w * next.u}px); animation-duration: ${ring.turn ?? 0.7}s; background: conic-gradient(${ring.color} ${LIT}turn, color-mix(in srgb, ${ring.color} ${(ring.rest ?? REST) * 100}%, transparent) 0)`;
    d = next;
  };
  await draw();
  if (gone.aborted) return async () => {};
  document.body.append(box);
  window.addEventListener("resize", () => { void draw().catch(() => {}); }, { signal: gone });
  const t0 = performance.now();
  const step = () => {
    if (!box.isConnected) return;
    if (d && moving()) turn(screen.getContext("2d")!, d, performance.now() - t0);
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
  return async () => {
    await box.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 110, fill: "forwards" }).finished.catch(() => {});
    box.remove();
  };
}

/** What moves on the page's own first screen besides the round ring, which is a .spin. */
function turn(g: G, d: Drawn, t: number) {
  const { first: f, k } = d, { color, sides, rest = REST, turn: seconds = 0.7 } = f.ring, r = f.ring.r * d.u, w = f.ring.w * d.u;
  f.moves?.forEach((m, i) => { const ms = t < m.from * m.ms ? t : m.from * m.ms + ((t - m.from * m.ms) % ((m.n - m.from) * m.ms)); paint(g, m, d.under[i]!, k, ms); });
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
