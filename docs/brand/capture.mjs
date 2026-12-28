// Takes the pictures of the app that the cards (cards.html) are made from. It opens the browser demo
// in headless Chrome, game by game, each in its own theme, and saves captures/<game>-<name>.webp with
// captures/index.json listing every file: its size, what it shows, where its parts are and whose mods can be seen in it
// (`seen`, from shown.mjs: render.mjs makes the pictures' lists for the credits from it).
//
//   npx vite --port 1451 --strictPort             the demo, in another terminal (DEMO=<address> for another one)
//   node docs/brand/capture.mjs                   everything
//   node docs/brand/capture.mjs zzz browse        only what the words match: a game, a picture or game-picture
//   node docs/brand/capture.mjs --lang zh-CN gi   the app in another language, into captures/zh-CN/
//
// Nothing comes from GameBanana's live lists, and the demo's own library is swapped: every mod shown is one picked by
// eye with mods.mjs (mods.json), because each has to be fully dressed. A new mod goes through that script first.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, pool, sleep } from "./chrome.mjs";
import { look, watching } from "./shown.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const at = args.indexOf("--lang");
const LANG = at >= 0 ? args.splice(at, 2)[1] : "en";
const DEMO = process.env.DEMO || "http://localhost:1451/";
const OUT = LANG === "en" ? join(HERE, "captures") : join(HERE, "captures", LANG);
const KEPT = JSON.parse(readFileSync(join(HERE, "mods.json"), "utf8"));
const QUALITY = 92;
/** Mods that have credit already (credits.mjs): the newer cards pick from these where a game has enough of them. */
const CREDITED = new Set(JSON.parse(readFileSync(join(HERE, "credits.json"), "utf8")).mods.map((m) => m.id));
/** Their pages say no to reuse, or to ask first: ASK in site/scripts/demo.mjs. */
const ASK = new Set(JSON.parse(readFileSync(join(HERE, "../../site/scripts/demo.mjs"), "utf8").match(/^const ASK = (\[[^\]]*\]);/m)[1]));
const credited = (game) => { const free = (KEPT[game.id] ?? []).filter((m) => !ASK.has(m._idRow)), some = free.filter((m) => CREDITED.has(m._idRow)); return some.length >= 6 ? some : free; };

/** A game's setup in the demo. `library`: the mods installed, by GameBanana id (negative: off), in the order the demo
 *  keeps them. The first two clash in Conflicts and the sixth to ninth are the broken ones in Fixes. `who`: the
 *  character with the most skins, for its page and the menu over the game. `second`: the other profile. `banners`: the profiles'
 *  pictures, [id, which of its pictures] where the first one loses its head in that shape. `pak`: the game
 *  reads .pak mods when it starts, so nothing in it has keys or toggles. `scenario`: what the demo has to show the game
 *  (src/lib/demo/scenario.ts). */
const GAMES = [
  { id: "gi", gb: 8552, who: "Furina", library: [482033, 449850, 420426, 469700, 489409, 633206, 509492, 493086, 554446, -480654, -499833, -506263, -484828],
    second: { name: "Fontaine nights", description: "Furina and Neuvillette for the Fontaine quests", icon: "icon:waves", color: "#4f7cff" }, banners: [482033, 480654] },
  { id: "hsr", gb: 18366, who: "Stelle", dir: "D:\\Games\\Star Rail Game", importer: "SRMI", library: [547745, 556313, 555327, 509728, 605291, 508460, 549047, 540936, 572142, -562299, -506885, -493439, -665995],
    second: { name: "Express nights", description: "Robin and Acheron for the long fights", icon: "icon:moon", color: "#a596f5" }, banners: [556313, 547745] },
  { id: "zzz", gb: 19567, who: "Hoshimi Miyabi", library: [565408, 593362, 583065, 612616, 638353, 576390, 689529, 608108, 687961, -615499, -610957, -563440, -563850, -527379],
    second: { name: "Section 6", description: "Miyabi, Soldier 11, and the coats", icon: "icon:sword", color: "#3aa7a3" }, banners: [593362, 565408] },
  { id: "ww", gb: 20357, who: "Rover Male", library: [610601, 592726, 602416, 572343, 598073, 600476, 597973, 581948, 525127, -526856, -596145, -633378, -613561],
    second: { name: "Tower team", description: "Rover, Zani, and Cartethyia", icon: "icon:lightning", color: "#ffb547" }, banners: [592726, 610601] },
  { id: "ef", gb: 21842, who: "Gilberta", library: [691126, 655397, 664897, 667352, 692866, 654432, 649388, 652062, 652310, -749333, -652445],
    second: { name: "Off duty", description: "Casual clothes for the base", icon: "icon:coffee", color: "#f2e33a" }, banners: [655397, 652062] },
  { id: "hi3", gb: 10349, who: "Raiden Mei", dir: "D:\\Games\\Honkai Impact 3rd Game", importer: "HIMI", library: [628928, 523829, 638839, 573902, 676670, -568448],
    second: { name: "Abyss", description: "Mei with horns", icon: "icon:flame", color: "#59c3f5" }, banners: [628928, 573902] },
  { id: "pgr", gb: 19942, community: true, dir: "D:\\Games\\Punishing Gray Raven", library: [723459, 733648, 729620, 751235, -714795],
    second: { name: "Devil hunters", description: "Dante and Vergil", icon: "icon:sword", color: "#e8433d" }, banners: [723459, 729620] },
  { id: "p5x", gb: 20149, community: true, dir: "D:\\Games\\P5X", library: [647337, 694217, 731732, 720533, -621171],
    second: { name: "Velvet Room", description: "Blue for everyone", icon: "icon:moon", color: "#3d6fb6" }, banners: [688927, 647337] },
  { id: "gf2", gb: 19494, community: true, dir: "D:\\Games\\GF2Exilium", library: [583287, 565873, 567049, 566400, -566549],
    second: { name: "Recolors", description: "New paint, same squad", icon: "icon:star", color: "#3aa7a3" }, banners: [583287, 567049] },
  { id: "idv", gb: 19670, community: true, dir: "D:\\Games\\Identity V", library: [574673, 576458, 610387, 618870, -575924],
    second: { name: "Hunters", description: "Joker and Mary", icon: "icon:flame", color: "#b9a77a" }, banners: [618870, 576458] },
  { id: "ss", gb: 23629, community: true, dir: "D:\\Games\\Stella Sora", library: [741898],
    second: { name: "Swords", description: "Chitose only", icon: "icon:sword", color: "#7fb7ff" }, banners: [741898, 736093] },
  { id: "sp", gb: 24145, who: "Munin", pak: true, scenario: { sp: true }, library: [760919, -759277, 758581, 761490, 758463, 761882, 761715],
    second: { name: "Night shift", description: "Officers and detectives", icon: "icon:moon", color: "#6ea3d0" }, banners: [[761715, 4], [761882, 2]], behind: [760919, 2] },
  { id: "nte", gb: 23012, who: "Sakiri", pak: true, scenario: { nte: true }, library: [681278, 685158, 685300, 756873, 750272, -674771, -674492],
    second: { name: "Night drive", description: "Gojo and the city", icon: "icon:moon", color: "#fe478f" }, banners: [685300, 685158] },
];

