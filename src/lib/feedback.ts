// Whether the feedback form is open and what it starts with (screens/settings/Feedback.tsx draws it), and whether
// Test the in-game menu is (GameCheck.tsx). Here so the kit's error screen and the Help menu can open them. Also what
// every report carries from the window (gacha-core reports.rs): the last 50 things done here, timed, and the errors
// seen, for an AI to read. Owner: SYSTEM area (testing).
import { useSyncExternalStore } from "react";
import { provideReportContext, type FeedbackKind, type ReportContext } from "./api/report";
import { errorKind, errorText } from "./api/types";
import { onCallDone } from "./tauri";
import { harmless } from "./telemetry";
import { currentGame, currentRoute, onRoute } from "./store";
import { onToastShown } from "../ui/toast";

export interface FeedbackStart { kind: FeedbackKind; text: string }
let start: FeedbackStart | null = null;
const subs = new Set<() => void>();
const set = (s: FeedbackStart | null) => { start = s; subs.forEach((f) => f()); };

/** Open the feedback form, filled in when there's something to start from (a screen's error). */
export function openFeedback(prefill: Partial<FeedbackStart> = {}) { set({ kind: prefill.kind ?? "problem", text: prefill.text ?? "" }); }
export function closeFeedback() { set(null); }
const sub = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
export const useFeedbackStart = () => useSyncExternalStore(sub, () => start);

// Test the in-game menu (screens/settings/GameCheck.tsx): open for the game picked in the sidebar. It offers itself
// only with tester options on, in a game whose menu isn't confirmed (ingame/data.ts menuTestShown).
let checking = false;
export function openGameCheck() { checking = true; subs.forEach((f) => f()); }
export function closeGameCheck() { checking = false; subs.forEach((f) => f()); }
export const useGameCheckOpen = () => useSyncExternalStore(sub, () => checking);

// ── what reports carry from the window ──

const STEPS = 50;
const steps: ReportContext["steps"] = [];
const errors: ReportContext["errors"] = [];
/** Calls that run on their own all the time, which would push what the person did out of the list. */
const QUIET = new Set(["telemetry_events", "log_write", "log_tail", "report_ui_error", "render_events", "render_state", "settings_get", "report_state",
  "admin_state", "game_check_saved", "game_check_menu", "dev_reload_waiting", "queue_get", "games_list", "save_look", "reports_list", "tests_get"]);

/** Calls noted without their arguments: an extension's requests and saved values can hold its keys and sign-ins, and an
 *  answer that makes one is the player's own work. */
const BARE = new Set(["extensions_fetch", "extensions_storage_set", "extensions_look", "extensions_make"]);

const now = () => new Date().toISOString();
function step(what: string) {
  steps.push({ at: now(), what: what.slice(0, 300) });
  if (steps.length > STEPS) steps.splice(0, steps.length - STEPS);
}
function error(source: string, message: string, stack?: string) {
  errors.push({ at: now(), source, message: message.slice(0, 2000), ...(stack ? { stack: stack.slice(0, 6000) } : {}) });
  if (errors.length > 20) errors.splice(0, errors.length - 20);
}

/** A short JSON of a call's arguments: ids and numbers as they are, long text cut, and links without what follows the
 *  question mark, where a sign-in or a signed download keeps its token. */
