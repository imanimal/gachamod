// The parts of the app the covers (covers.mjs) are made from, taken from the browser demo with site/scripts/demo.mjs: the
// same games, library and picked mods as the website, so every mod is fully dressed and known to credits.mjs. Saves
// captures/covers/<game>-<part>.png|webp and index.json there: its size, and whose mods can be seen where (shown.mjs).
//
//   win      Browse in the game's look, a 1000x640 window
//   card-N   one mod card on its own, cut out
//   menu     the menu over the game (F7), cut out: what's behind it shows through
//   button   "Bring in everything" (Settings, Mods from other managers), cut out
//   page     an empty page of the app: only its background, right of the sidebar and under the title bar
//   setups   Profiles with their hotkeys, for the games without that menu
//   scene    not the app: a player's picture of the game, from a mod's page (SCENES). Edition g blurs it
//
// Not run on its own: covers.mjs calls take(). Needs DEMO set to a dev server before it's imported.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { APP, GAMES, js, launch, openApp, settle, sleep } from "../../site/scripts/demo.mjs";
import { look } from "./shown.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
export const CAPTURES = join(HERE, "captures/covers");
const INDEX = join(CAPTURES, "index.json");
/** Chrome draws in software: nothing here touches the graphics card. */
export const SOFT = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-gpu-rasterization", "--disable-gpu-watchdog"];

// the games the website doesn't show, set up as in capture.mjs
const more = [
  { id: "hi3", gb: 10349, who: "Raiden Mei", scenario: { hi3: true }, dir: "D:\\Games\\Honkai Impact 3rd Game", importer: "HIMI", library: [628928, 523829, 638839, 573902, 676670, -568448],
    second: { name: "Abyss", description: "Mei with horns", icon: "icon:flame", color: "#59c3f5" }, banners: [628928, 573902] },
  { id: "pgr", gb: 19942, dir: "D:\\Games\\Punishing Gray Raven", library: [723459, 733648, 729620, 751235, -714795],
    second: { name: "Devil hunters", description: "Dante and Vergil", icon: "icon:sword", color: "#e8433d" }, banners: [723459, 729620] },
  { id: "p5x", gb: 20149, dir: "D:\\Games\\P5X", library: [647337, 694217, 731732, 720533, -621171],
    second: { name: "Velvet Room", description: "Blue for everyone", icon: "icon:moon", color: "#3d6fb6" }, banners: [688927, 647337] },
  { id: "gf2", gb: 19494, dir: "D:\\Games\\GF2Exilium", library: [583287, 565873, 567049, 566400, -566549],
    second: { name: "Recolors", description: "New paint, same squad", icon: "icon:star", color: "#3aa7a3" }, banners: [583287, 567049] },
  { id: "idv", gb: 19670, dir: "D:\\Games\\Identity V", library: [574673, 576458, 610387, 618870, -575924],
    second: { name: "Hunters", description: "Joker and Mary", icon: "icon:flame", color: "#b9a77a" }, banners: [618870, 576458] },
  { id: "ss", gb: 23629, dir: "D:\\Games\\Stella Sora", library: [741898],
    second: { name: "Swords", description: "Chitose only", icon: "icon:sword", color: "#7fb7ff" }, banners: [741898, 736093] },
];
for (const g of more) if (!GAMES.some((x) => x.id === g.id)) GAMES.push(g);

/** Picked mods the covers leave out: their pages say no to reuse, or ask first (work/build/brand/credits-handoff.md). */
export const NOT_HERE = [527379, 532975, 756869, 689529, 582670, 650697, 574676, 574682, 599949, 556313, 568616, 679566, 583065, 420426, 610601, 667869, 568448, 572343, 724426];
const PICKED = JSON.parse(readFileSync(join(HERE, "mods.json"), "utf8"));
for (const g of GAMES) {
  g.library = g.library.filter((id) => !NOT_HERE.includes(Math.abs(id)));
  if (g.id === "ww") g.library = [596145, ...g.library.filter((id) => Math.abs(id) !== 596145)];
  // the only picture of this one is of its bodies without the heads
  if (g.id === "ef") g.library = g.library.filter((id) => Math.abs(id) !== 652445);
  g.banners = g.banners.map((id) => (NOT_HERE.includes(id) ? g.library[0] : id));
}
/** Where the character with the most skins has two, a narrower menu puts them under each other and fills its height. */
const NARROW = ["sp", "ef", "hi3"];
/** The games without a look of their own in the app. Their cards are see-through, and get the app's ground behind them. */
const PLAIN = ["pgr", "p5x", "gf2", "idv", "ss"];
/** The games with the menu over the game (F7). In the others mods only change when the game starts. */
export const MENU = ["gi", "zzz", "hsr", "ww", "ef", "hi3", "sp"];
/** The parts of the app a game's covers need. */
export const partsOf = (id) => ["win", ...(CARDS[id] ?? []).map((_, i) => `card-${i + 1}`), "button", "page", MENU.includes(id) ? "menu" : "setups"];