/** The second profile in Chinese, for Caimogu's games. */
const ZH_SECOND = {
  gi: { name: "枫丹之夜", description: "芙宁娜和那维莱特，枫丹任务专用" },
  zzz: { name: "六课", description: "雅、11 号，全员大衣" },
  ww: { name: "深塔队", description: "漂泊者、赞妮、卡提希娅" },
  ef: { name: "休假中", description: "基地里穿的便装" },
};

const XXMI = GAMES.filter((g) => !g.community && !g.pak).map((g) => g.id), PAK = GAMES.filter((g) => g.pak).map((g) => g.id);

// ── code that runs in the page ──

// The app's own modules, the same instances the page runs: Vite stamps the addresses (?t=...) after an edit, so each
// is read from what the page loaded. `tr` is the app's t(), so a label is found in any language.
const APP = `const load = (p) => import(performance.getEntriesByType("resource").map((e) => e.name).find((n) => new URL(n).pathname === p) ?? p);
  const tr = (await load("/src/lib/i18n/index.ts")).t;
  const S = await load("/src/lib/store.ts"), T = await load("/src/lib/tauri.ts"), P = await load("/src/lib/prefs.ts");
  const { demoDb } = await load("/src/lib/demo/db.ts");`;

const has = (game, m) => Number(game.library.some((id) => Math.abs(id) === m._idRow));

/** Runs before the app: GameBanana's lists answer with the kept mods only, Vite's reload socket stays shut (it would
 *  restart the page when somebody saves a file), and toasts never show. */
const before = (game, seed, mods = KEPT[game.id] ?? []) => `(() => {
  if (!location.href.startsWith(${JSON.stringify(DEMO)})) return;
  for (const [k, v] of Object.entries(${JSON.stringify(seed)})) localStorage.setItem(k, v);
  // the ones not installed first, so Browse starts with mods to get
  const kept = ${JSON.stringify([...mods].sort((a, b) => has(game, a) - has(game, b)))};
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
    if (path.startsWith("Tool/Index")) return answer({ _aMetadata: { _nRecordCount: 0, _bIsComplete: true, _nPerpage: 50 }, _aRecords: [] });
    if (!isList) return real(input, init);
    const words = (q.get("_sSearchString") ?? "").toLowerCase();
    const list = kept.filter((m) => (!q.get("_aFilters[Generic_Category]") || inCategory(m, q.get("_aFilters[Generic_Category]")))
      && (!q.get("_aFilters[Generic_Submitter]") || String(m._aSubmitter?._idRow) === q.get("_aFilters[Generic_Submitter]"))
      && m._sName.toLowerCase().includes(words));
    const first = Number(q.get("_nPage") ?? 1) === 1;
    return answer({ _aMetadata: { _nRecordCount: list.length, _bIsComplete: true, _nPerpage: 50 }, _aRecords: first ? list : [] });
  };
  document.addEventListener("DOMContentLoaded", () => {
    document.head.append(Object.assign(document.createElement("style"), { textContent: ".toasts, .apptip { display: none !important }" }));
  });
})()`;

