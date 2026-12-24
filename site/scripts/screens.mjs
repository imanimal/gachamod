// Checks that every screen of the site fits the window whole, and takes their pictures. It goes down the page one wheel
// notch at a time, so it also checks that a notch moves one screen and lands on it.
//
//   npm --prefix site run build
//   node site/scripts/screens.mjs                          1280x720 to 2560x1440, the sizes the site promises
//   node site/scripts/screens.mjs 1280x720 1920x1080       only these windows
//   node site/scripts/screens.mjs 1280x720 sheet=<dir>     and a sheet of the screens in that folder
//
// Run it after changing a word or a picture. It fails when text or a control is outside the window or its card, under the
// top bar (which comes back on the way up), or over other text or a picture. A minute per size.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { launch, sleep } from "../../docs/brand/chrome.mjs";

const DIST = join(import.meta.dirname, "../dist");
const args = process.argv.slice(2), sheetDir = args.find((a) => a.startsWith("sheet="))?.slice(6);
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
const look = () => {
  const W = document.documentElement.clientWidth, H = innerHeight, BAR = 66;
  const screen = document.elementFromPoint(W / 2, H / 2)?.closest(".screen, .rest");
  if (!screen || screen.matches(".rest")) return { id: screen?.id ?? "?", end: true };
  const wrong = [], texts = [], at = screen.getBoundingClientRect();
  if (Math.abs(at.top) > .6 || Math.abs(at.height - H) > 1) wrong.push(`the screen is at ${at.top.toFixed(1)}, ${Math.round(at.height)} tall`);
  let small = 99;
  const walk = document.createTreeWalker(screen, NodeFilter.SHOW_TEXT);
  for (let n; (n = walk.nextNode());) {
    const e = n.parentElement;
    if (!n.data.trim() || e.closest(".sr") || !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const px = parseFloat(getComputedStyle(e).fontSize), what = `"${n.data.trim().slice(0, 30)}"`, range = document.createRange();
    range.selectNodeContents(n);
    small = Math.min(small, px);
    for (const r of range.getClientRects()) {
      if (r.width < 1) continue;
      // the letters, not the line's box
      const mid = (r.top + r.bottom) / 2, t = mid - px * .5, b = mid + px * .5;
      if (b > H - 4 || r.right > W - 4 || r.left < 4) wrong.push(`${what} leaves the window`);
      if (t < BAR) wrong.push(`${what} is under the top bar`);
      const box = e.closest(".fcard, .band, .get, .look, .steps li")?.getBoundingClientRect();
      if (box && (b > box.bottom - 3 || r.right > box.right - 3 || t < box.top + 3 || r.left < box.left + 3)) wrong.push(`${what} is cut by its card`);
      const crop = e.closest(".fcard")?.querySelector(".crop").getBoundingClientRect();
      if (crop && r.right > crop.left + 1 && r.left < crop.right - 1 && b > crop.top + 1 && t < crop.bottom - 1) wrong.push(`${what} is over the picture`);
      for (const o of texts) if (o.e !== e && Math.min(o.r, r.right) - Math.max(o.l, r.left) > 2 && Math.min(o.b, b) - Math.max(o.t, t) > 2) wrong.push(`${what} is over ${o.what}`);
      texts.push({ e, what, l: r.left, r: r.right, t, b });
    }
  }
  for (const e of screen.querySelectorAll("a, button, .win, .fcard, .stage, .get-mark, table")) {
    const r = e.getBoundingClientRect();
    if (r.width && !e.closest(".mark") && (r.bottom > H + .5 || r.top < BAR || r.left < -.5 || r.right > W + .5)) wrong.push(`${e.className.baseVal ?? e.className ?? e.tagName} leaves the window`);
  }
  return { id: screen.id, small: Math.round(small * 10) / 10, wrong: [...new Set(wrong)] };
};

const browser = await launch();
let failed = 0;
try {
  for (const size of sizes) {
    const [width, height] = size.split("x").map(Number), page = await browser.open(), shots = [];
    await page.size(width, height, 1);
    await page.send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/` });
    await page.until('document.querySelector(".hero.in")', 60000);
    await sleep(3000);
    for (let last = "", n = 0; n < 30; n++) {
      const r = await page.js(`(${look})()`);
      if (sheetDir) shots.push((await page.shot({ format: "jpeg", quality: 86 })).toString("base64"));
      if (r.end) { console.log(`${size}: ${n} screens, then the ordinary page`); break; }
      if (r.id === last) r.wrong.push("a notch of the wheel didn't leave it");
      last = r.id;
      if (r.wrong.length) failed++;
      console.log(`${size}  #${r.id}  ${r.wrong.length ? r.wrong.join("; ") : `fits, smallest text ${r.small} px`}`);
      await page.send("Input.dispatchMouseEvent", { type: "mouseWheel", x: width / 2, y: height / 2, deltaX: 0, deltaY: 100 });
      await sleep(2700);
    }
    await page.close();
    if (sheetDir) {
      const paper = await browser.open(), w = 632, h = Math.round(w * height / width), rows = Math.ceil(shots.length / 3);
      await paper.size(3 * w + 24, rows * (h + 6) + 6, 1);
      await paper.js(`document.body.style.cssText = "margin:6px;background:#222;display:grid;gap:6px;grid-template-columns:repeat(3,${w}px)"; 1`);
      for (const s of shots) await paper.js(`(() => { const i = new Image(${w}, ${h}); i.src = "data:image/jpeg;base64,${s}"; document.body.append(i); return i.decode(); })()`);
      mkdirSync(sheetDir, { recursive: true });
      writeFileSync(join(sheetDir, `screens-${size}.jpg`), await paper.shot({ format: "jpeg", quality: 86 }));
      await paper.close();
    }
  }
} finally { await browser.close(); server.close(); }
if (failed) { console.log(`\n${failed} screens don't fit`); process.exitCode = 1; }
