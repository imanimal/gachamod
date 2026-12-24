import { compiled } from "./compiled";
import { expect, ready } from "./ready";

// The download buttons are drawn in the logo's liquid metal: the same bands, fixed to the page, bent by the surface.
// At rest a button is a thin outline of metal in the theme's colour, like the logo's lid. Point at it (or Tab to it)
// and metal wells up under the pointer and spreads until it fills the outline; move away and it drains back out
// where the pointer left. The label is blended so it turns dark exactly where the metal is under it.
//
// One WebGL canvas that never joins the page draws every button, and each button copies its picture into its own
// canvas, so any number of buttons share one GL context. A button only redraws while something on it moves: the
// metal filling or draining, rising under the pointer, a ripple from a press, or a resize. Otherwise nothing runs.

const frag = /* glsl */ `
precision highp float;
uniform vec2 uSize;    // the button, in CSS pixels
uniform float uDpr;
uniform vec2 uOrigin;  // the button's place on the page, so the bands line up with the page, not the button
uniform vec2 uPtr;     // the pointer, from the button's middle, y up
uniform float uLift;   // 0 to 1: the metal rising under the pointer
uniform vec3 uRip;     // where the last press was, and how long ago
uniform vec3 uFrame;   // the logo's centre on the page and its size (px per unit), so the bands line up with its metal
uniform vec4 uFill;    // the metal filling the button: where it wells up (from the middle, y up), how far it has spread,
                       // and how much its front wobbles while it moves
uniform float uTime;
uniform vec3 uTint;    // the theme's colour, which the outline wears

const float RING = 2.25; // the outline's width in pixels

float smin(float a, float b, float k) { float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }

float band(float x) {
  float v = 0.5 + 0.5 * cos(6.2831 * x);
  return smoothstep(0.12, 0.92, pow(v, 1.25));
}

float pill(vec2 p, vec2 b) {
  vec2 q = abs(p) - b + b.y;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - b.y;
}

// The button's metal: the outline, and the metal filling it, which melts into the outline where they meet.
float blob(vec2 p) {
  vec2 q = p - uFill.xy;
  return length(q) - uFill.z - uFill.w * sin(atan(q.y, q.x) * 5.0 + uTime * 9.0);
}
float shape(vec2 p, vec2 b) {
  float dp = pill(p, b);
  float ring = abs(dp + RING * 0.5) - RING * 0.5;
  if (uFill.z < 0.5) return ring;
  return smin(ring, max(blob(p), dp), 3.0);
}

// Height in pixels on top of the rounded edge: a swell under the pointer and a ring running out from a press.
float swell(vec2 p) {
  vec2 d = p - uPtr;
  float h = uLift * 7.0 * exp(-dot(d, d) / 520.0);
  float r = length(p - uRip.xy), front = uRip.z * 240.0;
  h += 2.2 * sin((r - front) * 0.2) * exp(-pow((r - front) / 18.0, 2.0)) * exp(-uRip.z * 2.8);
  return h;
}

void main() {
  vec2 b = 0.5 * uSize;
  vec2 p = gl_FragCoord.xy / uDpr - b;
  float d = shape(p, b);
  float aa = 0.75 / uDpr;
  float a = smoothstep(aa, -aa, d);
  if (a <= 0.0) { gl_FragColor = vec4(0.0); return; }

  // Where the metal has filled in, the edge rounds over like a drop of mercury on glass and the middle is nearly
  // flat. The outline on its own is a thin rounded tube.
  float filled = uFill.z < 0.5 ? 0.0 : smoothstep(2.0, -2.0, blob(p));
  vec2 e = vec2(0.5, 0.0);
  vec2 g = vec2(shape(p + e.xy, b) - shape(p - e.xy, b), shape(p + e.yx, b) - shape(p - e.yx, b));
  float depth = clamp(-d / mix(RING * 0.5, b.y * 0.8, filled), 0.0, 1.0);
  float bevel = 1.0 - smoothstep(0.0, 1.0, depth);
  vec2 s2 = vec2(swell(p + e.xy) - swell(p - e.xy), swell(p + e.yx) - swell(p - e.yx)) * filled;
  vec3 n = normalize(vec3(-g * bevel * 1.8 - s2 * 0.5, 1.0));

  // The logo's bands, in the logo's units from the logo's centre (y up), so the two metals meet without a seam.
  vec2 w = (uOrigin + b + vec2(p.x, -p.y) - uFrame.xy) / uFrame.z * vec2(1.0, -1.0);
  vec2 dir = vec2(cos(1.22), sin(1.22));
  float s = dot(w, dir) * 0.6 + n.x * 0.9 + n.y * 0.55;
  s += 0.06 * sin(w.y * 3.2) + 0.04 * sin(w.x * 5.0);
  float shift = 0.01 + 0.03 * bevel;
  vec3 crest = vec3(band(s * 2.1 + shift), band(s * 2.1), band(s * 2.1 - shift));
  // Full chrome contrast where the surface curves; the flat face stays bright silver so the dark label always reads.
  // The outline keeps its darks lighter, so it reads as one unbroken line on a dark page.
  float curve = clamp(bevel * 1.4 + (1.0 - n.z) * 6.0, 0.0, 1.0);
  curve *= curve;
  vec3 col = mix(vec3(mix(0.8, mix(0.42, 0.14, filled), curve)), vec3(1.0), crest);
  col *= 0.74 + 0.3 * n.z;
  col += pow(1.0 - n.z, 3.0) * 0.5;
  col *= vec3(0.93, 0.95, 1.0);
  // the outline wears the theme's colour; the metal that fills it is silver, like the logo's base
  float rim = smoothstep(-RING - 2.5, -RING + 0.5, pill(p, b));
  col *= mix(vec3(1.0), mix(vec3(1.0), uTint * 1.35, 0.62), rim);
  gl_FragColor = vec4(col * a, a);
}
`;