/** The mods whose cards stand on their own, by GameBanana id: the middle one, then the left one, of which its left half shows, and
 *  the right one, of which its right half shows. */
export const CARDS = {
  sp: [758581, 760919, 761490], gi: [482033, 449850, 500837], zzz: [565408, 584629, 572582],
  nte: [681278, 677121, 756873], hsr: [537940, 550198, 698664], ww: [592726, 623652, 735544], ef: [655397, 653023, 691126], hi3: [628928, 676670, 638839],
  pgr: [722843, 729620, 751235], p5x: [647337, 694217, 731732], gf2: [562210, 567049, 566400], idv: [598117, 576458, 576426], ss: [741898, 736093],
};

/** The picture behind the logo in edition g, by mod and its place on the mod's page: a place in the game with strong light and
 *  the game's own colours. Its credit is the mod's. Identity V has none like that: covers.js draws one. */
export const SCENES = {
  sp: [760919, 2], gi: [484680, 10], zzz: [612616, 11], nte: [685300, 1], hsr: [605291, 4], ww: [597973, 14], ef: [656548, 0], hi3: [638839, 5],
  pgr: [722210, 0], p5x: [694220, 6], gf2: [566400, 1], ss: [736093, 0],
};

/** Mods without a person in them stay out of the pictures of Browse too: the rest is what a cover is for. */
const THINGS = [760760, 761445, 757630, 761715, 740826, 735448, 656548, 624387, 602403, 576112, 748753, 757239, 751682];
/** Pictures too full of writing to read small. */
const BUSY = [545024, 675945];
const nameOf = (game, id) => PICKED[game].find((m) => m._idRow === id)?._sName;
/** Hides the cards of NOT_HERE in Browse. */
const without = (game) => `document.head.append(Object.assign(document.createElement("style"), { textContent: ${JSON.stringify([...NOT_HERE, ...THINGS, ...BUSY].map((id) => nameOf(game, id)).filter(Boolean).map((n) => `.gb-card[aria-label=${JSON.stringify(n)}] { display: none !important }`).join("\n"))} })); true`;
/** The demo's made-up problems go: they'd put red numbers and "Broken" in the pictures. */
const well = (game) => `(async () => { ${APP} T.registerDemo({ lint_scan: () => [], conflicts_scan: () => [], fixes_health: () => [] });
  await (await load("/src/lib/fixes.ts")).reloadHealth(${JSON.stringify(game)}, true); T.demoEmit("library-changed", { game: ${JSON.stringify(game)} }); return true; })()`;
const saved = () => (existsSync(INDEX) ? JSON.parse(readFileSync(INDEX, "utf8")) : {});
/** Closes the browser, and doesn't wait for good when it goes without an answer. */
export const shut = (page) => Promise.race([page.close(), sleep(10000)]);
const note = (part, row) => { const all = saved(); all[part] = row; writeFileSync(INDEX, `{\n${Object.keys(all).sort().map((k) => `  ${JSON.stringify(k)}: ${JSON.stringify(all[k])}`).join(",\n")}\n}\n`); };
/** Width and height of a JPEG. */
const sizeOf = (b) => { for (let i = 2; i < b.length; i += 2 + b.readUInt16BE(i + 2)) if (b[i + 1] >= 0xc0 && b[i + 1] <= 0xc3) return [b.readUInt16BE(i + 7), b.readUInt16BE(i + 5)]; throw new Error("no size in the picture"); };

