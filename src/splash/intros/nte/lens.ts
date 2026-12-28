// The camera of the opening's city (nte.ts): draws nte/world.ts with WebGL from any place along the street. A frame is the city
// on a picture of its own, then that picture on the window: out of focus, drawn out along the way everything moves as the flight
// gets fast, with the glow of its lights; over it the glass tower the viewer starts beside, which mirrors that same picture. The
// glass of the screen the app comes on is a hole in the city's picture, so whatever stands before it covers it, and it's blurred
// and smoothed with the rest; the app shows through. Owner: SHELL area.
import { rgbOf } from "../../tint";
import type { IntroTint } from "../../types";
import { dot, halfWide, OUT, RIGHT, SCREEN, seen, sub, TALL, UP, type P3, type Pose } from "./flight";
import type { Light, Rgb } from "./light";
import { FINE, FROM, ROUND, shades, TO, TOP, type Shades } from "./shade";
import { SKY, sky } from "./sky";
import { COUNT, SIZE, T, tiles } from "./tiles";
import { build, STRIDE } from "./world";

/** Where the tower's corner stands, from the viewer's first place: metres to the left, ahead, and how much it leans. */
const CORNER = { x: -116, z: 430, lean: .2, big: 3.3 } as const;
/** The tower beside a viewer who starts `from` there: a place on its glass, so many of its own units (`big` metres) from its corner and up. */
function onTower(from: Pose, across: number, up: number): P3 { const { x, z, lean, big } = CORNER, [a, b, c] = from.eye; return [a + x - Math.sin(lean) * up * big, b + Math.cos(lean) * up * big, c + z + across * big]; }
/** Where its corner runs in the window: how far from the left at the bottom, and how much farther at the top, as parts of the width. */
function cornerOf(from: Pose, now: Pose, wide: number): [foot: number, more: number] {
  const [[x0, y0], [x1, y1]] = [0, 20].map((s) => { const [r, u, a] = seen(now, wide, onTower(from, 0, s)); return [r / a / 2 + .5, u / a / 2 + .5] as const; }) as [readonly [number, number], readonly [number, number]], more = (x1 - x0) / (y1 - y0);
  return [x0 - more * y0, more];
}
/** The city has been in an opening on this PC. */
const CITY = "gm.nte.city", seenCity = () => { try { return localStorage.getItem(CITY) === "1"; } catch { return false; } };
/** How long a slow card may take to wake up, in ms, for each size of the picture. */
const WAKE = 220;
/** What the rings on its glass spread round, and from how near to how far. */
const RINGS = { across: -30, up: -7, from: 2, over: 17, color: [.16, .95, .72] as Rgb } as const;

/** By day the city is drawn this much darker, so that what is brighter than white has room in its picture until it is printed. */
const ROOM = .8;

/** One moment. */
export interface Shot {
  /** How the viewer looks at it, and how when the picture was opened: what moves in between is drawn out. */
  now: Pose; was: Pose;
  /** How far out of focus all of it is, as a part of the window's height. */
  soft: number;
  /** How bright, 0 is black. */
  open: number;
  /** The rings on the glass: how far they have spread, in turns. */
  ring: number;
  /** How much of the app the screen's own light covers. */
  veil: number;
}