/** Swaps the demo's library for the game's picked mods, sets the game up and gives its profiles hotkeys. */
const dress = (game) => `(async () => {
  ${APP}
  const game = ${JSON.stringify(game)}, kept = ${JSON.stringify(KEPT[game.id] ?? [])};
  await P.nsfwPref.set("hide");
  await (await load("/src/screens/browse/bannerPicks.ts")).bannerPref.set(false);
  demoDb.settings.set("onboarded", "1");
  demoDb.settings.set("ai.intro", "done");
  // no snow or bats in a picture that stays up all year
  await (await load("/src/lib/fun.ts")).seasonPref.set("off");
  await P.jsonPref("hints.done", []).set(["browse", "install", "downloads"]);
  const row = demoDb.games.find((g) => g.id === game.id);
  row.importerVersion = row.importerLatest;
  // the demo's made-up problems would put a red number in the sidebar of every picture; Fixes brings its own (fixing)
  T.registerDemo({ lint_scan: () => [], conflicts_scan: () => [], fixes_health: () => [] });
  if (game.dir) {
    const importerDir = game.importer ? "D:\\\\XXMI Launcher\\\\" + game.importer : game.dir.replace("Games", "3DMigoto");
    await T.call("game_set_paths", { game: game.id, paths: { gameDir: game.dir, importerDir } });
    await T.call("game_set_shown", { game: game.id, shown: true });
  }
  const picture = (m, n = 0) => { const i = m._aPreviewMedia._aImages[n]; return i._sBaseUrl + "/" + (i._sFile800 ?? i._sFile); };
  const clean = (s) => s.replace(/^[^\\p{L}\\p{N}"'(\\[]+/u, "").replace(/\\s*[\\[({][^\\])}]*[\\])}]\\s*$/, "").trim();
  // the skins that switch in game are kept by mod, so they go before the swap and come back after it
  await T.call("live_set_all", { game: game.id, on: false });
  const old = demoDb.mods.get(game.id) ?? [], now = Math.floor(Date.now() / 1000), dir = row?.modsDir ?? "D:\\\\Mods";
  const loose = old.filter((m) => !m.character && !m.source);
  // each keeps the id of the mod it stands in for, so the demo's profiles still know which are on
  const ids = old.filter((m) => !loose.includes(m)).map((m) => m.id);
  const list = game.library.map((pick, i) => {
    const m = kept.find((x) => x._idRow === Math.abs(pick));
    if (!m) throw new Error("not in mods.json: " + Math.abs(pick));
    const name = clean(m._sName), on = pick > 0, character = game.community ? null : (m._aSubCategory ?? m._aCategory)?._sName ?? null;
    const group = character ?? "Skins", folder = (on ? "" : "DISABLED ") + name.replace(/[<>:"/\\\\|?*]/g, "");
    return { id: ids[i] ?? m._idRow.toString(16).padStart(32, "0"), game: game.id, name, folder, relPath: group + "/" + folder, path: dir + "\\\\" + group + "\\\\" + folder,
      enabled: on, character, group, source: { site: "gamebanana", modId: m._idRow, fileId: null, url: m._sProfileUrl, submitter: m._aSubmitter?._sName ?? null, fileName: null, remoteUpdated: m._tsDateUpdated ?? m._tsDateAdded },
      version: m._sVersion || null, installedAt: now - (i + 1) * 86400 * 2, sizeBytes: (24 + (m._idRow * 7) % 90) * 1048576, fileCount: 9 + m._idRow % 31, iniCount: 1,
      preview: picture(m), tags: [], notes: null, favorite: i === 0, nsfw: false, hasKeys: !game.pak && (i % 2 === 0 || i === 1), conflicts: 0, updateAvailable: false, outfit: null, outfitSet: false };
  });
  demoDb.mods.set(game.id, [...list, ...loose]);
  __shown.library([...demoDb.mods.values()].flat());
  if (!game.pak) await T.call("live_set_all", { game: game.id, on: true });
  // Home's For you comes from the creators the player follows: the ones of the mods not installed
  await P.creatorsPref.set(Object.fromEntries(kept.filter((m) => !list.some((x) => x.source.modId === m._idRow)).slice(0, 20)
    .map((m) => [m._aSubmitter._idRow, { id: m._aSubmitter._idRow, name: m._aSubmitter._sName, avatar: m._aSubmitter._sAvatarUrl ?? null, sub: true, at: Date.now(), seen: now }])));
  const pic = (pick) => { const [id, n] = [pick].flat(); return picture(kept.find((m) => m._idRow === id), n); };
  let profiles = await T.call("profiles_list", { game: game.id });
  if (profiles.length < 2) { await T.call("profile_create", { game: game.id, name: game.second.name, copyFrom: null }); profiles = await T.call("profiles_list", { game: game.id }); }
  const [a, b] = profiles;
  await T.call("profile_update", { id: a.id, patch: { icon: "icon:star", color: "#8b5cf6", ${LANG === "zh-CN" ? 'name: "默认", description: "平时常用"' : 'description: "What I play with most days"'}, hotkey: "Ctrl+Alt+1", banner: pic(game.banners[0]) } });
  await T.call("profile_capture", { id: a.id });
  await T.call("profile_update", { id: b.id, patch: { ...game.second, ...${JSON.stringify(LANG === "zh-CN" ? ZH_SECOND[game.id] ?? {} : {})}, hotkey: "Ctrl+Alt+2", banner: pic(game.banners[1]) } });
  demoDb.profiles.get(game.id)[1].updatedAt = now - 4 * 86400;
  await S.refreshGames();
  T.demoEmit("library-changed", { game: game.id });
  return true;
})()`;