export function brief(args: Record<string, unknown>): string {
  try {
    const bare = (v: string) => v.replace(/(https?:\/\/[^\s?"']*)\?[^\s"']+/gi, "$1?…");
    const s = JSON.stringify(args, (_k, v: unknown) => (typeof v === "string" ? (bare(v).length > 80 ? `${bare(v).slice(0, 80)}…` : bare(v)) : Array.isArray(v) && v.length > 12 ? [...v.slice(0, 12), `+${v.length - 12}`] : v));
    return s === "{}" ? "" : ` ${s.slice(0, 200)}`;
  } catch { return ""; }
}

/** What a clicked control is: its kind, its name and where it sits. */
function describe(el: Element): string {
  const tag = el.getAttribute("role") ?? el.tagName.toLowerCase();
  const name = (el.getAttribute("aria-label") ?? el.textContent ?? el.getAttribute("title") ?? "").replace(/\s+/g, " ").trim().slice(0, 60);
  const t = el.getAttribute("data-t");
  const box = el.closest("[role='dialog'], .ctx, .popover, .titlebar, .side, .view");
  // the window that asks before pairing has the member id in its title
  const inBox = box ? ` in ${(box.getAttribute("aria-label") ?? box.querySelector("h2, h1")?.textContent?.trim().slice(0, 40) ?? box.className.split(" ")[0]!).replace(/\d{5,}/g, "#")}` : "";
  return `${tag} "${name}"${t ? ` [${t}]` : ""}${inBox}`;
}

let installed = false;
/** Start noting what happens in this window (once). */
export function installReportContext() {
  if (installed || typeof window === "undefined") return;
  installed = true;
  const page = () => { const r = currentRoute(); step(`page ${JSON.stringify(r)}${currentGame() ? ` in ${currentGame()!.id}` : ""}`); };
  page();
  onRoute(page);
  document.addEventListener("click", (e) => {
    const el = (e.target as Element | null)?.closest?.("button, a, [role='menuitem'], [role='tab'], [role='option'], input, select, summary, [data-t]");
    if (el) step(`click ${describe(el)}`);
  }, true);
  document.addEventListener("contextmenu", (e) => {
    const el = (e.target as Element | null)?.closest?.("[data-t], button, a, .card, [role='row'], [role='option']");
    step(`right-click ${el ? describe(el) : (e.target as Element).tagName.toLowerCase()}`);
  }, true);
  window.addEventListener("keydown", (e) => {
    const special = e.ctrlKey || e.altKey || e.metaKey || /^(Escape|Enter|Delete|F\d+|Tab)$/.test(e.key);
    if (!special || ["Control", "Alt", "Shift", "Meta"].includes(e.key)) return;
    const typing = (e.target as Element | null)?.closest?.("input, textarea, [contenteditable='true']");
    if (typing && !e.ctrlKey && !e.altKey && e.key !== "Escape" && e.key !== "Enter") return;
    step(`key ${[e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.key].filter(Boolean).join("+")}`);
  }, true);
  onCallDone((c) => {
    if (QUIET.has(c.cmd)) return;
    step(`call ${c.cmd}${BARE.has(c.cmd) ? "" : brief(c.args)} ${c.ok ? "ok" : "failed"} ${Math.round(c.ms)}ms`);
    if (!c.ok) error(`call ${c.cmd}`, `${errorKind(c.error)}: ${errorText(c.error)}`);
  });
  onToastShown((_text, en, bad) => { step(`toast${bad ? " (error)" : ""} "${en.slice(0, 160)}"`); if (bad) error("toast", en); });
  window.addEventListener("error", (e) => { if (!harmless(e.message)) error("window", String(e.message), e.error instanceof Error ? e.error.stack : undefined); });
  window.addEventListener("unhandledrejection", (e) => {
    const r = e.reason as unknown;
    error("unhandled", r instanceof Error ? r.message : errorText(r), r instanceof Error ? r.stack : undefined);
  });
  provideReportContext(reportContext);
}

/** Everything a report takes from the window right now. */
export function reportContext(): ReportContext {
  const root = document.documentElement;
  return {
    route: { ...currentRoute() } as Record<string, unknown>,
    game: currentGame()?.id,
    lang: root.lang,
    window: { width: window.innerWidth, height: window.innerHeight, scale: window.devicePixelRatio, theme: root.dataset.theme, density: root.dataset.density, dialog: document.querySelector("[role='dialog'] h2")?.textContent ?? null },
    steps: [...steps],
    errors: [...errors],
  };
}
