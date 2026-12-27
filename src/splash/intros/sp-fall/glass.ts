// The picture of Silver Palace's opening as it falls into the sun, drawn on the graphics card from the painted sheets. The whole painting is
// drawn in like water into a drain, on spirals: the nearer to the sun, the faster and the longer its strokes. The sun comes nearer in log
// scale, with its rim and the wall of strokes round it. Where its black opens the canvas is clear and the app shows.
// Each layer is a net of rings round the sun that covers only where it shows, with one or two looks at a sheet for a pixel. Owner: SHELL area.
import { TAU } from "../../draw";
import { FAR, IN, OUT } from "./rim";
import { clamp01, smooth, type Sheet } from "./brush";

const f = (v: number) => v.toFixed(6), V300 = "#version 300 es\nprecision highp float;\n";
/** How often a smear is made twice as wide, and the rows of the sheet it starts with. */
const LEVELS = 10, ROWS = 1024, ROUND = 2048;

// The painting rolled out round the sun: across is the way round it, down is the way out in log scale, slanted by `wind` so what is drawn in
// along a spiral runs straight up. Under it lies the same again and again, each smeared wider along the spirals by the square root of two, and
// after every second one half as high.
const FLAT = `${V300}in vec2 at; void main() { gl_Position = vec4(at, 0., 1.); }`;
const ROLL = `${V300}
uniform vec2 mid, roll;
uniform vec4 box;
uniform float wind;
uniform sampler2D from;
out vec4 color;
void main() {
  float far = exp(roll.x + gl_FragCoord.y / ${f(ROWS)} * roll.y), a = gl_FragCoord.x / ${f(ROUND)} * ${f(TAU)} + wind * log(far);
  color = textureLod(from, (mid + far * vec2(cos(a), sin(a)) + box.xy) / box.zw, max(0., .4 + log2(far * max(${f(TAU / ROUND)}, roll.y / ${f(ROWS)}))));
}`;
const SMEAR = `${V300}
/** The rows it is made from: the first one's top, how many, how many of them make a new one, how far apart the two looks are. */
uniform vec4 rows;
uniform sampler2D from;
out vec4 color;
void main() {
  float row = rows.z * gl_FragCoord.y, x = gl_FragCoord.x / ${f(ROUND)};
  vec2 y = (rows.x + clamp(row + vec2(-rows.w, rows.w), .5, rows.y - .5)) / ${f(4 * ROWS)};
  color = .5 * (textureLod(from, vec2(x, y.x), 0.) + textureLod(from, vec2(x, y.y), 0.));
}`;

/** A net of rings round the sun between two radii. */
const NET = `${V300}
in vec2 at;
uniform vec2 size, mid, ends;
/** The sun's black in pixels, at rest and now. */
uniform float a0, a;
/** How much of the picture is drawn in, in square pixels, and how near it is: now, and when the shutter opened. How far it turns on its way. */
uniform vec2 drawn, zoom;
uniform float wind;
float r, th, x, lx;
vec2 p;
void place() {
  r = ends.x > 0. ? ends.x * pow(ends.y / ends.x, at.x) : ends.y * at.x; th = at.y * ${f(TAU)}; x = r / a; lx = log(max(x, 1e-4)); p = r * vec2(cos(th), sin(th));
  gl_Position = vec4((mid + p) / size * vec2(2., -2.) + vec2(-1., 1.), 0., 1.);
}
vec2 turned(vec2 v, float by) { float c = cos(by), s = sin(by); return vec2(v.x * c - v.y * s, v.x * s + v.y * c); }`;
/** The lanes that the paint runs in, at an angle, and a ragged edge. */
const LANE = `float lane(float t) { return .5 + .3 * sin(t * 5. + 1.4 * sin(t * 2.)) + .2 * sin(t * 13. + 2.); }
/** The night behind the paint. */
vec4 dark() { return vec4(mix(low, high, smoothstep(.2, .8, gl_FragCoord.y / size.y)), 1.); }
float ragged(float t) { return .5 + .2 * sin(t * 7. + 2.3 * sin(t * 3. + .8)) + .17 * sin(t * 19. + 2.6 * sin(t * 5. + 2.)) + .13 * sin(t * 47. + 2. * sin(t * 11.)); }`;
const numbers = (names: string) => (names && `uniform float ${names};`);
/** A layer: the numbers it asks for, what goes from its net to its pixels, how a knot of the net and how a pixel gets it. */
const layer = (uniforms: string, between: string, place: string, paint: string): [string, string] => [
  `${NET}\nuniform vec4 box; uniform vec2 roll; ${numbers(uniforms)}\n${between.replace(/(flat )?(vec|float)/g, "$1out $2")}\nvoid main() { place(); ${place} }`,
  `${V300}uniform sampler2D sheet; uniform vec3 high, low, hole; uniform vec2 app, size; ${numbers(uniforms)}\n${between.replace(/(flat )?(vec|float)/g, "$1in $2")}\nout vec4 color;\n${LANE}\nvoid main() { ${paint} }`,
];