const vert = /* glsl */ `attribute vec2 pos; void main() { gl_Position = vec4(pos, 0.0, 1.0); }`;

interface Button {
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D;
  host: HTMLElement;
  w: number; h: number; dpr: number;
  origin: [number, number];
  ptr: [number, number]; ptrTo: [number, number];
  lift: number; liftTo: number;
  rip: [number, number]; ripAt: number;
  // how far the metal has spread from where it wells up, in pixels; and whether the pointer or focus is on it
  fill: number; fillV: number; hover: boolean; focus: boolean;
  dirty: boolean;
  seen: boolean; // on screen, or nearly
}

let gl: WebGL2RenderingContext | null | undefined;
let able = false; // its shader has compiled
let glCanvas: HTMLCanvasElement;
let loc: Record<string, WebGLUniformLocation | null> = {};
const buttons = new Set<Button>();
let frame = 0;
let last = 0;
// page pixels of the logo's centre, and pixels per logo unit (Mark.tsx keeps it current while the logo shows)
export const logo = { x: 0, y: 0, unit: 133 };
let tint: [number, number, number] = [0.56, 0.5, 1], tintTo = tint;
const calm = () => { try { return matchMedia("(prefers-reduced-motion: reduce)").matches; } catch { return false; } };

// The theme's colour for the outlines, which they blend over to (look.ts sets it whenever the look changes).
export function setMetalTint(hex: string) {
  const n = parseInt(hex.replace("#", ""), 16);
  if (Number.isNaN(n)) return;
  tintTo = [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
  if (buttons.size) wake();
}

// Mark.tsx calls this every frame; the buttons only redraw when the logo has really moved or changed size.
export function setMetalFrame(x: number, y: number, unit: number) {
  if (Math.abs(x - logo.x) < 0.5 && Math.abs(y - logo.y) < 0.5 && Math.abs(unit - logo.unit) < 0.05) return;
  logo.x = x; logo.y = y; logo.unit = unit;
  for (const b of buttons) b.dirty = true;
  if (buttons.size) wake();
}

function setup(): boolean {
  if (gl !== undefined) return gl !== null;
  glCanvas = document.createElement("canvas");
  gl = glCanvas.getContext("webgl2", { premultipliedAlpha: true, preserveDrawingBuffer: true, antialias: false });
  if (!gl) return false;
  expect("buttons");
  const made = gl;
  // while the graphics are gone the buttons have their plain outline
  glCanvas.addEventListener("webglcontextlost", (e) => { e.preventDefault(); able = false; for (const b of buttons) if (!b.host.dataset.metal) b.host.classList.remove("drawn"); });
  glCanvas.addEventListener("webglcontextrestored", () => { for (const b of buttons) b.dirty = true; prepare(made); });
  prepare(made);
  return true;
}

function prepare(made: WebGL2RenderingContext) {
  const shader = (type: number, src: string) => {
    const s = made.createShader(type)!;
    made.shaderSource(s, src);
    made.compileShader(s);
    return s;
  };
  const prog = made.createProgram()!;
  made.attachShader(prog, shader(made.VERTEX_SHADER, vert));
  made.attachShader(prog, shader(made.FRAGMENT_SHADER, frag));
  made.linkProgram(prog);
  void compiled(made).then(() => {
    if (!made.getProgramParameter(prog, made.LINK_STATUS)) { ready("buttons"); return; }
    made.useProgram(prog);
    made.bindBuffer(made.ARRAY_BUFFER, made.createBuffer());
    made.bufferData(made.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), made.STATIC_DRAW);
    const at = made.getAttribLocation(prog, "pos");
    made.enableVertexAttribArray(at);
    made.vertexAttribPointer(at, 2, made.FLOAT, false, 0, 0);
    for (const n of ["uSize", "uDpr", "uOrigin", "uPtr", "uLift", "uRip", "uFrame", "uFill", "uTime", "uTint"]) loc[n] = made.getUniformLocation(prog, n);
    able = true;
    // drawn once, the driver has built it for good
    made.viewport(0, 0, 1, 1);
    made.drawArrays(made.TRIANGLE_STRIP, 0, 4);
    void compiled(made).then(() => ready("buttons"));
    wake();
  });
}

