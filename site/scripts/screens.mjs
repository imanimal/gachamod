// Checks that every screen of the site fits the window whole, and takes their pictures. It jumps to each one: headless
// Chrome doesn't pass the wheel on, so scrolling has tests of its own.
//
//   npm --prefix site run build
//   node site/scripts/screens.mjs                          1280x720 to 2560x1440, the sizes the site promises
//   node site/scripts/screens.mjs 1280x720 1920x1080       only these windows
//   node site/scripts/screens.mjs 1280x720 sheet=<dir>     and a sheet of the screens in that folder
//   node site/scripts/screens.mjs 1280x720 game=sp         the page a link for that game opens
//   node site/scripts/screens.mjs 390x844 sheet=<dir>      a phone, where the page scrolls freely: a window at a time
//
// Run it after changing a word or a picture. It fails when text or a control is outside the window or its card, under the
// top bar or closer to it than 16 px, or over other text or a picture. On a phone it only looks for text that sticks
// out sideways. A minute per size.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { launch, sleep } from "./demo.mjs";

const DIST = process.env.DIST ?? join(import.meta.dirname, "../dist");
const args = process.argv.slice(2), sheetDir = args.find((a) => a.startsWith("sheet="))?.slice(6);
const game = args.find((a) => a.startsWith("game="));
const sizes = args.filter((a) => /^\d+x\d+$/.test(a));
if (!sizes.length) sizes.push("1280x720", "1366x768", "1536x864", "1440x900", "1920x1080", "2560x1440");

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".png": "image/png", ".webp": "image/webp", ".woff2": "font/woff2", ".mp4": "video/mp4", ".ico": "image/x-icon" };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname), file = join(DIST, path === "/" ? "index.html" : path);
  if (!existsSync(file) || statSync(file).isDirectory()) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { "Content-Type": TYPES[extname(file)] ?? "application/octet-stream" });
  res.end(readFileSync(file));
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));

/** Runs in the page: the screen in view, and what's wrong with it. */
const look = (id) => {
  const W = document.documentElement.clientWidth, H = innerHeight, BAR = 66;
  const screen = document.getElementById(id);
  const wrong = [], texts = [], at = screen.getBoundingClientRect();
  if (Math.abs(at.top) > .6 || Math.abs(at.height - H) > 1) wrong.push(`the screen is at ${at.top.toFixed(1)}, ${Math.round(at.height)} tall`);
  let small = 99;
  const walk = document.createTreeWalker(screen, NodeFilter.SHOW_TEXT);
  for (let n; (n = walk.nextNode());) {
    const e = n.parentElement;
    if (!n.data.trim() || e.closest(".sr, .act") || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const px = parseFloat(getComputedStyle(e).fontSize), what = `"${n.data.trim().slice(0, 30)}"`, range = document.createRange();
    range.selectNodeContents(n);
    small = Math.min(small, px);
    for (const r of range.getClientRects()) {
      if (r.width < 1) continue;
      // the letters, not the line's box
      const mid = (r.top + r.bottom) / 2, t = mid - px * .5, b = mid + px * .5;
      if (b > H - 4 || r.right > W - 4 || r.left < 4) wrong.push(`${what} leaves the window`);
      if (t < BAR + 16) wrong.push(`${what} is ${(t - BAR).toFixed(1)} px from the top bar`);
      const box = e.closest(".fcard, .band, .get, .look, .steps li")?.getBoundingClientRect();
      if (box && (b > box.bottom - 3 || r.right > box.right - 3 || t < box.top + 3 || r.left < box.left + 3)) wrong.push(`${what} is cut by its card`);
      const crop = e.closest(".fcard")?.querySelector(".crop").getBoundingClientRect();
      if (crop && r.right > crop.left + 1 && r.left < crop.right - 1 && b > crop.top + 1 && t < crop.bottom - 1) wrong.push(`${what} is over the picture`);
      for (const o of texts) if (o.e !== e && Math.min(o.r, r.right) - Math.max(o.l, r.left) > 2 && Math.min(o.b, b) - Math.max(o.t, t) > 2) wrong.push(`${what} is over ${o.what}`);
      texts.push({ e, what, l: r.left, r: r.right, t, b });
    }
  }
  for (const e of screen.querySelectorAll(".act > div")) {
    const a = e.getBoundingClientRect();
    for (const o of texts) if (Math.min(o.r, a.right) - Math.max(o.l, a.left) > 2 && Math.min(o.b, a.bottom) - Math.max(o.t, a.top) > 2) wrong.push(`the little card is over ${o.what}`);
  }
  const crop = screen.querySelector(".act-move") && screen.querySelector(".crop").getBoundingClientRect(), move = screen.querySelector(".act-move > div")?.getBoundingClientRect();
  if (crop && move.bottom > crop.top && move.right > crop.left) wrong.push("the little card is over the managers' names");
  const list = screen.querySelector(".looks")?.getBoundingClientRect(), line = screen.querySelector(".themes .line")?.getBoundingClientRect();
  if (list && list.top - line.bottom < 12) wrong.push(`the list of games is ${(list.top - line.bottom).toFixed(1)} px under the text`);
  for (const e of screen.querySelectorAll("a, button, .win, .fcard, .stage, .get-mark, table")) {
    const r = e.getBoundingClientRect();
    if (r.width && !e.closest(".mark") && (r.bottom > H + .5 || r.top < BAR + 16 || r.left < -.5 || r.right > W + .5)) wrong.push(`${e.className.baseVal ?? e.className ?? e.tagName} leaves the window`);
  }
  return { id: screen.id, small: Math.round(small * 10) / 10, wrong: [...new Set(wrong)] };
};

/** Runs in the page: text that leaves the window sideways, and whether the page can be pushed sideways at all. */
const sideways = () => {
  const out = [], walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT), range = document.createRange();
  if (document.documentElement.scrollWidth > innerWidth) out.push(`the page is ${document.documentElement.scrollWidth} wide`);
  for (let n; (n = walk.nextNode());) {
    if (!n.data.trim() || n.parentElement.closest(".sr, .skip, .act, .looks, script, style")) continue;
    range.selectNodeContents(n);
    if ([...range.getClientRects()].some((r) => r.width && (r.right > innerWidth || r.left < 0))) out.push(`"${n.data.trim().slice(0, 40)}" leaves the window`);
  }
  return out;
};

