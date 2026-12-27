// Demo mods that bring a program or a Lua script (the scenario "code"): real ones from GameBanana in both Unreal games, on and waiting for the one
// yes to their loader. The real rules: gacha-core paks/code.rs. Owner: LIBRARY area.
import { demoEmit, registerDemo } from "../tauri";
import type { CodeState, IniValue, ModEntry } from "../api";
import { demoDb, demoWait } from "./db";
import { scenario } from "./scenario";

type Row = [gbId: number, name: string, by: string, picture: string, version: string, updated: number, loader: "asi" | "ue4ss"];
const ROWS: Record<string, Row[]> = {
  sp: [[760266, "Cursor Lock", "TheUnLucky", "530-90_6b280539e3c63.jpg", "1.1.0", 1797784988, "asi"],
    [758446, "Chest Lines", "Asashiina", "530-90_6b2397764038b.jpg", "1.0", 1797495074, "ue4ss"],
    [756981, "Native PS5/4 Controller", "MaTaReaL", "530-90_6b1ffeab47bc1.jpg", "1.3.1", 1797259246, "asi"]],
  nte: [[762946, "Sprint Without Dodge", "InfinityS-iwnl-", "530-90_6b2da7c173bf1.jpg", "1.0", 1798154275, "ue4ss"],
    [762949, "Custom Weather Odds", "InfinityS-iwnl-", "530-90_6b2daa4437e01.jpg", "1.0", 1798154903, "ue4ss"],
    [762953, "PC Time Sync", "InfinityS-iwnl-", "530-90_6b2dabeaed2dc.jpg", "1.0", 1798155357, "ue4ss"],
    [762959, "Minute Clock", "InfinityS-iwnl-", "530-90_6b2dad462ad72.jpg", "1.0", 1798155676, "ue4ss"],
    [762968, "Stay Close Camera", "InfinityS-iwnl-", "530-90_6b2db2eedfcdb.jpg", "1.0", 1798157094, "ue4ss"],
    [752157, "NTECarTaxi", "darazu", "530-90_6b15d02f88d03.jpg", "1.1", 1796591747, "ue4ss"]],
};
const id = (gb: number) => gb.toString(16).padStart(32, "0");
const key = (game: string) => `${game}.programs`;

/** Those mods of a game, when the scenario has them. */
export function codeSeeds(game: string, like: ModEntry | undefined): ModEntry[] {
  if (!scenario().code || !like) return [];
  const root = like.path.slice(0, like.path.length - like.relPath.replace(/\//g, "\\").length);
  return (ROWS[game] ?? []).map(([gb, name, submitter, picture, version, updated]) => {
    const folder = name.replace("/", "-");
    return { ...like, id: id(gb), name, folder, relPath: `Other/${folder}`, path: `${root}Other\\${folder}`, group: "Other", character: null, enabled: true, version,
      preview: `https://images.gamebanana.com/img/ss/mods/${picture}`, thumb: null, installedAt: updated + 86400, sizeBytes: 21_000, fileCount: 3, iniCount: 1, favorite: false, tags: [], notes: null, conflicts: 0, updateAvailable: false, outfit: null, code: true, codeOnly: true,
      source: { site: "gamebanana", modId: gb, fileId: null, url: `https://gamebanana.com/mods/${gb}`, submitter, fileName: null, remoteUpdated: updated } };
  });
}
/** One went on or off: the backend looks at the game's folder a moment later and says what it found. */
export function codeSwitched(game: string, m: ModEntry) { if (m.code) window.setTimeout(() => demoEmit("code-mods", { game }), 400); }

function state(game: string): CodeState {
  const said = demoDb.settings.get(key(game)), on = (demoDb.mods.get(game) ?? []).filter((m) => m.code && m.enabled), loader = (m: ModEntry) => ROWS[game]?.find((r) => id(r[0]) === m.id)?.[6] ?? "asi";
  const waiting = said === "1" ? [] : on;
  return { waiting: waiting.map((m) => ({ id: m.id, name: m.name })), needs: waiting.length ? ["asi", ...(waiting.some((m) => loader(m) === "ue4ss") ? ["ue4ss"] : [])] : [], yes: said === "1", saidNo: said === "0", strange: [], clashes: [], missing: [] };
}

/** The controller mod's ini, as its author ships it. */
const PAD = { file: "SilverPalaceDualSense.ini", values: Object.entries({ LeftDeadzone: "0.14", RightDeadzone: "0.14", TriggerThreshold: "0.12", RumbleStrength: "1.0", TouchpadAsSpecialLeft: "1", CreateAsSpecialLeft: "0",
  LightbarR: "110", LightbarG: "175", LightbarB: "255", TriggerMode: "1", TriggerStrength: "35", PreloadPS5Icons: "1", ForcePS5Icons: "1", RefreshPulseMode: "1", ChainLoadDLL: "", EnableLog: "1" }).map(([key, value]) => ({ section: "DualSense", key, value })) };
const inisOf = (mod: string) => (mod === id(756981) ? [structuredClone(PAD)] : []);

export const registerCodeDemo = () => registerDemo({
  code_settings: ({ id: mod }) => inisOf(String(mod)),
  code_settings_set: async ({ id: mod, values }) => {
    await demoWait(120);
    for (const v of values as IniValue[]) { const at = PAD.values.find((x) => x.key === v.key); if (at) at.value = v.value; }
    return inisOf(String(mod));
  },
  code_state: ({ game }) => state(String(game)),
  code_set: async ({ game, on }) => {
    if (on) for (let i = 1; i <= 8; i++) { await demoWait(150); demoEmit("pak-loader-progress", { part: i / 8 }); }
    demoDb.settings.set(key(String(game)), on ? "1" : "0");
    demoEmit("code-mods", { game });
  },
  code_mine: async () => { await demoWait(200); },
  code_prefer: async () => { await demoWait(200); },
});