function draw(b: Button, now: number) {
  const g = gl!;
  const W = Math.ceil(b.w * b.dpr), H = Math.ceil(b.h * b.dpr);
  if (W === 0 || H === 0) return;
  if (glCanvas.width < W || glCanvas.height < H) {
    glCanvas.width = Math.max(glCanvas.width, W);
    glCanvas.height = Math.max(glCanvas.height, H);
  }
  if (b.canvas.width !== W || b.canvas.height !== H) { b.canvas.width = W; b.canvas.height = H; }
  g.viewport(0, 0, W, H);
  g.clearColor(0, 0, 0, 0);
  g.clear(g.COLOR_BUFFER_BIT);
  g.uniform2f(loc.uSize, b.w, b.h);
  g.uniform1f(loc.uDpr, b.dpr);
  g.uniform2f(loc.uOrigin, b.origin[0], b.origin[1]);
  g.uniform2f(loc.uPtr, b.ptr[0], b.ptr[1]);
  g.uniform1f(loc.uLift, b.lift);
  g.uniform3f(loc.uRip, b.rip[0], b.rip[1], (now - b.ripAt) / 1000);
  g.uniform3f(loc.uFrame, logo.x, logo.y, logo.unit);
  g.uniform4f(loc.uFill, b.ptr[0], b.ptr[1], b.fill, Math.min(2.5, Math.abs(b.fillV) * 0.004));
  g.uniform1f(loc.uTime, now / 1000);
  g.uniform3f(loc.uTint, tint[0], tint[1], tint[2]);
  g.drawArrays(g.TRIANGLE_STRIP, 0, 4);
  b.ctx.clearRect(0, 0, W, H);
  // the drawing sits in the GL canvas's bottom left corner
  b.ctx.drawImage(glCanvas, 0, glCanvas.height - H, W, H, 0, 0, W, H);
  // from here the canvas draws it, so the CSS outline steps aside (styles.css)
  b.host.classList.add("drawn");
}

function tick(now: number) {
  frame = 0;
  const dt = Math.min(0.05, (now - (last || now)) / 1000);
  last = now;
  let moving = false;
  const still = calm();
  if (tint !== tintTo) {
    const k = still ? 1 : 1 - Math.exp(-dt / 0.25), near = tint.every((c, i) => Math.abs(c - tintTo[i]) < 0.004);
    tint = k === 1 || near ? tintTo : [0, 1, 2].map((i) => tint[i] + (tintTo[i] - tint[i]) * k) as typeof tint;
    for (const b of buttons) b.dirty = true;
    moving = tint !== tintTo;
  }
  for (const b of buttons) {
    // the hero's button, whose metal the hero draws (Mark.tsx), hides its own: skip it until it shows. Any other one's is
    // hidden only until its first drawing, so that isn't a reason to leave it out
    if (!b.seen || (b.host.dataset.metal && b.canvas.checkVisibility && !b.canvas.checkVisibility())) continue;
    const k = Math.min(1, dt * 9);
    const before = b.lift;
    b.lift += (b.liftTo - b.lift) * Math.min(1, dt * 7);
    const on = b.hover || b.focus;
    // the metal wells up right where the pointer is, then follows it while it spreads
    if (on && b.fill < 0.5) b.ptr = [...b.ptrTo];
    b.ptr[0] += (b.ptrTo[0] - b.ptr[0]) * k;
    b.ptr[1] += (b.ptrTo[1] - b.ptr[1]) * k;
    // It spreads until it covers the button from wherever it started, a little past so the far corner fills too. A
    // spring, so it slows as it reaches the far edge; draining runs the same way back to where the pointer left.
    const to = on ? Math.hypot(b.w / 2 + Math.abs(b.ptr[0]), b.h / 2 + Math.abs(b.ptr[1])) + 4 : 0;
    const fillBefore = b.fill;
    if (still) { b.fill = to; b.fillV = 0; }
    else for (let n = 0, h = dt / 2; n < 2; n++) {
      b.fillV += (-190 * (b.fill - to) - 22 * b.fillV) * h;
      b.fill += b.fillV * h;
    }
    if (b.fill < 0) { b.fill = 0; b.fillV = 0; }
    const filling = Math.abs(b.fill - fillBefore) > 0.05 || Math.abs(b.fill - to) > 0.3;
    const settling = Math.abs(b.lift - before) > 1e-4 || (b.lift > 0.01 && Math.hypot(b.ptrTo[0] - b.ptr[0], b.ptrTo[1] - b.ptr[1]) > 0.2);
    const rippling = now - b.ripAt < 1600;
    if (b.dirty || settling || rippling || filling) { draw(b, now); b.dirty = false; moving ||= settling || rippling || filling; }
  }
  if (moving) wake(); else last = 0;
}

