// Writes every GameBanana page, finished, to out/: <game>.html (the body, for the editor's source view), <game>.title.txt
// <game>.summary.txt, <game>.feedback.html and <game>.file.txt (the form's last two texts). out/ is emptied first, so what's in there passed every check. The text is in posts.html and lang/<code>.js. Also keeps SHOTS in posts.html and the table in
// lang/README.md up to date.
//
//   node docs/gamebanana/build.mjs             checks everything and writes out/
//   node docs/gamebanana/build.mjs --post      right before pasting: pictures, credits and links have to be up as well
//   node docs/gamebanana/build.mjs --draft     writes to out/draft although something is wrong, to look at
//   node docs/gamebanana/build.mjs --offline   doesn't ask the web whether the links work
//
// Ends with 1 and writes nothing when a text is missing or too long, a link is broken, a tag is used that GameBanana drops,
// or a fact about a game isn't what the code says.
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";
import { PAGES, WORDING, wordingProblems } from "../../scripts/wording.mjs";

const HERE = dirname(fileURLToPath(import.meta.url)), ROOT = join(HERE, "../..");
const has = (flag) => process.argv.includes(flag);
const read = (file) => readFileSync(join(ROOT, file), "utf8").replaceAll("\r\n", "\n");
const POSTS = "docs/gamebanana/posts.html", GUIDE = "docs/gamebanana/lang/README.md";
const problems = [], before = [];

/** What GameBanana keeps, seen on 78 pages (README.md, "What the editor keeps"). */
const KEEPS = { h1: [], h2: [], h3: [], b: [], u: [], i: [], ul: [], ol: [], li: [], code: [], hr: [], br: [], details: [], summary: [], a: ["href"], span: ["class"], img: ["src", "alt", "width"] };
const COLORS = ["RedColor", "GreenColor", "BlueColor", "OrangeColor"];
const ALONE = ["br", "hr", "img"];
/** Bytes. The longest body seen there is 26 KB. The real limit isn't known; 64 KB is the usual size of such a field. */
const LONGEST = 60000;
/** Words outside the folded parts. Aim for 250; Genshin's fixes need a few more. */
const WORDS = 275;

/** Each text for the translators: [how long it may be in letters, what to know]. Chinese, Japanese and Korean get 60 %. */
const ONE = [56, "a point's title: one line"], TWO = [118, "under a title: two lines at most"], ITEM = [60, "feature list: a few words, no period"], GROUP = [32, "a group in the feature list"];
const NOTES = {
  comma: [3, "between names in a list"], gap: [1, "between two sentences: a space, or nothing in Chinese and Japanese"], and: [6, "before the last name in a list, with the spaces it needs"],
  headline: [40, "the owner's line"], what: [80], site: [70],
  moveTitle: [66, "the owner's lines, the biggest point of the page"], lastTitle: [56, "community games: nothing to import there, so only this line"],
  moveMany: TWO, moveFew: TWO, movePak: TWO, lastText: TWO,
  f7Title: ONE, keyTitle: ONE, easyTitle: [56, "three things to press, by the app's own words"], lookTitle: [56, "the owner's line"], cliTitle: ONE, newTitle: ONE,
  f7Text: TWO, f7Silverium: [160, "Silver Palace and NTE. {switcher} (Silverium, Anomaly) is somebody else's program that switches skins while the game runs"],
  keyText: TWO, easyXxmi: TWO, easyNte: TWO, easySp: TWO, easyLoader: TWO, loaderAny: [50, "stands where {loader} is, when I know of no loader page"], lookText: TWO, cliText: [130, "never say a chatbot on a website can do this: only one with a terminal"], newText: TWO,
  listTitle: [40, "opens the feature list"], listMore: [40],
  fixTitle: [40], fixText: [100], fixAll: [60], fixSome: [90], fixNew: [150, "honest: nobody has seen these fixes in the game"], fixTool: [170, "Genshin. {fixer} is a link to SilentNightSound's page"], fixNone: [130],
  startTitle: [30], start1: [90], start2Xxmi: [80], start2Sp: [40], start2Nte: [110], start2Loader: [110], start3: [60, "Install and Play by the app's own words"],
  knowTitle: [40],
  unsigned: [130, "More info and Run anyway: the words on Windows' own message in that language"], antiXxmi: [110], antiLoader: [110], antiSp: [90], antiNte: [110],
  smallTitle: [30], later: [120], laterSp: [100, "Silver Palace"], noUndo: [130], sends: [150, "Settings by the app's own word"],
  helpTitle: [40, "the owner's line"], helpText: [240, "the owner's line. Say they can write in their own language. {issues} is the link below"], issues: [40, "the link's words, as they stand inside helpText"],
};
const note = (key) => NOTES[key] ?? (/^has/.test(key) ? ITEM : /^in[A-Z]/.test(key) ? GROUP : [100]);

