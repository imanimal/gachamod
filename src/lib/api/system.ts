// Games, XXMI, launching, dev tools, Windows integration. Owner: SYSTEM area. Rust: commands/system.rs.
import { call, listen } from "../tauri";
import { EVENTS, type GameId, type GameNow, type GameState } from "./types";

export interface GamePaths { gameDir?: string | null; importerDir?: string | null; modsDir?: string | null; viaXxmi?: boolean }

export interface ImporterInfo {
  code: string; game: GameId | null; enabled: boolean; deployedVersion: string | null; latestVersion: string | null;
  gameFolder: string | null; importerDir: string | null;
}
export interface XxmiStatus {
  found: boolean; root: string | null; exe: string | null; config: string | null; version: string | null; latest: string | null;
  running: boolean; importers: ImporterInfo[];
}

export interface Hook { enabled: boolean; command: string; wait: boolean }
export interface MigotoConfig {
  hunting: boolean; dumpShaders: boolean; muteWarnings: boolean; logLevel: string; callsLogging: boolean; debugLogging: boolean; enforceRendering: boolean;
}
export interface LaunchConfig {
  via: "xxmi" | "direct";
  args: string;
  processPriority: string;
  windowMode: string;
  preLaunch: Hook;
  postLoad: Hook;
  customExe: string | null;
  extras: Record<string, unknown>;
  migoto: MigotoConfig;
  /** How XXMI loads DLLs into the game; null outside XXMI. */
  dll: DllConfig | null;
  closeOnLaunch: boolean;
  /** Fields that can't be changed from here right now ("preLaunch", "migoto.callsLogging", "migoto" ...), with the
   *  reason to show beside them. Read only. */
  locked: Record<string, string>;
  /** XXMI Launcher can start this game. */
  xxmiAvailable: boolean;
  /** What can start this Epic copy ("epic", "heroic"); empty for any other copy. The pick is the setting `<game>.epicVia`. */
  epicWays?: string[];
}

/** XXMI's own DLL settings (launch.rs DllConfig). `injectMode`: "HOOK", "DIRECT" or "SKIP". XXMI signs `libraries`
 *  and `unsafeMode`, so the form never changes them: `launchConfig.unsafeOff` turns Unsafe Mode off. */
export interface DllConfig { injectMode: string; injectLibraries: boolean; libraries: string; unsafeMode: boolean }

export interface FolderUse { path: string | null; files: number; bytes: number }
export interface DevStatus {
  log: FolderUse; shaderCache: FolderUse; shaderFixes: FolderUse; frameDumps: FolderUse; d3dxIni: string | null; d3dxUserIni: string | null;
  /** The copy of d3dx_user.ini the last wipe kept, when it is still there. */
  wipedBak?: string | null;
}

export interface Integration { id: string; label: string; supported: boolean; ours: boolean; owner: string | null }

/** launch.rs KickCheck. `warn`: Genshin Impact may close with "Illegal tool detected". `fixed`: GIMI's d3d11.dll isn't XXMI's own, so
 *  a fix looks done. */
export interface KickCheck { warn: boolean; fixed: boolean }

/** How a start through the game's own launcher goes, while gachamod presses the button there (gacha-core launch/press.rs). */
export interface LauncherStep { game: GameId; step: "opened" | "updating" | "needs-you" | "closed" | "started" | "stopped"; percent: number | null }

export type GraphicsTool = "reshade" | "optiscaler";
/** ReShade and OptiScaler for a game (gacha-core reshade.rs). `way`: into the game's folder, through XXMI's list, or not at all. `file`:
 *  what XXMI's list needs; `listed`: it's there and on. */