/** How near a thing is goes along in the picture's alpha: the root of this many metres through its distance. */
const CLOSE = "6.";
const HEAD = "#version 300 es\nprecision highp float;\nprecision highp sampler2DArray;\n";
const CITY_V = `${HEAD}in vec3 p; in vec2 uv; in vec4 c; in vec4 layer; uniform mat4 m; out vec3 at; out vec4 k; out float up, lit; out vec2 on;
void main() { gl_Position = m * vec4(p, 1.); at = vec3(uv, layer.x); k = c; up = p.y; lit = layer.y / 255.; on = p.xz + (layer.zw - 128.) / 4.; }`;
const CITY_F = `${HEAD}in vec3 at; in vec4 k; in float up, lit; in vec2 on; uniform sampler2DArray tiles; uniform highp sampler2DShadow shade; uniform sampler2D round_; uniform vec3 street, airL, airR, sun, under, way; uniform vec4 haze; uniform vec2 reach, texel; uniform float glow, px, veil, corners, head, rush; out vec4 o;
void main() {
  // where to look on the map of shades (shade.ts), and how much of it a pixel covers
  vec2 q = vec2(asinh(on.x / ${FINE.toFixed(1)}) / reach.y * .5 + .5, (on.y - ${FROM.toFixed(1)}) / ${(TO - FROM).toFixed(1)}), wide = max(texel, fwidth(q) * .3);
  // the screen's glass: its light, or nothing at all
  if (at.z > ${(T.glass - .5).toFixed(1)}) { o = vec4(vec3(.96, .97, 1.) * head, sqrt(${CLOSE} * gl_FragCoord.w)) * veil; return; }
  vec4 t = texture(tiles, at);
  bool cut = at.z > ${(T.tree - .5).toFixed(1)};
  if (cut && t.a < .5) discard;
  // what shines is dimmer close by, so nothing flares up at the window's edge as it passes
  float by = mix(.68, 1., smoothstep(25., 160., 1. / gl_FragCoord.w));
  vec3 c = mix(t.rgb * (k.rgb * 1.25 + street * (k.a / (1. + max(up, 0.) * .13))), t.rgb * by * (at.z > ${(T.bright - .5).toFixed(1)} ? k.rgb * 1.25 : vec3(glow)), cut ? 0. : t.a);
  if (corners > 0.) {
    float in_ = step(max(abs(q.x - .5), q.y - .5), .5);
    if (lit > 0.) {
      vec4 y = vec4(up + .5); vec2 got = vec2(lit);
      // a tree is flat but looks round: the sun meets a ball, and its tufts reach out of the shade one by one
      if (lit > .9) { vec2 d = at.xy * 2. - 1.; got = vec2(1.1 * max(0., dot(vec3(-d.x, d.y, -sqrt(max(0., 1. - dot(d, d)))), way)), .5); y += t.g * 14. - 9. + vec4(-3.8, 1.2, 3.8, -1.2); }
      y /= ${TOP.toFixed(1)};
      // four places round it, so an edge is as soft as a pixel is large
      float free = textureLod(shade, vec3(q + wide * vec2(-.9, -.4), y.x), 0.) + textureLod(shade, vec3(q + wide * vec2(.4, -.9), y.y), 0.) + textureLod(shade, vec3(q + wide * vec2(.9, .4), y.z), 0.) + textureLod(shade, vec3(q + wide * vec2(-.4, .9), y.w), 0.);
      // what rushes past is between sun and shade, or it would flicker
      c *= (under + sun * got.x * mix(mix(1., free * .25, in_), .6, min(.5, rush * gl_FragCoord.w * 1.2))) / (under + sun * got.y);
    }
    // the more houses stand round it the less sky it sees
    float r = max(0., textureLod(round_, vec2(on.x / reach.x * .5 + .5, q.y), 0.).r * in_ * ${ROUND.toFixed(1)} - max(up, 0.));
    c *= 1. - corners * r / (r + 10.);
  }
  float far = max(0., 1. / gl_FragCoord.w - haze.x) * haze.y;
  float f = mix(haze.z * (1. - exp(-far * (1.35 + 1.1 / (1. + max(up, 0.) * .022)))), 1., smoothstep(1.3, 2.9, far));
  c *= 1. - haze.w * step(.01, k.a) / (1. + max(up, 0.) * .2);
  o = vec4(mix(c, mix(airL, airR, gl_FragCoord.x * px), f) * head, sqrt(${CLOSE} * gl_FragCoord.w));
}`;
// to both sides it goes on mirrored and over its top in that one colour: the viewer turns that far at the end of the street
const SKY_V = `${HEAD}in vec2 q; uniform mat4 m; out vec2 at; void main() { at = vec2(q.x * 3. - 1., q.y * 3.); gl_Position = m * vec4(${SKY.x.toFixed(1)} * (at.x * 2. - 1.), mix(${SKY.low.toFixed(1)}, ${SKY.high.toFixed(1)}, at.y), ${SKY.z.toFixed(1)}, 1.); }`;
const SKY_F = `${HEAD}in vec2 at; uniform sampler2D pic; uniform float head; out vec4 o;
// by day clouds are brighter than white
void main() { vec3 c = texture(pic, at).rgb; o = vec4(c * (head < 1. ? head + .2 * smoothstep(.75, 1., c.r) : 1.), sqrt(${CLOSE} * gl_FragCoord.w)); }`;
// a light is drawn out from where it was a frame ago to where it is, like on a photograph
const GLOW_V = `${HEAD}in vec2 q; in vec4 p; in vec3 c; uniform mat4 m, was; uniform vec2 win; out vec2 at; out float len; out vec3 k;
void main() {
  vec4 a = m * vec4(p.xyz, 1.), b = was * vec4(p.xyz, 1.);
  if (a.w < 3.) { gl_Position = vec4(2., 2., 2., 1.); return; }
  vec2 A = a.xy / a.w * win, B = b.xy / max(b.w, 3.) * win, d = A - B;
  float r = max(p.w / a.w * win.y / ${TALL.toFixed(2)}, 1.6), l = length(d), most = win.y * .5;
  if (l > most) { d *= most / l; l = most; B = A - d; }
  vec2 e = l > .01 ? d / l : vec2(0., 1.);
  len = l / r; at = vec2(q.x, q.y < 0. ? -1. : len + 1.);
  vec2 s = (q.y < 0. ? B : A) + e * q.y * r + vec2(-e.y, e.x) * q.x * r;
  k = c / (1. + len * .22) * smoothstep(6., 75., a.w); gl_Position = vec4(s / win, a.z / a.w - .0004, 1.);
}`;
const GLOW_F = `${HEAD}in vec2 at; in float len; in vec3 k; uniform float fade; out vec4 o;
void main() { vec2 d = vec2(at.x, at.y < 0. ? at.y : max(0., at.y - len)); float v = max(0., 1. - dot(d, d)); o = vec4(k * v * v * fade, 0.); }`;
const FULL_V = `${HEAD}in vec2 q; out vec2 at; void main() { at = q; gl_Position = vec4(q * 2. - 1., 0., 1.); }`;
// the grade: another theme's colours take the place of dark, coloured and bright
const GRADE = `uniform vec3 tint[3]; uniform float tinted; uniform vec4 look;
// what lies over white (the city is drawn darker by look.x to have room for it) runs softly into white, and darkness gets deeper; the
// window's corners are a little darker, as through a lens
vec3 print(vec3 c, vec2 s) {
  if (look.y <= 0.) return c;
  c = max(vec3(0.), mix(vec3(dot(c, vec3(.3, .59, .11))), c, look.z));
  vec3 x = min(c, 1.); c += look.y * x * (x - .5) * (1. - x);
  vec3 h = max(vec3(0.), min(c, 1.3) - .7); c = min(c, 1.3) - .8 * h * h;
  s = s * 2. - 1.; return c * (1. - look.w * smoothstep(.55, 1.9, dot(s, s)));
}
vec3 grade(vec3 c) {
  if (tinted < .5) return c;
  float l = dot(c, vec3(.3, .55, .15)), s = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
  return tinted < 1.5 ? mix(mix(tint[0], tint[2], smoothstep(.02, .6, l + s * .3) * .66), tint[1], smoothstep(.45, 1.1, l)) : mix(tint[1], mix(tint[0], tint[2], clamp(s * .8, 0., .5)), smoothstep(-.75, .8, l));
}`;
const FILM_F = `${HEAD}in vec2 at; uniform sampler2D pic; uniform vec2 size, view, half_; uniform mat3 back, pane; uniform vec3 moved; uniform float rush, soft, open, bloom, fine, dim; ${GRADE} out vec4 o;
const vec2 disc[8] = vec2[8](vec2(.35, .1), vec2(-.28, .55), vec2(-.62, -.24), vec2(.1, -.68), vec2(.8, .5), vec2(-.05, .98), vec2(-.95, .2), vec2(.62, -.76));
void main() {
  vec4 all; vec2 mid = at * 2. - 1.;
  float close = textureLod(pic, at, 3. + fine).a, by = close * close / ${CLOSE}, far = min(.34, rush * by), blur = soft * size.y;
  // from here to where this was as the picture was opened
  vec3 was = back * vec3(mid * view, 1.) + moved * by; vec2 d = (was.xy / (was.z * view) - mid) * .35;
  d *= min(1., (.17 * length(mid) + .02) / (length(d) + 1e-5));
  float step = length(d * size) / 8.;
  if (step < .06 && blur < .5) all = textureLod(pic, at, 0.);
  else {
    float lod = log2(max(1., max(step * .8, blur * .62))); all = vec4(0.);
    for (int i = 0; i < 8; i++) all += textureLod(pic, at + d * (float(i) + .5) / 8. + disc[i] * blur / size, lod);
    all *= .125;
  }
  // how much of the app's glass is open here: on it nothing is as far as the glass is
  vec3 q = pane * vec3(mid, 1.); vec2 e = abs(q.xy);
  float solid = q.z > 0. && e.x < half_.x * q.z && e.y < half_.y * q.z ? clamp(all.a / sqrt(${CLOSE} * q.z), 0., 1.) : 1.;
  vec3 c = all.rgb;
  vec3 g = textureLod(pic, at, 3.6 + fine).rgb * .5 + textureLod(pic, at, 5.4 + fine).rgb * .5;
  if (look.y > 0.) { c /= look.x; g = max(vec3(0.), g / look.x - .7); c += g * bloom; } else c += g * g * bloom;
  // what rushes past runs together into one even stream: no flashes at the edges
  c = mix(c, textureLod(pic, at, 7.6 + fine).rgb / look.x * solid, far * 1.9) / (1. + far * dim);
  c = solid > .004 ? grade(print(c / solid, at)) * solid : vec3(0.);
  // on paper it runs together into one light grey instead
  if (tinted > 1.5) c = mix(c, mix(tint[0], tint[1], .2) * solid, min(.85, far * 2.8));
  o = vec4(mix(tinted > .5 ? tint[0] * solid : vec3(0.), c, open), solid);
}`;
const TOWER_V = `${HEAD}in vec2 q; uniform mat4 m; uniform vec3 foot, up; uniform float big; out vec2 at;
void main() { at = vec2(mix(-330., 0., q.x), mix(-330., 260., q.y)); vec3 p = foot + (up * at.y + vec3(0., 0., at.x)) * big; gl_Position = m * vec4(p, 1.); }`;
const TOWER_F = `${HEAD}in vec2 at; uniform sampler2D pic; uniform vec2 size, edge; uniform vec3 glass, leaf; uniform float mirror, open, ring, soft; ${GRADE} out vec4 o;
float bar(float v, float w, float a) { float d = abs(fract(v + .5) - .5); return 1. - smoothstep(w - a, w + a, d); }
void main() {
  vec2 w = fwidth(at), s = gl_FragCoord.xy / size; float e = edge.x + edge.y * s.y;
  // the panes lie a little askew, each on its own
  vec2 cell = floor(at / vec2(13., 22.)); float turn = fract(sin(dot(cell, vec2(12.9, 78.2))) * 43758.5) - .5;
  vec2 r = vec2(e + (e - s.x) * 1.12 + .012 + turn * .014, s.y + turn * .02);
  vec3 c = textureLod(pic, r, 1. + soft).rgb / look.x * mirror + glass;
  c *= .82 + .3 * smoothstep(-150., 90., at.y);
  float bars = max(bar(at.x / 13., .03, w.x / 13. * (1. + soft)), bar(at.y / 22. + .5, .022, w.y / 22. * (1. + soft)));
  bars = max(bars, bar(at.y / 88. + .125, .017, w.y / 88. * (1. + soft)));
  float rim = smoothstep(-1.6 - w.x * (1. + soft), -1.6, at.x);
  // passing by, its bars run into the glass between them
  c = mix(c, glass * .5 + vec3(.008) + leaf * .05, max(bars, rim) * .92 / (1. + soft * .45));
  // the green ring that spreads on the glass, again and again
  float far = length(at - vec2(${RINGS.across.toFixed(1)}, ${RINGS.up.toFixed(1)}));
  for (int i = 0; i < 3; i++) { float t = fract(ring + float(i) / 3.), d = abs(far - ${RINGS.from.toFixed(1)} - t * ${RINGS.over.toFixed(1)}); c += vec3(${RINGS.color.join(", ")}) * (1. - t) * (1. - t) * (exp(-d * d * 3.2) * .85 + exp(-d * .55) * .16); }
  float in_ = smoothstep(0., -w.x * (1. + soft), at.x);
  o = vec4(mix(tinted > .5 ? tint[0] : vec3(0.), grade(print(c, s)), open) * in_, in_);
}`;

