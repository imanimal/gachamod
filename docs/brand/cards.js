// Draws a card from its row in cards.mjs: the stage (a slow fold of the game's three colours, lit from one side, with
// fine grain, like the website's), the words, and one piece of a capture. Sets window.ready once it's all in.
import { banners, cards, find } from "./cards.mjs";

const q = new URLSearchParams(location.search);
const lang = q.get("lang") ?? "en";
const h = (tag, cls, ...inside) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(...inside); return e; };

const VERTEX = "attribute vec2 p; void main() { gl_Position = vec4(p, 0., 1.); }";
const FRAGMENT = `precision highp float;
uniform vec2 size; uniform vec3 ground, light, side; uniform float seed, dark, grain;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * f * (f * (f * 6. - 15.) + 10.);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }
float folds(vec2 p) { vec2 w = vec2(noise(p * .9 + seed), noise(p * .9 + seed + 7.3)); return noise(p * vec2(1.5, .8) + 1.9 * w + seed) * .72 + noise(p * 2.1 + w * 2.6 - seed) * .28; }
vec3 lin(vec3 c) { return pow(c, vec3(2.2)); }
void main() {
  vec2 uv = gl_FragCoord.xy / size, p = (gl_FragCoord.xy - .5 * size) / size.y;
  float a = -.62; p = mat2(cos(a), -sin(a), sin(a), cos(a)) * p;
  float e = .012, f = folds(p);
  vec3 n = normalize(vec3(f - folds(p + vec2(e, 0)), f - folds(p + vec2(0, e)), e * 1.15));
  float lit = clamp(dot(n, normalize(vec3(.75, .55, .62))), 0., 1.);
  float far = smoothstep(.18 + dark, 1.02 + dark * .6, uv.x * .86 + uv.y * .2);
  vec3 c = mix(lin(ground), lin(light), smoothstep(.3, .78, f + far * .34 - .17) * far);
  // a bright third colour would grey the whole ground: it's held to a dim light
  vec3 dim = lin(side); dim *= min(1., .12 / dot(dim, vec3(.2126, .7152, .0722)));
  c = mix(c, dim, smoothstep(.45, .95, 1. - f + (1. - uv.y) * .35) * (.1 + .3 * far));
  c *= mix(.62, 1.32, lit) * mix(.5, 1.06, far);
  c = pow(c, vec3(1. / 2.2));
  vec2 q = gl_FragCoord.xy;
  float g = fract(sin(dot(q, vec2(12.9898, 78.233))) * 43758.5453) + fract(sin(dot(q, vec2(39.346, 11.135))) * 28411.317) - 1.;
  gl_FragColor = vec4(c + g * grain, 1.);
}`;

function stage(c, w, height) {
  const canvas = Object.assign(h("canvas", "stage"), { width: w, height });
  const gl = canvas.getContext("webgl", { preserveDrawingBuffer: true, antialias: false });
  const program = gl.createProgram();
  for (const [type, code] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, code); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    gl.attachShader(program, s);
  }
  gl.linkProgram(program); gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.bindAttribLocation(program, 0, "p");
  gl.vertexAttribPointer(gl.getAttribLocation(program, "p"), 2, gl.FLOAT, false, 0, 0);
  const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const at = (n) => gl.getUniformLocation(program, n);
  gl.uniform2f(at("size"), w, height);
  gl.uniform3fv(at("ground"), rgb(c.colors[0])); gl.uniform3fv(at("light"), rgb(c.colors[1])); gl.uniform3fv(at("side"), rgb(c.colors[2]));
  gl.uniform1f(at("seed"), c.seed); gl.uniform1f(at("grain"), c.grain ?? .042); gl.uniform1f(at("dark"), c.wide ? 0.2 : 0); // a wide card's title runs under the light
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  return canvas;
}

/** The mark (site/src/capsule.svg) with its lid in the game's colour. */
async function capsule(lid) {
  const svg = new DOMParser().parseFromString(await (await fetch("../../site/src/capsule.svg")).text(), "image/svg+xml").documentElement;
  const stops = (id, colors) => svg.querySelectorAll(`#${id} stop`).forEach((s, i) => s.setAttribute("style", `stop-color: ${colors[i]}`));
  stops("cap-lid", [`color-mix(in srgb, ${lid} 90%, white)`, `color-mix(in srgb, ${lid} 90%, black)`]);
  stops("cap-lidin", [`color-mix(in srgb, ${lid} 48%, #0a0620)`, `color-mix(in srgb, ${lid} 66%, #0a0620)`]);
  svg.setAttribute("class", "capsule");
  svg.removeAttribute("width"); svg.removeAttribute("height");
  return svg;
}

