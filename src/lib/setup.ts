// Getting games ready for mods without picking folders: one click installs XXMI Launcher and each game's mod loader
// (gacha-core xxmi_setup.rs), and while a game is still missing its Mods folder the app looks again by itself when the
// window comes back to the front. Every place that offers setup uses this: the first start, Settings, Games, and a
// download that had nowhere to go. Owner: SYSTEM area.
import { useSyncExternalStore } from "react";
import { dialogs, errorEnglish, errorText, games as gamesApi, xxmi, type GameId, type GameState, type SetupProgress } from "./api";
import { allGames, go, setGames } from "./store";
import { held } from "./tauri";
import { toast } from "../ui/toast";
import { gameName, loadsItself } from "./games";
import { t, tn } from "./i18n";

export interface SetupState {
  running: boolean;
  /** What the install is doing now. */
  step: SetupProgress | null;
  /** When it started, for the wait's timer. */
  since: number;
  error: string | null;
}

let state: SetupState = { running: false, step: null, since: 0, error: null };
const subs = new Set<() => void>();
const put = (patch: Partial<SetupState>) => { state = { ...state, ...patch }; subs.forEach((f) => f()); };
/** Why the last install failed, or null. */
export const setupError = () => state.error;
export const settingUp = () => state.running;
export const useSetup = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => state);

let wired = false;
function wire() {
  if (wired) return;
  wired = true;
  void xxmi.onSetup((p) => { if (state.running) put({ step: p }); }).catch(() => {});
}

/** The game has a Mods folder that is on disk. A saved one that went missing (a drive not plugged in) counts as none. */
export const hasMods = (g: GameState | undefined) => !!g?.modsDir && !g.modsMissing;

/** XXMI Launcher can give this game a mod loader: the game is on this PC and has no Mods folder yet. */
export const canInstallLoader = (g: GameState) => g.xxmi && !hasMods(g) && (g.installed || !!g.gameDir);

/** Install XXMI Launcher and the mod loaders of `ids` (every XXMI game found on this PC when left out). Resolves with
 *  the games after, or null when it failed (the error is toasted with Try again). `quiet`: no toasts, for the places that
 *  show how it goes themselves (the first start, the sheet of lib/needs.ts). */
export async function installLoaders(ids?: GameId[], quiet = false): Promise<GameState[] | null> {
  if (state.running) return null;
  wire();
  const before = new Set(allGames().filter(hasMods).map((g) => g.id));
  put({ running: true, step: null, since: Date.now(), error: null });
  try {
    const list = await xxmi.install(ids);
    setGames(list);
    put({ running: false, step: null });
    if (quiet) return list;
    // asked for by name (Install again after something removed the launcher): that game counts, ready before or not
    const ready = list.filter((g) => hasMods(g) && (ids?.length ? ids.includes(g.id) : !before.has(g.id)));
    toast(ready.length === 1 ? t("The game is ready for mods")
      : ready.length ? tn(ready.length, "{n} game is ready for mods", "{n} games are ready for mods")
      : t("XXMI Launcher is installed, ready for games you install later"), false,
      // nothing to play with yet: the next step is a first mod
      ready.length && ready.every((g) => !g.modCount) ? { label: t("Browse mods"), run: () => go("browse") } : undefined);
    return list;
  } catch (e) {
    const msg = errorText(e);
    put({ running: false, step: null, error: msg });
    if (!quiet) toast(t("Couldn't install the mod loaders: {error}", { error: msg }), true, { label: t("Try again"), run: () => void installLoaders(ids) });
    return null;
  }
}

let lastCheck = 0;
let checking: Promise<GameState[]> | null = null;

/** One look at a time: a second caller shares the one running. Rejects when the games can't be read. The list is
 *  set only when it changed, so a look that found the same games redraws nothing. An empty list is always set: a
 *  read that works after a failed start clears the start's error (App.tsx). */
function look(): Promise<GameState[]> {
  if (!checking) {
    lastCheck = Date.now();
    checking = gamesApi.detect().then((list) => {
      const prev = allGames();
      if (!prev.length || JSON.stringify(prev) !== JSON.stringify(list)) setGames(list);
      return list;
    }).finally(() => { checking = null; });
  }
  return checking;
}

/** Look for games again (XXMI, launchers, Steam). Quiet: at most every 15 seconds unless `force`. Null when it didn't
 *  look (a mod loader install runs, or it looked moments ago) or the look failed; lookAgain() tells those apart. */
export function recheck(force = false): Promise<GameState[] | null> {
  if (state.running) return Promise.resolve(null);
  if (!checking && !force && Date.now() - lastCheck < 15_000) return Promise.resolve(null);
  return look().catch(() => null);
}

/** What a look someone asked for found: the games, why it couldn't read them, or `installing` while a mod loader
 *  install runs (that install looks for the games itself when it's done). */
export type Looked = { games: GameState[] } | { error: string } | { installing: true };

/** Look for games because someone asked ("Detect again", "Look again"), so a failure or a running install is never
 *  read as "found nothing". The list is set even when nothing changed, unless `quiet` (a look nobody clicked). */
export async function lookAgain(quiet = false): Promise<Looked> {
  if (state.running) return { installing: true };
  try {
    const list = await look();
    if (!quiet && allGames() !== list) setGames(list);
    return { games: list };
  } catch (e) { return { error: errorText(e) }; }
}

/** What a look that couldn't happen says, for a toast. */
export const lookedText = (r: { error: string } | { installing: true }) => ("error" in r
  ? t("Couldn't look for games: {error}", { error: r.error })
  : t("The mod loaders are still installing. Games show up when that's done"));