const NEAR = 2, FAR = 9000;
/** From the city to the window. */
function matrix({ eye, x, y, z }: Pose, wide: number): Float32Array {
  const sx = 1 / wide, sy = 1 / TALL, a = (FAR + NEAR) / (FAR - NEAR), b = -2 * FAR * NEAR / (FAR - NEAR);
  return new Float32Array([x[0] * sx, y[0] * sy, z[0] * a, z[0], x[1] * sx, y[1] * sy, z[1] * a, z[1], x[2] * sx, y[2] * sy, z[2] * a, z[2], -dot(x, eye) * sx, -dot(y, eye) * sy, -dot(z, eye) * a + b, -dot(z, eye)]);
}

type GL = WebGL2RenderingContext;
interface Program { p: WebGLProgram; u: (name: string) => WebGLUniformLocation | null }

/** The city as one canvas, for a window of W x H and `k` pixels to a CSS pixel. */
export class Lens {
  readonly canvas: HTMLCanvasElement;
  private readonly gl: GL;
  private readonly wide: number;
  private readonly from: Pose;
  private w = 0;
  private h = 0;
  private readonly prog: Record<"city" | "sky" | "glow" | "film" | "tower", Program>;
  private readonly vao: Record<"city" | "quad" | "glow", WebGLVertexArrayObject>;
  private readonly counts: { quads: number; ground: number; lights: number };
  private readonly many: WebGLFramebuffer;
  private readonly one: WebGLFramebuffer;
  private pic: WebGLTexture;
  private readonly edges: [WebGLRenderbuffer, WebGLRenderbuffer];
  private readonly skyPic: WebGLTexture;
  private readonly tilePic: WebGLTexture;
  /** What lies in shade, and how high the houses stand round a place (shade.ts); a black pixel each where no sun shines. */
  private readonly shadePics: readonly [WebGLTexture, WebGLTexture];
  private readonly shadeSize: readonly [number, number];
  private readonly reach: number;