const js = {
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

/** What the page still waits for: a splash, GameBanana, placeholders or pictures on screen. "" when it's done. */
const PENDING = `(() => {
  const on = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.bottom > 0 && r.top < innerHeight; };
  // a picture counts when nothing else covers its middle: strips and pages keep some that are never seen, and the last
  // character of Browse's strip (gb-ch-img) waits for a scroll
  const seen = (e) => { const r = e.getBoundingClientRect(), top = on(e) && document.elementFromPoint(r.x + r.width / 2, Math.min(r.y + r.height / 2, innerHeight - 1)); return !!top && (top.contains(e) || !!e.closest("[role=button], button, a")?.contains(top)); };
  const e = [...document.querySelectorAll(".splash, .waiting, .skel, [aria-busy=true], .gb-img-broken")].find(on) ?? [...document.querySelectorAll("img[data-loading]:not(.gb-ch-img *)")].find(seen) ?? [...document.images].find((i) => !i.complete && on(i));
  if (!e && /Waiting on GameBanana|正在等待 GameBanana/.test(document.querySelector(".titlebar")?.innerText ?? "")) return "GameBanana";
  return e ? (e.getAttribute("class") || e.tagName) + " " + (e.textContent || e.src || (e.parentElement?.className ?? "") + " " + Math.round(e.getBoundingClientRect().x) + "," + Math.round(e.getBoundingClientRect().y)).trim().slice(0, 60) : "";
})()`;

/** Waits for the page to finish, up to `ms`. Gives what it was still waiting for, "" for nothing. */
async function settle(page, ms = 25000) {
  await page.until(`!${PENDING}`, ms);
  await sleep(1100);
  return page.js(PENDING);
}

/** Puts the first mod of Browse in the queue, part way through its download. */
const installing = (game) => `(async () => { ${APP}
  const m = ${JSON.stringify(KEPT[game.id]?.find((x) => !has(game, x)) ?? null)};
  if (!m) return false;
  const item = { id: 1, req: { game: ${JSON.stringify(game.id)}, gbModId: m._idRow, fileId: 1, url: "", fileName: "mod.zip", size: 48e6, thumb: null, alternates: [],
    meta: { name: m._sName, character: null, category: null, version: null, previewUrl: null, nsfw: false, source: { site: "gamebanana", modId: m._idRow, fileId: 1, url: m._sProfileUrl, submitter: m._aSubmitter._sName, fileName: "mod.zip", remoteUpdated: null } } }, addedAt: 0, finishedAt: null, state: "downloading", received: 31e6, total: 48e6 };
  T.demoEmit("queue", { items: [item], summary: { running: 1, waiting: 0, needsChoice: 0, done: 0, failed: 0 } });
  return true; })()`;

// ── the pictures ──

/** The version each game's fix data reaches (docs/brand/brand.md, "True things to keep true"). */
const FIXED_TO = { zzz: "3.3", ww: "3.7" };

/** Fixes' rows: five mods the app can fix by itself, so one can be fixed and the others still have their button. */
const fixing = (game) => `(async () => { ${APP}
  const some = demoDb.mods.get(${JSON.stringify(game.id)}).filter((m) => m.source && m.enabled).slice(0, 5), done = new Set(), since = ${JSON.stringify(FIXED_TO[game.id])};
  const row = (m, what) => ({ modId: m.id, name: m.name, enabled: true, needsAuthor: false, tried: null, reviewed: true, tool: null,
    ...(done.has(m.id) ? { status: "fixed", reasons: ["gachamod swapped the outdated hashes"], since: null, swaps: 0 }
      : { status: "broken", reasons: what.map((w) => "Uses " + m.character + "'s " + w + " hash from before " + since), since, swaps: what.length }) });
  T.registerDemo({
    fixes_health: () => some.map((m, i) => row(m, [["Body"], ["Body", "Hair"], ["Hair"], ["Body"], ["Hair"]][i])),
    fixes_apply: ({ ids }) => { ids.forEach((id) => done.add(id)); return { skipped: [], changed: some.filter((m) => ids.includes(m.id)).map((m) => ({ modId: m.id, name: m.name,
      backup: { id: "fix-" + m.id, game: ${JSON.stringify(game.id)}, modId: m.id, modDir: m.path, files: ["mod.ini"], created: [], label: "Fixed " + m.name, at: Math.floor(Date.now() / 1000) } })) }; },
  });
  await (await load("/src/lib/fixes.ts")).reloadHealth(${JSON.stringify(game.id)}, true);
  return true; })()`;

/** The managers found on the demo's PC, per game: [name, its mods, its presets]. Only ones docs/managers.md lists for
 *  the game. IMM has its own row, which moves the mods. */
const MANAGERS = {
  gi: [["JASM", 31, 4], ["XX Mod Manager", 20, 3], ["Nahida Desktop", 24, 2], ["GIMM", 12, 0]],
  hsr: [["JASM", 26, 3], ["XX Mod Manager", 14, 2], ["FlairX Mod Manager", 19, 0], ["Nahida Desktop", 11, 1]],
  zzz: [["JASM", 31, 4], ["XX Mod Manager", 20, 3], ["Peaky Mod Manager", 16, 2], ["ModDeck", 26, 2]],
  ww: [["JASM", 22, 3], ["XX Mod Manager", 17, 2], ["WuWa Mod Manager", 24, 1], ["ModDeck", 12, 2]],
  ef: [["JASM", 18, 2], ["ModDeck", 14, 3], ["Hestia", 21, 0], ["Nahida Desktop", 9, 1]],
  hi3: [["FlairX Mod Manager", 23, 0], ["Nahida Desktop", 12, 2]],
};
/** The .pak games' managers keep their mods in folders of their own: [name, its mods, their MB]. */
const PAK_MANAGERS = {
  sp: [["Aurora Launcher", 14, 310], ["Silverium", 9, 180], ["Silver Palace Mod Manager", 6, 96], ["the game's folder", 3, 41]],
  nte: [["Aurora Launcher", 17, 640], ["the game's folder", 4, 85]],
};
const managers = (game) => `(async () => { ${APP}
  const list = ${JSON.stringify(MANAGERS[game.id] ?? PAK_MANAGERS[game.id])}, pak = ${!!game.pak};
  T.registerDemo({
    migrate_detect: ({ game }) => game !== ${JSON.stringify(game.id)} ? [] : list.map(([name, mods, more], i) => ({ id: name === "the game's folder" ? "byhand" : "m" + i, name, place: "", library: pak ? "D:\\\\Mods" : null, inside: pak ? 0 : mods, outside: pak ? mods : 0, outsideBytes: pak ? more * 1e6 : 0, presets: pak ? 0 : more, details: 0, running: false, notes: [] })),
    imm_detect: () => ({ found: true, dir: "", games: ${game.id === "hi3" || game.pak ? "[]" : `[{ game: ${JSON.stringify(game.id)}, config: "", mods: 23, enabled: 9, withSource: 18 }]`}, running: false }),
    nrmm_detect: () => ({ found: false, settings: "", games: [], running: false }),
  });
  return true; })()`;

/** A mod with four toggles, set: what the app reads from a mod whose ini names them. */
const toggles = (game) => `(async () => { ${APP}
  const real = await T.call("mod_inspect", { game: ${JSON.stringify(game.id)}, id: demoDb.mods.get(${JSON.stringify(game.id)})[0].id });
  const row = (label, current, values = ["0", "1"]) => ({ ini: "mod.ini", var: label.toLowerCase().replace(" ", ""), persist: true, default: "0", current, values, label, kind: values.length === 2 ? "switch" : "list" });
  T.registerDemo({ mod_inspect: ({ id }) => ({ ...real, modId: id, conflicts: [], problems: [], readmes: [], merged: null,
    vars: [row("Hat", "1"), row("Glasses", "0"), row("Cape", "1"), row("Hair color", "2", ["0", "1", "2", "3"])] }) });
  return true; })()`;

const SMALL = { scale: 2.5, seed: { "gm.side.collapsed": "1" } };

/** Three downloads, the first moved to another of GameBanana's servers, in the app's own words for it
 *  (crates/gacha-core/src/download.rs). */
const moving = (game) => `(async () => { ${APP}
  const list = ${JSON.stringify(credited(game).filter((x) => !has(game, x)).slice(0, 3))};
  const items = list.map((m, i) => ({ id: i + 1, req: { game: ${JSON.stringify(game.id)}, gbModId: m._idRow, fileId: 1 + i, url: "", fileName: "mod.zip", size: [48e6, 22e6, 36e6][i], thumb: m._aPreviewMedia._aImages[0]._sBaseUrl + "/" + (m._aPreviewMedia._aImages[0]._sFile220 ?? m._aPreviewMedia._aImages[0]._sFile), alternates: [],
    meta: { name: m._sName, character: null, category: null, version: null, previewUrl: null, nsfw: false, source: { site: "gamebanana", modId: m._idRow, fileId: 1 + i, url: m._sProfileUrl, submitter: m._aSubmitter._sName, fileName: "mod.zip", remoteUpdated: null } } },
    addedAt: 0, finishedAt: null, state: i ? "waiting" : "downloading", received: i ? 0 : 31e6, total: i ? null : 48e6, ...(i ? {} : { progress: { step: "Moved to another GameBanana server, the last one sent 412 KB/s" } }) }));
  T.demoEmit("queue", { items, summary: { running: 1, waiting: 2, needsChoice: 0, done: 0, failed: 0 } });
  return true; })()`;

/** ReShade on, and OptiScaler where the game takes it (crates/gacha-core/src/reshade.rs). `listed`: XXMI has the line. */
const graphics = (game) => `(async () => { ${APP}
  for (const k of ["reshade", "listed", "optiscaler"]) demoDb.settings.set(${JSON.stringify(game.id)} + "." + k, "1");
  return true; })()`;

/** Storage counts every game's mods: only this game's, whose pictures are picked. */
const alone = (game) => `(async () => { ${APP}
  for (const k of [...demoDb.mods.keys()]) if (k !== ${JSON.stringify(game.id)}) demoDb.mods.set(k, []);
  return true; })()`;

/** Browse with only mods to get in its first two rows, for the games with few picked mods. */
const TO_GET = { sp: [758581, 758463, 761882, 760760, 761445, 757630], nte: [750647, 677121, 735448, 675288, 680590, 740826] };

/** A short library for For you, in the games with few picked mods, so there's more left to suggest. */
const FEW = { sp: [760919, 758581], nte: [681278, 685158], hi3: [628928, 523829] };

/** What each picture shows, the games it is taken in, its window (page pixels; saved at \`scale\` times that), how to get
 *  there and the parts of it worth cropping to, by selector, whose places go into index.json. */
const SHOTS = [
  { name: "home", shows: "Home: Play, profiles, mods for you", go: { view: "home" }, boxes: { cards: ".gb-grid" } },
  { name: "browse", shows: "Browse: a grid of mods", go: { view: "browse" }, boxes: { card: ".gb-card", grid: ".gb-grid" } },
  { name: "install", shows: "Browse with a mod open, its Install button and files", go: { view: "browse" },
    after: async (page) => { await page.js(`document.querySelectorAll(".gb-card")[0]?.click()`); } },
  { name: "mods", shows: "Mods: the library", games: XXMI, go: { view: "library", tab: "all" } },
  { name: "character", shows: "One character's page with its skins", games: XXMI, go: (g) => ({ view: "library", character: g.who }) },
  { name: "profiles", shows: "Profiles with their hotkeys", go: { view: "profiles" } },
  { name: "transfer", shows: "Settings: mods from other managers", games: XXMI, go: { view: "settings", section: "others" }, after: (page) => page.js(js.top("Mods from other managers")) },
  { name: "fixes", shows: "Problems: mods a game update broke", games: ["gi", "hsr", "zzz", "ww"], go: { view: "library", tab: "problems", section: "fixes" }, after: (page) => page.js(js.top("Fixes")) },
  { name: "storage", shows: "Settings: storage", games: XXMI, go: { view: "settings", section: "disk" }, after: (page) => page.js(js.top("Disk space")) },
  { name: "ingame", shows: "The menu over the game (F7): one character's skins", games: XXMI, hash: "#overlay", size: [960, 640] },
  { name: "keys", shows: "The key list over the game (F8)", games: XXMI, hash: "#overlay", size: [960, 640],
    after: async (page) => { await page.js(js.press(["Keys"], ".ov-top")); } },
  // for the cards: a smaller window, so what the title talks about can be large, with the sidebar folded. The app's
  // smallest is 760 wide; 570 is that with its zoom at 133%, 507 at 150%
  { name: "card-cover", shows: "Home, small window", ...SMALL, size: [760, 640], go: { view: "home" }, boxes: { card: ".gb-card", banner: ".home-quick-img" },
    after: (page) => page.until(`document.querySelector(".home-quick-img")`, 15000) },
  { name: "card-install", shows: "Browse, small window: one mod installing", library: TO_GET, ...SMALL, size: [860, 720], go: { view: "browse" }, boxes: { grid: ".gb-grid", card: ".gb-card" },
    // one downloading, and the pointer on the next, which brings out its Install button
    after: (page, g) => page.js(installing(g)), point: [".gb-card", 1, ".gb-card-quick"] },
  { name: "card-swap", shows: "The menu over the game, small window", games: ["gi", "zzz"], hash: "#overlay", size: [760, 620], scale: 2.5, boxes: { second: ".ov-cell:nth-child(2) .ov-tile", first: ".ov-tile" } },
  // Silver Palace has two skins of one character at most: the list beside them comes along
  { name: "card-menu", shows: "The menu over the game, narrow window: the list and one character's skins under each other", games: ["sp"], hash: "#overlay", size: [690, 640], scale: 2.5, boxes: { list: ".ov-tile" } },
  { name: "card-toggles", shows: "A mod's details, small window: its toggles", games: XXMI, ...SMALL, size: [507, 515], ready: toggles, go: { view: "library", tab: "all" },
    boxes: { drawer: ".mod-drawer", panel: ".mi-opts-panel" },
    after: async (page, g) => {
      await page.js(`(async () => { ${APP} (await load("/src/screens/library/actions.ts")).openDetails(demoDb.mods.get(${JSON.stringify(g.id)})[0], "keys"); return true; })()`);
      await page.until(`document.querySelector(".mi-opts")`, 15000);
      await sleep(1500);
      // the options right under the mod's name
      await page.js(`(() => { const p = document.querySelector(".mi-opts-panel"); let sc = p.parentElement;
        while (!(sc.scrollHeight > sc.clientHeight && /auto|scroll/.test(getComputedStyle(sc).overflowY))) sc = sc.parentElement;
        sc.scrollTop += p.getBoundingClientRect().top - sc.getBoundingClientRect().top - 10; return true; })()`);
    } },
  { name: "card-fix", shows: "Problems, small window: one mod just fixed, four with their button", games: ["zzz", "ww"], ...SMALL, size: [570, 900], ready: fixing,
    go: { view: "library", tab: "problems", section: "fixes" }, boxes: { list: "#fixes .tp-problem-list" },
    after: async (page) => {
      if (!await page.until(`document.querySelector("#fixes .tp-problem-list")`, 10000)) await page.js(js.press(["Check again"], "#fixes"));
      // the first press can come before the list knows its mods. A fixed row has only its name left to press on top
      for (let n = 0; n < 4; n++) {
        await page.js(js.press(["Attempt fix"], "#fixes li"));
        if (await page.until(`document.querySelector("#fixes li").querySelectorAll(".tp-problem-h button").length < 2`, 4000)) break;
      }
      await page.js(js.top("Fixes"));
    } },
  { name: "card-move", shows: "Mods from other managers, small window", games: [...XXMI, ...PAK], ...SMALL, size: (g) => (g.id === "hi3" ? [860, 600] : [1000, 900]), ready: managers, go: { view: "settings", section: "others" }, after: (page) => page.js(js.top("Mods from other managers")),
    boxes: { panel: "#others", rows: "#others .tp-imm-game:not(.tp-imm-all)" } },
  { name: "card-profiles", shows: "Profiles, small window", ...SMALL, size: [760, 600], go: { view: "profiles" }, boxes: { grid: ".profile-grid", card: ".profile-card" } },
  { name: "card-look", shows: "Mods in the game's own look, with the sidebar", games: PAK, size: [900, 640], scale: 2.5, seed: { "gm.side.collapsed": "0" }, go: { view: "library", tab: "all" } },
  { name: "card-look-light", shows: "The same in light", games: PAK, size: [900, 640], scale: 2.5, seed: (g) => ({ "gm.side.collapsed": "0", "gm.schemeMode": "light", [`gm.scheme.${g.id}`]: "light" }), go: { view: "library", tab: "all" } },
  { name: "card-storage", shows: "Settings: storage, small window", games: ["zzz", "gi", "hsr", "ww", "hi3", "ef", "nte", "sp"], ...SMALL, size: [1040, 800], ready: alone, go: { view: "settings", section: "disk" },
    boxes: { disk: "#disk", head: "#disk .st-head", rows: "#disk .st-rows" }, after: async (page) => {
      await page.until(`document.querySelector("#disk [role=radiogroup]") && !document.querySelector(".st-wait")`, 30000);
      // its suggestions put away, so the bars come right under the total
      for (let n = 0; n < 8; n++) { if (!await page.js(`(() => { const b = document.querySelector('#disk button[title="Hide this suggestion"], #disk button[aria-label="Hide this suggestion"]'); b?.click(); return !!b; })()`)) break; await sleep(300); }
      await page.js(js.top("Disk space")); } },
  { name: "card-downloads", shows: "Downloads, small window: one moved to a faster server", games: ["zzz", "gi", "hsr", "ww", "hi3", "ef", "nte", "sp"], ...SMALL, size: [760, 600], go: { view: "downloads" }, boxes: { view: "main.view" },
    after: (page, g) => page.js(moving(g)) },
  { name: "card-foryou", shows: "For you: mods picked from the library, small window", games: ["zzz", "gi", "hsr", "ww", "hi3", "ef", "nte", "sp"], library: FEW, credited: true, ...SMALL, size: [860, 760], go: { view: "browse", tab: "foryou" }, boxes: { grid: ".gb-grid" },
    after: (page) => page.until(`document.querySelector(".gb-card:not(.skel) img")`, 30000) },
  { name: "card-reshade", shows: "Settings: ReShade, small window", games: ["zzz", "gi", "hsr", "ww", "hi3", "ef", "nte", "sp"], ...SMALL, size: (g) => [960, g.pak ? 1500 : 900], ready: graphics, go: { view: "settings", section: "reshade" },
    boxes: (g) => ({ panel: "#reshade", ...(g.pak ? { opti: "#optiscaler" } : {}) }), after: (page) => page.until(`document.querySelector("#set-reshade-preset")`, 15000) },
  { name: "card-keys", shows: "The key list over the game, tall window", games: ["gi", "zzz"], hash: "#overlay", size: [960, 900], scale: 2.5, boxes: { group: ".ov-tp", who: ".ov-tp .ov-kmod-h" },
    after: async (page) => { await page.js(js.press(["Keys"], ".ov-top")); await sleep(500); } },
];

const wanted = (g, s) => (!s.games || s.games.includes(g.id)) && (!args.length || (() => {
  const games = args.filter((a) => GAMES.some((x) => x.id === a)), names = args.filter((a) => SHOTS.some((x) => x.name === a));
  return args.includes(`${g.id}-${s.name}`) || ((games.length || names.length) && (!games.length || games.includes(g.id)) && (!names.length || names.includes(s.name)));
})());

const INDEX = join(HERE, "captures", "index.json");
const saved = existsSync(INDEX) ? JSON.parse(readFileSync(INDEX, "utf8")) : [];
const note = (row) => {
  const i = saved.findIndex((r) => r.file === row.file);
  if (i >= 0) saved[i] = row; else saved.push(row);
  saved.sort((a, b) => a.file.localeCompare(b.file));
  writeFileSync(INDEX, `[\n${saved.map((r) => `  ${JSON.stringify(r)}`).join(",\n")}\n]\n`);
};

/** Loads the demo on a game, past its first-start screens, and swaps its library. */
async function start(page, game, shot) {
  const seed = { "gm.game": game.id, "gm.view": "downloads", "gm.intro": "0", "gm.tour": "done", "gm.lang": LANG, "gm.side.collapsed": "0", [`gm.lib.${game.id}`]: '{"sort":"character"}',
    [`overlay.recent.${game.id}`]: JSON.stringify([game.who]), ...(game.scenario ? { "gm.demo.scenario": JSON.stringify(game.scenario) } : {}), ...(typeof shot.seed === "function" ? shot.seed(game) : shot.seed) };
  if (page.script) await page.send("Page.removeScriptToEvaluateOnNewDocument", { identifier: page.script });
  page.script = (await page.send("Page.addScriptToEvaluateOnNewDocument", { source: watching(KEPT[game.id] ?? []) + before(game, seed, shot.credited ? credited(game) : undefined) })).identifier;
  await page.send("Page.navigate", { url: "about:blank" });
  await page.send("Page.navigate", { url: DEMO + (shot.hash ?? "") });
  if (!await page.until(`document.querySelector("#root > *") && !document.querySelector(".splash")`, 60000)) throw new Error("the app didn't start");
  await sleep(600);
  await page.js(dress(game));
  if (shot.hash) {
    // the demo has no game behind the menu, so a player's picture of it (`behind`) or the game's GameBanana banner stands in for it
    const scene = game.behind && KEPT[game.id].find((m) => m._idRow === game.behind[0])._aPreviewMedia._aImages[game.behind[1]];
    await page.js(`(async () => { ${APP}
      const GB = await load("/src/lib/gamebanana.ts");
      const banner = ${JSON.stringify(scene ? `${scene._sBaseUrl}/${scene._sFile}` : null)} ?? (await GB.gameInfo(${game.gb}).catch(() => null))?.banner;
      if (banner) document.documentElement.style.setProperty("background", '#111 url("' + banner + '") center / cover no-repeat', "important");
      T.demoEmit("overlay-open", { game: ${JSON.stringify(game.id)} });
      return true; })()`);
    return;
  }
  await page.js(js.press(["No thanks"]));
  await page.js(`(async () => { ${APP} S.setGame(${JSON.stringify(game.id)}); S.go("home"); return true; })()`);
  // Home's first-run card
  if (await page.until(`document.querySelector(".fmt-intro")`, 2500)) await page.js(js.press(["Done"], ".fmt-intro"));
  // that card can pick another layout for Mods: back to the app's own, whose details open over the list
  await page.js(`(async () => { ${APP} (await load("/src/lib/theme.ts")).setModsFormat("cards"); return true; })()`);
}

/** Puts the pointer on the nth part a selector finds, until the button in it that this brings out shows. */
async function point(page, selector, n, button) {
  const part = `document.querySelectorAll(${JSON.stringify(selector)})[${n}]`;
  for (let i = 0; i < 5; i++) {
    const at = await page.js(`(() => { const r = ${part}?.getBoundingClientRect(); return r && [r.x + r.width / 2, r.y + r.height * 0.3]; })()`);
    if (!at) return;
    await page.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: at[0] + i, y: at[1] });
    await sleep(400);
    if (await page.js(`(() => { const b = ${part}.querySelector(${JSON.stringify(button)}); return !!b && getComputedStyle(b).opacity > 0.9; })()`)) return;
  }
  throw new Error(`no ${button} under the pointer`);
}

