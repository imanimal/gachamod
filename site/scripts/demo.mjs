// The app's browser demo for the site's pictures (pictures.mjs, clips.mjs): starts one hidden Chrome and opens the demo on
// a game, in its theme, with the library docs/brand/capture.mjs uses, so every mod shown is one picked by eye there
// (docs/brand/mods.json) and fully dressed. GAMES, before and most of dress come from that script: change them there first.
// Not run on its own. Needs `npx vite --port 1453 --strictPort` in the repo's root (DEMO=<address> for another one).
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { constants, setPriority, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { watching } from "../../docs/brand/shown.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
export const SITE = resolve(HERE, "..");
export const BRAND = resolve(HERE, "../../docs/brand");
const DEMO = process.env.DEMO || "http://localhost:1453/";
/** Picked for the store pages, but not dressed enough for the site. */
const BARE = [562937, 519062, 576788, 690306, 651942, 653922, 740758, 578836, 602416, 675945, 597973, 547745];
/** Their pages say no to reuse, or to ask first (the licence checklist and the text, read on 2026-12-24). */
const ASK = [527379, 532975, 689529, 582670, 650697, 556313, 568616, 679566, 583065, 420426, 610601, 667869, 568448, 572343, 756873];
const NOT_HERE = new Set([...BARE, ...ASK]);
const KEPT = Object.fromEntries(Object.entries(JSON.parse(readFileSync(join(BRAND, "mods.json"), "utf8"))).map(([game, mods]) => [game, mods.filter((m) => !NOT_HERE.has(m._idRow))]));

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Starts Chrome with one page, with these extra flags. `on` holds handlers for its events, by name. */
export async function launch(...flags) {
  const exe = [process.env.CHROME, "C:/Program Files/Google/Chrome/Application/chrome.exe",
    join(process.env.LOCALAPPDATA ?? "", "Google/Chrome/Application/chrome.exe")].find((p) => p && existsSync(p));
  if (!exe) throw new Error("Chrome isn't installed. Set CHROME to a Chromium browser");
  const profile = mkdtempSync(join(tmpdir(), "gm-site-"));
  const child = spawn(exe, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`,
    // the graphics card only with GM_GPU=1: runs side by side on it have crashed the PC
    ...(process.env.GM_GPU === "1" ? ["--use-angle=d3d11", "--ignore-gpu-blocklist", "--enable-gpu-rasterization"] : ["--disable-gpu", "--enable-unsafe-swiftshader"]), "--disable-renderer-backgrounding",
    "--hide-scrollbars", "--force-color-profile=srgb", "--lang=en-US", "--no-first-run", "--no-default-browser-check", "--mute-audio", ...flags, "about:blank",
  ], { stdio: ["ignore", "ignore", "pipe"] });
  // everything else on the PC goes first (the processes Chrome starts inherit this)
  setPriority(child.pid, constants.priority.PRIORITY_BELOW_NORMAL);
  const port = await new Promise((done, fail) => {
    let said = "";
    child.stderr.on("data", (d) => { said += d; const m = /ws:\/\/127\.0\.0\.1:(\d+)/.exec(said); if (m) done(m[1]); });
    child.on("exit", () => fail(new Error("Chrome closed before it was ready")));
  });
  let target;
  while (!target) { target = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === "page"); if (!target) await sleep(150); }
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let last = 0;
  const waiting = new Map(), on = {};
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data), w = m.id && waiting.get(m.id);
    if (!w) { on[m.method]?.(m.params); return; }
    waiting.delete(m.id);
    if (m.error) w.fail(new Error(m.error.message)); else w.done(m.result);
  };
  const page = {
    on,
    send: (method, params = {}) => new Promise((done, fail) => { const id = ++last; waiting.set(id, { done, fail }); ws.send(JSON.stringify({ id, method, params })); }),
    size: (width, height, scale) => page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false }),
    /** Runs code in the page and gives its value. Asked while the page is loading, it asks the new page. */
    async js(expression, tries = 30) {
      let r;
      try { r = await page.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }); } catch (e) {
        if (tries > 0 && /navigated or closed|context/i.test(e.message)) { await sleep(300); return page.js(expression, tries - 1); }
        throw e;
      }
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
      return r.result.value;
    },
    /** Waits until `cond` (page code) is true, up to `ms`. */
    until: (cond, ms = 15000) => page.js(`new Promise((done) => { const t0 = Date.now(); const tick = () => { let ok = false; try { ok = !!(${cond}); } catch {} if (ok || Date.now() - t0 > ${ms}) done(ok); else setTimeout(tick, 60); }; tick(); })`),
    async close() {
      const gone = new Promise((r) => child.once("exit", r));
      await page.send("Browser.close").catch(() => {});
      await Promise.race([gone, sleep(4000)]);
      child.kill();
      ws.close();
      for (let i = 0; i < 5; i++) { try { rmSync(profile, { recursive: true, force: true }); break; } catch { await sleep(500); } }
    },
  };
  await page.send("Page.enable");
  await page.send("Runtime.enable");
  return page;
}

/** A game's setup in the demo. `library`: the mods installed, by GameBanana id (negative: off), in the order the demo
 *  keeps them. `broken`: the ones a game update broke, in the order Problems lists them, each with an update that really
 *  changed that character after the mod came out (crates/gacha-core/data/fixes). `who`: the character with the most
 *  skins, for its page and the menu over the game. `second`: the other profile. `scenario`: what the demo has to show the
 *  game (src/lib/demo/scenario.ts). */
export const GAMES = [
  { id: "gi", gb: 8552, who: "Furina", library: [482033, 449850, 484680, 469700, 489409, 633206, 509492, 493086, 554446, -480654, -499833, -506263, -484828],
    broken: { 482033: "4.3", 509492: "5.4", 484680: "4.3", 469700: "4.3", 449850: "4.1" },
    second: { name: "Fontaine nights", description: "Furina and Neuvillette for the Fontaine quests", icon: "icon:waves", color: "#4f7cff" }, banners: [482033, 528926] },
  { id: "hsr", gb: 18366, who: "Stelle", dir: "D:\\Games\\Star Rail Game", importer: "SRMI", library: [529420, 550198, 549047, 509728, 605291, 508460, 555327, 540936, 572142, -562299, -506885, -493439, -665995],
    broken: { 508460: "2.2", 509728: "2.2", 605291: "4.0", 540936: "3.0", 555327: "3.2" },
    second: { name: "Express nights", description: "Castorice and Acheron for the long fights", icon: "icon:moon", color: "#a596f5" }, banners: [550198, 605291] },
  { id: "zzz", gb: 19567, who: "Hoshimi Miyabi", library: [565408, 593362, 612616, 687961, 638353, 576390, 608108, 533745, -615499, -610957, -563440, -563850],
    broken: { 638353: "2.5", 687961: "3.0", 593362: "2.0", 533745: "1.2" },
    second: { name: "Section 6", description: "Miyabi, Soldier 11, and the coats", icon: "icon:sword", color: "#3aa7a3" }, banners: [593362, 565408] },
  { id: "ww", gb: 20357, who: "Rover Male", library: [596145, 592726, 526499, 525127, 598073, 735544, 591950, 581948, -526856, -633378, -613561],
    broken: { 598073: "3.5", 592726: "3.5", 581948: "3.5", 591950: "3.5", 526499: "3.5" },
    second: { name: "Tower team", description: "Rover, Zani, and Carlotta", icon: "icon:zap", color: "#ffb547" }, banners: [592726, 596145] },
  { id: "ef", gb: 21842, who: "Endministrator (F)", library: [691126, 655397, 664897, 667352, 692866, 654432, 649388, 652062, 652310, -653023, -671785],
    broken: { 655397: "1.1", 652062: "1.1", 654432: "1.1", 667352: "1.4", 649388: "1.1" },
    second: { name: "Off duty", description: "Casual clothes for the base", icon: "icon:coffee", color: "#f2e33a" }, banners: [655397, 652062] },
  { id: "nte", gb: 23012, who: "Sakiri", scenario: { nte: true }, library: [681278, 750647, 685158, 677121, 735448, 750272, -675288],
    second: { name: "Night drive", description: "Coats and cars for the city", icon: "icon:moon", color: "#fe478f" }, banners: [750647, 681278] },
  { id: "sp", gb: 24145, who: "Munin", scenario: { sp: true }, library: [758581, 760919, 758463, 761490, 759277, 761882, -761715],
    second: { name: "Night shift", description: "Officers and detectives", icon: "icon:moon", color: "#6ea3d0" }, banners: [758581, 760919] },
];


// The app's own modules, the same instances the page runs: Vite stamps the addresses (?t=...) after an edit, so each
// is read from what the page loaded. `tr` is the app's t(), so a label is found in any language.
export const APP = `const load = (p) => import(performance.getEntriesByType("resource").map((e) => e.name).find((n) => new URL(n).pathname === p) ?? p);
  const tr = (await load("/src/lib/i18n/index.ts")).t;
  const S = await load("/src/lib/store.ts"), T = await load("/src/lib/tauri.ts"), P = await load("/src/lib/prefs.ts");
  const { demoDb } = await load("/src/lib/demo/db.ts");`;

/** These read their mods when they start: no menu over the game, no options, no keys and nothing in Fixes. */
export const STILL = ["sp", "nte"];
const has = (game, m) => Number(game.library.some((id) => Math.abs(id) === m._idRow));


/** Runs before the app: GameBanana's lists answer with the kept mods only, Vite's reload socket stays shut (it would
 *  restart the page when somebody saves a file), and toasts never show. */
const before = (game, seed) => `(() => {
  if (!location.href.startsWith(${JSON.stringify(DEMO)})) return;
  localStorage.clear();
  for (const [k, v] of Object.entries(${JSON.stringify(seed)})) localStorage.setItem(k, v);
  // the ones not installed first, so Browse starts with mods to get
  const kept = ${JSON.stringify([...(KEPT[game.id] ?? [])].sort((a, b) => has(game, a) - has(game, b)))};
  const Socket = window.WebSocket;
  window.WebSocket = function (url, protocols) {
    return String(protocols).includes("vite") ? Object.assign(new EventTarget(), { readyState: 0, send() {}, close() {} }) : new Socket(url, protocols);
  };
  const real = window.fetch.bind(window);
  const inCategory = (m, id) => [m._aSubCategory, m._aCategory, m._aRootCategory].some((c) => c?._sProfileUrl?.endsWith("/cats/" + id));
  window.fetch = async (input, init) => {
    const url = new URL(String(input?.url ?? input), location.href);
    if (url.hostname !== "gamebanana.com" || !url.pathname.startsWith("/apiv11/")) return real(input, init);
    const path = url.pathname.slice(8), q = url.searchParams;
    const isList = path === "Mod/Index" || /^Game\\/\\d+\\/Subfeed$/.test(path) || path === "Util/Search/Results";
    const answer = (body) => new Response(JSON.stringify(body), { headers: { "Content-Type": "application/json" } });
    if (/^Game\\/\\d+\\/TopSubs$/.test(path)) return answer([]);
    if (!isList) return real(input, init);
    const words = (q.get("_sSearchString") ?? "").toLowerCase();
    const list = kept.filter((m) => (!q.get("_aFilters[Generic_Category]") || inCategory(m, q.get("_aFilters[Generic_Category]")))
      && (!q.get("_aFilters[Generic_Submitter]") || String(m._aSubmitter?._idRow) === q.get("_aFilters[Generic_Submitter]"))
      && m._sName.toLowerCase().includes(words));
    const first = Number(q.get("_nPage") ?? 1) === 1;
    return answer({ _aMetadata: { _nRecordCount: list.length, _bIsComplete: true, _nPerpage: 50 }, _aRecords: first ? list : [] });
  };
  document.addEventListener("DOMContentLoaded", () => {
    document.head.append(Object.assign(document.createElement("style"), { textContent: ".toasts, .apptip, .ov-cell:not(:has(.ov-more)) { display: none !important }" }));
  });
})()`;

/** Swaps the demo's library for the game's picked mods, sets the game up and gives its profiles hotkeys. */
const dress = (game, overlay) => `(async () => {
  ${APP}
  const game = ${JSON.stringify(game)}, kept = ${JSON.stringify(KEPT[game.id] ?? [])};
  await P.nsfwPref.set("hide");
  await (await load("/src/screens/browse/bannerPicks.ts")).bannerPref.set(false);
  demoDb.settings.set("onboarded", "1");
  demoDb.settings.set("ai.intro", "done");
  await (await load("/src/lib/fun.ts")).seasonPref.set("off");
  const row = demoDb.games.find((g) => g.id === game.id);
  if (game.dir) {
    const importerDir = game.importer ? "D:\\\\XXMI Launcher\\\\" + game.importer : game.dir.replace("Games", "3DMigoto");
    await T.call("game_set_paths", { game: game.id, paths: { gameDir: game.dir, importerDir } });
    await T.call("game_set_shown", { game: game.id, shown: true });
  }
  const picture = (m) => { const i = m._aPreviewMedia._aImages[0]; return i._sBaseUrl + "/" + (i._sFile800 ?? i._sFile); };
  const clean = (s) => s.replace(/^[^\\p{L}\\p{N}"'(\\[]+/u, "").replace(/\\s*[\\[({][^\\])}]*[\\])}]\\s*$/, "").trim();
  const old = demoDb.mods.get(game.id) ?? [], now = Math.floor(Date.now() / 1000), dir = row?.modsDir ?? "D:\\\\Mods";
  const loose = old.filter((m) => !m.character && !m.source);
  // each keeps the id of the mod it stands in for, so the demo's profiles still know which are on
  const ids = old.filter((m) => !loose.includes(m)).map((m) => m.id);
  const list = game.library.map((pick, i) => {
    const m = kept.find((x) => x._idRow === Math.abs(pick));
    if (!m) throw new Error("not in mods.json: " + Math.abs(pick));
    const name = clean(m._sName), on = pick > 0, cat = (m._aSubCategory ?? m._aCategory)?._sName, character = !cat || cat === "Characters" ? null : cat;
    const group = character ?? "Skins", folder = (on ? "" : "DISABLED ") + name.replace(/[<>:"/\\\\|?*]/g, "");
    return { id: ids[i] ?? m._idRow.toString(16).padStart(32, "0"), game: game.id, name, folder, relPath: group + "/" + folder, path: dir + "\\\\" + group + "\\\\" + folder,
      enabled: on, character, group, source: { site: "gamebanana", modId: m._idRow, fileId: null, url: m._sProfileUrl, submitter: m._aSubmitter?._sName ?? null, fileName: null, remoteUpdated: m._tsDateUpdated ?? m._tsDateAdded },
      version: m._sVersion || null, installedAt: now - (i + 1) * 86400 * 2, sizeBytes: (24 + (m._idRow * 7) % 90) * 1048576, fileCount: 9 + m._idRow % 31, iniCount: 1,
      preview: picture(m), tags: [], notes: null, favorite: i === 0, nsfw: false, hasKeys: ${JSON.stringify(!STILL.includes(game.id))} && (i % 2 === 0 || i === 1), conflicts: 0, updateAvailable: false, outfit: null, outfitSet: false };
  });
  demoDb.mods.set(game.id, [...list, ...loose]);
  __shown.library([...demoDb.mods.values()].flat());
  // Problems: the broken mods, all of the kind whose fix was checked. A fix marks them done and goes into History. None in
  // the menu over the game: it would say so on their pictures
  const fixed = new Map(), since = game.broken ?? {}, broken = ${!!overlay} ? [] : Object.keys(since).map((id) => list.find((m) => m.source.modId === Number(id))).sort((a, b) => a.name.localeCompare(b.name));
  const from = (m) => since[m.source.modId], swaps = (m) => 3 + m.source.modId % 6, label = (m) => "Fixed " + m.name + " for the game update (" + swaps(m) + " hashes)";
  T.registerDemo({
    fixes_health: async () => broken.map((m) => ({ modId: m.id, name: m.name, enabled: m.enabled, status: fixed.has(m.id) ? "fixed" : "broken", since: from(m), tool: null, swaps: swaps(m), needsAuthor: false, tried: null, reviewed: true,
      reasons: fixed.has(m.id) ? ["gachamod swapped the outdated hashes"] : ["Body", "Hair"].map((part) => "Uses " + m.character + "'s " + part + " hash from before " + from(m)) })),
    fixes_apply: async ({ ids }) => {
      await new Promise((r) => setTimeout(r, 700));
      const changed = broken.filter((m) => ids.includes(m.id) && !fixed.has(m.id));
      for (const m of changed) fixed.set(m.id, Math.floor(Date.now() / 1000));
      T.demoEmit("library-changed", { game: game.id });
      return { skipped: [], changed: changed.map((m) => ({ modId: m.id, name: m.name, backup: { id: "fix-" + m.id, game: game.id, modId: m.id, modDir: m.path, files: ["merged.ini"], created: [], label: label(m), at: fixed.get(m.id) } })) };
    },
    fixes_history: async () => [...fixed].map(([id, at], i) => { const m = broken.find((b) => b.id === id); return { id: i + 1, modId: id, name: m.name, at, what: label(m), tool: "", files: 1, backup: "fix-" + id, gone: false, undone: false, moved: false, redo: null, touched: ["merged.ini"] }; }).reverse(),
  });
  const pic = (id) => picture(kept.find((m) => m._idRow === id));
  let profiles = await T.call("profiles_list", { game: game.id });
  if (profiles.length < 2) { await T.call("profile_create", { game: game.id, name: game.second.name, copyFrom: null }); profiles = await T.call("profiles_list", { game: game.id }); }
  const [a, b] = profiles;
  await T.call("profile_update", { id: a.id, patch: { icon: "icon:star", color: "#8b5cf6", description: tr("What I play with most days"), hotkey: "Ctrl+Alt+1", banner: pic(game.banners[0]) } });
  await T.call("profile_capture", { id: a.id });
  await T.call("profile_update", { id: b.id, patch: { ...game.second, hotkey: "Ctrl+Alt+2", banner: pic(game.banners[1]) } });
  await S.refreshGames();
  // Home leads with a grid of mods, one of the layouts a player can pick
  await (await load("/src/screens/home/layout.ts")).homeLayoutPref.set({ order: ["start", "browser"], hidden: ["foryou", "followed", "updates", "subscribed", "hq", "characters", "recent", "likes"], v: 2 });
  // the menu over the game sorted the demo's own mods by character before the swap: do it again
  await T.call("live_set_all", { game: game.id, on: false });
  if (!${JSON.stringify(STILL)}.includes(game.id)) await T.call("live_set_all", { game: game.id, on: true });
  T.demoEmit("library-changed", { game: game.id });
  return true;
})()`;

/** Leaves only what the fix card is about in Mods > Problems: the mods a game update broke. In the games without fixes for
 *  that (STILL), three things gachamod does find in their mods (crates/gacha-core/src/paks/checks.rs): mods with a
 *  file that is only partly there (`cut`), two mods of one character (`clash`) and a mod with several versions in it (`versions`). */
const PROBLEMS = { sp: { cut: [758581, 758463], clash: [760919, 759277], versions: 761882 }, nte: { cut: [750272, 750647], clash: [681278, 677121], versions: 685158 } };
export const onlyProblems = (id) => `(async () => { ${APP}
  const its = ${JSON.stringify(PROBLEMS[id] ?? null)}, game = ${JSON.stringify(id)}, start = Date.now() / 1000;
  const mod = (id) => demoDb.mods.get(game).find((m) => m.source?.modId === id), picked = new Set();
  const row = (m, problem) => ({ modId: m.id, name: m.name, enabled: m.enabled, source: m.source, problems: [{ ini: null, fix: null, ...problem }] });
  const sets = ["0 - Main/Coat_P", "0 - Main/Coat_NoHat_P", "0 - Main/Coat_Short_P"];
  T.registerDemo({
    keys_clashes: async () => [],
    lint_scan: async () => (its ? [
      ...its.cut.map(mod).filter((m) => m.installedAt < start - 3600).map((m) => row(m, { kind: "cut_off", severity: "bad", detail: "Coat_P.ucas is only partly there, so the game can't load this mod. Install it again" })),
      row(mod(its.versions), { kind: "versions", severity: "warn", detail: "This mod has 3 versions of the same thing, and only one can show: Coat_P, Coat_NoHat_P, and Coat_Short_P. The game gets Coat_P until you pick one", fix: { kind: "version", ini: sets[0], from: null, to: null, inis: sets } }),
    ] : []),
    conflicts_scan: async () => {
      const two = its?.clash.map(mod) ?? [], ids = ["8f1c02d95be7a64300000001", "c35a90be17d2f84100000001"];
      return two.length && two.every((m) => m.enabled) ? [{ mods: two.map((m) => ({ modId: m.id, name: m.name, shared: 2, parts: ids })), hashes: ids, character: two[0].character, ignored: false }] : [];
    },
  });
  T.demoEmit("library-changed", { game });
  return true;
})()`;

export const js = {
  go: (route) => `(async () => { ${APP} S.go(${JSON.stringify(route)}); return true; })()`,
  /** Presses the first button whose words start with one of the labels (English, looked up in the app's language). */
  press: (labels, inside = "body") => `(async () => { ${APP}
    const want = ${JSON.stringify(labels)}.flatMap((l) => [l, tr(l)]);
    const b = [...document.querySelectorAll(${JSON.stringify(inside)} + " button, " + ${JSON.stringify(inside)} + " [role=button]")].find((x) => want.some((w) => x.textContent.trim().startsWith(w)));
    b?.click(); return !!b; })()`,
  /** Scrolls the panel whose title starts with \`title\` to the top of what scrolls. */
  top: (title) => `(async () => { ${APP}
    const h = [...document.querySelectorAll(".panel-t, h2, h3")].find((e) => e.textContent.trim().startsWith(tr(${JSON.stringify(title)})));
    const panel = h?.closest("section, .panel") ?? h;
    let sc = panel?.parentElement;
    while (sc && !(sc.scrollHeight > sc.clientHeight && /auto|scroll/.test(getComputedStyle(sc).overflowY))) sc = sc.parentElement;
    if (!panel || !sc) return false;
    const bars = [...document.querySelectorAll("*")].filter((e) => /sticky|fixed/.test(getComputedStyle(e).position))
      .map((e) => e.getBoundingClientRect()).filter((r) => r.height && r.top < 160 && r.bottom < innerHeight / 3 && r.left < innerWidth * 0.6 && r.right > innerWidth * 0.4);
    sc.scrollTop += panel.getBoundingClientRect().top - Math.max(sc.getBoundingClientRect().top, ...bars.map((r) => r.bottom)) - 12;
    return true; })()`,
};


/** Waits for the page to finish: no splash, nothing waiting on GameBanana, no placeholders, every picture on screen in.
 *  Throws when a picture never comes, so no crop is saved with holes in it. */
export async function settle(page, ms = 60000) {
  const PENDING = `(() => {
    const on = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.bottom > 0 && r.top < innerHeight; };
    // an <img> the app hasn't given its address yet counts as complete: not one that's outside a row that scrolls
    const seen = (i) => { const r = i.getBoundingClientRect(); return document.elementsFromPoint(r.x + r.width / 2, r.y + r.height / 2).some((e) => e === i || e === i.parentElement); };
    const e = [...document.querySelectorAll(".splash, .waiting, .skel, [aria-busy=true]")].find((e) => on(e) && !/mod sizes/.test(e.textContent)) ?? [...document.images].find((i) => on(i) && (!i.complete || (i.matches("[data-loading]") && seen(i))))
      ?? [...document.querySelectorAll(".gb-card")].find((c) => on(c) && ![...c.querySelectorAll("img")].some((i) => i.naturalWidth > 100)); // one that failed counts as complete
    return e ? (e.getAttribute("class") || e.tagName) + " " + (e.textContent || e.src || "").trim().slice(0, 80) : ""; })()`;
  if (!await page.until("!" + PENDING, ms)) throw new Error("still waiting for " + await page.js(PENDING));
  await sleep(1100);
}


/** Loads the demo on a game, past its first-start screens, with its library swapped. `theme`: another look than the
 *  game's own. `overlay`: the menu over the game instead of the app. */
export async function openApp(page, id, { size, scale = 2, theme, overlay }) {
  const game = GAMES.find((g) => g.id === id);
  await page.size(size[0], size[1], scale);
  // light or dark as each game's own menus are, whatever Windows on this PC is set to
  const seed = { "gm.schemeMode": "game", "gm.game": id, "gm.view": "home", "gm.intro": "0", "gm.tour": "done", "gm.lang": "en", "gm.side.collapsed": "0", [`gm.lib.${id}`]: '{"sort":"character"}',
    [`overlay.recent.${id}`]: JSON.stringify([game.who]), ...(theme ? { [`gm.theme.${id}`]: theme } : {}),
    ...(game.scenario ? { "gm.demo.scenario": JSON.stringify(game.scenario) } : {}) };
  if (page.script) await page.send("Page.removeScriptToEvaluateOnNewDocument", { identifier: page.script });
  page.script = (await page.send("Page.addScriptToEvaluateOnNewDocument", { source: watching(KEPT[game.id] ?? []) + before(game, seed) })).identifier;
  await page.send("Page.navigate", { url: "about:blank" });
  await page.send("Page.navigate", { url: DEMO + (overlay ? "#overlay" : "") });
  if (!await page.until(`document.querySelector("#root > *") && !document.querySelector(".splash")`, 60000)) throw new Error("the app didn't start");
  await sleep(600);
  await page.js(dress(game, overlay));
  if (overlay) {
    // the demo has no game behind the menu, so the game's GameBanana banner stands in for it
    await page.js(`(async () => { ${APP}
      const GB = await load("/src/lib/gamebanana.ts");
      const banner = (await GB.gameInfo(${game.gb}).catch(() => null))?.banner;
      if (banner) document.documentElement.style.setProperty("background", '#111 url("' + banner + '") center / cover no-repeat', "important");
      T.demoEmit("overlay-open", { game: ${JSON.stringify(id)} });
      return true; })()`);
  } else {
    await page.js(js.press(["Start"]));
    await page.js(js.press(["No thanks"]));
    // no pointers for somebody who just set gachamod up (shell/hints.ts), and NTE with its mod loader in place
    await page.js(`(async () => { ${APP} const { doneHint } = await load("/src/shell/hints.ts");
      for (const h of ["browse", "install", "downloads"]) { doneHint(h); await new Promise((r) => setTimeout(r, 60)); }
      if (${id === "nte"}) { await T.call("pak_loader_set", { game: "nte", on: true }); await S.refreshGames(); }
      S.setGame(${JSON.stringify(id)}); S.go("home"); return true; })()`);
    if (await page.until(`document.querySelector(".fmt-intro")`, 2500)) await page.js(js.press(["Done"], ".fmt-intro"));
    // Home opens again after the choice to hide mods for adults, as it does for a player who made it before
    await page.js(js.go({ view: "downloads" }));
    await sleep(500);
    await page.js(js.go({ view: "home" }));
  }
  await settle(page);
}