export interface GraphicsStatus {
  way: "folder" | "xxmi" | null; reshade: boolean; optiscaler: boolean; scales: boolean; running: boolean; reshadeVersion: string; optiscalerVersion: string;
  file: string | null; listed: boolean; /** ReShade came up in the running game; null: not known (yet). */ loaded: boolean | null; presets: Array<{ name: string; on: boolean }>; home: string;
}
/** A pack of effects from ReShade's own list. `standard`: its installer ticks it. */
export interface EffectPack { id: string; name: string; about: string; page: string; effects: number; standard: boolean; have: boolean }
export const graphics = {
  status: (game: GameId) => call<GraphicsStatus>("graphics_status", { game }),
  /** On loads its files first when they aren't here. */
  set: (game: GameId, what: GraphicsTool, on: boolean) => call<GraphicsStatus>("graphics_set", { game, what, on }),
  packs: () => call<EffectPack[]>("graphics_packs"),
  pack: (id: string, on: boolean) => call<void>("graphics_pack", { id, on }),
  /** Use a preset by name, or bring one in from a file and use it. Its name. */
  preset: (game: GameId, p: { name: string } | { file: string }) => call<string>("graphics_preset", { game, name: null, file: null, ...p }),
  onProgress: (cb: (p: { part: number | null }) => void) => listen<{ part: number | null }>(EVENTS.graphicsProgress, cb),
};

/** Switching mods in a running game that only reads them when it starts, through a program in the game: Silverium in Silver Palace, Anomaly
 *  in Neverness to Everness (gacha-core paks.rs). `live`: its version in the running game, once it works there. `unfit`: the player turned
 *  it on and it didn't work with this version of the game, so it is off for now. `other`: another mod loader in the game's folder. `out`: mods that are on and that
 *  the running game doesn't have. */
export interface SwitcherStatus { on: boolean; unfit: boolean; running: boolean; live: string | null; other: string | null;
  /** On, and the running game won't take them. */
  out: Array<{ id: string; name: string }>;
  /** On, and the running game is still loading them. */
  coming: Array<{ id: string; name: string }>;
  /** Neverness gets the plugin that can draw every character again (gachamod's build of Anomaly's). */
  drawsAll: boolean;
  /** Silver Palace gets the runtime that says who is played (gachamod's build of Silverium's). */
  tellsWho: boolean }

export const switcher = {
  status: (game: GameId) => call<SwitcherStatus>("switcher_status", { game }),
  /** On loads its files first when they aren't here (Silverium 9 MB, Anomaly 31 MB). */
  set: (game: GameId, on: boolean) => call<SwitcherStatus>("switcher_set", { game, on }),
  onProgress: (cb: (p: { part: number }) => void) => listen<{ part: number }>(EVENTS.switcherProgress, cb),
  /** Waits until the running game shows every change to its mods so far. What went wrong with them, in a line. Its progress comes as any
   *  command's (lib/progress.ts). At once when the game doesn't switch while it runs. */
  shown: (game: GameId) => call<string | null>("switcher_shown", { game }),
  /** The running game begins to load a change (`ms`: what that takes, when it is known), or has it (`on` false). */
  onSwitching: (cb: (p: { game: GameId; on: boolean; ms: number | null }) => void) => listen<{ game: GameId; on: boolean; ms: number | null }>(EVENTS.gameSwitching, cb),
};

/** The mod loader gachamod sets up for a game with .pak mods that needs one (gacha-core paks/sigcheck.rs). */
export const pakLoader = {
  /** On loads its two files first when they aren't here (1.2 MB). */
  set: (game: GameId, on: boolean) => call<GameState[]>("pak_loader_set", { game, on }),
  onProgress: (cb: (p: { part: number }) => void) => listen<{ part: number }>(EVENTS.pakLoaderProgress, cb),
};

