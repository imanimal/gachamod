// Demo handlers for moving from other managers (lib/api/migrate.ts). Owner: MODTOOLS area.
import { registerDemo } from "../tauri";
import { demoBroughtIn, demoCount, demoDb, demoHas, demoId, demoTakenOut, demoWait } from "./db";
import { demoNoPresets, demoPresets } from "./library";
import { demoLog, firstScenario, onDemoReset, scenario } from "./scenario";
import type { MigrateOptions, MigrateResult, MigrateUndo, OtherManager, TakenSetting } from "../api/migrate";
import type { QueueRequest } from "../api/online";

const done = new Set<string>();
onDemoReset(() => done.clear());

const found = (game: string, picked: string | null): OtherManager[] => {
  const all: OtherManager[] = [];
  if (scenario().others && game === "zzz") {
    all.push({ id: "xxmm", name: "XX Mod Manager", place: "%APPDATA%\\xx-mod-manager\\config.json", library: "D:\\ZZZ Mod Source", inside: 6, outside: 14, outsideBytes: 2_340_000_000, presets: 3, details: 0, running: false, notes: [] });
    all.push({ id: "wzmm", name: "WZMM", place: "%APPDATA%\\wzmm", library: "C:\\XXMI\\ZZMI\\dismods", inside: 0, outside: 4, outsideBytes: 410_000_000, presets: 1, details: 0, running: false, notes: [] });
  }
  if (scenario().others && game === "gi") {
    all.push({ id: "jasm", name: "JASM", place: "%LOCALAPPDATA%\\JASM\\ApplicationData_Genshin", library: null, inside: 31, outside: 0, outsideBytes: 0, presets: 4, details: 0, running: false, notes: [],
      settings: [{ what: "language", value: "ja", count: 1 }, { what: "scheme", value: "light", count: 1, key: "gm.schemeMode" }, { what: "hidden", value: "diluc, amber", count: 2 }], left: ["pinned", "commands"] });
    all.push({ id: "gimm", name: "GIMM", place: "%APPDATA%\\gimm\\config.json", library: "D:\\Mod_Collection", inside: 5, outside: 22, outsideBytes: 3_900_000_000, presets: 0, details: 0, running: scenario().running, notes: [] });
  }
  if (scenario().others && game === "zzz") {
    all.push({ id: "moddeck", name: "ModDeck", place: "%APPDATA%\\ModDeck", library: null, inside: 26, outside: 0, outsideBytes: 0, presets: 2, details: 0, running: false, notes: [] });
    all.push({ id: "butler", name: "Mod 管家", place: "%USERPROFILE%\\.mod-manager\\config.json", library: "C:\\XXMI\\ZZMI\\Mod Repository", inside: 18, outside: 6, outsideBytes: 620_000_000, presets: 1, details: 0, running: false, notes: [] });
  }
  if (scenario().others && game === "gi") {
    all.push({ id: "d3dxsm", name: "d3dxSkinManage", place: "%USERPROFILE%\\Desktop\\d3dxSkinManage", library: "%USERPROFILE%\\Desktop\\d3dxSkinManage\\home\\Genshin\\work\\Mods", inside: 0, outside: 24, outsideBytes: 1_150_000_000, presets: 0, details: 0, running: false, notes: [] });
    all.push({ id: "nahida", name: "Nahida Desktop", place: "%USERPROFILE%\\.nahida-desktop\\data.db", library: null, inside: 20, outside: 0, outsideBytes: 0, presets: 2, details: 0, running: false, notes: [] });
  }
  if (scenario().others && game === "hsr") {
    all.push({ id: "modswapper", name: "Simple ModSwapper", place: "C:\\XXMI\\SRMI\\disabledMods", library: "C:\\XXMI\\SRMI\\disabledMods", inside: 0, outside: 9, outsideBytes: 380_000_000, presets: 0, details: 0, running: false, notes: [] });
  }
  if (scenario().others && game === "sp") {
    all.push({ id: "aurora", name: "Aurora Launcher", place: "C:\\Program Files\\SilverPalaceLauncherGlobal\\Silver Palace\\SilverPalace\\Content\\Paks\\AuroraMods", library: "C:\\Program Files\\SilverPalaceLauncherGlobal\\Silver Palace\\SilverPalace\\Content\\Paks\\AuroraMods", inside: 0, outside: 9, outsideBytes: 62_000_000, presets: 0, details: 0, running: false, notes: [],
      settings: [{ what: "zoom", value: "1.25", count: 1, key: "gm.zoom" }, { what: "reshade", value: "ReShadePreset", count: 1 }, { what: "optiscaler", value: "", count: 1 }] });
    all.push({ id: "silverium", name: "Silverium", place: "%APPDATA%\\Silverium", library: "%APPDATA%\\Silverium\\Library", inside: 0, outside: 5, outsideBytes: 38_000_000, presets: 2, details: 0, running: false, notes: [],
      settings: [{ what: "hideAdult", value: "hide", count: 1 }], args: "-dx11 -windowed", left: ["graphics"] });
    all.push({ id: "spmm", name: "Silver Palace Mod Manager", place: "D:\\Tools\\SilverPalaceModManager", library: "D:\\Tools\\SilverPalaceModManager\\data\\library", inside: 0, outside: 4, outsideBytes: 21_000_000, presets: 0, details: 0, running: false, notes: [] });
    all.push({ id: "byhand", name: "the game's folder", place: "C:\\Program Files\\SilverPalaceLauncherGlobal\\Silver Palace\\SilverPalace\\Mods\\SpLocalContent", library: "C:\\Program Files\\SilverPalaceLauncherGlobal\\Silver Palace\\SilverPalace\\Mods\\SpLocalContent", inside: 0, outside: 2, outsideBytes: 9_000_000, presets: 0, details: 0, running: false, notes: [] });
  }
  if (scenario().others && game === "nte") {
    const paks = "C:\\Program Files\\Neverness To Everness\\Client\\WindowsNoEditor\\HT\\Content\\Paks";
    all.push({ id: "aurora", name: "Aurora Launcher", place: `${paks}\\AuroraMods`, library: `${paks}\\AuroraMods`, inside: 0, outside: 12, outsideBytes: 486_000_000, presets: 0, details: 0, running: false, notes: [] });
    all.push({ id: "byhand", name: "the game's folder", place: `${paks}\\~mods`, library: `${paks}\\~mods`, inside: 0, outside: 3, outsideBytes: 71_000_000, presets: 0, details: 0, running: false, notes: [] });
  }
  if (picked) all.push({ id: "ssi", name: "SkinSelectImpact", place: picked, library: null, inside: 12, outside: 0, outsideBytes: 0, presets: 2, details: 0, running: false, notes: [] });
  // IMM's own "stop using IMM" put its mods back in Mods: only its presets are left to bring in
  if (scenario().others && game === "zzz") {
    all.push({ id: "imm", name: "Integrated Mod Manager", place: "%LOCALAPPDATA%\\Integrated Mod Manager (IMM)\\configZZ.json", library: null, inside: 0, outside: 0, outsideBytes: 0, presets: 3, details: 0, running: false, notes: [] });
  }
  if (firstScenario === "loader") {
    const folder = (id: string, name: string, rest: string, notes: string[] = []): OtherManager => ({ id, name, place: `C:\\Users\\you\\${rest}${name}`, library: null, inside: 0, outside: 0, outsideBytes: 0, presets: 0, details: 0, folder: true, running: false, notes });
    if (game === "gi") all.push(folder("loader-1", "Desktop\\GIMI", "", ["3DMigoto Loader is open and would load the mods a second time. Close it before you play"]), folder("loader-2", "Old mods\\3dmigoto-GIMI-for-playing-mods", "Downloads\\"));
    if (game === "zzz") all.push(folder("loader-3", "Downloads\\ZZMI", ""));
  }
  // on a new player's PC each one has its share of the mods that come in, and JASM's sit in Mods
  if (firstScenario) for (const m of all) {
    const has = demoHas(game, m.id);
    Object.assign(m, { outside: has.length, outsideBytes: has.reduce((n, x) => n + x.sizeBytes, 0), inside: m.id === "jasm" ? demoDb.mods.get(game)?.length ?? 0 : 0 });
  }
  return all.filter((m) => !done.has(`${game}|${m.id}`));
};

