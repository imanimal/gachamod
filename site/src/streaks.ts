import { compiled } from "./compiled";
import { expect, ready } from "./ready";

// How the page looks while it races past (scroll.ts): pulled into long streaks along its way, the longer the faster, as a film
// camera would see it. Every screen has a small sketch of itself, drawn from what's really on it: its pictures, the colours of
// its cards, its lines of text, the ball. While the page races they're smeared over the page's real place, and the screens
// themselves step aside.
//
// It has to look fast without flickering (WCAG 2.3.1). So there are two smears: a long one over a screen or more, in which
// bright and dark screens melt into one even stream, and over it what's as long as the page moves in a frame, which shows the
// speed. That only carries what differs from its surroundings, and what splits the stream into fine threads takes from one what
// it gives to the next: neither changes how bright a place is.

const WIDE = 512, TALL = 192; // a sketch of one window
const LEVELS = 7; // copies of the sketches, each half as tall as the last one: a long smear takes its samples from a short one

const VERT = /* glsl */ `#version 300 es
in vec2 at;
out vec2 uv;
void main() { uv = at * 0.5 + 0.5; gl_Position = vec4(at, 0.0, 1.0); }`;
const SHRINK = /* glsl */ `#version 300 es
precision highp float;
in vec2 uv;
uniform sampler2D from;
uniform vec2 over; // how far apart its samples are
uniform int count;
out vec4 color;
void main() { vec4 s = vec4(0.0); for (int i = 0; i < count; i++) s += texture(from, uv + over * (float(i) + 0.5 - 0.5 * float(count))); color = s / float(count); }`;
const SMEAR = /* glsl */ `#version 300 es
precision highp float;
in vec2 uv;
uniform sampler2D far;  // the sketches for the long smear,
uniform sampler2D near; // for the threads,
uniform sampler2D calm; // and with everything beside each other mixed: what the threads leave out
uniform vec4 where;     // the window's upper edge and height, and how long the two smears are; all in heights of the sketches
uniform float pull, even, fade; // how far it's pulled into threads, how evenly it has to shine, and how much of it shows
out vec4 color;
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
vec4 smear(sampler2D t, float y, float len, float off) { vec4 s = vec4(0.0); for (int i = 0; i < 14; i++) s += texture(t, vec2(uv.x, y + len * ((float(i) + off) / 14.0 - 0.5))); return s / 14.0; }
// So many threads to a window's width, each brighter and darker along the way: 1 on average. They're fixed to the page, so they race with it.
float thread(float many, float y, float len) {
  float x = floor(uv.x * many), q = y / (where.y * len) + 9.0 * hash(vec2(x, 3.0)), k = fract(q);
  float a = hash(vec2(x, floor(q))), b = hash(vec2(x, floor(q) + 1.0)), v = mix(a, b, k * k * (3.0 - 2.0 * k));
  return 3.2 * v * v;
}
vec3 vivid(vec3 c, float k) { float l = dot(c, vec3(0.2126, 0.7152, 0.0722)); return max(mix(vec3(l), c, k), 0.0); }
void main() {
  float y = where.x + (1.0 - uv.y) * where.y, off = hash(vec2(floor(uv.x * 480.0), 1.0));
  vec4 c = smear(far, y, where.z, off), t = (smear(near, y, where.w, off) - smear(calm, y, where.w, off));
  float fine = mix(1.0, thread(420.0, y, 1.6) * mix(1.0, thread(90.0, y, 2.6), 0.6), pull);
  vec3 light = vivid(c.rgb, 1.0 + 1.5 * pull) * mix(1.0, 0.95, pull) * fine + vivid(max(t.rgb, 0.0), 1.8) * mix(0.6 + 2.0 * pull, 0.45, even) + min(t.rgb, 0.0) * mix(0.8, 0.45, even);
  light = max(light, 0.0);
  light = light / (1.0 + 0.35 * light);
  float a = max(c.a * mix(1.0, 0.8, pull), max(light.r, max(light.g, light.b)));
  a = clamp(a, 0.0, 1.0);
  color = vec4(pow(light / max(a, 0.001), vec3(1.0 / 2.2)) * a, a) * fade;
}`;

interface Tex { tex: WebGLTexture; w: number; h: number; to: WebGLFramebuffer }
interface Gl { gl: WebGL2RenderingContext; shrink: WebGLProgram; smear: WebGLProgram; at: Record<string, WebGLUniformLocation | null>; levels: Tex[]; wide: Tex[]; rows: number }
let canvas: HTMLCanvasElement | null = null, g: Gl | null = null, stale = true, idle = 0;
const SCREENS = ".screen, .rest", dirty = new Set<HTMLElement>();
const later = (f: () => void) => { if ("requestIdleCallback" in window) return requestIdleCallback(f, { timeout: 1500 }); return setTimeout(f, 60) as unknown as number; };

