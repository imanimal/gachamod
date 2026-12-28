// The setup window's calls to src-setup (src-setup/src/main.rs). In a browser (npm run dev, then /setup.html) they
// are faked so every screen can be seen: ?mode=install|maintain|uninstall|repair|apply, ?theme=zzz, ?scheme=light,
// ?installed=0.1.0 (a version, or "none"), ?mods=sp,nte (games whose mods lie in gachamod's data, or "none") and ?ingame=sp,nte
// (the ones with mods in the game), ?latest=0.1.2 (GitHub's Latest) with ?kind=revert, ?found=zzz,gi (games on
// this PC, or "none"), ?offline=1, ?running=1, ?fail=1,
// ?open=0 (an update installing as gachamod quits), ?quiet=1 and ?background=1 (an update from the background), ?slow=ms
// (every call takes that much longer).
import type { Look } from "./look";
import { HOLD, tied } from "../lib/activity";
import { t } from "../lib/i18n";

export type Mode = "install" | "maintain" | "uninstall" | "repair" | "apply";
export interface SetupInfo {
  mode: Mode;
  /** The version this setup installs. */
  version: string;
  /** It carries an installer (the download), rather than being the copy next to gachamod. */
  payload: boolean;
  installed: { dir: string; version: string | null; ok: boolean } | null;
  running: boolean;
  defaultDir: string;
  dataDirs: string[];
  /** The Mods folders in there, by the game's name. Deleting the data never takes them. */
  ownMods: { game: string; path: string }[];
  /** ReShade in the data stays too: XXMI loads it. */
  reshadeStays: boolean;
  /** The games (ids) with mods in them that gachamod can take out again. */
  inGames: string[];
  admin: boolean;
  desktop: boolean;
  /** The quickstart shortcut: starts the game gachamod last had open, with mods. */
  quickstart: boolean;
  look: Look;
  homepage: string;
  /** An update gachamod downloaded and handed over (`--apply`): its version, whether to open gachamod after, keep the
   * window hidden unless it fails (`--quiet`) and start gachamod after with only its tray icon (`--open-background`,
   * which src-setup does itself). */
  apply: { version: string | null; open: boolean; quiet: boolean; background: boolean } | null;
  /** The games a fresh install asks about, in the app's order (src-setup games.rs). */
  games: GameChoice[];
}
export interface GameChoice { id: string; name: string; short: string; accent: string }
/** GitHub's Latest release. `kind` is what latest.json calls it: next, fix or revert (null on older releases). `newer`: a newer build
 *  than this setup's, which the version alone can't say. */
export interface LatestRelease { version: string; kind: string | null; newer: boolean }
export interface Step { step: string; text: string; value: number | null; hold: string | null }
/** `games`: the games picked on the card, handed to a fresh install's first start. */
export interface InstallOpts { dir: string | null; desktop: boolean; quickstart: boolean; admin: boolean; games: string[] }

