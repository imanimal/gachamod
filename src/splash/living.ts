// The painting of a first screen while it lives (First.cloths and streams, types.ts), for the page's own first screen: its parts sway like
// cloth in water, their paint crawls and light goes over them, and small marks run along ways on them. On the graphics card, one net of
// triangles to a cloth. The program draws the same without one (crates/gacha-paint/src/living.rs): a change here belongs there too.
// Owner: SHELL area.
import { netOf, TAU } from "./draw";
import type { Drawn } from "./first";
import { rgbOf } from "./tint";
import type { Stream } from "./types";

const smooth = (p: number) => { const x = Math.max(0, Math.min(1, p)); return x * x * (3 - 2 * x); };
/** The same number between 0 and 1 for the same two, here and in the program. */
export function dice(a: number, b: number): number {
  let h = Math.imul(a, 0x9e3779b1) ^ Math.imul(b, 0x85ebca77);
  h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d);
  h = Math.imul(h ^ (h >>> 12), 0x297a2d39);
  return ((h ^ (h >>> 15)) >>> 8) / 16777216;
}

const HEAD = "#version 300 es\nprecision highp float;\n";
/** A cloth. `sway`, `more`: how far off a knot is in each of the two periods, now and a quarter later. `crawl`: how far its paint crawls, where in
 *  that it is, how much light it takes. `shineAt`: where in the light's round it is. */
const CLOTH = [`${HEAD}in vec2 at; in vec4 sway, more, crawl; in float shineAt;
uniform vec2 window, corner; uniform vec4 turned; uniform float ease, crawls, shines;
out vec2 p, far; out float turn, lit;
void main() {
  vec2 off = ease * (sway.xy * turned.x + sway.zw * turned.y + more.xy * turned.z + more.zw * turned.w);
  p = at - off; far = ease * crawl.xy; turn = crawl.z + crawls;
  lit = ease * crawl.w * pow(.5 - .5 * cos((shineAt + shines) * ${TAU}), 3.);
  gl_Position = vec4((at + corner) / window * vec2(2., -2.) + vec2(-1., 1.), 0., 1.);
}`, `${HEAD}in vec2 p, far; in float turn, lit;
uniform vec2 size; uniform sampler2D pic; uniform vec3 light;
out vec4 color;
void main() {
  float q = fract(turn) - .5, w = 1. - 2. * abs(q), r = fract(turn + .5) - .5;
  color = texture(pic, (p - far * q) / size) * w + texture(pic, (p - far * r) / size) * (1. - w);
  color.rgb += (light * color.a - color.rgb) * lit;
}`];
const MARK = [`${HEAD}in vec2 at, from; in float a; uniform vec2 window; out vec2 uv; out float k;
void main() { uv = from; k = a; gl_Position = vec4(at / window * vec2(2., -2.) + vec2(-1., 1.), 0., 1.); }`,
`${HEAD}in vec2 uv; in float k; uniform sampler2D pic; out vec4 color; void main() { color = texture(pic, uv) * k; }`];

export interface Living {
  canvas: HTMLCanvasElement;
  /** Draw it as it is after `t` seconds of living, `ease` of the way from rest to moving. */
  draw(t: number, ease: number): void;
  /** How far off its place cloth `on` is at a point of the window then, in pixels. */
  off(on: number, x: number, y: number): [number, number];
  drop(): void;
}

