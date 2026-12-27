// Draws one cover from its game and edition (looks and words below), out of the parts of the app covers-app.mjs took and
// the things covers-gl.js draws. Sets window.ready once it's all in. covers.mjs takes the pictures.
import { paint } from "./covers-gl.js";

/** Each game's colours. field: the one bright colour, with `ink` on it. air: what the lid's colour stands out from. deep: the dark one. lid: the capsule's. page: the
 *  ground of the game's look in the app, with what's written on it. land: the scenery (covers-gl.js). */
export const LOOK = {
  sp: { air: "#3f7f8c", field: "#e6c36a", ink: "#16130d", hot: "#7a2320", deep: "#0f1a1c", lid: "#e2bb62", page: "#17191a", on: "#f0e9d6",
    land: ["city", { top: "#1d3a4a", low: "#c98f63", sun: "#ffcf9a", near: "#1a262c", far: "#46464a", at: [.35, .12], seed: 4 }] },
  gi: { air: "#4a95dc", field: "#6db3e6", ink: "#13233f", hot: "#ffffff", deep: "#16294d", lid: "#efc869", page: "#efe6d6", on: "#3a4357",
    land: ["land", { top: "#2f7fd6", low: "#cfeaf2", sun: "#fff0c2", near: "#4f8f3c", far: "#9a9a86", at: [.35, .3], seed: 21 }] },
  zzz: { air: "#5d5f69", field: "#ff8410", ink: "#0d0b0c", hot: "#ffffff", deep: "#120c08", lid: "#ff8a10", page: "#0f0f0f", on: "#ffffff",
    land: ["city", { top: "#20264e", low: "#f08a4a", sun: "#ffbe78", near: "#1e1c26", far: "#514650", at: [-.2, .1], seed: 9 }] },
  hsr: { air: "#c89a55", field: "#a896ff", ink: "#110c2c", hot: "#ffffff", deep: "#0d0f26", lid: "#a48dff", page: "#141733", on: "#f1eefc",
    land: ["land", { top: "#0c0f34", low: "#7a63d8", sun: "#ffd9a0", near: "#3a3f7c", far: "#7f7bb8", at: [.4, .32], seed: 33 }] },
  ww: { air: "#c0a058", field: "#56cfbe", ink: "#04201c", hot: "#ffffff", deep: "#0b1719", lid: "#46c2b2", page: "#0e1217", on: "#f1efe6",
    land: ["land", { top: "#2a6189", low: "#f0d4bc", sun: "#ffdcb4", near: "#3d6b60", far: "#8a8f98", at: [-.1, .24], seed: 12 }] },
  ef: { air: "#747a80", field: "#f4e33c", ink: "#121207", hot: "#c63c12", deep: "#15150f", lid: "#f2e14b", page: "#dfe0de", on: "#17170f",
    land: ["land", { top: "#6c8797", low: "#efe4d6", sun: "#fff0d8", near: "#5e605c", far: "#93918c", at: [.2, .2], seed: 47 }] },
  nte: { air: "#2c86a3", field: "#ff5a9a", ink: "#22060f", hot: "#ffffff", deep: "#17090f", lid: "#fe478f", page: "#151416", on: "#ffffff",
    land: ["city", { top: "#171038", low: "#e0508e", sun: "#7fe6ff", near: "#19162a", far: "#4d3a5c", at: [.25, .1], seed: 14 }] },
  hi3: { air: "#e0874a", field: "#5cc8f7", ink: "#062233", hot: "#ffffff", deep: "#0b1524", lid: "#59c3f5", page: "#111a26", on: "#f2f8fc",
    land: ["city", { top: "#1b4f8a", low: "#d6e8f0", sun: "#fff4d8", near: "#33485c", far: "#8ba3b4", at: [.2, .3], seed: 5 }] },
  pgr: { air: "#5b6675", field: "#f2554c", ink: "#1d0605", hot: "#ffffff", deep: "#170a0b", lid: "#f0554e", page: "#17171a", on: "#ffffff",
    land: ["city", { top: "#3a1a22", low: "#d98a72", sun: "#ff8d74", near: "#211a1e", far: "#5a4a4c", at: [.2, .12], seed: 18 }] },
  p5x: { air: "#4a4c55", field: "#ff3b45", ink: "#1a0204", hot: "#ffffff", deep: "#160506", lid: "#ff3b45", page: "#17171a", on: "#ffffff",
    land: ["city", { top: "#260810", low: "#c22a34", sun: "#ffd7a0", near: "#170c10", far: "#4a2026", at: [-.2, .12], seed: 25 }] },
  gf2: { air: "#3f7168", field: "#f0a33a", ink: "#1b1003", hot: "#ffffff", deep: "#141210", lid: "#f0a33a", page: "#17171a", on: "#ffffff",
    land: ["land", { top: "#5f8dac", low: "#f4d6bb", sun: "#ffdcb4", near: "#7c6650", far: "#9a8a80", at: [.3, .2], seed: 55 }] },
  idv: { air: "#64527a", field: "#cdb985", ink: "#1a140a", hot: "#7a2a1c", deep: "#141210", lid: "#cdb985", page: "#17171a", on: "#ffffff",
    land: ["land", { top: "#1b1d36", low: "#7d6f92", sun: "#f0e0cc", near: "#2e2b3c", far: "#5a5268", at: [.2, .25], seed: 61 }] },
  ss: { air: "#6fc0a0", field: "#7fb7ff", ink: "#07162c", hot: "#ffffff", deep: "#0c1628", lid: "#7fb7ff", page: "#17171a", on: "#ffffff",
    land: ["land", { top: "#3f7fe0", low: "#e6f0ff", sun: "#fff2cc", near: "#5a9a5c", far: "#9aa69c", at: [.3, .3], seed: 72 }] },
};
const NAME = { sp: "Silver Palace", gi: "Genshin Impact", zzz: "Zenless Zone Zero", hsr: "Star Rail", ww: "Wuthering Waves", ef: "Endfield", nte: "Neverness to Everness", hi3: "Honkai Impact 3rd", pgr: "Punishing: Gray Raven", p5x: "Persona 5 X", gf2: "Girls' Frontline 2", idv: "Identity V", ss: "Stella Sora" };
/** The games whose look in the app is gachamod's own, so nothing here says it looks like the game. */
const PLAIN = { pgr: ["Gray", "Raven", "mods"], p5x: ["Phantom", "X", "mods"], gf2: ["Girls'", "Frontline", "2 mods"], idv: ["Identity", "V", "mods"], ss: ["Stella", "Sora", "mods"] };

