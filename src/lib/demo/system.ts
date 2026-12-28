// Demo handlers for the SYSTEM area's commands (lib/api/system.ts). Owner: SYSTEM area.
import { demoEmit, registerDemo } from "../tauri";
import type { CliInfo } from "../api/cli";
import type { DevStatus, GamePaths, ImportSummary, Integration, LaunchConfig, UpdateCheck, XxmiStatus } from "../api/system";
import type { GameNow, GameState } from "../api/types";
import { demoBroughtIn, demoDb, demoWait, gameHooks } from "./db";
import { demoPlayed } from "./fixlog";
import { firstGame, firstNamed, firstPicked, firstScenario, scenario } from "./scenario";

const ROOT = "C:\\Users\\Player\\AppData\\Roaming\\XXMI Launcher";

/** Games with counts from the demo library, and the running flags the fake launches set. */
function gamesNow(): GameState[] {
  return demoDb.games.map((g) => {
    const mods = demoDb.mods.get(g.id) ?? [];
    return { ...g, modCount: mods.length, enabledCount: mods.filter((m) => m.enabled).length, running: running.has(g.id), now: nows.get(g.id) ?? null, importerUpdates: g.viaXxmi };
  });
}
/** What the running games have of their mods (GameState.now). */
const nows = new Map<string, GameNow>();
function tellNow(game: string, patch: Partial<GameNow> = {}) {
  const switches = game === "sp" || game === "nte" ? demoDb.settings.get(switcherKey(game)) === "1" : true;
  nows.set(game, { without: null, modsIn: !patch.without, menu: switches ? "F7" : null, menuKnown: demoDb.settings.get("menu.opened") === "1", menuBlocked: false, admin: false, ...nows.get(game), ...patch });
  demoEmit("game-now", { game, now: nows.get(game) });
}
const demoNamed = (game: string) => demoDb.games.find((g) => g.id === game)?.name ?? "The game";
/** What the next start answers: a note, or an error with its raw part. */
let nextNote: string | null = null, nextError: { message: string; detail?: string } | null = null;

const running = new Set<string>();
/** Starts under way, which game_cancel ends. */
const comingUp = new Map<string, number>();
let startSeconds = 2;
/** Games that take no notice of being asked to close (gmDemoStays). */
const deafTo = new Set<string>();
const demoClosed = (game: string) => { comingUp.delete(game); nows.delete(game); if (running.has(game)) demoPlayed(game); if (running.delete(game)) demoEmit("game-state", { game, running: false }); };
const demoUp = (game: string, now: Partial<GameNow> = {}) => { running.add(game); demoEmit("game-state", { game, running: true }); tellNow(game, now); };
const demoPacks = [["crosire~reshade-shaders", "Standard effects", "A small set of utility effects (DisplayDepth, UIMask, ...)", 5, true], ["ceejaydk~sweetfx", "SweetFX by CeeJay.dk", "The original SweetFX shader collection (LumaSharpen, SMAA, ...)", 27, true], ["prod80~prod80-reshade-repository", "Color effects by prod80", "Color grading and film effects", 29, false], ["fransbouma~otisfx", "OtisFX by Otis_Inf", "A set of effects for virtual photographers (Cinematic DOF, ...)", 11, false]]
  .map(([id, name, about, effects, standard]) => ({ id: String(id), name: String(name), about: String(about), page: "https://github.com/crosire/reshade-shaders", effects: Number(effects), standard: !!standard, have: !!standard }));
