// Prints gachamod's reports for an AI reader (gacha-core reports.rs, docs/telemetry.md "Reports"): the JSON files in
// a data folder's `reports`, and the feedback players sent, pulled from PostHog into the same shape.
//
//   node scripts/reports.mjs                   the newest 10 reports' summaries, newest first
//   node scripts/reports.mjs 30                the newest 30
//   node scripts/reports.mjs show <id|n>       one report in full (n: its place in the list, 1 = newest)
//   node scripts/reports.mjs full [n]          the newest n (default 5) in full
//   node scripts/reports.mjs --posthog [n]     the newest n (default 20) feedback events from PostHog, in full
//
// Options: --data <folder> reads another data folder (a sandbox's `<sandbox>\data`); default
// %APPDATA%\app.gachamod.desktop. --kind <feedback|crash|ui-error|testing> keeps one kind.
// scripts/posthog.mjs says which key --posthog needs.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { ask } from "./posthog.mjs";

const argv = process.argv.slice(2);
const opt = (name) => { const i = argv.indexOf(name); if (i < 0) return null; const v = argv[i + 1]; argv.splice(i, 2); return v ?? ""; };
const has = (name) => { const i = argv.indexOf(name); if (i < 0) return false; argv.splice(i, 1); return true; };
const dataDir = opt("--data") ?? path.join(process.env.APPDATA ?? path.join(os.homedir(), "AppData", "Roaming"), "app.gachamod.desktop");
const kind = opt("--kind");
const posthog = has("--posthog");
const dir = path.join(dataDir, "reports");

function fail(msg) { console.error(msg); process.exit(1); }

function local() {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir).filter((f) => f.endsWith(".json")).sort().reverse()
    .map((f) => { try { return { file: path.join(dir, f), ...JSON.parse(fs.readFileSync(path.join(dir, f), "utf8")) }; } catch { return null; } })
    .filter((r) => r && (!kind || r.kind === kind));
}

const print = (r) => console.log(JSON.stringify(r, null, 1));

/** A feedback event as a report: new ones carry the report whole; older ones are rebuilt from their fields. */
function fromEvent(time, p) {
  let r = p.report;
  if (typeof r === "string") { try { r = JSON.parse(r); } catch { r = null; } }
  if (r && typeof r === "object") return { source: "posthog", time, ...r, screenshot: p.screenshot_jpeg_base64 ? `(base64 JPEG in PostHog, ${p.screenshot_jpeg_base64.length} chars)` : r.screenshot };
  const words = p.message ?? "";
  return {
    source: "posthog", summary: `feedback ${p.app_version ?? "?"} on ${p.game ?? "no game"}/${p.screen ?? "none"}: ${String(words).split("\n")[0].slice(0, 120)}`,
    kind: "feedback", schema: 0, time, words, app: { version: p.app_version, elevated: p.elevated, os: p.$os }, place: { game: p.game, route: { view: p.screen } },
    steps: [], errors: [], settings: null, library: null, logs: { gachamod: p.log, render: p.render_log }, extra: { openedAs: p.kind, contact: p.contact },
  };
}

async function pull(n) {
  const rows = await ask(`SELECT timestamp, properties FROM events WHERE event = 'feedback' ORDER BY timestamp DESC LIMIT ${Math.max(1, Math.min(500, n))}`).catch((e) => fail(e.message));
  return rows.map(([time, props]) => fromEvent(time, typeof props === "string" ? JSON.parse(props) : props ?? {}));
}

const [cmd, arg] = argv;
if (posthog) {
  const list = await pull(Number(cmd) || 20);
  console.log(`${list.length} feedback report(s) from PostHog, newest first`);
  for (const r of list) print(r);
} else if (cmd === "show") {
  const all = local();
  const r = /^\d+$/.test(arg ?? "") && Number(arg) <= all.length ? all[Number(arg) - 1] : all.find((x) => x.id === arg || path.basename(x.file, ".json") === arg);
  if (!r) fail(`No report ${arg ?? ""} in ${dir}`);
  print(r);
} else if (cmd === "full") {
  for (const r of local().slice(0, Number(arg) || 5)) print(r);
} else {
  const all = local();
  if (!all.length) { console.log(`No reports in ${dir}`); process.exit(0); }
  console.log(`${all.length} report(s) in ${dir}, newest first. node scripts/reports.mjs show <n> prints one in full.`);
  all.slice(0, Number(cmd) || 10).forEach((r, i) => console.log(`${String(i + 1).padStart(3)}. ${r.time}  ${r.summary}${r.screenshot ? `  [screenshot ${r.screenshot}]` : ""}`));
}