const page = await launch();
let failed = 0;
page.on["Runtime.exceptionThrown"] = (e) => { failed++; console.log(`error in the page: ${(e.exceptionDetails.exception?.description ?? e.exceptionDetails.text).split("\n")[0]}`); };
try {
  for (const size of sizes) {
    const [width, height] = size.split("x").map(Number), phone = width < 900 || height < 540, shots = [];
    const tag = `${size}${game ? `-${game.slice(5)}` : ""}`;
    const shoot = async () => { if (sheetDir) shots.push((await page.send("Page.captureScreenshot", { format: "jpeg", quality: 86 })).data); };
    await page.size(width, height, 1);
    await page.send("Page.navigate", { url: "about:blank" });
    await page.send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/${game ? `?${game}` : ""}` });
    if (!await page.until('document.querySelector(".hero.in")', 90000)) { failed++; console.log(`${tag}: the page never opened`); continue; }
    await sleep(3000);
    const say = (what, wrong, small) => { if (wrong.length) failed++; console.log(`${tag}  ${what}  ${wrong.length ? wrong.join("; ") : small ? `fits, smallest text ${small} px` : "nothing sticks out"}`); };
    if (phone) {
      const tall = await page.js("document.documentElement.scrollHeight");
      for (let y = 0; y < tall; y += height) {
        await page.js(`scrollTo({ top: ${y}, behavior: "instant" })`);
        await sleep(2600);
        await shoot();
        say(`at ${y}`, await page.js(`(${sideways})()`));
      }
    } else {
      for (const id of await page.js('[...document.querySelectorAll(".screen")].map((e) => e.id)')) {
        await page.js(`document.getElementById("${id}").scrollIntoView({ behavior: "instant" })`);
        await page.until(`document.getElementById("${id}").classList.contains("in")`, 5000);
        await sleep(2700);
        const r = await page.js(`(${look})("${id}")`);
        await shoot();
        say(`#${id}`, r.wrong, r.small);
      }
      for (const id of ["faq", "credits"]) { await page.js(`document.getElementById("${id}").scrollIntoView({ behavior: "instant" })`); await sleep(900); await shoot(); }
    }
    if (sheetDir) {
      mkdirSync(sheetDir, { recursive: true });
      shots.forEach((s, i) => writeFileSync(join(sheetDir, `${tag}-${String(i + 1).padStart(2, "0")}.jpg`), Buffer.from(s, "base64")));
      const w = phone ? 260 : 632, cols = phone ? 8 : 3, h = Math.round(w * height / width), rows = Math.ceil(shots.length / cols);
      await page.send("Page.navigate", { url: "about:blank" });
      await page.size(cols * (w + 6) + 6, rows * (h + 6) + 6, 1);
      await page.js(`document.body.style.cssText = "margin:6px;background:#222;display:grid;gap:6px;grid-template-columns:repeat(${cols},${w}px)"; 1`);
      for (const s of shots) await page.js(`(() => { const i = new Image(${w}, ${h}); i.src = "data:image/jpeg;base64,${s}"; document.body.append(i); return i.decode(); })()`);
      writeFileSync(join(sheetDir, `screens-${tag}.jpg`), Buffer.from((await page.send("Page.captureScreenshot", { format: "jpeg", quality: 86 })).data, "base64"));
    }
  }
} finally { await page.close(); server.close(); }
if (failed) { console.log(`\n${failed} things are wrong`); process.exitCode = 1; }