export function prepareStreaks() {
  if (canvas) return;
  canvas = Object.assign(document.createElement("canvas"), { className: "streaks", hidden: true, width: 960, height: 360 });
  canvas.setAttribute("aria-hidden", "true");
  document.body.append(canvas);
  const gl = canvas.getContext("webgl2", { antialias: false, depth: false });
  if (!gl) return;
  expect("streaks");
  canvas.addEventListener("webglcontextlost", (e) => { e.preventDefault(); g = null; });
  canvas.addEventListener("webglcontextrestored", () => void make());
  const make = async () => {
    const link = (frag: string) => {
      const p = gl.createProgram();
      for (const [type, source] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, frag]] as const) { const s = gl.createShader(type)!; gl.shaderSource(s, source); gl.compileShader(s); gl.attachShader(p, s); }
      gl.bindAttribLocation(p, 0, "at");
      gl.linkProgram(p);
      return p;
    };
    const shrink = link(SHRINK), smear = link(SMEAR);
    await compiled(gl);
    if (gl.getProgramParameter(shrink, gl.LINK_STATUS) && gl.getProgramParameter(smear, gl.LINK_STATUS)) {
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, 3, -1, -1, 3, -1]), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      const at = Object.fromEntries([...["from", "over", "count"].map((n) => [n, gl.getUniformLocation(shrink, n)]), ...["far", "near", "calm", "where", "pull", "even", "fade"].map((n) => [n, gl.getUniformLocation(smear, n)])]);
      g = { gl, shrink, smear, at, levels: [], wide: [], rows: 0 };
      stale = true;
      sketchAgain();
    }
    ready("streaks");
  };
  void make();
}

/** One part of the page as a small picture, in its own proportions. */
function sketch(el: HTMLElement): HTMLCanvasElement {
  const box = el.getBoundingClientRect(), kx = WIDE / innerWidth, ky = TALL / innerHeight, c = document.createElement("canvas");
  c.width = WIDE; c.height = Math.max(1, Math.round(box.height * ky));
  const x = c.getContext("2d")!, range = document.createRange();
  x.scale(kx, ky);
  x.translate(-box.left, -box.top);
  const stage = (r: DOMRect, of: CSSStyleDeclaration) => {
    const v = (n: string) => of.getPropertyValue(n).trim() || "#000";
    x.fillStyle = v("--ground"); x.fillRect(r.left, r.top, r.width, r.height);
    for (const [name, px, py, a] of [["--side", 0, 1, 0.55], ["--light", 1, 0, 0.8]] as const) {
      const at = [r.left + px * r.width, r.top + py * r.height], light = x.createRadialGradient(at[0], at[1], 0, at[0], at[1], Math.hypot(r.width, r.height) * 0.75);
      light.addColorStop(0, v(name)); light.addColorStop(1, "transparent");
      x.globalAlpha = a; x.fillStyle = light; x.fillRect(r.left, r.top, r.width, r.height); x.globalAlpha = 1;
    }
  };
  const walk = document.createTreeWalker(el, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, (n) => (n instanceof Element && (n.matches(".flow, .pour, video, script, .mark") || getComputedStyle(n).display === "none") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT));
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    if (n instanceof Text) {
      if (!n.data.trim()) continue;
      // (letters cover about half of a line's height, and a part of that)
      x.fillStyle = getComputedStyle(n.parentElement!).color; x.globalAlpha = n.parentElement!.closest("h1, h2, h3") ? 0.7 : 0.34;
      range.selectNodeContents(n);
      for (const r of range.getClientRects()) x.fillRect(r.left, r.top + r.height * 0.24, r.width, r.height * 0.52);
      x.globalAlpha = 1;
      continue;
    }
    const e = n as HTMLElement, r = e.getBoundingClientRect();
    if (r.width < 3 || r.height < 3) continue;
    const of = getComputedStyle(e);
    if (e instanceof HTMLImageElement) {
      if (!e.complete || !e.naturalWidth || e.classList.contains("waits")) continue;
      // (of the theme screen's pictures, which lie on each other, only the one on top)
      if ([...e.parentElement!.children].some((o) => o instanceof HTMLImageElement && !o.classList.contains("waits") && Number(o.style.zIndex) > Number(e.style.zIndex))) continue;
      const s = Math.max(r.width / e.naturalWidth, r.height / e.naturalHeight);
      x.save();
      // (only as much of it as shows. The browsers disagree on what a part of a picture that comes in several sizes is, so it's drawn whole)
      for (const by of [e, e.closest(".crop, .win"), e.closest(".fcard")]) if (by) { const q = by.getBoundingClientRect(); x.beginPath(); x.rect(q.left, q.top, q.width, q.height); x.clip(); }
      x.drawImage(e, r.left, r.top, e.naturalWidth * s, e.naturalHeight * s);
      x.restore();
    } else if (e.matches(".stage, .fcard")) stage(r, of);
    else if (e.matches(".compare")) stage(new DOMRect(r.left + r.width * 0.54, r.top, r.width * 0.46, r.height), of);
    else if (e.matches(".mbtn")) { x.fillStyle = "#dfe2ea"; x.fillRect(r.left, r.top, r.width, r.height); }
    else if (e.matches(".ring")) { x.strokeStyle = of.getPropertyValue("--lid") || "#aaa"; x.lineWidth = Math.max(3, 1.2 / ky); x.strokeRect(r.left, r.top, r.width, r.height); }
    else if (e instanceof SVGElement) { if (e.tagName === "svg") { x.fillStyle = of.getPropertyValue("--lid") || of.color; x.fillRect(r.left + r.width * 0.15, r.top + r.height * 0.1, r.width * 0.7, r.height * 0.4); x.fillStyle = "#dfe2ea"; x.fillRect(r.left + r.width * 0.15, r.top + r.height * 0.5, r.width * 0.7, r.height * 0.4); } }
    else if (!/, 0\)$|transparent/.test(of.backgroundColor)) { x.fillStyle = of.backgroundColor; x.fillRect(r.left, r.top, r.width, r.height); }
  }
  if (el.matches(".hero") && ball) x.drawImage(ball, box.left, box.top, box.width, box.height);
  return c;
}

