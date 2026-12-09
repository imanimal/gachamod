// Screenshots of the browser demo for the website. Needs `npm run dev` (repo root) on port 1420 and Chrome.
//
//   node site/scripts/shots.mjs [name ...]      e.g. node site/scripts/shots.mjs fixes theme-gi
//
// Starts a hidden Chrome with its own profile and, for each shot, loads the demo with the look set through the app's
// own localStorage keys (as scripts/record-intro.mjs does), the opening intro and first-start welcome off, mods for
// adults hidden and startup toasts hidden, opens the screen through the app's router, waits for it to settle and
// saves a 1280x800 WebP at device scale 2 into site/src/shots. Prints each saved path and lists any shot it couldn't take.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const DEMO_PORT = process.env.DEMO_PORT ?? "1420";
const W = 1280, H = 800, SCALE = 2, QUALITY = 85, PORT = 9341, URL = `http://localhost:${DEMO_PORT}/`;
const OUT = resolve(dirname(fileURLToPath(import.meta.url)), "../src/shots");
const PROFILE = join(tmpdir(), "gachamod-shots-profile");

// `go` is a route for the app's router (src/lib/store.ts Route); `click` the text of a button to press once it's up;
// `size` a smaller window than 1280x800 (the window over the game is small); `seed` more localStorage keys; `js`, given
// the app module helper below, code to run in the page before the screen opens.
// a theme shown on Settings, Appearance: the live Home feed carries other people's mod pictures, some too revealing
const look = (file, game, theme) => ({ file, game, theme, go: { view: "settings", section: "appearance" } });
// the demo's second Genshin profile shows a skin with a low neckline: give it the Arlecchino skin's picture, as a
// player could
const tameBanner = (app) => `${app("/src/lib/api/library.ts")}.then(async ({ profiles }) => {
  const p = (await profiles.list("gi")).find((x) => !x.active);
  if (p) await profiles.update(p.id, { banner: "https://images.gamebanana.com/img/ss/mods/530-90_662a9cd96e1ca.jpg" });
})`;
const SHOTS = [
  { file: "fixes", game: "zzz", theme: "default", go: { view: "library", tab: "problems", section: "fixes" } },
  { file: "ingame", game: "zzz", theme: "default", hash: "#overlay", size: [960, 600], images: true },
  { file: "migrate", game: "zzz", theme: "default", go: { view: "settings", section: "others" } },
  // Genshin: the ZZZ profiles show a close-up of a skin's backside
  { file: "profiles", game: "gi", theme: "default", go: { view: "profiles" }, js: tameBanner },
  { file: "storage", game: "zzz", theme: "default", go: { view: "settings", section: "disk" } },
  // characters played last come first: this keeps Hu Tao's summer skin, too revealing for the site, below the fold
  { file: "keys", game: "zzz", theme: "default", hash: "#overlay", size: [960, 600], images: true, click: "Keys",
    seed: { "overlay.recent.gi": JSON.stringify(["Arlecchino", "Raiden Shogun"]) } },
  look("theme-gi", "gi", "gi"),
  look("theme-hsr", "hsr", "hsr"),
  look("theme-zzz", "zzz", "zzz"),
  look("theme-ww", "ww", "ww"),
  look("theme-hi3", "hi3", "default"),
  look("theme-ef", "ef", "ef"),
  look("theme-default", "zzz", "default"),
];

const only = process.argv.slice(2);
const shots = only.length ? SHOTS.filter((s) => only.includes(s.file)) : SHOTS;
if (only.length && shots.length !== only.length) throw new Error(`unknown shot names; known: ${SHOTS.map((s) => s.file).join(", ")}`);

const browser = [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  join(process.env.LOCALAPPDATA ?? "", "Google/Chrome/Application/chrome.exe"),
].find((p) => existsSync(p));
if (!browser) throw new Error("Chrome isn't installed");
try { await fetch(URL); } catch { throw new Error(`nothing on ${URL}: start npm run dev first`); }

mkdirSync(OUT, { recursive: true });
rmSync(PROFILE, { recursive: true, force: true });
const chrome = spawn(browser, [
  "--headless=new", `--remote-debugging-port=${PORT}`, `--user-data-dir=${PROFILE}`, `--window-size=${W},${H}`,
  // the GPU draws blur the way the app does
  "--use-angle=d3d11", "--ignore-gpu-blocklist", "--enable-gpu-rasterization",
  "--hide-scrollbars", "--lang=en-US", "--no-first-run", "--no-default-browser-check", "--mute-audio", "about:blank",
], { stdio: "ignore" });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let target;
for (let i = 0; i < 50 && !target; i++) {
  await sleep(200);
  try { target = (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()).find((t) => t.type === "page"); } catch { /* not up yet */ }
}
if (!target) { chrome.kill(); throw new Error("the browser didn't start"); }

const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let id = 0;
const waiting = new Map();
const send = (method, params = {}) => new Promise((res) => { const i = ++id; waiting.set(i, res); ws.send(JSON.stringify({ id: i, method, params })); });
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); }
};
const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text);
  return r.result?.result?.value;
};
const until = async (expression, ms) => {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(150)) if (await evaluate(expression).catch(() => false)) return true;
  return false;
};

