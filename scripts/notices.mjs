// Writes THIRD-PARTY-NOTICES.md: everything in gachamod's download that other people made, with the text of each
// licence. The app shows the same file (Settings, About, Licences: src/screens/settings/Licences.tsx).
//   node scripts/notices.mjs            write it
//   node scripts/notices.mjs --check    change nothing, and fail when the file is out of date (scripts/release.mjs)
// npm packages come from package.json's dependencies and crates from Cargo.lock as cargo resolves them for Windows:
// only what ends up in the programs, so no dev or build dependencies and no proc macros. Data, fonts, icons, and the
// tools gachamod downloads for the player are kept by hand in scripts/notices/list.mjs.
// Both ways stop at a package without a licence text, one whose licence isn't in ALLOWED, a licence file deeper in a
// crate that list.mjs doesn't name, a font without its OFL text, and fix data from a source that isn't listed.
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { DATA, FONTS, ICONS, INSIDE, LIBRARIES, LOADED, OWN_WORDS, TEXTS, TRANSLATOR } from "./notices/list.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const at = (...p) => join(root, ...p);
const OUT = at("THIRD-PARTY-NOTICES.md");
const problems = [];

/** Licences gachamod can ship something under. Of an "A OR B" the one further up this list is used. */
const ALLOWED = ["Apache-2.0", "MIT-0", "0BSD", "Unlicense", "CC0-1.0", "BSL-1.0", "MIT", "ISC", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "bzip2-1.0.6", "Unicode-3.0", "MPL-2.0"];
/** Long ones that read the same everywhere: one copy, from scripts/notices. */
const STANDARD = ["Apache-2.0", "MPL-2.0"];
/** What a licence text says that no other in ALLOWED does, the more particular ones first. */
const SAYS = [
  ["Apache-2.0", /Apache License,?\s+Version 2\.0/i], ["MPL-2.0", /Mozilla Public License/i], ["CC0-1.0", /CC0 1\.0 Universal/i], ["BSL-1.0", /Boost Software License/i],
  ["Unlicense", /released into the public domain/i], ["Unicode-3.0", /UNICODE LICENSE V3/i], ["bzip2-1.0.6", /Julian R Seward/i],
  ["BSD-3-Clause", /Redistribution and use in source and binary forms[\s\S]*(endorse or promote|Neither the name)/i], ["BSD-2-Clause", /Redistribution and use in source and binary forms/i],
  ["Zlib", /This software is provided 'as-is'/i], ["ISC", /Permission to use, copy, modify, and(\/or)? distribute this software/i],
  ["MIT", /Permission is hereby granted, free of charge[\s\S]*shall be\s+included/i], ["MIT-0", /Permission is hereby granted, free of charge/i],
];
const LICENCE_FILE = /^(un)?licen[cs]e|^copying|^copyright|^notice/i;

const read = (path) => readFileSync(path, "utf8").replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").replace(/^\n+|\n+$/g, "");
const kept = (file) => read(at("scripts", "notices", file));
const says = (text) => SAYS.find(([, re]) => re.test(text))?.[0];

/** The licences to ship a package under, from its SPDX line: one side of every OR, both of every AND, only ones that
 *  `can` be used. Null when there is no way. */
function choose(spdx, can) {
  const words = spdx.replaceAll("/", " OR ").match(/[()]|[^\s()]+/g) ?? [];
  const best = (a, b) => (!a || !b ? a ?? b : Math.min(...a.map((x) => ALLOWED.indexOf(x))) <= Math.min(...b.map((x) => ALLOWED.indexOf(x))) ? a : b);
  const one = () => {
    const w = words.shift();
    if (w === "(") { const v = any(); words.shift(); return v; }
    return can(w) ? [w] : null;
  };
  const all = () => { let v = one(); while (words[0] === "AND") { words.shift(); const b = one(); v = v && b && [...new Set([...v, ...b])]; } return v; };
  const any = () => { let v = all(); while (words[0] === "OR") { words.shift(); v = best(v, all()); } return v; };
  const v = any();
  return words.length ? null : v;
}

