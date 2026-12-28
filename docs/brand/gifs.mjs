// Animated GIFs for the GameBanana pages, recorded from the browser demo: `motion` (pages, their movement, light and
// dark) and `skins` (a skin picked in the menu over the game). 800x450, saved as
// docs/gamebanana/pictures/<game>-<name>.gif. The clock and the mouse are clips.mjs's (site/scripts), so a GIF comes out
// the same on a busy PC, only later.
//
//   npx vite --port 1453 --strictPort            the demo, in another terminal
//   node docs/brand/gifs.mjs zzz                 both GIFs of a game; `zzz-motion` one of them; nothing: all
//   GIF_FRAMES=<dir> node docs/brand/gifs.mjs    also saves a sheet of frames per GIF there, to look through
//
// Then: node docs/brand/credits.mjs
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { APP, GAMES, SITE, STILL, launch, onlyProblems, openApp, sleep } from "../../site/scripts/demo.mjs";
import { keep, look } from "./shown.mjs";

const HERE = import.meta.dirname, OUT = join(HERE, "../gamebanana/pictures");
const FPS = 15, SIZE = [800, 450];

const clips = readFileSync(join(SITE, "scripts/clips.mjs"), "utf8");
const { CLOCK, steps } = new Function("look", "FPS", `${clips.slice(clips.indexOf("/** Runs before the app. Once"), clips.indexOf("// ── the video ──"))}; return { CLOCK, steps };`)(look, FPS);

/** A pointer in the page, since a picture of it has none. */
const POINTER = `addEventListener("DOMContentLoaded", () => {
  const p = document.createElement("div");
  p.style.cssText = "position:fixed;left:-40px;top:0;z-index:2147483647;pointer-events:none;filter:drop-shadow(0 1px 3px rgb(0 0 0/.5))";
  p.innerHTML = '<svg width="24" height="32" viewBox="0 0 20 28"><path d="M2 2v21.5l5.600-5.1 3.700 8.7 4-1.7-3.700-8.500h7.900z" fill="#fff" stroke="#16171a" stroke-width="1.7" stroke-linejoin="round"/></svg>';
  document.documentElement.append(p);
  const at = (e) => { p.style.left = e.clientX - 2 + "px"; p.style.top = e.clientY - 2 + "px"; };
  addEventListener("mousemove", at, true);
  addEventListener("mousedown", () => { p.style.scale = ".85"; }, true);
  addEventListener("mouseup", () => { p.style.scale = "1"; }, true);
});`;

const scheme = (id, choice) => `(async () => { ${APP} const th = await load("/src/lib/theme.ts");
  th.setScheme(${JSON.stringify(choice)}, demoDb.games.find((g) => g.id === ${JSON.stringify(id)})); return true; })()`;
const go = (route) => `(async () => { ${APP} S.go(${JSON.stringify(route)}); return true; })()`;

// the website leaves Honkai Impact 3rd out, so demo.mjs doesn't have it: as in capture.mjs
GAMES.push({ id: "hi3", gb: 10349, who: "Raiden Mei", dir: "D:\\Games\\Honkai Impact 3rd Game", importer: "HIMI", library: [628928, 523829, 638839, 573902, 676670],
  second: { name: "Abyss", description: "Mei with horns", icon: "icon:flame", color: "#59c3f5" }, banners: [628928, 573902] });

