// Publish a release that installed copies update to, or point them all at one already out.
//
//   npm run release                    release the version in src-tauri/tauri.conf.json
//   npm run release -- 0.1.1           set the version to 0.1.1 everywhere, commit it, then release
//   npm run release -- 0.1.1 --notes "Fixed the profile list"
//   npm run release -- 1.0.1 --kind fix [--force]
//   npm run release -- --promote v1.0.0-alpha [--force] [--kind revert] [--dry-run]
//   npm run release -- 1.0.1 --unsigned --notes "..."      a release to download by hand: no signing key needed
//   npm run release -- --sign v1.0.1 [--dry-run]           on the PC with the key: make that one the update
//   npm run release -- 1.0.1 --notes "..." --dry-run       every check there is before a release, then stop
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
// --unsigned                   without the signing key: a GitHub prerelease with the same files but no .sig and no
//                              latest.json, never marked Latest, so installed copies don't hear of it.
// --sign <tag>                 build nothing: sign the update file of an --unsigned release with the key, add its .sig
//                              and latest.json, and mark it Latest, so every copy updates to it.
// --dry-run                    with --promote or --sign: show the new latest.json. For a new release: run the checks and
//                              say what would go out. Nothing changes here or on GitHub.
//
// A new signing key (pubkey in tauri.conf.json): copies that run the old one can't take a release signed with the new one,
// so its notes tell their owners to download it by hand, once. --promote never goes back past it.
//
// Needs the GitHub CLI (gh) signed in, and for a new release a clean working tree. Without --notes, the notes list
// the commits since the last release.
//
// Linux: a release is Windows only. The AppImage workflow (.github/workflows/appimage.yml), run by hand with the
// release's tag, builds the AppImage from the release's commit, adds it to the release and adds "linux-x86_64" to this
// latest.json (scripts/build-appimage.mjs). --promote keeps that entry, since it only rewrites the "gachamod" block.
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

const USAGE = `Usage: npm run release -- [version] [--notes "text"] [--kind next|fix|revert] [--force] [--dry-run]
       npm run release -- --promote <tag> [--kind next|fix|revert] [--force] [--dry-run]
       npm run release -- [version] --unsigned [--notes "text"] [--dry-run]
       npm run release -- --sign <tag> [--kind next|fix] [--force] [--dry-run]`;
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
let unsigned = false;
let sign = null;
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--notes") notes = args[++i] ?? "";
  else if (args[i] === "--kind") {
    kind = args[++i] ?? "";
    if (!KINDS.includes(kind)) fail(`--kind is one of ${KINDS.join(", ")}, not "${kind}".`);
  } else if (args[i] === "--force") force = true;
  else if (args[i] === "--dry-run") dryRun = true;
  else if (args[i] === "--unsigned") unsigned = true;
  else if (args[i] === "--sign") {
    sign = args[++i] ?? "";
    if (!VERSION.test(sign)) fail(`--sign takes a released version, like v1.0.0-alpha, not "${sign}".`);
    sign = `v${sign.replace(/^v/, "")}`;
  } else if (args[i] === "--promote") {
    promote = args[++i] ?? "";
    if (!VERSION.test(promote)) fail(`--promote takes a released version, like v1.0.0-alpha, not "${promote}".`);
    promote = `v${promote.replace(/^v/, "")}`;
  } else if (VERSION.test(args[i])) bump = args[i].replace(/^v/, "");
  else fail(`Unknown argument "${args[i]}".\n${USAGE}`);
}
if (promote && (bump || notes !== null)) fail(`--promote builds nothing, so it takes no version or --notes.\n${USAGE}`);
if (sign && (promote || unsigned || bump || notes !== null)) fail(`--sign builds nothing, so it takes no version, --notes, --promote or --unsigned.\n${USAGE}`);

// What installed copies read beside Tauri's own latest.json fields, which Tauri ignores (gacha-core app_update.rs
// Meta reads it from the updater's raw answer):
//   "gachamod": { "kind": "next" | "fix" | "revert", "force": false, "published": <unix seconds> }
// kind: the wording ("Update now" or "Go back now"). force: install without asking. published: when this release
// became the one to run (made, or promoted).
const meta = (k) => ({ kind: k, force, published: Math.floor(Date.now() / 1000) });

// what the notes say to people who have gachamod already
const itself = (update) => `If you already have gachamod, you don't need to download anything. It gets this version in the background and installs it when you close the app. \`${update}\` is the file it downloads.`;
const byHand = "If you already have gachamod, download this one too. Your copy doesn't get this version by itself yet. Your mods and settings stay.";
const byHandOnce = "If you already have gachamod, download this one too. Your copy can't update to this version by itself, only from this one on. Your mods and settings stay.";

// ── checks before anything changes ──

const login = run("gh", ["auth", "status"], { ok: true });
if (!login.ok) fail("Sign in to the GitHub CLI first: gh auth login");

