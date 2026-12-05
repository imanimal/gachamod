// Takes the GameBanana screenshots from the browser demo (npm run dev, http://localhost:1420) with headless Chrome.
// Each game gets the same set in its own theme, named <game>-<page>.jpg, at 1600x900.
// usage: node docs/gamebanana/shoot.mjs docs/gamebanana/shots [game or shot name ...]
// Set CHROME to use another Chromium browser, DEMO for another address.
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const OUT = process.argv[2];
const ONLY = process.argv.slice(3);
const BROWSER = process.env.CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe";
const DEMO = process.env.DEMO || "http://localhost:1420/";
const PORT = 9335;
const W = 1600, H = 900;
if (!OUT) { console.error("usage: node docs/gamebanana/shoot.mjs <folder> [game or shot name ...]"); process.exit(1); }
mkdirSync(OUT, { recursive: true });

// Every game with a GameBanana page. `mods`: the demo has a library for it, so it gets the library shots too.
// `extras`: the pictures the page bodies borrow (posts.html falls back to zzz-<picture> for the others).
// `paths`: games the demo doesn't set up; they're set up with these folders and an empty library.
// `prefer` and `avoid`: GameBanana ids of demo mods to open first, or never (suggestive pictures make poor thumbnails).
const GAMES = [
  { id: "gi", mods: true, extras: true },
  { id: "hsr", paths: { gameDir: "D:\\Games\\Star Rail Game", importerDir: "D:\\XXMI Launcher\\SRMI" } },
  { id: "zzz", mods: true, extras: true, plain: true, prefer: [575138, 549230, 563440], avoid: [537300, 565171, 534637, 540496, 544174] },
  { id: "ww", mods: true, extras: true },
  { id: "ef" },
  { id: "hi3", paths: { gameDir: "D:\\Games\\Honkai Impact 3rd Game", importerDir: "D:\\XXMI Launcher\\HIMI" } },
  { id: "pgr", paths: { gameDir: "D:\\Games\\Punishing Gray Raven", importerDir: "D:\\3DMigoto\\PGR" } },
  { id: "p5x", paths: { gameDir: "D:\\Games\\P5X", importerDir: "D:\\3DMigoto\\P5X" } },
  { id: "gf2", paths: { gameDir: "D:\\Games\\GF2Exilium", importerDir: "D:\\3DMigoto\\GF2" } },
  { id: "idv", paths: { gameDir: "D:\\Games\\Identity V", importerDir: "D:\\3DMigoto\\IDV" } },
  { id: "ss", paths: { gameDir: "D:\\Games\\Stella Sora", importerDir: "D:\\3DMigoto\\SS" } },
];
// Action Taimanin is left out: with adult mods hidden its Home and Browse are empty.

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const profile = join(process.env.TEMP || ".", "gm-shoot-chrome");
const browser = spawn(BROWSER, [`--headless=new`, `--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`, `--window-size=${W},${H}`, "--hide-scrollbars", "--no-first-run", "about:blank"], { stdio: "ignore" });

let ws, id = 0;
const pending = new Map();
const send = (method, params = {}) => new Promise((res, rej) => {
  const n = ++id; pending.set(n, { res, rej }); ws.send(JSON.stringify({ id: n, method, params }));
});
const js = async (expr, tries = 20) => {
  let r;
  try { r = await send("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true }); } catch (e) {
    // asked while the page was still loading: ask the new page
    if (tries > 0 && /navigated or closed|context/i.test(e.message)) { await sleep(300); return js(expr, tries - 1); }
    throw e;
  }
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.text + " " + (r.exceptionDetails.exception?.description || ""));
  return r.result.value;
};

async function connect() {
  for (let i = 0; i < 50; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      const page = list.find((t) => t.type === "page");
      if (page) { ws = new WebSocket(page.webSocketDebuggerUrl); break; }
    } catch { /* not up yet */ }
    await sleep(200);
  }
  await new Promise((r) => ws.addEventListener("open", r, { once: true }));
  ws.addEventListener("message", (e) => {
    const m = JSON.parse(e.data);
    if (m.id && pending.has(m.id)) { const p = pending.get(m.id); pending.delete(m.id); m.error ? p.rej(new Error(m.error.message)) : p.res(m.result); }
  });
  await send("Page.enable");
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
  // Vite's live reload would restart the page mid-set when someone saves a file, so its socket never connects.
  // Toasts never belong in a picture.
  await send("Page.addScriptToEvaluateOnNewDocument", { source: `
    const Real = window.WebSocket;
    window.WebSocket = function (url, protocols) {
      if (String(protocols).includes("vite")) return Object.assign(new EventTarget(), { readyState: 0, send() {}, close() {} });
      return new Real(url, protocols);
    };
    document.addEventListener("DOMContentLoaded", () => {
      const st = document.createElement("style");
      st.textContent = ".toasts { display: none !important; }";
      document.head.append(st);
    });` });
}

