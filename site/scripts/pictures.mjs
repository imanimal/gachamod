// The site's still pictures, taken from the app's browser demo: the app's window in every game's theme (win-<game>) and
// the crops on the feature cards (<card>-<game>). Run it after the app's look changes, or to add a game.
//
//   npx vite --port 1453 --strictPort            the demo, in another terminal, from the repo's root
//   node site/scripts/pictures.mjs               everything
//   node site/scripts/pictures.mjs gi swap       only what the words match: a game, a picture or picture-game
//
// Saves WebPs to site/src/shots, and whose mods are in each to shown.json there, for the credits (docs/brand/credits.mjs).
// The page finds them by name, so a card wears a game's theme once its picture exists.
// Look at every one before publishing it: a mod in a picture has to be fully dressed (docs/brand/mods.json).
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { APP, GAMES, SITE, STILL, js, launch, onlyProblems, openApp, settle, sleep } from "./demo.mjs";
import { keep, look } from "../../docs/brand/shown.mjs";

const OUT = join(SITE, "src/shots");
const ALL = GAMES.map((g) => g.id);
/** The games with the menu over the game, and mods with keys and options. */
const LIVE = ALL.filter((id) => !STILL.includes(id));
const words = process.argv.slice(2);
mkdirSync(OUT, { recursive: true });

/** Drags a mod from Mods onto the second profile and keeps holding it there: the first one that isn't in it already, so
 *  the app says it will be added. Gives which card that was. */
