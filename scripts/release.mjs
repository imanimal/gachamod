// Publish a release that installed copies update to, or point them all at one already out.
//
//   npm run release                    release the version in src-tauri/tauri.conf.json
//   npm run release -- 0.1.1           set the version to 0.1.1 everywhere, commit it, then release
//   npm run release -- 0.1.1 --notes "Fixed the profile list"
//   npm run release -- 1.0.1 --kind fix [--force]
//   npm run release -- --promote v1.0.0-alpha [--force] [--kind revert] [--dry-run]
//
// It builds the signed installer and gachamod setup (scripts/build-installer.mjs), writes latest.json, pushes the
// current branch and makes the GitHub release v<version> with them, marked Latest. Installed copies read latest.json
// from the release GitHub marks Latest and run that version: any other version, higher or lower, is an update. They
// only install an installer signed with the key in %USERPROFILE%\.tauri\gachamod.key, so keep a copy of that key
// somewhere safe: without it no update can reach installed copies.
//
// --kind next | fix | revert   what the release is to players (default next). Only the wording changes: a revert
//                              reads "gachamod is going back to 1.0.0-alpha", never as an upgrade.
// --force                      copies install it without asking, even with updates set to only tell, and say so
//                              in one toast afterwards. Copies with updates turned off still never look.
// --promote <tag>              build nothing: rewrite the gachamod part of that release's latest.json (kind revert
//                              unless --kind says otherwise) and mark it Latest, so every copy moves to it.
// --dry-run                    with --promote: download and show the new latest.json, change nothing on GitHub.
//
// Needs the GitHub CLI (gh) signed in, and for a new release a clean working tree. Without --notes, the notes list
// the commits since the last release.
//
// Linux: publishing the release starts the AppImage workflow (.github/workflows/appimage.yml), which builds the
// AppImage from the release's commit, adds it to the release and adds "linux-x86_64" to this latest.json
// (scripts/build-appimage.mjs). --promote keeps that entry, since it only rewrites the "gachamod" block.
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { wordingProblems } from "./wording.mjs";

const REPO = "imanimal/gachamod";
const root = fileURLToPath(new URL("..", import.meta.url));
const at = (p) => join(root, p);
const keyFile = join(homedir(), ".tauri", "gachamod.key");

function run(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, { cwd: root, encoding: "utf8", stdio: opts.show ? "inherit" : "pipe", shell: !!opts.shell });
  if (r.status !== 0 && !opts.ok) {
    console.error(`\n${cmd} ${args.join(" ")} failed.${r.stderr ? `\n${r.stderr.trim()}` : ""}`);
    process.exit(1);
  }
  return { ok: r.status === 0, out: (r.stdout ?? "").trim() };
}
const fail = (text) => { console.error(text); process.exit(1); };

// ── arguments ──

const USAGE = `Usage: npm run release -- [version] [--notes "text"] [--kind next|fix|revert] [--force]
       npm run release -- --promote <tag> [--kind next|fix|revert] [--force] [--dry-run]`;
// a semver version, prerelease labels too ("1.0.0-alpha", "1.2.0-beta.3", "2.0.0-rc-1"); Tauri needs semver
const VERSION = /^v?\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;
const KINDS = ["next", "fix", "revert"];
const args = process.argv.slice(2);
let bump = null;
let notes = null;
let kind = null;
let force = false;
let promote = null;
let dryRun = false;
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--notes") notes = args[++i] ?? "";
  else if (args[i] === "--kind") {
    kind = args[++i] ?? "";
    if (!KINDS.includes(kind)) fail(`--kind is one of ${KINDS.join(", ")}, not "${kind}".`);
  } else if (args[i] === "--force") force = true;
  else if (args[i] === "--dry-run") dryRun = true;
  else if (args[i] === "--promote") {
    promote = args[++i] ?? "";
    if (!VERSION.test(promote)) fail(`--promote takes a released version, like v1.0.0-alpha, not "${promote}".`);
    promote = `v${promote.replace(/^v/, "")}`;
  } else if (VERSION.test(args[i])) bump = args[i].replace(/^v/, "");
  else fail(`Unknown argument "${args[i]}".\n${USAGE}`);
}
if (promote && (bump || notes !== null)) fail(`--promote builds nothing, so it takes no version or --notes.\n${USAGE}`);
if (dryRun && !promote) fail(`--dry-run only goes with --promote.\n${USAGE}`);

