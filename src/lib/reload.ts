// Changes a running game hasn't loaded yet, and "Reload mods in game". Turning mods on and off is live; a change that
// needs the game's reload key (a fix, an ini edit, a mod the game didn't load) never takes the game's window, and gachamod
// doesn't press the key for it: the title bar shows one steady line (shell/ReloadWaiting.tsx). Only what the player did in
// the menu over the game, or asked to see there, reloads by itself ("Reload automatically", on unless turned off). The
// player reloads with the game's key, or asks gachamod to: the shortcut
// (F10 in gachamod's window unless changed in Settings, Hotkeys), View + X on a controller, the palette, or the line.
// Opt-in: "Reload the game after each change" (Settings, Mods) brings the game forward for it. Backend: gacha-core devtools.rs. Owner: SYSTEM area.
import { useSyncExternalStore } from "react";
import { dev, errorText, type GameId, type GameState } from "./api";
import { allGames, currentGame, useGames } from "./store";
import { pref, reloadShortcutPref } from "./prefs";
import { registerCommands } from "./search";
import { english, t } from "./i18n";
import { gameName } from "./games";
import { toast } from "../ui/toast";
import { pressNow, stillOn, type Job } from "./clickWait";

// ── which running games have changes waiting ──

let waiting = new Set<GameId>();
const subs = new Set<() => void>();
let started = false;
const put = (next: Set<GameId>) => { waiting = next; subs.forEach((f) => f()); };
/** Read on first use, not at import time (the demo backend registers itself after the modules load). */
function start() {
  if (started) return;
  started = true;
  void dev.onReloadWaiting(({ game, waiting: w }) => {
    if (w === waiting.has(game)) return;
    const next = new Set(waiting);
    if (w) next.add(game); else next.delete(game);
    put(next);
  });
  dev.reloadWaiting().then((list) => { const next = new Set(waiting); for (const g of list) next.add(g); put(next); }).catch(() => {});
}
const sub = (f: () => void) => { start(); subs.add(f); return () => { subs.delete(f); }; };

/** The running games with changes they haven't loaded, the current game first. */
export function useReloadWaiting(): GameState[] {
  const set = useSyncExternalStore(sub, () => waiting);
  const games = useGames();
  const cur = currentGame()?.id;
  return games.filter((g) => g.running && set.has(g.id)).sort((a, b) => Number(b.id === cur) - Number(a.id === cur));
}

/** The saved "<game>.autoReload": only "0" is off. Installs that never changed it (nothing saved) get the default, on. */
export const autoReloadOf = (raw: string): boolean => raw !== "0";

/** A game's "Reload automatically": gachamod presses the reload key after a change made in the menu over the game, when the
 *  change needs it. On unless the player turned it off. The same setting in that menu,
 *  on Settings' Mods and In game pages and in Files and logs. */
export const autoReloadPref = (game: GameId) =>
  pref<boolean>(`${game}.autoReload`, true, autoReloadOf, (v) => (v ? "1" : "0"));

/** A game's "Load only skins you'll switch to soon" ("<game>.livePreload" = "soon", gacha-core live.rs `PRELOAD`):
 *  the game loads the mods on now, favourites, profile members and the on-screen and recent characters' skins, and
 *  any other skin loads when picked, after one reload the app asks for. Off by default (every skin stays loaded). */
export const preloadSoonPref = (game: GameId) =>
  pref<boolean>(`${game}.livePreload`, false, (r) => r === "soon", (v) => (v ? "soon" : "all"));

/** The title bar's steady line for a game with changes waiting: what loads them. */
export function waitingLine(auto: boolean, key: string): string {
  return auto ? t("Changes load when you go back to the game") : t("Press {key} in game to load the change", { key });
}

// ── reloading ──

/** The game a reload goes to: the current game when it runs and has changes waiting, else any game with changes
 *  waiting, else the current game or another one that runs. */
function target(): GameState | null {
  start();
  const running = allGames().filter((g) => g.running);
  const cur = currentGame();
  return running.find((g) => g.id === cur?.id && waiting.has(g.id)) ?? running.find((g) => waiting.has(g.id))
    ?? (cur?.running ? cur : null) ?? running[0] ?? null;
}

let busy = false;
let busyFor: Job | null = null;
/** Bring the game to the front and load what changed: held live skins by keys, changed files by the game's reload key. */
export async function reloadInGame(game?: GameState | null) {
  const g = game ?? target();
  if (!g?.running) { toast(t("No game is running")); return; }
  if (busy) { stillOn(busyFor); return; }
  busy = true;
  busyFor = pressNow();
  try { await dev.reload(g.id); } catch (e) { toast(errorText(e), true); } finally { busy = false; }
}

// ── the shortcut ──

const NAMED: Record<string, string> = {
  ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right",
  Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown", Insert: "Insert", Delete: "Delete", Space: "Space",
};

/** A key press as a combo ("Ctrl+Alt+R", "F10"), in the format HotkeyField saves. Null for a key no shortcut uses. */
function comboOf(e: KeyboardEvent): string | null {
  let m: RegExpMatchArray | null;
  let key: string | null = null;
  if ((m = e.code.match(/^Key([A-Z])$/))) key = m[1]!;
  else if ((m = e.code.match(/^Digit(\d)$/))) key = m[1]!;
  else if ((m = e.code.match(/^Numpad(\d)$/))) key = `Num${m[1]}`;
  else if (/^F([1-9]|1\d|2[0-4])$/.test(e.code)) key = e.code;
  else key = NAMED[e.code] ?? null;
  if (!key) return null;
  return [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Win", key].filter(Boolean).join("+");
}

/** The key press is the "Reload mods in game" shortcut. */
export function isReloadKey(e: KeyboardEvent): boolean {
  const k = reloadShortcutPref.get();
  return !!k && comboOf(e)?.toLowerCase() === k.toLowerCase();
}

// ── the palette ──

registerCommands("system.reload", () => {
  if (!allGames().some((g) => g.running)) return [];
  const title = t("Reload mods in game");
  const g = target();
  return [{
    id: "act:reload-in-game", title, section: "Actions", icon: "refresh", priority: 6,
    keywords: `${english(title) === title ? "" : english(title)} reload refresh f10 load apply changes game front focus switch back`,
    hint: reloadShortcutPref.get() || undefined, where: g ? gameName(g) : undefined, run: () => void reloadInGame(),
  }];
});
