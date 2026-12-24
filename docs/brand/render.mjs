// Renders every marketing picture from fresh captures (capture.mjs) and cards.mjs.
//
//   node docs/brand/render.mjs                    captures the app again, then renders everything
//   node docs/brand/render.mjs zzz swap           only the pictures the words match: a game, a kind, or both
//   node docs/brand/render.mjs --keep zzz         renders from the captures already there
//   node docs/brand/render.mjs --serve            keeps the cards page open on http://localhost:1452/docs/brand/cards.html
//
// The demo is started on port 1451 when nothing answers there, and stopped at the end. Next to the pictures it writes
// shown.json, whose mods are in each (shown.mjs), and it fails when one of them has no credit yet (credits.mjs).
import { createServer } from "node:http";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { spawn, spawnSync } from "node:child_process";
import { dirname, extname, join, normalize, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, pool, sleep } from "./chrome.mjs";
import { keep, left, listed } from "./shown.mjs";
import { DEFAULT_LOOK, LOOKS } from "../../site/src/games.ts";

const HERE = dirname(fileURLToPath(import.meta.url)), ROOT = join(HERE, "../..");
const args = process.argv.slice(2), flag = (f) => { const i = args.indexOf(f); if (i >= 0) args.splice(i, 1); return i >= 0; };
const SERVE = flag("--serve"), KEEP = flag("--keep");
const PORT = 1452, PAGE = `http://localhost:${PORT}/docs/brand/cards.html`;

// the page and its files; games.js is the website's colours without their types
const TYPES = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".svg": "image/svg+xml", ".webp": "image/webp", ".jpg": "image/jpeg", ".png": "image/png", ".woff2": "font/woff2" };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, PAGE).pathname);
  if (path === "/docs/brand/games.js") {
    res.writeHead(200, { "Content-Type": "text/javascript", "Cache-Control": "no-store" });
    return res.end(`export const DEFAULT_LOOK = ${JSON.stringify(DEFAULT_LOOK)}, LOOKS = ${JSON.stringify(LOOKS)};`);
  }
  const file = normalize(join(ROOT, path));
  if (!file.startsWith(normalize(ROOT)) || !TYPES[extname(file)] || !existsSync(file)) { res.writeHead(404); return res.end(); }
  res.writeHead(200, { "Content-Type": TYPES[extname(file)], "Cache-Control": "no-store" });
  res.end(readFileSync(file));
});
await new Promise((done, fail) => { server.on("error", fail); server.listen(PORT, "localhost", done); });
if (SERVE) console.log(`${PAGE}\nCtrl+C stops it`);
else {
  const { cards, banners } = await loadCards();
  const words = args.map((a) => a.toLowerCase());
  const every = [
    ...cards("en").map((c) => ({ ...c, lang: "en", file: `docs/gamebanana/pictures/${c.id}.jpg` })),
    ...cards("zh-CN").map((c) => ({ ...c, lang: "zh-CN", file: `docs/caimogu/pictures/${c.id}.jpg` })),
    ...banners.map((c) => ({ ...c, lang: "en" })),
  ];
  // a word is a game, a kind, a language ("en", "zh") or part of a name; a picture has to match one of each sort given
  const sorts = [every.map((c) => c.game), every.map((c) => c.kind), ["en", "zh"]].map((s) => words.filter((w) => s.includes(w)));
  const names = words.filter((w) => !sorts.flat().includes(w));
  const wanted = every.filter((c) => (!words.length || names.some((w) => c.id.includes(w))
    || (sorts.flat().length && [c.game, c.kind, c.lang.slice(0, 2)].every((v, i) => !sorts[i].length || sorts[i].includes(v)))));
  if (!wanted.length) { console.error(`nothing matches ${args.join(" ")}`); process.exit(1); }

  // cards that moved or left the list: their old files go, so nobody uploads them
  for (const dir of ["docs/gamebanana/pictures", "docs/caimogu/pictures"]) {
    for (const f of existsSync(join(ROOT, dir)) ? readdirSync(join(ROOT, dir)) : []) {
      if (/^[a-z0-9]+-\d+-[a-z0-9]+\.jpg$/.test(f) && !every.some((c) => c.file === `${dir}/${f}`)) { rmSync(join(ROOT, dir, f)); console.log(`removed ${dir}/${f}`); }
    }
  }

  const failed = [];
  if (!KEEP) {
    let demo = null;
    const up = () => fetch("http://localhost:1451/").then(() => true, () => false);
    if (!await up()) {
      demo = spawn(process.execPath, [join(ROOT, "node_modules/vite/bin/vite.js"), "--port", "1451", "--strictPort"], { cwd: ROOT, stdio: "ignore" });
      for (let i = 0; i < 100 && !await up(); i++) await sleep(300);
    }
    for (const lang of ["en", "zh-CN"]) {
      const shots = [...new Set(wanted.filter((c) => c.lang === lang).flatMap((c) => c.pieces.map((p) => p.shot)))];
      if (shots.length && spawnSync(process.execPath, [join(HERE, "capture.mjs"), "--lang", lang, ...shots], { stdio: "inherit" }).status !== 0) failed.push(`${lang}: a capture failed (listed above), so its card has the older picture`);
    }
    demo?.kill();
  }

  const browser = await launch();
  const captures = JSON.parse(readFileSync(join(HERE, "captures/index.json"), "utf8")), shows = {};
  let n = 0;
  await pool(wanted, 3, async (c) => {
    const page = await browser.open();
    try {
      await page.size(c.size[0], c.size[1], 1);
      await page.send("Page.navigate", { url: `${PAGE}?card=${c.id}&lang=${c.lang}` });
      await page.until("window.ready", 30000);
      const ready = await page.js("window.ready");
      if (ready !== true) throw new Error(ready || "the page never got ready");
      await sleep(150);
      const seen = await seenOn(page, c, captures);
      const out = join(ROOT, c.file);
      mkdirSync(dirname(out), { recursive: true });
      let data;
      if (out.endsWith(".png")) data = await page.shot({ format: "png" });
      // GameBanana's limit asks for care: the best JPEG under 500 KB
      else for (let q = 93; q >= 70 && (!data || data.length > 490 * 1024); q -= 4) data = await page.shot({ format: "jpeg", quality: q });
      writeFileSync(out, data);
      shows[c.file] = seen;
      console.log(`${++n}/${wanted.length} ${relative(ROOT, out).replaceAll("\\", "/")} ${Math.round(data.length / 1024)} KB`);
    } catch (e) { failed.push(`${c.id} ${c.lang}: ${e.message}`); }
    await page.close();
  });
  keep(shows);
  const on = await sheets(browser, every), all = listed();
  keep(Object.fromEntries(Object.entries(on).map(([sheet, cards]) => [sheet, cards.flatMap((f) => all[f]?.shows ?? [])])));
  await browser.close();
  server.close();
  if (failed.length) { console.log(`\nnot rendered:\n  ${failed.join("\n  ")}`); process.exitCode = 1; }
  if (spawnSync(process.execPath, [join(HERE, "credits.mjs"), "--check"], { stdio: "inherit" }).status !== 0) process.exitCode = 1;
  process.exit();
}