/** Gets the scenes from GameBanana, no browser needed. Gives what went wrong. */
export async function scenes(games, say = console.log) {
  mkdirSync(CAPTURES, { recursive: true });
  const failed = [];
  for (const id of games.filter((g) => SCENES[g])) {
    const [mod, n] = SCENES[id], picture = PICKED[id].find((m) => m._idRow === mod)?._aPreviewMedia._aImages[n], file = `${id}-scene.jpg`;
    try {
      const r = await fetch(`${picture._sBaseUrl}/${picture._sFile}`);
      if (!r.ok) throw new Error(`GameBanana answered ${r.status}`);
      const data = Buffer.from(await r.arrayBuffer()), size = sizeOf(data);
      writeFileSync(join(CAPTURES, file), data);
      note(`${id}-scene`, { file, size, scale: 1, seen: [{ id: `mods/${mod}`, box: [0, 0, ...size] }] });
      say(`${file}  ${Math.round(data.length / 1024)} KB`);
    } catch (e) { failed.push(`${id}-scene: ${e.message}`); }
  }
  return failed;
}
/** Only `pick` stays to be seen, on nothing. */
const alone = (pick, solid) => `(() => { const e = ${pick}; if (!e) return null; e.classList.add("cover-pick"); e.scrollIntoView({ block: "center" });
  document.head.append(Object.assign(document.createElement("style"), { id: "cover-alone", textContent:
    "html, body { background: transparent !important }${solid ? " .cover-pick { background: linear-gradient(var(--surface), var(--surface)), var(--bg) !important }" : ""} body *, body *::before, body *::after { visibility: hidden !important; transition: none !important; animation: none !important } .cover-pick, .cover-pick *, .cover-pick::before, .cover-pick::after, .cover-pick *::before, .cover-pick *::after { visibility: visible !important }" }));
  const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()`;
const back = `(() => { document.getElementById("cover-alone")?.remove(); document.querySelector(".cover-pick")?.classList.remove("cover-pick"); return true; })()`;

