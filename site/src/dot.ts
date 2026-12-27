import { liquid, type Shape } from "./liquid";
import { currentLook } from "./look";
import { expect, ready } from "./ready";

// The drop of the logo's metal under the pointer. On the first screen it runs out of the capsule and follows a mouse, in front of
// everything there: on words it's their caret, under a link in the top bar it's a line, and a button takes it in. There they run together
// like two drops: a strand forms, the drop's metal goes into the button and stands under the pointer as a hill, and on the way out the
// strand gets thin and snaps. On the other screens there's no drop, and the download buttons still rise under the pointer.
//
// It's drawn into one canvas over the window (liquid.ts), only while something in it moves. Near the capsule, where it hangs together
// with the capsule's own drops, Mark.tsx draws it instead (`dot.atLogo`); further off the two drawings are the same.

/** Where the logo's metal is in the window: its centre and pixels per unit (Mark.tsx keeps it current while it draws). */
export const logo = { x: 0, y: 0, unit: 147 };
/** The drop, in the window's pixels: centre, half sizes, corner radius, the smear back along its path, how far in its edge is round.
 *  `inside`: the pointer is on the first screen, and `on` what's under it. `sill`: the top bar's lower edge.
 *  `home`: where in the capsule it waits. */
export const dot = {
  x: 0, y: 0, w: 0, h: 0, r: 0, sx: 0, sy: 0, round: 10, home: { x: 0, y: 0, there: false },
  inside: false, sill: 0, px: -1e4, py: -1e4, on: null as Element | null, atLogo: false, awake: false,
};
const SIZE = 0.085; // the drop's radius, in the logo's units
const APART = 46; // how far off the edge the strand snaps (pixels in a window of 1440x800, as all lengths here)
const CARET = 2.75, LINE = 1.75; // half as thick as the caret, and the line under a link

type Spring = [x: number, v: number];
/** By damping ratio (under 1 overshoots), in two steps so stiff springs stay steady at 30 fps. */
function spring(s: Spring, to: number, k: number, zeta: number, dt: number) {
  for (let i = 0, h = dt / 2; i < 2; i++) { s[1] += ((to - s[0]) * k - s[1] * 2 * zeta * Math.sqrt(k)) * h; s[0] += s[1] * h; }
}
const clamp = (x: number, a: number, b: number) => Math.max(a, Math.min(b, x));
const ramp = (x: number, a: number, b: number) => { const k = clamp((x - a) / (b - a), 0, 1); return k * k * (3 - 2 * k); };
const rgb = (hex: string) => { const n = parseInt(hex.trim().slice(1), 16); return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]; };

/** A button the metal is in, or was until just now. */
interface Vessel {
  el: Element; kind: 1 | 2 | 3; floor: boolean; top: number[]; low: number[]; rim: number[];
  x: number; y: number; hw: number; hh: number; r: number; // its box: centre, half sizes, corner radius
  tied: boolean; on: boolean; ringed: boolean;
  full: Spring; // how much of the drop is in it
  hill: Spring; bx: number; by: number; // how high the metal stands under the pointer, and where
  foot: [number, number]; tip: [number, number]; snap: number; // the strand, and 0 to 1: how far it has gone back since it snapped
  rips: { x: number; y: number; at: number; s: number }[];
}
const vessels = new Map<Element, Vessel>();

