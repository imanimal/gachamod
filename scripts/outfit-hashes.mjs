// Builds crates/gacha-core/data/characters/outfit-hashes.json: the ini hashes that only one look of a character uses,
// which outfits.rs reads to tell which official outfit a mod is for. Sources: the "models" in outfits.json (an asset
// folder or a fixer label per look), the model importer asset repos' PlayerCharacterData/<Folder>/hash.json, the Wuwa
// Mod Fixer config and the old and new hashes in data/fixes. A hash is kept only when every source that lists it
// points at the same look, so a face or hair texture two looks share never decides anything. See docs/research.md,
// section 5.
//   node scripts/outfit-hashes.mjs                  fetch what's missing, then rewrite outfit-hashes.json
//   node scripts/outfit-hashes.mjs --out <file>     write somewhere else, to compare
//   node scripts/outfit-hashes.mjs --cache <dir>    keep downloads there (default target/outfit-hashes)
// Downloads are reused on the next run. Delete the cache folder to fetch everything again after the repos change.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const DATA = path.join(ROOT, "crates", "gacha-core", "data");
const arg = (name, fallback) => {
  const i = process.argv.indexOf(name);
  return i > 0 && process.argv[i + 1] ? path.resolve(process.argv[i + 1]) : fallback;
};
const CACHE = arg("--cache", path.join(ROOT, "target", "outfit-hashes"));
const OUT = arg("--out", path.join(DATA, "characters", "outfit-hashes.json"));

const REPOS = {
  gi: "SilentNightSound/GI-Model-Importer-Assets",
  hsr: "leotorrez/SR-Model-Importer-Assets",
  zzz: "Satan1c/ZZ-Model-Importer-Assets",
};
// folders whose copy on main is wrong or gone: Xingqiu's hash.json is XingqiuBamboo's, JeanCN's is Jean's, and
// JeanSea was deleted. An older commit has the right ones.
const OLD = "c573deb4aba5ee49ec6f28b336587a97cb2d6029";
const PINNED = { gi: { JeanSea: OLD, JeanCN: OLD, Xingqiu: OLD } };
const FIXER = "https://raw.githubusercontent.com/Moonholder/Wuwa_Mod_Fixer/main/config.json";
const HEX = /^[0-9a-f]{8}$/;

function norm(h) {
  let s = String(h ?? "").trim().toLowerCase();
  if (s.startsWith("0x")) s = s.slice(2);
  return HEX.test(s) ? s : null;
}

async function get(url) {
  const r = await fetch(url, { headers: { "User-Agent": "gachamod-outfit-hashes" } });
  if (!r.ok) throw new Error(`${r.status} for ${url}`);
  return r.text();
}

async function cached(file, url) {
  if (fs.existsSync(file)) return fs.readFileSync(file, "utf8");
  const text = await get(url);
  JSON.parse(text);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
  return text;
}

async function folders(repo) {
  const list = JSON.parse(await get(`https://api.github.com/repos/${repo}/contents/PlayerCharacterData`));
  return list.filter((e) => e.type === "dir").map((e) => e.name);
}

/** Runs the jobs, `n` at a time. */
async function pool(jobs, n) {
  const out = [];
  let next = 0;
  await Promise.all(Array.from({ length: n }, async () => {
    while (next < jobs.length) {
      const i = next++;
      out[i] = await jobs[i]();
    }
  }));
  return out;
}