/** The painting of `d` as it lives, or null where there is no WebGL: then it stands still. */
export function living(d: Drawn): Living | null {
  const canvas = document.createElement("canvas"), { cloths = [], streams = [] } = d.first, { k } = d, W = canvas.width = d.all.width, H = canvas.height = d.all.height;
  const gl = d.cloths.length ? canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false }) : null;
  if (!gl) return null;
  const drop = () => gl.getExtension("WEBGL_lose_context")?.loseContext();
  const make = ([vert, frag]: string[]) => {
    const p = gl.createProgram()!;
    for (const [kind, text] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]] as const) { const s = gl.createShader(kind)!; gl.shaderSource(s, text!); gl.compileShader(s); gl.attachShader(p, s); }
    gl.linkProgram(p);
    return p;
  };
  const cloth = make(CLOTH), mark = make(MARK);
  if (![cloth, mark].every((p) => gl.getProgramParameter(p, gl.LINK_STATUS))) { drop(); return null; }
  const at = (p: WebGLProgram, name: string) => gl.getUniformLocation(p, name);
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  const texture = (pic: HTMLCanvasElement) => {
    const t = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, pic);
    for (const [what, how] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]] as const) gl.texParameteri(gl.TEXTURE_2D, what, how);
    return t;
  };
  /** Numbers for a program's knots, `long` to each, and which of them are for what. */
  const knots = (p: WebGLProgram, long: number, names: Array<[string, number]>, vao: WebGLVertexArrayObject) => {
    const b = gl.createBuffer();
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, b);
    let from = 0;
    for (const [name, n] of names) { const l = gl.getAttribLocation(p, name); if (l >= 0) { gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, n, gl.FLOAT, false, long * 4, from * 4); } from += n; }
    return b;
  };

  // each cloth's net: a still one has one mesh, its corners
  const nets = cloths.map((c, i) => {
    const { pic, box: [x, y, w, h] } = d.cloths[i]!, step = (c.step ?? 1) * k, own = c.bend ? netOf(c, k) : { cols: 2, rows: 2, net: new Int16Array(52) }, all = new Float32Array(own.cols * own.rows * 15), vao = gl.createVertexArray()!;
    for (let j = 0; j < own.cols * own.rows; j++) {
      const n = own.net.subarray(j * 13, j * 13 + 13), cx = j % own.cols, cy = Math.floor(j / own.cols);
      // (where a round begins counts on from knot to knot, so nothing jumps between two)
      all.set([c.bend ? Math.min(cx * step, w) : cx * w, c.bend ? Math.min(cy * step, h) : cy * h, ...[...n.subarray(0, 10)].map((v) => v / 16), 0, n[11]! / 256, 0], j * 15);
      if (c.bend) { const b = c.bend(c.x + cx * (c.step ?? 1), c.y + cy * (c.step ?? 1)); all[j * 15 + 12] = b.crawlAt ?? 0; all[j * 15 + 14] = b.shineAt ?? 0; }
    }
    knots(cloth, 15, [["at", 2], ["sway", 4], ["more", 4], ["crawl", 4], ["shineAt", 1]], vao);
    gl.bufferData(gl.ARRAY_BUFFER, all, gl.STATIC_DRAW);
    const mesh: number[] = [];
    for (let r = 0; r < own.rows - 1; r++) for (let q = 0; q < own.cols - 1; q++) { const a = r * own.cols + q, b = a + own.cols; mesh.push(a, b, a + 1, b, b + 1, a + 1); }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(mesh), gl.STATIC_DRAW);
    return { c, x, y, w, h, step, all, cols: own.cols, rows: own.rows, vao, n: mesh.length, pic: texture(pic) };
  });
  const marks = streams.map((s, i) => { const vao = gl.createVertexArray()!; return { s, i, vao, buffer: knots(mark, 5, [["at", 2], ["from", 2], ["a", 1]], vao), pic: texture(d.streams[i]!), w: d.streams[i]!.width / s.kinds, h: d.streams[i]!.height }; });
  gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.viewport(0, 0, W, H);

  let now = 0, eased = 0;
  const turns = (t: number, [a, b]: readonly [number, number] = [1, 1]) => [Math.cos((t / a) * TAU), Math.sin((t / a) * TAU), Math.cos((t / b) * TAU), Math.sin((t / b) * TAU)] as const;
  const off = (on: number, x: number, y: number): [number, number] => {
    const n = nets[on];
    if (!n?.c.bend) return [0, 0];
    const u = Math.max(0, Math.min(n.cols - 1.001, (x - n.x) / n.step)), v = Math.max(0, Math.min(n.rows - 1.001, (y - n.y) / n.step)), i = Math.floor(u), j = Math.floor(v), [c1, s1, c2, s2] = turns(now, n.c.periods), out: [number, number] = [0, 0];
    for (const [q, r, f] of [[i, j, (1 - u + i) * (1 - v + j)], [i + 1, j, (u - i) * (1 - v + j)], [i, j + 1, (1 - u + i) * (v - j)], [i + 1, j + 1, (u - i) * (v - j)]] as const) {
      const a = (r * n.cols + q) * 15 + 2, m = n.all;
      for (const o of [0, 1] as const) out[o] += f * eased * (m[a + o]! * c1 + m[a + 2 + o]! * s1 + m[a + 4 + o]! * c2 + m[a + 6 + o]! * s2);
    }
    return out;
  };

  /** Where the marks of a stream are. Each has its own pace, and each time it sets out another place beside the way. */
  const run = ({ way, n, seconds, a, on, turned, kinds }: Stream, stream: number, w: number, h: number): Float32Array => {
    const out: number[] = [];
    for (let i = 0; i < n; i++) {
      const own = i * 7 + stream * 7919, p = (now / seconds) * (0.75 + 0.5 * dice(own, 1)) + dice(own, 2), lap = Math.floor(p) * 5, s = p % 1, much = a * eased * (0.45 + 0.55 * dice(own, lap + 3)) * smooth(s / 0.14) * smooth((1 - s) / 0.18);
      if (much < 0.01) continue;
      const q = s * (way.length - 1), j = Math.min(way.length - 2, Math.floor(q)), f = q - j, [ax, ay, aw] = way[j]!, [bx, by, bw] = way[j + 1]!, long = Math.max(0.001, Math.hypot(bx - ax, by - ay)), dx = (bx - ax) / long, dy = (by - ay) / long;
      const aside = (2 * dice(own, lap + 4) - 1) * (aw + (bw - aw) * f), x = (ax + (bx - ax) * f - dy * aside) * k, y = (ay + (by - ay) * f + dx * aside) * k, [ox, oy] = off(on, x, y), [c, e] = turned ? [dx, dy] : [1, 0], kind = Math.floor(dice(own, lap + 5) * kinds);
      const corner = (u: number, v: number) => { const cx = (u - 0.5) * w, cy = (v - 0.5) * h; return [x + ox + c * cx - e * cy, y + oy + e * cx + c * cy, (kind + u) / kinds, v, much]; };
      out.push(...corner(0, 0), ...corner(0, 1), ...corner(1, 0), ...corner(0, 1), ...corner(1, 1), ...corner(1, 0));
    }
    return new Float32Array(out);
  };

  return {
    canvas, off, drop,
    draw(t, ease) {
      now = t; eased = ease;
      nets.forEach((n, i) => {
        gl.useProgram(cloth); gl.bindVertexArray(n.vao); gl.bindTexture(gl.TEXTURE_2D, n.pic);
        gl.uniform2f(at(cloth, "window"), W, H); gl.uniform2f(at(cloth, "corner"), n.x, n.y); gl.uniform2f(at(cloth, "size"), n.w, n.h);
        gl.uniform4f(at(cloth, "turned"), ...turns(t, n.c.periods)); gl.uniform1f(at(cloth, "ease"), n.c.bend ? ease : 0);
        gl.uniform1f(at(cloth, "crawls"), t / (n.c.crawl ?? 1) + (n.c.bend ? 0 : 0.5)); gl.uniform1f(at(cloth, "shines"), t / (n.c.shine ?? 1));
        const [r, g, b] = rgbOf(n.c.light ?? "#ffffff"); gl.uniform3f(at(cloth, "light"), r / 255, g / 255, b / 255);
        gl.drawElements(gl.TRIANGLES, n.n, gl.UNSIGNED_SHORT, 0);
        for (const m of marks) if (m.s.on === i) {
          const all = run(m.s, m.i, m.w, m.h);
          gl.useProgram(mark); gl.bindVertexArray(m.vao); gl.bindBuffer(gl.ARRAY_BUFFER, m.buffer); gl.bufferData(gl.ARRAY_BUFFER, all, gl.DYNAMIC_DRAW);
          gl.bindTexture(gl.TEXTURE_2D, m.pic); gl.uniform2f(at(mark, "window"), W, H); gl.drawArrays(gl.TRIANGLES, 0, all.length / 5);
        }
      });
    },
  };
}