const kindOf = (el: Element) => (el.matches(".mbtn") ? 1 : el.matches(".pick, html") ? 3 : 2);
const floor = document.documentElement; // the window's lower edge takes the drop in too
/** Its place now. A picked game has its ring already (Mark.tsx): the metal runs into that. */
function place(v: Vessel) {
  if (v.floor) { Object.assign(v, { x: innerWidth / 2, y: innerHeight + 60, hw: innerWidth, hh: 60, r: 0 }); return; }
  const el = v.kind === 3 ? v.el.firstElementChild ?? v.el : v.el, b = el.getBoundingClientRect(), out = v.ringed ? 5.5 : 0;
  v.x = b.left + b.width / 2; v.y = b.top + b.height / 2; v.hw = b.width / 2 + out; v.hh = b.height / 2 + out;
  v.r = v.kind === 3 ? b.width * 0.24 + out : v.hh;
}
function vesselOf(el: Element): Vessel {
  let v = vessels.get(el);
  if (!v) {
    const css = getComputedStyle(el), of = (n: string) => rgb(css.getPropertyValue(n) || "#000000"), kind = kindOf(el);
    v = {
      el, kind, floor: el === floor, top: kind === 2 ? of("--top") : [0, 0, 0], low: kind === 2 ? of("--low") : [0, 0, 0], rim: kind === 2 ? of("--rim") : [0, 0, 0],
      x: 0, y: 0, hw: 0, hh: 0, r: 0, tied: false, on: false, ringed: el.matches('.pick[aria-pressed="true"]'),
      full: [0, 0], hill: [0, 0], bx: 0, by: 0, foot: [0, 0], tip: [0, 0], snap: 1, rips: [],
    };
    place(v);
    v.bx = v.x; v.by = v.y;
    vessels.set(el, v);
  }
  return v;
}
/** How far a place is from its edge (less than 0: inside), and which way that is. */
function edge(v: Vessel, x: number, y: number): [number, number, number] {
  const r = Math.min(v.r, v.hw, v.hh), at = (x: number, y: number) => {
    const dx = Math.abs(x - v.x) - v.hw + r, dy = Math.abs(y - v.y) - v.hh + r;
    return Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) + Math.min(Math.max(dx, dy), 0) - r;
  };
  const d = at(x, y), gx = at(x + 0.5, y) - at(x - 0.5, y), gy = at(x, y + 0.5) - at(x, y - 0.5), l = Math.hypot(gx, gy) || 1;
  return [d, gx / l, gy / l];
}

// ---- what the pointer is on
let mouse = false, held = false, focus: Element | null = null, near: Element[] = [], pressed = 0, pressSeen = 0;
let line: { x?: number; y: number; h: number } | null = null; // the line of words it's on, or where the end of what's being marked is
let marks = false;
const FIRST = ".hero, .nav-wrap, .dl-toast";
const first = () => (document.getElementById("top")?.getBoundingClientRect().bottom ?? 0) > innerHeight * 0.4;

/** Where the letters are at a place in the text. */
function letter(node: Node | null, offset: number, after: boolean) {
  if (!(node instanceof Text) || !node.data.trim()) return null;
  const r = document.createRange(), at = clamp(after ? offset - 1 : offset, 0, node.length - 1);
  r.setStart(node, at); r.setEnd(node, at + 1);
  const b = r.getBoundingClientRect();
  return b.height ? { b, x: offset > at ? b.right : b.left, y: b.top + b.height / 2, h: parseFloat(getComputedStyle(node.parentElement!).fontSize) * 1.02 } : null;
}
function lineAt(x: number, y: number): typeof line {
  const d = document as Document & { caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null };
  const p = d.caretPositionFromPoint?.(x, y), old = p ? null : document.caretRangeFromPoint?.(x, y);
  // (the browser names the nearest place between two letters, however far off that is)
  for (const after of [true, false]) {
    const q = letter(p?.offsetNode ?? old?.startContainer ?? null, p?.offset ?? old?.startOffset ?? 0, after);
    if (q && y > q.b.top - 4 && y < q.b.bottom + 4 && x > q.b.left - 12 && x < q.b.right + 12) return { y: q.y, h: q.h };
  }
  return null;
}
/** The capsule is still shut (App.tsx): the drop comes out of it on the beat the lid pops, never before. */
const early = () => floor.classList.contains("opening");
function look(under: Element | null) {
  if (early()) under = null;
  dot.inside = mouse && !!under?.closest(FIRST) && first();
  dot.on = dot.inside ? under!.closest("[data-metal]") : mouse ? under?.closest(".mbtn") ?? null : null;
  marks = false; line = null;
  if (!dot.inside) { near = []; return; }
  dot.sill = document.querySelector(".nav")?.getBoundingClientRect().bottom ?? 0;
  near = [...document.querySelectorAll('[data-metal="button"], [data-metal="icon"]')];
  const s = held ? getSelection() : null;
  if (s && !s.isCollapsed && s.focusNode && document.getElementById("top")!.contains(s.focusNode)) {
    // it stays where what's being marked ends
    const back = !!s.anchorNode && (s.anchorNode === s.focusNode ? s.focusOffset < s.anchorOffset : !!(s.anchorNode.compareDocumentPosition(s.focusNode) & Node.DOCUMENT_POSITION_PRECEDING));
    line = letter(s.focusNode, s.focusOffset, !back) ?? lineAt(dot.px, dot.py);
    marks = !!line;
  } else if (!dot.on) line = lineAt(dot.px, dot.py);
}

