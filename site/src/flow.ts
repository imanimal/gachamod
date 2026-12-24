import { BANDS } from "./bands";
import { compiled, watchLoss } from "./compiled";
import { logo } from "./metal";
import { fineness } from "./pace";
import { expect, ready } from "./ready";

// How a picked game gets to the pictures further down: liquid metal in its colour comes over the edge of the screen that's
// arriving, runs down over every picture that changes, takes the old game with it, and leaves the new one with a ring of itself
// round the frame. It's the metal of the logo (bands.ts), in the same light.
//
// One canvas draws it. It moves to the screen that needs it, and draws only while it runs.

const DRIPS = 5;
const VERT = /* glsl */ `#version 300 es
in vec2 at;
void main() { gl_Position = vec4(at, 0.0, 1.0); }`;
const FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform vec2 uSize;     // the canvas in CSS pixels; y goes down here, as on the page
uniform float uDpr;
uniform float uTop;     // where it begins on the canvas
uniform float uK;       // a pixel of the design (--u in styles.css)
uniform float uTime;
uniform float uSeed;
uniform vec3 uLogo;     // the logo's centre, and its size in the design: that's where the bands are
uniform vec3 uTint;
uniform vec4 uBox[2];   // the frames it runs over: middle and half size
uniform float uRound[2];
uniform int uBoxes;
uniform float uOpen;    // 1: it comes over the edge above. 0: it wells up inside the frame's own upper edge
uniform vec4 uRun;      // how far down its front and its end are, how long its tongues, how thick the edge it comes over
uniform vec4 uDrip[${DRIPS}]; // what falls off below: where, how thick, how long its tail
uniform int uLooks;     // 5. A uniform, so the compiler keeps the loop
out vec4 color;
const float TUBE = 3.4;
${BANDS}
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
float hash(float n) { return fract(sin(n * 127.1 + 11.7) * 43758.5453); }

// The front: a long low wave, and round heavy drips of different lengths hanging out of it, which it's melted into.
float wave(float x) { return uRun.x + uK * uRun.z * (13.0 * sin(x / (150.0 * uK) + uSeed * 9.0 + uTime) + 7.0 * sin(x / (71.0 * uK) - uTime * 1.6)); }
float frontD(vec2 p, float room) {
  float wide = 146.0 * uK, cell = floor(p.x / wide), d = 1e3;
  for (int i = -1; i <= 1; i++) {
    float c = cell + float(i), h = hash(c + uSeed * 31.0), x = (c + 0.5 + 0.56 * (hash(c * 3.7 + uSeed * 17.0) - 0.5)) * wide;
    // (short ones at the sides of a frame)
    float r = uK * mix(17.0, 30.0, hash(c * 1.9 + uSeed * 23.0)) * (0.6 + 0.4 * uRun.z), far = uK * uRun.z * mix(2.0, 104.0, h * h) * room, y = p.y - wave(x) + 0.8 * r;
    d = smin(d, length(vec2(p.x - x, y - clamp(y, -60.0 * uK, far))) - r, 52.0 * uK);
  }
  return smin(p.y - wave(p.x), d, 62.0 * uK);
}
float end(float x) { return uRun.y + uK * (15.0 * sin(x / (140.0 * uK) + uSeed * 7.0) + 8.0 * sin(x / (57.0 * uK) - uTime * 2.5)); }

float boxD(vec2 p, vec4 b, float r) { vec2 d = abs(p - b.xy) - b.zw + r; return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r; }
// as wide as the frame, from above the edge down to the frame's bottom, round at its lower corners
float columnD(vec2 p, vec4 b, float r) { vec2 d = vec2(abs(p.x - b.x) - b.z, p.y - b.y - b.w) + r; return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r; }
// a drop with a tail above it, as the one in the hero (Mark.tsx)
float dripD(vec2 p, vec4 q) {
  float h = clamp((q.y - p.y) / max(q.w, 0.01), 0.0, 1.0);
  return length(vec2(p.x - q.x, p.y - q.y + h * q.w)) - q.z * (0.09 + 0.91 * pow(1.0 - h, 1.75));
}

