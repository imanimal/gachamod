import { BANDS } from "./bands";
import { compiled } from "./compiled";

// What dot.ts draws in front of the page: the drop under the pointer, and what it does to a button it runs into. The button is an
// ordinary picture in the page (button.webp, made from chrome() below by the bake-button tool; the dark ones are plain CSS). Only the
// difference the drop makes is drawn over it: darker or lighter where the metal rises, and nothing where it's as it always is.
// So a button has one look, and its words show through.

/** The download button at rest, as a function of the place on it. `q`: from its middle, in half heights, y up, its straight part pressed
 *  or stretched to STRAIGHT, so every width has the same picture. `t`: how deep in from the edge, in the same unit. `g`: which way is
 *  out. `slope`: what the metal does on top. */
export const CHROME = /* glsl */ `
const float STRAIGHT = 3.525;
vec3 chrome(vec2 q, float t, vec2 g, vec2 slope) {
  float bevel = 1.0 - smoothstep(0.0, 1.0, clamp(t / 0.42, 0.0, 1.0));
  vec3 n = normalize(vec3(-g * bevel * 1.8 - slope * 0.5, 1.0));
  float s = bandS(q * vec2(0.30, 0.354) + 0.6, n) * 2.1, shift = 0.01 + 0.03 * bevel;
  vec3 c = vec3(crest(s + shift), crest(s), crest(s - shift));
  float curve = clamp(bevel * 1.4 + (1.0 - n.z) * 6.0, 0.0, 1.0);
  curve *= curve;
  vec3 col = mix(vec3(mix(0.82, 0.14, curve)), vec3(1.0), c);
  col *= 0.74 + 0.3 * n.z;
  col += pow(max(1.0 - n.z, 0.0), 3.0) * 0.5;
  return clamp(col * vec3(0.93, 0.95, 1.0), 0.0, 1.0);
}`;