export const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** What the short calls do, in words for whatever was pressed for them (lib/clickWait.ts). The jobs show their steps. */
const WORDS: Record<string, string> = {
  open_app: t("Opening gachamod"), open_page: t("Opening your browser"), open_folder: t("Opening the file or folder"), open_recycle_bin: t("Opening the file or folder"),
  plain_installer: t("Opening the installer"), stop: t("Stopping the install"), latest: t("Looking on GitHub for a newer version"),
};
const call = <T,>(cmd: string, args?: Record<string, unknown>): Promise<T> => tied(run<T>(cmd, args), { what: WORDS[cmd] });
async function run<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri()) return demo(cmd, args) as Promise<T>;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const api = {
  info: () => call<SetupInfo>("info"),
  dataSize: () => call<number>("data_size"),
  /** The games on the card that are on this PC. */
  foundGames: () => call<string[]>("found_games"),
  install: (opts: InstallOpts) => call<string>("install", { opts }),
  repair: () => call<string>("repair"),
  /** Download GitHub's Latest gachamod and install it over the copy there, higher or lower. */
  update: () => call<string>("update"),
  /** Install the update gachamod handed over. */
  apply: () => call<string>("apply"),
  latest: () => call<LatestRelease>("latest"),
  /** Where gachamod goes when this folder is picked: into a folder of its own in it, unless it's empty or gachamod's already. */
  installDir: (picked: string) => call<string>("install_dir", { picked }),
  uninstall: (deleteData: boolean, takeMods: boolean) => call<{ left: string[]; mods: boolean; data: boolean } | undefined>("uninstall", { deleteData, takeMods }),
  stop: () => call<void>("stop"),
  openApp: (dir?: string) => call<void>("open_app", { dir: dir ?? null }),
  openPage: (url: string) => (inTauri() ? call<void>("open_page", { url }) : Promise.resolve(void window.open(url, "_blank"))),
  /** Show one of the folders in `dataDirs` or `ownMods` in Explorer. */
  openFolder: (path: string) => call<void>("open_folder", { path }),
  openRecycleBin: () => call<void>("open_recycle_bin"),
  /** Leave the language picked here for gachamod's next start. */
  keepLang: (lang: string) => call<void>("keep_lang", { lang }),
  plainInstaller: () => call<void>("plain_installer"),
  async onStep(f: (s: Step) => void): Promise<() => void> {
    if (!inTauri()) { demoListeners.add(f); return () => demoListeners.delete(f); }
    const { listen } = await import("@tauri-apps/api/event");
    return listen<Step>("setup-step", (e) => f(e.payload));
  },
  pickFolder(current: string): Promise<string | null> {
    return tied((async () => {
      if (!inTauri()) { await sleep(Number(q().get("slow") ?? 0)); return window.prompt("Install folder", current); }
      const { open } = await import("@tauri-apps/plugin-dialog");
      const r = await open({ directory: true, defaultPath: current, title: t("Install gachamod in") });
      return typeof r === "string" ? r : null;
    })(), { what: t("Waiting for you to pick a folder"), hold: HOLD.dialog });
  },
  async win(action: "show" | "minimize" | "close") {
    if (!inTauri()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const w = getCurrentWindow();
    if (action === "show") { await w.show(); await w.setFocus(); } else if (action === "minimize") await w.minimize(); else await w.close();
  },
};

// ── the browser demo ──

const demoListeners = new Set<(s: Step) => void>();
const q = () => new URLSearchParams(location.search);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const emit = (step: string, text: string, value: number | null = null, hold: string | null = null) => demoListeners.forEach((f) => f({ step, text, value, hold }));

async function steps(list: Array<[string, string, number]>) {
  for (const [step, text, ms] of list) {
    if (ms > 600) for (let i = 0; i <= 10; i++) { emit(step, `${text} (${Math.round(31 * i / 10)} of 31 MB)`, i / 10, "Windows security may be checking the new files."); await sleep(ms / 10); }
    else { emit(step, text); await sleep(ms); }
  }
  if (q().get("fail")) throw "The installer stopped partway. A newer gachamod may be installed, or a file in the folder is in use.";
  emit("done", "Done", 1);
}

async function demo(cmd: string, args?: Record<string, unknown>): Promise<unknown> {
  const p = q();
  await sleep(Number(p.get("slow") ?? 0));
  const mode = (p.get("mode") as Mode) ?? "install";
  const inst = p.get("installed") ?? (mode === "install" ? "none" : "0.1.1");
  const list = (name: string) => (p.get(name) ?? "sp,nte").split(",").filter((g) => g === "sp" || g === "nte");
  switch (cmd) {
    case "info": return {
      mode, version: "0.1.1", payload: mode === "install" || mode === "repair",
      installed: inst === "none" ? null : { dir: "C:\\Users\\you\\AppData\\Local\\gachamod", version: inst, ok: true },
      running: p.get("running") === "1" || mode === "apply", defaultDir: "C:\\Users\\you\\AppData\\Local\\gachamod",
      dataDirs: ["C:\\Users\\you\\AppData\\Roaming\\app.gachamod.desktop", "C:\\Users\\you\\AppData\\Local\\app.gachamod.desktop"],
      ownMods: list("mods").map((g) => (g === "sp" ? "Silver Palace" : "Neverness to Everness")).map((game) => ({ game, path: `C:\\Users\\you\\AppData\\Roaming\\app.gachamod.desktop\\${game}\\Mods` })),
      inGames: list("ingame"), reshadeStays: p.get("reshade") === "1",
      admin: true, desktop: true, quickstart: inst === "none", homepage: "https://github.com/imanimal/gachamod",
      apply: mode === "apply" ? { version: p.get("latest") ?? "0.1.2", open: p.get("open") !== "0" && p.get("background") !== "1", quiet: p.get("quiet") === "1", background: p.get("background") === "1" } : null,
      games: [
        { id: "gi", name: "Genshin Impact", short: "Genshin", accent: "#d3bc8e" }, { id: "hsr", name: "Honkai: Star Rail", short: "Star Rail", accent: "#a596f5" },
        { id: "zzz", name: "Zenless Zone Zero", short: "ZZZ", accent: "#ff7a1c" }, { id: "ww", name: "Wuthering Waves", short: "WuWa", accent: "#e9d58a" },
        { id: "hi3", name: "Honkai Impact 3rd", short: "HI3", accent: "#59c3f5" }, { id: "ef", name: "Arknights: Endfield", short: "Endfield", accent: "#f2e33a" },
        { id: "nte", name: "Neverness to Everness", short: "NTE", accent: "#fe478f" }, { id: "sp", name: "Silver Palace", short: "Silver Palace", accent: "#d9b765" },
      ],
      look: { theme: p.get("theme") ?? "default", scheme: p.get("scheme") === "light" ? "light" : p.get("scheme") === "dark" ? "dark" : null, source: p.get("theme") ? "link" : "default",
        game: p.get("theme") === "zzz" ? { id: "zzz", name: "Zenless Zone Zero", short: "ZZZ", importer: "ZZMI", accent: "#ff7a1c" }
          : p.get("theme") === "hi3" ? { id: "hi3", name: "Honkai Impact 3rd", short: "HI3", importer: "HIMI", accent: "#59c3f5" }
          : p.get("theme") === "nte" ? { id: "nte", name: "Neverness to Everness", short: "NTE", importer: "Unreal", accent: "#fe478f" }
          : p.get("theme") === "sp" ? { id: "sp", name: "Silver Palace", short: "Silver Palace", importer: "Unreal", accent: "#d9b765" } : null },
    } satisfies SetupInfo;
    case "data_size": await sleep(700); return 2_576_980_378;
    case "found_games": { await sleep(300); const f = p.get("found") ?? "zzz,gi"; return f === "none" ? [] : f.split(","); }
    case "install": await steps([["unpack", "Unpacking the installer", 400], ["copy", "Copying gachamod", 1600]]); return "C:\\Users\\you\\AppData\\Local\\gachamod";
    case "latest": await sleep(900); if (p.get("offline")) throw "Couldn't reach GitHub. Check your internet connection."; return { version: p.get("latest") ?? "0.1.2", kind: p.get("kind"), newer: p.get("newer") === "1" };
    case "update": await steps([["download", `Downloading gachamod ${p.get("latest") ?? "0.1.2"}`, 1800], ["verify", "Checking the download", 500], ["copy", "Updating gachamod", 1200]]); return "C:\\Users\\you\\AppData\\Local\\gachamod";
    case "apply": await steps([["verify", "Checking the download", 500], ["close", "Waiting for gachamod to close", 700], ["copy", "Updating gachamod", 1600]]); return "C:\\Users\\you\\AppData\\Local\\gachamod";
    case "repair": await steps([["download", "Downloading gachamod 0.1.1", 1800], ["verify", "Checking the download", 500], ["copy", "Putting back gachamod", 1200]]); return "";
    // like src-setup files.rs, where an empty folder, one called gachamod and one with gachamod in it are used as they are
    case "install_dir": return /\\(gachamod|empty)$/i.test(String(args?.picked)) ? args?.picked : `${String(args?.picked).replace(/\\$/, "")}\\gachamod`;
    case "uninstall": await steps([["remove", "Removing gachamod", 900], ...(args?.takeMods ? [["mods", "Taking the mods out of the games", 500] as [string, string, number]] : []), ...(args?.deleteData ? [["data", "Moving gachamod's data to the Recycle Bin", 900] as [string, string, number]] : [])]); return;
    default: return;
  }
}