function wake() { if (!frame && able) frame = requestAnimationFrame(tick); }

// Firefox draws 2D canvases on the graphics chip, and starting that up stops everything drawn there, the ball too, for a tenth
// of a second, again after every longer rest. A button only copies a small picture into its canvas, so there it does without.
const PLAIN_2D = CSS.supports("-moz-appearance", "none");

// Draws `canvas` as liquid metal filling `host`. Returns a function that stops it, or null when the browser can't
// draw WebGL (the button keeps its plain silver from CSS).
export function metal(canvas: HTMLCanvasElement, host: HTMLElement): (() => void) | null {
  if (!setup()) return null;
  const ctx = canvas.getContext("2d", { willReadFrequently: PLAIN_2D });
  if (!ctx) return null;
  const b: Button = {
    canvas, ctx, host, w: 0, h: 0, dpr: 1, origin: [0, 0],
    ptr: [0, 0], ptrTo: [0, 0], lift: 0, liftTo: 0, rip: [0, 0], ripAt: -1e9, dirty: true,
    fill: 0, fillV: 0, hover: false, focus: false, seen: false,
  };
  const io = new IntersectionObserver(([e]) => { b.seen = e.isIntersecting; if (b.seen) wake(); }, { rootMargin: "10%" });
  io.observe(host);
  const measure = () => {
    const r = host.getBoundingClientRect();
    b.w = r.width; b.h = r.height; b.dpr = Math.min(2, devicePixelRatio || 1);
    b.origin = [r.left + scrollX, r.top + scrollY];
    b.dirty = true;
    wake();
  };
  const at = (e: PointerEvent): [number, number] => {
    const r = host.getBoundingClientRect();
    return [e.clientX - r.left - r.width / 2, -(e.clientY - r.top - r.height / 2)];
  };
  // With reduced motion the metal fills and drains at once, with no swell or ripple.
  const still = calm();
  const enter = (e: PointerEvent) => { b.hover = true; b.ptrTo = at(e); if (b.lift < 0.01) b.ptr = [...b.ptrTo]; if (!still) b.liftTo = 1; wake(); };
  const move = (e: PointerEvent) => { b.ptrTo = at(e); wake(); };
  const leave = () => { b.hover = false; b.liftTo = 0; wake(); };
  const down = (e: PointerEvent) => { if (still) return; b.rip = at(e); b.ripAt = performance.now(); wake(); };
  // Enter on the keyboard ripples from the middle
  const click = (e: MouseEvent) => { if (e.detail === 0 && !still) { b.rip = [0, 0]; b.ripAt = performance.now(); wake(); } };
  // Tab onto it and it fills from the middle
  const focus = () => { if (!host.matches(":focus-visible")) return; b.focus = true; if (!b.hover) b.ptrTo = [0, 0]; wake(); };
  const blur = () => { b.focus = false; wake(); };
  host.addEventListener("pointerenter", enter);
  host.addEventListener("pointermove", move);
  host.addEventListener("pointerleave", leave);
  host.addEventListener("pointerdown", down);
  host.addEventListener("click", click);
  host.addEventListener("focus", focus);
  host.addEventListener("blur", blur);
  const ro = new ResizeObserver(measure);
  ro.observe(host);
  buttons.add(b);
  measure();
  if (host.dataset.metal) host.classList.add("drawn"); // the hero's own metal draws this one
  return () => {
    host.classList.remove("drawn");
    ro.disconnect();
    io.disconnect();
    host.removeEventListener("pointerenter", enter);
    host.removeEventListener("pointermove", move);
    host.removeEventListener("pointerleave", leave);
    host.removeEventListener("pointerdown", down);
    host.removeEventListener("click", click);
    host.removeEventListener("focus", focus);
    host.removeEventListener("blur", blur);
    buttons.delete(b);
  };
}