// The app's own module instance: the URL it loaded (Vite adds ?t= after a hot update), not a second copy.
const appModule = (path) => `(async () => {
  const hit = performance.getEntriesByType("resource").map((e) => e.name).find((n) => new URL(n).pathname === ${JSON.stringify(path)});
  return import(hit ?? ${JSON.stringify(path)});
})()`;

await send("Page.enable");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: SCALE, mobile: false });

const saved = [], skipped = [];
let script = null;
for (const shot of shots) {
  const seed = {
    "gm.game": shot.game, [`gm.theme.${shot.game}`]: shot.theme, [`gm.scheme.${shot.theme}`]: "dark", [`gm.scheme.${shot.game}`]: "dark",
    "gm.intro": "0", "gm.tour": "done", "gm.view": "home", "gm.side.collapsed": "0",
    "gm.motion": "1", "gm.motion.bg": "1", "gm.motion.scroll": "1",
    ...shot.seed,
  };
  if (script) await send("Page.removeScriptToEvaluateOnNewDocument", { identifier: script });
  script = (await send("Page.addScriptToEvaluateOnNewDocument", {
    // the demo keeps its settings in memory: marking the first start done skips the welcome card and its toasts
    source: `if (location.port === ${JSON.stringify(DEMO_PORT)}) {
      localStorage.clear(); const s = ${JSON.stringify(seed)}; for (const k in s) localStorage.setItem(k, s[k]);
      import("/src/lib/demo/db.ts").then(({ demoDb }) => {
        demoDb.settings.set("onboarded", "1");
        // and the AI helper's card that comes up ten seconds into a later start
        demoDb.settings.set("ai.intro", "done");
        // the demo leaves Star Rail and Honkai Impact 3rd unset, which would show Genshin instead of their Home
        for (const g of demoDb.games) if (g.id === "hsr" || g.id === "hi3") {
          const dir = ["C:", "XXMI Launcher", g.importer].join(String.fromCharCode(92));
          Object.assign(g, { installed: true, shown: true, viaXxmi: true, gameDir: ["C:", "Games", g.name].join(String.fromCharCode(92)),
            importerDir: dir, modsDir: dir + String.fromCharCode(92) + "Mods", importerVersion: "1.0.0", importerLatest: "1.0.0" });
        }
      });
    }`,
  })).result.identifier;
  try {
    await send("Emulation.setDeviceMetricsOverride", { width: shot.size?.[0] ?? W, height: shot.size?.[1] ?? H, deviceScaleFactor: SCALE, mobile: false });
    await send("Page.navigate", { url: "about:blank" });
    await send("Page.navigate", { url: URL + (shot.hash ?? "") });
    if (!await until(`!!document.querySelector(${JSON.stringify(shot.hash ? "#root *" : ".app .view")})`, 20000)) throw new Error("the app didn't start");
    if (!shot.hash) {
      // mods for adults: hidden, so every picture on the site is safe to show
      await evaluate(`${appModule("/src/lib/prefs.ts")}.then((p) => p.setAdultPreset("hide"))`);
      if (shot.js) await evaluate(shot.js(appModule));
      if (shot.go) await evaluate(`${appModule("/src/lib/store.ts")}.then((s) => s.go(${JSON.stringify(shot.go)}))`);
    }
    if (shot.click) {
      await sleep(800);
      const hit = await evaluate(`(() => { const b = [...document.querySelectorAll("button, [role=tab]")].find((x) => x.textContent.trim() === ${JSON.stringify(shot.click)}); b?.click(); return !!b; })()`);
      if (!hit) throw new Error(`no ${shot.click} button`);
    }
    await sleep(1500);
    // the screen's own waits (kit Waiting) and pictures
    await until(`!document.querySelector(".app .view [role=progressbar], .app .view .waiting")`, 15000);
    if (shot.images) await until(`[...document.images].filter((i) => i.getBoundingClientRect().top < innerHeight).every((i) => i.complete)`, 15000);
    // the demo's made-up Medal clashes with the skin menu key and asks in a toast on every start
    await evaluate(`document.head.append(Object.assign(document.createElement("style"), { textContent: ".toasts { display: none !important }" }))`);
    await evaluate(`document.activeElement?.blur?.()`);
    await sleep(1200);
    const r = await send("Page.captureScreenshot", { format: "webp", quality: QUALITY, captureBeyondViewport: false });
    if (!r.result?.data) throw new Error(r.error?.message ?? "no picture came back");
    const file = join(OUT, `${shot.file}.webp`);
    writeFileSync(file, Buffer.from(r.result.data, "base64"));
    saved.push(file);
    console.log(relative(process.cwd(), file));
  } catch (e) {
    skipped.push(`${shot.file}: ${e.message}`);
  }
}
ws.close();
chrome.kill();
await sleep(500);
rmSync(PROFILE, { recursive: true, force: true });
if (skipped.length) console.log(`\nskipped:\n  ${skipped.join("\n  ")}`);
console.log(`\n${saved.length} of ${shots.length} saved to ${relative(process.cwd(), OUT)}`);