/** How the mods of a game that bring a program or a Lua script stand (gacha-core paks/code.rs). */
export interface CodeState {
  /** On, and not in the game: they need a loader ("asi", "ue4ss") the player didn't say yes to yet. */
  waiting: Array<{ id: string; name: string }>; needs: string[];
  /** The player's yes to the loaders, or "Not now", and then the question only opens when it's asked for. */
  yes: boolean; saidNo: boolean;
  /** gachamod runs as administrator and didn't bring their program itself. */
  strange: Array<{ id: string; name: string }>;
  /** Can't go in: another mod has the file (`other`), the loader needs its name, another app's file is there, or Anomaly does its work. */
  clashes: Array<{ id: string; name: string; file: string; why: "mod" | "loader" | "foreign" | "anomaly"; other: string | null }>;
  missing: string[];
}
export interface IniValue { section: string; key: string; value: string }
/** An ini of a mod's program: its place beside the game's exe, and its settings in their order. */
export interface ModIni { file: string; values: IniValue[] }
export const codeMods = {
  state: (game: GameId) => call<CodeState>("code_state", { game }),
  /** Set up the loaders, or take them out with what they load. On loads their files first when they aren't here (up to 10 MB); the progress comes
   *  through `pakLoader.onProgress`. */
  set: (game: GameId, on: boolean) => call<void>("code_set", { game, on }),
  /** The player knows this mod's program, though gachamod didn't bring it. */
  mine: (game: GameId, id: string) => call<void>("code_mine", { game, id }),
  /** Of mods that bring the same file, this one's goes into the game. */
  prefer: (game: GameId, id: string) => call<void>("code_prefer", { game, id }),
  /** The settings of a mod's programs, from their inis (gacha-core paks/code/settings.rs). What they are called: screens/library/modset/known.ts. */
  settings: (game: GameId, id: string) => call<ModIni[]>("code_settings", { game, id }),
  /** Change some of them in one ini, all or none, and get them all back. The mod reads them when the game starts. */
  setSettings: (game: GameId, id: string, file: string, values: IniValue[]) => call<ModIni[]>("code_settings_set", { game, id, file, values }),
  onLook: (cb: (p: { game: GameId }) => void) => listen<{ game: GameId }>(EVENTS.codeMods, cb),
};

/** What a look at GitHub brought (gacha-core patches.rs `News`). `asked` false: the last look was a short while ago. `fixes`: mods are
 *  worth checking again. `characters`: mods can be another character's now. `votes`: players said more
 *  about the fixes. `offline`: a file didn't come. `at`: when GitHub last
 *  answered (unix seconds). `list`: the games, when one of them changed. */
export interface PatchNews { asked: boolean; fixes: boolean; characters: boolean; games: boolean; votes: boolean; offline: boolean; refused: string[]; at: number | null; list: GameState[] | null }
/** Characters and outfits that came after this version, as in crates/gacha-core/data/characters. */
export interface NewCharacters {
  names: Array<{ name: string; ids: string[]; aka: string[] }>;
  outfits: Array<{ character: string; outfits: Array<{ id: string; name: string; since: string | null; aka: string[] }> }>;
}
/** What game updates changed and games that came out, from GitHub instead of an update of gachamod (lib/patches.ts). */
export const patches = {
  refresh: (force: boolean) => call<PatchNews>("patches_refresh", { force }),
  characters: () => call<Record<GameId, NewCharacters>>("patches_characters"),
};

export const games = {
  list: () => call<GameState[]>("games_list"),
  detect: () => call<GameState[]>("games_detect"),
  setPaths: (game: GameId, paths: GamePaths) => call<GameState[]>("game_set_paths", { game, paths }),
  setShown: (game: GameId, shown: boolean) => call<GameState[]>("game_set_shown", { game, shown }),
  /** A game's shortcut, exe or folder dropped on gachamod: the games it leads to, and every game after. */
  adopt: (path: string) => call<{ found: GameId[]; games: GameState[] }>("games_adopt", { path }),
  /** Resolves to a note when the player should know something (a community game started without its loader). */
  launch: (game: GameId, vanilla = false) => call<string | null>("game_launch", { game, vanilla }),
  /** End the game at once. Resolves when it is gone. */
  stop: (game: GameId) => call<void>("game_stop", { game }),
  /** Ask the game to close, as the X of its window does. False when it's still there about 8 s later. */
  close: (game: GameId) => call<boolean>("game_close", { game }),
  /** Give up a start: nothing starts the game after it, and one that came up already is closed. */
  cancel: (game: GameId) => call<void>("game_cancel", { game }),
  /** Take everything gachamod put into the game out again and forget where it is. Its mods stay. */
  disconnect: (game: GameId) => call<GameState[]>("game_disconnect", { game }),
  /** Whether Genshin Impact may close with "Illegal tool detected". */
  kickCheck: (game: GameId, vanilla = false) => call<KickCheck>("game_kick_check", { game, vanilla }),
  /** The game's own icon at 256 px, taken from its exe and kept as a PNG in the app's data folder; null when the game
   *  folder isn't known. */
  icon: (game: GameId) => call<string | null>("game_icon", { game }),
  onState: (cb: (p: { game: GameId; running: boolean }) => void) => listen<{ game: GameId; running: boolean }>(EVENTS.gameState, cb),
  onHung: (cb: (p: { game: GameId; hung: boolean }) => void) => listen<{ game: GameId; hung: boolean }>(EVENTS.gameHung, cb),
  /** What the running game has of its mods changed (GameState.now), null once it closed. */
  onNow: (cb: (p: { game: GameId; now: GameNow | null }) => void) => listen<{ game: GameId; now: GameNow | null }>(EVENTS.gameNow, cb),
  onLauncher: (cb: (p: LauncherStep) => void) => listen<LauncherStep>(EVENTS.gameLauncher, cb),
};