async function take(page, game, shot) {
  if (shot.library?.[game.id]) game = { ...game, library: shot.library[game.id] };
  const [w, h] = (typeof shot.size === "function" ? shot.size(game) : shot.size) ?? [1280, 800], scale = shot.scale ?? 2;
  await page.size(w, h, scale);
  if (shot.hash || shot.seed || page.at !== game.id) await start(page, game, shot);
  page.at = shot.hash || shot.seed ? null : game.id;
  if (shot.ready) await page.js(shot.ready(game));
  if (shot.go) await page.js(js.go(typeof shot.go === "function" ? shot.go(game) : shot.go));
  await settle(page);
  if (shot.after) await shot.after(page, game);
  // characters' pictures come a moment after the rest
  if (shot.hash) await page.until('!document.querySelector(".portrait .avatar-t")', 12000);
  const pending = await settle(page);
  if (pending) throw new Error(`still loading: ${pending}`);
  await page.js(`document.activeElement?.blur?.()`);
  if (shot.point) await point(page, ...shot.point);
  await sleep(300);
  const boxes = await page.js(`Object.fromEntries(Object.entries(${JSON.stringify((typeof shot.boxes === "function" ? shot.boxes(game) : shot.boxes) ?? {})}).map(([k, s]) => { const r = document.querySelector(s)?.getBoundingClientRect(); return [k, r ? [r.x, r.y, r.width, r.height].map(Math.round) : null]; }))`);
  const missing = Object.keys(boxes).filter((k) => !boxes[k]);
  if (missing.length) throw new Error(`no ${missing.join(" or ")} on the page`);
  const name = `${game.id}-${shot.name}.webp`, file = LANG === "en" ? name : `${LANG}/${name}`;
  const seen = await look(page);
  writeFileSync(join(OUT, name), await page.shot({ format: "webp", quality: QUALITY }));
  note({ file, game: game.id, name: shot.name, lang: LANG, shows: shot.shows, width: w * scale, height: h * scale, page: [w, h], scale, ...(Object.keys(boxes).length ? { boxes } : {}), seen });
  console.log(file);
}