// What installed copies read beside Tauri's own latest.json fields, which Tauri ignores (gacha-core app_update.rs
// Meta reads it from the updater's raw answer):
//   "gachamod": { "kind": "next" | "fix" | "revert", "force": false, "published": <unix seconds> }
// kind: the wording ("Update now" or "Go back now"). force: install without asking. published: when this release
// became the one to run (made, or promoted).
const meta = (k) => ({ kind: k, force, published: Math.floor(Date.now() / 1000) });

// ── checks before anything changes ──

if (!run("gh", ["auth", "status"], { ok: true }).ok) fail("Sign in to the GitHub CLI first: gh auth login");

// ── point every copy at a release that's already out ──

if (promote) {
  const view = run("gh", ["release", "view", promote, "-R", REPO, "--json", "tagName,isDraft,isPrerelease,assets"], { ok: true });
  if (!view.ok) fail(`${promote} isn't a release on GitHub. The releases: https://github.com/${REPO}/releases`);
  const info = JSON.parse(view.out);
  if (!info.assets.some((a) => a.name === "latest.json")) fail(`${promote} has no latest.json, so installed copies can't update to it.`);
  const dir = at("target/release/bundle/promote");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  run("gh", ["release", "download", promote, "-R", REPO, "-p", "latest.json", "-D", dir, "--clobber"]);
  const file = join(dir, "latest.json");
  const feed = JSON.parse(readFileSync(file, "utf8"));
  // the installer's signature carries this version, so it has to be the release's own
  if (String(feed.version).replace(/^v/, "") !== promote.slice(1)) fail(`${promote}'s latest.json says version ${feed.version}. Fix that release by hand first.`);
  feed.gachamod = meta(kind ?? "revert");
  writeFileSync(file, JSON.stringify(feed, null, 2) + "\n");
  const was = run("gh", ["release", "view", "-R", REPO, "--json", "tagName", "-q", ".tagName"], { ok: true }).out;
  console.log(`The Latest release is ${was || "none"}. ${promote} gets:\n${JSON.stringify(feed.gachamod, null, 2)}`);
  if (dryRun) {
    console.log(`\nDry run: nothing changed on GitHub. The new latest.json is in ${file}.`);
    process.exit(0);
  }
  // the metadata goes up before the release turns Latest, so no copy reads the old one from it
  run("gh", ["release", "upload", promote, file, "-R", REPO, "--clobber"], { show: true });
  // GitHub won't mark a draft or a prerelease Latest
  const publish = [...(info.isDraft ? ["--draft=false"] : []), ...(info.isPrerelease ? ["--prerelease=false"] : [])];
  run("gh", ["release", "edit", promote, "-R", REPO, "--latest", ...publish], { show: true });
  console.log(`\n${promote} is Latest. Installed copies move to it at their next check (at start and every 6 hours).`);
  process.exit(0);
}

if (!process.env.TAURI_SIGNING_PRIVATE_KEY && !existsSync(keyFile)) {
  fail(`The update signing key isn't at ${keyFile}. Releases must be signed with it, or installed copies won't take them.`);
}
if (run("git", ["status", "--porcelain"]).out) fail("Commit or stash your changes first. A release is built from a commit.");
const branch = run("git", ["rev-parse", "--abbrev-ref", "HEAD"]).out;
if (branch !== "main") console.warn(`Releasing from ${branch}, not main.`);

const conf = () => JSON.parse(readFileSync(at("src-tauri/tauri.conf.json"), "utf8"));
const current = conf().version;
const version = bump ?? current;
const tag = `v${version}`;
if (run("gh", ["release", "view", tag, "-R", REPO], { ok: true }).ok) {
  fail(`${tag} is already released. Pass another version (npm run release -- <version>), or point every copy at it: npm run release -- --promote ${tag}`);
}

// ── notes ──

if (notes === null) {
  const last = run("git", ["describe", "--tags", "--abbrev=0", "--match", "v*"], { ok: true });
  const log = run("git", ["log", "--no-merges", "--format=- %s", ...(last.ok ? [`${last.out}..HEAD`] : [])]).out;
  notes = last.ok && log ? log : "First release.";
}

// the notes go out to everyone who downloads it: plain wording, checked before anything is built
const offNotes = wordingProblems(notes);
if (offNotes.length) fail(`The release notes read like a template. Reword them, or pass --notes:
${offNotes.map((o) => `  ${o}`).join("\n")}`);