// ---- how it moves
const X: Spring = [0, 0], Y: Spring = [0, 0], W: Spring = [0, 0], H: Spring = [0, 0], R: Spring = [0, 0];
let z = 1, out = false; // (out: it has left the capsule)
const ripple = (v: Vessel, x: number, y: number, s: number) => { if (v.kind !== 3) v.rips = [...v.rips.slice(-1), { x: x - v.x, y: y - v.y, at: performance.now(), s }]; };
const rest = (s: Spring, to: number, eps = 0.02) => { if (Math.abs(s[0] - to) < eps && Math.abs(s[1]) < eps * 20) { s[0] = to; s[1] = 0; return true; } return false; };

/** A step of its way, `dt` seconds. */
function move(dt: number) {
  const now = performance.now(), size = SIZE * logo.unit, lead = dot.inside && !marks ? dot.on : null, bar = lead?.getAttribute("data-metal") === "bar" ? lead : null;
  z = logo.unit / 147;
  // what it could run into: the button it's nearest to. As a caret or a line it runs into nothing
  let host: Vessel | null = null;
  const free = dot.inside && !bar && !line;
  if (dot.inside) {
    let least = 60 * z;
    for (const el of near) {
      const b = el.getBoundingClientRect(), d = Math.hypot(Math.max(b.left - X[0], 0, X[0] - b.right), Math.max(b.top - Y[0], 0, Y[0] - b.bottom));
      if (el === lead ? least > -1 : d < least) { least = el === lead ? -1 : d; host = vesselOf(el); }
    }
    if (!lead && innerHeight - Y[0] < Math.min(least, 40 * z)) host = vesselOf(floor);
  } else if (dot.on) host = vesselOf(dot.on);
  if (focus) vesselOf(focus);

  let given = 0, still = true;
  for (const v of vessels.values()) {
    if (!v.el.isConnected) { vessels.delete(v.el); continue; }
    const ringed = v.el.matches('.pick[aria-pressed="true"]');
    if (ringed !== v.ringed) { v.ringed = ringed; v.full = [0, 0]; } // (the ring takes over)
    place(v);
    const [d, nx, ny] = edge(v, X[0], Y[0]), over = v.floor ? free && innerHeight - dot.py < 9 * z : v.el === dot.on, small = v.kind === 2;
    const reach = (small ? 0.62 : 1) * APART * z;
    if (!v.tied && v === host && free && out && !dot.atLogo && (over && !v.floor ? d < 0 : d < W[0] + 4 * z)) {
      // they touch
      v.tied = true; v.snap = 0;
      v.foot = [X[0] - nx * (d + 6 * z), Y[0] - ny * (d + 6 * z)];
      if (v.full[0] < 0.1) { [v.bx, v.by] = v.foot; v.hill[1] += 5; ripple(v, ...v.foot, 0.55); }
    } else if (v.tied && !over && (d > reach || !free || v !== host)) {
      // it snaps: what's left of the strand goes back into the button, and the drop is round again
      v.tied = false;
      if (d > 0) { v.hill[1] -= 7; W[1] += 2.5 * size; H[1] -= 2.5 * size; }
    }
    v.on = (over && (v.tied || !dot.inside)) || v.el === focus; // (the pointer is there before the drop is)
    // it slides along the edge with the drop
    if (v.tied) { const k = Math.min(1, dt * 26); v.foot[0] += (X[0] - nx * (d + 6 * z) - v.foot[0]) * k; v.foot[1] += (Y[0] - ny * (d + 6 * z) - v.foot[1]) * k; v.tip = [X[0], Y[0]]; }
    else if (v.snap < 1) { v.snap = Math.min(1, v.snap + dt / 0.16); const k = Math.min(1, dt * 20); v.tip[0] += (v.foot[0] - v.tip[0]) * k; v.tip[1] += (v.foot[1] - v.tip[1]) * k; }
    const full = v.on ? 1 : v.tied ? 1 - ramp(d, -0.3 * size, reach * 0.85) : 0, high = v.on ? 1 : v.tied ? 0.4 * v.full[0] : 0;
    spring(v.full, full, 300, 0.8, dt);
    if (v.on && now - pressed < 90 && pressed > pressSeen) { pressSeen = pressed; v.hill[1] -= 16; ripple(v, over ? dot.px : v.x, over ? dot.py : v.y, 1); }
    spring(v.hill, high, 190, 0.34, dt);
    // the hill follows the pointer, and starts and ends where the strand is
    const [ex, ey] = over ? (dot.inside ? [X[0], Y[0]] : [dot.px, dot.py]) : v.el === focus ? [v.x, v.y] : v.tied || d > 0 ? v.foot : [v.bx, v.by];
    const follow = Math.min(1, dt * (over ? 15 : 9));
    if (over && !dot.inside && v.hill[0] < 0.02) { v.bx = ex; v.by = ey; }
    v.bx += (clamp(ex, v.x - v.hw, v.x + v.hw) - v.bx) * follow; v.by += (clamp(ey, v.y - v.hh, v.y + v.hh) - v.by) * follow;
    v.rips = v.rips.filter((q) => now - q.at < 1500);
    if (v === host && (v.tied || over)) given = clamp(v.full[0], 0, 1);
    const quiet = [rest(v.full, full, 0.002), rest(v.hill, high, 0.002)].every(Boolean) && !v.rips.length && (v.tied || v.snap >= 1) && Math.hypot(clamp(ex, v.x - v.hw, v.x + v.hw) - v.bx, clamp(ey, v.y - v.hh, v.y + v.hh) - v.by) < 0.1;
    if (quiet && !v.on && !v.tied && v !== host) vessels.delete(v.el);
    still &&= quiet;
  }

  // where it wants to be, and how big
  let tx = dot.home.x, ty = dot.home.y, tw = size * 0.94, th = tw, tr = tw, k = 320, zeta = 0.62, soft = 0.42;
  if (dot.inside && bar) {
    // (under the words of the link, inside the bar)
    const b = bar.getBoundingClientRect(), pad = parseFloat(getComputedStyle(bar).paddingLeft) || 0, t = Math.max(1.5, LINE * Math.min(1.5, z));
    tx = b.left + b.width / 2; ty = b.bottom - (pad ? 6 : 1); tw = b.width / 2 - pad; th = tr = t; k = 260; zeta = 0.78; soft = 0.8;
  } else if (dot.inside && line) {
    const t = CARET * clamp(z, line.h < 30 ? 0.9 : 1, 1.8) + (marks ? Math.min(1.5, Math.abs(X[1]) / 400) : 0);
    tx = line.x ?? dot.px; ty = line.y; tw = tr = t; th = Math.max(line.h / 2, 2 * t); k = marks ? 2600 : 900; zeta = 0.85; soft = 0.6;
  } else if (dot.inside) {
    tx = dot.px; ty = dot.py;
    tw = th = tr = size * Math.sqrt(1 - given);
    if (given) soft = 0.75;
  }
  if (!dot.home.there && !dot.inside) { tx = X[0]; ty = Y[0]; tw = th = tr = 0; } // (no capsule to go back to)
  if (!out) {
    if (dot.inside) { out = true; X[0] = dot.home.there ? dot.home.x : dot.px; Y[0] = dot.home.there ? dot.home.y : dot.py; X[1] = Y[1] = 0; W[0] = H[0] = R[0] = dot.home.there ? size * 0.94 : 0; }
    else { W[0] = H[0] = R[0] = 0; X[0] = tx; Y[0] = ty; }
  }
  if (out) {
    spring(X, tx, k, zeta, dt); spring(Y, ty, k, zeta, dt);
    if (pressed > pressSeen && now - pressed < 90) { pressSeen = pressed; W[1] += 2 * W[0]; H[1] -= 2 * H[0]; } // a press squashes it, and it wobbles back
    const quick = given ? 520 : 230;
    spring(W, tw, quick, soft, dt); spring(H, th, quick, soft, dt); spring(R, tr, quick, Math.max(soft, 0.5), dt);
    const there = [rest(X, tx), rest(Y, ty), rest(W, tw), rest(H, th), rest(R, tr)].every(Boolean);
    if (there && !dot.inside) out = false;
    still &&= there;
  }
  // fast, it smears back along its path, and a round drop thins to keep its size
  const formed = !!(bar || line), long = 0.45 * logo.unit, back = formed ? (marks ? 0.02 : 0.012) : 0.02;
  let sx = -X[1] * back, sy = -Y[1] * back;
  const l = Math.hypot(sx, sy), most = formed ? 0.2 * logo.unit : long * Math.sqrt(1 - given);
  if (l > most) { sx *= most / l; sy *= most / l; }
  const thin = formed ? 1 : 1 - 0.3 * Math.min(1, l / long);
  Object.assign(dot, { x: X[0], y: Y[0], w: out ? Math.max(0, W[0]) * thin : 0, h: Math.max(0, H[0]) * thin, r: Math.max(0, R[0]) * thin, sx, sy, round: formed || given ? clamp(0.07 / SIZE * Math.min(W[0], H[0]), 1.2, 0.07 * logo.unit) : 0.07 * logo.unit });
  dot.awake = !still;
}