const graphicsNow = (game: string) => {
  const on = (k: string) => demoDb.settings.get(`${game}.${k}`) === "1", g = demoDb.games.find((x) => x.id === game), folder = game === "sp" || game === "nte", now = String(demoDb.settings.get(`${game}.preset`) ?? "My look");
  return { way: folder ? "folder" : g?.xxmi ? "xxmi" : null, reshade: on("reshade"), optiscaler: folder && on("optiscaler"), scales: folder, running: running.has(game), reshadeVersion: "6.9.1", optiscalerVersion: "0.9.5",
    file: !folder && g?.xxmi ? `C:\\Users\\You\\AppData\\Roaming\\app.gachamod.desktop\\graphics\\${game}\\d3d11_reshade.dll` : null, listed: on("listed"), loaded: running.has(game) && on("reshade") ? !on("noshade") : null, home: "C:\\graphics",
    presets: [...new Set(["My look", "Warm nights", now])].map((name) => ({ name, on: name === now })) };
};
const switcherKey = (game: string) => `${game}.${game === "nte" ? "anomaly" : "silverium"}`;
/** Changes on their way into a running game that loads its mods itself, and when they are there (gmDemoSwitch sets what one takes). */
const loadingUntil = new Map<string, number>();
let switchMs = 3500;
gameHooks.changed = (game) => {
  if (!running.has(game) || demoDb.settings.get(switcherKey(game)) !== "1") return;
  const until = Date.now() + 400 + switchMs;
  loadingUntil.set(game, until);
  setTimeout(() => demoEmit("game-switching", { game, on: true, ms: game === "nte" ? switchMs : null }), 400);
  setTimeout(() => { if (loadingUntil.get(game) === until) { loadingUntil.delete(game); demoEmit("game-switching", { game, on: false, ms: null }); } }, 400 + switchMs);
};
const switchShown = async (game: string) => {
  for (;;) {
    const left = (loadingUntil.get(game) ?? 0) - Date.now();
    if (left <= 0) return null;
    if (game === "nte" && left <= switchMs) demoEmit("work-progress", { key: "switcher_shown", value: Math.min(.99, 1 - left / switchMs) });
    await demoWait(Math.min(100, left));
  }
};
const switcherNow = (game: string) => { const on = demoDb.settings.get(switcherKey(game)) === "1"; return { on, unfit: false, running: running.has(game), live: on && running.has(game) ? "2.0.0" : null, other: null, out: [], coming: [], drawsAll: true, tellsWho: true }; };

// Running games with changes they haven't loaded: the title bar's steady "Press F10" line shows until a reload.
const waiting = new Set<string>();
/** A change the running game needs its reload key for (a fix, an ini edit): nothing presses it, the line shows. */
export function demoChanged(game: string) {
  if (!running.has(game) || waiting.has(game)) return;
  waiting.add(game);
  demoEmit("reload-waiting", { game, waiting: true });
}
const demoLoaded = (game: string) => { if (waiting.delete(game)) demoEmit("reload-waiting", { game, waiting: false }); };

// ── a new player's PC (scenario.ts `?first=`) ──