// ── The pages, by the script in posts.html ──

const posts = read(POSTS), script = /<script id="posts">([\s\S]*?)<\/script>/.exec(posts)[1];
const pictures = {};
if (existsSync(join(HERE, "pictures"))) for (const file of readdirSync(join(HERE, "pictures")).sort((a, b) => a.localeCompare(b, "en", { numeric: true }))) {
  const m = /^([a-z0-9]+)-(\d+)-([a-z0-9]+)\.jpg$/.exec(file);
  if (m) (pictures[m[1]] ??= [])[m[2] - 1] = m[3];
}
const shots = `const SHOTS = {\n${Object.entries(pictures).map(([game, cards]) => `  ${game}: ${JSON.stringify([...cards].map((c) => c ?? "")).replaceAll(",", ", ")},`).join("\n")}\n};`;
const filled = script.replace(/^const SHOTS = \{\n[\s\S]*?^\};$/m, () => shots);
if (!filled.includes(shots)) throw new Error("posts.html has no SHOTS to fill");

const CODES = [...posts.matchAll(/<script src="lang\/([\w-]+)\.js">/g)].map((m) => m[1]);
const page = runInNewContext(`${CODES.map((c) => read(`docs/gamebanana/lang/${c}.js`)).join("\n")}\n${filled.split("// ── Page ──")[0]}
;({ EN, GAMES, COMMUNITY, SHOTS, MODS, PICTURES, SITE, REPO, ALL_MANAGERS, render, title, summary, feedback, file, HEAD, ONLY, LANGS: globalThis.GM_LANG })`, {});
const { EN, GAMES, COMMUNITY, LANGS, REPO } = page;
const games = [...Object.entries(GAMES).map(([id, g]) => ({ id, ...g })), ...Object.entries(COMMUNITY).map(([id, g]) => ({ id, community: true, ...g }))];

// ── The languages ──

const blanks = (s) => (s.match(/\{\w+\}/g) ?? []).sort().join(" "), max = (key, code) => Math.ceil(note(key)[0] * (/^(zh|ja|ko)/.test(code) ? 0.6 : 1));
for (const code of CODES) {
  const T = LANGS[code], bad = (key, what) => problems.push(`lang/${code}.js, ${key}: ${what}`);
  const open = Object.keys(EN).filter((k) => typeof T[k] !== "string" || (!T[k] && k !== "gap"));
  if (open.length) problems.push(`lang/${code}.js: ${open.length} texts missing (${open.slice(0, 8).join(", ")}${open.length > 8 ? " ..." : ""})`);
  for (const k of Object.keys(T)) if (!(k in EN) && !["code", "name", "games"].includes(k)) bad(k, "no such text");
  for (const g of games) if (T.games?.[g.id]?.length !== 2) bad("games", `needs [name, short name] for ${g.id}`);
  for (const k of Object.keys(EN)) {
    if (!T[k]) continue;
    if (blanks(T[k]) !== blanks(EN[k])) bad(k, `needs ${blanks(EN[k]) || "no {words}"}, has ${blanks(T[k]) || "none"}`);
    if ([...T[k]].length > max(k, code)) bad(k, `${[...T[k]].length} letters, ${max(k, code)} fit`);
    if (T[k] === EN[k] && /[a-z]{3,} [a-z]{3,}/.test(T[k])) bad(k, "still English");
    if (/—|<|&\w+;/.test(T[k])) bad(k, "no dashes, no HTML");
  }
  // buttons go by the names they have in the app
  const app = JSON.parse(read(`src/lib/i18n/${code}.json`));
  for (const [k, ...labels] of [["start3", "Install", "Play"], ["sends", "Settings"]]) {
    // Russian bends the words, so the stem counts
    for (const l of labels) if (T[k] && !T[k].toLowerCase().includes(app[l].toLowerCase().slice(0, code === "ru" ? 5 : 99))) bad(k, `the app calls it "${app[l]}"`);
  }
}
for (const [k, text] of Object.entries(EN)) if ([...text].length > note(k)[0]) problems.push(`posts.html, ${k}: ${text.length} letters, ${note(k)[0]} fit`);
for (const [id, own] of Object.entries(page.ONLY)) for (const [k, text] of Object.entries(own)) {
  if (!(k in EN) && !(k in page.HEAD)) problems.push(`posts.html, ONLY.${id}: no such text as ${k}`);
  else if (k in EN && [...text].length > note(k)[0]) problems.push(`${id}, ${k}: ${text.length} letters, ${note(k)[0]} fit`);
}

// ── What the code says ──