/** Whose mods are on a card: what each capture had on screen (`seen`), as far as the card shows that part of it. */
async function seenOn(page, c, captures) {
  const pieces = await page.js(`[...document.querySelectorAll(".piece")].map((p) => { const img = p.querySelector("img"), box = (e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; };
    return { file: decodeURIComponent(img.src.split("/captures/")[1]), box: box(p), img: box(img), wide: img.offsetWidth }; })`);
  return pieces.flatMap(({ file, box, img, wide }, i) => {
    const { seen } = captures.find((r) => r.file === file);
    if (!seen) throw new Error(`nobody noted whose mods are in captures/${file}: leave out --keep`);
    const scale = img[2] / wide, area = [box[0], box[1], Math.min(box[2], c.size[0] - box[0]), Math.min(box[3], c.size[1] - box[1])];
    return left(seen, ([x, y, w, h]) => [img[0] + x * scale, img[1] + y * scale, w * scale, h * scale], area, pieces.slice(i + 1).map((p) => p.box));
  });
}

/** cards.mjs imports games.js, which only the server has: give node the same thing. */
async function loadCards() {
  const code = readFileSync(join(HERE, "cards.mjs"), "utf8").replace(/^import .* from "\.\/games\.js";$/m,
    `const DEFAULT_LOOK = ${JSON.stringify(DEFAULT_LOOK)}, LOOKS = ${JSON.stringify(LOOKS)};`);
  return import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);
}

/** The contact sheets, from every picture on disk: all cards of a language, and the covers at the size GameBanana's
 *  lists show them on its dark page. Gives which pictures are on each. */
async function sheets(browser, every) {
  const page = await browser.open(), on = {};
  const draw = async (list, file, cols, w, h, css) => {
    const there = list.filter((c) => existsSync(join(ROOT, c.file)));
    if (!there.length) return;
    await page.size(cols * w + (cols + 1) * 16, 200, 1);
    const html = `<style>body{margin:16px;display:grid;align-content:start;grid-template-columns:repeat(${cols},${w}px);gap:16px;${css}}figure{margin:0}img{width:${w}px;height:${h}px;display:block}figcaption{padding-top:6px}</style>${
      there.map((c) => `<figure><img src="http://localhost:${PORT}/${c.file}?${Date.now()}"><figcaption>${c.id}</figcaption></figure>`).join("")}`;
    await page.js(`document.body.innerHTML = ${JSON.stringify(html)}; true`);
    await page.until("[...document.images].every((i) => i.complete)", 30000);
    await page.size(cols * w + (cols + 1) * 16, await page.js("document.documentElement.scrollHeight"), 1);
    mkdirSync(join(HERE, "out"), { recursive: true });
    writeFileSync(join(HERE, "out", file), await page.shot({ format: "jpeg", quality: 90 }));
    on[`docs/brand/out/${file}`] = there.map((c) => c.file);
    console.log(`docs/brand/out/${file}`);
  };
  const plain = "background:#262326;color:#cfc9c4;font:13px sans-serif";
  await draw(every.filter((c) => c.lang === "en" && c.file.endsWith(".jpg")), "sheet-en.jpg", 4, 480, 270, plain);
  await draw(every.filter((c) => c.lang === "zh-CN"), "sheet-zh.jpg", 4, 480, 270, plain);
  await draw(every.filter((c) => c.kind === "cover"), "thumbs.jpg", 5, 218, 122, "background:#1c2126;color:#8d979f;font:12px sans-serif");
  await page.close();
  return on;
}