/** Waits until `cond` (page code) is true, up to `ms`. */
const until = (cond, ms = 15000) => js(`new Promise((done) => { const t0 = Date.now(); const tick = () => { let ok = false; try { ok = !!(${cond}); } catch {} if (ok || Date.now() - t0 > ${ms}) done(ok); else setTimeout(tick, 150); }; tick(); })`);

/** Waits for the page to finish: no splash, nothing waiting on GameBanana, no placeholders, pictures on screen
 *  loaded. Then a moment for fades. */
async function settle(ms = 20000) {
  const ok = await until(`!document.querySelector('.splash, .waiting, .skel, [aria-busy=true]')
    && !/Waiting on|Asking GameBanana/.test(document.body.innerText)
    && [...document.images].every((i) => { const r = i.getBoundingClientRect(); return i.complete || r.bottom < 0 || r.top > innerHeight || !r.width; })`, ms);
  if (!ok) console.log("  still loading after", ms / 1000, "s");
  await sleep(1200);
}

// Clicks the first button whose text is exactly one of the given labels.
const clickText = (labels) => js(`(() => { const want = ${JSON.stringify(labels)}; const b = [...document.querySelectorAll('button, [role=button]')].find((x) => want.includes(x.textContent.trim())); if (b) { b.click(); return true; } return false; })()`);

// The app's own modules, the same instances the page runs: Vite stamps the URLs (?t=...) after an edit, so the
// address is read from what the page loaded.
const LOAD = `const load = (p) => import(performance.getEntriesByType('resource').map((e) => e.name).find((n) => new URL(n).pathname === p) ?? p);`;
const MODS = `${LOAD} const S = await load('/src/lib/store.ts'); const T = await load('/src/lib/tauri.ts');`;

/** Opens the demo on a game with no opening screen, past the first-run screens, adult mods hidden, toasts kept off the pictures. Mods sorts
 *  by character, so mods without a picture (tools, UI) come last. */
async function open(game, theme) {
  await send("Page.navigate", { url: DEMO });
  await sleep(800);
  await js(`localStorage.clear(); localStorage.setItem('gm.game', ${JSON.stringify(game.id)}); localStorage.setItem('gm.view', 'home'); localStorage.setItem('gm.intro', '0'); localStorage.setItem('gm.lib.${game.id}', '{"sort":"character"}'); ${theme ? `localStorage.setItem('gm.theme.${game.id}', ${JSON.stringify(theme)});` : ""} true`);
  await send("Page.reload");
  await until(`document.querySelector('#root > *') && !document.querySelector('.splash')`, 30000);
  await sleep(500);
  if (await clickText(["Start"])) await sleep(800);
  await clickText(["No thanks"]);
  await js(`(async () => {
    ${MODS}
    const P = await load('/src/lib/prefs.ts');
    await P.nsfwPref.set('hide');
    const paths = ${JSON.stringify(game.paths ?? null)};
    if (paths) {
      await T.call('game_set_paths', { game: ${JSON.stringify(game.id)}, paths });
      await T.call('game_set_shown', { game: ${JSON.stringify(game.id)}, shown: true });
      await S.refreshGames();
    }
    S.setGame(${JSON.stringify(game.id)});
    S.go('home');
    return true;
  })()`);
  // the first-run card on Home (bring in mods, adult mods, layout)
  if (await until(`document.querySelector('.fmt-intro')`, 4000)) {
    await js(`[...document.querySelectorAll('.fmt-intro button')].find((b) => b.textContent.trim() === 'Done')?.click()`);
  }
  await settle();
}

const go = (route) => js(`(async () => { ${MODS} S.go(${JSON.stringify(route)}); return true; })()`);

/** A mod from the demo's library for this game: on, with a picture, no conflict or update badge, `game.prefer`
 *  first. `keys`: one with toggles. */
const pickMod = (game, keys) => js(`(async () => {
  ${LOAD}
  const { demoDb } = await load('/src/lib/demo/db.ts');
  const list = demoDb.mods.get(${JSON.stringify(game.id)}) ?? [];
  const prefer = ${JSON.stringify(game.prefer ?? [])}, avoid = ${JSON.stringify(game.avoid ?? [])};
  const gb = (m) => m.source?.modId ?? 0;
  const ok = (m) => m.enabled && m.preview && !m.nsfw && !m.conflicts && !m.updateAvailable && m.character && !avoid.includes(gb(m));
  const rank = (m) => (prefer.includes(gb(m)) ? prefer.indexOf(gb(m)) : prefer.length);
  const good = list.filter(ok).sort((a, b) => rank(a) - rank(b));
  return (good.find((m) => !${keys} || m.hasKeys) ?? good[0])?.id ?? null;
})()`);

// Takes first-run nudges (the tour toast, the chatbot card) off the screen and drops focus, so no tip shows.
const tidy = () => js(`(() => {
  for (const e of document.querySelectorAll('*')) { const c = e.getAttribute('class') || ''; if (/toast|ai-intro/.test(c) && /short tour|chatbot/i.test(e.textContent)) e.remove(); }
  document.activeElement?.blur?.();
  return true;
})()`);

