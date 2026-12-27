// Makes curated/votes.json, which gachamod reads from GitHub to say for how many players a fix worked, from the "fix vote" events in PostHog
// (docs/telemetry.md). .github/workflows/votes.yml runs it once a day.
//
//   node scripts/fix-votes.mjs             writes the file when the counts changed
//   node scripts/fix-votes.mjs --dry-run   only says what it would hold
//
// A player's answer replaces the one they gave before about the same fix on the same version of a mod. Installs that answered faster or more
// often than anybody can play are left out whole. The key: scripts/posthog.mjs.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { ask } from "./posthog.mjs";

/** Fewer answers than this say nothing about a fix (gacha-core votes.rs drops them too). */
export const ENOUGH = 10;
/** The most answers a person gives in a minute, and different ones in a day: a look at a mod in the game takes longer. */
export const MINUTE = 30, DAY = 200;
/** What gachamod reads at most is 1 MB (votes.rs MAX_BYTES). */
const MAX_BYTES = 1_000_000;
const FIX = /^[a-z0-9]{2,12}\/[\p{L}\p{N}/.@_-]{1,150}$/u;

/** The counts from the events, `{ voter, fix, mod, file, works, at }` in any order: `at` is when the player pressed, unix seconds. */
export function count(events) {
  const by = new Map();
  for (const e of events) {
    if (typeof e.voter !== "string" || !/^[0-9a-f]{32}$/.test(e.voter) || typeof e.fix !== "string" || !FIX.test(e.fix) || !["yes", "no", "taken back"].includes(e.works) || !Number.isFinite(e.at)) continue;
    const mod = Number.isSafeInteger(e.mod) && e.mod > 0 ? e.mod : null;
    if (!by.has(e.voter)) by.set(e.voter, []);
    by.get(e.voter).push({ ...e, mod, about: `${e.fix}|${mod ?? ""}|${e.file ?? ""}` });
  }
  const out = new Map();
  const add = (name, yes) => { const c = out.get(name) ?? { yes: 0, no: 0 }; c[yes ? "yes" : "no"]++; out.set(name, c); };
  for (const list of by.values()) {
    if (flood(list)) continue;
    const last = new Map();
    for (const e of list.sort((a, b) => a.at - b.at)) last.set(e.about, e);
    for (const e of last.values()) {
      if (e.works === "taken back") continue;
      add(e.fix, e.works === "yes");
      if (e.mod) add(`${e.fix}#${e.mod}`, e.works === "yes");
    }
  }
  return Object.fromEntries([...out].filter(([, c]) => c.yes + c.no >= ENOUGH).sort(([a], [b]) => (a < b ? -1 : 1)));
}

/** More than a person does. */
function flood(list) {
  const minutes = new Map(), days = new Map();
  for (const e of list) {
    const m = Math.floor(e.at / 60), d = Math.floor(e.at / 86_400);
    minutes.set(m, (minutes.get(m) ?? 0) + 1);
    if (!days.has(d)) days.set(d, new Set());
    days.get(d).add(e.about);
  }
  return [...minutes.values()].some((n) => n > MINUTE) || [...days.values()].some((s) => s.size > DAY);
}

/** One fix a line, so a day's change reads well in git. */
export const write = (counts) => { const rows = Object.entries(counts).map(([k, c]) => `  ${JSON.stringify(k)}: { "yes": ${c.yes}, "no": ${c.no} }`); return rows.length ? `{\n${rows.join(",\n")}\n}\n` : "{}\n"; };

const PAGE = 50_000;
async function events() {
  const all = [];
  for (;;) {
    const rows = await ask(`SELECT properties.voter, properties.fix, properties.mod, properties.mod_file, properties.works, toUnixTimestamp(timestamp) FROM events
      WHERE event = 'fix vote' AND coalesce(toString(properties.dev), '') != 'true' ORDER BY timestamp, uuid LIMIT ${PAGE} OFFSET ${all.length}`);
    const num = (v) => (v === null || v === undefined || v === "" ? null : Number(v));
    all.push(...rows.map(([voter, fix, mod, file, works, at]) => ({ voter, fix, mod: num(mod), file: num(file), works, at: Number(at) })));
    if (rows.length < PAGE) return all;
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const all = await events(), counts = count(all), text = write(counts), file = join(import.meta.dirname, "..", "curated", "votes.json");
    if (Buffer.byteLength(text) > MAX_BYTES) throw new Error(`votes.json would be ${Buffer.byteLength(text)} bytes, more than gachamod reads. Raise ENOUGH for the mods, or MAX_BYTES in votes.rs with a new file name`);
    console.log(`${all.length} answers, ${Object.keys(counts).length} fixes and mods with ${ENOUGH} or more`);
    if (process.argv.includes("--dry-run")) console.log(text);
    else if (readFileSync(file, "utf8").replaceAll("\r\n", "\n") === text) console.log("curated/votes.json is up to date");
    else { writeFileSync(file, text); console.log("Wrote curated/votes.json"); }
  } catch (e) { console.error(e.message); process.exit(1); }
}