// ---- what a drop leaves on the window's edge where it lands
interface Wave { id: number; x: number; t: number; thick: number; tail: number }
let waves: Wave[] = [], shade = "", landings = 0; // (shade: its colour, as the look's)
const RUNS = 1.15; // seconds until it has gone all the way round
/** A drop has reached the bottom of the window at x: it goes into the edge there, and a low wave runs along it both ways and up the sides.
 *  Says whether it's drawn here from now on. */
export function splash(x: number, thick: number, tail: number, colour: string): boolean {
  if (!ink?.able()) return false;
  waves = [...waves.slice(-1), { id: ++landings, x, t: 0, thick, tail }];
  shade = colour;
  wake();
  return true;
}
const went = (t: number) => 1 - Math.exp(-((t / 0.55) ** 1.35)); // (it sets off gently)
function flow(dt: number) {
  const pace = first() ? 1.45 : 3; // (somebody who goes on isn't kept waiting for it)
  for (const w of waves) w.t += dt * pace;
  waves = waves.filter((w) => w.t < 1.55);
}
/** How far along the window's edge a wave has come, in pixels from where its drop landed, and how far that is to the end. */
function reach(q: Wave): [number, number] { const far = Math.max(q.x, floor.clientWidth - q.x) + innerHeight; return [far * went(q.t) / went(RUNS), far]; }
export interface Front { id: number; x: number; run: number; far: number }
/** The waves on their way, for the look's colour to come over the page along with them (Background.tsx). The newest last. */
export const fronts = (): Front[] => waves.map((q) => { const [run, far] = reach(q); return { id: q.id, x: q.x, run, far }; });
/** How far a place in the window is from where a drop landed, the way a wave goes: along the lower edge, then up. */
export const along = (f: Front, x: number, y: number) => Math.abs(x - f.x) + innerHeight - y;
function edges(page: Shape): { part: number[]; is: Shape }[] {
  if (!waves.length) return [];
  const w = floor.clientWidth, h = innerHeight, now = waves.at(-1)!, all = [0, 1].flatMap((i) => {
    const q = waves[i];
    if (!q) return [0, 0, 0, 0];
    const [run] = reach(q);
    return [q.x, 1 + run, 15 * z * ramp(q.t, 0, 0.09) * (1 - 0.75 * ramp(q.t, 0.5, 1.2)), (3.4 * ramp(q.t, 0, 0.12) - 5.4 * ramp(q.t, 0.75, 1.5)) * Math.min(1.5, z)];
  });
  // the drop sinks in, its tail last
  const sinks = clamp(1 - now.t / 0.2, 0, 1), fall = [now.x, h + 5 * z * (1 - sinks), now.thick * sinks, now.tail * sinks * sinks];
  const is: Shape = { ...page, uSize: [w, h], uWave: all, uFall: fall, uRim: rgb(shade) }, most = Math.max(all[2], all[6]) + 5 * z, low = Math.ceil(most + 5 * z), thin = Math.ceil(0.7 * most + 4 * z);
  return [[0, h - low, w, h], [0, 0, thin, h - low], [w - thin, 0, w, h - low], [thin, 0, w - thin, Math.ceil(0.35 * most + 2 * z)], ...(sinks ? [[now.x - 40 * z, h - low - now.tail - 20, now.x + 40 * z, h - low]] : [])].map((part) => ({ part, is }));
}