export async function dragToProfile(page) {
  const at = (el) => page.js(`(() => { const r = ${el}.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  const mouse = (type, x, y, extra) => page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: 1, ...extra });
  for (let n = 0; n < 6; n++) {
    const a = await at(`document.querySelectorAll("main.view .mod-card")[${n}]`), b = await at('document.querySelectorAll(".side-p")[1]');
    await mouse("mouseMoved", ...a, { button: "none", buttons: 0 });
    await mouse("mousePressed", ...a, { clickCount: 1 });
    for (let i = 1; i <= 20; i++) { await mouse("mouseMoved", a[0] + (b[0] - a[0]) * i / 20, a[1] + (b[1] - a[1]) * i / 20); await sleep(25); }
    await sleep(500);
    if (await page.js('/Add to /.test(document.body.innerText)')) return n;
    await page.js('document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))');
    await mouse("mouseReleased", 4, 4, { buttons: 0, clickCount: 1 });
    await sleep(300);
  }
  throw new Error("every mod is in that profile already");
}

/** The bar with the mod's name at the top of its details, which stays while the rest scrolls. */
const HEAD = `document.querySelector(".mod-drawer-t").parentElement`;

/** Opens the details of a mod that has toggles and no problems (over the Problems tab, where they aren't a narrow pane), sets its colour, and puts its options under the title. */
async function options(page, game) {
  const ids = await page.js(`(async () => { ${APP} return demoDb.mods.get(${JSON.stringify(game)}).filter((m) => m.enabled && m.hasKeys && m.character).map((m) => m.id); })()`);
  const panel = (title) => `[...document.querySelectorAll(".mod-drawer .panel-t")].find((e) => e.textContent.startsWith("${title}"))`;
  for (const id of ids) {
    await page.js(js.go({ view: "library", tab: "problems", modId: id }));
    await settle(page);
    if (await page.js(`!!${panel("Options")} && !${panel("Problems")}`)) break;
  }
  await page.js(`(() => { const box = ${panel("Options")}.closest("section, .panel"); [...box.querySelectorAll("button, label, [role=radio]")].filter((e) => e.textContent.trim() === "2").at(-1)?.click(); return true; })()`);
  await sleep(700);
  await page.js(`(() => {
    const title = ${panel("Options")}, head = ${HEAD}, problems = ${panel("Problems")}?.closest("section, .panel");
    problems?.style.setProperty("display", "none", "important"); // Wuthering Waves has no mod without one in the demo
    let sc = title.parentElement;
    while (sc && !(sc.scrollHeight > sc.clientHeight && /auto|scroll/.test(getComputedStyle(sc).overflowY))) sc = sc.parentElement;
    sc.lastElementChild.style.marginBottom = "700px"; // room to scroll the options all the way up
    for (let i = 0; i < 3; i++) sc.scrollTop += title.getBoundingClientRect().top - head.getBoundingClientRect().bottom - 24;
    return true; })()`);
}

/** `size`: the window, `wider` in a look whose panels are narrower. `set`: page code to run first. `go`, `after`: how to get there. `crop`: page code giving the crop's left and top. `box`: its
 *  size in page pixels, a little larger than the card shows. */
export const CROPS = [
  { name: "install", games: ALL, size: [1000, 760], go: { view: "browse" }, crop: `{ const r = document.querySelector(".gb-grid").getBoundingClientRect(); return [r.x - 10, r.y - 10]; }`, box: [690, 390] },
  { name: "swap", games: LIVE, size: [900, 640], overlay: true, after: async (p) => {
    await p.until('[...document.querySelectorAll(".ov-who")][0]?.querySelector("img")?.complete', 15000);
    await p.until('[...document.querySelectorAll(".ov-tile")].some((e) => e.getBoundingClientRect().width)', 15000); await sleep(900); },
    crop: `{ return [0, 0]; }`, box: [620, 480] },
  // from the views down, three cards wide
  { name: "fix", games: ALL, size: [1000, 900], set: onlyProblems, go: { view: "library", tab: "problems" },
    // (until a mod's own picture is there its card shows the character's, which settle takes for finished)
    after: async (p) => { if (!await p.until('[...document.querySelectorAll(".fix-card")].every((c) => { const all = [...c.querySelectorAll("img")]; return all.length && all.every((i) => i.complete && i.src.includes("/img/ss/")); })', 30000)) throw new Error("a mod's picture never came"); },
    crop: `{ const r = document.querySelector(".fix-tools").getBoundingClientRect(); return [r.x - 8, r.y - 4]; }`, box: [756, 684] },
  // only these have a list worth showing in the demo; it starts under the panel's long first paragraph
  { name: "move", games: ["gi", "zzz", "sp", "nte"], size: [1060, 900], wider: { default: 20 }, go: { view: "settings", section: "others" }, after: (p) => p.js(js.top("Mods from other managers")),
    // from the first manager down that brings no zoom along (clips.mjs), inside the panel, whose border would be two lines down the picture
    crop: `{ const r = [...document.querySelectorAll(".tp-imm-game")].find((e) => !e.textContent.includes("a zoom of") && [...e.querySelectorAll("button")].some((b) => /^(Move mods|Bring in)$/.test(b.textContent.trim()))).getBoundingClientRect(); return [r.x + r.width / 2 - 270, r.y - 8]; }`, box: [540, 262] },
  { name: "profiles", games: ALL, size: [760, 700], go: { view: "profiles" },
    after: async (p) => { if (!await p.until('[...document.querySelectorAll(".profile-card-banner")].some((e) => (e.localName === "img" ? e : e.querySelector("img"))?.naturalWidth)', 20000)) throw new Error("its banner never came"); },
    crop: `{ const r = [...document.querySelectorAll("main.view *")].find((e) => e.childElementCount && /^Default/.test(e.textContent.trim()) && e.getBoundingClientRect().height > 180 && e.getBoundingClientRect().height < 330)?.getBoundingClientRect(); return [r.x - 12, r.y - 12]; }`, box: [430, 280] },
  { name: "keys", games: LIVE, size: [640, 560], overlay: true, after: (p) => p.js(js.press(["Keys"], ".ov-top")), crop: `{ return [0, 48]; }`, box: [440, 290] },
  { name: "drag", games: ALL, size: [900, 700], go: { view: "library", tab: "all" }, after: dragToProfile, held: true,
    crop: `{ const r = document.querySelectorAll(".side-p")[0].getBoundingClientRect(); return [0, r.y - 60]; }`, box: [570, 262] },
  { name: "toggles", games: LIVE, size: [620, 900], go: { view: "library", tab: "problems" }, after: options,
    crop: `{ const h = ${HEAD}.getBoundingClientRect(), o = [...document.querySelectorAll(".mod-drawer .panel-t")].find((e) => e.textContent.startsWith("Options")).closest("section, .panel").getBoundingClientRect(); return [o.x - 12, h.y]; }`, box: [556, 240] },
];

/** The window a crop is taken in, for a look. */
export const sizeOf = (crop, look) => [crop.size[0] + (crop.wider?.[look] ?? 0), crop.size[1]];

/** The windows: every game's Home in its theme, and gachamod's own look on ZZZ, which also stands for the other games. */
const WINDOWS = [...ALL.map((id) => ({ id, game: id })), { id: "default", game: "zzz", theme: "default" }];

const wanted = (name, game) => {
  const games = words.filter((w) => w === "default" || ALL.includes(w)), names = words.filter((w) => w === "win" || CROPS.some((c) => c.name === w));
  return !words.length || words.includes(`${name}-${game}`) || ((games.length || names.length) && (!games.length || games.includes(game)) && (!names.length || names.includes(name)));
};

if (process.argv[1].endsWith("pictures.mjs")) {
  const page = await launch(), failed = [], shows = {};
  const save = async (name, clip, quality) => {
    await page.js(`document.activeElement?.blur?.()`);
    const seen = await look(page, clip);
    const { data } = await page.send("Page.captureScreenshot", { format: "webp", quality, clip });
    const bytes = Buffer.from(data, "base64");
    writeFileSync(join(OUT, `${name}.webp`), bytes);
    shows[`site/src/shots/${name}.webp`] = seen.map((s) => s.id);
    console.log(`${name}.webp  ${Math.round(bytes.length / 1024)} KB`);
  };
  const run = async (name, work) => { try { await work(); } catch (e) { failed.push(`${name}: ${e.message.split("\n")[0]}`); console.log(failed.at(-1)); } };
  try {
    for (const w of WINDOWS) {
      const win = wanted("win", w.id), crops = CROPS.filter((c) => c.games.includes(w.game) && wanted(c.name, w.id));
      // the app is opened once for a game's window and all its crops, and the menu over the game once more
      if (win || crops.some((c) => !c.overlay)) await run(`win-${w.id}`, async () => {
        await openApp(page, w.game, { size: [1280, 800], scale: 1, theme: w.theme });
        if (!win) return;
        const clip = { x: 0, y: 0, width: 1280, height: 800 };
        await save(`win-${w.id}-1280`, { ...clip, scale: 1 }, 80);
        await save(`win-${w.id}-2400`, { ...clip, scale: 1.875 }, 74);
      });
      let over = false;
      for (const c of [...crops].sort((a, b) => Number(!!a.overlay) - Number(!!b.overlay))) await run(`${c.name}-${w.id}`, async () => {
        if (c.overlay && !over) { await openApp(page, w.game, { size: sizeOf(c, w.id), scale: 2, overlay: true, theme: w.theme }); over = true; }
        else await page.size(...sizeOf(c, w.id), 2);
        if (c.set) await page.js(c.set(w.game));
        if (c.go) { await page.js(js.go(c.go)); await settle(page); }
        if (c.after) { await c.after(page, w.game); if (!c.held) await settle(page); }
        const [x, y] = await page.js(`(() => ${c.crop})()`);
        await save(`${c.name}-${w.id}`, { x, y, width: c.box[0], height: c.box[1], scale: 1 }, 82);
        if (c.held) await page.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: 4, y: 4, button: "left", buttons: 0, clickCount: 1 });
      });
    }
  } finally { await page.close(); keep(shows); }
  if (failed.length) { console.log(`\nnot taken:\n  ${failed.join("\n  ")}`); process.exitCode = 1; }
}
