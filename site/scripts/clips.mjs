// Short looping videos of the browser demo for the website. Needs `npm run dev` (repo root) on port 1421 (or set
// DEMO_PORT), Chrome and ffmpeg.
//
//   node site/scripts/clips.mjs [name ...]      e.g. node site/scripts/clips.mjs fixes browse
//
// Starts the demo the way shots.mjs does (look set through localStorage, first-start welcome off, mods for adults
// hidden), draws a mouse pointer on the page and records Chrome's screencast while the clip's steps run: the pointer
// glides to a control, presses it, and the app does the rest at its normal speed. Toasts already up when a clip starts
// are hidden (the demo's made-up Medal key clash too), so only the ones the clip causes show. Frames keep their real
// timing; ffmpeg turns them into a 30 fps H.264 MP4 whose last moment fades back into the first frame so it loops,
// at the lowest CRF that keeps it under 1.5 MB. One frame is saved as the WebP poster. Writes <name>.mp4 and
// <name>.webp into site/src/clips, prints each saved file and lists any clip it couldn't record.
//
// Browse shows live GameBanana mods: look through the frames after recording it, since the feed changes every day.
// Themes is left out unless named (its note says why).
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const DEMO_PORT = process.env.DEMO_PORT ?? "1421";
const W = 1280, H = 800, PORT = 9343, URL = `http://localhost:${DEMO_PORT}/`;
const MAX_BYTES = 1.45 * 1024 * 1024, FADE = 0.4;
const OUT = resolve(dirname(fileURLToPath(import.meta.url)), "../src/clips");
const WORK = join(tmpdir(), "gachamod-clips");

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Each clip: the game and look it opens with (theme null: the game's own), where (`go`, a route for the app's router,
// or `hash`), more localStorage keys (`seed`), the window size, where the pointer rests (`from`), `prep` steps run
// before recording and `run`, the recorded steps; `named` clips are recorded only when asked for by name. In the
// steps, a target is { sel, text, near } (the first visible element matching the selector whose text contains `text`;
// with `near`, the one closest to an element containing that text) or [x, y].
/** Teyvat, Astral Express, Solaris and Talos-II are the Genshin, Star Rail, Wuthering Waves and Endfield themes. */
const THEMES = ["Teyvat", "Astral Express", "Solaris", "Talos-II", "Default"];
const CLIPS = [
  {
    file: "fixes", game: "zzz", theme: "default", go: { view: "library", tab: "problems", section: "fixes" }, from: [760, 560],
    async run(c) {
      await c.wait(400);
      await c.move({ sel: "button", text: "Attempt fix on" });
      c.poster();
      await c.click({ sel: "button", text: "Attempt fix on" });
      await c.nudge(-150, 70);
      await c.until(`![...document.querySelectorAll(".app .view button")].some((b) => b.textContent.trim() === "Fixing")`, 15000);
      await c.wait(800);
    },
  },
  {
    file: "ingame", game: "zzz", theme: "default", hash: "#overlay", size: [960, 600], from: [560, 470],
    async prep(c) {
      // stay open after a pick, so the clip shows the change instead of the menu closing
      await c.js(`(() => { const box = [...document.querySelectorAll("label")].find((l) => l.textContent.includes("Close after picking"));
        const input = box?.querySelector("input"); if (input?.checked) input.click(); })()`);
      // load Nahida's skin pictures now, so her tiles aren't blank for a moment in the clip
      await c.click({ sel: ".ov-who", text: "Nahida" });
      await c.until(`[...document.querySelectorAll(".ov-tile img")].length > 0 && [...document.querySelectorAll(".ov-tile img")].every((i) => i.complete)`, 8000);
      await c.click({ sel: ".ov-who", text: "Arlecchino" });
      await c.wait(500);
    },
    async run(c) {
      await c.wait(300);
      // not Hu Tao, Raiden Shogun or Furina: some of their skins' pictures are too revealing for the site
      await c.click({ sel: ".ov-who", text: "Nahida" });
      await c.wait(400);
      await c.click({ sel: ".ov-tile", text: "SummerNahida" });
      await c.wait(600);
      await c.click({ sel: ".ov-who", text: "Arlecchino" });
      await c.wait(400);
      await c.click({ sel: ".ov-tile", text: "Arlecchino Maid Mod" });
      await c.wait(400);
      c.poster();
      await c.wait(700);
    },
  },
  {
    file: "migrate", game: "zzz", theme: "default", go: { view: "settings", section: "others" }, from: [880, 560],
    async run(c) {
      await c.wait(600);
      await c.click({ sel: "button", text: "Bring in", near: "XX Mod Manager" });
      await c.nudge(-170, 60);
      await c.until(`!!document.querySelector(".toasts > :not(.clip-hidden)")`, 15000);
      await c.wait(900);
      c.poster();
      await c.wait(2200);
    },
  },
  {
    file: "browse", game: "hsr", theme: "default", go: { view: "browse" }, from: [700, 470], images: true,
    async prep(c) {
      // the demo asks to pick among variants on one install in four, at random: not in the clip
      // (and its downloads take fewer steps the higher the numbers are)
      await c.js(`(() => { const r = Math.random; Math.random = () => 0.9 + r() * 0.1; })()`);
      // the trending banner comes in after the cards and pushes them down
      await c.until(`!!document.querySelector(".gb-browse") && !document.querySelector(".gb-banner-wait")`, 15000);
      await c.until(`[...document.images].filter((i) => i.getBoundingClientRect().top < innerHeight).every((i) => i.complete)`, 15000);
      await c.wait(600);
    },
    async run(c) {
      await c.wait(300);
      // just enough to show the first row of mods whole, and none of the second
      const by = await c.js(`(() => {
        const cards = [...document.querySelectorAll(".gb-card")].map((e) => e.getBoundingClientRect());
        const top = Math.min(...cards.map((r) => r.top));
        const bottom = Math.max(...cards.filter((r) => r.top < top + 10).map((r) => r.bottom));
        return Math.max(0, Math.ceil(bottom - innerHeight + 2));
      })()`);
      await c.scroll("main.view", by, 500);
      await c.wait(250);
      // a card in that row, a UI or other mod when there is one (they're the tamest pictures)
      const card = await c.js(`(() => {
        const cards = [...document.querySelectorAll(".gb-card")].filter((e) => { const r = e.getBoundingClientRect(); return r.top > 60 && r.bottom <= innerHeight; });
        const top = Math.min(...cards.map((e) => e.getBoundingClientRect().top));
        const row = cards.filter((e) => e.getBoundingClientRect().top < top + 10);
        const pick = row.find((e) => /^(UI|Other\\/Misc)$/.test(e.querySelector(".gb-card-c")?.textContent.trim() ?? "")) ?? row[1] ?? row[0];
        pick.dataset.clip = "card";
        return pick.querySelector(".gb-card-t").textContent;
      })()`);
      // the install button shows once the pointer is over the card
      await c.click({ sel: "[data-clip=card] .gb-card-quick" });
      await c.nudge(-70, 25);
      await c.until(`!!document.querySelector("[data-clip=card] .gb-card-bar")`, 5000);
      await c.wait(1500);
      c.poster();
      await c.until(`!document.querySelector("[data-clip=card] .gb-card-bar") && /Installed/.test(document.querySelector("[data-clip=card] .gb-card-state")?.textContent ?? "")`, 15000);
      await c.wait(500);
      return card;
    },
  },
  {
    // The theme picker: each pick restyles the whole window. Not on Home, whose live mod pictures aren't safe for the site.
    // Recorded only when named: picking Talos-II or New Eridu replays that theme's page entrance, so the page is blank for
    // about half a second, and with Interface animations off the window shows half-drawn frames instead
    file: "themes", game: "zzz", theme: null, named: true, go: { view: "settings", section: "appearance" }, from: [760, 660],
    async prep(c) {
      // each theme once before recording, so their fonts and pictures are loaded and none shows a blank frame
      for (const name of [...THEMES, "Match the game"]) {
        await c.js(`[...document.querySelectorAll(".theme-card")].find((e) => e.textContent.includes(${JSON.stringify(name)}))?.click()`);
        await c.wait(1200);
      }
    },
    async run(c) {
      await c.wait(300);
      for (const name of [...THEMES, "Match the game"]) {
        await c.click({ sel: ".theme-card", text: name });
        await c.wait(350);
        if (name === "Teyvat") c.poster();
      }
    },
  },
  {
    // the window over the game, Keys tab: a mod's key changed by pressing the new one
    file: "keys", game: "gi", theme: "default", hash: "#overlay", size: [960, 600], from: [560, 470],
    // characters played last come first: this keeps Hu Tao's summer skin, too revealing for the site, below the fold
    seed: { "overlay.recent.gi": JSON.stringify(["Arlecchino", "Raiden Shogun"]) },
    async run(c) {
      await c.wait(300);
      await c.click({ sel: ".seg-o", text: "Keys" });
      await c.wait(700);
      await c.click({ sel: ".ke-chip", text: "Ctrl+Alt+C" });
      await c.wait(600);
      await c.key("k", { ctrl: true, alt: true });
      await c.wait(200);
      await c.nudge(150, 30);
      await c.wait(300);
      c.poster();
      await c.wait(1200);
    },
  },
];

const only = process.argv.slice(2);
const clips = only.length ? CLIPS.filter((s) => only.includes(s.file)) : CLIPS.filter((s) => !s.named);
if (only.length && clips.length !== only.length) throw new Error(`unknown clip names; known: ${CLIPS.map((s) => s.file).join(", ")}`);

const browser = [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  join(process.env.LOCALAPPDATA ?? "", "Google/Chrome/Application/chrome.exe"),
].find((p) => existsSync(p));
if (!browser) throw new Error("Chrome isn't installed");
if (spawnSync("ffmpeg", ["-version"]).status !== 0) throw new Error("ffmpeg isn't on PATH");
try { await fetch(URL); } catch { throw new Error(`nothing on ${URL}: start npm run dev first`); }

mkdirSync(OUT, { recursive: true });
rmSync(WORK, { recursive: true, force: true });
mkdirSync(WORK, { recursive: true });
const chrome = spawn(browser, [
  "--headless=new", `--remote-debugging-port=${PORT}`, `--user-data-dir=${join(WORK, "profile")}`, `--window-size=${W},${H}`,
  // the GPU draws blur the way the app does; without it frames drop and the clip stutters
  "--use-angle=d3d11", "--ignore-gpu-blocklist", "--enable-gpu-rasterization",
  "--hide-scrollbars", "--lang=en-US", "--no-first-run", "--no-default-browser-check", "--mute-audio", "about:blank",
], { stdio: "ignore" });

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
/** The screencast's frames for the clip being recorded, [file, timestamp in seconds], and the time they count from. */
let frames = null, frameDir = "", since = 0;
const send = (method, params = {}) => new Promise((res) => { const i = ++id; waiting.set(i, res); ws.send(JSON.stringify({ id: i, method, params })); });
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); return; }
  if (m.method !== "Page.screencastFrame") return;
  const { data, metadata, sessionId } = m.params;
  void send("Page.screencastFrameAck", { sessionId });
  if (!frames || metadata.timestamp < since) return;
  const file = join(frameDir, `${String(frames.length).padStart(5, "0")}.jpg`);
  writeFileSync(file, Buffer.from(data, "base64"));
  frames.push([file, metadata.timestamp]);
};
const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text);
  return r.result?.result?.value;
};
const until = async (expression, ms) => {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) if (await evaluate(expression).catch(() => false)) return true;
  return false;
};
const appModule = (path) => `(async () => {
  const hit = performance.getEntriesByType("resource").map((e) => e.name).find((n) => new URL(n).pathname === ${JSON.stringify(path)});
  return import(hit ?? ${JSON.stringify(path)});
})()`;

