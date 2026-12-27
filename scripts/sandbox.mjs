// Sandbox copies of gachamod for testing (gacha-core sandbox.rs, docs/testing.md "Sandbox"). Each sandbox is a folder
// under %TEMP%\gachamod-sandboxes with fake game installs, XXMI and Mods folders; gachamod started with
// GACHAMOD_SANDBOX=<folder> keeps its data there and never sees the real ones.
//
//   node scripts/sandbox.mjs fresh [game ...]          a brand-new player (every game, or the ones named), with XXMI
//   node scripts/sandbox.mjs fresh --has nothing       ... whose PC has no games, launchers or XXMI
//   node scripts/sandbox.mjs fresh --has games [game]  ... whose PC has the games and their launchers, but no XXMI
//   node scripts/sandbox.mjs from <manager> [game]     moving from another manager: its fake library
//   node scripts/sandbox.mjs copy <folder> [game]      a copy of a real Mods folder (only read), as the game's Mods
//   node scripts/sandbox.mjs open <name>               start gachamod again in a sandbox made before
//   node scripts/sandbox.mjs list                      the sandboxes, newest first, and the fake managers
//   node scripts/sandbox.mjs clean [name]              delete every sandbox, or one
//
// Options: --no-start (only make the folder), --exe <gachamod.exe>. Without --exe it starts the newest of
// target/release and target/debug gachamod.exe, else the installed one, and only an exe that knows sandboxes (one
// built from this branch or later). A debug exe loads its window from http://localhost:1420, so start
// `npx vite --port 1420 --strictPort` first (or build a release exe). Prints the folder; the copy runs on its own.
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const base = path.join(os.tmpdir(), "gachamod-sandboxes");
const argv = process.argv.slice(2);
const flag = (name) => { const i = argv.indexOf(name); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v ?? ""; };
const noStart = argv.includes("--no-start") ? (argv.splice(argv.indexOf("--no-start"), 1), true) : false;
const exeArg = flag("--exe");
const has = flag("--has") ?? "xxmi";
if (!["nothing", "games", "xxmi"].includes(has)) fail("--has is nothing, games or xxmi");
const [cmd, ...rest] = argv;
const IMPORTERS = { GIMI: "gi", SRMI: "hsr", ZZMI: "zzz", WWMI: "ww", HIMI: "hi3", EFMI: "ef" };

function fail(msg) { console.error(msg); process.exit(1); }

/** Run the `sandbox` example of gacha-core; its last stdout line is JSON. */
function core(...args) {
  const r = spawnSync("cargo", ["run", "-q", "-p", "gacha-core", "--example", "sandbox", "--", ...args], { cwd: repo, encoding: "utf8", shell: false });
  if (r.error) fail(`cargo didn't run: ${r.error.message}`);
  if (r.status !== 0) fail((r.stderr || "the sandbox example failed").trim());
  const last = r.stdout.trim().split(/\r?\n/).pop();
  return JSON.parse(last);
}

function sandboxes() {
  if (!fs.existsSync(base)) return [];
  return fs.readdirSync(base).map((name) => {
    const root = path.join(base, name);
    try { return { ...JSON.parse(fs.readFileSync(path.join(root, "sandbox.json"), "utf8")), root, name }; } catch { return null; }
  }).filter(Boolean).sort((a, b) => b.made - a.made);
}

/** The exe to start: one that knows GACHAMOD_SANDBOX, so it can never run as the real gachamod by mistake. */
function findExe() {
  const cands = exeArg ? [path.resolve(exeArg)] : [
    ...["release", "debug"].map((p) => path.join(repo, "target", p, "gachamod.exe")).filter((p) => fs.existsSync(p))
      .sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs),
    path.join(process.env.LOCALAPPDATA ?? "", "gachamod", "gachamod.exe"),
  ];
  for (const exe of cands) {
    if (!fs.existsSync(exe)) continue;
    if (!fs.readFileSync(exe).includes(Buffer.from("GACHAMOD_SANDBOX"))) { console.warn(`skipped ${exe}: it was built before sandboxes and would open the real gachamod`); continue; }
    return exe;
  }
  return null;
}

async function devServerUp() {
  try { await fetch("http://localhost:1420", { signal: AbortSignal.timeout(1500) }); return true; } catch { return false; }
}

