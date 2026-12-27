// Checks the mods the first start offers (src/screens/first/picks.ts) for real, before a release: takes the file gachamod takes of each,
// loads it from GameBanana and lets the core install it into a made-up game (crates/gacha-core/examples/first-mods.rs). Each has to go in
// as one mod, without a question, without a second mod, with every file it draws with and made for the game as it is now.
//
//   node scripts/first-mods.mjs                  all of them, about 450 MB
//   node scripts/first-mods.mjs zzz,gi           only these games
//   node scripts/first-mods.mjs zzz 565408 ...   these mods instead, to choose a new one: well liked, a popular character, fully dressed,
//                                                small, picked by eye from `node docs/brand/mods.mjs sheet zzz` or docs/brand/mods.json
//   --pages                                      only says which file it would take, loads nothing
//
// The files stay in <temp>/gachamod-first-mods, so a second run loads nothing again. Delete that folder afterwards.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer } from "vite";

const root = join(import.meta.dirname, ".."), home = join(tmpdir(), "gachamod-first-mods");
const args = process.argv.slice(2).filter((a) => !a.startsWith("--")), pagesOnly = process.argv.includes("--pages");
const mb = (n) => `${(n / 1e6).toFixed(1)} MB`;

const vite = await createServer({ root, server: { middlewareMode: true, hmr: false, watch: null }, appType: "custom", logLevel: "error" });
const { PICKS } = await vite.ssrLoadModule("/src/screens/first/picks.ts");
const { bestFile, buildRequest, filesToPick, installOrder, modPage } = await vite.ssrLoadModule("/src/lib/gamebanana.ts");

const games = args[0]?.split(",") ?? Object.keys(PICKS), ids = args.slice(1).map(Number);
const list = [], wrong = [];
for (const game of games) {
  for (const id of ids.length ? ids : PICKS[game]) {
    const mod = await modPage(id).catch(() => null);
    await new Promise((f) => setTimeout(f, 400));
    const file = mod && bestFile(mod);
    if (!file || mod.ratings?.length) { wrong.push(`${game} ${id}: ${!mod ? "GameBanana doesn't have it" : file ? "has a content rating" : "no file to install"}`); continue; }
    const { meta } = buildRequest(game, mod, file, undefined, installOrder(mod));
    const needs = meta.needs.filter((n) => n.required).map((n) => n.name);
    list.push({ game, mod: id, meta, pic: mod.images[0]?.s530, name: mod.name, liked: mod.likes, needs, of: filesToPick(mod), url: file.downloadUrl, fileName: file.name, says: file.description, size: file.size, md5: file.md5, file: join(home, `${file.id}-${file.name}`) });
    console.log(`${game.padEnd(4)}${id}  ${mod.name}\n      ${file.name}, ${mb(file.size)}, 1 of ${filesToPick(mod)}${file.description ? `: ${file.description}` : ""}${needs.length ? `\n      needs ${needs.join(", ")}` : ""}`);
  }
}
await vite.close();
for (const w of wrong) console.log(w);
console.log(`${list.length} files, ${mb(list.reduce((n, f) => n + f.size, 0))}`);
if (pagesOnly) process.exit(wrong.length ? 1 : 0);

// two at a time: GameBanana is a small site
mkdirSync(home, { recursive: true });
const md5 = (b) => createHash("md5").update(b).digest("hex");
const queue = list.filter((f) => !existsSync(f.file) || (f.md5 && md5(readFileSync(f.file)) !== f.md5));
await Promise.all([0, 1].map(async () => {
  for (let f; (f = queue.shift());) {
    const r = await fetch(f.url), b = Buffer.from(await r.arrayBuffer());
    if (!r.ok || (f.md5 && md5(b) !== f.md5)) { console.log(`${f.mod}: the download failed (${r.status})`); continue; }
    writeFileSync(f.file, b);
  }
}));

// the mod loaders "Set up" gives these games, a few hundred KB each: mods use parts of them
const CODES = { gi: "GIMI", hsr: "SRMI", zzz: "ZZMI", ww: "WWMI", hi3: "HIMI", ef: "EFMI" };
const setup = readFileSync(join(root, "crates/gacha-core/src/xxmi_setup.rs"), "utf8");
for (const game of new Set(list.map((f) => f.game).filter((g) => CODES[g]))) {
  const zip = join(home, `${CODES[game]}.zip`);
  if (!existsSync(zip)) {
    const repo = setup.match(new RegExp(`"${CODES[game]}" => "([^"]+)"`))[1];
    const { assets } = await (await fetch(`https://api.github.com/repos/${repo}/releases/latest`)).json();
    writeFileSync(zip, Buffer.from(await (await fetch(assets.find((a) => a.name.endsWith(".zip")).browser_download_url)).arrayBuffer()));
  }
  for (const f of list) if (f.game === game) f.loader = zip;
}

writeFileSync(join(home, "list.json"), JSON.stringify(list));
const run = spawnSync("cargo", ["run", "-q", "-p", "gacha-core", "--example", "first-mods", "--", home, join(home, "list.json")], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 });
if (run.status) console.log(run.stderr);
writeFileSync(join(home, "said.jsonl"), run.stdout);
let bad = 0;
for (const line of run.stdout.trim().split("\n")) {
  const { game, mod, said } = JSON.parse(line), f = list.find((x) => x.mod === mod && x.game === game);
  const why = said.error ? [said.error] : [
    ...(said.holds !== "Mod" ? [`the file is no mod on its own (${said.holds})`] : []),
    ...(said.asks ? [`asks which part: ${said.asks.join(", ")}`] : []), ...(said.elsewhere ? [said.elsewhere] : []),
    ...(said.installed.length > 1 ? [`goes in as ${said.installed.length} mods`] : []), ...(said.installed.length || said.asks || said.elsewhere ? [] : ["nothing went in"]),
    ...f.needs.map((n) => `needs ${n}`),
    ...said.problems.filter((p) => p.severity !== "info").map((p) => `${p.severity}: ${p.detail}`),
    ...said.health.filter((h) => h.status !== "fixed").flatMap((h) => [`${h.status} since ${h.since}: ${h.reasons.join(". ")}`]),
  ];
  bad += why.length ? 1 : 0;
  console.log(`${why.length ? "✗" : "✓"} ${game.padEnd(4)}${mod}  ${f.name} (${mb(f.size)})${[...why, ...(said.notes ?? []).map((n) => `the message adds: ${n}`)].map((w) => `\n      ${w}`).join("")}`);
}
process.exit(bad || wrong.length || run.status ? 1 : 0);