// ── version bump ──

function setVersion(v) {
  const edit = (file, from, to) => {
    const text = readFileSync(at(file), "utf8");
    if (!from.test(text)) fail(`Couldn't find the version in ${file}.`);
    writeFileSync(at(file), text.replace(from, to));
  };
  edit("src-tauri/tauri.conf.json", /("version":\s*")[^"]+(")/, `$1${v}$2`);
  edit("package.json", /("version":\s*")[^"]+(")/, `$1${v}$2`);
  edit("Cargo.toml", /(\[workspace\.package\][^[]*?\nversion\s*=\s*")[^"]+(")/, `$1${v}$2`);
  const lock = JSON.parse(readFileSync(at("package-lock.json"), "utf8"));
  lock.version = v;
  if (lock.packages?.[""]) lock.packages[""].version = v;
  writeFileSync(at("package-lock.json"), JSON.stringify(lock, null, 2) + "\n");
}
if (bump && bump !== current) {
  console.log(`Version ${current} -> ${version}`);
  setVersion(version);
}

// ── build ──

console.log(`Building gachamod ${version}. This takes a few minutes.`);
const env = { ...process.env };
if (!env.TAURI_SIGNING_PRIVATE_KEY) env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(keyFile, "utf8").trim();
env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";
const build = spawnSync("node", [at("scripts/build-installer.mjs")], { cwd: root, stdio: "inherit", env });
if (build.status !== 0) fail("The build failed, so nothing was released. A version change stays in your working tree.");

const dir = at("target/release/bundle/nsis");
const nsis = `gachamod_${version}_x64-setup.exe`;
if (!existsSync(join(dir, nsis)) || !existsSync(join(dir, `${nsis}.sig`))) fail(`The build didn't make ${nsis} and its .sig in ${dir}.`);
const setupDir = at("target/release/bundle/setup");
const setups = [join(setupDir, "gachamod-setup.exe")];
if (!existsSync(setups[0])) fail(`The build didn't make gachamod-setup.exe in ${setupDir}.`);
const out = at("target/release/bundle/release");
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
// NSIS's installer goes up as the update file, so the download people pick is gachamod-setup.exe. The signature
// covers the file's bytes, not its name.
const update = `gachamod_${version}_update.exe`;
copyFileSync(join(dir, nsis), join(out, update));
copyFileSync(join(dir, `${nsis}.sig`), join(out, `${update}.sig`));
const signature = readFileSync(join(out, `${update}.sig`), "utf8").trim();
const url = `https://github.com/${REPO}/releases/download/${tag}/${update}`;
const latest = join(out, "latest.json");
writeFileSync(latest, JSON.stringify({
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": { signature, url }, "windows-x86_64-nsis": { signature, url } },
  gachamod: meta(kind ?? "next"),
}, null, 2) + "\n");

// ── commit, push, publish ──

if (run("git", ["status", "--porcelain"]).out) {
  run("git", ["add", "src-tauri/tauri.conf.json", "package.json", "package-lock.json", "Cargo.toml", "Cargo.lock"]);
  run("git", ["commit", "-m", `Release ${version}`]);
}
run("git", ["push", "origin", "HEAD"], { show: true });
const sha = run("git", ["rev-parse", "HEAD"]).out;

const body = join(out, "notes.md");
writeFileSync(body, `${notes}

Download \`gachamod-setup.exe\` and run it. The installer isn't code-signed, so Windows may say it protected your PC. Click More info, then Run anyway.

If you already have gachamod, you don't need to download anything. It gets this version in the background and installs it when you close the app. \`${update}\` is the file it downloads.
`);
const off = wordingProblems(readFileSync(body, "utf8"));
if (off.length) fail(`The release notes read like a template. Reword:\n${off.map((o) => `  ${o}`).join("\n")}`);
run("gh", ["release", "create", tag, ...setups, join(out, update), join(out, `${update}.sig`), latest,
  "-R", REPO, "--target", sha, "--title", `gachamod ${version}`, "--notes-file", body, "--latest"], { show: true });
run("git", ["fetch", "--tags", "origin"], { ok: true });
console.log(`\nReleased https://github.com/${REPO}/releases/tag/${tag}`);
console.log(`The Linux AppImage is being built on GitHub and joins the release in about 20 minutes: https://github.com/${REPO}/actions/workflows/appimage.yml`);