// ---- how it's drawn
let ink: ReturnType<typeof liquid> = null, drawn = "";
function shapes(): { part: number[]; is: Shape }[] {
  const now = performance.now(), all: { part: number[]; is: Shape }[] = [], head = out && !dot.atLogo && dot.w > 0.3;
  const drop = [dot.x, dot.y, dot.w, dot.h], bent = [dot.r, dot.sx, dot.sy, dot.round], none = [0, 0, 0, 0];
  const part = (x: number, y: number, w: number, h: number, by: number) => [x - w - by, y - h - by, x + w + by, y + h + by];
  const spread = (a: number[], b: number[]) => [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[2], b[2]), Math.max(a[3], b[3])];
  const own = [Math.min(dot.x, dot.x + dot.sx) - dot.w - 3, Math.min(dot.y, dot.y + dot.sy) - dot.h - 3, Math.max(dot.x, dot.x + dot.sx) + dot.w + 3, Math.max(dot.y, dot.y + dot.sy) + dot.h + 3];
  const page: Shape = { uLogo: [logo.x, logo.y, logo.unit], uZ: z };
  // (the drop is drawn along with the button it's nearest to, for the two to run together)
  const to = head ? [...vessels.values()].filter((v) => v.tied).at(-1) ?? [...vessels.values()].filter((v) => v.snap >= 1).sort((a, b) => edge(a, dot.x, dot.y)[0] - edge(b, dot.x, dot.y)[0])[0] : undefined;
  if (head && !to) all.push({ part: own, is: { ...page, uKind: 0, uHead: drop, uHeadR: bent, uThin: [0, 0, 0] } });
  for (const v of vessels.values()) {
    const small = v.kind === 2, line = Math.max(1, v.hh * 0.038), wide = clamp(v.hh * 0.62, 9 * z, 32 * z), high = v.hill[0], full = clamp(v.full[0], 0, 1.2);
    const strand = v.tied ? (v.on ? 0 : v.full[0]) : v.snap < 1 ? 1 - v.snap : 0, [d] = edge(v, dot.x, dot.y), most = Math.min(9 * z, v.hh * 0.3);
    const box = part(v.x, v.y, v.hw, v.hh, 16 * z), hill = part(v.bx, v.by, 4 * wide, 4 * wide, 0);
    let where = [Math.max(box[0], hill[0]), Math.max(box[1], hill[1]), Math.min(box[2], hill[2]), Math.min(box[3], hill[3])];
    for (const q of v.rips) where = spread(where, part(v.x + q.x, v.y + q.y, 190 * z, 190 * z, 0));
    where = [Math.max(box[0], where[0]), Math.max(box[1], where[1]), Math.min(box[2], where[2]), Math.min(box[3], where[3])];
    if (small || v.kind === 3) where = v.floor ? part(v.bx, innerHeight, 90 * z, 20 * z, 0) : box;
    if (strand) where = spread(where, spread(part(...v.foot, 0, 0, 18 * z), part(...v.tip, 0, 0, 18 * z)));
    if (v === to) where = spread(where, own);
    all.push({ part: where, is: {
      ...page, uKind: v.kind, uBox: [v.x, v.y, v.hw, v.hh], uRound: v.r, uHead: v === to ? drop : none, uHeadR: v.kind === 3 ? [...bent.slice(0, 3), Math.max(dot.round, 0.07 * logo.unit * Math.min(1, full))] : bent,
      uGrow: v.kind === 1 || v.floor ? 0 : (v.kind === 3 ? (v.ringed ? 0.8 : 3) : 2.2 * Math.min(1.4, z)) * full,
      uBulge: [v.bx, v.by, (v.kind === 1 ? 1 : v.kind === 2 ? 0.75 : 0) * wide * high, Math.max(0, high) * (v.floor ? 6 * z : v.kind === 3 ? 0.6 : most)], uWide: v.floor ? 24 * z : wide,
      uNeck: [...v.foot, ...v.tip], uThin: [strand ? (small ? 6.5 : 9) * z * Math.min(1, strand * 4) : 0, 1 - 0.84 * ramp(d, 0, (small ? 0.62 : 1) * APART * z), v.tied ? 0 : ramp(v.snap, 0, 0.4)],
      uRip: [0, 1].flatMap((i) => (v.rips[i] ? [v.x + v.rips[i].x, v.y + v.rips[i].y, (now - v.rips[i].at) / 1000, v.rips[i].s] : none)),
      uTop: v.top, uLow: v.low, uRim: v.kind === 1 ? rgb(currentLook().lid).map((c, i) => c * 0.6 + [0.9098, 0.9176, 0.9373][i] * 0.4) : v.rim, uLine: line,
    } });
  }
  return [...edges(page), ...all];
}
function draw() {
  if (!ink?.able()) return;
  const all = shapes(), as = all.length ? `${innerWidth} ${innerHeight} ${devicePixelRatio} ${JSON.stringify(all.map((q) => q.is), (_, v) => (typeof v === "number" ? Math.round(v * 50) / 50 : v))}` : "";
  if (as === drawn) return; // nothing moved
  drawn = as;
  ink.draw(all);
}

