// Records the opening screen of the browser demo as GIFs, for looking at an intro without running the app.
// Needs `npm run dev` on port 1420, Chrome (Edge's policy here turns its debugging port off), and Python with Pillow
// (pip install pillow).
//
//   node scripts/record-intro.mjs <theme> [--game zzz] [--scheme dark|light] [--accent <id>] [--slow 0.4]
//                                         [--width 960] [--out <folder>]
//
// It starts a hidden Chrome with its own profile, loads the demo once to save the look (theme <theme> for --game,
// opening on Home, its own intro on), then loads it again while Chrome's screencast saves every frame. The page notes
// when html[data-splash] changes, so the clip runs from just before the intro plays to just after it ends. Writes
// intro.gif at full speed and intro-slow.gif at --slow speed (0 skips it; 3/4 the width) to --out (default: a gachamod-intro folder
// in the temp folder) and prints their paths.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const args = process.argv.slice(2);
const opt = (name, fallback) => { const i = args.indexOf(`--${name}`); return i >= 0 && args[i + 1] ? args[i + 1] : fallback; };
const theme = args[0] && !args[0].startsWith("--") ? args[0] : "default";
const game = opt("game", "zzz");
const scheme = opt("scheme", "dark");
const accent = opt("accent", null);
const slow = Number(opt("slow", "0.4"));
const width = Number(opt("width", "960"));
const out = resolve(opt("out", join(tmpdir(), "gachamod-intro")));
const W = 1280, H = 800, PORT = 9339, URL = "http://localhost:1420/";

const browser = [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  join(process.env.LOCALAPPDATA ?? "", "Google/Chrome/Application/chrome.exe"),
].find((p) => existsSync(p));
if (!browser) throw new Error("Chrome isn't installed");
try { await fetch(URL); } catch { throw new Error(`nothing on ${URL}: start npm run dev first`); }

rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, "frames"), { recursive: true });
const chrome = spawn(browser, [
  "--headless=new", `--remote-debugging-port=${PORT}`, `--user-data-dir=${join(out, "profile")}`, `--window-size=${W},${H}`,
  // the GPU draws blur and canvas as the app would; without it frames drop and the clip stutters
  ...(process.env.GM_GPU === "1" ? ["--use-angle=d3d11", "--ignore-gpu-blocklist", "--enable-gpu-rasterization"] : ["--disable-gpu", "--enable-unsafe-swiftshader"]),
  "--hide-scrollbars", "--force-device-scale-factor=1", "--no-first-run", "--no-default-browser-check", "--mute-audio", "about:blank",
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
const frames = [];
const send = (method, params = {}) => new Promise((res) => { const i = ++id; waiting.set(i, res); ws.send(JSON.stringify({ id: i, method, params })); });
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); return; }
  if (m.method !== "Page.screencastFrame") return;
  const { data, metadata, sessionId } = m.params;
  writeFileSync(join(out, "frames", `${String(frames.length).padStart(4, "0")}.jpg`), Buffer.from(data, "base64"));
  frames.push(metadata.timestamp * 1000);
  void send("Page.screencastFrameAck", { sessionId });
};

const seed = {
  "gm.game": game, [`gm.theme.${game}`]: theme, [`gm.scheme.${theme}`]: scheme, [`gm.scheme.${game}`]: scheme,
  "gm.motion": "1", "gm.motion.bg": "1", "gm.motion.scroll": "1", "gm.tour": "done", "gm.view": "home", "gm.side.collapsed": "0",
  ...(accent ? { [`gm.accent.${theme}`]: accent } : {}),
};
await send("Page.enable");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
await send("Page.addScriptToEvaluateOnNewDocument", {
  source: `if (location.port === "1420") {
    const s = ${JSON.stringify(seed)}; for (const k in s) localStorage.setItem(k, s[k]); localStorage.removeItem("gm.intro");
    // <html> doesn't exist yet when this runs, so the watch is on the document
    const log = window.__splashLog = [];
    const note = () => log.push([document.documentElement?.dataset.splash ?? "", performance.timeOrigin + performance.now()]);
    new MutationObserver(note).observe(document, { attributes: true, attributeFilter: ["data-splash"], subtree: true });
  }`,
});
// the first load saves the look for the pre-paint script and warms the dev server, so the recorded start is a normal one
await send("Page.navigate", { url: URL });
await sleep(6000);
await send("Page.navigate", { url: "about:blank" });
await sleep(400);
await send("Page.startScreencast", { format: "jpeg", quality: 92, everyNthFrame: 1 });
await send("Page.navigate", { url: URL });
let log = [];
for (let i = 0; i < 60; i++) {
  await sleep(250);
  const r = await send("Runtime.evaluate", { expression: "JSON.stringify(window.__splashLog ?? [])", returnByValue: true });
  log = JSON.parse(r.result?.result?.value ?? "[]");
  const ended = log.findIndex(([v]) => v === "play") >= 0 && log.at(-1)?.[0] === "";
  if (ended) { await sleep(700); break; }
}
await send("Page.stopScreencast");
ws.close();
chrome.kill();

const play = log.find(([v]) => v === "play")?.[1];
const end = log.findLast(([v]) => v === "")?.[1];
if (!frames.length) throw new Error("no frames came in");
if (!play) console.warn("the intro never played (is the opening screen off, or Interface animations?); keeping the whole recording");
const from = play ? play - 700 : frames[0];
const to = play && end && end > play ? end + 500 : frames.at(-1);
writeFileSync(join(out, "frames.json"), JSON.stringify({ frames, from, to }));

// frames to GIFs: a frame stays on screen until the next arrives; 30 ms steps (browsers slow GIF frames under 20 ms)
const py = `
import json, sys
from PIL import Image
d, width, slow = sys.argv[1], int(sys.argv[2]), float(sys.argv[3])
j = json.load(open(f"{d}/frames.json")); fr, a, b = j["frames"], j["from"], j["to"]
def gif(speed, path, width):
    picks, i, t = [], 0, a
    while t <= b:
        while i + 1 < len(fr) and fr[i + 1] <= t: i += 1
        picks.append(i); t += 30 * speed
    h = round(width * ${H} / ${W})
    ims = [Image.open(f"{d}/frames/{n:04d}.jpg").convert("RGB").resize((width, h), Image.LANCZOS)
             .quantize(colors=255, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE) for n in picks]
    durs = [30] * len(ims); durs[-1] = 1200
    ims[0].save(path, save_all=True, append_images=ims[1:], duration=durs, loop=0, optimize=True, disposal=1)
    print(path)
gif(1, f"{d}/intro.gif", width)
# the slow one has about twice the frames, so it's smaller to stay near the same file size
if slow > 0: gif(slow, f"{d}/intro-slow.gif", round(width * .75))
`;
const r = spawnSync("python", ["-c", py, out, String(width), String(slow)], { stdio: "inherit" });
if (r.status !== 0) throw new Error("making the GIFs failed (is Pillow installed? pip install pillow)");
console.log(`${frames.length} frames, clip ${((to - from) / 1000).toFixed(2)} s`);