// The pointer: an arrow that follows the mouse events sent below, pressed in a little with a ring on each click.
// Also hides the app's hover tips, toasts marked clip-hidden and any toast about the demo's Medal key clash.
const PAGE_KIT = `(() => {
  if (window.__clip) return;
  const css = document.createElement("style");
  css.textContent = \`
    #clip-pointer { position: fixed; left: 0; top: 0; z-index: 2147483647; pointer-events: none; transform: translate(-100px, -100px); }
    #clip-pointer svg { display: block; transform-origin: 2px 2px; transition: transform 110ms ease-out; filter: drop-shadow(0 1px 2px rgba(0,0,0,.4)); }
    #clip-pointer.down svg { transform: scale(.84); }
    #clip-pointer i { position: absolute; left: -15px; top: -15px; width: 30px; height: 30px; border-radius: 50%; opacity: 0;
      border: 2px solid rgba(255,255,255,.95); box-shadow: 0 0 0 1px rgba(0,0,0,.3), inset 0 0 0 1px rgba(0,0,0,.3); }
    #clip-pointer i.go { animation: clip-ring 420ms cubic-bezier(.2,.7,.3,1); }
    @keyframes clip-ring { from { opacity: .9; transform: scale(.35); } to { opacity: 0; transform: scale(1.45); } }
    .apptip, .toasts > .clip-hidden { display: none !important; }
  \`;
  const p = document.createElement("div");
  p.id = "clip-pointer";
  p.innerHTML = '<i></i><svg width="24" height="30" viewBox="0 0 24 30"><path d="M2 2v21.5l5.6-5.1 3.7 8.7 4-1.7-3.7-8.5h7.9z" fill="#fff" stroke="#16171a" stroke-width="1.7" stroke-linejoin="round"/></svg>';
  // one pixel in the corner that changes colour unseen, to make the page paint when the recording starts
  const tick = document.createElement("div");
  tick.style.cssText = "position: fixed; left: 0; top: 0; width: 1px; height: 1px; z-index: 2147483647; pointer-events: none";
  document.head.append(css);
  document.body.append(p, tick);
  const ring = p.querySelector("i");
  addEventListener("mousemove", (e) => { p.style.transform = \`translate(\${e.clientX - 2}px, \${e.clientY - 2}px)\`; }, true);
  addEventListener("mousedown", () => { p.classList.add("down"); ring.classList.remove("go"); void ring.offsetWidth; ring.classList.add("go"); }, true);
  addEventListener("mouseup", () => p.classList.remove("down"), true);
  const medal = () => { for (const t of document.querySelectorAll(".toasts > *")) if (t.textContent.includes("Medal")) t.classList.add("clip-hidden"); };
  new MutationObserver(medal).observe(document.body, { childList: true, subtree: true });
  const visible = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility !== "hidden"; };
  window.__clip = {
    hideToasts() { for (const t of document.querySelectorAll(".toasts > *")) t.classList.add("clip-hidden"); },
    tick() { tick.style.background = tick.style.background ? "" : "rgba(0, 0, 0, .01)"; },
    rect({ sel, text, near }) {
      let found = [...document.querySelectorAll(sel)].filter((e) => visible(e) && (!text || e.textContent.includes(text)));
      if (near) {
        const depth = (e) => { let n = 0; for (let a = e; a; a = a.parentElement, n++) if (a.textContent.includes(near)) return n; return Infinity; };
        found = found.map((e) => [e, depth(e)]).filter(([, d]) => d < Infinity).sort((a, b) => a[1] - b[1]).map(([e]) => e);
      }
      const r = found[0]?.getBoundingClientRect();
      return r ? { x: r.left, y: r.top, w: r.width, h: r.height } : null;
    },
    scroll(sel, by, ms) {
      const el = document.querySelector(sel);
      const from = el.scrollTop, start = performance.now(), keep = el.style.scrollBehavior;
      el.style.scrollBehavior = "auto";
      return new Promise((done) => {
        const step = (now) => {
          const t = Math.min(1, (now - start) / ms), e = t < .5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2;
          el.scrollTop = from + by * e;
          if (t < 1) requestAnimationFrame(step); else { el.style.scrollBehavior = keep; done(true); }
        };
        requestAnimationFrame(step);
      });
    },
  };
})()`;