const LAYERS = {
  /** The painting where it's slow: itself, bent. */
  still: layer("night", "vec2 uv;",
    `float q = r / zoom.x, s = sqrt((q * q + drawn.x) / (q * q)); uv = (mid + s * turned(p / zoom.x, wind * log(s)) + box.xy) / box.zw;`,
    `color = mix(texture(sheet, uv), dark(), night);`),
  /** Where it's fast: every stroke as long as its way while the shutter was open. */
  fast: layer("night, slow, quick, wide", "vec2 uv; float much; flat vec4 rows; flat float fine; flat float side;",
    `vec2 q = r / zoom; float now = q.x * q.x + drawn.x, was = q.y * q.y + drawn.y, way = .5 * log(now / was) / roll.y * ${f(ROWS)}, run = abs(way), near = log(zoom.x / zoom.y), in_ = (drawn.x - drawn.y) * .5 / (q.x * q.y);
     side = sign(way) * .125 * wind * near / ${f(TAU)}; fine = max(clamp(floor(log2(${f(ROUND / TAU)} / r) + .5), 0., 4.), floor(min(2., log2(1. + abs(side) * ${f(ROUND)})) + .5));
     float whole = floor(fine), level = clamp(2. * log2(max(run, .01)) - 3.1 - 2. * whole, 0., ${f(LEVELS - 1)}), n = floor(level), pair = floor(n * .5), odd = n - 2. * pair, part = exp2(-pair), row = exp2(whole) / (${f(ROWS)} * part);
     rows = vec4(1. - part + .25 * part * odd, .25 * part, .5 * row, sqrt(.72 * (1. + odd) * (exp2(level - n) - 1.)) * row);
     uv = vec2(at.y - wind * log(sqrt(q.x * q.y)) / ${f(TAU)}, (.25 * log(now * was) - roll.x) / roll.y); much = r * length(vec2(near - in_, wind * in_));`,
    `vec2 y = rows.x + rows.y * clamp(uv.y + vec2(-rows.w, rows.w), rows.z, 1. - rows.z);
     vec4 x = uv.x + side * vec4(-3., 3., -1., 1.), c = textureLod(sheet, vec2(x.x, y.x), fine) + textureLod(sheet, vec2(x.y, y.y), fine);
     if (wide > 0.) c = .5 * (c + textureLod(sheet, vec2(x.z, y.x), fine) + textureLod(sheet, vec2(x.w, y.y), fine));
     color = mix(.5 * c, dark(), night) * smoothstep(slow, quick, much);`),
  /** The paint it all turns to, in strokes that run the same ways: drawn in with the picture first, where that is fastest, and as the sun
   *  comes nearer on their way past us. Each stroke lies where it was after `since` of the drawing in, `fresh` for
   *  those that take over from the first ones. */
  paint: layer("nearer, lean, phase, since, fresh, stream, laid, over", "vec2 uv; float turn; float much; float about; float out_; float late;",
    `float q = r / nearer, now = q * q + drawn.x; turn = th - lean * lx - phase; uv = vec2(turn / ${f(TAU)}, .5 * log(max(now - since, 1.)) / ${f(FAR)});
     about = th; out_ = stream > 0. ? 9. : lx; late = 1. - max(0., fresh - drawn.x) / (q * q);
     much = stream > 0. ? stream * smoothstep(0., .3, .5 * log(now / (q * q + drawn.y))) : laid;`,
    `float ln = stream > 0. ? lane(turn) : .72 * lane(turn) + .28 * ragged(turn * 2.3 + 1.2 * uv.y);
     color = texture(sheet, uv) * smoothstep(1. - much, 1.25 - much, ln) * (stream > 0. ? 1. - over * smoothstep(.45, .75, late) : smoothstep(0., .16, out_ - .2 * ragged(about)) * smoothstep(.1, .7, late));`),
  /** The night alone, once nothing of the picture is left. */
  base: layer("", "float way;", `way = x;`, `color = dark();`),
  /** The sun as painted, turning, until its black is only dark. */
  sun: layer("smallBox, spin, there, bare", "vec2 uv; float way;",
    `way = x; uv = turned(p, spin) / (a * smallBox) * .5 + .5;`,
    `color = texture(sheet, uv) * there * (way > .97 ? 1. - bare : 1.);`),
  /** Its black, and the app in it: from the middle out, and soft on all sides, so the app never shows an edge. */
  hole: layer("quiet, open, pool, soft, whole", "vec2 spot; float way;",
    `spot = p; way = x;`,
    `vec2 q = abs(spot) - app + 2. * soft; float d = length(max(q, 0.)) + min(max(q.x, q.y), 0.) - 2. * soft;
     color = vec4(hole, 1.) * quiet * (1. - open * mix(smoothstep(0., 1., -d / soft), 1., whole) * (1. - smoothstep(pool, 1., way)));`),
  /** The hairs the rim draws after it over its black. */
  trail: layer("tail, twist, spin", "vec2 uv;", `uv = vec2((th + spin - (twist + 1.1) * lx) / ${f(TAU)}, (1. - x) / tail);`, `color = uv.y < 1. ? texture(sheet, uv) : vec4(0.);`),
  rim: layer("lip, spread, twist, spin", "vec2 uv; float about; float off;",
    `about = th; off = (x - 1.) / spread; uv = vec2((th + spin - twist * lx) / ${f(TAU)}, (1. + off - ${f(IN)}) / ${f(OUT - IN)});`,
    `color = uv.y > 0. && uv.y < 1. ? texture(sheet, uv) * lip * (1. - smoothstep(.1, .3, off - .22 * ragged(about))) : vec4(0.);`),
};
type Layer = keyof typeof LAYERS;

