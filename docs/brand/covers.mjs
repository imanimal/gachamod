// The covers: the first picture of each GameBanana page, which is the thumbnail in its lists (218x122). Several editions
// with different ideas, a letter each, for every game.
//
//   node docs/brand/covers.mjs                    takes the parts of the app again, draws every cover and the sheet
//   node docs/brand/covers.mjs --keep a,e sp,gi   draws from the parts already there: only these editions and games
//   node docs/brand/covers.mjs capture sp menu    takes parts again: which games, which parts (covers-app.mjs). "scene" needs no browser
//   node docs/brand/covers.mjs use b              makes edition b the cover of every page: copies it to
//                                                 docs/gamebanana/pictures/<game>-1-cover.jpg ("old": the covers there were before these)
//   node docs/brand/covers.mjs --serve            keeps the page open to work on: <address>/docs/brand/covers.html?cover=a-sp
//
// covers/<edition>/<game>.jpg are the pictures, covers/sheet.jpg shows Silver Palace, Genshin and Zenless of each,
// covers/shown.json says whose mods are in each. A mod without an entry in credits-more.json, which credits.mjs asks for,
// ends it with an error, and "use" leaves that cover out. The demo runs on a port and a cache of its own (DEMO=<address>
// for one that's already up), Chrome in software.
//
// After "use": node docs/brand/credits.mjs, because other mods are in the pictures now. render.mjs still draws the covers there
// were before these, so run "use" again after it.
import { createServer } from "node:http";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url)), ROOT = join(HERE, "../.."), OUT = join(HERE, "covers"), SHOWN = join(OUT, "shown.json");
export const GAMES = ["sp", "gi", "zzz", "nte", "hsr", "ww", "ef", "hi3", "pgr", "p5x", "gf2", "idv", "ss"], EDITIONS = ["g", "a", "b", "c", "d", "e", "f"];
const args = process.argv.slice(2), flag = (f) => { const i = args.indexOf(f); if (i >= 0) args.splice(i, 1); return i >= 0; };
const SERVE = flag("--serve"), KEEP = flag("--keep");
const json = (file, none = {}) => (existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : none);
const listOf = (word, from) => { const l = word?.split(",") ?? from, odd = l.filter((x) => !from.includes(x)); if (odd.length) { console.error(`there's no ${odd.join(", ")}: ${from.join(" ")}`); process.exit(1); } return l; };

/** The mods on covers that credits.mjs would stop at: every one needs an entry in credits-more.json. */
function uncredited(shown) {
  const more = json(join(HERE, "credits-more.json"));
  return Object.entries(shown).flatMap(([file, ids]) => ids.filter((id) => (id.startsWith("mods/") ? !more[id.slice(5)] : /^https?:/.test(id))).map((id) => `${file}: ${id} has no entry in credits-more.json`));
}

if (args[0] === "use") await use(args[1]);
else if (args[0] === "capture") process.exit(await capture(listOf(args[1], GAMES), args[2]?.split(",")) ? 0 : 1);
else {
  const editions = SERVE ? [] : listOf(args[0], EDITIONS), games = SERVE ? [] : listOf(args[1], GAMES);
  let good = true;
  if (!KEEP && !SERVE) good = await capture(games);
  const { server, page: address } = await serve();
  if (SERVE) console.log(`${address}\nCtrl+C stops it`);
  else { good = await render(address, editions, games) && good; server.close(); process.exit(good ? 0 : 1); }
}

async function capture(games, parts) {
  let vite = null;
  if (!parts || parts.includes("scene")) {
    const { scenes } = await import("./covers-app.mjs"), failed = await scenes(games);
    if (failed.length) console.log(`\nnot taken:\n  ${failed.join("\n  ")}`);
    if (failed.length || parts?.length === 1) return !failed.length;
  }
  if (!process.env.DEMO) {
    const { createServer: demo } = await import("vite");
    vite = await demo({ configFile: join(ROOT, "vite.config.ts"), root: ROOT, cacheDir: join(tmpdir(), "gm-covers-vite"), logLevel: "error", server: { port: 1471, strictPort: true, hmr: false } });
    await vite.listen();
    process.env.DEMO = "http://localhost:1471/";
  }
  try {
    const { partsOf, take } = await import("./covers-app.mjs");
    const failed = await take(games, (g, part) => partsOf(g).includes(part) && (!parts || parts.some((p) => part.startsWith(p))));
    if (failed.length) console.log(`\nnot taken:\n  ${failed.join("\n  ")}`);
    return !failed.length;
  } finally { await vite?.close(); }
}

async function serve() {
  const TYPES = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".json": "application/json", ".svg": "image/svg+xml", ".webp": "image/webp", ".jpg": "image/jpeg", ".png": "image/png", ".woff2": "font/woff2" };
  const server = createServer((req, res) => {
    const file = normalize(join(ROOT, decodeURIComponent(new URL(req.url, "http://x").pathname)));
    if (!file.startsWith(normalize(ROOT)) || !TYPES[extname(file)] || !existsSync(file)) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { "Content-Type": TYPES[extname(file)], "Cache-Control": "no-store" });
    res.end(readFileSync(file));
  });
  await new Promise((done) => { server.listen(0, "127.0.0.1", done); });
  return { server, page: `http://127.0.0.1:${server.address().port}/docs/brand/covers.html` };
}