// switching is on by default in every game with an XXMI loader (live.rs on_start)
const checked = [...read("crates/gacha-core/src/games.rs").matchAll(/GameDef \{ id: "(\w+)"[^}]*?xxmi: true/g)].map((m) => m[1]);
const defs = read("crates/gacha-core/src/games.rs"), themes = read("src/lib/theme-info.ts");
const imported = read("docs/managers.md").split("## Imported")[1].split("\n## ")[0].split("\n").filter((l) => /^\| (?!Manager|---)/.test(l)).map((l) => l.split("|").map((c) => c.trim()))
  // a folder isn't a manager, and ARG's own data isn't read
  .filter(([, name]) => !/^(Put in the game's folder|None: |ARG )/.test(name));
const TABLE = { sp: "SP", gi: "GI", zzz: "ZZZ", nte: "NTE", hsr: "HSR", ww: "WW", ef: "EF", hi3: "HI3" };
for (const g of games) {
  const bad = (what) => problems.push(`GAMES.${g.id} in posts.html: ${what}`);
  if (!defs.includes(`id: "${g.id}", name: "${g.name}"`)) bad(`games.rs has another name for it than "${g.name}"`);
  if (g.community) continue;
  if (!!g.live !== checked.includes(g.id)) bad(`live is ${!!g.live}, live.rs says ${checked.includes(g.id)}`);
  if (g.look && !themes.includes(`{ id: "${g.id}", name:`)) bad("theme-info.ts has no theme for it");
  const n = imported.filter((r) => new RegExp(`\\b${TABLE[g.id]}\\b`).test(r[2])).length;
  if (g.from.length + g.more !== n) bad(`${g.from.length + g.more} managers, docs/managers.md has ${n}`);
  const file = `crates/gacha-core/data/fixes/${g.id}.json`;
  const newest = !existsSync(join(ROOT, file)) ? undefined : JSON.parse(read(file)).versions.filter((v) => v.hashes?.some((h) => !h.unconfirmed)).map((v) => v.version.replace(/[A-Z]$/, ""))
    // 3.21 is a fix between 3.2 and 3.3
    .reduce((a, b) => (+b > +a ? b : a));
  if ((g.fixSome ?? g.fix) !== newest) bad(`fixes up to ${g.fixSome ?? g.fix}, the fix data goes to ${newest}`);
}
if (imported.length !== page.ALL_MANAGERS) problems.push(`ALL_MANAGERS in posts.html is ${page.ALL_MANAGERS}, docs/managers.md has ${imported.length}`);
if (!existsSync(join(ROOT, "crates/gachamod-cli"))) before.push("the command line (gachamod-cli) isn't in the project yet, and every page promises it");

// ── The pages ──

/** Every tag, whether GameBanana keeps it and whether it's closed. */
function tags(html, bad) {
  const open = [];
  for (const [whole, end, name, rest] of html.matchAll(/<(\/?)([a-z][a-z0-9]*)([^>]*)>/gi)) {
    if (!(name in KEEPS)) { bad(`GameBanana drops <${name}>`); continue; }
    if (end) { if (open.pop() !== name) bad(`</${name}> closes something else`); continue; }
    for (const [, attr, value] of rest.matchAll(/([\w-]+)="([^"]*)"/g)) {
      if (!KEEPS[name].includes(attr)) bad(`GameBanana drops ${attr} on <${name}>`);
      if (attr === "class" && !COLORS.includes(value)) bad(`no such color: ${value}`);
      if ((attr === "href" || attr === "src") && !/^https:\/\/\S+$/.test(value)) bad(`"${value}" isn't an address`);
    }
    if (!ALONE.includes(name)) open.push(name);
    if (whole.includes("style=")) bad("inline styles don't survive");
  }
  if (open.length) bad(`never closed: ${open.join(", ")}`);
}
const words = (html) => html.replace(/<br>|<\/(li|h\d|summary|b)>/g, "\n").replace(/<[^>]*>/g, "").replaceAll("&quot;", "\"").replaceAll("&lt;", "<").replaceAll("&amp;", "&");
/** Without what's folded, however deep. */
function unfolded(html) {
  let depth = 0;
  return html.split(/(<\/?details>)/).filter((part) => { if (part === "<details>") { depth++; return false; } if (part === "</details>") { depth--; return false; } return !depth; }).join("");
}

const out = [], links = new Map(), uploaded = new Map();
for (const g of games) {
  const bad = (what) => problems.push(`${g.id}: ${what}`);
  const { html, shown } = page.render(g, "copy"), title = page.title(g), summary = page.summary(g), feedback = page.feedback(g), file = page.file(g);
  tags(html, bad);
  const left = /\{\w+\}|undefined|\bNaN\b/.exec(words(html));
  if (left) bad(`"${left[0]}" was never filled in`);
  const english = unfolded(html), count = words(english).split(/\s+/).filter((w) => /[\p{L}\d]/u.test(w)).length, bytes = Buffer.byteLength(html);
  if (count > WORDS) bad(`${count} words outside the folded parts, ${WORDS} at most`);
  if (bytes > LONGEST) bad(`${bytes} bytes, ${LONGEST} at most`);
  if (summary.length > 110) bad(`the summary has ${summary.length} letters, 110 at most`);
  for (const p of wordingProblems(`${title}\n${summary}\n${words(english)}\n${words(feedback)}\n${file}`, [...WORDING, ...PAGES])) bad(p);
  for (const m of html.matchAll(/(?:href|src)="([^"]+)"/g)) links.set(m[1].replaceAll("&amp;", "&"), g.id);
  for (const name of shown) uploaded.set(`${page.PICTURES}${name}.jpg`, g.id);
  if (!shown.length) before.push(`${g.id}: no pictures in pictures/ yet, so the page has none`);
  else if (!page.MODS[g.id]) before.push(`${g.id}: nobody's credited for the mods in the pictures (node docs/brand/credits.mjs)`);
  out.push({ id: g.id, html, title, summary, feedback, file, count, bytes });
}
for (const p of wordingProblems(Object.values(EN).join("\n"), [...WORDING, ...PAGES])) problems.push(`posts.html: ${p}`);

if (!has("--offline")) {
  const agent = { "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36" };
  // the credits' links come from credits.mjs, which got them from GameBanana
  const asked = [...links].filter(([url]) => !/^https:\/\/gamebanana\.com\/mods\//.test(url)), missing = [];
  await Promise.all(Array.from({ length: 4 }, async () => {
    for (let one; (one = asked.shift());) {
      const [url, id] = one, tool = /^https:\/\/gamebanana\.com\/(tool)s\/(\d+)/.exec(url);
      let status = 0;
      try { status = (await fetch(tool ? `https://gamebanana.com/apiv11/Tool/${tool[2]}/ProfilePage` : url, { method: uploaded.has(url) ? "HEAD" : "GET", headers: agent, signal: AbortSignal.timeout(20000) })).status; } catch { /* no answer */ }
      // some sites turn scripts away
      if (status === 200 || status === 403) continue;
      if (uploaded.has(url)) missing.push(url);
      else if (url.startsWith(`${REPO}/blob/`)) before.push(`${url} isn't on GitHub's main yet`);
      else if (url === page.SITE) before.push(`the website doesn't answer (${status || "no answer"}): ${url} stands at the top of every page`);
      else problems.push(`${id}: ${url} doesn't work (${status || "no answer"})`);
    }
  }));
  if (missing.length) before.push(`${missing.length} of ${uploaded.size} pictures aren't on GitHub's main yet: pictures/ has to be in git and pushed`);
}

// ── Writing ──

const save = (file, text) => writeFileSync(join(ROOT, file), text);
if (filled !== script) save(POSTS, posts.replace(script, () => filled));
const rows = Object.entries(EN).map(([k, text]) => `| ${k} | ${JSON.stringify(text).slice(1, -1).replaceAll("\\\"", "\"").replace(/^ | $/g, "\u2423")} | ${note(k)[0]} / ${max(k, "ja")} | ${note(k)[1] ?? ""} |`);
const table = `<!-- texts: written by build.mjs -->\n| Key | English | At most | |\n| --- | --- | --- | --- |\n${rows.join("\n")}\n<!-- /texts -->`;
const guide = read(GUIDE), next = guide.replace(/<!-- texts[\s\S]*<!-- \/texts -->/, () => table);
if (next !== guide) save(GUIDE, next);

const stop = problems.length > 0 || (has("--post") && before.length > 0), dir = `docs/gamebanana/out${stop ? "/draft" : ""}`;
rmSync(join(HERE, "out"), { recursive: true, force: true });
if (!stop || has("--draft")) {
  mkdirSync(join(ROOT, dir), { recursive: true });
  for (const p of out) {
    save(`${dir}/${p.id}.html`, p.html);
    save(`${dir}/${p.id}.title.txt`, p.title);
    save(`${dir}/${p.id}.summary.txt`, p.summary);
    save(`${dir}/${p.id}.feedback.html`, p.feedback);
    save(`${dir}/${p.id}.file.txt`, p.file);
  }
}
console.log(out.map((p) => `${p.id.padEnd(4)} ${String(p.count).padStart(3)} words, ${Math.round(p.bytes / 1024)} KB`).join("\n"));
if (before.length) console.log(`\nBefore posting:\n  ${before.join("\n  ")}`);
if (problems.length) console.log(`\nWrong:\n  ${problems.join("\n  ")}`);
console.log(!stop ? "\nWritten to out/." : has("--draft") ? "\nWritten to out/draft. Don't paste that." : "\nNothing written.");
process.exitCode = stop ? 1 : 0;
