// Logs, crash reports, usage counts, feedback, starting as administrator and the desktop shortcuts (src-tauri
// commands/report.rs).
// Owner: SYSTEM area.
import { call, listen } from "../tauri";
import { EVENTS } from "./types";

export interface ReportState {
  usage: boolean;
  crashes: boolean;
  /** False in a build made without the PostHog key: the switches still work, nothing is sent. */
  configured: boolean;
  logsDir: string | null;
  /** The random id counts carry, or null while none was made. */
  installId: string | null;
}

export type FeedbackKind = "problem" | "idea" | "other";
export interface Feedback { kind: FeedbackKind; text: string; contact?: string; logs: boolean; screen?: string; game?: string; context?: ReportContext; screenshot?: string;
  /** A fix that doesn't work, by its id in the history: the report holds only that fix and the words. */
  fix?: number;
  /** The same for something in the menu over the game (screens/ingame/OverlayReport.tsx): only these facts and the words. */
  facts?: Record<string, unknown> }
/** What sending feedback left behind: the report in `<data>/reports`, kept whether or not it went. */
export interface FeedbackSent { report: string; summary: string }

/** What the window knows for a report (gacha-core reports.rs `Context`; lib/feedback.ts `reportContext`). */
export interface ReportContext {
  route: Record<string, unknown>;
  game?: string;
  lang?: string;
  window?: Record<string, unknown>;
  /** The window's last actions, oldest first. */
  steps: Array<{ at: string; what: string }>;
  errors: Array<{ at: string; source: string; message: string; stack?: string }>;
}
/** One report in `<data>/reports` (reports.rs). */
export interface ReportItem { path: string; id: string; kind: "feedback" | "crash" | "ui-error" | "testing"; time: string; summary: string }

/** This copy's sandbox (gacha-core sandbox.rs), or null for the real gachamod. */
export interface SandboxInfo { root: string; data: string }
/** A manager the fixtures can fake, and its games. */
export interface FixtureManager { key: string; name: string; games: string[] }
export type SandboxKind = "fresh" | "from" | "copy";
/** What the pretended PC of a fresh one has. */
export type SandboxHas = "nothing" | "games" | "xxmi";
/** A sandbox folder and what it was made from. */
export interface SandboxMade { root: string; kind: SandboxKind; has: SandboxHas; games: string[]; manager?: string | null; from?: string | null; mods: number; made: number }

let contextOf: (() => ReportContext) | null = null;
/** What every report from the window carries (lib/feedback.ts sets it once). */
export function provideReportContext(f: () => ReportContext) { contextOf = f; }
const context = (): ReportContext | undefined => { try { return contextOf?.(); } catch { return undefined; } };

/** One usage event: a name the backend knows and a few short plain values (telemetry.rs drops anything else). */
export interface UsageEvent {
  name: "screen" | "click" | "setting" | "input" | "used" | "game launched" | "download queued" | "mods toggled" | "profile switched"
    | "profile made" | "extension installed";
  props: Record<string, string | number | boolean>;
}

export interface AdminState { elevated: boolean; always: boolean }

/** The rendering log (src-tauri render.rs): its folder and how many incident files it holds. */
export interface RenderState { on: boolean; dir: string | null; incidents: number }

/** What gachamod reads about a game's setup by itself (gacha-core gamecheck.rs). */
export interface CheckSetup {
  game: string;
  name: string;
  /** The loader: an XXMI importer code ("ZZMI") or "3DMigoto". */
  importer: string;
  viaXxmi: boolean;
  loaderVersion: string | null;
  xxmiVersion: string | null;
  windowMode: string | null;
  running: boolean;
  /** Null while the game isn't running. */
  gameAdmin: boolean | null;
  appAdmin: boolean;
  /** d3dx.ini check_foreground_window: "1" reads keys only while the game is in front. */
  foregroundCheck: string | null;
  reloadKey: string | null;
  liveGroups: number;
  menuStyle: "window" | "game" | "off";
  menuKey: string;
  menuPad: boolean;
}
/** What the game last saved for a live group, and when (ms since 1970). */
export interface SavedPick { value: number | null; savedAt: number | null }
/** Each step's answer and what gachamod saw, as short plain values. */
export type CheckSteps = Record<string, string | number | boolean>;
export interface CheckReport { game: string; steps: CheckSteps; notes?: string; contact?: string; logs: boolean }