async function start(root) {
  if (noStart) return;
  const exe = findExe();
  if (!exe) fail("No gachamod.exe that knows sandboxes. Build one (cargo build -p gachamod, or npm run app once) or pass --exe.");
  if (exe.includes(`${path.sep}debug${path.sep}`) && !(await devServerUp())) {
    console.warn("This is a debug exe: its window loads from http://localhost:1420, which isn't up. Run npx vite --port 1420 --strictPort, then: node scripts/sandbox.mjs open " + path.basename(root));
  }
  const env = { ...process.env, GACHAMOD_SANDBOX: root };
  delete env.GACHAMOD_DATA;
  const args = [`--sandbox=${root}`];
  await new Promise((res) => {
    const child = spawn(exe, args, { env, cwd: root, detached: true, stdio: "ignore" });
    child.on("spawn", () => { child.unref(); console.log(`started ${exe}`); res(); });
    // always as administrator: only Windows' shell may start it (it asks first); the folder goes on the command line
    child.on("error", (e) => {
      if (e.code !== "EACCES" && e.errno !== -4092) fail(`couldn't start ${exe}: ${e.message}`);
      spawn("cmd", ["/c", "start", "", exe, ...args], { env, cwd: root, detached: true, stdio: "ignore", windowsVerbatimArguments: false }).unref();
      console.log(`started ${exe} through Windows (administrator)`);
      res();
    });
  });
}

function show(m) {
  const what = m.kind === "from" ? `moving from ${m.manager}` : m.kind === "copy" ? `copy of ${m.from}` : m.has === "games" ? "fresh, no XXMI" : "fresh";
  console.log(`${m.root}\n  ${what}, games ${m.games.join(", ") || "none"}, ${m.mods} mods`);
}

switch (cmd) {
  case "fresh": { const m = core("fresh", base, rest.join(","), has); show(m); await start(m.root); break; }
  case "from": {
    if (!rest[0]) fail(`from needs a manager: ${core("managers").map((m) => m.key).join(", ") || "(none built yet)"}`);
    const m = core("from", base, rest[0], ...(rest[1] ? [rest[1]] : []));
    show(m); await start(m.root); break;
  }
  case "copy": {
    const folder = rest[0] && path.resolve(rest[0]);
    if (!folder || !fs.existsSync(folder)) fail("copy needs a folder that exists");
    const game = rest[1] ?? Object.entries(IMPORTERS).find(([code]) => folder.toUpperCase().split(path.sep).includes(code))?.[1];
    if (!game) fail("Which game is this folder for? node scripts/sandbox.mjs copy <folder> <game>");
    const m = core("copy", base, game, folder);
    show(m); await start(m.root); break;
  }
  case "open": {
    const m = sandboxes().find((s) => s.name === rest[0] || s.root === rest[0]) ?? (rest[0] ? null : sandboxes()[0]);
    if (!m) fail("No such sandbox. node scripts/sandbox.mjs list");
    show(m); await start(m.root); break;
  }
  case "list": {
    const all = sandboxes();
    console.log(all.length ? `${all.length} sandbox(es) in ${base}:` : `No sandboxes in ${base}`);
    for (const m of all) { console.log(`${new Date(m.made).toLocaleString()}  ${m.name}`); console.log(`  ${m.kind === "from" ? `moving from ${m.manager}` : m.kind}, ${m.games.join(", ")}, ${m.mods} mods`); }
    const ms = core("managers");
    console.log(`\nFake managers: ${ms.length ? ms.map((x) => `${x.key} (${x.games.join(",")})`).join(", ") : "none built yet"}`);
    break;
  }
  case "clean": {
    const all = sandboxes().filter((s) => !rest[0] || s.name === rest[0]);
    if (rest[0] && !all.length) fail("No such sandbox. node scripts/sandbox.mjs list");
    for (const s of all) {
      // only folders this script's sandboxes look like: under the base, with their note
      if (path.dirname(s.root) !== base || !fs.existsSync(path.join(s.root, "sandbox.json"))) continue;
      try { fs.rmSync(s.root, { recursive: true, force: true }); console.log(`deleted ${s.name}`); } catch (e) { console.warn(`couldn't delete ${s.name} (a copy still running?): ${e.message}`); }
    }
    break;
  }
  default:
    console.log(fs.readFileSync(fileURLToPath(import.meta.url), "utf8").split("\n").filter((l) => l.startsWith("//")).map((l) => l.slice(3)).join("\n"));
}
