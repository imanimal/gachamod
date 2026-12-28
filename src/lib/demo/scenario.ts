// What the demo pretends is on the PC, set from the console (dev/console) and kept in the browser's
// storage so a reload keeps it. Demo handlers read it; nothing here runs in the app. Owner: skeleton.
import { demoEmit } from "../tauri";

/** A line the demo backend "writes to gachamod.log", so the console shows what a move did. */
export const demoLog = (text: string, level: "info" | "warn" | "error" = "info") => demoEmit("app-log", { level, text });

export interface Scenario {
  /** Integrated Mod Manager has mods for Zenless and Genshin. */
  imm: boolean;
  /** No Reload Mod Manager has mods for Zenless. */
  nrmm: boolean;
  /** XX Mod Manager and WZMM (Zenless), JASM and GIMM (Genshin) are found. */
  others: boolean;
  /** GIMM is open, so bringing its mods in waits for it to close. */
  running: boolean;
  /** Splitting a merged mod is refused with a reason. */
  blockedSplit: boolean;
  /** The new problem checks show on some mods (second copy of a library, missing library, FPS cost). */
  newChecks: boolean;
  /** Honkai Impact 3rd is installed, with its seeded mods. */
  hi3: boolean;
  /** Silver Palace is installed, with its seeded mods. */
  sp: boolean;
  /** Neverness to Everness is installed, with its seeded mods. */
  nte: boolean;
  /** Both of those have mods with a program or a Lua script on, which wait for their loader (demo/code.ts). */
  code: boolean;
}

/** `?first=<name>` in the address: a new player's PC, to try the first start (screens/first).
 *  one: one game, XXMI Launcher without its loader. noxxmi: one game, no XXMI Launcher. several: four games, two of them
 *  ready. ready: one game with everything. managers: two ready games and other managers with mods. fail: like noxxmi, and
 *  the first download breaks off. loader: two games, no XXMI Launcher and no manager, and mods in three loaders unpacked by hand. none: XXMI Launcher and no game. nothing: neither, and GameBanana doesn't answer.
 *  `&game=sp` says which game "one", "noxxmi", "ready", "managers", "loader" and "fail" have. `&picked=zzz,gi`: what gachamod setup handed over. `gmDemoPlay("zzz")` starts a
 *  game that isn't known, which gives it away. */
export type FirstScenario = "one" | "noxxmi" | "several" | "ready" | "managers" | "loader" | "fail" | "none" | "nothing";
const asked = typeof location === "undefined" ? null : new URLSearchParams(location.search);
export const firstScenario = (asked?.get("first") ?? (asked?.has("fresh") ? "several" : null)) as FirstScenario | null;
export const firstGame = asked?.get("game") ?? "zzz";
/** A game was named, so "managers" has only that one. */
export const firstNamed = !!asked?.has("game");
export const firstPicked = asked?.get("picked")?.split(",").filter(Boolean) ?? [];

/** `?placed` in the address: mods whose files go somewhere else than Mods, downloads that didn't go in, and mods put into the game's
 *  folder by hand. */
export const placedScene = !!asked?.has("placed");

/** `?offline` in the address: the connection goes while the first downloads run, and Retry brings it back. `?left`: downloads from the
 *  last time go on. `?rows`: a download in every state, none of which moves. */
export const offlineScene = !!asked?.has("offline");
export const leftScene = !!asked?.has("left");
export const rowsScene = !!asked?.has("rows");

const KEY = "gm.demo.scenario";
const DEFAULTS: Scenario = { imm: true, nrmm: true, others: true, running: false, blockedSplit: false, newChecks: true, hi3: false, sp: false, nte: false, code: false };

function read(): Scenario {
  try { return { ...DEFAULTS, ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Scenario>) }; } catch { return { ...DEFAULTS }; }
}

let now: Scenario = firstScenario && firstScenario !== "managers" ? { ...read(), imm: false, nrmm: false, others: false } : read();
const subs = new Set<() => void>();

export const scenario = (): Scenario => now;
export function setScenario(patch: Partial<Scenario>) {
  now = { ...now, ...patch };
  try { localStorage.setItem(KEY, JSON.stringify(now)); } catch { /* storage blocked: lasts until reload */ }
  subs.forEach((f) => f());
}
export function onScenario(f: () => void): () => void { subs.add(f); return () => { subs.delete(f); }; }

/** Moves already done in this page load, so "Put the managers back" can offer them again. */
const resets = new Set<() => void>();
export function onDemoReset(f: () => void) { resets.add(f); }
export function resetMoves() { resets.forEach((f) => f()); }