/** One package's entry: the texts of the licences it ships under, and what else it says about other people's code in it. */
function entry(name, version, spdx, url, dir, own = {}) {
  const full = `${name} ${version}`;
  const files = readdirSync(dir, { withFileTypes: true }).filter((f) => f.isFile() && LICENCE_FILE.test(f.name) && !f.name.endsWith(".spdx")).map((f) => read(join(dir, f.name)));
  if (own.text) files.push(kept(own.text));
  if (own.dir) files.push(...readdirSync(own.dir).filter((f) => LICENCE_FILE.test(f)).map((f) => read(join(own.dir, f))));
  const allowed = (id) => ALLOWED.includes(id);
  const under = spdx && (choose(spdx, (id) => allowed(id) && (STANDARD.includes(id) || files.some((f) => says(f) === id))) ?? choose(spdx, allowed));
  if (!under) { problems.push(`${full} is under ${spdx || "no licence it names"}, which isn't one gachamod can ship (ALLOWED).`); return null; }
  const texts = [];
  for (const id of under) {
    const text = STANDARD.includes(id) ? kept(`${id}.txt`) : files.find((f) => says(f) === id);
    if (text) texts.push([id, text]);
    else problems.push(`${full} has no text of ${id}. Read it in ${url} and add it to TEXTS in scripts/notices/list.mjs.`);
  }
  // a file that is none of the licences the package names is about somebody else's code in it
  for (const f of files) if (!spdx.includes(says(f) ?? "\0")) texts.push([says(f) ?? "Notice", f]);
  return { name: full, url, licence: spdx, texts };
}

function npmPackages() {
  const seen = new Map();
  const add = (name, from) => {
    const near = join(from, "node_modules", name), dir = existsSync(near) ? near : at("node_modules", name);
    if (seen.has(dir)) return;
    const p = JSON.parse(read(join(dir, "package.json")));
    seen.set(dir, entry(p.name, p.version, p.license, `https://www.npmjs.com/package/${p.name}`, dir, TEXTS[p.name]));
    for (const d of Object.keys(p.dependencies ?? {})) add(d, dir);
  };
  for (const d of Object.keys(JSON.parse(read(at("package.json"))).dependencies)) add(d, root);
  return [...seen.values()];
}

/** Licence files in a crate's folders below the first. */
function deeper(dir, rel = "") {
  return readdirSync(join(dir, rel), { withFileTypes: true }).flatMap((f) => {
    const p = rel ? `${rel}/${f.name}` : f.name;
    return f.isDirectory() ? deeper(dir, p) : rel && LICENCE_FILE.test(f.name) && !/\.(rs|c|h|S)$/.test(f.name) ? [p] : [];
  });
}

function crates() {
  const r = spawnSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status !== 0) { console.error(`cargo metadata failed:\n${r.stderr ?? r.error}`); process.exit(1); }
  const meta = JSON.parse(r.stdout);
  const byId = new Map(meta.packages.map((p) => [p.id, p])), nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const ships = new Set(), todo = [...meta.workspace_members];
  while (todo.length) {
    const id = todo.pop();
    if (ships.has(id)) continue;
    ships.add(id);
    for (const d of nodes.get(id).deps) {
      if (d.dep_kinds.some((k) => k.kind === null) && !byId.get(d.pkg).targets.some((t) => t.kind.includes("proc-macro"))) todo.push(d.pkg);
    }
  }
  const list = [...ships].map((id) => byId.get(id)).filter((p) => p.source);
  const dirOf = (name) => dirname(list.find((p) => p.name === name).manifest_path);
  return list.flatMap((p) => {
    const dir = dirname(p.manifest_path), own = TEXTS[p.name], known = INSIDE[p.name] ?? {};
    const inside = deeper(dir).flatMap((f) => {
      if (known[f] === undefined) problems.push(`${p.name} ${p.version} has ${f}. Say in INSIDE (scripts/notices/list.mjs) what it is for.`);
      return known[f] ? [{ ...known[f], texts: [[known[f].licence, read(join(dir, f))]] }] : [];
    });
    return [entry(p.name, p.version, p.license, `https://crates.io/crates/${p.name}/${p.version}`, dir, own?.crate ? { dir: dirOf(own.crate) } : own), ...inside];
  });
}

const byHand = (list) => list.map((x) => ({ ...x, texts: x.text ? [[x.licence.includes(" OR ") ? "Apache-2.0" : x.licence, kept(x.text)]] : [] }));