/** One step of installing XXMI and the mod loaders; `total` is the download's size when known. */
/** `total` is the download size when known; `overall` is how far the whole install is (0..1). */
export interface SetupProgress { step: string; done: number; total: number | null; overall?: number | null }

export const xxmi = {
  status: () => call<XxmiStatus>("xxmi_status"),
  open: () => call<void>("xxmi_open"),
  /** Install XXMI Launcher and the mod loader of each game (every XXMI game found on this PC when none are given),
   *  then look for games again. Steps arrive through `onSetup`. */
  install: (games?: GameId[]) => call<GameState[]>("xxmi_install", { games: games ?? null }),
  /** Uninstall the mod loaders of `games`, or XXMI Launcher and every loader when none are given. Files go to the
   *  Recycle Bin; each Mods folder stays (`kept`). */
  uninstall: (games?: GameId[]) => call<{ games: GameState[]; kept: string[] }>("xxmi_uninstall", { games: games ?? null }),
  onSetup: (cb: (p: SetupProgress) => void) => listen<SetupProgress>("xxmi-setup", cb),
};

export const launchConfig = {
  get: (game: GameId) => call<LaunchConfig>("launch_config_get", { game }),
  set: (game: GameId, config: LaunchConfig) => call<LaunchConfig>("launch_config_set", { game, config }),
  /** Turn XXMI's Unsafe Mode off (only XXMI Launcher can turn it on). Resolves to the form as it now reads. */
  unsafeOff: (game: GameId) => call<LaunchConfig>("launch_unsafe_off", { game }),
};

export const dev = {
  status: (game: GameId) => call<DevStatus>("dev_status", { game }),
  logTail: (game: GameId, lines = 400) => call<string>("dev_log_tail", { game, lines }),
  clearShaderCache: (game: GameId) => call<number>("dev_clear_shader_cache", { game }),
  clearFrameDumps: (game: GameId) => call<number>("dev_clear_frame_dumps", { game }),
  /** Bring the game to the front and load the changes waiting for it (its reload key, or the keys for held live picks). */
  reload: (game: GameId) => call<void>("dev_reload", { game }),
  /** The running games with changes they haven't loaded yet. */
  reloadWaiting: () => call<GameId[]>("dev_reload_waiting"),
  onReloadWaiting: (cb: (p: { game: GameId; waiting: boolean }) => void) => listen<{ game: GameId; waiting: boolean }>(EVENTS.reloadWaiting, cb),
  /** False when there was nothing to clear. */
  wipeUserConfig: (game: GameId) => call<boolean>("dev_wipe_user_config", { game }),
  /** Put back the d3dx_user.ini the last wipe kept a copy of. */
  unwipeUserConfig: (game: GameId) => call<void>("dev_unwipe_user_config", { game }),
};

export const integrations = {
  get: () => call<Integration[]>("integrations_get"),
  /** On points it at this copy of gachamod (taking it from another program); off removes it until turned on again. */
  set: (id: string, on: boolean) => call<Integration[]>("integration_set", { id, on }),
};