const conf = () => JSON.parse(readFileSync(at("src-tauri/tauri.conf.json"), "utf8"));
// which key made a public key or a signature: both are minisign files in base64, whose second line has the id after 2 bytes
const keyId = (file) => Buffer.from(Buffer.from(file, "base64").toString("utf8").split("\n")[1] ?? "", "base64").subarray(2, 10).toString("hex");
const signedWith = (feed) => keyId(feed.platforms?.["windows-x86_64"]?.signature ?? "");
/** The key installed copies trust: the one that signed what they update to now. Empty when nothing is out. */
async function liveKey() {
  const r = await fetch(`https://github.com/${REPO}/releases/latest/download/latest.json`);
  if (!r.ok && r.status !== 404) fail(`Couldn't read the Latest release's latest.json (${r.status}).`);
  return r.ok ? signedWith(await r.json()) : "";
}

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
  const live = await liveKey();
  if (live && live !== signedWith(feed)) fail(`${promote} was signed with another key than the release that's out now, so no copy could go back to it. Release a fixed version instead.`);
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

if (!unsigned && !process.env.TAURI_SIGNING_PRIVATE_KEY && !existsSync(keyFile)) {
  fail(`The update signing key isn't at ${keyFile}. Releases must be signed with it, or installed copies won't take them.`);
}
// ── sign a release that went out without the key, and make it the update ──

if (sign) {
  const v = sign.slice(1), file = `gachamod_${v}_update.exe`;
  const view = run("gh", ["release", "view", sign, "-R", REPO, "--json", "isDraft,isPrerelease,assets,body"], { ok: true });
  if (!view.ok) fail(`${sign} isn't a release on GitHub. The releases: https://github.com/${REPO}/releases`);
  const info = JSON.parse(view.out);
  if (!info.assets.some((a) => a.name === file)) fail(`${sign} has no ${file} to sign.`);
  const mine = keyId(conf().plugins.updater.pubkey);
  const its = JSON.parse(run("gh", ["api", `repos/${REPO}/contents/src-tauri/tauri.conf.json?ref=${sign}`, "-H", "Accept: application/vnd.github.raw"]).out);
  if (keyId(its.plugins.updater.pubkey) !== mine) fail(`${sign} was built for another signing key, so it could never update again. Make a new release instead.`);
  const live = await liveKey();
  const dir = at("target/release/bundle/sign");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  run("gh", ["release", "download", sign, "-R", REPO, "-p", file, "-D", dir, "--clobber"], { show: true });
  const env = { ...process.env };
  if (!env.TAURI_SIGNING_PRIVATE_KEY) env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(keyFile, "utf8").trim();
  env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";
  const signed = spawnSync("npx", ["tauri", "signer", "sign", `"${join(dir, file)}"`], { cwd: root, stdio: ["ignore", "ignore", "inherit"], env, shell: true });
  if (signed.status !== 0 || !existsSync(join(dir, `${file}.sig`))) fail("Signing failed, so nothing changed on GitHub.");
  const signature = readFileSync(join(dir, `${file}.sig`), "utf8").trim();
  if (keyId(signature) !== mine) fail(`${keyFile} isn't the key gachamod is built for, so no copy would take this update. Nothing changed on GitHub.`);
  const url = `https://github.com/${REPO}/releases/download/${sign}/${file}`;
  const latest = join(dir, "latest.json");
  const feed = {
    version: v, notes: info.body.replace(/\r/g, "").split("\n\nDownload `gachamod-setup.exe`")[0], pub_date: new Date().toISOString(),
    platforms: { "windows-x86_64": { signature, url }, "windows-x86_64-nsis": { signature, url } }, gachamod: meta(kind ?? "next"),
  };
  writeFileSync(latest, JSON.stringify(feed, null, 2) + "\n");
  if (dryRun) {
    console.log(`${JSON.stringify(feed, null, 2)}\n\nDry run: nothing changed on GitHub. The files are in ${dir}.`);
    process.exit(0);
  }
  run("gh", ["release", "upload", sign, join(dir, `${file}.sig`), latest, "-R", REPO, "--clobber"], { show: true });
  const body = join(dir, "notes.md");
  writeFileSync(body, info.body.replace(/\r/g, "").replace(byHand, live && live !== mine ? byHandOnce : itself(file)));
  run("gh", ["release", "edit", sign, "-R", REPO, "--latest", "--prerelease=false", ...(info.isDraft ? ["--draft=false"] : []), "--notes-file", body], { show: true });
  console.log(`\n${sign} is signed and Latest. Installed copies update to it at their next check (at start and every 6 hours).`);
  process.exit(0);
}