// The hero's metal is a drawing of its own (Mark.tsx), which can only be copied right after it was made.
let ball: HTMLCanvasElement | null = null, wanted = false;
export const wantsBall = () => wanted;
export function giveBall(from: HTMLCanvasElement) {
  wanted = false;
  ball ??= Object.assign(document.createElement("canvas"), { width: WIDE, height: TALL });
  const x = ball.getContext("2d")!;
  x.clearRect(0, 0, WIDE, TALL);
  x.drawImage(from, 0, 0, WIDE, TALL);
  const hero = document.querySelector<HTMLElement>(".hero");
  if (hero) { dirty.add(hero); go(); }
}

function room(gl: WebGL2RenderingContext, w: number, h: number): Tex {
  const tex = gl.createTexture()!, to = gl.createFramebuffer()!;
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.SRGB8_ALPHA8, w, h); // (mixed as light, not as numbers: bright things draw the longer streaks)
  for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  gl.bindFramebuffer(gl.FRAMEBUFFER, to);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
  return { tex, w, h, to };
}
function shrinkInto(s: Gl, from: Tex, to: Tex, dx: number, dy: number, count: number) {
  const { gl, at } = s;
  gl.useProgram(s.shrink);
  gl.bindFramebuffer(gl.FRAMEBUFFER, to.to);
  gl.viewport(0, 0, to.w, to.h);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D, from.tex);
  gl.uniform1i(at.from, 0);
  gl.uniform2f(at.over, dx / from.w, dy / from.h);
  gl.uniform1i(at.count, count);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
}
function copies(s: Gl) {
  for (let i = 1; i < LEVELS; i++) shrinkInto(s, s.levels[i - 1], s.levels[i], 0, 1, 2);
  shrinkInto(s, s.levels[2], s.wide[0], 1, 0, 8);
  shrinkInto(s, s.wide[0], s.wide[1], 1, 0, 8);
}