async function render(address, editions, games) {
  const { launch } = await import("../../site/scripts/demo.mjs"), { SOFT, shut } = await import("./covers-app.mjs");
  const page = await launch(...SOFT), failed = [], shown = json(SHOWN);
  try {
    await page.size(1600, 900, 1);
    for (const game of games) for (const edition of editions) {
      const file = `docs/brand/covers/${edition}/${game}.jpg`;
      try {
        await page.send("Page.navigate", { url: `${address}?cover=${edition}-${game}` });
        await page.until("window.ready", 120000);
        const ready = await page.js("window.ready");
        if (ready !== true) throw new Error(ready || "never got ready");
        const ids = [...new Set((await page.js("seen()")).map((s) => s.id))].sort();
        // GameBanana's limit asks for care: the best JPEG under 500 KB
        let data; for (let q = 94; q >= 70 && (!data || data.length > 490 * 1024); q -= 3) data = Buffer.from((await page.send("Page.captureScreenshot", { format: "jpeg", quality: q })).data, "base64");
        mkdirSync(join(OUT, edition), { recursive: true });
        writeFileSync(join(ROOT, file), data);
        shown[file] = ids;
        console.log(`${file}  ${Math.round(data.length / 1024)} KB`);
      } catch (e) { failed.push(`${edition}-${game}: ${e.message.split("\n")[0]}`); console.log(failed.at(-1)); }
    }
    await sheet(page, address);
  } finally { await shut(page); }
  writeFileSync(SHOWN, `{\n${Object.keys(shown).filter((f) => existsSync(join(ROOT, f))).sort().map((f) => `  ${JSON.stringify(f)}: ${JSON.stringify(shown[f])}`).join(",\n")}\n}\n`);
  const open = uncredited(json(SHOWN));
  if (failed.length || open.length) console.log(`\nstill to do:\n  ${[...failed, ...open].join("\n  ")}`);
  return !failed.length && !open.length;
}

/** Every edition of the three games that go up first: large, and at the size GameBanana's lists show. */
async function sheet(page, address) {
  const first = ["sp", "gi", "zzz"], rows = [EDITIONS[0], "old", ...EDITIONS.slice(1)].filter((e) => first.some((g) => existsSync(join(OUT, e, `${g}.jpg`))));
  await page.size(1732, 400, 1);
  await page.send("Page.navigate", { url: `${address}?blank` });
  await page.until("location.search === '?blank' && document.body");
  const src = (e, g) => new URL(`covers/${e}/${g}.jpg?${Date.now()}`, address).href;
  const html = `<style>body{margin:24px;background:#1c2126;color:#e6e2dc;font:15px "Segoe UI",sans-serif}section{display:grid;grid-template-columns:46px repeat(3,300px) repeat(3,218px);gap:12px;align-items:center;margin-bottom:14px}b{font-size:34px;font-weight:700}i{display:grid;place-items:center;aspect-ratio:16/9;border:1px dashed #4a545c;color:#8f9aa2;font-style:normal}img{display:block;width:100%}</style>${
    rows.map((e) => `<section><b>${e}</b>${first.map((g) => (existsSync(join(OUT, e, `${g}.jpg`)) ? `<img src="${src(e, g)}">` : "<i>no cover yet</i>")).join("").repeat(2)}</section>`).join("")}`;
  await page.js(`document.body.innerHTML = ${JSON.stringify(html)}; true`);
  if (!await page.until("[...document.images].every((i) => i.complete && i.naturalWidth)", 30000)) throw new Error("a cover is missing on the sheet");
  await page.size(1732, await page.js("document.documentElement.scrollHeight"), 2);
  const { data } = await page.send("Page.captureScreenshot", { format: "jpeg", quality: 88 });
  writeFileSync(join(OUT, "sheet.jpg"), Buffer.from(data, "base64"));
  await page.size(1600, 900, 1);
  console.log("docs/brand/covers/sheet.jpg");
}

/** Makes an edition the cover of every page. */
async function use(edition) {
  const pictures = join(ROOT, "docs/gamebanana/pictures"), from = join(OUT, edition ?? "");
  if (!edition || !existsSync(from)) { console.error(`which edition? ${readdirSync(OUT).filter((f) => /^([a-z]|old)$/.test(f)).join(" ")}`); process.exit(1); }
  const shown = json(SHOWN), of = (g) => `docs/brand/covers/${edition}/${g}.jpg`, missing = [];
  const covers = readdirSync(from).filter((f) => f.endsWith(".jpg")).map((f) => f.slice(0, -4)).filter((g) => {
    const open = edition === "old" ? [] : shown[of(g)] ? uncredited({ [of(g)]: shown[of(g)] }) : [`${of(g)}: nobody noted whose mods are in it`];
    missing.push(...open);
    return !open.length;
  });
  mkdirSync(pictures, { recursive: true });
  const { keep } = await import("./shown.mjs"), lists = {};
  for (const g of covers) {
    const file = `docs/gamebanana/pictures/${g}-1-cover.jpg`, kept = shown[of(g)];
    copyFileSync(join(from, `${g}.jpg`), join(ROOT, file));
    if (kept) lists[file] = kept;
    console.log(`${file} is edition ${edition}`);
  }
  // for credits.mjs, which makes the lists of whose mods are in each page's pictures
  if (Object.keys(lists).length) keep(lists);
  const without = GAMES.filter((g) => !covers.includes(g));
  if (missing.length) { console.log(missing.join("\n")); process.exitCode = 1; }
  console.log("next: node docs/brand/credits.mjs. And run this again after render.mjs, which draws its own covers");
  if (without.length) console.log(`no ${edition} for ${without.join(", ")}: their covers stay as they are`);
}