let xxmiFound = !["noxxmi", "loader", "fail", "nothing"].includes(firstScenario ?? "");
/** The install breaks off once, for the "fail" scenario. */
let breaks = firstScenario === "fail";
/** Games that aren't found yet, with the folders they get when they are. */
const away = new Map<string, Pick<GameState, "installed" | "gameDir" | "modsDir">>();
const loaders = new Map<string, Pick<GameState, "importerDir" | "modsDir" | "viaXxmi" | "importerVersion" | "importerLatest">>();
if (firstScenario) {
  const several = ["gi", "hsr", "zzz", "ww"];
  const here = firstScenario === "several" ? several : ["managers", "loader"].includes(firstScenario) && !firstNamed ? ["gi", "zzz"] : ["none", "nothing"].includes(firstScenario) ? [] : [firstGame];
  const loaded = firstScenario === "several" ? ["gi", "ww"] : firstScenario === "managers" || firstScenario === "ready" ? here : [];
  for (const g of demoDb.games) {
    if (!g.modsDir) continue;
    if (g.xxmi && !loaded.includes(g.id)) {
      loaders.set(g.id, { importerDir: g.importerDir, modsDir: g.modsDir, viaXxmi: g.viaXxmi, importerVersion: g.importerVersion, importerLatest: g.importerLatest });
      Object.assign(g, { importerDir: null, modsDir: null, viaXxmi: false, importerVersion: null, importerLatest: null, shown: false });
    }
    if (here.includes(g.id)) continue;
    away.set(g.id, { installed: true, gameDir: g.gameDir, modsDir: g.modsDir });
    Object.assign(g, { installed: false, gameDir: null, modsDir: null, shown: false });
  }
  if (firstPicked.length > 1) for (const g of demoDb.games) g.shown = firstPicked.includes(g.id);
}
/** A game that wasn't known is found: its shortcut was dropped, or it runs. */
function appear(id: string) {
  const g = demoDb.games.find((x) => x.id === id), was = away.get(id);
  if (!g || !was) return;
  away.delete(id);
  Object.assign(g, was, g.xxmi ? {} : { shown: true });
}
if (typeof window !== "undefined") Object.assign(window, { gmDemoPlay: (id: string) => { appear(id); demoUp(id); }, gmDemoDrop: appear,
  // a game started elsewhere, which has no mods (gmDemoOutside), any other GameState.now (gmDemoNow), one that breaks off (gmDemoCrash; "kick":
  // Genshin Impact's), and what the next Play answers (gmDemoNote, gmDemoFail)
  gmDemoOutside: (id: string) => { demoUp(id, { without: "outside", menu: null }); demoEmit("toast", { text: `${demoNamed(id)} runs without your mods, because it wasn't started here`, bad: true, news: { game: id, about: "without" } }); },
  gmDemoNow: (id: string, now: Partial<GameNow>) => tellNow(id, now),
  gmDemoCrash: (id: string, about = "closed") => { demoClosed(id); demoEmit("toast", { text: about === "kick" ? `${demoNamed(id)} closed by itself. If it said "Illegal tool detected", there is a guide for that` : `${demoNamed(id)} closed right after it started. A mod may be the cause`, bad: true, news: { game: id, about } }); },
  gmDemoNote: (text: string) => { nextNote = text; },
  gmDemoFail: (message: string, detail?: string) => { nextError = { message, detail }; },
  // every state of the Play button: gmDemoHang (End task; `false`: answers again), gmDemoStays (Stop doesn't close it, so End task), and
  // gmDemoSlow (a start that takes this many seconds: Cancel, with the time from 10 s on), gmDemoUpdate (its launcher loads an update first)
  gmDemoHang: (id: string, hung = true) => demoEmit("game-hung", { game: id, hung }),
  gmDemoStays: (id: string) => { deafTo.add(id); },
  gmDemoSlow: (seconds: number) => { startSeconds = seconds; },
  gmDemoSwitch: (seconds: number) => { switchMs = seconds * 1000; },
  gmDemoUpdate: (id: string, percent: number | null) => { demoEmit("game-launcher", { game: id, step: "opened", percent: null }); demoEmit("game-launcher", { game: id, step: "updating", percent }); },
  // a game XXMI has no loader for
  gmDemoPgr: () => { Object.assign(demoDb.games.find((g) => g.id === "pgr")!, { installed: true, gameDir: "D:\\Games\\PGR" }); demoUp("pgr", { menu: null }); } });