// ---- when. While the logo draws, it takes this along in its own frames, so the two never come apart; else it runs by itself
let frame = 0, last = 0, led = false;
/** A step along with the logo's own frame. The drop's place is known after it, and drawDot() puts it on the page. */
export function leadDot(dt: number) { led = true; if (ink) { move(dt); flow(dt); } }
export { draw as drawDot };
/** The page moved under a still pointer: what's under it now? */
export function lookAgain() { if (mouse) look(document.elementFromPoint(dot.px, dot.py)); wake(); }
function tick(now: number) {
  frame = 0;
  if (led) { led = false; frame = requestAnimationFrame(tick); return; }
  dot.atLogo = false; dot.home.there = false;
  const dt = Math.min(1 / 30, last ? (now - last) / 1000 : 1 / 60);
  move(dt); flow(dt);
  last = now;
  draw();
  if (dot.awake || waves.length) frame = requestAnimationFrame(tick); else last = 0;
}
function wake() { if (!frame && ink) frame = requestAnimationFrame(tick); }

/** Starts it, for a mouse. Returns what ends it. */
export function startDot(): () => void {
  if (!matchMedia("(hover: hover) and (pointer: fine)").matches) return () => {};
  const canvas = Object.assign(document.createElement("canvas"), { className: "dot", width: 1, height: 1 }), html = document.documentElement;
  canvas.setAttribute("aria-hidden", "true");
  expect("dot");
  ink = liquid(canvas, (can) => { ready("dot"); html.classList.toggle("liquid", can); drawn = ""; wake(); });
  if (!ink) { ready("dot"); return () => {}; }
  document.body.append(canvas);
  canvas.addEventListener("webglcontextlost", () => html.classList.remove("liquid"));
  const go = new AbortController(), on = <K extends keyof WindowEventMap>(what: K, f: (e: WindowEventMap[K]) => void) => addEventListener(what, f, { passive: true, signal: go.signal });
  const at = (e: PointerEvent) => { mouse = e.pointerType === "mouse"; held = mouse && (e.buttons & 1) > 0; dot.px = e.clientX; dot.py = e.clientY; look(e.target instanceof Element ? e.target : null); wake(); };
  on("pointermove", at);
  on("pointerdown", (e) => { at(e); if (mouse) pressed = performance.now(); });
  on("pointerup", at);
  const away = () => { mouse = held = false; look(null); wake(); };
  on("pointercancel", away);
  on("blur", () => { held = false; });
  on("scroll", lookAgain);
  document.documentElement.addEventListener("pointerleave", away, { signal: go.signal });
  document.addEventListener("selectionchange", () => { if (held) lookAgain(); }, { signal: go.signal });
  // Tab onto a button and the metal stands in its middle; Enter ripples from there
  document.addEventListener("focusin", (e) => { const t = (e.target as Element).closest?.('.mbtn, [data-metal="button"], [data-metal="icon"]'); focus = t && !early() && t.matches(":focus-visible") ? t : null; wake(); }, { signal: go.signal });
  document.addEventListener("focusout", () => { focus = null; wake(); }, { signal: go.signal });
  document.addEventListener("click", (e) => { if (e.detail === 0 && focus) { pressed = performance.now(); wake(); } }, { signal: go.signal });
  return () => {
    go.abort(); cancelAnimationFrame(frame); frame = 0;
    ready("dot"); ink?.end(); ink = null; canvas.remove(); html.classList.remove("liquid");
    vessels.clear(); waves = []; out = mouse = held = false; focus = null; look(null); drawn = "";
    Object.assign(dot, { w: 0, h: 0, r: 0, atLogo: false, awake: false });
  };
}