/** The steps a clip's prep and run get. */
function steps(clip, marks) {
  let at = clip.from;
  const mouse = (type, [x, y], extra = {}) => send("Input.dispatchMouseEvent", { type, x, y, button: "none", buttons: 0, ...extra });
  const point = async (to) => {
    if (Array.isArray(to)) return to;
    const r = await evaluate(`window.__clip.rect(${JSON.stringify(to)})`);
    if (!r) throw new Error(`nothing on screen matches ${JSON.stringify(to)}`);
    return [Math.round(r.x + r.w / 2), Math.round(r.y + r.h / 2)];
  };
  // eased, with a slight bow like a hand moving a mouse, about as fast as a person does it
  const glide = async (to, ms) => {
    const [x0, y0] = at, [x1, y1] = to, d = Math.hypot(x1 - x0, y1 - y0);
    if (d < 1) return;
    ms ??= Math.min(800, Math.max(330, 260 + d * 0.55));
    const nx = -(y1 - y0) / d, ny = (x1 - x0) / d, bow = Math.min(50, d * 0.07);
    for (const start = Date.now(); ;) {
      const t = Math.min(1, (Date.now() - start) / ms);
      const e = t < .5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2;
      const b = Math.sin(Math.PI * e) * bow;
      await mouse("mouseMoved", [x0 + (x1 - x0) * e + nx * b, y0 + (y1 - y0) * e + ny * b]);
      if (t >= 1) break;
      await sleep(12);
    }
    at = to;
  };
  const c = {
    wait: sleep,
    js: evaluate,
    until: (expr, ms) => until(expr, ms),
    poster: () => { marks.poster = Date.now() / 1000; },
    async move(to, ms) { await glide(await point(to), ms); },
    async nudge(dx, dy) { await glide([at[0] + dx, at[1] + dy]); },
    async click(to) {
      const p = await point(to);
      await glide(p);
      await sleep(140);
      await mouse("mousePressed", p, { button: "left", buttons: 1, clickCount: 1 });
      await sleep(90);
      await mouse("mouseReleased", p, { button: "left", buttons: 0, clickCount: 1 });
    },
    scroll: (sel, by, ms) => evaluate(`window.__clip.scroll(${JSON.stringify(sel)}, ${by}, ${ms})`),
    /** A key pressed with Ctrl, Alt or Shift held, the way a hand does it: c.key("k", { ctrl: true, alt: true }). */
    async key(key, { ctrl = false, alt = false, shift = false } = {}) {
      const held = [ctrl && ["Control", "ControlLeft", 17, 2], alt && ["Alt", "AltLeft", 18, 1], shift && ["Shift", "ShiftLeft", 16, 8]].filter(Boolean);
      let modifiers = 0;
      const press = (type, k, code, vk) => send("Input.dispatchKeyEvent", { type, key: k, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers });
      for (const [k, code, vk, bit] of held) { modifiers |= bit; await press("rawKeyDown", k, code, vk); await sleep(40); }
      const vk = { Tab: 9, Enter: 13, Escape: 27 }[key] ?? key.toUpperCase().charCodeAt(0);
      const code = key.length === 1 ? `Key${key.toUpperCase()}` : key;
      await press("rawKeyDown", key, code, vk);
      await sleep(70);
      await press("keyUp", key, code, vk);
      for (const [k, code, kvk, bit] of held.reverse()) { await sleep(30); modifiers &= ~bit; await press("keyUp", k, code, kvk); }
    },
    home: () => glide(clip.from),
  };
  return c;
}