/** The demo's one-click setup: a few steps with a download, then each game's loader folders. */
async function demoInstall(games: string[] | null): Promise<GameState[]> {
  const steps: Array<[string, number]> = xxmiFound ? [] : [["Asking GitHub for XXMI Launcher", 0], ["Downloading XXMI Launcher", 61_000_000], ["Unpacking XXMI Launcher", 0], ["Downloading the part that puts mods into the game", 3_800_000]];
  const want = demoDb.games.filter((g) => g.xxmi && (games?.length ? games.includes(g.id) : g.installed) && !g.modsDir);
  for (const g of want) steps.push([`Downloading ${g.importer} for ${g.name}`, 900_000]);
  steps.push(["Writing XXMI Launcher's settings", 0]);
  // the bar goes by the megabytes, as in the core
  const mb = (l: typeof steps) => l.reduce((n, [, size]) => n + size + 5e5, 0);
  for (const [n, [step, total]] of steps.entries()) {
    const overall = (f: number) => (mb(steps.slice(0, n)) + total * f) / mb(steps);
    if (!total) { demoEmit("xxmi-setup", { step, done: 0, total: null, overall: overall(0) }); await demoWait(500); continue; }
    if (breaks && n) { breaks = false; throw { kind: "io", message: "gachamod couldn't reach GitHub. Check your connection, then try again" }; }
    for (let i = 0; i <= 10; i++) { demoEmit("xxmi-setup", { step, done: Math.round((total * i) / 10), total, overall: overall(i / 10) }); await demoWait(firstScenario && total > 9e6 ? 450 : 120); }
  }
  xxmiFound = true;
  for (const g of want) {
    const code = g.importer;
    Object.assign(g, loaders.get(g.id) ?? { importerDir: `${ROOT}\\${code}`, modsDir: `${ROOT}\\${code}\\Mods`, viaXxmi: true, importerVersion: "1.0.0", importerLatest: "1.0.0" });
    loaders.delete(g.id);
  }
  return gamesNow();
}

function xxmiStatus(): XxmiStatus {
  if (!xxmiFound) return { found: false, root: null, exe: null, config: null, version: null, latest: null, running: false, importers: [] };
  return {
    found: true, root: ROOT, exe: `${ROOT}\\Resources\\Bin\\XXMI Launcher.exe`, config: `${ROOT}\\XXMI Launcher Config.json`,
    version: "2.4.1", latest: "2.5.0", running: false,
    importers: demoDb.games.filter((g) => g.xxmi).map((g) => ({
      code: g.importer, game: g.id, enabled: g.viaXxmi, deployedVersion: g.importerVersion, latestVersion: g.importerLatest,
      gameFolder: g.gameDir, importerDir: g.viaXxmi ? `${ROOT}\\${g.importer}` : null,
    })),
  };
}

const EXTRAS: Record<string, Record<string, unknown>> = {
  gi: { configure_game: true, unlock_fps: true, unlock_fps_value: 120, enable_hdr: false },
  hsr: { unlock_fps: false },
  zzz: { configure_game: true },
  ww: { configure_game: true, unlock_fps: false, disable_wounded_fx: true, force_max_lod_bias: false, resource_tier: "HD", mesh_lod_distance_lod_base_fov: 165 },
  hi3: { unlock_fps: false, unlock_fps_value: 120, enable_hdr: false },
};

const configs = new Map<string, LaunchConfig>();

function launchConfig(game: string): LaunchConfig {
  const saved = configs.get(game);
  if (saved) return saved;
  const g = demoDb.games.find((x) => x.id === game);
  const viaXxmi = !!g?.viaXxmi;
  const signed = "Only XXMI Launcher can set this";
  const c: LaunchConfig = {
    via: viaXxmi ? "xxmi" : "direct",
    args: game === "ww" ? "-SkipSplash" : "",
    processPriority: viaXxmi ? "NORMAL" : "",
    windowMode: viaXxmi ? "BORDERLESS" : "",
    preLaunch: { enabled: false, command: "", wait: true },
    postLoad: { enabled: false, command: "", wait: true },
    customExe: null,
    extras: viaXxmi ? { ...(EXTRAS[game] ?? {}) } : {},
    migoto: { hunting: false, dumpShaders: false, muteWarnings: true, logLevel: viaXxmi ? "DISABLED" : "", callsLogging: false, debugLogging: false, enforceRendering: true },
    dll: viaXxmi ? { injectMode: game === "ww" ? "DIRECT" : "HOOK", injectLibraries: false, libraries: "", unsafeMode: false } : null,
    closeOnLaunch: false,
    locked: viaXxmi
      ? { preLaunch: signed, postLoad: signed, customExe: "Set a custom launch in XXMI Launcher", "migoto.callsLogging": "Your XXMI Launcher version doesn't have this option", "migoto.debugLogging": "Your XXMI Launcher version doesn't have this option",
        "dll.unsafeMode": "Only XXMI Launcher can turn this on" }
      : { via: "XXMI Launcher doesn't manage this game here", processPriority: "Only XXMI Launcher can set this", windowMode: "Only XXMI Launcher can set this", postLoad: "Only XXMI Launcher can run this", "migoto.logLevel": "Use calls and debug logging instead" },
    xxmiAvailable: viaXxmi,
  };
  configs.set(game, c);
  return c;
}