/** Something to look for: no game has a Mods folder, or a game in the sidebar has none. */
const missing = () => { const l = allGames(); return !l.some(hasMods) || l.some((g) => g.shown && !hasMods(g)); };

/** While something is missing, look again when the window comes back to the front (focused, or shown again from the
 *  tray or taskbar), when a game closes (XXMI makes the Mods folder on a game's first start) and when one starts that
 *  isn't known to be on this PC (the core finds it by the program that runs). A look skipped for
 *  coming too soon after the last one runs once when the 15 seconds are up. */
export function watchSetup(): () => void {
  let later: ReturnType<typeof setTimeout> | undefined;
  const onFocus = () => {
    if (!missing()) return;
    const wait = lastCheck + 15_000 - Date.now();
    if (wait <= 0 || checking) { void recheck(); return; }
    clearTimeout(later);
    later = setTimeout(() => { if (missing()) void recheck(); }, wait);
  };
  const onShown = () => { if (document.visibilityState === "visible") onFocus(); };
  window.addEventListener("focus", onFocus);
  document.addEventListener("visibilitychange", onShown);
  const unknown = (id: GameId) => !allGames().find((g) => g.id === id)?.gameDir;
  const offState = held(gamesApi.onState((p) => { if (p.running ? unknown(p.game) : missing()) void recheck(true); }));
  return () => {
    clearTimeout(later);
    offState();
    window.removeEventListener("focus", onFocus);
    document.removeEventListener("visibilitychange", onShown);
  };
}

/** Something dropped that may say where a game is: its shortcut, its exe or a folder. The games it led to, or none (the
 *  reason is toasted). */
export async function adopt(path: string): Promise<GameId[]> {
  try {
    const { found, games } = await gamesApi.adopt(path);
    setGames(games);
    return found;
  } catch (e) { toast(errorText(e), true); return []; }
}
/** What `adopt` can read: a shortcut, a program or a folder, but no archive or mod file. */
export const adoptable = (paths: string[]) => paths.length === 1 && /(\.(lnk|exe)|[\\/][^\\/.]+)$/i.test(paths[0]!);

/** Give one game a Mods folder the easy way: install its mod loader when XXMI can, else look for it again. True when
 *  the game has a Mods folder after. */
export async function getReady(id: GameId): Promise<boolean> {
  const has = (list: GameState[] | null) => hasMods(list?.find((g) => g.id === id));
  const g = allGames().find((x) => x.id === id);
  if (!g) return false;
  if (hasMods(g)) return true;
  if (canInstallLoader(g)) return has(await installLoaders([id]));
  const r = await lookAgain();
  if (!("games" in r)) { toast(lookedText(r), "error" in r); return false; }
  if (has(r.games)) return true;
  if (loadsItself(id)) { toast(t("Not found yet"), false, { label: t("Pick folder"), run: () => void pickGameFolder(id) }); return false; }
  const pick = { label: t("Pick folder"), run: () => void pickModsFolder(id) };
  if (g.xxmi) {
    toast(t("Still no Mods folder for this game. Pick it, or open the game once with XXMI Launcher"), false, pick,
      { label: t("Open XXMI Launcher"), run: () => void xxmi.open().catch((e) => toast(errorText(e), true)) });
  } else {
    toast(t("Still no Mods folder for this game. Install a 3DMigoto loader for it, then pick the Mods folder next to the loader's d3dx.ini"), false, pick);
  }
  return false;
}

/** Pick a game's own folder by hand, or its exe with `exeIn`, the folder to look in first. A folder without the game in
 *  it is refused by the exe's name (gacha-core games.rs save_paths); where a copy with another exe name can be used, the
 *  message says so and gets the button that picks the exe. True when one was set. */
export async function pickGameFolder(id: GameId, exeIn?: string): Promise<boolean> {
  const g = allGames().find((x) => x.id === id);
  if (!g) return false;
  let picked: string | null = null;
  try {
    picked = exeIn ? (await dialogs.pickFiles({ title: t("{game}'s exe", { game: gameName(g) }), extensions: ["exe"], defaultPath: exeIn }))?.[0] ?? null
      : await dialogs.pickFolder(t("{game}'s game folder", { game: gameName(g) }));
    if (!picked) { if (!("__TAURI_INTERNALS__" in window)) toast(t("Picking folders works in the app")); return false; }
    // the row shows the new path
    setGames(await gamesApi.setPaths(id, { gameDir: picked, importerDir: g.importerDir, modsDir: g.modsDir, viaXxmi: g.viaXxmi }));
    return true;
  } catch (e) {
    const dir = picked;
    const byExe = !!dir && /or the game's exe if it has another name$/.test(errorEnglish(e));
    toast(errorText(e), true, byExe ? { label: t("Pick the exe"), run: async () => { await pickGameFolder(id, dir); } } : undefined);
    return false;
  }
}

/** Pick a game's Mods folder by hand (the way past detection). True when one was set. */
export async function pickModsFolder(id: GameId): Promise<boolean> {
  const g = allGames().find((x) => x.id === id);
  if (!g) return false;
  try {
    const dir = await dialogs.pickFolder(t("Pick {game}'s Mods folder", { game: gameName(g) }));
    if (!dir) { if (!("__TAURI_INTERNALS__" in window)) toast(t("Picking folders works in the app")); return false; }
    setGames(await gamesApi.setPaths(id, { gameDir: g.gameDir, importerDir: g.importerDir, modsDir: dir, viaXxmi: g.viaXxmi }));
    return true;
  } catch (e) { toast(errorText(e), true); return false; }
}
