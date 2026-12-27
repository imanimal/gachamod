// Demo handlers for logs, crash reports, usage counts, feedback and administrator (lib/api/report.ts). Nothing leaves
// the browser. Owner: SYSTEM area.
import type { LiveInfo } from "../api";
import type { GameState } from "../api/types";
import { call, registerDemo } from "../tauri";
import { demoDb, demoId, demoWait } from "./db";

export function registerReportDemo() {
  const on = (k: string) => demoDb.settings.get(k) !== "0";
  const state = () => ({ usage: on("telemetry.usage"), crashes: on("telemetry.crashes"), configured: true, logsDir: "%APPDATA%\\app.gachamod.desktop\\logs", installId: demoDb.settings.get("telemetry.id") ?? null });
  if (!demoDb.settings.has("telemetry.id")) demoDb.settings.set("telemetry.id", demoId());
  let always = false;
  const links = { app: true, quickstart: false, games: [] as string[] };
  const linkState = () => ({ ...links, games: [...links.games] });
  registerDemo({
    report_state: state,
    report_set: ({ usage, crashes }) => {
      if (typeof usage === "boolean") demoDb.settings.set("telemetry.usage", usage ? "1" : "0");
      if (typeof crashes === "boolean") demoDb.settings.set("telemetry.crashes", crashes ? "1" : "0");
      return state();
    },
    report_reset_id: () => { demoDb.settings.delete("telemetry.id"); return state(); },
    telemetry_events: () => undefined,
    log_write: ({ lines }) => { for (const l of lines as Array<{ level: string; text: string }>) written.push(`${new Date(Date.now() - new Date().getTimezoneOffset() * 60_000).toISOString().slice(0, 19).replace("T", " ")} ${l.level.padEnd(5)} ${l.text}`); },
    log_tail: () => [
      "2026-11-17 18:02:11 info  gachamod 0.1.1-demo started",
      "2026-11-17 18:02:11 info  Found Genshin Impact, Zenless Zone Zero, Wuthering Waves, Arknights: Endfield",
      "2026-11-17 18:02:12 info  Watching 4 Mods folders for changes",
      "2026-11-17 18:02:14 warn  GameBanana took 6.2 s to answer; trying again",
      "2026-11-17 18:03:40 error Couldn't read ZZMI/Mods/Ellen Maid/mod.ini: The file is in use by another process",
      ...written,
    ].join("\r\n"),
    report_ui_error: () => undefined,
    render_events: () => undefined,
    render_state: () => ({ on: on("render.log"), dir: "%APPDATA%\app.gachamod.desktop\logs\rendering", incidents: 0 }),
    feedback_send: async ({ feedback }) => {
      await demoWait(700);
      const f = feedback as { text?: string; screenshot?: string; fix?: number; facts?: unknown };
      if (!String(f.text ?? "").trim() && !f.screenshot && !f.fix && !f.facts) throw new Error("Write something first");
      return demoReport("feedback", String(f.text ?? "").split("\n")[0]);
    },
    // TESTING: reports, sandbox copies and the checklist (lib/api/report.ts `reports`, `sandbox`)
    reports_list: ({ n }) => demoReports.slice(0, Number(n) || 20),
    reports_dir: () => "%APPDATA%\\app.gachamod.desktop\\reports",
    report_save: async ({ words, extra }) => {
      await demoWait(300);
      const r = demoReport("testing", String(words ?? "") || "checklist");
      return { path: r.report, report: { summary: r.summary, kind: "testing", extra } };
    },
    sandbox_info: () => (location.hash.includes("sandbox") ? { root: "%TEMP%\\gachamod-sandboxes\\20261221-120000-fresh-all", data: "%TEMP%\\gachamod-sandboxes\\20261221-120000-fresh-all\\data" } : null),
    sandbox_managers: () => [
      { key: "jasm", name: "JASM", games: ["gi", "hsr", "zzz", "ww"] }, { key: "xxmi", name: "XXMI Launcher only", games: ["gi", "zzz"] },
      { key: "imm", name: "Inazuma Mod Manager", games: ["gi"] },
    ],
    sandbox_list: () => [...sandboxes],
    sandbox_start: async ({ kind, games, has, manager, from }) => {
      await demoWait(900);
      const gs = has === "nothing" ? [] : (games as string[]).length ? (games as string[]) : ["gi", "hsr", "zzz", "ww", "hi3", "ef", "sp", "nte"];
      const made = { root: `%TEMP%\\gachamod-sandboxes\\20261221-12${String(sandboxes.length).padStart(2, "0")}00-${String(kind)}-${gs[0] ?? "nothing"}`, kind, has: has ?? "xxmi", games: gs, manager: manager ?? null, from: from ?? null, mods: kind === "fresh" ? 0 : 42, made: Date.now() };
      sandboxes.unshift(made);
      return made;
    },
    sandbox_open: async () => { await demoWait(300); },
    sandbox_close: () => undefined,
    tests_get: () => checks,
    tests_set: ({ state: s }) => { checks = s; },
    admin_state: () => ({ elevated: false, always }),
    admin_set_always: ({ on: v }) => { always = !!v; return { elevated: false, always }; },
    shortcuts_state: () => linkState(),
    shortcuts_create: async ({ kind }) => { await demoWait(300); links[kind as "app" | "quickstart"] = true; return linkState(); },
    shortcuts_remove: ({ kind }) => { links[kind as "app" | "quickstart"] = false; return linkState(); },
    shortcuts_create_game: async ({ game }) => {
      await demoWait(300);
      if (!links.games.includes(String(game))) links.games.push(String(game));
      return linkState();
    },
    shortcuts_remove_game: ({ game }) => { links.games = links.games.filter((g) => g !== game); return linkState(); },
    shortcuts_follow: () => undefined,
    game_check_setup: async ({ game }) => {
      const g = demoDb.games.find((x) => x.id === game);
      if (!g) throw { kind: "invalid", message: `gachamod doesn't know the game ${String(game)}` };
      const info = await call<LiveInfo>("live_info", { game });
      const running = (await call<GameState[]>("games_list")).some((x) => x.id === game && x.running);
      return {
        game: g.id, name: g.name, importer: g.importer, viaXxmi: g.viaXxmi, loaderVersion: g.importerVersion ?? null, xxmiVersion: g.viaXxmi ? "0.9.3" : null,
        windowMode: g.viaXxmi ? "borderless" : null, running, gameAdmin: running ? g.id === "zzz" : null, appAdmin: false,
        foregroundCheck: "1", reloadKey: "no_modifiers VK_F10", liveGroups: info.groups.length,
        menuStyle: info.menu.style, menuKey: info.menu.key, menuPad: info.menu.pad,
      };
    },
    // the game "saves" a pick about five seconds after the check first asks for it, as the loader does
    game_check_saved: async ({ game, group }) => {
      const key = `${String(game)}/${String(group)}`;
      const first = asked.get(key) ?? Date.now();
      asked.set(key, first);
      const info = await call<LiveInfo>("live_info", { game });
      const active = info.groups.find((x) => x.group === Number(group))?.active ?? null;
      const now = Date.now();
      if (now - first < 5000) return { value: active === null ? null : 0, savedAt: now - 60_000 };
      asked.delete(key);
      return { value: active, savedAt: now };
    },
    // the player "presses the menu key" three seconds into the step
    game_check_menu: ({ since }) => (Date.now() - Number(since) > 3000 ? "window" : null),
    game_check_send: async () => { await demoWait(700); },
  });
}

const asked = new Map<string, number>();
/** What the window wrote to the log. */
const written: string[] = [];

// TESTING: what the demo's reports folder, sandboxes and checklist hold
let checks: unknown = null;
const sandboxes: Array<Record<string, unknown>> = [];
const demoReports: Array<{ path: string; id: string; kind: string; time: string; summary: string }> = [
  { path: "%APPDATA%\\app.gachamod.desktop\\reports\\20261221-101500-120-crash.json", id: "20261221-101500-120-crash", kind: "crash", time: "2026-12-21T10:15:00Z", summary: "crash 1.0.0 on exit crash: the run ended without quitting [1 error]" },
];
function demoReport(kind: string, first: string) {
  const d = new Date();
  const id = `${d.toISOString().replace(/[-:]/g, "").replace("T", "-").slice(0, 15)}-${String(d.getMilliseconds()).padStart(3, "0")}-${kind}`;
  const item = { path: `%APPDATA%\\app.gachamod.desktop\\reports\\${id}.json`, id, kind, time: d.toISOString(), summary: `${kind} demo on ${location.hash || "library"}: ${first.slice(0, 120)}` };
  demoReports.unshift(item);
  return { report: item.path, summary: item.summary };
}