const LOG = [
  "3DMigoto loaded, version 1.3.16 (XXMI build)",
  "  Loading config: d3dx.ini",
  "  [Include] include = Core\\ZZMI\\main.ini",
  "  [Include] include_recursive = Mods",
  "  Processing ini: Mods\\Ellen Joe\\Coca Cola\\Ellen.ini",
  "  Processing ini: Mods\\Miyabi\\Winter Kimono\\Miyabi.ini",
  "  Processing ini: Mods\\Jane Doe\\Detective Coat\\JaneDoe.ini",
  "WARNING: [TextureOverrideEllenHairIB] hash = 7d2a19c3 is overridden twice (Mods\\Ellen Joe\\Maid\\Ellen.ini)",
  "  Resource Mods\\Zhu Yuan\\Police\\ZhuYuanBody.dds: file not found",
  "Hooked IDXGISwapChain::Present",
  "Reloading config (F10)",
  "  Processing ini: Mods\\Ellen Joe\\Coca Cola\\Ellen.ini",
  "  Loaded 38 mods, 2 warnings",
];

let shaderCache = 412_337_152;
let frameDumps = 1_843_200_000;
const integrationsState: Integration[] = [
  { id: "scheme:gachamod", label: "1-click installs from GameBanana", supported: true, ours: true, owner: null },
  { id: "file:.gachamod", label: "Open .gmod files", supported: true, ours: true, owner: null },
];