/** How far it is to the metal. big: to the part of it that's a sheet. small: to a drop. */
float metalD(vec2 p, out float big, out float small) {
  float d = 1e3, last = end(p.x) - p.y;
  big = small = 1e3;
  for (int i = 0; i < uBoxes; i++) {
    float f = frontD(p, smoothstep(20.0 * uK, 110.0 * uK, uBox[i].z - abs(p.x - uBox[i].x)));
    vec4 b = uBox[i] + vec4(0.0, 0.0, 1.0, 1.0);
    float s = smax(smax(f, last, 12.0 * uK), uOpen > 0.5 ? columnD(p, b, uRound[i]) : boxD(p, b, uRound[i]), 20.0 * uK);
    // where the front has been, the frame keeps a ring
    float ring = max(abs(boxD(p, uBox[i], uRound[i]) + TUBE * 0.5) - TUBE * 0.5, f);
    big = min(big, s);
    d = min(d, smin(s, ring, 9.0 * uK));
  }
  if (uRun.w > 0.01) d = smin(d, p.y - uRun.w, 30.0 * uK);
  for (int i = 0; i < ${DRIPS}; i++) if (uDrip[i].z > 0.1) small = min(small, dripD(p, uDrip[i]));
  return smin(d, small, 7.0 * uK);
}