  /** `from`: where the viewer starts. Null where the window's pictures can't be drawn by a graphics card. */
  static open(W: number, H: number, k: number, light: Light, tint: IntroTint | null, from: Pose): Lens | null {
    const canvas = document.createElement("canvas");
    // without a graphics card every frame would come late; a dev page draws it anyway, for the tools that film it
    const gl = canvas.getContext("webgl2", { alpha: true, antialias: false, depth: false, powerPreference: "low-power", failIfMajorPerformanceCaveat: !import.meta.env.DEV });
    if (!gl) return null;
    try {
      const lens = new Lens(gl, W, H, k, light, tint, from);
      // a slow card gets a smaller picture of the city, and none if that is too much for it as well. One that has shown the city before
      // keeps the small one: it was only busy
      if (!import.meta.env.DEV) for (let part = .7; lens.pace(from) > 7; part *= .7) { if (part < .3) { if (seenCity()) break; lens.close(); return null; } lens.room(part); }
      try { localStorage.setItem(CITY, "1"); } catch { /* no storage */ }
      return lens;
    } catch (e) { console.warn("opening screen", e); return null; }
  }

  private constructor(gl: GL, W: number, H: number, k: number, private readonly light: Light, private readonly tint: IntroTint | null, from: Pose) {
    this.gl = gl; this.canvas = gl.canvas as HTMLCanvasElement; this.from = from;
    const q = Math.min(k, Math.sqrt(4.2e6 / (W * H)));
    this.canvas.width = Math.round(W * q); this.canvas.height = Math.round(H * q);
    this.wide = TALL * W / H;

    // all of them are handed over first, so the driver can work on them side by side
    const make = (vs: string, fs: string) => {
      const p = gl.createProgram();
      for (const [kind, text] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) { const s = gl.createShader(kind)!; gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(p, s); }
      ["p", "uv", "c", "layer", "q"].forEach((name, i) => gl.bindAttribLocation(p, i, name));
      gl.linkProgram(p);
      const seen = new Map<string, WebGLUniformLocation | null>();
      return { p, u: (name: string) => { if (!seen.has(name)) seen.set(name, gl.getUniformLocation(p, name)); return seen.get(name)!; } };
    };
    this.prog = { city: make(CITY_V, CITY_F), sky: make(SKY_V, SKY_F), glow: make(GLOW_V, GLOW_F), film: make(FULL_V, FILM_F), tower: make(TOWER_V, TOWER_F) };

    const world = build(light, this.wide);
    this.counts = { quads: world.corners / 4, ground: world.ground / 4, lights: world.lights.length / 7 };
    const vao = (f: () => void) => { const v = gl.createVertexArray(); gl.bindVertexArray(v); f(); gl.bindVertexArray(null); return v; };
    const put = (what: number, data: ArrayBufferView | ArrayBuffer) => { gl.bindBuffer(what, gl.createBuffer()); gl.bufferData(what, data as ArrayBuffer, gl.STATIC_DRAW); };
    const attr = (at: number, n: number, type: number, norm: boolean, stride: number, off: number, each = 0) => { gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, n, type, norm, stride, off); gl.vertexAttribDivisor(at, each); };
    this.vao = {
      city: vao(() => {
        put(gl.ARRAY_BUFFER, world.mesh);
        attr(0, 3, gl.FLOAT, false, STRIDE, 0); attr(1, 2, gl.FLOAT, false, STRIDE, 12); attr(2, 4, gl.UNSIGNED_BYTE, true, STRIDE, 20); attr(3, 4, gl.UNSIGNED_BYTE, false, STRIDE, 24);
        const index = new Uint16Array(this.counts.quads * 6);
        for (let i = 0; i < this.counts.quads; i++) index.set([i * 4, i * 4 + 1, i * 4 + 2, i * 4, i * 4 + 2, i * 4 + 3], i * 6);
        put(gl.ELEMENT_ARRAY_BUFFER, index);
      }),
      quad: vao(() => { put(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1])); attr(4, 2, gl.FLOAT, false, 0, 0); }),
      glow: vao(() => { put(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1])); attr(4, 2, gl.FLOAT, false, 0, 0); put(gl.ARRAY_BUFFER, world.lights); attr(0, 4, gl.FLOAT, false, 28, 0, 1); attr(2, 3, gl.FLOAT, false, 28, 16, 1); }),
    };

    this.tilePic = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.tilePic);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 9, gl.RGBA8, SIZE, SIZE, COUNT);
    gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, 0, SIZE, SIZE, COUNT, gl.RGBA, gl.UNSIGNED_BYTE, tiles(light));
    gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    const sharp = gl.getExtension("EXT_texture_filter_anisotropic");
    if (sharp) gl.texParameterf(gl.TEXTURE_2D_ARRAY, sharp.TEXTURE_MAX_ANISOTROPY_EXT, 4);

    this.skyPic = this.above(sky(light));
    const { w, h, shade, rw, rh, round, reach }: Shades = light.sun ? shades(world.casters, light.sun.to, this.wide) : { w: 1, h: 1, shade: new Uint16Array(1), rw: 1, rh: 1, round: new Uint8Array(1), reach: 1 };
    const map = (f: () => void) => { const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1); f(); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4); this.flat(gl.LINEAR); return t; };
    this.reach = reach; this.shadeSize = [w, h]; this.shadePics = [
      // kept as depths, so the card compares by itself
      map(() => { gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT16, w, h, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_SHORT, shade); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.GEQUAL); }),
      map(() => { gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, rw, rh, 0, gl.RED, gl.UNSIGNED_BYTE, round); }),
    ];

    this.pic = gl.createTexture(); this.one = gl.createFramebuffer(); this.many = gl.createFramebuffer(); this.edges = [gl.createRenderbuffer(), gl.createRenderbuffer()];
    this.room(1);

    for (const { p } of Object.values(this.prog)) if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? gl.getAttachedShaders(p)?.map((s) => gl.getShaderInfoLog(s)).join() ?? "shader");
    gl.depthFunc(gl.LEQUAL);
  }

  /** A picture of the sky, for the card. */
  private above(pic: HTMLCanvasElement): WebGLTexture {
    const { gl } = this, t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, pic); gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    this.flat(gl.LINEAR);
    return t;
  }

  /** How the flat picture that is bound is read. */
  private flat(min: number) { const { gl } = this; gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, min); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.MIRRORED_REPEAT); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE); }

  /** Make the pictures a frame is drawn on, `part` of the window's size: the city is drawn with smooth edges on `many`, and from there
   *  onto `pic`, with smaller copies of itself for what is blurred. */
  private room(part: number) {
    const { gl, canvas } = this, r = part * Math.min(1, Math.sqrt(2.6e6 / (canvas.width * canvas.height)));
    this.w = Math.round(canvas.width * r); this.h = Math.round(canvas.height * r);
    gl.deleteTexture(this.pic); this.pic = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, this.pic);
    gl.texStorage2D(gl.TEXTURE_2D, 1 + Math.floor(Math.log2(Math.max(this.w, this.h))), gl.RGBA8, this.w, this.h);
    this.flat(gl.LINEAR_MIPMAP_LINEAR);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.one); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.pic, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.many);
    for (const [i, at, kind] of [[0, gl.COLOR_ATTACHMENT0, gl.RGBA8], [1, gl.DEPTH_ATTACHMENT, gl.DEPTH_COMPONENT24]] as const) { gl.bindRenderbuffer(gl.RENDERBUFFER, this.edges[i]); gl.renderbufferStorageMultisample(gl.RENDERBUFFER, 4, kind, this.w, this.h); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, at, gl.RENDERBUFFER, this.edges[i]); }
  }

  /** How long the card takes for a heavy frame, in ms: the best of three, as the app may be loading beside it. Reading a pixel waits
   *  until it's done. */
  private pace(now: Pose): number {
    const { gl } = this, px = new Uint8Array(4), was: Pose = { ...now, eye: [now.eye[0], now.eye[1], now.eye[2] - 29] }, once = () => { const t = performance.now(); this.draw({ now, was, soft: 0, open: 1, ring: 0, veil: 0 }); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px); return performance.now() - t; };
    once();
    // a card that idles runs at a fraction of its speed, and takes a few frames of work to wake up
    let best = Math.min(once(), once(), once());
    for (const until = performance.now() + WAKE; best > 7 && performance.now() < until;) best = Math.min(best, once());
    return best;
  }

  draw({ now, was, soft, open, ring, veil }: Shot) {
    const { gl, prog, light, tint, wide, w, h } = this, W = this.canvas.width, H = this.canvas.height, m = matrix(now, wide), { eye } = now, gone = sub(eye, was.eye), rush = Math.hypot(...gone) * .7;
    const f3 = (p: Program, name: string, [a, b, c]: Rgb) => gl.uniform3f(p.u(name), a, b, c);
    const sheet = (p: Program) => { gl.bindVertexArray(this.vao.quad); gl.useProgram(p.p); };
    const head = light.print ? ROOM : 1, strip = () => gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    if (open > 0) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.many); gl.viewport(0, 0, w, h);
      gl.disable(gl.BLEND); gl.enable(gl.DEPTH_TEST); gl.depthMask(true); gl.clear(gl.DEPTH_BUFFER_BIT);
      const { quads, ground, lights } = this.counts, some = (from: number, to: number) => gl.drawElements(gl.TRIANGLES, (to - from) * 6, gl.UNSIGNED_SHORT, from * 12);
      let p = prog.city;
      gl.useProgram(p.p); gl.uniformMatrix4fv(p.u("m"), false, m); f3(p, "street", light.street); f3(p, "airL", light.airL); f3(p, "airR", light.airR);
      gl.uniform4f(p.u("haze"), light.from, 1 / light.over, light.most, light.shade); gl.uniform1f(p.u("glow"), light.glow); gl.uniform1f(p.u("px"), 1 / w); gl.uniform1f(p.u("veil"), veil); gl.uniform1f(p.u("head"), head); gl.uniform1f(p.u("rush"), rush);
      f3(p, "sun", light.sun?.color ?? [0, 0, 0]); f3(p, "under", light.sun?.sky ?? [1, 1, 1]); f3(p, "way", light.sun?.to ?? [0, 1, 0]); gl.uniform1f(p.u("corners"), light.sun?.corners ?? 0); gl.uniform2f(p.u("reach"), this.reach, Math.asinh(this.reach / FINE)); gl.uniform2f(p.u("texel"), .7 / this.shadeSize[0], .7 / this.shadeSize[1]);
      this.shadePics.forEach((t, i) => { gl.activeTexture(gl.TEXTURE1 + i); gl.bindTexture(gl.TEXTURE_2D, t); gl.uniform1i(p.u(["shade", "round_"][i]!), i + 1); }); gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.tilePic); gl.bindVertexArray(this.vao.city);
      // the ground comes last: most of it lies behind the houses, and what is hidden costs nothing
      some(ground, quads); some(0, ground);
      p = prog.sky; sheet(p); gl.uniformMatrix4fv(p.u("m"), false, m); gl.uniform1f(p.u("head"), head); gl.bindTexture(gl.TEXTURE_2D, this.skyPic); strip();
      if (lights) {
        p = prog.glow; gl.useProgram(p.p); gl.uniformMatrix4fv(p.u("m"), false, m); gl.uniformMatrix4fv(p.u("was"), false, matrix(was, wide)); gl.uniform2f(p.u("win"), w / 2, h / 2); gl.uniform1f(p.u("fade"), 1);
        gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE); gl.depthMask(false);
        gl.bindVertexArray(this.vao.glow); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, lights);
      }
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, this.many); gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, this.one);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      gl.bindTexture(gl.TEXTURE_2D, this.pic); gl.generateMipmap(gl.TEXTURE_2D);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, W, H);
    gl.disable(gl.DEPTH_TEST); gl.disable(gl.BLEND);
    if (open <= 0) { const [r, g, b] = tint ? rgbOf(tint.bg) : [0, 0, 0]; gl.clearColor(r / 255, g / 255, b / 255, 1); gl.clear(gl.COLOR_BUFFER_BIT); return; }
    const graded = (p: Program) => {
      gl.uniform1f(p.u("tinted"), tint ? (tint.light ? 2 : 1) : 0);
      if (tint) gl.uniform3fv(p.u("tint"), [tint.bg, tint.ink, tint.mark].flatMap((c) => rgbOf(c).map((v) => v / 255)));
      gl.uniform1f(p.u("open"), open); gl.uniform4f(p.u("look"), head, ...(light.print ?? [0, 1, 0]));
    };
    let p = prog.film; sheet(p); gl.uniform2f(p.u("size"), w, h); gl.uniform1f(p.u("rush"), rush); gl.uniform1f(p.u("soft"), soft); gl.uniform1f(p.u("bloom"), light.bloom); gl.uniform1f(p.u("fine"), Math.log2(h / 880)); gl.uniform1f(p.u("dim"), tint?.light ? 0 : light.dim); graded(p);
    // how it moved since, and where the screen's glass lies: for a place in the window that and 1 through its distance
    const at = [now.x, now.y, now.z], long = 1 / dot(OUT, sub(SCREEN.mid, eye)), beside = sub(eye, SCREEN.mid);
    gl.uniform2f(p.u("view"), wide, TALL); gl.uniform2f(p.u("half_"), halfWide(wide) + .3, SCREEN.h / 2 + .3);
    gl.uniformMatrix3fv(p.u("back"), false, at.flatMap((v) => [dot(was.x, v), dot(was.y, v), dot(was.z, v)])); f3(p, "moved", [dot(was.x, gone), dot(was.y, gone), dot(was.z, gone)]);
    gl.uniformMatrix3fv(p.u("pane"), false, at.flatMap((v, i) => { const k = [wide, TALL, 1][i]!, n = dot(OUT, v) * long * k; return [dot(RIGHT, v) * k + dot(RIGHT, beside) * n, dot(UP, v) * k + dot(UP, beside) * n, n]; }));
    strip();

    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    const { lean, big } = CORNER, foot = onTower(this.from, 0, 0);
    if (foot[2] > eye[2] + NEAR) {
      p = prog.tower; sheet(p); gl.uniformMatrix4fv(p.u("m"), false, m); f3(p, "foot", foot); f3(p, "up", [-Math.sin(lean), Math.cos(lean), 0]); gl.uniform1f(p.u("big"), big); gl.uniform2f(p.u("size"), W, H);
      // where its corner runs in the window: the glass mirrors what lies beside it
      gl.uniform2f(p.u("edge"), ...cornerOf(this.from, now, wide)); f3(p, "glass", light.glass); f3(p, "leaf", light.airR); gl.uniform1f(p.u("mirror"), light.mirror); gl.uniform1f(p.u("ring"), ring); graded(p);
      gl.uniform1f(p.u("soft"), soft * h * .5 + rush * .05);
      strip();
    }
  }

  /** Give the graphics card back what it holds. */
  close() { this.gl.getExtension("WEBGL_lose_context")?.loseContext(); }
}
