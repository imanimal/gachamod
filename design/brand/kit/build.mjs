// Builds the brand kit: logo SVGs, promo images and the brand sheet.
// Run: node design/brand/kit/build.mjs        (needs Chrome for the PNGs, Python with Pillow to trim the sheet)
//      node design/brand/kit/build.mjs app    also writes the app icons, design/brand/icon.*, and the installer images
import { readFileSync, writeFileSync, mkdirSync, existsSync, copyFileSync, readdirSync, rmSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../../..");
const logos = join(here, "logo");
const promo = join(here, "promo");
for (const d of [logos, promo]) mkdirSync(d, { recursive: true });

// Default's greys. The purple is the lid and nothing else.
const INK = "#14161c", LILAC = "#eef0f5", PURPLE = "#8b7cff", PAPER = "#f4f5f7", BG = "#0c0e13";
const NS = 'xmlns="http://www.w3.org/2000/svg"';

let uid = 0;
const nextId = () => `k${++uid}`;

// Paints for one drawing. Each drawing gets its own ids so many can share a page.
const paints = (id) => `
  <linearGradient id="${id}-lid" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9789ff"/><stop offset="1" stop-color="#8070f4"/></linearGradient>
  <linearGradient id="${id}-lidin" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4b40bd"/><stop offset="1" stop-color="#6153d9"/></linearGradient>
  <radialGradient id="${id}-base" cx=".3" cy="0" r="1.1"><stop offset="0" stop-color="#ffffff"/><stop offset=".45" stop-color="#eceef3"/><stop offset=".8" stop-color="#c9cdd7"/><stop offset="1" stop-color="#aab0bd"/></radialGradient>
  <linearGradient id="${id}-basein" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b6bbc8"/><stop offset="1" stop-color="#5d6474"/></linearGradient>
  <radialGradient id="${id}-baseink" cx=".3" cy="0" r="1.1"><stop offset="0" stop-color="#454a57"/><stop offset=".6" stop-color="#23262e"/><stop offset="1" stop-color="#14161c"/></radialGradient>
  <linearGradient id="${id}-baseinkin" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9aa0ae"/><stop offset="1" stop-color="#3d424f"/></linearGradient>
  <radialGradient id="${id}-gfill" gradientUnits="userSpaceOnUse" cx="30" cy="-50" r="105"><stop offset="0" stop-color="#ffffff"/><stop offset=".45" stop-color="#eceef3"/><stop offset=".8" stop-color="#c9cdd7"/><stop offset="1" stop-color="#aab0bd"/></radialGradient>
  <radialGradient id="${id}-gfillink" gradientUnits="userSpaceOnUse" cx="30" cy="-50" r="105"><stop offset="0" stop-color="#454a57"/><stop offset=".6" stop-color="#23262e"/><stop offset="1" stop-color="#14161c"/></radialGradient>
  <filter id="${id}-soft" x="-20%" y="-300%" width="140%" height="700%"><feGaussianBlur stdDeviation="4"/></filter>`;

// ---- The capsule (app icon mark), drawn in a 256 square ----

const TILE = `<rect x="8" y="8" width="240" height="240" rx="64" fill="${INK}"/>`;

// A capsule (a sphere cut at its equator) seen from a little above, its lid swung open on a hinge at one point of
// the rim. Everything is placed in 3D and projected: x right, y up, z towards the viewer, the camera tipped down so a
// rim of radius R shows as an ellipse ry tall. phi is where the hinge sits on the rim (180 = left end, 270 = back),
// a is how far the lid opens. The lid's outline is half of a circle of radius R plus the far half of its rim; its
// inside only shows when its opening faces the camera.
const rad = (d) => d * Math.PI / 180;
const f = (n) => +n.toFixed(2);
const cross = (u, v) => [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
const dot = (u, v) => u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
const path = (pts) => "M" + pts.map(q => `${f(q.x)} ${f(q.y)}`).join(" L") + " Z";

function opened({ cx, cy, R, ry, a, phi = 180, N = 120 }) {
  const se = ry / R, ce = Math.sqrt(1 - se * se), A = rad(a);
  const V = (p) => ({ x: p[0], y: -(p[1] * ce - p[2] * se) });
  const cp = Math.cos(rad(phi)), sp = Math.sin(rad(phi));
  const hinge = [R * cp, 0, R * sp], tau = [-sp, 0, cp];
  // Turn about the hinge so the lid leans towards the hinge side.
  const turn = (v) => { const c = Math.cos(A), s = Math.sin(A), tv = cross(tau, v), d = dot(tau, v);
    return [0, 1, 2].map(i => v[i] * c - tv[i] * s + tau[i] * d * (1 - c)); };
  const back = turn(hinge.map(x => -x));
  const centre = V(hinge.map((x, i) => x + back[i]));
  const L = { x: cx + centre.x, y: cy + centre.y };
  const up = turn([0, 1, 0]), view = [0, se, ce];
  const U1 = V(turn([R, 0, 0])), U2 = V(turn([0, 0, R]));
  let k = V(cross(view, up)); const kn = Math.hypot(k.x, k.y); k = { x: k.x / kn, y: k.y / kn };
  const upS = V(up); let m = { x: -k.y, y: k.x };
  if (m.x * upS.x + m.y * upS.y < 0) m = { x: k.y, y: -k.x };
  const det = U1.x * U2.y - U2.x * U1.y;
  const t2 = Math.atan2((U1.x * R * k.y - R * k.x * U1.y) / det, (R * k.x * U2.y - U2.x * R * k.y) / det);
  const E = (t) => ({ x: L.x + U1.x * Math.cos(t) + U2.x * Math.sin(t), y: L.y + U1.y * Math.cos(t) + U2.y * Math.sin(t) });
  const arc = [], halfA = [], halfB = [];
  for (let i = 0; i <= N; i++) {
    const th = Math.PI - Math.PI * i / N;
    arc.push({ x: L.x + R * (Math.cos(th) * k.x + Math.sin(th) * m.x), y: L.y + R * (Math.cos(th) * k.y + Math.sin(th) * m.y) });
    halfA.push(E(t2 + Math.PI * i / N)); halfB.push(E(t2 - Math.PI * i / N));
  }
  const side = (h) => (h[N / 2].x - L.x) * m.x + (h[N / 2].y - L.y) * m.y;
  const far = side(halfA) < side(halfB) ? halfA : halfB;
  const outline = [...arc, ...far.slice(1)];
  const lid = path(outline);
  const inner = dot(up, view) < 0 ? path([...halfA, ...halfB.slice().reverse().slice(1)]) : null;
  const base = `M${cx - R} ${cy} A${R} ${R} 0 0 0 ${cx + R} ${cy} Z`;
  // The lid's lowest edge at a given x, and the bowl's back rim, for placing things in the gap.
  const lidBottomAt = (x) => {
    let y = null;
    for (let i = 1; i < outline.length; i++) {
      const p = outline[i - 1], q = outline[i];
      if ((p.x - x) * (q.x - x) <= 0 && p.x !== q.x) { const yy = p.y + (q.y - p.y) * (x - p.x) / (q.x - p.x); if (y === null || yy > y) y = yy; }
    }
    return y;
  };
  const mouthTopAt = (x) => cy - ry * Math.sqrt(Math.max(0, 1 - ((x - cx) / R) ** 2));
  const right = outline.reduce((b, q) => q.x > b.x ? q : b);
  return { lid, inner, base, right, lidBottomAt, mouthTopAt };
}

const sparkle = (x, y, r) => {
  const q = r * 0.14;
  return `<path d="M${f(x)} ${f(y - r)} Q${f(x + q)} ${f(y - q)} ${f(x + r)} ${f(y)} Q${f(x + q)} ${f(y + q)} ${f(x)} ${f(y + r)} Q${f(x - q)} ${f(y + q)} ${f(x - r)} ${f(y)} Q${f(x - q)} ${f(y - q)} ${f(x)} ${f(y - r)} Z" fill="#fff"/>`;
};

// The app icon: the old icon's capsule (radius 78), hinged at the back left of the rim and opened 35 degrees.
const ICON = { cx: 128, cy: 148, R: 78, ry: 12, a: 35, phi: 225 };
function capsule(id, { mono = null, shadow = true, shape = ICON } = {}) {
  const c = opened(shape), { cx, cy, R, ry } = shape;
  if (mono) {
    return `<path d="${c.base}" fill="${mono.fg}"/>
    <ellipse cx="${cx}" cy="${cy}" rx="${R}" ry="${ry}" fill="${mono.bg}"/>
    <path d="${c.lid}" fill="${mono.fg}" stroke="${mono.bg}" stroke-width="6" stroke-linejoin="round"/>`;
  }
  const sx = shape.sx ?? 168, sy = (c.lidBottomAt(sx) + c.mouthTopAt(sx)) / 2;
  return `${shadow ? `<ellipse cx="${cx}" cy="${cy + R + 8}" rx="64" ry="7" fill="#000" fill-opacity=".55" filter="url(#${id}-soft)"/>` : ""}
    <path d="${c.base}" fill="url(#${id}-base)"/>
    <ellipse cx="${cx}" cy="${cy}" rx="${R}" ry="${ry}" fill="url(#${id}-basein)"/>
    <path d="${c.lid}" fill="url(#${id}-lid)"/>${c.inner ? `<path d="${c.inner}" fill="url(#${id}-lidin)"/>` : ""}
    ${sparkle(sx, sy, 21)}${sparkle(c.right.x + 16, c.right.y + 18, 8)}`;
}

// 16 to 32 px, and the title bar: the same capsule in four flat colours, no sparkle or shadow.
const FLAT = { plate: INK, base: LILAC, mouth: "#9aa1b0", lid: PURPLE, lidIn: "#5d50da" };
function flatCapsule(c = FLAT, q = "\"") {
  const o = opened({ ...ICON, N: 18 }), { cx, cy, R, ry } = ICON;
  const a = (k, v) => `${k}=${q}${v}${q}`;
  return `<path ${a("d", o.base)} ${a("fill", c.base)}/><ellipse ${a("cx", cx)} ${a("cy", cy)} ${a("rx", R)} ${a("ry", ry)} ${a("fill", c.mouth)}/>`
    + `<path ${a("d", o.lid)} ${a("fill", c.lid)}/>` + (o.inner ? `<path ${a("d", o.inner)} ${a("fill", c.lidIn)}/>` : "");
}
const capsuleSmall = () => TILE + flatCapsule();

const svg = (vb, w, h, body, id) => `<svg ${NS} viewBox="${vb}" width="${w}" height="${h}"><defs>${id ? paints(id) : ""}</defs>${body}</svg>`;

const iconSvg = (size = 256) => { const id = nextId(); return svg("0 0 256 256", size, size, TILE + capsule(id), id); };
const iconSmallSvg = (size = 32) => { const id = nextId(); return svg("0 0 256 256", size, size, capsuleSmall(id), id); };
const iconMonoSvg = (size, fg, bg) => svg("0 0 256 256", size, size,
  `<rect x="8" y="8" width="240" height="240" rx="64" fill="${bg}"/>${capsule(null, { mono: { fg, bg } })}`);

// ---- The wordmark, drawn on a grid: x-height 100, baseline 0, stroke 22 ----
// Every letter is a circle of radius 39 and straight stems. The g's bowl is the capsule, its lid tipped a little open.

// Two editions: "flat" (the main one) uses plain fills, "shaded" shades the bowl and stem as one piece like the icon.
// The lid is seen from slightly above, so its bottom edge curves down like the base's rim, without showing inside.
function gGlyph(id, look, { tilt = false, edition = "flat", letters = null } = {}) {
  const light = look.endsWith("light"), mono = look.startsWith("mono"), flat = edition !== "shaded";
  const letter = letters ?? (light ? INK : LILAC), bg = light ? PAPER : INK;
  const body = mono || flat ? letter : light ? `url(#${id}-gfillink)` : `url(#${id}-gfill)`;
  const mouth = mono ? bg : flat ? (light ? "#3d424f" : "#a9afbc") : light ? `url(#${id}-baseinkin)` : `url(#${id}-basein)`;
  const lid = mono ? letter : flat ? PURPLE : `url(#${id}-lid)`;
  return `<path d="M2 -44 A48 48 0 0 0 98 -44 Z" fill="${body}"/>
    <ellipse cx="50" cy="-44" rx="48" ry="6" fill="${mouth}"/>
    <path d="M87 -42 V8 A31 31 0 0 1 56 39 H30" fill="none" stroke="${body}" stroke-width="22" stroke-linecap="round"/>
    <path d="${opened({ cx: 50, cy: -44, R: 48, ry: 6, a: tilt ? 34 : 14 }).lid}" fill="${lid}"/>`;
}

const LETTERS = `
  <circle cx="166" cy="-50" r="39"/><path d="M205 -89 V-11"/>
  <path d="M307.07 -79.88 A39 39 0 1 0 307.07 -20.12"/>
  <path d="M345 -139 V-11 M345 -50 A39 39 0 0 1 423 -50 V-11"/>
  <circle cx="502" cy="-50" r="39"/><path d="M541 -89 V-11"/>
  <path d="M581 -89 V-11 M581 -60 A30 30 0 0 1 641 -60 V-11 M641 -60 A30 30 0 0 1 701 -60 V-11"/>
  <circle cx="780" cy="-50" r="39"/>
  <circle cx="896" cy="-50" r="39"/><path d="M935 -139 V-11"/>`;

function wordmarkBody(id, look, opts = {}) {
  const color = opts.letters ?? (look.endsWith("light") ? INK : LILAC);
  return `${gGlyph(id, look, opts)}<g fill="none" stroke="${color}" stroke-width="22" stroke-linecap="round" stroke-linejoin="round">${LETTERS}</g>`;
}

const WM = { vb: "-6 -158 960 214", w: 960, h: 214 };
const wordmarkSvg = (look, width, opts = {}) => {
  const id = nextId();
  const h = opts.height ?? Math.round(width * WM.h / WM.w);
  return `<svg ${NS} viewBox="${WM.vb}" width="${width}" height="${h}"${opts.height ? ' preserveAspectRatio="none"' : ""}><defs>${paints(id)}</defs>${wordmarkBody(id, look, opts)}</svg>`;
};

function iconAt(id, look, x, y, size) {
  const k = size / 256;
  const mono = look.startsWith("mono") ? { fg: look.endsWith("light") ? INK : LILAC, bg: look.endsWith("light") ? PAPER : INK } : null;
  const tile = mono ? `<rect x="8" y="8" width="240" height="240" rx="64" fill="none" stroke="${mono.fg}" stroke-width="10"/>` : TILE;
  return `<g transform="translate(${x} ${y}) scale(${k})">${tile}${capsule(id, { mono })}</g>`;
}

// Icon left, 200 tall from the ascender to the descender, then the wordmark.
const lockupH = (look, width, opts = {}) => {
  const id = nextId();
  return `<svg ${NS} viewBox="-6 -158 1226 214" width="${width}" height="${Math.round(width * 214 / 1226)}"><defs>${paints(id)}</defs>
    ${iconAt(id, look, 0, -150, 200)}<g transform="translate(260 0)">${wordmarkBody(id, look, opts)}</g></svg>`;
};

// Icon centred above the wordmark.
const lockupV = (look, width, opts = {}) => {
  const id = nextId();
  return `<svg ${NS} viewBox="-6 -462 960 518" width="${width}" height="${Math.round(width * 518 / 960)}"><defs>${paints(id)}</defs>
    ${iconAt(id, look, 346, -454, 256)}${wordmarkBody(id, look, opts)}</svg>`;
};

// The g on its own tile, for avatars and places too small for the wordmark.
const gMarkSvg = (size, { tile = true, edition = "flat" } = {}) => {
  const id = nextId(), k = tile ? 1.25 : 1.05;
  const body = `<g transform="translate(${128 - 55 * k} ${128 + 29 * k}) scale(${k})">${gGlyph(id, "dark", { edition })}</g>`;
  return svg("0 0 256 256", size, size, (tile ? TILE : `<rect width="256" height="256" fill="${INK}"/>`) + body, id);
};

// ---- Logo files ----

const files = {
  "icon.svg": iconSvg(1024),
  "icon-small.svg": iconSmallSvg(32),
  "icon-one-colour.svg": iconMonoSvg(1024, LILAC, INK),
  "g-mark.svg": gMarkSvg(1024),
  "g-mark-shaded.svg": gMarkSvg(1024, { edition: "shaded" }),
  "wordmark-shaded-on-dark.svg": wordmarkSvg("dark", 960, { edition: "shaded" }),
  "wordmark-shaded-on-light.svg": wordmarkSvg("light", 960, { edition: "shaded" }),
  "logo-shaded-on-dark.svg": lockupH("dark", 1226, { edition: "shaded" }),
  "logo-shaded-on-light.svg": lockupH("light", 1226, { edition: "shaded" }),
  "wordmark-on-dark.svg": wordmarkSvg("dark", 960),
  "wordmark-on-light.svg": wordmarkSvg("light", 960),
  "wordmark-one-colour-on-dark.svg": wordmarkSvg("mono-dark", 960),
  "wordmark-one-colour-on-light.svg": wordmarkSvg("mono-light", 960),
  "logo-on-dark.svg": lockupH("dark", 1226),
  "logo-on-light.svg": lockupH("light", 1226),
  "logo-stacked-on-dark.svg": lockupV("dark", 960),
  "logo-stacked-on-light.svg": lockupV("light", 960),
};
for (const [name, body] of Object.entries(files)) writeFileSync(join(logos, name), body + "\n");

// ---- Promo images ----

const manrope = readFileSync(join(root, "src/styles/fonts/manrope-latin-wght-normal.woff2")).toString("base64");
const FONT = `@font-face { font-family: "Manrope"; font-weight: 200 800; src: url(data:font/woff2;base64,${manrope}) format("woff2"); }`;

const GAMES = "Genshin Impact, Honkai: Star Rail, Zenless Zone Zero, Wuthering Waves, and more";
const ABOUT = "A mod manager for gacha games. Browse GameBanana inside the app, install with one click, and switch skins per character.";

// The icon placed in px.
const iconAtPx = (left, top, size) => `<div class="at" style="left:${left}px;top:${top}px">${iconSvg(size)}</div>`;

const page = (w, h, body) => `<!doctype html><html><head><meta charset="utf-8"><style>${FONT}
  * { box-sizing: border-box; }
  html, body { margin: 0; }
  body { width: ${w}px; height: ${h}px; background: ${BG}; color: ${LILAC}; overflow: hidden; position: relative;
         font-family: "Manrope", "Segoe UI", sans-serif; -webkit-font-smoothing: antialiased; }
  .at { position: absolute; }
  p { margin: 0; }
  .about { color: #b3bbc9; font-weight: 500; }
  .games { color: #7c8598; font-weight: 500; }
</style></head><body>${body}</body></html>`;

const promos = [
  {
    file: "github-social-1280x640", w: 1280, h: 640, use: "GitHub social preview (repo Settings, Social preview). Also works as the link preview on Discord and X.",
    body: `${iconAtPx(870, 170, 300)}
      <div class="at" style="left:96px;top:176px;width:640px">${wordmarkSvg("dark", 540)}
        <p class="about" style="font-size:30px;line-height:1.45;margin-top:48px">${ABOUT}</p></div>
      <p class="at games" style="left:96px;bottom:60px;font-size:20px">${GAMES}</p>`,
  },
  {
    file: "x-header-1500x500", w: 1500, h: 500, use: "X header. The profile picture covers the bottom left, so the text sits above it.",
    body: `${iconAtPx(1140, 130, 240)}
      <div class="at" style="left:120px;top:130px">${wordmarkSvg("dark", 620)}
        <p class="about" style="font-size:30px;margin-top:36px">A mod manager for gacha games.</p></div>`,
  },
  {
    file: "discord-banner-960x540", w: 960, h: 540, use: "Discord server banner and invite background.",
    body: `${iconAtPx(650, 160, 220)}
      <div class="at" style="left:72px;top:150px;width:480px">${wordmarkSvg("dark", 440)}
        <p class="about" style="font-size:24px;line-height:1.45;margin-top:34px">Install mods from GameBanana with one click and switch skins per character.</p></div>`,
  },
  {
    file: "square-1080", w: 1080, h: 1080, use: "Square post for Reddit, Discord announcements and GameBanana.",
    body: `<div class="at" style="left:96px;top:96px">${iconSvg(280)}</div>
      <div class="at" style="left:96px;top:500px;width:888px">${wordmarkSvg("dark", 780)}
        <p class="about" style="font-size:38px;line-height:1.4;margin-top:56px">${ABOUT}</p></div>
      <p class="at games" style="left:96px;bottom:80px;font-size:24px">${GAMES}</p>`,
  },
  {
    file: "avatar-g-512", w: 512, h: 512, use: "Profile picture where it's cut to a circle (Discord, GameBanana, Reddit). The g stays inside the circle.",
    body: gMarkSvg(512, { tile: false }),
  },
  {
    file: "avatar-icon-512", w: 512, h: 512, use: "Profile picture where it stays square, and the app's store or download page.",
    body: `<div style="width:512px;height:512px;background:${BG}">${iconSvg(512)}</div>`,
  },
];

const chrome = [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  join(process.env.LOCALAPPDATA ?? "", "Google/Chrome/Application/chrome.exe"),
].find(existsSync);
if (!chrome) throw new Error("Chrome isn't installed");

const shoot = (html, png, w, h, clear = false) => {
  const r = spawnSync(chrome, ["--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
    ...(clear ? ["--default-background-color=00000000"] : []),
    "--allow-file-access-from-files", `--window-size=${w},${h}`, `--screenshot=${png}`, pathToFileURL(html).href],
    { stdio: "ignore" });
  if (r.status !== 0 || !existsSync(png)) throw new Error(`couldn't render ${html}`);
};

for (const p of promos) {
  const html = join(promo, p.file + ".html");
  writeFileSync(html, page(p.w, p.h, p.body));
  shoot(html, join(promo, p.file + ".png"), p.w, p.h);
}
for (const [name, size] of [["icon-1024", 1024], ["g-mark-1024", 1024]]) {
  const html = join(promo, name + ".html");
  const body = name.startsWith("icon") ? iconSvg(size) : gMarkSvg(size);
  writeFileSync(html, `<!doctype html><style>html,body{margin:0;background:transparent}</style>${body}`);
  shoot(html, join(promo, name + ".png"), size, size, true);
}

{
  const html = join(promo, "g-editions.html");
  writeFileSync(html, page(1200, 900, `
    <div class="at" style="left:60px;top:60px;width:520px;display:grid;justify-items:center;gap:36px">${gMarkSvg(260)}${wordmarkSvg("dark", 500)}<p class="games" style="font-size:22px">Flat</p></div>
    <div class="at" style="left:620px;top:60px;width:520px;display:grid;justify-items:center;gap:36px">${gMarkSvg(260, { edition: "shaded" })}${wordmarkSvg("dark", 500, { edition: "shaded" })}<p class="games" style="font-size:22px">Shaded</p></div>
    <div class="at" style="left:0;top:640px;width:1200px;height:260px;background:${PAPER}"></div>
    <div class="at" style="left:60px;top:700px">${wordmarkSvg("light", 500)}</div>
    <div class="at" style="left:640px;top:700px">${wordmarkSvg("light", 500, { edition: "shaded" })}</div>`));
  shoot(html, join(promo, "g-editions.png"), 1200, 900);
}

if (process.argv[2] === "try") {
  const shapes = JSON.parse(process.argv[3]);
  const html = join(promo, "try.html");
  writeFileSync(html, page(320 * shapes.length, 380, shapes.map((sh, i) => { const id = nextId();
    return `<div class="at" style="left:${i * 320 + 10}px;top:10px">${svg("0 0 256 256", 300, 300, `<rect x="8" y="8" width="240" height="240" rx="64" fill="#24212f"/>` + capsule(id, { shape: { ...ICON, ...sh } }), id)}<p class="games" style="font-size:18px">${JSON.stringify(sh)}</p></div>`; }).join("")));
  shoot(html, join(promo, "try.png"), 320 * shapes.length, 380);
  process.exit(0);
}

// ---- Brand sheet ----

const sizes = [256, 64, 48, 32, 24, 16];
const iconRow = sizes.map(s => `<figure>${s <= 32 ? iconSmallSvg(s) : iconSvg(s)}<figcaption>${s}</figcaption></figure>`).join("");

const swatch = (hex, name, use) => `<div class="sw"><div class="chip" style="background:${hex}"></div>
  <div><b>${name}</b> <code>${hex}</code><br><span class="dim">${use}</span></div></div>`;

const sheet = `<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>gachamod brand kit</title>
<style>${FONT}
  :root { --bg: #0c0e13; --panel: #13161d; --line: #232835; --text: #eef0f5; --dim: #b3bbc9; }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--bg); color: var(--text); font: 16px/1.55 "Manrope", "Segoe UI", sans-serif; }
  main { max-width: 1120px; margin: 0 auto; padding: 48px 16px 80px; }
  h1 { font-size: 26px; margin: 0 0 6px; }
  h2 { font-size: 19px; margin: 56px 0 6px; }
  p { margin: 0 0 12px; max-width: 72ch; }
  .dim { color: var(--dim); }
  code { font: 13px "JetBrains Mono", Consolas, monospace; color: #b3bbc9; }
  svg { display: block; max-width: 100%; height: auto; }
  .panel { border-radius: 16px; padding: 40px; margin-top: 14px; }
  .dark { background: ${INK}; }
  .light { background: ${PAPER}; }
  .row { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .row .panel { margin-top: 0; }
  .sizes { display: flex; flex-wrap: wrap; gap: 20px; align-items: end; }
  .sizes figure { margin: 0; display: grid; justify-items: center; gap: 6px; }
  .sizes svg { max-width: none; }
  figcaption { font-size: 12px; color: #888; }
  .bar { display: flex; gap: 20px; align-items: end; padding: 14px 20px; border-radius: 12px; margin-top: 10px; }
  .sw { display: flex; gap: 14px; align-items: center; }
  .chip { width: 56px; height: 56px; border-radius: 12px; border: 1px solid #ffffff22; flex: none; }
  .swatches { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: 18px; margin-top: 14px; }
  .dont { display: grid; grid-template-columns: repeat(auto-fill, minmax(320px, 1fr)); gap: 14px; margin-top: 14px; }
  .dont .panel { margin: 0; padding: 28px; }
  .dont p { margin: 12px 0 0; font-size: 14px; }
  .promo { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 22px; margin-top: 14px; }
  .promo figure { margin: 0; }
  .promo img { width: 100%; height: auto; border-radius: 10px; display: block; border: 1px solid var(--line); }
  .promo figcaption { font-size: 14px; color: var(--dim); margin-top: 8px; }
  .promo b { color: var(--text); font-weight: 600; }
  @media (max-width: 720px) { .row { grid-template-columns: 1fr; } .panel { padding: 24px; } }
</style></head><body><main>
  <h1>gachamod brand kit</h1>
  <p class="dim">The logo, the app icon and images for posting the app. Every file here is made by
  <code>design/brand/kit/build.mjs</code>, so change the drawing there and run it again.</p>

  <h2>Logo</h2>
  <p>The icon and the wordmark side by side. Use this one unless there isn't room.</p>
  <div class="panel dark">${lockupH("dark", 900)}</div>
  <div class="panel light">${lockupH("light", 900)}</div>

  <h2>Stacked and wordmark only</h2>
  <p>Stacked for square spaces. The wordmark alone when the icon is already on screen, like the app's own title bar.</p>
  <div class="row">
    <div class="panel dark">${lockupV("dark", 420)}</div>
    <div class="panel dark" style="display:grid;align-items:center">${wordmarkSvg("dark", 440)}</div>
  </div>

  <h2>The g</h2>
  <p>Every letter is drawn from one circle and one stroke width, so the wordmark is never typed in a font. The g's
  bowl is the capsule from the icon, with its lid tipped a little open. On its own it's the avatar and the mark for
  spaces too small for the full name.</p>
  <div class="row">
    <div class="panel dark" style="display:grid;place-items:center">${gMarkSvg(240)}</div>
    <div class="panel dark" style="display:grid;place-items:center">
      <svg ${NS} viewBox="-30 -170 200 240" width="240" height="288">
        <g stroke="#ffffff22" stroke-width="1.5"><path d="M-30 0 H170 M-30 -100 H170 M-30 -150 H170 M-30 50 H170"/></g>
        ${(() => { const id = nextId(); return `<defs>${paints(id)}</defs>${gGlyph(id, "dark")}`; })()}
        <g fill="#7c8598" font-size="11" font-family="Manrope"><text x="110" y="-4">baseline</text><text x="110" y="-104">x-height</text><text x="110" y="-154">ascender</text><text x="110" y="46">descender</text></g>
      </svg>
    </div>
  </div>

  <h2>Two editions of the g</h2>
  <p>Flat, with plain fills, is the one to use. Shaded, where the bowl and the stem share one gradient like the icon, is there for
  big prints next to the icon.</p>
  <div class="row">
    <div class="panel dark" style="display:grid;place-items:center;gap:28px">${gMarkSvg(200)}${wordmarkSvg("dark", 420)}<span class="dim">Flat</span></div>
    <div class="panel dark" style="display:grid;place-items:center;gap:28px">${gMarkSvg(200, { edition: "shaded" })}${wordmarkSvg("dark", 420, { edition: "shaded" })}<span class="dim">Shaded</span></div>
  </div>
  <div class="row" style="margin-top:14px">
    <div class="panel light">${wordmarkSvg("light", 420)}</div>
    <div class="panel light">${wordmarkSvg("light", 420, { edition: "shaded" })}</div>
  </div>

  <h2>App icon</h2>
  <p>The opened capsule. At 32 px and under it's drawn in four flat colours, without the sparkles, shading or shadow, which
  turn to noise that small. The title bar uses that drawing too.</p>
  <div class="bar" style="background:#202020"><div class="sizes">${iconRow}</div></div>
  <div class="bar" style="background:#f3f3f3"><div class="sizes">${iconRow}</div></div>

  <h2>One colour</h2>
  <p>For places that can't print gradients: stickers, embroidery, a single-colour watermark on a video.</p>
  <div class="row">
    <div class="panel dark">${lockupH("mono-dark", 440)}</div>
    <div class="panel light">${lockupH("mono-light", 440)}</div>
  </div>

  <h2>Colours</h2>
  <div class="swatches">
    ${swatch(BG, "Background", "Default's background, behind promo images")}
    ${swatch(INK, "Plate", "The icon's tile, letters on light")}
    ${swatch(LILAC, "White", "Letters on dark, the capsule's base")}
    ${swatch(PURPLE, "Purple", "The lid, and only the lid")}
    ${swatch("#aab0bd", "Base shade", "The base's edge, furthest from the light")}
    ${swatch("#b3bbc9", "Text", "Sentences next to the logo")}
  </div>

  <h2>Type</h2>
  <p>Text next to the logo is set in <b>Manrope</b>, the app's own font, at medium weight. Sentence case, no all-caps
  slogans.</p>

  <h2>Space and size</h2>
  <p>Keep a gap around the logo at least as tall as the a. Below 120 px wide the wordmark gets hard to read, so use the
  g or the icon instead.</p>

  <h2>Don't</h2>
  <div class="dont">
    <div><div class="panel dark">${wordmarkSvg("dark", 320, { tilt: true })}</div><p class="dim">Open the g's lid wide. It only tips a little in the word; the icon is where it opens.</p></div>
    <div><div class="panel dark">${wordmarkSvg("dark", 320, { letters: PURPLE })}</div><p class="dim">Colour the letters purple. Purple belongs to the lid.</p></div>
    <div><div class="panel dark">${wordmarkSvg("dark", 320, { height: 34 })}</div><p class="dim">Stretch or squash it.</p></div>
    <div><div class="panel light">${wordmarkSvg("dark", 320)}</div><p class="dim">Use the white version on a light background.</p></div>
  </div>

  <h2>Images for posting</h2>
  <div class="promo">
    ${promos.map(p => `<figure><img src="promo/${p.file}.png" alt="${p.file}"><figcaption><b>${p.w} × ${p.h}</b> ${p.use}<br><code>promo/${p.file}.png</code></figcaption></figure>`).join("")}
  </div>
</main></body></html>`;

const sheetHtml = join(here, "index.html");
writeFileSync(sheetHtml, sheet);
const sheetPng = join(promo, "brand-sheet.png");
shoot(sheetHtml, sheetPng, 1120, 9000);
spawnSync("python", ["-c", `
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
w, h = im.size
bg = im.getpixel((2, h - 2))
px = im.load()
y = h - 1
while y > 0 and all(px[x, y] == bg for x in range(0, w, 4)): y -= 1
im.crop((0, 0, w, min(h, y + 60))).save(sys.argv[1])
`, sheetPng], { stdio: "inherit" });

console.log(`logos: ${Object.keys(files).length}, promo images: ${promos.length + 2}, sheet: ${sheetHtml}`);

// ---- The app: icons, design/brand/icon.*, installer images ----

if (process.argv[2] === "app") {
  const tmp = join(here, "app");
  rmSync(tmp, { recursive: true, force: true });
  mkdirSync(tmp, { recursive: true });
  const render = (name, body, w, h = w, clear = true, css = "background:transparent") => {
    const html = join(tmp, name + ".html"), png = join(tmp, name + ".png");
    writeFileSync(html, `<!doctype html><html><head><meta charset="utf-8"><style>${FONT} html,body{margin:0;${css};width:${w}px;height:${h}px;overflow:hidden;position:relative}</style></head><body>${body}</body></html>`);
    shoot(html, png, w, h, clear);
    return png;
  };
  const py = (code, ...args) => {
    const r = spawnSync("python", ["-c", code, ...args], { stdio: "inherit" });
    if (r.status !== 0) throw new Error("python failed");
  };

  // Every size is drawn on its own: the full capsule from 48 px, the plain two shapes below that.
  const big = render("icon-1024", iconSvg(1024), 1024);
  const full = Object.fromEntries([44, 48, 64, 128, 256].map(s => [s, render(`full-${s}`, iconSvg(s), s)]));
  const small = Object.fromEntries([16, 24, 30, 32].map(s => [s, render(`small-${s}`, iconSmallSvg(s), s)]));

  copyFileSync(big, join(here, "../icon-1024.png"));
  writeFileSync(join(here, "../icon.svg"), iconSvg(1024) + "\n");

  // Tauri's set from the 1024 drawing, then the sizes under 48 and the .ico from the per-size drawings.
  const gen = join(tmp, "tauri");
  const r = spawnSync(process.execPath, [join(root, "node_modules/@tauri-apps/cli/tauri.js"), "icon", big, "-o", gen], { cwd: root, stdio: "inherit" });
  if (r.status !== 0) throw new Error("tauri icon failed");
  const icons = join(root, "src-tauri/icons");
  for (const name of readdirSync(icons)) {
    if (name === "quickstart.ico" || name === "icon.ico") continue;
    if (existsSync(join(gen, name))) copyFileSync(join(gen, name), join(icons, name));
  }
  copyFileSync(small[32], join(icons, "32x32.png"));
  copyFileSync(small[30], join(icons, "Square30x30Logo.png"));
  copyFileSync(full[44], join(icons, "Square44x44Logo.png"));
  py(`
import sys
from PIL import Image
paths = sys.argv[2:]
imgs = [Image.open(p).convert("RGBA") for p in paths]
imgs.sort(key=lambda i: -i.size[0])
imgs[0].save(sys.argv[1], format="ICO", sizes=[i.size for i in imgs], append_images=imgs[1:])
`, join(icons, "icon.ico"), small[16], small[24], small[32], full[48], full[64], full[128], full[256]);

  // NSIS: the header strip (white) and the welcome sidebar (Default's dark grey). Only the mark has colour.
  const header = render("header", `
    <div style="position:absolute;left:8px;top:8px">${iconSvg(41)}</div>
    <div style="position:absolute;left:56px;top:18px">${wordmarkSvg("light", 88, { letters: "#1c1c1f" })}</div>`, 150, 57, false, "background:#ffffff");
  const sidebar = render("sidebar", `
    <div style="position:absolute;left:44px;top:86px">${iconSvg(76)}</div>
    <div style="position:absolute;left:22px;top:190px">${wordmarkSvg("dark", 120, { letters: "#e4e4e7" })}</div>`, 164, 314, false, "background:#101012");
  py(`
import sys
from PIL import Image
for src, dst in zip(sys.argv[1::2], sys.argv[2::2]):
    Image.open(src).convert("RGB").save(dst, format="BMP")
`, header, join(root, "src-tauri/windows/header.bmp"), sidebar, join(root, "src-tauri/windows/sidebar.bmp"));

  rmSync(gen, { recursive: true, force: true });

  // Title bar marks for the CSS: Default's, and the Zenless and Star Rail themes' own-coloured copies.
  const uri = (x) => `url("data:image/svg+xml,${x.replace(/</g, "%3C").replace(/>/g, "%3E").replace(/#/g, "%23").replace(/"/g, "'")}")`;
  const mark = (plate, c) => uri(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256'>${plate}${flatCapsule(c, "'")}</svg>`);
  writeFileSync(join(tmp, "marks.css"), [
    // Default draws the lid separately (shell.css .brand-mark::before) so it can take the game's colour
    `default: ${uri(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256'><rect x='8' y='8' width='240' height='240' rx='64' fill='${INK}'/>${flatCapsule(FLAT, "'").replace(/<path[^>]*fill='[^']*'\/>(<path[^>]*\/>)?$/, "")}</svg>`)}`,
    `default-lid: ${uri(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256'><path d='${opened({ ...ICON, N: 18 }).lid}'/></svg>`)}`,
    `default-lid-in: ${uri(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 256 256'><path d='${opened({ ...ICON, N: 18 }).inner}' fill='#000' fill-opacity='.32'/></svg>`)}`,
    `zzz: ${mark(`<rect x='10' y='10' width='236' height='236' rx='64' fill='#0a0a0a' stroke='#5c5c5c' stroke-width='10'/>`, { base: "#fff", mouth: "#8a8a8a", lid: "#ff7a1c", lidIn: "#b34f0a" })}`,
    `hsr: ${mark(`<circle cx='128' cy='128' r='118' fill='#17171a' stroke='#e0be78' stroke-width='8'/>`, { base: "#f4f4f4", mouth: "#8f8f8f", lid: "#e0be78", lidIn: "#9c7f43" })}`,
  ].join("\n\n") + "\n");
  console.log("app icons, design/brand/icon.*, and installer images written");
}