function fonts() {
  const dir = at("src", "styles", "fonts"), files = readdirSync(dir);
  for (const f of files.filter((f) => f.endsWith(".woff2"))) {
    if (!Object.values(FONTS).some(([, start]) => f.startsWith(`${start}-`))) problems.push(`${f} isn't one of FONTS in scripts/notices/list.mjs.`);
  }
  return Object.entries(FONTS).map(([file, [name]]) => {
    return { name, url: `https://fonts.google.com/specimen/${name.replaceAll(" ", "+")}`, licence: "OFL-1.1", texts: [["OFL-1.1", read(join(dir, `OFL-${file}.txt`))]] };
  });
}

function data() {
  const dir = at("crates", "gacha-core", "data", "fixes"), listed = new Set([...DATA.flatMap((d) => d.source), ...OWN_WORDS]);
  for (const f of readdirSync(dir)) {
    for (const b of JSON.parse(read(join(dir, f))).versions) {
      if (!listed.has(b.source)) { listed.add(b.source); problems.push(`${f} has data from ${b.source}, which isn't in scripts/notices/list.mjs.`); }
    }
  }
  return byHand(DATA);
}

// ── the file ──

/** A section: what has no text here first, then the others under the text they share, the longest lists first. */
function section(title, about, entries) {
  const groups = new Map();
  for (const e of entries.filter(Boolean)) {
    for (const [id, text] of e.texts.length ? e.texts : [["", ""]]) {
      const key = text.replace(/\s+/g, " ").toLowerCase();
      if (!groups.has(key)) groups.set(key, { id, text, of: new Map() });
      groups.get(key).of.set(e.name, `- [${e.name}](${e.url}): ${e.licence}${e.note ? `. ${e.note}` : ""}`);
    }
  }
  const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
  const blocks = [...groups.values()].map((g) => ({ ...g, of: [...g.of].sort((a, b) => order(a[0], b[0])).map(([, line]) => line) }))
    .sort((a, b) => !b.text - !a.text || b.of.length - a.of.length || order(a.id, b.id) || order(a.of[0], b.of[0]));
  return [`## ${title}`, about, ...blocks.flatMap((g) => (g.text ? [`### ${g.id}`, g.of.join("\n"), `~~~~text\n${g.text}\n~~~~`] : [g.of.join("\n")]))].join("\n\n");
}

const file = `${[
  "# Third-party notices",
  "gachamod uses the work of other people. This file names every part of the download that somebody else made, with the licence it is under and the text of that licence. gachamod's own licence is in [LICENSE](LICENSE). Written by `node scripts/notices.mjs`: change `scripts/notices/list.mjs`, not this file.",
  section("Fix data", "Hashes and fix rules that gachamod's own data in `crates/gacha-core/data` takes from other fixers and lists.", data()),
  section("Fonts", "In `src/styles/fonts`.", fonts()),
  section("Icons", "Copied into `src/ui/icons.ts`, the pictures of controllers into `src/ui/pad`.", byHand(ICONS)),
  section("Translator", "Translates mod pages on the PC. In `src/lib/bergamot`, with what is compiled into it.", byHand(TRANSLATOR)),
  section("Libraries", "The npm packages and Rust crates in gachamod and gachamod setup. The source of each is at the address.", [...npmPackages(), ...crates(), ...byHand(LIBRARIES)]),
  section("Downloaded when used", "Not part of gachamod's download. gachamod gets these from their makers' pages when they are turned on or a mod needs them.", byHand(LOADED)),
].join("\n\n")}\n`;

if (problems.length) {
  console.error(`The licence notices aren't complete:\n${problems.map((p) => `  ${p}`).join("\n")}`);
  process.exit(1);
}
const old = existsSync(OUT) ? readFileSync(OUT, "utf8").replaceAll("\r\n", "\n") : "";
if (old === file) console.log("THIRD-PARTY-NOTICES.md is up to date.");
else if (process.argv.includes("--check")) {
  console.error("THIRD-PARTY-NOTICES.md is out of date. Run node scripts/notices.mjs and commit it.");
  process.exit(1);
} else {
  writeFileSync(OUT, file);
  console.log(`Wrote THIRD-PARTY-NOTICES.md (${Math.round(file.length / 1024)} KB).`);
}