/** Frames to an MP4 that fades back into its first frame, and the poster. */
function encode(clip, list, end, posterAt) {
  const width = clip.size?.[0] ?? W;
  const dir = dirname(list[0][0]);
  const lines = ["ffconcat version 1.0"];
  list.forEach(([file, ts], i) => {
    const next = i + 1 < list.length ? list[i + 1][1] : end;
    lines.push(`file '${relative(dir, file)}'`, `duration ${Math.max(0.001, next - ts).toFixed(4)}`);
  });
  lines.push(`file '${relative(dir, list.at(-1)[0])}'`);
  writeFileSync(join(dir, "frames.txt"), lines.join("\n"));
  const total = end - list[0][1];
  const scale = `fps=30,scale=${width}:-2:flags=lanczos,format=yuv420p,setsar=1`;
  const mp4 = join(OUT, `${clip.file}.mp4`);
  let crf = 18;
  for (; ; crf += 2) {
    const r = spawnSync("ffmpeg", [
      "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", join(dir, "frames.txt"),
      "-loop", "1", "-framerate", "30", "-t", String(FADE + 0.1), "-i", list[0][0],
      "-filter_complex", `[0:v]${scale}[a];[1:v]${scale}[b];[a][b]xfade=transition=fade:duration=${FADE}:offset=${(total - FADE).toFixed(3)}[v]`,
      "-map", "[v]", "-an", "-c:v", "libx264", "-preset", "slow", "-crf", String(crf), "-profile:v", "high", "-pix_fmt", "yuv420p",
      "-r", "30", "-movflags", "+faststart", mp4,
    ], { stdio: ["ignore", "ignore", "pipe"] });
    if (r.status !== 0) throw new Error(`ffmpeg: ${r.stderr.toString().trim().split("\n").at(-1)}`);
    if (statSync(mp4).size <= MAX_BYTES || crf >= 34) break;
  }
  const still = (posterAt ? list.findLast(([, ts]) => ts <= posterAt) : null) ?? list.at(-1);
  const webp = join(OUT, `${clip.file}.webp`);
  const r = spawnSync("ffmpeg", ["-y", "-loglevel", "error", "-i", still[0], "-vf", `scale=${width}:-2:flags=lanczos`, "-c:v", "libwebp", "-quality", "85", webp]);
  if (r.status !== 0) throw new Error("ffmpeg couldn't save the poster");
  return { mp4, webp, crf, seconds: total + 0.1, bytes: statSync(mp4).size };
}