/** Where all of it is at one moment: the numbers the layers ask for. */
export interface Moment { a: number; drawn: readonly [now: number, was: number]; zoom: readonly [now: number, was: number]; nearer: number; app: readonly [number, number]; high: Rgb; low: Rgb; hole: Rgb; [name: string]: number | readonly number[] }
type Rgb = readonly [number, number, number];
export interface Paints { painting: Sheet; small: Sheet; sharp: Sheet; rim: Sheet; wall: Sheet; trail: Sheet }
/** What stays as it is: the canvas in pixels, the sun's middle on it, how far the painting reaches beyond its left and top and how large it is,
 *  the black's radius at rest, how much further the small sun's sheet goes, the most that is drawn in, how far it winds. */
export interface Place { w: number; h: number; mid: readonly [number, number]; box: readonly [number, number, number, number]; a0: number; smallBox: number; most: number; wind: number }

export interface Glass { canvas: HTMLCanvasElement; draw: (m: Moment) => void; drop: () => void }

/** The same fall where there is no WebGL, plain: painting and sun come nearer, and the app comes up in the sun's black. */
export function pane({ w, h, mid: [x, y], box, a0, smallBox }: Place, { painting, small, sharp }: Pick<Paints, "painting" | "small" | "sharp">): Glass {
  const canvas = document.createElement("canvas"), gap = document.createElement("canvas"), g = canvas.getContext("2d")!, o = gap.getContext("2d")!;
  canvas.width = w; canvas.height = h; gap.width = 160; gap.height = 100;
  // where the app shows: whole in the middle, nothing at its edges
  const spots = o.createImageData(160, 100);
  for (let i = 0; i < 16000; i++) { const u = Math.abs(i % 160 - 79.5) - 59, v = Math.abs(Math.floor(i / 160) - 49.5) - 29; spots.data[i * 4 + 3] = 255 * smooth(clamp01(1 - Math.hypot(Math.max(0, u), Math.max(0, v)) / 20)); }
  o.putImageData(spots, 0, 0);
  return {
    canvas, drop() {},
    draw(m) {
      const { a, app, hole } = m, k = a / a0, far = a * smallBox, n = (name: string) => m[name] as number, wide = 2 * (1 + .5 * smooth(clamp01((2 * app[0] / w - .95) / .05)));
      g.globalCompositeOperation = "copy"; g.globalAlpha = 1; g.setTransform(k, 0, 0, k, x, y); g.drawImage(painting.c, -x - box[0], -y - box[1]);
      g.globalCompositeOperation = "source-over"; g.setTransform(1, 0, 0, 1, x, y); g.drawImage((k > 1.02 ? sharp : small).c, -far, -far, 2 * far, 2 * far);
      if (!n("quiet")) return;
      g.save(); g.beginPath(); g.arc(0, 0, a * .97, 0, TAU); g.clip();
      g.globalAlpha = n("quiet"); g.fillStyle = `rgb(${hole.map((v) => v * 255).join()})`; g.fillRect(-x, -y, w, h);
      g.globalCompositeOperation = "destination-out"; g.globalAlpha = n("open"); g.drawImage(gap, -wide * app[0] / 2, -wide * app[1] / 2, wide * app[0], wide * app[1]);
      if (n("whole") > 0) { g.globalAlpha = n("whole"); g.fillRect(-x, -y, w, h); }
      g.restore();
    },
  };
}