const h = (tag, cls, ...inside) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(...inside); return e; };
const put = (e, style) => { Object.assign(e.style, Object.fromEntries(Object.entries(style).map(([k, v]) => [k, typeof v === "number" && k !== "zIndex" ? `${v}px` : v]))); return e; };
const title = (...rows) => h("h1", "t", ...rows.map((r) => (typeof r === "string" ? h("span", "", r) : r)));
const parts = await (await fetch("captures/covers/index.json")).json();

/** A part of the app: a window or a cut-out, `scale` times its size, showing from `from` on in a box of `size`. */
async function app(part, { at, size, scale, from = [0, 0], cls = "app" }) {
  const row = parts[part];
  if (!row) throw new Error(`no capture called ${part}: node docs/brand/covers.mjs capture ${part.split("-")[0]}`);
  const img = new Image(); img.src = `captures/covers/${row.file}`; await img.decode();
  const inside = put(h("div", "in", img), { width: row.size[0], height: row.size[1], transform: `scale(${scale}) translate(${-from[0]}px, ${-from[1]}px)` });
  inside.dataset.part = part;
  return put(h("div", cls, inside), { ...(at ? { left: at[0], top: at[1] } : {}), width: size?.[0] ?? row.size[0] * scale, height: size?.[1] ?? row.size[1] * scale });
}