export function registerSystemDemo() {
  registerDemo({
    games_list: () => gamesNow(),
    // the demo has no exe to read: the UI falls back to its own badge
    game_icon: () => null,
    // the first look reads the Mods folders, where JASM keeps its mods
    games_detect: async () => { await demoWait(900); if (firstScenario && scenario().others) for (const g of demoDb.games) if (g.modsDir) demoBroughtIn(g.id, "jasm"); return gamesNow(); },
    patches_refresh: async ({ force }) => {
      if (force) await demoWait(700);
      return { asked: !!force, fixes: false, characters: false, games: false, votes: false, offline: false, refused: [], at: Math.floor(Date.now() / 1000), list: null };
    },
    patches_characters: () => ({}),
    game_set_paths: ({ game, paths }) => {
      const p = paths as GamePaths;
      demoDb.games = demoDb.games.map((g) => g.id !== game ? g : {
        ...g, gameDir: p.gameDir ?? null, importerDir: p.importerDir ?? null,
        modsDir: p.modsDir ?? (p.importerDir ? `${p.importerDir}\\Mods` : null), installed: !!p.gameDir,
      });
      return gamesNow();
    },
    games_adopt: async ({ path }) => {
      await demoWait(300);
      const id = [...away.keys()].find((x) => String(path).toLowerCase().includes(x));
      if (!id) throw { kind: "invalid", message: "That isn't a game gachamod knows, or a shortcut to one" };
      appear(id);
      return { found: [id], games: gamesNow() };
    },
    game_set_shown: ({ game, shown }) => { demoDb.games = demoDb.games.map((g) => (g.id === game ? { ...g, shown: !!shown } : g)); return gamesNow(); },
    // the demo's GIMI has XXMI's own d3d11.dll
    game_kick_check: ({ game, vanilla }) => ({ warn: game === "gi" && !vanilla, fixed: false }),
    graphics_status: ({ game }) => graphicsNow(String(game)),
    graphics_set: async ({ game, what, on }) => {
      if (on) for (let i = 1; i <= 8; i++) { await demoWait(150); demoEmit("graphics-progress", { part: i / 8 }); }
      demoDb.settings.set(`${game}.${what}`, on ? "1" : "0");
      return graphicsNow(String(game));
    },
    graphics_packs: () => demoPacks,
    graphics_pack: async ({ id, on }) => { await demoWait(900); for (const p of demoPacks) if (p.id === id) p.have = !!on; },
    graphics_preset: ({ game, name, file }) => { const n = String(name ?? String(file).split(/[\\/]/).pop()!.replace(/\.ini$/i, "")); demoDb.settings.set(`${game}.preset`, n); return n; },
    switcher_status: ({ game }) => switcherNow(String(game)),
    switcher_shown: ({ game }) => switchShown(String(game)),
    switcher_set: async ({ game, on }) => {
      if (running.has(String(game))) throw { kind: "invalid", message: "Close the game first, then turn this on or off" };
      if (on) for (let i = 1; i <= 8; i++) { await demoWait(180); demoEmit("switcher-progress", { part: i / 8 }); }
      demoDb.settings.set(switcherKey(String(game)), on ? "1" : "0");
      if (game === "nte") demoDb.games = demoDb.games.map((g) => (g.id === game ? { ...g, loaderSeen: on ? "Anomaly" : g.loaderOwn ? "UniversalSigBypasser" : null } : g));
      return switcherNow(String(game));
    },
    pak_loader_set: async ({ game, on }) => {
      if (running.has(String(game))) throw { kind: "invalid", message: "Close the game first, then turn this on or off" };
      if (on) for (let i = 1; i <= 8; i++) { await demoWait(180); demoEmit("pak-loader-progress", { part: i / 8 }); }
      demoDb.games = demoDb.games.map((g) => (g.id === game ? { ...g, loaderSeen: on ? "UniversalSigBypasser" : null, loaderOwn: !!on } : g));
      return gamesNow();
    },
    game_launch: async ({ game, vanilla }) => {
      const id = String(game);
      const g = demoDb.games.find((x) => x.id === id);
      if (!g?.gameDir && !g?.viaXxmi) throw { kind: "not_set_up", message: `${g?.name ?? "This game"}'s game folder isn't set. Pick it in Settings` };
      if (running.has(id)) throw { kind: "conflict", message: `${g.name} is already running. Close it, then press Play` };
      const mine = Math.random();
      comingUp.set(id, mine);
      await demoWait(400);
      const bad = nextError, note = nextNote;
      nextError = nextNote = null;
      if (bad) { comingUp.delete(id); throw { kind: "not_set_up", brief: bad.message, ...bad, message: bad.detail ? `${bad.message} (${bad.detail})` : bad.message }; }
      setTimeout(() => { if (comingUp.get(id) !== mine) return; comingUp.delete(id); demoUp(id, vanilla ? { menu: null } : {}); }, startSeconds * 1000);
      setTimeout(() => { demoLoaded(id); demoClosed(id); }, 95_000 + startSeconds * 1000);
      return note;
    },
    game_disconnect: async ({ game }) => { await demoWait(700); demoDb.games = demoDb.games.map((g) => (g.id === game ? { ...g, gameDir: null, installed: false, loaderSeen: null, loaderOwn: false } : g)); return gamesNow(); },
    game_stop: async ({ game }) => { await demoWait(900); demoClosed(String(game)); },
    game_close: async ({ game }) => { if (deafTo.has(String(game))) { await demoWait(8000); return false; } await demoWait(1200); demoClosed(String(game)); return true; },
    game_cancel: async ({ game }) => { comingUp.delete(String(game)); await demoWait(500); demoClosed(String(game)); },
    xxmi_status: () => xxmiStatus(),
    xxmi_install: ({ games }) => demoInstall((games as string[] | null) ?? null),
    xxmi_uninstall: async ({ games }) => {
      await demoWait(700);
      const ids = (games as string[] | null) ?? [];
      const kept: string[] = [];
      for (const g of demoDb.games.filter((x) => x.xxmi && x.viaXxmi && (!ids.length || ids.includes(x.id)))) {
        loaders.set(g.id, { importerDir: g.importerDir, modsDir: g.modsDir, viaXxmi: g.viaXxmi, importerVersion: g.importerVersion, importerLatest: g.importerLatest });
        if (g.modsDir) kept.push(g.modsDir);
        Object.assign(g, { importerDir: null, modsDir: null, viaXxmi: false, importerVersion: null, importerLatest: null });
      }
      if (!ids.length) xxmiFound = false;
      return { games: gamesNow(), kept };
    },
    xxmi_open: () => undefined,
    launch_config_get: ({ game }) => launchConfig(String(game)),
    launch_config_set: async ({ game, config }) => {
      await demoWait(150);
      const prev = launchConfig(String(game));
      const sent = config as LaunchConfig;
      // like launch.rs: the form never changes the signed settings
      const dll = prev.dll && sent.dll ? { ...sent.dll, libraries: prev.dll.libraries, unsafeMode: prev.dll.unsafeMode } : prev.dll;
      const next = { ...sent, dll, locked: prev.locked, xxmiAvailable: prev.xxmiAvailable };
      configs.set(String(game), next);
      return next;
    },
    launch_unsafe_off: async ({ game }) => {
      await demoWait(150);
      const prev = launchConfig(String(game));
      const next: LaunchConfig = { ...prev, dll: prev.dll && { ...prev.dll, unsafeMode: false },
        locked: { ...prev.locked, "dll.unsafeMode": "Only XXMI Launcher can turn this on" } };
      configs.set(String(game), next);
      return next;
    },
    dev_status: ({ game }): DevStatus => {
      const dir = demoDb.games.find((g) => g.id === game)?.importerDir ?? `${ROOT}\\ZZMI`;
      return {
        log: { path: `${dir}\\d3d11_log.txt`, files: 1, bytes: 48_213 },
        shaderCache: { path: `${dir}\\ShaderCache`, files: shaderCache ? 1840 : 0, bytes: shaderCache },
        shaderFixes: { path: `${dir}\\ShaderFixes`, files: 12, bytes: 96_400 },
        frameDumps: { path: dir, files: frameDumps ? 3200 : 0, bytes: frameDumps },
        d3dxIni: `${dir}\\d3dx.ini`, d3dxUserIni: `${dir}\\d3dx_user.ini`, wipedBak: `${dir}\\d3dx_user.ini.wiped.bak`,
      };
    },
    dev_log_tail: ({ lines }) => LOG.slice(-Number(lines || 400)).join("\n"),
    dev_clear_shader_cache: () => { const b = shaderCache; shaderCache = 0; return b; },
    dev_clear_frame_dumps: () => { const b = frameDumps; frameDumps = 0; return b; },
    dev_reload: ({ game }) => {
      if (!running.has(String(game))) throw { kind: "invalid", message: `${demoDb.games.find((g) => g.id === game)?.name ?? "The game"} isn't running` };
      demoLoaded(String(game));
    },
    dev_reload_waiting: () => [...waiting],
    dev_wipe_user_config: () => true,
    dev_unwipe_user_config: () => undefined,
    app_data_dir: () => ROOT.replace("XXMI Launcher", "gachamod"),
    save_look: () => undefined,
    first_screen_next: () => undefined,
    first_screen_save: () => undefined,
    setup_available: () => true,
    setup_open: () => undefined,
    app_reset: () => undefined,
    app_relaunch: () => { location.reload(); },
    setup_games: () => firstPicked.splice(0),
    // the command line: in the browser there's nothing to run, only what Settings shows about it
    cli_info: (): CliInfo => ({ run: CLI, missing: false, guide: `# Managing my mods with gachamod-cli\n\nRun it like this:\n\n    ${CLI} status\n`, onPath: cliOnPath, admin: false }),
    cli_terminal: () => demoWait(300),
    cli_set_path: async ({ on }) => { await demoWait(300); cliOnPath = !!on; return cliOnPath; },
    cli_commands: () => [
      { name: "library_list", about: "The mods of a game. From the database.", args: [{ name: "game", type: "text" }] },
      { name: "mod_get", about: "", args: [{ name: "game", type: "text" }, { name: "id", type: "text" }] },
      { name: "mods_remove", about: "", args: [{ name: "game", type: "text" }, { name: "ids", type: "list of text" }] },
      { name: "settings_set", about: "", args: [{ name: "key", type: "text" }, { name: "value", type: "text" }] },
      { name: "game_launch", about: "", args: [{ name: "game", type: "text" }, { name: "vanilla", type: "true or false" }] },
      { name: "install_local", about: "", args: [{ name: "game", type: "text" }, { name: "paths", type: "list of text" }, { name: "choose", type: "list of text" }] },
      { name: "queue_add", about: "", args: [{ name: "req", type: "QueueRequest" }] },
      { name: "imm_takeover", about: "", args: [{ name: "game", type: "text" }] },
      { name: "cli_say", about: "", args: [] },
    ],
    integrations_get: () => integrationsState.map((i) => ({ ...i })),
    integration_set: ({ id, on }) => {
      const i = integrationsState.find((x) => x.id === id);
      if (i) { i.ours = !!on; i.owner = null; }
      return integrationsState.map((x) => ({ ...x }));
    },
    // settings file: the browser has no file dialogs, so these only answer if called directly
    settings_export: () => ({ games: demoDb.games.length, profiles: 2, settings: demoDb.settings.size }),
    settings_import_preview: (): ImportSummary => demoImport(""),
    settings_import: async (): Promise<ImportSummary> => { await demoWait(300); return demoImport("demo-backup.json"); },
    settings_import_undo: () => ({}),
    // updates: a pretend newer release so the About section has something to show
    app_update_check: async (): Promise<UpdateCheck> => { await demoWait(500); return demoUpdate(); },
    app_update_status: (): UpdateCheck => demoUpdate(),
    app_update_done: () => null,
    app_update_install: async () => {
      const total = 9_400_000;
      for (let done = 0; done <= total; done += total / 10) { demoEmit("app-update-progress", { done, total }); await demoWait(150); }
      throw { kind: "invalid", message: "The demo can't install updates. The app would close, update, and open again now" };
    },
  });
}

const CLI = "\"C:\\Users\\Player\\AppData\\Local\\gachamod\\gachamod-cli.exe\"";
let cliOnPath = false;

function demoUpdate(): UpdateCheck {
  return {
    current: "0.1.0-demo", reachable: true, available: true, ready: false,
    release: { version: "0.2.0", name: "gachamod 0.2.0", url: "https://github.com/imanimal/gachamod/releases/tag/v0.2.0", notes: "Settings export and import. Update check.", publishedAt: null,
      kind: "next", force: false },
  };
}

function demoImport(backup: string): ImportSummary {
  return {
    appVersion: "0.1.0", exportedAt: Math.floor(Date.now() / 1000) - 86_400, settings: 4, games: ["Zenless Zone Zero"],
    newProfiles: ["Summer (ZZZ)"], replacedProfiles: ["Default (ZZZ)"], skippedPaths: ["Genshin Impact game folder: D:\\Games\\Genshin Impact Game"],
    missingMods: 2, missingNames: ["Ellen Maid", "Neon Burnice"], ui: {}, backup,
  };
}