/** label (an asset folder or a fixer label) -> its hashes, from every source */
async function labelHashes(game) {
  const out = new Map();
  const add = (label, h) => {
    const n = norm(h);
    if (!n) return;
    if (!out.has(label)) out.set(label, new Set());
    out.get(label).add(n);
  };
  if (game === "ww") {
    const cfg = JSON.parse(await cached(path.join(CACHE, "ww", "config.json"), FIXER));
    for (const [name, c] of Object.entries(cfg.characters ?? {})) {
      for (const m of c.main_hashes ?? []) for (const h of [...(m.old ?? []), m.new]) add(name, h);
      for (const [now, tex] of Object.entries(c.textures ?? {})) {
        add(name, now);
        for (const h of tex.replace ?? []) add(name, h);
        for (const list of Object.values(tex.derive ?? {})) for (const h of list) add(name, h);
      }
    }
  } else if (REPOS[game]) {
    const repo = REPOS[game];
    const pins = PINNED[game] ?? {};
    const names = [...new Set([...(await folders(repo)), ...Object.keys(pins)])];
    const files = await pool(names.map((name) => async () => {
      const url = `https://raw.githubusercontent.com/${repo}/${pins[name] ?? "main"}/PlayerCharacterData/${name}/hash.json`;
      try {
        return [name, JSON.parse(await cached(path.join(CACHE, game, `${name}.json`), url))];
      } catch (e) {
        console.warn(`${game} ${name}: ${e.message}`);
        return null;
      }
    }), 12);
    for (const f of files) {
      if (!f || !Array.isArray(f[1])) continue;
      const [name, comps] = f;
      for (const comp of comps) {
        for (const k of ["draw_vb", "position_vb", "blend_vb", "texcoord_vb", "ib"]) add(name, comp?.[k]);
        for (const obj of comp?.texture_hashes ?? []) for (const t of obj) if (t.length >= 3) add(name, t[2]);
      }
    }
  }
  const fixes = path.join(DATA, "fixes", `${game}.json`);
  if (fs.existsSync(fixes)) {
    for (const v of JSON.parse(fs.readFileSync(fixes, "utf8")).versions ?? []) {
      for (const p of v.hashes ?? []) {
        if (!p.character) continue;
        add(p.character, p.old);
        add(p.character, p.new);
      }
    }
  }
  return out;
}

const outfits = JSON.parse(fs.readFileSync(path.join(DATA, "characters", "outfits.json"), "utf8"));
const result = {};
const report = [];
for (const [game, chars] of Object.entries(outfits.games)) {
  const labels = await labelHashes(game);
  const ownerOf = new Map(); // label -> "character\u0000look"
  for (const c of chars) {
    for (const m of c.models ?? []) ownerOf.set(m, `${c.character}\u0000default`);
    for (const o of c.outfits) for (const m of o.models ?? []) ownerOf.set(m, `${c.character}\u0000${o.id}`);
  }
  const missing = [...ownerOf.keys()].filter((m) => !labels.has(m));
  const owners = new Map(); // hash -> every look that lists it
  for (const [label, hashes] of labels) {
    const who = ownerOf.get(label) ?? `\u0000${label}`;
    for (const h of hashes) {
      if (!owners.has(h)) owners.set(h, new Set());
      owners.get(h).add(who);
    }
  }
  const gameOut = {};
  for (const c of chars) {
    const looks = {};
    for (const look of ["default", ...c.outfits.map((o) => o.id)]) {
      const me = `${c.character}\u0000${look}`;
      const keep = [...owners].filter(([, w]) => w.size === 1 && w.has(me)).map(([h]) => h).sort();
      if (keep.length) looks[look] = keep;
    }
    // a character whose outfits have no hashes needs no hashes for the usual look either
    if (Object.keys(looks).some((k) => k !== "default")) {
      gameOut[c.character] = looks;
      report.push(`${game} ${c.character}: ${Object.entries(looks).map(([k, v]) => `${k} ${v.length}`).join(", ")}`);
    }
  }
  result[game] = gameOut;
  if (missing.length) report.push(`${game} models with no hashes: ${missing.join(", ")}`);
}

const about = "Hashes that only one look of a character uses, by game, character and outfit id (\"default\" is the character's usual look). Built from outfits.json \"models\": the model importer asset repos' PlayerCharacterData hash.json files (GI-Model-Importer-Assets, SR-Model-Importer-Assets, ZZ-Model-Importer-Assets), the Wuwa Mod Fixer config and the old and new hashes in data/fixes. A hash two looks share is left out. See docs/research.md, section 5.";
// one character per line keeps diffs readable
const lines = ["{", `"about":${JSON.stringify(about)},`, `"built":${JSON.stringify(new Date().toISOString().slice(0, 10))},`];
const games = Object.entries(result);
games.forEach(([game, chars], gi) => {
  lines.push(`"${game}":{`);
  const items = Object.entries(chars);
  items.forEach(([ch, looks], ci) => lines.push(`  ${JSON.stringify(ch)}:${JSON.stringify(looks)}${ci + 1 < items.length ? "," : ""}`));
  lines.push(`}${gi + 1 < games.length ? "," : ""}`);
});
lines.push("}");
const text = `${lines.join("\n")}\n`;
JSON.parse(text);
const tmp = `${OUT}.tmp`;
fs.writeFileSync(tmp, text);
fs.renameSync(tmp, OUT);
console.log(report.join("\n"));
console.log(`wrote ${path.relative(ROOT, OUT)} (${text.length} bytes)`);