// All in CSS pixels from the window's top left corner, y down.
const frag = /* glsl */ `#version 300 es
precision highp float;
out vec4 paint;
uniform float uTall;   // the canvas's height, in its own pixels
uniform float uDpr;
uniform vec3 uLogo;    // the logo's centre and its size (px per unit): the drop's bands are the logo's (bands.ts)
uniform float uZ;      // the page's scale, 1 in a window of 1440x800
uniform vec4 uHead;    // the drop: centre, half width, half height
uniform vec4 uHeadR;   // its corner radius, the smear back along its path, and how far in its edge is round
uniform int uKind;     // what it runs into: 0 nothing, 1 a download button, 2 a dark button, 3 a game's icon
uniform vec4 uBox;     // that: centre, half width, half height
uniform float uRound;  // its corner radius
uniform float uGrow;   // how much bigger the metal that came in makes it
uniform vec4 uBulge;   // where the metal stands highest in it, how high, and how far that pushes the edge out
uniform float uWide;   // how wide that is
uniform vec4 uNeck;    // the strand between the two: its foot on the edge, and its tip
uniform vec3 uThin;    // how thick it is there, how much of that is left in its middle, and 0 to 1: from a strand to what's left when it snaps
uniform vec4 uRip[2];  // rings that run out from a press: where, seconds ago, how strong
uniform vec3 uTop;     // a dark button's colours
uniform vec3 uLow;
uniform vec3 uRim;     // the line on the edge
uniform float uLine;   // how thick that is
uniform int uLooks;    // 5. A uniform, so the compiler keeps the loop instead of writing it out five times
${BANDS}
${CHROME}

float box(vec2 p, vec4 b, float r) {
  r = min(r, min(b.z, b.w));
  vec2 d = abs(p - b.xy) - b.zw + r;
  return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - r;
}
float headD(vec2 p) {
  if (uHead.z < 0.3) return 999.0;
  vec2 q = p - uHead.xy, tl = uHeadR.yz;
  // (a caret doesn't smear, it bends: its ends come after its middle. And a line only stretches along itself)
  float tall = smoothstep(1.4, 3.0, uHead.w / uHead.z), y = q.y / uHead.w;
  q.x -= tl.x * tall * min(y * y, 1.2);
  tl *= vec2(1.0 - tall, (1.0 - tall) * (1.0 - smoothstep(1.4, 3.0, uHead.z / max(uHead.w, 0.01))));
  float tt = dot(tl, tl);
  if (tt > 0.01) q -= tl * clamp(dot(q, tl) / tt, 0.0, 1.0);
  return box(q, vec4(0.0, 0.0, uHead.zw), uHeadR.x);
}
float restD(vec2 p) { return uKind == 0 ? 999.0 : box(p, uBox, uRound); }
float hill(vec2 p) { vec2 q = p - uBulge.xy; return exp(-dot(q, q) / (2.0 * uWide * uWide)); }
float bodyD(vec2 p) { return uKind == 0 ? 999.0 : restD(p) - uGrow - uBulge.w * hill(p); }
// (x: the distance, y: how far along it)
vec2 neckD(vec2 p) {
  if (uThin.x < 0.3) return vec2(999.0, 0.0);
  vec2 a = p - uNeck.xy, b = uNeck.zw - uNeck.xy;
  float t = clamp(dot(a, b) / max(dot(b, b), 0.01), 0.0, 1.0), u = 2.0 * t - 1.0;
  float thick = mix(uThin.x, min(uThin.x, uHead.z * 0.85), t) * mix(mix(uThin.y, 1.0, u * u), (1.0 - t) * (1.0 - t), uThin.z);
  return vec2(length(a - b * t) - thick, t);
}
// What the metal does on a button, as a height in pixels: it rises under the pointer, and rings run out from a press.
float height(vec2 p) {
  float h = uBulge.z * hill(p);
  for (int i = 0; i < 2; i++) if (uRip[i].w > 0.0) {
    float r = length(p - uRip[i].xy) / uZ, front = uRip[i].z * 240.0, off = (r - front) / 20.0;
    h += uRip[i].w * 5.0 * uZ * sin((r - front) * 0.2) * exp(-off * off - uRip[i].z * 2.4 - r * r / 9000.0);
  }
  return h;
}
vec3 light(vec3 col, vec3 n) { return col * (1.0 + 1.1 * (n.y * 0.75 - n.x * 0.4)) + pow(max(dot(n, normalize(vec3(-0.34, 0.5, 0.8))), 0.0), 26.0) * step(0.0005, 1.0 - n.z) * 0.34 * smoothstep(0.0, 0.25, 1.0 - n.z); }
// The button's surface where its edge is d away. g: which way is out (y up).
vec3 surface(vec2 p, float d, vec2 g, vec2 slope) {
  vec2 q = (p - uBox.xy) * vec2(1.0, -1.0);
  vec3 col;
  if (uKind == 1) {
    float r = uBox.w, a = max(uBox.z - r, 0.01);
    q = vec2(abs(q.x) < a ? q.x / a * STRAIGHT : sign(q.x) * (STRAIGHT + (abs(q.x) - a) / r), q.y / r);
    col = chrome(q, -d / r, g, slope);
  } else col = light(mix(uLow, uTop, clamp(q.y / uBox.w * 0.5 + 0.5, 0.0, 1.0)), normalize(vec3(-slope * 0.5, 1.0)));
  float e = 0.5 / uDpr;
  return mix(col, uRim, smoothstep(-uLine - e, -uLine + e, d));
}

void main() {
  float e = 1.0 / uDpr, d, dB, dH, d0;
  vec2 gB = vec2(0.0);
  vec2 p = vec2(gl_FragCoord.x, uTall - gl_FragCoord.y) / uDpr, g = vec2(0.0), g0 = vec2(0.0), k2;
  for (int k = 0; k < uLooks; k++) {
    float side = k == 0 ? 0.0 : (k & 1) == 1 ? 1.0 : -1.0;
    vec2 axis = k < 3 ? vec2(1.0, 0.0) : vec2(0.0, 1.0), q = p + axis * (e * side), n = neckD(q);
    float r = restD(q), b = bodyD(q), h = headD(q), all = smin(smin(b, n.x, 9.0 * uZ), h, 0.001 + 10.0 * uZ * smoothstep(0.0, 4.0 * uZ, uHead.z));
    if (k == 0) {
      d = all; dB = b; dH = h; d0 = r; k2 = n;
      if (d > e) { paint = vec4(0.0); return; }
    } else { g += axis * (all * side); gB += axis * (b * side); g0 += axis * (r * side); }
  }
  vec2 up = vec2(0.5, -0.5) / e;
  g *= up; gB *= up; g0 *= up;
  float cover = smoothstep(e, -e, d), had = uKind == 0 ? 0.0 : smoothstep(e, -e, d0);

  // How much of it is the drop's: each part pulls by how close it is, so one colour runs into the other along the strand.
  float w1 = exp(-max(dB, -4.0 * uZ) / (5.0 * uZ)), w2 = exp(-max(dH, -4.0 * uZ) / (5.0 * uZ)), w3 = exp(-max(k2.x, -4.0 * uZ) / (5.0 * uZ));
  float drop = uKind == 0 || uKind == 3 ? 1.0 : (w2 + w3 * k2.y) / max(w1 + w2 + w3, 1e-6) * smoothstep(-14.0 * uZ, -1.0, d0);

  vec3 was = vec3(0.0), col = vec3(0.0);
  if (drop > 0.0) {
    float bevel = 1.0 - smoothstep(0.0, 1.0, clamp(-d / uHeadR.w, 0.0, 1.0));
    // (the thinner it is, the calmer: a caret or a strand has no room for that many bands)
    float bent = uKind == 3 || uHead.z < 0.3 ? 1.8 : mix(0.5, 1.8, smoothstep(1.5, 8.0, min(uHead.z, uHead.w)));
    col = face(vec2(p.x - uLogo.x, uLogo.y - p.y) / uLogo.z, normalize(vec3(-g * bevel * bent, 1.0)), bevel, 0.14) * drop;
  }
  if (drop < 1.0 || (had > 0.0 && uKind != 3)) {
    vec2 ex = vec2(0.5, 0.0);
    vec2 slope = vec2(height(p + ex.xy) - height(p - ex.xy), height(p - ex.yx) - height(p + ex.yx));
    was = surface(p, d0, g0, vec2(0.0));
    // (inside the button what runs into it no longer has an edge)
    float deep = smoothstep(1.0, -5.0 * uZ, d0);
    col += surface(p, mix(d, dB, deep), mix(g, gB, deep), slope) * (1.0 - drop);
  }
  // Over the button only what's different, as little of it as makes up the difference: colour * (1 - a) + c. In the middle of a
  // download button, where its words are, only darker, so they stay dark.
  float a = 0.0;
  vec3 c = vec3(0.0);
  if (had > 0.0 && uKind != 3) {
    vec3 to = clamp(col, 0.0, 1.0);
    if (uKind == 1) to = mix(to, min(to, was), smoothstep(0.52, 0.64, -d0 / uBox.w));
    vec3 off = to - was;
    off = sign(off) * max(abs(off) - 0.003, 0.0);
    vec3 need = mix(-off / max(was, 0.004), off / max(1.0 - was, 0.004), step(0.0, off));
    a = clamp(max(need.r, max(need.g, need.b)), 0.0, 1.0);
    c = clamp(off + was * a, 0.0, a);
    // where the edge has moved out, all of the old one is covered
    float rim = uKind == 1 ? 0.5 * uBox.w : uLine + 1.0, moved = smoothstep(-rim - 3.0, -rim, d0) * smoothstep(0.1, 0.7, d0 - dB);
    a = mix(a, 1.0, moved); c = mix(c, to, moved);
  }
  float out1 = clamp((cover - had) / max(1.0 - had, 0.001), 0.0, 1.0);
  paint = vec4(out1 * clamp(col, 0.0, 1.0) + (1.0 - out1) * had * c, out1 + (1.0 - out1) * had * a);
}
`;