/** One crop, as cards.mjs PIECE says. */
async function piece(p) {
  const img = new Image();
  img.src = `captures/${lang === "en" || p.anyLang ? "" : `${lang}/`}${p.shot}.webp`;
  await img.decode();
  const index = await (await fetch("captures/index.json")).json();
  const row = index.find((r) => img.src.endsWith(`/captures/${r.file}`));
  const [x, y, w, height] = p.box, [part, left, up] = p.at, from = part === "page" ? [0, 0] : row.boxes?.[part];
  if (!from) throw new Error(`${p.shot} has no part called ${part}`);
  img.style.width = `${row.page[0]}px`;
  img.style.transform = `scale(${p.scale ?? w / (from[2] + 2 * left)}) translate(${left - from[0]}px, ${up - from[1]}px)`;
  const box = h("div", "piece", img);
  Object.assign(box.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${height}px`, ...(p.radius ? { borderRadius: `${p.radius}px` } : {}) });
  return box;
}

async function draw(id) {
  const c = find(id, lang), [w, height] = c.size;
  document.documentElement.lang = lang;
  document.body.style.setProperty("--w", `${w}px`);
  document.body.style.setProperty("--h", `${height}px`);
  document.body.style.setProperty("--lid", c.lid);
  const title = h("h1", "title", ...c.title.split("\n").map((t) => h("span", "", t)));
  const mark = c.kind === "cover" || c.kind === "banner" ? h("p", "name", await capsule(c.lid), "gachamod", ...(c.label ? [h("span", "label", c.label)] : [])) : await capsule(c.lid);
  const words = h("div", "words", mark, title, ...(c.line ? [h("p", "line", c.line)] : []));
  if (c.words) Object.assign(words.style, { left: `${c.words[0]}px`, top: `${c.words[1]}px`, zoom: c.words[2] });
  const box = h("div", `card ${c.kind}${c.wide ? " wide" : ""}`, stage(c, w, height), ...await Promise.all((c.pieces ?? []).map(piece)), words);
  document.body.replaceChildren(box);
  await document.fonts.load('680 90px "Science Gothic"'); await document.fonts.load('440 30px "Geist"');
  await document.fonts.ready;
  // a cover's game name is as large as its column takes
  if (c.kind === "cover") {
    const wide = Math.max(...[...title.children].map((s) => s.getBoundingClientRect().width)), rows = title.children.length;
    title.style.fontSize = `${Math.floor(Math.min(738 / wide * 100, rows === 1 ? 290 : 186, 560 / rows / .98))}px`;
  }
  // no words over the app: a panel on the right moves clear of the longest row, and anything still touching is an error
  const rows = [...words.querySelectorAll(".title span, .line, .name")].map((e) => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect(); });
  const right = Math.max(...rows.map((r) => r.right));
  for (const p of box.querySelectorAll(".piece")) {
    if (!c.wide && c.pieces.length === 1 && p.offsetLeft < right + 48) p.style.left = `${Math.round(right + 48)}px`;
    const q = p.getBoundingClientRect();
    for (const r of rows) if (r.right + 16 > q.left && r.left < q.right && r.bottom + 16 > q.top && r.top < q.bottom) throw new Error(`the words touch the app's picture (${Math.round(r.right)}, ${Math.round(r.bottom)} against ${Math.round(q.left)}, ${Math.round(q.top)})`);
  }
  if (Math.max(...rows.map((r) => r.right)) > w - 40) throw new Error("the title runs off the card");
}

if (q.get("card")) draw(q.get("card")).then(() => { window.ready = true; }, (e) => { window.ready = String(e.stack ?? e); });
else {
  document.body.replaceChildren(h("div", "list", ...[...cards(lang), ...banners].map((c) => {
    const a = Object.assign(h("a", "", c.id), { href: `?card=${c.id}&lang=${lang}` });
    return h("p", "", h("div", "", Object.assign(document.createElement("iframe"), { src: `?card=${c.id}&lang=${lang}`, loading: "lazy" })), a);
  })));
}