/** Has the sketches drawn again when there's time: of `el`'s screen, or of all. */
export function sketchAgain(el?: Element | null) {
  if (!g) return;
  if (el) { const s = el.closest<HTMLElement>(SCREENS); if (s) dirty.add(s); } else { wanted = true; document.querySelectorAll<HTMLElement>(SCREENS).forEach((s) => dirty.add(s)); }
  go();
}
let busy = () => false;
/** Not while the page moves. */
export const sketchUnless = (moves: () => boolean) => { busy = moves; };
function go() { if (!idle) idle = later(some); }
async function some() {
  const s = g, el = dirty.values().next().value;
  // (a picture is decoded on the side first: drawing one that isn't would hold up the page)
  if (el && !busy()) await Promise.all([...el.querySelectorAll("img")].filter((i) => i.complete && i.naturalWidth).map((i) => i.decode().catch(() => { /* it's drawn as it is */ })));
  idle = 0;
  if (!s || s !== g || !el) return;
  if (busy()) { go(); return; }
  const { gl } = s, height = document.documentElement.scrollHeight, rows = Math.min(4096, Math.ceil((height / innerHeight) * TALL));
  if (stale || rows !== s.rows) {
    stale = false;
    for (const t of [...s.levels, ...s.wide]) { gl.deleteTexture(t.tex); gl.deleteFramebuffer(t.to); }
    s.rows = rows;
    s.levels = Array.from({ length: LEVELS }, (_, i) => room(gl, WIDE, Math.max(1, rows >> i)));
    s.wide = [room(gl, WIDE / 8, s.levels[2].h), room(gl, WIDE / 64, s.levels[2].h)];
    document.querySelectorAll<HTMLElement>(SCREENS).forEach((q) => dirty.add(q));
  }
  dirty.delete(el);
  // (a screen nobody has been to is drawn as it will be: it comes in for that, at once, and is put back before anything shows)
  const waits = !el.classList.contains("in");
  if (waits) el.classList.add("at-once", "in");
  const c = sketch(el);
  if (waits) { el.classList.remove("in"); void el.offsetHeight; el.classList.remove("at-once"); }
  const y = Math.round(((el.getBoundingClientRect().top + scrollY) / innerHeight) * TALL);
  gl.bindTexture(gl.TEXTURE_2D, s.levels[0].tex);
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  if (y >= 0 && y + c.height <= rows + 2) { const h = Math.min(c.height, rows - y); if (h === c.height) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, y, gl.RGBA, gl.UNSIGNED_BYTE, c); }
  if (dirty.size) go(); else copies(s);
}

/** Draws the streaks for the page at `top` (px), moving at `speed` (px/s), as far in as `deep` (0 to 1). False when it can't. */
export function streak(top: number, speed: number, deep: number): boolean {
  if (!g?.levels.length || !canvas) return false;
  const show = deep > 0.004;
  if (canvas.hidden === show) canvas.hidden = !show;
  if (!show) return true;
  const { gl, at, levels, wide, rows } = g, h = innerHeight, v = Math.abs(speed), px = TALL / h / rows; // a pixel, in heights of the sketches
  // the faster it goes, the more it takes in: at full speed three screens, or every bright one would flash by
  const fast = Math.max(0, Math.min(1, (v / h - 1.5) / 3.5)), even = fast * fast * (3 - 2 * fast);
  const long = Math.max((0.12 + 2.88 * even) * h, Math.min(3 * h, v * 0.13)), short = Math.max(0.05 * h, Math.min(h, (v / 60) * 1.25));
  const level = (len: number) => Math.max(0, Math.min(LEVELS - 1, Math.ceil(Math.log2((len * px * rows) / 14))));
  gl.useProgram(g.smear);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  gl.viewport(0, 0, canvas.width, canvas.height);
  [levels[level(long)], levels[level(short)], wide[1]].forEach((t, i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, t.tex); });
  gl.uniform1i(at.far, 0); gl.uniform1i(at.near, 1); gl.uniform1i(at.calm, 2);
  gl.uniform4f(at.where, top * px, h * px, long * px, short * px);
  gl.uniform1f(at.pull, Math.min(1, Math.max(0, v / h - 3) / 7));
  gl.uniform1f(at.even, even);
  gl.uniform1f(at.fade, Math.min(1, deep / 0.8));
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  return true;
}

let quiet = 0;
/** Keeps the sketches up to date: when the window changes, and where the page lands. */
export function keepSketches(): () => void {
  const size = () => { clearTimeout(quiet); stale = true; quiet = window.setTimeout(() => sketchAgain(), 500); };
  const land = () => { clearTimeout(quiet); quiet = window.setTimeout(() => sketchAgain(document.elementFromPoint(innerWidth / 2, innerHeight / 2)), 1300); };
  const loaded = (e: Event) => { if (e.target instanceof HTMLImageElement) sketchAgain(e.target); };
  addEventListener("resize", size);
  addEventListener("landed", land);
  document.addEventListener("load", loaded, true);
  return () => { clearTimeout(quiet); removeEventListener("resize", size); removeEventListener("landed", land); document.removeEventListener("load", loaded, true); };
}