// The metal a drop leaves on the window's edge when it lands at the bottom (dot.ts): a thin film that runs out from there along the edge
// and up both sides, with a low wave at its front.
const edge = /* glsl */ `#version 300 es
precision highp float;
out vec4 paint;
uniform float uTall;
uniform float uDpr;
uniform vec3 uLogo;
uniform float uZ;
uniform vec2 uSize;    // the window
uniform vec4 uWave[2]; // two landings at most: where, how far it has run, how high its front is, how thick the film behind that
uniform vec4 uFall;    // the drop on its way in, as in Mark.tsx: where, how thick, how far its tail reaches up
uniform vec3 uRim;     // the look's colour
uniform int uLooks;
${BANDS}
// how high it stands s pixels along the edge from where the drop landed (less than 0: it's dry there)
float high(float s, vec4 w, float slim) {
  float back = w.y - s, wide = back < 0.0 ? 34.0 : 95.0;
  float film = mix(-7.0, w.w * slim * (1.0 + 0.16 * sin(s * 0.021 + 1.0) + 0.1 * sin(s * 0.047)), smoothstep(-30.0, 40.0, back / uZ));
  return film + w.z * slim * exp(-s / uSize.x * 1.15 - back * back / (wide * wide * uZ * uZ));
}
float around(vec2 p) {
  float d = 999.0;
  for (int i = 0; i < 2; i++) if (uWave[i].y > 0.0) {
    vec4 w = uWave[i];
    float up = uSize.y - p.y, l = w.x + up, r = uSize.x - w.x + up;
    float bottom = up - high(abs(p.x - w.x), w, 1.0), side = min(p.x - high(l, w, 0.7), uSize.x - p.x - high(r, w, 0.7));
    float top = p.y - high(min(w.x + uSize.y + p.x, 2.0 * uSize.x - w.x + uSize.y - p.x), w, 0.45);
    d = min(d, smin(smin(bottom, side, 14.0 * uZ), top, 8.0 * uZ));
  }
  return d;
}
float fallR(float h) { return uFall.z * (0.09 + 0.91 * pow(1.0 - h, 1.75)); }
float fallD(vec2 p) {
  if (uFall.z < 0.3) return 999.0;
  float h = clamp((uFall.y - p.y) / max(uFall.w, 0.1), 0.0, 1.0);
  return length(p - uFall.xy + vec2(0.0, h * uFall.w)) - fallR(h);
}
void main() {
  float e = 1.0 / uDpr, d, a, f;
  vec2 p = vec2(gl_FragCoord.x, uTall - gl_FragCoord.y) / uDpr, g = vec2(0.0);
  for (int k = 0; k < uLooks; k++) {
    float side = k == 0 ? 0.0 : (k & 1) == 1 ? 1.0 : -1.0;
    vec2 axis = k < 3 ? vec2(1.0, 0.0) : vec2(0.0, 1.0), q = p + axis * (e * side);
    float x = around(q), y = fallD(q), all = smin(x, y, 24.0 * uZ);
    if (k == 0) { d = all; a = x; f = y; if (d > e) { paint = vec4(0.0); return; } } else g += axis * (all * side);
  }
  g *= vec2(0.5, -0.5) / e;
  vec3 tinted = mix(vec3(1.0), uRim * 1.35, 0.62);
  float bevel = 1.0 - smoothstep(0.0, 1.0, clamp(-d / (7.0 * uZ), 0.0, 1.0));
  vec3 n = normalize(vec3(-g * bevel * 1.8, 1.0));
  vec3 col = mix(face(vec2(p.x - uLogo.x, uLogo.y - p.y) / uLogo.z, n, bevel, 0.3) * tinted, drip(vec3(-n.xy, n.z), tinted, 1.0), 0.45);
  // the drop is round and smooth, as it was on its way down
  if (f < 90.0) {
    float h = clamp((uFall.y - p.y) / max(uFall.w, 0.1), 0.0, 1.0);
    vec2 across = vec2(p.x - uFall.x, uFall.y - h * uFall.w - p.y) / fallR(h);
    col = mix(col, drip(vec3(across, sqrt(max(0.0, 1.0 - dot(across, across)))), tinted, 1.0 - h), smoothstep(6.0, -2.0, f) * smoothstep(-4.0, 4.0, a));
  }
  float over = smoothstep(e, -e, d);
  paint = vec4(clamp(col, 0.0, 1.0) * over, over);
}
`;