/** Downloads for preset mods that aren't on this PC (IMM knew their GameBanana pages). */
const demoDownloads = (game: string, n: number): QueueRequest[] => Array.from({ length: n }, (_, i) => ({
  game: game as QueueRequest["game"], gbModId: 600_000 + i, fileId: 0, url: "", fileName: "", size: 0,
  meta: { name: `Preset mod ${i + 1}`, source: { site: "gamebanana", modId: 600_000 + i, url: `https://gamebanana.com/mods/${600_000 + i}` } } as QueueRequest["meta"],
}));

export function registerMigrateDemo() {
  registerDemo({
    migrate_detect: async ({ game, picked }): Promise<OtherManager[]> => {
      await demoWait(300);
      return found(String(game), picked ? String(picked) : null);
    },
    migrate_import: async ({ game, manager, options }): Promise<MigrateResult> => {
      const m = found(String(game), null).find((x) => x.id === manager);
      if (!m) throw { kind: "invalid", message: "That manager has nothing for this game anymore. Look again" };
      if (m.running) throw { kind: "conflict", message: `Close ${m.name} first. It could change the mod folders while gachamod reads them` };
      const mode = (options as MigrateOptions).mode;
      await demoCount("migrate_import", m.outside + m.inside || m.presets, mode === "move" ? 900 : 1800);
      done.add(`${String(game)}|${m.id}`);
      demoLog(`Migrate ${m.name} (${String(game)}, ${mode}): ${m.outside} placed from ${m.library ?? m.place}, ${m.presets} presets`);
      const added = firstScenario ? demoBroughtIn(String(game), m.id) : Array.from({ length: m.outside }, demoId);
      const profiles = Array.from({ length: m.presets }, (_, i) => (i === 0 ? `Default (${m.name})` : `Preset ${i + 1}`));
      const count = (n: number, one: string) => (n === 1 ? `1 ${one}` : `${n} ${one}s`);
      const head = added.length
        ? `Brought in ${count(added.length, "mod")}${profiles.length ? ` and ${count(profiles.length, "profile")}` : ""} from ${m.name}`
        : `Made ${count(profiles.length, "profile")} from ${m.name}'s presets`;
      const notes = [head];
      if (mode === "copy" && m.inside && m.library) notes.push(`${m.inside} mods still load from ${m.name}'s folder, so it keeps working`);
      const settings: TakenSetting[] = [...m.settings ?? []];
      if ((options as MigrateOptions).args && m.args) settings.push({ what: "args", value: m.args, count: 1 });
      const window = settings.flatMap((s): Array<[string, string]> => (s.key ? [[s.key, s.value]] : []));
      const undo: MigrateUndo = { ...(settings.length ? { settings: { keys: [], window, files: [], xxmiArgs: null } } : {}), game: String(game), manager: m.id, placed: added.map((id) => ({ id, at: "", from: "", moved: mode === "move", link: null })), profiles: firstScenario ? demoPresets(String(game), profiles) : profiles.map((_, i) => 900 + i), sidecars: [], turnedOff: [] };
      return { manager: m.name, added, profiles, notes, undo, settings, downloads: m.id === "imm" ? demoDownloads(String(game), 7) : [] };
    },
    migrate_download: async ({ downloads }): Promise<{ queued: number; notes: string[] }> => {
      await demoWait(700);
      const list = downloads as QueueRequest[];
      demoLog(`Queued ${list.length} preset mods from GameBanana`);
      return { queued: Math.max(0, list.length - 1), notes: list.length > 1 ? ["GameBanana doesn't have Preset mod 1 anymore"] : [] };
    },
    migrate_undo: async ({ undo }): Promise<string[]> => {
      const u = undo as MigrateUndo;
      await demoCount("migrate_undo", u.placed.length + u.profiles.length, 600);
      done.delete(`${u.game}|${u.manager}`);
      if (firstScenario) { demoTakenOut(String(u.game), u.manager, u.placed.map((p) => p.id)); demoNoPresets(String(u.game), u.profiles); }
      demoLog(`Undid the move from ${u.manager} (${u.game}): ${u.placed.length} folders, ${u.profiles.length} profiles`);
      return [];
    },
  });
}
