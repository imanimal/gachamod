// The demo backend's shared in-memory data, so every area's demo handlers see the same games, mods and profiles
// (an install in ONLINE's demo shows up in LIBRARY's list). Owner: skeleton; areas may add fields and seed data.
import type { Character, GameState, ModEntry, Profile } from "../api";
import { demoEmit } from "../tauri";
import { firstScenario, scenario } from "./scenario";
import { slowNow } from "./slow";

const game = (g: Partial<GameState> & Pick<GameState, "id" | "name" | "short" | "importer" | "gamebananaId" | "accent">): GameState => ({
  xxmi: g.importer !== "3DMigoto" && g.importer !== "Unreal", gbCharacterCategory: null, theme: "default", installed: false, gameDir: null, importerDir: null, modsDir: null,
  viaXxmi: false, importerVersion: null, importerLatest: null, shown: false, running: false, modCount: 0, enabledCount: 0, reloadKey: "F10", ...g,
});

const xx = (code: string) => `C:\\Users\\Player\\AppData\\Roaming\\XXMI Launcher\\${code}`;

export const demoDb = {
  games: [
    game({ id: "gi", name: "Genshin Impact", short: "Genshin", importer: "GIMI", gamebananaId: 8552, gbCharacterCategory: 18140, accent: "#d3bc8e", theme: "gi",
      installed: true, gameDir: "C:\\Program Files\\HoYoPlay\\games\\Genshin Impact Game", importerDir: xx("GIMI"), modsDir: `${xx("GIMI")}\\Mods`, viaXxmi: true,
      importerVersion: "8.7.8", importerLatest: "8.8.1", shown: true }),
    game({ id: "hsr", name: "Honkai: Star Rail", short: "Star Rail", importer: "SRMI", gamebananaId: 18366, gbCharacterCategory: 22832, accent: "#a596f5", theme: "hsr",
      ...(firstScenario ? { installed: true, gameDir: "C:\\Program Files\\HoYoPlay\\games\\Star Rail Games", importerDir: xx("SRMI"), modsDir: `${xx("SRMI")}\\Mods`, viaXxmi: true,
        importerVersion: "2.1.0", importerLatest: "2.1.0", shown: true } : {}) }),
    game({ id: "zzz", name: "Zenless Zone Zero", short: "ZZZ", importer: "ZZMI", gamebananaId: 19567, gbCharacterCategory: 30305, accent: "#ff7a1c", theme: "zzz",
      installed: true, gameDir: "C:\\Program Files\\HoYoPlay\\games\\ZenlessZoneZero Game", importerDir: xx("ZZMI"), modsDir: `${xx("ZZMI")}\\Mods`, viaXxmi: true,
      importerVersion: "1.5.0", importerLatest: "1.5.0", shown: true }),
    game({ id: "ww", name: "Wuthering Waves", short: "WuWa", importer: "WWMI", gamebananaId: 20357, gbCharacterCategory: 29524, accent: "#e9d58a", theme: "ww",
      installed: true, gameDir: "C:\\Program Files\\Wuthering Waves\\Wuthering Waves Game", importerDir: xx("WWMI"), modsDir: `${xx("WWMI")}\\Mods`, viaXxmi: true,
      importerVersion: "0.9.8", importerLatest: "0.9.8", shown: true }),
    game({ id: "hi3", name: "Honkai Impact 3rd", short: "HI3", importer: "HIMI", gamebananaId: 10349, gbCharacterCategory: 23620, accent: "#59c3f5", theme: "hi3",
      ...(scenario().hi3 || firstScenario ? { installed: true, gameDir: "C:\\Program Files\\HoYoPlay\\games\\Honkai Impact 3rd game", importerDir: xx("HIMI"), modsDir: `${xx("HIMI")}\\Mods`, viaXxmi: true,
        importerVersion: "1.2.0", importerLatest: "1.2.0", shown: true } : {}) }),
    game({ id: "ef", name: "Arknights: Endfield", short: "Endfield", importer: "EFMI", gamebananaId: 21842, gbCharacterCategory: 42770, accent: "#f2e33a", theme: "ef",
      installed: true, gameDir: "C:\\Program Files\\GRYPHLINK\\games\\EndField Game", importerDir: xx("EFMI"), modsDir: `${xx("EFMI")}\\Mods`, viaXxmi: true,
      importerVersion: "1.2.3", importerLatest: "1.2.3", shown: true }),
    game({ id: "sp", name: "Silver Palace", short: "Silver Palace", importer: "Unreal", reloadKey: "", gamebananaId: 24145, gbCharacterCategory: 52707, accent: "#d9b765", theme: "sp",
      ...(scenario().sp || firstScenario ? { installed: true, gameDir: "C:\\Program Files\\SilverPalaceLauncherGlobal\\Silver Palace", modsDir: "C:\\Users\\you\\AppData\\Roaming\\gachamod\\Silver Palace\\Mods", shown: true } : {}) }),
    game({ id: "nte", name: "Neverness to Everness", short: "NTE", importer: "Unreal", reloadKey: "", gamebananaId: 23012, gbCharacterCategory: 37906, accent: "#fe478f", theme: "nte",
      ...(scenario().nte || firstScenario ? { installed: true, gameDir: "C:\\Program Files\\Neverness To Everness", modsDir: "C:\\Users\\you\\AppData\\Roaming\\gachamod\\Neverness to Everness\\Mods", shown: true, loaderSeen: null } : {}) }),
    game({ id: "pgr", name: "Punishing: Gray Raven", short: "PGR", importer: "3DMigoto", gamebananaId: 19942, gbCharacterCategory: 35542, accent: "#e8433d" }),
    game({ id: "p5x", name: "Persona 5: The Phantom X", short: "P5X", importer: "3DMigoto", gamebananaId: 20149, accent: "#e6001a" }),
    game({ id: "gf2", name: "Girls' Frontline 2: Exilium", short: "GF2", importer: "3DMigoto", gamebananaId: 19494, accent: "#f0a33a" }),
    game({ id: "idv", name: "Identity V", short: "IDV", importer: "3DMigoto", gamebananaId: 19670, accent: "#b9a77a" }),
    game({ id: "ss", name: "Stella Sora", short: "Stella", importer: "3DMigoto", gamebananaId: 23629, accent: "#7fb7ff" }),
    game({ id: "at", name: "Action Taimanin", short: "Taimanin", importer: "3DMigoto", gamebananaId: 26307, accent: "#c05cff" }),
  ] as GameState[],
  /** Mods per game id. Seeded by LIBRARY's demo (demo/library.ts). */
  mods: new Map<string, ModEntry[]>(),
  /** What each other manager has on a new player's PC (scenario.ts), by "game|manager": in `mods` once it's brought in. */
  stock: new Map<string, ModEntry[]>(),
  characters: new Map<string, Character[]>(),
  /** Characters marked as owned, per game (LIBRARY). */
  owned: new Map<string, Set<string>>(),
  profiles: new Map<string, Profile[]>(),
  settings: new Map<string, string>(),
};