export const about = {
  /** The app's data folder (database, trash, downloads). */
  dataDir: () => call<string>("app_data_dir"),
  /** The games picked in a fresh install's setup, in the app's order, once. Two or more are the sidebar from then on. */
  setupGames: () => call<GameId[]>("setup_games"),
  /** Save the look on screen for gachamod setup, which shows it during repair and uninstall (lib/theme.ts sends it). */
  saveLook: (look: Record<string, unknown>) => call<void>("save_look", { look }),
  /** Save the picture the window shows at the next start while its page loads (splash/nextStart.ts sends it). */
  /** Which opening the next start plays and in what look, told the moment it changes: the picture of it follows. */
  nextFirst: (opening: string | null, look: string) => call<void>("first_screen_next", { opening, look }),
  saveFirst: (first: Record<string, unknown>) => call<void>("first_screen_save", { first }),
  /** True when gachamod setup sits next to the app (installed copies). */
  setupAvailable: () => call<boolean>("setup_available"),
  /** Open gachamod setup for repair or uninstall. */
  openSetup: () => call<void>("setup_open"),
  /** Start over at the next start: the old data moves to a backup (gacha-core reset.rs). Then call relaunch. */
  reset: () => call<void>("app_reset"),
  /** Close gachamod and open it again. */
  relaunch: () => call<void>("app_relaunch"),
};

// ── settings file (commands/app.rs) ──

export interface ImportSummary {
  appVersion: string; exportedAt: number;
  /** Settings whose value changes. */
  settings: number;
  /** Games whose folders, rail visibility, theme or settings change. */
  games: string[];
  newProfiles: string[];
  replacedProfiles: string[];
  /** Paths in the file that aren't on this PC, skipped. */
  skippedPaths: string[];
  /** Mods named in profiles that this PC doesn't have. */
  missingMods: number;
  missingNames?: string[];
  /** The window's own choices to apply (theme picks, colours, text size). */
  ui: Record<string, string>;
  /** The backup taken before applying (empty in a preview). */
  backup: string;
}

export const settingsFile = {
  /** Write the settings file. `ui`: the window's own stored choices. */
  export: (path: string, profiles: boolean, ui: Record<string, string>) =>
    call<{ games: number; profiles: number; settings: number }>("settings_export", { path, profiles, ui }),
  preview: (path: string) => call<ImportSummary>("settings_import_preview", { path }),
  /** Back up the current settings (with `ui`), then apply the file. */
  import: (path: string, ui: Record<string, string>) => call<ImportSummary>("settings_import", { path, ui }),
  /** Put back the settings from before an import; resolves to the window's choices from then. */
  undo: (backup: string) => call<Record<string, string>>("settings_import_undo", { backup }),
};

// ── gachamod's own updates (commands/app.rs) ──

/** What an update is to this copy, from the release's latest.json: "revert" goes back to an earlier version. */
export type UpdateKind = "next" | "fix" | "revert";
export interface Release {
  version: string; name: string; url: string; notes: string; publishedAt: string | null;
  kind: UpdateKind;
  /** It installs without asking, even with updates set to only tell. */
  force: boolean;
}
/** An update the background check found, downloaded or (`done`) installed. */
/** `same`: it has the version that runs already, so the number says nothing. */
export interface UpdateNote { version: string; kind: UpdateKind; same?: boolean }
export interface UpdateCheck {
  current: string;
  /** The update feed answered. */
  reachable: boolean;
  /** The Latest release is another one than this copy, which can have the same version: `release` is the one to run. */
  available: boolean;
  /** It's downloaded: it installs when gachamod closes, or now with `install`. */
  ready: boolean;
  release: Release | null;
}

export const appUpdate = {
  /** No answer from the update feed is `reachable: false`. Throws when the feed answered with something unreadable. */
  check: () => call<UpdateCheck>("app_update_check"),
  /** What the last check found, without going online. */
  status: () => call<UpdateCheck>("app_update_status"),
  /** Download the update if it isn't yet, then run the installer, which closes gachamod and opens the new version. */
  install: () => call<void>("app_update_install"),
  onProgress: (cb: (p: { done: number; total: number | null }) => void) => listen<{ done: number; total: number | null }>("app-update-progress", cb),
  /** An update finished downloading in the background (not a forced one, which `done` tells about). */
  onReady: (cb: (p: UpdateNote) => void) => listen<UpdateNote>("app-update-ready", cb),
  /** With updates set to only tell, a background check found an update (once per version). */
  onFound: (cb: (p: UpdateNote) => void) => listen<UpdateNote>("app-update-found", cb),
  /** A forced update installed this version without asking. Answers once, then null. */
  done: () => call<UpdateNote | null>("app_update_done"),
};