const NAMES = ["uTall", "uDpr", "uLogo", "uZ", "uHead", "uHeadR", "uKind", "uBox", "uRound", "uGrow", "uBulge", "uWide", "uNeck", "uThin", "uRip", "uTop", "uLow", "uRim", "uLine", "uLooks", "uSize", "uWave", "uFall"] as const;
export type Shape = Partial<Record<(typeof NAMES)[number], number | number[]>>;

/** Draws into `canvas`, which covers the window. `go` runs once it can, or knows that it can't; null when the browser has no WebGL. */
export function liquid(canvas: HTMLCanvasElement, go: (can: boolean) => void) {
  const gl = canvas.getContext("webgl2", { premultipliedAlpha: true, antialias: false, depth: false, stencil: false });
  if (!gl) return null;
  // (the drop with the buttons, and the window's edge)
  let parts: { prog: WebGLProgram; at: Record<string, WebGLUniformLocation | null> }[] = [], able = false;
  const prepare = () => {
    const progs = [frag, edge].map((f) => {
      const prog = gl.createProgram()!;
      for (const [type, src] of [[gl.VERTEX_SHADER, "#version 300 es\nlayout(location = 0) in vec2 pos; void main() { gl_Position = vec4(pos, 0.0, 1.0); }"], [gl.FRAGMENT_SHADER, f]] as const) {
        const s = gl.createShader(type)!;
        gl.shaderSource(s, src); gl.compileShader(s); gl.attachShader(prog, s);
      }
      gl.linkProgram(prog);
      return prog;
    });
    void compiled(gl).then(() => {
      const bad = progs.find((q) => !gl.getProgramParameter(q, gl.LINK_STATUS));
      if (bad) { console.error(gl.getProgramInfoLog(bad)); go(false); return; }
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.enable(gl.SCISSOR_TEST);
      parts = progs.map((prog) => { gl.useProgram(prog); const at = Object.fromEntries(NAMES.map((n) => [n, gl.getUniformLocation(prog, n)])); gl.uniform1i(at.uLooks, 5); return { prog, at }; });
      able = true;
      go(true);
    });
  };
  canvas.addEventListener("webglcontextlost", (e) => { e.preventDefault(); able = false; });
  canvas.addEventListener("webglcontextrestored", prepare);
  prepare();
  return {
    able: () => able,
    /** A new picture: each shape with the part of the window it's in (left, top, right, bottom). One with a uWave is the window's edge. */
    draw(shapes: { part: number[]; is: Shape }[]) {
      const dpr = Math.min(2, devicePixelRatio || 1), w = Math.ceil(innerWidth * dpr), h = Math.ceil(innerHeight * dpr);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; canvas.style.width = `${w / dpr}px`; canvas.style.height = `${h / dpr}px`; }
      gl.viewport(0, 0, w, h);
      gl.scissor(0, 0, w, h);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      for (const { part: [l, t, r, b], is } of shapes) {
        const x = Math.max(0, Math.floor(l * dpr)), y = Math.max(0, Math.floor(h - b * dpr)), sw = Math.min(w, Math.ceil(r * dpr)) - x, sh = Math.min(h, Math.ceil(h - t * dpr)) - y;
        if (sw <= 0 || sh <= 0) continue;
        const { prog, at } = parts[is.uWave ? 1 : 0];
        gl.useProgram(prog);
        gl.uniform1f(at.uTall, h);
        gl.uniform1f(at.uDpr, dpr);
        gl.scissor(x, y, sw, sh);
        for (const [n, v] of Object.entries(is)) {
          if (n === "uKind") gl.uniform1i(at[n], v as number);
          else if (n === "uRip" || n === "uWave") gl.uniform4fv(at[n], v as number[]);
          else if (typeof v === "number") gl.uniform1f(at[n], v);
          else if (v.length === 2) gl.uniform2fv(at[n], v);
          else if (v.length === 3) gl.uniform3fv(at[n], v);
          else gl.uniform4fv(at[n], v);
        }
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }
    },
    end() { canvas.removeEventListener("webglcontextrestored", prepare); gl.getExtension("WEBGL_lose_context")?.loseContext(); },
  };
}