/** Takes the parts `wants(game, part)` says yes to. Gives what went wrong. */
export async function take(games, wants, say = console.log) {
  mkdirSync(CAPTURES, { recursive: true });
  const failed = [], page = await launch(...SOFT);
  const save = async (game, part, clip, scale, { png = false, seen } = {}) => {
    const who = seen ?? await look(page, clip);
    const { data } = await page.send("Page.captureScreenshot", png ? { format: "png", clip: { ...clip, scale: 1 } } : { format: "webp", quality: 92, clip: { ...clip, scale: 1 } });
    const file = `${game}-${part}.${png ? "png" : "webp"}`;
    writeFileSync(join(CAPTURES, file), Buffer.from(data, "base64"));
    note(`${game}-${part}`, { file, size: [clip.width, clip.height], scale, seen: who.map(({ id, box: [x, y, w, h] }) => ({ id, box: [x - clip.x, y - clip.y, w, h].map(Math.round) })) });
    say(`${file}  ${Math.round(Buffer.byteLength(data, "base64") / 1024)} KB`);
  };
  /** Cuts one thing out and saves it. `seen`: whose it is, asked before everything else goes. */
  const cut = async (game, part, pick, scale, pad = 0) => {
    const r = await page.js(`(() => { const e = ${pick}; e?.scrollIntoView({ block: "center" }); const r = e?.getBoundingClientRect(); return r && [r.x, r.y, r.width, r.height]; })()`);
    if (!r) throw new Error(`no ${part} on the page`);
    await sleep(400);
    const seen = await look(page, { x: r[0], y: r[1], width: r[2], height: r[3] });
    const [x, y, width, height] = (await page.js(alone(pick, part.startsWith("card") && PLAIN.includes(game)))).map((v, i) => v + (i < 2 ? -pad : 2 * pad)); // `pad`: room for a ring round it
    await page.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
    await sleep(300);
    try { await save(game, part, { x, y, width, height }, scale, { png: true, seen }); }
    finally { await page.send("Emulation.setDefaultBackgroundColorOverride", {}); await page.js(back); }
  };
  const run = async (name, work) => { for (let n = 1; ; n++) { try { return await work(); } catch (e) { if (n < 2) { say(`${name}: again (${e.message.split("\n")[0]})`); continue; } failed.push(`${name}: ${e.message.split("\n")[0]}`); say(failed.at(-1)); return; } } };
  const pictures = `[...document.images].filter((i) => { const r = i.getBoundingClientRect(); return r.width && r.bottom > 0 && r.top < innerHeight; }).every((i) => i.complete && i.naturalWidth && getComputedStyle(i).opacity > .99) && !document.querySelector("img[data-loading]")`;
  try {
    for (const { id } of GAMES.filter((g) => games.includes(g.id))) {
      const cards = CARDS[id] ?? [], browse = wants(id, "win") || cards.some((_, i) => wants(id, `card-${i + 1}`));
      if (browse) await run(`${id}-win`, async () => {
        await openApp(page, id, { size: [1000, 640], scale: 2.4 });
        await page.js(well(id));
        await page.js(without(id));
        await page.js(js.go({ view: "browse" }));
        await settle(page);
        if (wants(id, "win")) { await page.until(pictures, 15000); await sleep(600); await page.js("document.activeElement?.blur?.()"); await save(id, "win", { x: 0, y: 0, width: 1000, height: 640 }, 2.4); }
        if (!cards.length) return;
        await page.size(1000, 1500, 4);
        await settle(page);
        for (const [i, mod] of cards.entries()) if (wants(id, `card-${i + 1}`)) {
          const pick = `[...document.querySelectorAll(".gb-card")].find((e) => e.getAttribute("aria-label") === ${JSON.stringify(nameOf(id, mod))})`;
          await page.js(`${pick}?.scrollIntoView({ block: "center" }); true`);
          await sleep(900);
          await page.until(pictures, 15000);
          await cut(id, `card-${i + 1}`, pick, 4);
        }
      });
      if (wants(id, "button") || wants(id, "page")) await run(`${id}-button`, async () => {
        await openApp(page, id, { size: [1000, 900], scale: 3 });
        await page.js(js.go({ view: "settings", section: "others" }));
        await settle(page);
        if (wants(id, "page")) {
          await page.size(1000, 640, 2.4);
          await sleep(500);
          await page.js(`document.head.append(Object.assign(document.createElement("style"), { id: "cover-bare", textContent: "main.view > *, main.view > * * { visibility: hidden !important }" })); true`);
          await sleep(300);
          await save(id, "page", await page.js(`(() => { const r = document.querySelector("main.view").getBoundingClientRect(); return { x: r.x + 6, y: r.y + 6, width: 992 - r.x - 6, height: (992 - r.x - 6) * 9 / 16 }; })()`), 2.4, { seen: [] });
          await page.js(`document.getElementById("cover-bare").remove(); true`);
          await page.size(1000, 900, 3);
        }
        if (!wants(id, "button")) return;
        await page.js(js.top("Mods from other managers"));
        await sleep(500);
        await page.size(1000, 900, 9);
        await sleep(800);
        await cut(id, "button", `[...document.querySelectorAll("button")].find((e) => e.textContent.trim() === "Bring in everything")`, 9, 5);
      });
      if (wants(id, "setups") && !MENU.includes(id)) await run(`${id}-setups`, async () => {
        await openApp(page, id, { size: [1000, 640], scale: 2.4 });
        await page.js(js.go({ view: "profiles" }));
        await settle(page);
        await page.until(pictures, 15000);
        await page.js(`document.head.append(Object.assign(document.createElement("style"), { textContent: ".profile-grid ~ * { visibility: hidden !important }" })); document.activeElement?.blur?.(); true`);
        await save(id, "setups", { x: 0, y: 0, width: 1000, height: 640 }, 2.4);
      });
      if (wants(id, "menu") && MENU.includes(id)) await run(`${id}-menu`, async () => {
        const [wide, tall] = NARROW.includes(id) ? [690, 640] : [900, 600];
        await openApp(page, id, { size: [wide, tall], scale: 2.4, overlay: true });
        await page.js(well(id));
        await sleep(1500);
        // nobody has two skins in HI3, so there it's the group of the others
        if (id === "hi3") { await page.js(`[...document.querySelectorAll(".ov-who")].find((e) => e.textContent.startsWith("Other mods")).click(); true`); await sleep(900); }
        await page.until('document.querySelector(".ov-tile") && !document.querySelector(".portrait .avatar-t")', 15000);
        await page.until(pictures, 20000);
        await sleep(900);
        const seen = await look(page);
        await page.js(`document.documentElement.style.setProperty("background", "transparent", "important"); document.body.style.setProperty("background", "transparent", "important"); document.activeElement?.blur?.(); true`);
        await page.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
        await sleep(400);
        try { await save(id, "menu", { x: 0, y: 0, width: wide, height: tall }, 2.4, { png: true, seen }); } finally { await page.send("Emulation.setDefaultBackgroundColorOverride", {}); }
      });
    }
  } finally { await shut(page); }
  return failed;
}