export const gameCheck = {
  setup: (game: string) => call<CheckSetup>("game_check_setup", { game }),
  saved: (game: string, group: number) => call<SavedPick>("game_check_saved", { game, group }),
  /** "window" or "drawn" when gachamod opened the skin menu since `since`; null when it didn't (or the game took the key). */
  menu: (game: string, since: number) => call<string | null>("game_check_menu", { game, since }),
  send: (report: CheckReport) => call<void>("game_check_send", { report }),
};

export const report = {
  state: () => call<ReportState>("report_state"),
  set: (p: { usage?: boolean; crashes?: boolean }) => call<ReportState>("report_set", p),
  /** Forget the install id; the next count gets a new one. */
  resetId: () => call<ReportState>("report_reset_id"),
  events: (events: UsageEvent[]) => call<void>("telemetry_events", { events }),
  /** Saved as a report, then sent. The window's context goes with it. */
  feedback: (feedback: Feedback) => call<FeedbackSent>("feedback_send", { feedback: { context: context(), ...feedback } }),
  log: (lines: Array<{ level: "info" | "warn" | "error"; text: string }>) => call<void>("log_write", { lines }),
  uiError: (message: string, stack: string) => call<void>("report_ui_error", { message, stack, context: context() }),
  /** The end of gachamod.log, at most `max` bytes. */
  logTail: (max = 200_000) => call<string>("log_tail", { max }),
  /** Each line as the backend writes it to gachamod.log. */
  onLog: (cb: (l: { level: "info" | "warn" | "error"; text: string }) => void) => listen<{ level: "info" | "warn" | "error"; text: string }>(EVENTS.appLog, cb),
};

/** Reports for an AI reader in `<data>/reports` (gacha-core reports.rs). */
export const reports = {
  /** The newest `n`, newest first. */
  list: (n = 20) => call<ReportItem[]>("reports_list", { n }),
  dir: () => call<string | null>("reports_dir"),
  /** A Testing page report: the checklist goes in `extra`. */
  save: (words: string | undefined, extra: unknown) => call<{ path: string; report: Record<string, unknown> }>("report_save", { words, context: context(), extra }),
};

/** Sandbox copies of gachamod for testing (gacha-core sandbox.rs) and the Testing page's checklist. */
export const sandbox = {
  info: () => call<SandboxInfo | null>("sandbox_info"),
  managers: () => call<FixtureManager[]>("sandbox_managers"),
  list: () => call<SandboxMade[]>("sandbox_list"),
  /** Make a sandbox and start a copy of gachamod in it. */
  start: (kind: SandboxKind, games: string[], opts: { has?: SandboxHas; manager?: string; from?: string } = {}) => call<SandboxMade>("sandbox_start", { kind, games, ...opts }),
  /** Start a copy in a sandbox made before. */
  open: (root: string) => call<void>("sandbox_open", { root }),
  /** Quit this sandbox copy. */
  close: () => call<void>("sandbox_close"),
  checks: () => call<unknown>("tests_get"),
  setChecks: (state: unknown) => call<void>("tests_set", { state }),
};

export const rendering = {
  state: () => call<RenderState>("render_state"),
};

export const admin = {
  state: () => call<AdminState>("admin_state"),
  /** Start as administrator every time, from the next start. */
  setAlways: (on: boolean) => call<AdminState>("admin_set_always", { on }),
  /** Close and open again as administrator. Windows asks first; false when the player said no there. */
  restart: () => call<boolean>("app_restart_admin"),
};

/** The desktop shortcuts: gachamod, quickstart (gachamod://play, screens/home/quickstart.ts) and a quickstart for one
 *  game (gachamod://play/zzz). */
export type ShortcutKind = "app" | "quickstart";
export interface ShortcutState { app: boolean; quickstart: boolean; /** Games with a quickstart of their own. */ games: string[] }

export const shortcuts = {
  state: () => call<ShortcutState>("shortcuts_state"),
  /** Make it on the desktop, over one that's there. */
  create: (kind: ShortcutKind) => call<ShortcutState>("shortcuts_create", { kind }),
  remove: (kind: ShortcutKind) => call<ShortcutState>("shortcuts_remove", { kind }),
  createGame: (game: string) => call<ShortcutState>("shortcuts_create_game", { game }),
  removeGame: (game: string) => call<ShortcutState>("shortcuts_remove_game", { game }),
  /** The quickstart shortcut now starts `game`, so its icon becomes that game's. */
  follow: (game: string) => call<void>("shortcuts_follow", { game }),
};
