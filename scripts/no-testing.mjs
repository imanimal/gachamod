// Whether a built window still has testing tools in it (src/lib/testing.ts): a release must not. release.mjs, build-installer.mjs and build-appimage.mjs ask
// this after their build and stop when it says yes.
//
//   node scripts/no-testing.mjs [folder]      the built page, "dist" without one
//
// It looks for words only that code has, in every script of the page but the language catalogs, which keep the lines of both kinds of
// build. A new testing tool gets a line here. Each one has to be in the source, so a reworded line can't make the check blind.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const MARKS = {
  "tester options": ["Turn on tester options?", "Turns on tester options. gachamod asks first", "Adds the skin menu the game draws itself", "tester testing experimental beta menu"],
  "test of the in-game menu": ["Closes the test and opens Settings", "test testing tester check this game report", "Opens the test for {game}"],
  "Testing page and sandbox copies": ["Sandbox copy for testing", "Opens the Testing page", "Making the sandbox and starting gachamod in it", "Try gachamod as a new player"],
  "developer console": ["gm.console.history", "Turned on the developer console", "Developer console, when", "console developer dev debug backquote"],
  "Connect and Disconnect": ["Takes everything gachamod put into {game} out again", "Looks for {game} on this PC"],
  "switch for the testing tools": ["Testing tools hidden", "act:testing-switch"],
  "demo and showcase": ["gmDemoPlay", "gmSplash", "Proxy Belle"],
};
/** What a page that was read right has in it. Nothing found on an empty or wrong folder isn't a pass. */
const ALWAYS = ["Send feedback", "Switch skins in game", "Rendering log"];
const CATALOG = /^(zh-CN|zh-TW|ja|ko|es|pt-BR|ru)-/;

const under = (dir) => readdirSync(dir, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name));
const stop = (text) => { console.error(text); process.exit(1); };

const source = under(join(root, "src")).filter((f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f)).map((f) => readFileSync(f, "utf8")).join("\n");
const stale = Object.values(MARKS).flat().filter((m) => !source.includes(m));
if (stale.length) stop(`These aren't in the source any more, so the check would miss them. Put what it says now into scripts/no-testing.mjs:\n${stale.map((m) => `  ${m}`).join("\n")}`);

const dir = resolve(process.argv[2] ?? join(root, "dist"));
if (!existsSync(dir)) stop(`There's no built page in ${dir}.`);
const files = under(dir).filter((f) => /\.(m?js|html)$/.test(f) && !CATALOG.test(basename(f))).map((f) => [relative(dir, f), readFileSync(f, "utf8")]);
const missing = ALWAYS.filter((w) => !files.some(([, text]) => text.includes(w)));
if (missing.length) stop(`${dir} doesn't look like gachamod's page: ${files.length} scripts, none with ${missing.map((w) => `"${w}"`).join(", ")}.`);

const found = Object.entries(MARKS).flatMap(([what, marks]) => marks.flatMap((m) => files.filter(([, text]) => text.includes(m)).map(([f]) => `  ${what}: "${m}" in ${f}`)));
if (found.length) stop(`Testing tools are still in the built page (src/lib/testing.ts says how they stay out):\n${found.join("\n")}`);
console.log(`No testing tools in the built page: ${Object.values(MARKS).flat().length} marks looked for in ${files.length} files.`);