async function shoot(name) {
  await tidy();
  await sleep(400);
  const r = await send("Page.captureScreenshot", { format: "jpeg", quality: 90 });
  writeFileSync(join(OUT, `${name}.jpg`), Buffer.from(r.data, "base64"));
  console.log("saved", name);
}

/** Gives each profile a hotkey, as the pictures should show, and the first one a banner from `modId`'s picture. */
const profileKeys = (game, modId) => js(`(async () => {
  ${MODS}
  const { demoDb } = await load('/src/lib/demo/db.ts');
  const pic = (demoDb.mods.get(${JSON.stringify(game)}) ?? []).find((m) => m.id === ${JSON.stringify(modId)})?.preview;
  const list = await T.call('profiles_list', { game: ${JSON.stringify(game)} });
  for (const [i, p] of list.entries()) {
    await T.call('profile_update', { id: p.id, patch: { hotkey: 'Ctrl+Alt+' + (i + 1), ...(i === 0 && pic ? { banner: pic } : {}) } });
  }
  return true;
})()`);

/** Scrolls the panel whose title starts with `title` to just under the bars that stay on top, so no half-hidden row
 *  shows above it. */
const alignTop = (title) => js(`(() => {
  const h = [...document.querySelectorAll('.panel-t, h2, h3')].find((e) => e.textContent.trim().startsWith(${JSON.stringify(title)}));
  if (!h) return false;
  const panel = h.closest('section, .panel') ?? h;
  let sc = panel.parentElement;
  while (sc && !(sc.scrollHeight > sc.clientHeight && /auto|scroll/.test(getComputedStyle(sc).overflowY))) sc = sc.parentElement;
  if (!sc) return false;
  const bars = [...document.querySelectorAll('*')].filter((e) => /sticky|fixed/.test(getComputedStyle(e).position))
    .map((e) => e.getBoundingClientRect()).filter((r) => r.height && r.top < 160 && r.bottom < innerHeight / 3 && r.left < 900 && r.right > 600);
  const under = Math.max(sc.getBoundingClientRect().top, ...bars.map((r) => r.bottom));
  sc.scrollTop += panel.getBoundingClientRect().top - under - 12;
  return true;
})()`);

const wanted = (game, name) => !ONLY.length || ONLY.includes(game.id) || ONLY.includes(name);

async function shootGame(game) {
  const n = (page) => `${game.id}-${page}`;
  const page = async (route, name, after) => {
    await go(route);
    await settle();
    if (after) { await after(); await settle(); }
    await shoot(name);
  };
  await open(game);
  if (wanted(game, n("home"))) await shoot(n("home"));

  if (game.mods) {
    if (wanted(game, n("mods"))) await page({ view: "library", tab: "all" }, n("mods"));
    const mod = await pickMod(game, false);
    if (mod && wanted(game, n("mod-drawer"))) await page({ view: "library", tab: "all", modId: mod }, n("mod-drawer"));
  }

  if (wanted(game, n("browse"))) await page({ view: "browse" }, n("browse"));
  if (wanted(game, n("browse-drawer"))) {
    await go({ view: "browse" });
    await settle();
    // the week's trending mod at the top of Browse, else the first card
    const hit = await clickText(["View details"])
      || await js(`(() => { const c = document.querySelector('.gbb .gb-grid .gb-card:not(.is-nsfw)'); if (!c) return false; c.click(); return true; })()`);
    if (hit) { await settle(); await shoot(n("browse-drawer")); }
    else console.log("  no Browse card for", game.id);
  }

  if (game.extras) {
    const keyed = await pickMod(game, true);
    if (wanted(game, n("profiles"))) { await profileKeys(game.id, await pickMod(game, false)); await page({ view: "profiles" }, n("profiles")); }
    // a fresh drawer each time, scrolled to the top, so the 3D view opens where the picture was
    const fresh = async (route) => { await go({ view: "library", tab: "all" }); await sleep(600); return route; };
    if (keyed && wanted(game, n("mod-3d"))) {
      await page(await fresh({ view: "library", tab: "all", modId: keyed }), n("mod-3d"), () => clickText(["View in 3D"]));
    }
    if (keyed && wanted(game, n("mod-keys"))) {
      await page(await fresh({ view: "library", tab: "all", modId: keyed }), n("mod-keys"),
        () => js(`[...document.querySelectorAll('.panel-t')].find((e) => e.textContent.startsWith('Toggles'))?.scrollIntoView({ block: 'start' })`));
    }
    if (wanted(game, n("characters"))) await page({ view: "library", tab: "roster" }, n("characters"));
    if (wanted(game, n("tools"))) await page({ view: "library", tab: "problems", section: "fixes" }, n("tools"), () => alignTop("Fixes"));
  }

  // the plain theme, for people who don't want the game look
  if (game.plain && wanted(game, n("default-home"))) { await open(game, "default"); await shoot(n("default-home")); }
}

try {
  await connect();
  for (const game of GAMES) {
    if (ONLY.length && !ONLY.some((o) => o === game.id || o.startsWith(`${game.id}-`))) continue;
    await shootGame(game);
  }
} finally {
  try { ws?.close(); } catch { /* closing */ }
  browser.kill();
}