const RINGS = 24, STEPS = 96;
const smooth3 = (v: number) => smooth(clamp01(v));
/** The painting is smeared where it moves so many pixels while the shutter is open: from the first number on, wholly from the second. */
const SLOW = 4, QUICK = 7;

/** A canvas the opening is drawn on, or null where there is no WebGL. */
export function glass({ w, h, mid, box, a0, smallBox, most, wind }: Place, paints: Paints): Glass | null {
  const canvas = document.createElement("canvas");
  canvas.width = w; canvas.height = h;
  const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, stencil: false });
  if (!gl) return null;
  const drop = () => gl.getExtension("WEBGL_lose_context")?.loseContext();
  const make = ([vert, frag]: readonly [string, string]) => {
    const program = gl.createProgram()!, spot = new Map<string, WebGLUniformLocation | null>();
    for (const [kind, text] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]] as const) {
      const s = gl.createShader(kind)!;
      gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s);
    }
    gl.bindAttribLocation(program, 0, "at"); gl.linkProgram(program);
    const at = (name: string) => { if (!spot.has(name)) spot.set(name, gl.getUniformLocation(program, name)); return spot.get(name)!; };
    return { program, at, set(all: Record<string, number | readonly number[]>) {
      for (const [name, v] of Object.entries(all)) { const l = at(name); if (l) { if (typeof v === "number") gl.uniform1f(l, v); else if (v.length === 2) gl.uniform2fv(l, v); else if (v.length === 3) gl.uniform3fv(l, v); else gl.uniform4fv(l, v); } }
    } };
  };
  const rolling = make([FLAT, ROLL]), smearing = make([FLAT, SMEAR]), layers = Object.fromEntries(Object.entries(LAYERS).map(([name, text]) => [name, make(text)])) as Record<Layer, ReturnType<typeof make>>;
  const bad = [rolling, smearing, ...Object.values(layers)].find(({ program }) => !gl.getProgramParameter(program, gl.LINK_STATUS));
  if (bad) { console.error("Silver Palace's opening", gl.getProgramInfoLog(bad.program), ...(gl.getAttachedShaders(bad.program) ?? []).map((s) => gl.getShaderInfoLog(s))); drop(); return null; }

  let unit = 0;
  const texture = (across: number, down: number, fill: () => void) => {
    const at = unit++, t = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE0 + at); gl.bindTexture(gl.TEXTURE_2D, t);
    fill();
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, across); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, down);
    return { at, t };
  };
  // looking between two sizes of a sheet costs half as much again, and nobody sees it in what moves
  const units: Record<string, number> = {}, shrink = () => { gl.generateMipmap(gl.TEXTURE_2D); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_NEAREST); };
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  for (const [name, { c }] of Object.entries(paints) as Array<[keyof Paints, Sheet]>) {
    // past its edges the painting goes on as in a mirror: that is drawn in too
    const across = name === "painting" ? gl.MIRRORED_REPEAT : name === "small" || name === "sharp" ? gl.CLAMP_TO_EDGE : gl.REPEAT, down = name === "wall" ? gl.REPEAT : name === "painting" ? gl.MIRRORED_REPEAT : gl.CLAMP_TO_EDGE;
    units[name] = texture(across, down, () => { gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c); shrink(); }).at;
  }

  // roll the painting out and smear it
  const points = (data: number[]) => { gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0); };
  points([-1, -1, 3, -1, -1, 3]);
  const low = Math.log(a0 * .9), roll = [low, Math.log(Math.hypot(Math.hypot(w, h) / 2, Math.sqrt(most))) - low] as const;
  const rolled = texture(gl.REPEAT, gl.CLAMP_TO_EDGE, () => { gl.texStorage2D(gl.TEXTURE_2D, 5, gl.RGBA8, ROUND, 4 * ROWS); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); });
  const pad = texture(gl.REPEAT, gl.CLAMP_TO_EDGE, () => { gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, ROUND, ROWS); }), desk = gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, desk); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, pad.t, 0);
  gl.activeTexture(gl.TEXTURE0 + rolled.at);
  const put = (top: number, rows: number) => { gl.viewport(0, 0, ROUND, rows); gl.drawArrays(gl.TRIANGLES, 0, 3); gl.copyTexSubImage2D(gl.TEXTURE_2D, 0, 0, top, 0, 0, ROUND, rows); };
  gl.useProgram(rolling.program); rolling.set({ mid, roll, box, wind }); gl.uniform1i(rolling.at("from"), units.painting!);
  // the plain one lies where the second goes until the first is made of it
  put(ROWS, ROWS);
  gl.useProgram(smearing.program); gl.uniform1i(smearing.at("from"), rolled.at);
  for (let n = 0, top = 0, last = [ROWS, ROWS]; n < LEVELS; n++) {
    const rows = ROWS >> (n >> 1), halved = n > 0 && n % 2 === 0;
    smearing.set({ rows: [last[0]!, last[1]!, halved ? 2 : 1, n === 0 ? .55 : .75] });
    put(top, rows);
    last = [top, rows]; top += rows;
  }
  shrink(); units.rolled = rolled.at;
  gl.deleteFramebuffer(desk); gl.deleteTexture(pad.t); gl.bindFramebuffer(gl.FRAMEBUFFER, null);

  // the net: from ring to ring, each piece with the numbers of its inner ring
  const net: number[] = [], knots: number[] = [];
  for (let i = 0; i <= RINGS; i++) for (let j = 0; j <= STEPS; j++) net.push(i / RINGS, j / STEPS);
  for (let i = 0; i < RINGS; i++) for (let j = 0; j < STEPS; j++) { const k = i * (STEPS + 1) + j, l = k + STEPS + 1; knots.push(k, l, k + 1, l, l + 1, k + 1); }
  points(net);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(knots), gl.STATIC_DRAW);
  gl.viewport(0, 0, w, h); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  for (const l of Object.values(layers)) { gl.useProgram(l.program); l.set({ size: [w, h], mid, box, roll, wind, a0, smallBox, slow: SLOW, quick: QUICK }); }

  const edge = Math.hypot(w, h) / 2 * 1.01;
  return {
    canvas, drop,
    draw(m) {
      const { a, drawn, zoom } = m, n = (name: string) => m[name] as number;
      const on = (name: Layer, sheet: string, from: number, to: number, more: Record<string, number> = {}) => {
        if (to <= from) return;
        const l = layers[name];
        gl.useProgram(l.program); l.set({ ...m, ...more, ends: [from, to] }); if (sheet) gl.uniform1i(l.at("sheet"), units[sheet]!);
        gl.drawElements(gl.TRIANGLES, knots.length, gl.UNSIGNED_SHORT, 0);
      };
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      const inner = .965 * a, out = n("night") >= 1;
      if (inner < edge && !out) {
        // from where to where the painting is slow, and fast: it is drawn in near the sun, stands farther out, and comes nearer past that
        const near = Math.log(zoom[0] / zoom[1]), into = (drawn[0] - drawn[1]) / 2 * zoom[0] * zoom[1], slow = [Infinity, 0], fast = [Infinity, 0], paint = [0, Infinity];
        for (let i = 0; i <= RINGS; i++) {
          const r = inner * (edge / inner) ** (i / RINGS), q = into / (r * r), much = r * Math.hypot(near - q, wind * q);
          for (const [range, is] of [[slow, much < QUICK], [fast, much > SLOW]] as const) if (is) { range[0] = Math.min(range[0]!, r); range[1] = Math.max(range[1]!, r); }
          if (n("stream") * smooth3(q / .3) > .01) paint[1] = r;
        }
        const ring = (edge / inner) ** (1 / RINGS), [s0, s1, f0, f1] = [slow[0]! / ring, slow[1]! * ring, fast[0]! / ring, fast[1]! * ring].map((v) => Math.min(edge, Math.max(inner, v))) as [number, number, number, number];
        gl.disable(gl.BLEND); on("still", "painting", s0, s1); gl.enable(gl.BLEND);
        // two looks do while it hardly comes nearer
        on("fast", "rolled", f0, f1, { wide: near > .004 ? 1 : 0 });
        // where the new strokes lie, these are under them
        const past = n("over") < 1 ? Infinity : 2 * m.nearer * Math.sqrt(Math.max(0, n("fresh") - drawn[0]));
        if (n("stream") > 0 && paint[1]! < Infinity) on("paint", "wall", inner, Math.min(edge, paint[1]! * ring, past), { since: 0, laid: 0 });
      }
      if (out) on("base", "", inner, edge);
      const black = Math.min(edge, a * (n("bare") >= 1 ? .985 : smallBox * .999)), grown = n("grown");
      if (n("quiet") < 1) {
        if (grown < 1) on("sun", "small", 0, black, { there: 1 });
        if (grown > 0) on("sun", "sharp", 0, black, { there: grown });
      }
      if (n("quiet") > 0 && n("whole") < 1) on("hole", "", 0, Math.min(edge, a * .985));
      if (n("tail") > 0) on("trail", "trail", a * (1 - n("tail")), Math.min(edge, a));
      on("rim", "rim", a * IN, n("lip") > 0 ? Math.min(edge, a * (1 + (OUT - 1) * n("spread"))) : 0);
      if (n("laid") > .06) on("paint", "wall", a, edge, { stream: 0 });
    },
  };
}
