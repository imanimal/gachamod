// Changes a running game hasn't loaded yet, and "Reload mods in game". Turning mods on and off is live; a change that
// needs the game's reload key (a fix, an ini edit, a mod the game didn't load) never takes the game's window, and gachamod
// doesn't press the key for it: the title bar shows one steady line (shell/ReloadWaiting.tsx). Only what the player did in
// the menu over the game, or asked to see there, reloads by itself ("Reload automatically", on unless turned off). The
// player reloads with the game's key, or asks gachamod to: the shortcut
// (F10 in gachamod's window unless changed in Settings, Hotkeys), View + X on a controller, the palette, or the line.
// Opt-in: "Reload the game after each change" (Settings, Mods) brings the game forward for it. Backend: gacha-core devtools.rs. Owner: SYSTEM area.
import { useSyncExternalStore } from "react";
import { dev, errorText, queue, type GameId, type GameState } from "./api";
import { allGames, currentGame, reloadKeyOf, useGames } from "./store";
import { loadInstallsPref, pref, reloadShortcutPref } from "./prefs";
import { registerCommands } from "./search";
import { english, t } from "./i18n";
import { gameName, loadsItself } from "./games";
import { runningOf } from "./running";
import { isMenuWindow } from "./tauri";
import { toast, type ToastAction, type ToastTick } from "../ui/toast";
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

/** It runs without its mods: a reload brings nothing in, only a new start does (the place under the run button says so). */
const isBare = (g: GameState) => !!runningOf(g)?.without;
/** Not in the menu over the game: that window goes away with the game, and nothing would start it again. */
const restart = (id: GameId, label = t("Restart with mods")): ToastAction | undefined => isMenuWindow() ? undefined : ({ label, run: async () => { await (await import("../screens/home/PlayButton")).restartWithMods(id); } });

/** The running games with changes they haven't loaded, the current game first. */
export function useReloadWaiting(): GameState[] {
  const set = useSyncExternalStore(sub, () => waiting);
  const games = useGames();
  const cur = currentGame()?.id;
  return games.filter((g) => g.running && set.has(g.id) && !isBare(g)).sort((a, b) => Number(b.id === cur) - Number(a.id === cur));
}

/** What a running game still needs before it shows the changes made to its mods: "reload" (its reload key, or `reloadInGame`), "restart" (it
 *  reads mods when it starts), null: nothing, or it's closed. */
export function needsReload(id: GameId): "reload" | "restart" | null {
  start();
  return waiting.has(id) && allGames().some((g) => g.id === id && g.running && !isBare(g)) ? (loadsItself(id) ? "restart" : "reload") : null;
}
export function useNeedsReload(id: GameId) { useGames(); useSyncExternalStore(sub, () => waiting); return needsReload(id); }

/** For the end of a message about mods that changed while the game runs: what shows them, with the button for it where gachamod can do that.
 *  null: the game is closed, or shows them already. `tick`: "Always load". With it on they are on their way by themselves.
 *  `other`: another window's install, which loads it too: only the words. "new" is a mod that window turns on. */
export async function stillNeeds(id: GameId, many = false, other?: "new" | "files"): Promise<{ say: (text: string) => string; act?: ToastAction; tick?: ToastTick } | null> {
  const g = allGames().find((x) => x.id === id), now = runningOf(g);
  if (!g || !now) return null;
  const bare = (text: string) => ({ text: text.replace(/[.。]$/, "") });
  if (now.without) return { say: (text) => t("{text}. {game} runs without mods right now", { ...bare(text), game: gameName(g) }), act: now.without === "old" ? undefined : restart(id) };
  // asked now: the word that something waits can come after the change is done
  if (!(await dev.reloadWaiting().catch(() => [] as GameId[])).includes(id)) return null;
  if (loadsItself(g)) return { say: (text) => t("{text}. Shows when the game starts again", bare(text)), act: restart(id, t("Close it and play")) };
  const key = reloadKeyOf(id);
  const tick: ToastTick | undefined = now.keysBlocked ? undefined : { label: t("Always load"), pref: loadInstallsPref,
    title: t("Loads mods you install into the running game without asking, once all downloads are done. The game comes to the front for it"),
    change: (on) => { void loadInstallsPref.set(on, on ? t("Installed mods load in the running game right away") : t("Installed mods wait until you load them")); if (on) loadOnceDone(id); } };
  // in the open menu over the game a change loads by itself ("Reload automatically"), and an install is one
  const itself = !!tick && other !== "files" && isMenuWindow() && document.hasFocus() && autoReloadPref(id).get();
  if (tick && (itself || loadInstallsPref.get())) {
    // (new files of a mod that is on already wait for this, and what loads twice is one load: devtools.rs `RELOADING`)
    if (!other) loadOnceDone(id);
    return { say: (text) => (many ? t("{text}. Loading them in the game", bare(text)) : t("{text}. Loading it in the game", bare(text))), tick };
  }
  return { tick, say: (text) => (many ? t("{text}. Press {key} in the game to load them", { ...bare(text), key }) : t("{text}. Press {key} in the game to load it", { ...bare(text), key })),
    // (the game runs as administrator: as one gachamod can press the key too)
    act: now.keysBlocked ? { label: t("Restart as administrator"), run: async () => { (await import("./elevation")).restartAsAdmin(); } } : { label: many ? t("Load them now") : t("Load it now"), run: () => reloadInGame(g) } };
}

const due = new Map<GameId, number>();
/** Load what was installed into the running game: once for all of them, when no download or install of that game is under way any more. */
export function loadOnceDone(id: GameId) {
  const again = (ms: number) => { window.clearTimeout(due.get(id)); due.set(id, window.setTimeout(() => void look(), ms)); };
  const look = async () => {
    due.delete(id);
    // the game closed, or it has them: nothing to do. Asked now: a window that shows no waiting line hasn't heard of any
    const g = allGames().find((x) => x.id === id);
    if (!g?.running || isBare(g) || loadsItself(g) || !(await dev.reloadWaiting().catch(() => [] as GameId[])).includes(id)) return;
    const items = (await queue.get().catch(() => null))?.items ?? [];
    const coming = items.some((i) => i.req.game === id && (i.state === "downloading" || i.state === "installing" || (i.state === "waiting" && !i.paused && !i.offline)));
    if (coming || busy) { again(1000); return; }
    await reloadInGame(allGames().find((g) => g.id === id));
  };
  again(1200);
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

/** The title bar's steady line for a game with changes waiting: what loads them. Short, so it's whole in the smallest window. */
export function waitingLine(auto: boolean, key: string): string {
  return auto ? t("Loads once you're back") : t("Press {key} in the game", { key });
}

// ── reloading ──

/** The game a reload goes to: the current game when it runs and has changes waiting, else any game with changes
 *  waiting, else the current game or another one that runs. */
function target(): GameState | null {
  start();
  const every = allGames().filter((g) => g.running), live = every.filter((g) => !loadsItself(g) && !isBare(g)), running = live.length ? live : every;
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
  if (isBare(g)) { toast(t("Running without mods"), "info", runningOf(g)?.without === "old" ? undefined : restart(g.id)); return; }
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
  if (!allGames().some((g) => g.running && !loadsItself(g) && !isBare(g))) return [];
  const title = t("Reload mods in game");
  const g = target();
  return [{
    id: "act:reload-in-game", title, section: "Actions", icon: "refresh", priority: 6,
    keywords: `${english(title) === title ? "" : english(title)} reload refresh f10 load apply changes game front focus switch back`,
    hint: reloadShortcutPref.get() || undefined, where: g ? gameName(g) : undefined, run: () => void reloadInGame(),
  }];
});