await send("Page.enable");
await send("Runtime.enable");

const saved = [], skipped = [];
let script = null;
for (const clip of clips) {
  const [w, h] = clip.size ?? [W, H];
  const seed = {
    "gm.game": clip.game, "gm.intro": "0", "gm.tour": "done", "gm.view": "home", "gm.side.collapsed": "0",
    "gm.motion": "1", "gm.motion.bg": "1", "gm.motion.scroll": "1",
    // null: every game wears its own theme
    ...(clip.theme ? { [`gm.theme.${clip.game}`]: clip.theme, [`gm.scheme.${clip.theme}`]: "dark", [`gm.scheme.${clip.game}`]: "dark" } : {}),
    ...clip.seed,
  };
  if (script) await send("Page.removeScriptToEvaluateOnNewDocument", { identifier: script });
  script = (await send("Page.addScriptToEvaluateOnNewDocument", {
    // the demo keeps its settings in memory: marking the first start done skips the welcome card and its toasts
    source: `if (location.port === ${JSON.stringify(DEMO_PORT)}) {
      localStorage.clear(); const s = ${JSON.stringify(seed)}; for (const k in s) localStorage.setItem(k, s[k]);
      import("/src/lib/demo/db.ts").then(({ demoDb }) => {
        demoDb.settings.set("onboarded", "1");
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
    await send("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: 1, mobile: false });
    await send("Page.navigate", { url: "about:blank" });
    await send("Page.navigate", { url: URL + (clip.hash ?? "") });
    if (!await until(`!!document.querySelector(${JSON.stringify(clip.hash ? "#root *" : ".app .view")})`, 20000)) throw new Error("the app didn't start");
    if (!clip.hash) {
      // mods for adults: hidden, so every picture on the site is safe to show
      await evaluate(`${appModule("/src/lib/prefs.ts")}.then((p) => p.setAdultPreset("hide"))`);
      if (clip.go) await evaluate(`${appModule("/src/lib/store.ts")}.then((s) => s.go(${JSON.stringify(clip.go)}))`);
    }
    await sleep(1500);
    await until(`!document.querySelector("#root [role=progressbar], #root .waiting")`, 15000);
    if (clip.images) await until(`[...document.images].filter((i) => i.getBoundingClientRect().top < innerHeight).every((i) => i.complete)`, 15000);
    await evaluate(PAGE_KIT);
    const marks = {};
    const c = steps(clip, marks);
    await clip.prep?.(c);
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: clip.from[0], y: clip.from[1], button: "none", buttons: 0 });
    await evaluate(`window.__clip.hideToasts(); document.activeElement?.blur?.()`);
    await sleep(1200);

    frameDir = join(WORK, clip.file);
    rmSync(frameDir, { recursive: true, force: true });
    mkdirSync(frameDir, { recursive: true });
    await send("Page.startScreencast", { format: "jpeg", quality: 92, maxWidth: w, maxHeight: h, everyNthFrame: 1 });
    // the screencast's first frame can be one from before the toasts were hidden: wait for one painted now
    await sleep(300);
    since = Date.now() / 1000;
    frames = [];
    for (let i = 0; i < 40 && !frames.length; i++) { await evaluate(`window.__clip.tick()`); await sleep(50); }
    const note = await clip.run(c);
    await c.home();
    await sleep(FADE * 1000 + 100);
    await send("Page.stopScreencast");
    const end = Date.now() / 1000;
    const list = frames;
    frames = null;
    if (list.length < 10) throw new Error("hardly any frames came in");
    const out = encode(clip, list, Math.max(end, list.at(-1)[1] + 0.05), marks.poster);
    saved.push(out.mp4, out.webp);
    console.log(`${relative(process.cwd(), out.mp4)}  ${out.seconds.toFixed(1)} s, ${(out.bytes / 1024 / 1024).toFixed(2)} MB at CRF ${out.crf}, ${list.length} frames${note ? `  (${note})` : ""}`);
    console.log(relative(process.cwd(), out.webp));
  } catch (e) {
    frames = null;
    skipped.push(`${clip.file}: ${e.message}`);
  }
}
ws.close();
chrome.kill();
await sleep(500);
rmSync(WORK, { recursive: true, force: true });
if (skipped.length) console.log(`\nskipped:\n  ${skipped.join("\n  ")}`);
console.log(`\n${saved.length / 2} of ${clips.length} saved to ${relative(process.cwd(), OUT)}`);
