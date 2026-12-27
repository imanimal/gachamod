// Makes the files that bring players what changed in the games without an update of gachamod: curated/fixes.json, rules.json and
// characters.json, from the difference between this tree's data and the last released version's. docs/game-updates.md, "Without a
// release", has the steps around it.
//
//   node scripts/patches.mjs                          what changed since the last release
//   node scripts/patches.mjs --since v1.0.0-alpha.4   since another one: players on an older version than that get only a part
//   node scripts/patches.mjs --dry-run                only say what players would get
//
// The work is done by the app's own code (crates/gacha-core/src/fixes/make.rs): it reads each file with the reader players have, puts it
// into the released data and compares what comes out with this tree's data. known-bad.json and games.json are written by hand, and
// checked here as well. Nothing goes online: publishing is a commit on main, after the owner's yes.
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = join(import.meta.dirname, "..");
const DATA = "crates/gacha-core/data";
const FILES = ["fixes.json", "rules.json", "characters.json"];
const args = process.argv.slice(2);
let dry = false;
let since = null;
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--dry-run") dry = true;
  else if (args[i] === "--since" && args[i + 1]) since = args[++i];
  else { console.error(`Unknown argument "${args[i]}". Usage: node scripts/patches.mjs [--since <tag>] [--dry-run]`); process.exit(1); }
}

const git = (...a) => execFileSync("git", a, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] });
const works = (...a) => { try { return git(...a); } catch { return null; } };

if (!since) {
  // a release makes its tag on GitHub, so this copy may not have it yet
  works("fetch", "--tags", "--quiet", "origin");
  since = works("tag", "--list", "v[0-9]*", "--sort=-creatordate")?.split(/\r?\n/)[0];
}
if (!since || !works("rev-parse", "--verify", `${since}^{commit}`)) {
  console.error(since ? `There is no version ${since} here.` : "No release tag here: git fetch --tags, or --since <tag or commit>.");
  process.exit(1);
}

const work = mkdtempSync(join(tmpdir(), "gachamod-patches-"));
const cargo = (...a) => spawnSync("cargo", ["test", "-q", "-p", "gacha-core", "--lib", "--", ...a], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28, env: { ...process.env, PATCHES_SINCE: join(work, "data"), PATCHES_CURATED: join(work, "curated"), PATCHES_DATE: `${new Date().toISOString().slice(0, 16)}Z` } });
try {
  for (const file of git("ls-tree", "-r", "--name-only", since, DATA).split(/\r?\n/).filter((f) => f.endsWith(".json"))) {
    const to = join(work, "data", file.slice(DATA.length + 1));
    mkdirSync(join(to, ".."), { recursive: true });
    writeFileSync(to, git("show", `${since}:${file}`));
  }
  cpSync(join(root, "curated"), join(work, "curated"), { recursive: true });
  console.log(`What players on ${since} get without an update:`);
  const made = cargo("--ignored", "--exact", "--nocapture", "fixes::make::the_files_for_players");
  const said = /\nrunning 1 test\r?\n([\s\S]*?)\r?\n(?:thread |test |\.|failures:)/.exec(`\n${made.stdout}`)?.[1];
  if (made.status !== 0 || !said) { console.error(said || `${made.stdout}\n${made.stderr}`); process.exit(1); }
  console.log(said.trimEnd());
  // 1.0.0-alpha.4 and older
  const old = works("cat-file", "-e", `${since}:crates/gacha-core/src/patches.rs`) === null;
  if (old) console.log(`\n${since} reads only fixes.json: which hashes changed, and which swaps are wrong or off. It gets nothing else of this without an update, so the other files stay as they are.`);
  if (dry) { console.log("\nA dry run: curated/ is as it was."); process.exit(0); }
  for (const f of old ? ["fixes.json"] : FILES) cpSync(join(work, "curated", f), join(root, "curated", f));

  // the files as they lie in curated/ now, built in and read the way the app does
  const check = cargo("fixes::", "patches::", "remote_");
  if (check.status !== 0) { console.error(`\nThe files are in curated/, and the app's tests don't pass with them. Don't publish them:\n${check.stdout}\n${check.stderr}`); process.exit(1); }
  console.log("\nThe app's tests pass with them. Players get the files once they are on main: show the owner this text and git diff curated, then docs/game-updates.md, Without a release.");
} finally {
  rmSync(work, { recursive: true, force: true });
}