void main() {
  vec2 p = vec2(gl_FragCoord.x, uSize.y * uDpr - gl_FragCoord.y) / uDpr - vec2(0.0, uTop), g = vec2(0.0);
  float d = 0.0, big = 0.0, small = 0.0;
  for (int i = 0; i < uLooks; i++) {
    float side = i == 0 ? 0.0 : (i & 1) == 1 ? 1.0 : -1.0, b, s;
    vec2 axis = i < 3 ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
    float e = metalD(p + axis * side, b, s);
    if (i > 0) { g += axis * (e * side * 0.5); continue; }
    d = e; big = b; small = s;
    if (d > 46.0 * uK) { color = vec4(0.0); return; }
  }
  float steep = max(length(g), 0.5);
  d /= steep; g /= steep;
  float a = smoothstep(0.75 / uDpr, -0.75 / uDpr, d);

  // under its front it casts a shadow on the picture
  float shade = 0.0;
  if (a < 1.0) {
    float inside = 1e3;
    for (int i = 0; i < uBoxes; i++) inside = min(inside, boxD(p, uBox[i], uRound[i]));
    shade = 0.5 * exp(-max(d, 0.0) / (13.0 * uK)) * step(inside, 0.0) * smoothstep(30.0 * uK, -10.0 * uK, big);
  }
  if (a <= 0.0) { color = vec4(0.0, 0.0, 0.0, shade); return; }

  float sheet = smoothstep(9.0 * uK, -3.0 * uK, big), drop = smoothstep(3.0 * uK, -1.0, small) * (1.0 - sheet);
  float thin = max(TUBE, min(uRun.w, 14.0 * uK) * step(p.y, uRun.w + 1.0)) * 0.5;
  // its drips and its sides are too small for the bands
  float sides = 1e3;
  for (int i = 0; i < uBoxes; i++) sides = min(sides, uBox[i].z - abs(p.x - uBox[i].x));
  float hangs = sheet * max(smoothstep(-26.0 * uK, 12.0 * uK, p.y - wave(p.x)), smoothstep(24.0 * uK, 6.0 * uK, sides));
  float bevel = 1.0 - smoothstep(0.0, 1.0, clamp(-d / mix(thin, 30.0 * uK, sheet), 0.0, 1.0));
  // long low waves run through the sheet and bend what it reflects
  float y = p.y - uRun.x, wy = y / (21.0 * uK) + 1.3 * sin(p.x / (95.0 * uK) + uSeed * 4.0), wx = p.x / (64.0 * uK) + y / (120.0 * uK) + uSeed * 6.0;
  vec2 waves = sheet * (1.0 - bevel) * (1.0 - hangs) * vec2(0.34 * cos(wx), 0.42 * cos(wy));
  vec2 up = vec2(1.0, -1.0); // the light's y goes up
  vec3 n = normalize(vec3((-g * bevel * 1.8 - waves) * up, 1.0));
  vec2 w = (p - uLogo.xy) / uLogo.z * up;
  vec3 tinted = mix(vec3(1.0), uTint * 1.35, 0.62);
  vec3 col = face(w, n, bevel, mix(0.42, 0.12, sheet)) * tinted;
  float smooth1 = max(drop, hangs);
  if (smooth1 > 0.0) col = mix(col, drip(normalize(vec3(g * up * bevel * 1.8, 1.0)), tinted, 1.0), smooth1);
  color = vec4(col * a, a + shade * (1.0 - a));
}`;

/** Everything here counts from `top`, where the metal begins on the canvas; `page` is that place on the page. */
export interface Picture { w: number; h: number; top: number; page: [number, number]; k: number; tint: number[]; boxes: [number, number, number, number, number][]; open: boolean; seed: number }
interface Drawn { front: number; end: number; reach: number; edge: number; drips: number[][] }

/** Where the metal is `t` seconds after it began to come over the edge. `bottom`: where the lowest frame ends. In pixels of
 *  the design. */
export function runs(t: number, bottom: number): Drawn & { line: number; over: boolean } {
  const front = -52 + 620 * t + 575 * t * t, thick = 152, end = front - thick;
  const ease = (a: number, b: number) => { const x = Math.max(0, Math.min(1, (t - a) / (b - a))); return x * x * (3 - 2 * x); };
  // when its front is at the bottom, a few drops gather there and fall
  const at = (y: number) => (-620 + Math.sqrt(620 ** 2 + 2300 * (y + 52))) / 1150, there = at(bottom);
  const drips = [[0.21, 0, 9], [0.55, 0.07, 11.5], [0.83, 0.03, 8]].map(([x, late, r]) => {
    const s = t - there - late;
    if (s < 0) return [0, 0, 0, 0];
    const HANG = 0.16, k = Math.min(1, s / HANG), f = Math.max(0, s - HANG);
    return [x, bottom + 3 + 13 * k * k + 1450 * f * f + 60 * f, r * (1 - (1 - k) ** 2), f ? Math.min(60, 12 + 300 * f) : 13 * k * k + 3];
  });
  return { front, end, reach: 0.3 + 0.7 * ease(0, 0.45), edge: (3.4 + 9 * ease(0, 0.1) * (1 - ease(0.2, 0.5))) * (1 - ease(0.45, 0.8)), drips, line: end + 78, over: t > there + 0.75 };
}

/** The drawing itself, on `gl`. */
async function makeFlow(gl: WebGL2RenderingContext) {
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.bindAttribLocation(program, 0, "at");
  gl.linkProgram(program);
  await compiled(gl);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? "");
  const u = Object.fromEntries(["uSize", "uDpr", "uTop", "uK", "uTime", "uSeed", "uLogo", "uTint", "uBox", "uRound", "uBoxes", "uOpen", "uRun", "uDrip", "uLooks"].map((n) => [n, gl.getUniformLocation(program, n)]));
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, 3, -1, -1, 3, -1]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.useProgram(program);
  gl.uniform1i(u.uLooks, 5);
  // drawn once, the driver has built it for good (metal.ts)
  gl.viewport(0, 0, 1, 1);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  await compiled(gl);
  return (p: Picture, t: number, r: Drawn) => {
    const { width, height } = gl.canvas, k = p.k;
    gl.viewport(0, 0, width, height);
    gl.uniform2f(u.uSize, p.w, p.h);
    gl.uniform1f(u.uDpr, width / p.w);
    gl.uniform1f(u.uTop, p.top);
    gl.uniform1f(u.uK, k);
    gl.uniform1f(u.uTime, t);
    gl.uniform1f(u.uSeed, p.seed);
    gl.uniform3f(u.uLogo, logo.x - p.page[0], logo.y - p.page[1], 133 * k);
    gl.uniform3fv(u.uTint, p.tint);
    const boxes = p.boxes.slice(0, 2);
    gl.uniform4fv(u.uBox, boxes.flatMap(([l, tp, w, h]) => [l + w / 2, tp + h / 2, w / 2, h / 2]));
    gl.uniform1fv(u.uRound, boxes.map((b) => b[4]));
    gl.uniform1i(u.uBoxes, boxes.length);
    gl.uniform1f(u.uOpen, p.open ? 1 : 0);
    gl.uniform4f(u.uRun, r.front * k, r.end * k, r.reach, r.edge * k);
    gl.uniform4fv(u.uDrip, Array.from({ length: DRIPS }, (_, i) => r.drips[i] ?? [0, 0, 0, 0]).flatMap(([x, y, thick, tail]) => [x, y * k, thick * k, tail * k]));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
}

type Flow = Awaited<ReturnType<typeof makeFlow>>;
/** `show`: how far down the new picture is out, in pixels from the frame's upper edge. */
interface Frame { el: HTMLElement; show: (y: number) => void; done: (all: boolean) => void; out: boolean }
interface Run { screen: HTMLElement; start: number; tint: number[]; seed: number; open: boolean; frames: Frame[] }
let canvas: HTMLCanvasElement | null = null, draw: Flow | null = null, run: Run | null = null, frame = 0;

/** Makes the drawing ready while the page loads, so nothing has to stop for it later. */
export function prepareFlow() {
  if (canvas) return;
  canvas = Object.assign(document.createElement("canvas"), { className: "flow", hidden: true });
  canvas.setAttribute("aria-hidden", "true");
  const gl = canvas.getContext("webgl2", { antialias: false, depth: false, powerPreference: "high-performance" });
  if (!gl) return;
  expect("flow");
  const make = () => makeFlow(gl).then((d) => { draw = d; }, () => { /* a crossfade does it then */ }).then(() => ready("flow"));
  watchLoss(canvas, () => {});
  canvas.addEventListener("webglcontextlost", () => { draw = null; finish(); });
  canvas.addEventListener("webglcontextrestored", () => void make());
  void make();
}

function fit(screen: HTMLElement) {
  const c = canvas!, sharp = Math.min(2, devicePixelRatio) * fineness(), w = Math.round(screen.clientWidth * sharp), h = Math.round(screen.clientHeight * sharp);
  if (c.parentElement !== screen) screen.append(c);
  if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
}
/** The next one will be on this screen: has the canvas there already, in its size. */
export function standBy(screen: HTMLElement) { if (draw && !run) fit(screen); }

const out = (f: Frame) => { if (!f.out) { f.out = true; f.show(1e6); f.done(true); } };
function finish() {
  cancelAnimationFrame(frame);
  run?.frames.forEach(out);
  run = null;
  if (canvas) canvas.hidden = true;
}

// Somebody who goes on before the page has landed only passes this screen: it keeps its picture until they really come.
addEventListener("passing", () => { run?.frames.forEach((f) => { if (!f.out) { f.out = true; f.show(0); f.done(false); } }); finish(); });

function tick(now: number) {
  const { screen, frames, open, ...r } = run!, sr = screen.getBoundingClientRect();
  const k = innerWidth >= 900 && innerHeight >= 540 ? Math.max(0.72, Math.min(innerWidth / 1440, innerHeight / 800, 2.4)) : 1; // --u in styles.css
  const t = Math.max(0, now - r.start) / 1000, rects = frames.map((f) => f.el.getBoundingClientRect()), top = open ? 0 : rects[0].top - sr.top, bottom = Math.max(...rects.map((b) => b.bottom - sr.top));
  const at = runs(t, (bottom - top) / k), first = rects[0];
  frames.forEach((f, i) => {
    const y = at.line * k + top - (rects[i].top - sr.top);
    if (y >= rects[i].height) out(f); else if (!f.out) f.show(Math.max(0, y));
  });
  draw!({
    w: sr.width, h: sr.height, top, page: [sr.left + scrollX, sr.top + scrollY + top], k, tint: r.tint, seed: r.seed, open,
    boxes: rects.map((b, i) => [b.left - sr.left, b.top - sr.top - top, b.width, b.height, parseFloat(getComputedStyle(frames[i].el).borderTopLeftRadius) || 0]),
  }, t, { ...at, edge: open ? at.edge : 0, drips: at.drips.map(([x, ...q]) => [first.left - sr.left + x * (rects.at(-1)!.right - first.left), ...q]) });
  if (at.over) finish(); else frame = requestAnimationFrame(tick);
}

/** Lets the metal, in the colour `lid`, run over `el`, a picture's frame, from the upper edge of its screen on. Frames of one
 *  screen that begin together are one run. Resolves to true when the new picture is all out, to false when it was called off;
 *  null when it can't be drawn. */
export function runOver(el: HTMLElement, lid: string, show: Frame["show"]): Promise<boolean> | null {
  if (!draw) return null;
  const screen = el.closest<HTMLElement>(".screen")!, now = performance.now();
  return new Promise((done) => {
    const f: Frame = { el, show, done, out: false };
    show(0);
    if (run && run.screen === screen && now - run.start < 60) { run.frames.push(f); return; }
    finish();
    fit(screen);
    const n = parseInt(lid.slice(1), 16);
    run = { screen, start: now, tint: [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255], seed: Math.random(), open: document.documentElement.classList.contains("steered"), frames: [f] };
    canvas!.hidden = false;
    tick(now);
  });
}