const GIFS = {
  motion: {
    games: GAMES.map((g) => g.id), from: [700, 420],
    // every page of the tour once, so its pictures are there when it's recorded
    async prep(browser) {
      for (const route of [{ view: "library", tab: "all" }, { view: "browse" }, { view: "profiles" }, { view: "home" }]) { await browser.js(go(route)); await sleep(2500); }
    },
    async run(c, id) {
      const page = async (route, ms) => { await c.js(go(route)); await c.wait(ms); };
      const nav = async (view, ms) => { await c.click({ sel: `.nv[data-view="${view}"]` }); await c.wait(ms); };
      await c.wait(600);
      await page({ view: "library", tab: "all" }, 900);
      await c.move({ sel: "main.view .mod-card", nth: 1 });
      await c.wait(300);
      await nav("browse", 1100);
      await c.move({ sel: "main.view .gb-card", nth: 1 });
      await c.wait(400);
      await page({ view: "profiles" }, 1100);
      const was = await c.js(`document.documentElement.dataset.scheme`);
      await c.js(scheme(id, was === "light" ? "dark" : "light"));
      await c.wait(1300);
      await c.js(scheme(id, was));
      await c.wait(600);
      await nav("home", 600);
      await c.home();
      await c.wait(300);
    },
  },
  skins: {
    games: GAMES.map((g) => g.id).filter((id) => !STILL.includes(id)), from: [640, 400], overlay: true,
    // the tiles' and characters' pictures come a moment after the menu
    // mods with nothing wrong with them: onlyProblems answers with none for these games
    async prep(browser, id) {
      await browser.js(onlyProblems(id));
      await browser.js(`(async () => { ${APP} T.registerDemo({ fixes_health: async () => [] }); await (await load("/src/lib/fixes.ts")).reloadHealth(${JSON.stringify(id)}, true); return true; })()`);
      // stay open after a pick, so the change shows instead of the menu closing
      await browser.js(`(() => { const box = [...document.querySelectorAll("label")].find((l) => l.textContent.includes("Close after picking"))?.querySelector("input"); if (box?.checked) box.click(); return true; })()`);
      await sleep(2500);
      await browser.until('!document.querySelector(".portrait .avatar-t") && [...document.querySelectorAll(".ov-tile img")].length > 1 && [...document.images].every((i) => i.complete)', 25000);
      await sleep(2000);
    },
    async run(c) {
      await c.wait(600);
      const skin = ".ov-tile:not(.ov-off)";
      for (const nth of [1, 2, 0]) { await c.click({ sel: skin, nth }); await c.wait(900); }
      await c.home();
      await c.wait(400);
    },
  },
};

const words = process.argv.slice(2);
const wanted = GAMES.flatMap(({ id }) => Object.entries(GIFS).filter(([name, g]) => g.games.includes(id)
  && (!words.length || words.includes(id) || words.includes(name) || words.includes(`${id}-${name}`))).map(([name, gif]) => ({ id, name, gif })));

const page = await launch();
const failed = [];
try {
  await page.send("Page.addScriptToEvaluateOnNewDocument", { source: `${CLOCK};\n${POINTER}` });
  for (const { id, name, gif } of wanted) {
    const dir = mkdtempSync(join(tmpdir(), "gm-gif-"));
    try {
      await openApp(page, id, { size: SIZE, scale: 1, overlay: gif.overlay });
      if (gif.overlay) await page.until('[...document.querySelectorAll(".ov-tile")].some((e) => e.getBoundingClientRect().width)', 20000);
      await sleep(1500);
      await gif.prep?.(page, id);
      const frames = [], seen = new Set();
      const c = steps(page, gif, [0, 0], SIZE, frames, seen);
      await c.place();
      await sleep(400);
      await page.js("__clock.stop()");
      await gif.run(c, id);
      frames.forEach(([data], i) => writeFileSync(join(dir, `${String(i).padStart(4, "0")}.jpg`), Buffer.from(data, "base64")));
      const out = join(OUT, `${id}-${name}.gif`);
      const ffmpeg = (args) => { if (spawnSync("ffmpeg", ["-v", "error", "-y", ...args], { stdio: "inherit" }).status !== 0) throw new Error("ffmpeg failed"); };
      for (const [colors, dither] of [[256, "bayer:bayer_scale=4"], [160, "none"], [96, "none"], [48, "none"]]) {
        ffmpeg(["-framerate", `${FPS}`, "-i", join(dir, "%04d.jpg"), "-vf", `split[a][b];[a]palettegen=max_colors=${colors}:stats_mode=full[p];[b][p]paletteuse=dither=${dither}:diff_mode=rectangle`, "-loop", "0", out]);
        if (statSync(out).size < 5e6) break;
      }
      if (process.env.GIF_FRAMES) {
        mkdirSync(process.env.GIF_FRAMES, { recursive: true });
        ffmpeg(["-i", out, "-vf", `select='not(mod(n\\,${Math.ceil(frames.length / 12)}))',scale=400:225,tile=3x4`, "-frames:v", "1", join(process.env.GIF_FRAMES, `${id}-${name}.jpg`)]);
      }
      keep({ [`docs/gamebanana/pictures/${id}-${name}.gif`]: [...seen] });
      console.log(`${id}-${name}.gif ${frames.length} frames ${(statSync(out).size / 1e6).toFixed(2)} MB`);
    } catch (e) { failed.push(`${id}-${name}: ${e.message.split("\n")[0]}`); }
    rmSync(dir, { recursive: true, force: true });
  }
} finally { await page.close(); }
if (failed.length) { console.log(`not made:\n  ${failed.join("\n  ")}`); process.exitCode = 1; }