/** How a game's demo mods are shared out on that PC, so what the first start counts is what comes in. JASM keeps its own in
 *  the game's Mods folder. */
const SHARES: Record<string, Record<string, number>> = {
  gi: { jasm: 0.15, imm: 0.2, gimm: 0.4, d3dxsm: 0.25 },
  zzz: { imm: 0.35, nrmm: 0.2, xxmm: 0.25, wzmm: 0.08, butler: 0.12 },
  hsr: { modswapper: 1 },
  sp: { aurora: 0.45, silverium: 0.25, spmm: 0.2, byhand: 0.1 },
  nte: { aurora: 0.8, byhand: 0.2 },
};
/** The same for somebody without a manager, in folders of their own. */
const BY_HAND: typeof SHARES = { gi: { "loader-1": 0.7, "loader-2": 0.3 }, zzz: { "loader-3": 1 } };
export function demoStock(game: string, list: ModEntry[]) {
  let at = 0, sum = 0;
  for (const [manager, part] of Object.entries((firstScenario === "loader" ? BY_HAND : SHARES)[game] ?? {})) {
    const from = at;
    at = Math.round((sum += part) * list.length);
    demoDb.stock.set(`${game}|${manager}`, list.slice(from, at));
  }
  demoDb.mods.set(game, []);
}
export const demoHas = (game: string, manager: string): ModEntry[] => demoDb.stock.get(`${game}|${manager}`) ?? [];
/** A manager's mods come in. Outside the first start they are there already. */
export function demoBroughtIn(game: string, manager: string): string[] {
  const list = demoHas(game, manager);
  demoDb.mods.set(game, [...(demoDb.mods.get(game) ?? []), ...list]);
  demoDb.stock.delete(`${game}|${manager}`);
  return list.map((m) => m.id);
}
/** And go back out again with Undo. */
export function demoTakenOut(game: string, manager: string, ids: string[]) {
  const all = demoDb.mods.get(game) ?? [];
  demoDb.stock.set(`${game}|${manager}`, all.filter((m) => ids.includes(m.id)));
  demoDb.mods.set(game, all.filter((m) => !ids.includes(m.id)));
}

export const demoNow = () => Math.floor(Date.now() / 1000);
export const demoId = () => Math.random().toString(16).slice(2).padEnd(32, "0").slice(0, 32);
export const demoWait = (ms = 220) => new Promise((r) => setTimeout(r, ms));
/** A wait that counts things as it goes, like a long command in the core (gacha-core progress.rs): 12 of 24. With the
 *  demo slowed down (slow.ts), the counting takes that long too. */
export async function demoCount(key: string, total: number, ms: number) {
  for (let done = 0; done < total; done++) {
    demoEmit("work-progress", { key, value: done / total, done, total });
    await demoWait(Math.max(ms, slowNow()) / total);
  }
}

/** Which version of a mod's sets was picked, by "<game>|<modId>" (gacha-core paks/checks.rs). */
export const versionPicks = new Map<string, string>();

/** What the running games of the demo (system.ts) hear from its library. */
export const gameHooks: { changed?: (game: string) => void } = {};