try { await fetch(DEMO); } catch { console.error(`nothing on ${DEMO}: run npx vite --port 1451 --strictPort first`); process.exit(1); }
mkdirSync(OUT, { recursive: true });
const jobs = GAMES.map((g) => ({ game: g, shots: SHOTS.filter((s) => wanted(g, s)) })).filter((j) => j.shots.length);
if (!jobs.length) { console.error(`nothing matches ${args.join(" ")}. Games: ${GAMES.map((g) => g.id).join(" ")}. Pictures: ${SHOTS.map((s) => s.name).join(" ")}`); process.exit(1); }
const browser = await launch();
const failed = [];
try {
  await pool(jobs, 3, async ({ game, shots }) => {
    let page = await browser.open();
    for (const shot of shots) {
      // a second and third try: somebody may be saving the app's files right now
      for (let n = 1; ; n++) {
        try { await Promise.race([take(page, game, shot), sleep(100000).then(() => { throw new Error("it took too long"); })]); break; } catch (e) {
          page.close().catch(() => {});
          page = await browser.open();
          if (n < 3) { console.log(`${game.id}-${shot.name}: again (${e.message.split("\n")[0]})`); await sleep(4000); continue; }
          failed.push(`${game.id}-${shot.name}: ${e.message.split("\n")[0]}`);
          break;
        }
      }
    }
    await page.close();
  });
} finally { await browser.close(); }
if (failed.length) console.log(`\nnot taken:\n  ${failed.join("\n  ")}`);
process.exit(failed.length ? 1 : 0);