/** The mark (site/src/capsule.svg) with its lid in the game's colour. */
let marks = 0;
async function mark(lid) {
  const n = ++marks, svg = new DOMParser().parseFromString((await (await fetch("../../site/src/capsule.svg")).text()).replaceAll("cap-", `cap${n}-`), "image/svg+xml").documentElement;
  const stops = (id, colors) => svg.querySelectorAll(`#cap${n}-${id} stop`).forEach((s, i) => s.setAttribute("style", `stop-color: ${colors[i]}`));
  stops("lid", [`color-mix(in srgb, ${lid} 90%, white)`, `color-mix(in srgb, ${lid} 90%, black)`]);
  stops("lidin", [`color-mix(in srgb, ${lid} 48%, #0a0620)`, `color-mix(in srgb, ${lid} 66%, #0a0620)`]);
  svg.removeAttribute("width"); svg.removeAttribute("height");
  return svg;
}
const name = async (lid, cls = "name") => h("p", cls, await mark(lid), "gachamod");
/** The lid's colour where the mark stands on the game's bright colour, which is the lid's own. */
const onField = (c) => (c.hot === "#ffffff" ? c.deep : c.hot);
const grain = (strength = .5) => { const c = Object.assign(h("canvas", "grain"), { width: 1600, height: 900 }), x = c.getContext("2d"), d = x.createImageData(1600, 900); let s = 7;
  for (let i = 0; i < d.data.length; i += 4) { s = (s * 1103515245 + 12345) & 0x7fffffff; const v = 128 + ((s >> 16) % 61) - 30; d.data[i] = d.data[i + 1] = d.data[i + 2] = v; d.data[i + 3] = 255; } x.putImageData(d, 0, 0); c.style.opacity = strength; return c; };

