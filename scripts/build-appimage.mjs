// Builds the Linux AppImage, on Linux: `node scripts/build-appimage.mjs`. The AppImage workflow
// (.github/workflows/appimage.yml) runs it, since the dev PC has no Linux.
//
//   node scripts/build-appimage.mjs                 build target/release/bundle/appimage/gachamod_<version>_amd64.AppImage
//   node scripts/build-appimage.mjs --tag v1.2.3    then add it to that GitHub release and to its latest.json, so
//                                                   Linux copies update to it
//
// With TAURI_SIGNING_PRIVATE_KEY set (the key in %USERPROFILE%\.tauri\gachamod.key on the dev PC, a repository
// secret in the workflow) the AppImage gets a .sig and can be an update. Without it the AppImage is built unsigned,
// for trying out only, and --tag refuses: installed copies only take a signed update.
//
// --tag needs the GitHub CLI signed in (GH_TOKEN in the workflow). It never makes a release, marks one Latest or
// touches the Windows files: scripts/release.mjs does those.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = "imanimal/gachamod";
const root = fileURLToPath(new URL("..", import.meta.url));
const at = (p) => join(root, p);
const fail = (text) => { console.error(text); process.exit(1); };

const args = process.argv.slice(2);
let tag = null;
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--tag") tag = args[++i] ?? "";
  else fail(`Unknown argument "${args[i]}".\nUsage: node scripts/build-appimage.mjs [--tag v1.2.3]`);
}
if (tag !== null && !/^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(tag)) fail(`--tag takes a release like v1.2.3, not "${tag}".`);
if (process.platform !== "linux") fail("The AppImage is built on Linux. Run the AppImage workflow on GitHub instead.");

const env = { ...process.env };
// a secret that isn't set arrives as an empty string, which the build would take for a key
for (const k of ["TAURI_SIGNING_PRIVATE_KEY", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD", "GACHAMOD_POSTHOG_KEY", "GACHAMOD_POSTHOG_HOST"]) if (!env[k]) delete env[k];
const signed = !!env.TAURI_SIGNING_PRIVATE_KEY;
if (tag && !signed) fail("The update signing key isn't set, so this AppImage can't go on a release: installed copies only take a signed update. Add it as the repository secret TAURI_SIGNING_PRIVATE_KEY.");
if (signed) env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";

const version = JSON.parse(readFileSync(at("src-tauri/tauri.conf.json"), "utf8")).version;
if (tag && tag !== `v${version}`) fail(`This commit is version ${version}, not ${tag}. Run it on the release's own commit.`);

// the build machine's home folder is written as "~" inside the program (panic messages name source files)
const home = env.HOME ?? "";
const flags = [env.RUSTFLAGS, home && `--remap-path-prefix=${home}=~`].filter(Boolean);
const buildEnv = { ...env, RUSTFLAGS: "", CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
const tauriArgs = ["tauri", "build", "--bundles", "appimage"];
if (!signed) {
  console.warn("No update signing key: building an AppImage without update files.");
  mkdirSync(at("target"), { recursive: true });
  writeFileSync(at("target/unsigned.conf.json"), JSON.stringify({ bundle: { createUpdaterArtifacts: false } }));
  tauriArgs.push("--config", "target/unsigned.conf.json");
}
const run = (cmd, a, opts = {}) => spawnSync(cmd, a, { cwd: root, stdio: opts.quiet ? "pipe" : "inherit", encoding: "utf8", env: buildEnv });
if (run("npx", tauriArgs).status !== 0) fail("The AppImage didn't build.");
if (run("node", [at("scripts/no-testing.mjs"), at("dist")]).status !== 0) fail("Players would get the testing tools (above).");

const dir = at("target/release/bundle/appimage");
const name = `gachamod_${version}_amd64.AppImage`;
const file = join(dir, name);
if (!existsSync(file)) fail(`tauri build didn't make ${file}.`);
console.log(`\nMade ${file}${signed ? " and its .sig" : " (unsigned)"}.`);
if (!tag) process.exit(0);

// ── onto the release ──

const sig = `${file}.sig`;
if (!existsSync(sig)) fail(`The build didn't make ${sig}.`);
const gh = (a, opts) => {
  const r = run("gh", a, opts);
  if (r.status !== 0) fail(`gh ${a.join(" ")} failed.${r.stderr ? `\n${r.stderr.trim()}` : ""}`);
  return (r.stdout ?? "").trim();
};
const assets = JSON.parse(gh(["release", "view", tag, "-R", REPO, "--json", "assets"], { quiet: true })).assets.map((a) => a.name);
if (!assets.includes("latest.json")) fail(`${tag} has no latest.json. Release it with scripts/release.mjs first.`);
gh(["release", "upload", tag, file, sig, "-R", REPO, "--clobber"]);

// latest.json keeps everything it has (the Windows files, the notes, gachamod's own block) and gains the Linux entry
const work = at("target/release/bundle/linux-release");
rmSync(work, { recursive: true, force: true });
mkdirSync(work, { recursive: true });
gh(["release", "download", tag, "-R", REPO, "-p", "latest.json", "-D", work, "--clobber"]);
const latest = join(work, "latest.json");
const feed = JSON.parse(readFileSync(latest, "utf8"));
if (String(feed.version).replace(/^v/, "") !== version) fail(`${tag}'s latest.json says version ${feed.version}. Fix that release by hand first.`);
const entry = { signature: readFileSync(sig, "utf8").trim(), url: `https://github.com/${REPO}/releases/download/${tag}/${name}` };
feed.platforms = { ...feed.platforms, "linux-x86_64": entry, "linux-x86_64-appimage": entry };
writeFileSync(latest, JSON.stringify(feed, null, 2) + "\n");
gh(["release", "upload", tag, latest, "-R", REPO, "--clobber"]);
console.log(`\n${tag} has ${name}, and Linux copies update to it at their next check.`);