if (run("git", ["status", "--porcelain"]).out) fail("Commit or stash your changes first. A release is built from a commit.");
const branch = run("git", ["rev-parse", "--abbrev-ref", "HEAD"]).out;
if (branch !== "main") console.warn(`Releasing from ${branch}, not main.`);
// what other people made in the download is named with its licence, in THIRD-PARTY-NOTICES.md and in the app
if (spawnSync("node", [at("scripts/notices.mjs"), "--check"], { cwd: root, stdio: "inherit" }).status !== 0) fail("The licence notices have to be right before a release (above).");

const current = conf().version;
const version = bump ?? current;
const tag = `v${version}`;
if (run("gh", ["release", "view", tag, "-R", REPO], { ok: true }).ok) {
  fail(`${tag} is already released. Pass another version (npm run release -- <version>), or point every copy at it: npm run release -- --promote ${tag}`);
}

// GitHub takes a workflow file it doesn't know yet only from a sign-in that may change workflows, and says so after the build
const flows = (ref) => run("git", ["ls-tree", ref, ".github/workflows/"], { ok: true }).out.split("\n").filter(Boolean);
const known = new Set(run("git", ["for-each-ref", "--format=%(refname)", "refs/remotes/origin"]).out.split("\n").flatMap(flows));
const unknown = flows("HEAD").filter((f) => !known.has(f)).map((f) => f.split("\t")[1]);
if (unknown.length && !login.out.includes("'workflow'")) {
  fail(`GitHub would refuse the push: ${unknown.join(", ")} changed, and this sign-in may not change workflows.
Either allow that once (gh auth refresh -h github.com -s workflow), or commit without the change.`);
}
const live = unsigned ? "" : await liveKey();
const newKey = !!live && live !== keyId(conf().plugins.updater.pubkey);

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

if (dryRun) {
  console.log(`${tag} from ${branch}, ${run("git", ["log", "-1", "--format=%h %s"]).out}${unsigned ? "\nUnsigned: a prerelease nobody updates to. releases/latest keeps pointing at the old one, on the website too." : ""}
${newKey ? "The signing key is a new one: installed copies can't take this release, so the notes ask for a download by hand.\n" : ""}
${notes}

Dry run: nothing was built or changed.`);
  process.exit(0);
}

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
if (unsigned) delete env.TAURI_SIGNING_PRIVATE_KEY;
else env.TAURI_SIGNING_PRIVATE_KEY ??= readFileSync(keyFile, "utf8").trim();
env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";
const build = spawnSync("node", [at("scripts/build-installer.mjs")], { cwd: root, stdio: "inherit", env });
if (build.status !== 0) fail("The build failed, so nothing was released. A version change stays in your working tree.");
if (spawnSync("node", [at("scripts/no-testing.mjs"), at("dist")], { cwd: root, stdio: "inherit" }).status !== 0) fail("Players would get the testing tools (above), so nothing was released.");

const dir = at("target/release/bundle/nsis");
const nsis = `gachamod_${version}_x64-setup.exe`;
if (!existsSync(join(dir, nsis)) || (!unsigned && !existsSync(join(dir, `${nsis}.sig`)))) fail(`The build didn't make ${nsis}${unsigned ? "" : " and its .sig"} in ${dir}.`);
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
const feedFiles = [];
if (!unsigned) {
  copyFileSync(join(dir, `${nsis}.sig`), join(out, `${update}.sig`));
  const signature = readFileSync(join(out, `${update}.sig`), "utf8").trim();
  if (keyId(signature) !== keyId(conf().plugins.updater.pubkey)) fail(`${keyFile} isn't the key gachamod is built for, so no copy would take this update. Nothing was released.`);
  const url = `https://github.com/${REPO}/releases/download/${tag}/${update}`;
  const latest = join(out, "latest.json");
  writeFileSync(latest, JSON.stringify({
    version,
    notes,
    pub_date: new Date().toISOString(),
    platforms: { "windows-x86_64": { signature, url }, "windows-x86_64-nsis": { signature, url } },
    gachamod: meta(kind ?? "next"),
  }, null, 2) + "\n");
  feedFiles.push(join(out, `${update}.sig`), latest);
}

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

${unsigned ? byHand : newKey ? byHandOnce : itself(update)}
`);
const off = wordingProblems(readFileSync(body, "utf8"));
if (off.length) fail(`The release notes read like a template. Reword:\n${off.map((o) => `  ${o}`).join("\n")}`);
run("gh", ["release", "create", tag, ...setups, join(out, update), ...feedFiles,
  "-R", REPO, "--target", sha, "--title", `gachamod ${version}`, "--notes-file", body, ...(unsigned ? ["--prerelease", "--latest=false"] : ["--latest"])], { show: true });
run("git", ["fetch", "--tags", "origin"], { ok: true });
console.log(`\nReleased https://github.com/${REPO}/releases/tag/${tag}`);
if (unsigned) console.log(`Installed copies don't get it yet. On the PC with the signing key: npm run release -- --sign ${tag}`);