/** Letters for the keys: a cell each, 3 across. */
function letters(words) {
  const c = Object.assign(document.createElement("canvas"), { width: 1536, height: 512 }), x = c.getContext("2d");
  x.textAlign = "center"; x.textBaseline = "alphabetic"; x.fillStyle = "#fff"; x.fontStretch = "semi-condensed";
  words.forEach((w, i) => { let size = 400; do { size -= 6; x.font = `760 ${size}px "Science Gothic"`; } while (x.measureText(w).width > 440); const m = x.measureText(w); x.fillText(w, i * 512 + 256, 256 + (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2); });
  return c;
}

/** Edition g's ground. crop: the part of the scene it shows [left, top, width], in shares of it, next to the figure where there is
 *  one. land: drawn scenery instead (covers-gl.js). bright, sat, con: its colours after the blur. tint: the dark, rich colour the
 *  middle sinks into, so the white name stands out on bright scenes too. light: what shines behind the logo. */
const SCENE = {
  sp: { crop: [0, 0, .62], bright: .84, sat: 3, con: 1.3, tint: "#4a1070", light: "#ff8a2e" },
  gi: { crop: [0, .05, .42], sat: 1.7, tint: "#086a5a", light: "#1496cc" },
  zzz: { crop: [.06, 0, .87], bright: 1.1, sat: 1.8, tint: "#6a2a0a", light: "#ff5a1a" },
  nte: { crop: [0, 0, .62], sat: 2.2, tint: "#3a1048", light: "#ff3f96" },
  hsr: { crop: [.05, 0, .87], bright: 1.15, sat: 1.6, tint: "#2a1070", light: "#dc5ad6" },
  ww: { crop: [0, 0, .95], sat: 1.7, tint: "#5a1030", light: "#ff7a5a" },
  ef: { crop: [.02, .02, .94], bright: 1.35, sat: 2.1, tint: "#5a3600", light: "#dc9a00" },
  hi3: { crop: [0, .05, .9], tint: "#10246a", light: "#42b0ea" },
  pgr: { crop: [0, .05, 1], tint: "#4a0818", light: "#ff4a3c" },
  p5x: { crop: [.62, .05, .38], sat: 2.1, tint: "#50040f", light: "#ff2a3a" },
  gf2: { crop: [.1, .05, .8], bright: 1.15, sat: 2.7, tint: "#4a2010", light: "#ff9a3a" },
  idv: { land: ["land", { top: "#2a1a6a", low: "#c06a9a", sun: "#ffd9a0", near: "#3a2a5a", far: "#7a5a8a", at: [.2, .25], seed: 61 }], bright: .9, sat: 2.2, con: 1.25, tint: "#3a1060", light: "#e07f2e" },
  ss: { crop: [0, .12, .42], bright: 1.1, sat: 2.1, tint: "#0a3a8a", light: "#3fa4ff" },
};

const EDITIONS = {
  /** The mark and the name, large, in front of a place in the game: only its light and colours are left. */
  async g(game, c) {
    // the scene is larger than the cover, so the blur has nothing pale to pull in from outside
    const { crop: [x, y, w] = [], land, bright = .95, sat = 1.65, con = 1.12, tint, light } = SCENE[game], over = 180, box = { at: [-over, -over], size: [1600 + 2 * over, 900 + 2 * over] };
    let scene;
    if (land) scene = put(await paint(land[0], 980, 630, land[1], 1), { left: -over, top: -over, width: `${box.size[0]}px`, height: `${box.size[1]}px` });
    else {
      const [wide, tall] = parts[`${game}-scene`].size, scale = box.size[0] / (w * wide);
      if (box.size[1] / scale > tall * (1 - y) + 1) throw new Error(`the scene ends above the cover's bottom: a narrower crop than ${w}`);
      scene = await app(`${game}-scene`, { ...box, scale, from: [x * wide, y * tall] });
    }
    scene.style.filter = `blur(52px) brightness(${bright}) saturate(${sat}) contrast(${con})`;
    const all = [scene, h("i", "dark"), h("i", "light"), grain(.07), await name(c.lid)];
    for (const e of all) { e.style.setProperty("--tint", tint); e.style.setProperty("--light", light); }
    return all;
  },
  /** The app's window in the game's look, with the owner's line. */
  async a(game, c) {
    const floor = h("div", "floor", await app(`${game}-win`, { scale: game === "ss" ? 1.72 : 1.37 }));
    return [floor, title(...(PLAIN[game] ?? ["Looks", "just like", "your", "game!"])), await name(c.lid)];
  },
  /** The capsule as a big thing, mods coming out of it. */
  async b(game, c) {
    const set = { lid: c.lid, bounce: c.air, open: 1.3, turn: .6, tilt: .3 };
    const box = { left: 636, top: 26, width: 1000, height: 1000 };
    const back = put(await paint("capsule", 1000, 1000, { ...set, part: 0 }), { ...box, zIndex: 1 }), front = put(await paint("capsule", 1000, 1000, { ...set, part: 1 }), { ...box, zIndex: 4 });
    const cards = await Promise.all([1, 2, 3].filter((n) => parts[`${game}-card-${n}`]).map((n) => app(`${game}-card-${n}`, { scale: n === 1 ? 2.36 : 2.2, cls: "app mod" })));
    // a hand of cards out of the bowl: they all turn round a point inside it
    (cards.length > 2 ? [[1, 3, 34], [-33, 2, 10], [33, 2, 6]] : [[14, 3, 40], [-20, 2, 14]]).forEach(([turn, zIndex, down], i) => { const [w, tall] = [cards[i].style.width, cards[i].style.height].map(parseFloat); put(cards[i], { left: 1160 - w / 2, top: 690 - tall + down, zIndex, rotate: `${turn}deg`, transformOrigin: `50% ${tall - down}px` }); });
    return [back, ...cards, front, title("Mod", "manager"), put(await name(c.lid), {})];
  },
  /** The same page of the app in five games' looks, cut from one window. */
  async c(game, c) {
    const others = { gi: ["zzz", "hsr", "ef"], zzz: ["gi", "hsr", "ef"], ef: ["zzz", "gi", "hsr"] }[game] ?? ["gi", "zzz", "ef"];
    const cuts = [0, 664, 968, 1272, 1760], lean = 36, out = []; // a cut runs between two mods: every look has a whole one
    for (const [i, g] of [game, ...others].entries()) {
      const s = await app(`${g}-win`, { at: [0, 0], size: [1600, 900], scale: 1.62, from: [8, g === "ss" ? 62 : 160], cls: "app cut" }); // two mods on that page: more of its top
      const [l, r] = [cuts[i] + (i ? 5 : -200), cuts[i + 1] - 5];
      s.style.clipPath = `polygon(${l + lean}px 0, ${r + lean}px 0, ${r - lean}px 700px, ${l - lean}px 700px)`;
      out.push(s);
    }
    return [...out, h("div", "bar"), h("div", "mark", await mark(onField(c))), title("Mods for gacha games")];
  },
  /** Only the owner's line, as large as it goes. */
  async d(game, c) {
    const t = title("The last", h("span", "hot", "mod manager"), "you'll ever", h("span", "last", "need"));
    t.append(await mark(onField(c)));
    return [t];
  },
  /** The menu over the game, and its key. Where the game has no such menu, the second profile and its hotkey. */
  async e(game, c) {
    const menu = parts[`${game}-menu`], [kind, land] = c.land;
    const scene = put(await paint(kind, 820, 470, land, 1), { width: "1640px", height: "940px" }); scene.className = "land";
    const set = { bounce: c.field, face: c.field, dark: "#26262c", legend: c.ink, darkLegend: "#f4f1ea", turn: .42, tilt: .92 };
    const keys = menu ? put(await paint("keys", 900, 640, { ...set, caps: [[0, .5, 1], [0, 0, 0], [0, 0, 0]], count: 1, zoom: .222, press: 0, letters: letters(["F7"]) }), { left: -80, top: 396 })
      : put(await paint("keys", 860, 560, { ...set, turn: .24, caps: [[-1.16, .56, 0], [0, .5, 0], [1.1, .5, 1]], count: 3, zoom: .33, press: 0, letters: letters(["Ctrl", "Alt", "2"]) }), { left: 20, top: 420, maskImage: "linear-gradient(90deg, transparent, #000 2.6%, #000 94.6%, transparent 99.6%)" }); // the shadow ends inside its picture
    keys.className = "keys";
    return [scene, h("div", "shade"), await app(menu ? `${game}-menu` : `${game}-setups`, { at: [818, 84], size: [1100, 1000], scale: menu ? 1.5 : 2, from: menu ? [0, 0] : [game === "nte" ? 604 : 598, 42] }), title(...(menu ? ["Swap", "skins", "mid-game"] : ["Swap", "whole", "setups"])), keys, grain(.22)];
  },
  /** The app's own button for bringing everything over, as large as it goes. */
  async f(game) {
    const row = parts[`${game}-button`], scale = Math.min(1440 / row.size[0], 300 / row.size[1]);
    const b = await app(`${game}-button`, { scale, cls: "app press" });
    put(b, { left: (1600 - row.size[0] * scale) / 2, top: 620 - row.size[1] * scale * .5 + 80 });
    if (PLAIN[game]) return [title("One click import", "for all mod managers"), b, h("i", "plain")];
    const ground = new Image(); ground.src = `captures/covers/${parts[`${game}-page`].file}`; await ground.decode(); ground.className = "ground";
    return [ground, title("One click import", "for all mod managers"), b];
  },
};

/** Makes a row as wide as `width` by its letters' width alone, and smaller only when the narrowest letters are too wide. */
function widen(span, width, from = 50, to = 200) {
  span.style.fontStretch = `${from}%`;
  const least = span.getBoundingClientRect().width;
  if (least > width) { span.style.fontSize = `${parseFloat(getComputedStyle(span).fontSize) * width / least - .5}px`; return; }
  for (let i = 0; i < 18; i++) { const m = (from + to) / 2; span.style.fontStretch = `${m}%`; if (span.getBoundingClientRect().width > width) to = m; else from = m; }
}

async function draw(id) {
  const [edition, game] = id.split("-"), c = LOOK[game];
  await document.fonts.load('760 90px "Science Gothic"', "F7gacha"); await document.fonts.ready;
  const box = h("div", `cover ${edition}`, ...await EDITIONS[edition](game, c));
  for (const [k, v] of Object.entries({ air: c.air, field: c.field, ink: c.ink, deep: c.deep, lid: c.lid, hot: c.hot, page: c.page, "on-page": c.on })) box.style.setProperty(`--${k}`, v);
  if (box.querySelector(".plain")) { box.querySelector(".plain").remove(); box.classList.add("plain"); }
  document.body.replaceChildren(box);
  await document.fonts.ready;
  if (edition === "g") { // the logo's width is the same on every game, and its ink stands in the middle
    const n = box.querySelector(".name"), size = parseFloat(getComputedStyle(n).fontSize);
    n.style.fontSize = `${size * 1120 / n.getBoundingClientRect().width}px`;
    const r = n.getBoundingClientRect(); put(n, { left: 800 - r.width / 2, top: 450 - r.height / 2 });
  }
  if (edition === "f") for (const r of box.querySelectorAll(".t span")) widen(r, 1440);
  if (edition === "c") widen(box.querySelector(".t span"), 1292);
  if (edition === "d") { for (const r of box.querySelectorAll(".t span")) widen(r, r.className === "last" ? 1232 : 1476, 56); }
  // a row that would reach the app's window gets narrower letters
  if (edition === "a") for (const r of box.querySelectorAll(".t span")) if (r.getBoundingClientRect().width > 616) widen(r, 616);
  // every row of type inside the picture, and none on the app
  for (const s of box.querySelectorAll(".t span")) { const r = s.getBoundingClientRect(); if (r.left < 24 || r.right > 1576 || r.top < -30 || r.bottom > 930) throw new Error(`"${s.textContent}" runs off the cover (${Math.round(r.left)} to ${Math.round(r.right)})`);
    if ("ae".includes(edition)) { const q = box.querySelector(".app").getBoundingClientRect(); if (r.right + 8 > q.left && r.bottom > q.top) throw new Error(`"${s.textContent}" touches the app (${Math.round(r.right)} against ${Math.round(q.left)})`); } }
}

/** Where each mod the app's parts show ends up on the cover: [{ id, box }], cut to the cover and to its part. */
window.seen = () => [...document.querySelectorAll(".in")].flatMap((inside) => {
  const cover = document.querySelector(".cover").getBoundingClientRect(), frame = inside.parentElement.getBoundingClientRect();
  return parts[inside.dataset.part].seen.map(({ id, box: [x, y, w, hh] }) => {
    const m = put(h("i"), { position: "absolute", left: x, top: y, width: w, height: hh }); inside.append(m); const r = m.getBoundingClientRect(); m.remove();
    const l = Math.max(r.left, frame.left, cover.left), t = Math.max(r.top, frame.top, cover.top), right = Math.min(r.right, frame.right, cover.right), b = Math.min(r.bottom, frame.bottom, cover.bottom);
    return { id, part: inside.dataset.part, box: [l, t, right - l, b - t].map(Math.round) };
  }).filter(({ box }) => box[2] > 3 && box[3] > 3);
});

const id = new URLSearchParams(location.search).get("cover");
if (id) draw(id).then(() => { window.ready = true; }, (e) => { window.ready = String(e.stack ?? e); });
else if (location.search !== "?blank") document.body.append(...Object.keys(LOOK).flatMap((g) => Object.keys(EDITIONS).map((e) => put(h("a", "", Object.assign(document.createElement("img"), { src: `covers/${e}/${g}.jpg`, width: 400, height: 225, alt: `${e}-${g}` })), { display: "inline-block", margin: "8px" }))));
