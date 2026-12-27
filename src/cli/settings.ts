// The settings the command line knows by a plain name: the ones people ask for. What the window asks a question about first
// asks it here too (risks.ts). `call settings_get` reads the rest, and `call settings_set` changes only harmless ones.
// Owner: SETTINGS/AI area.
import { codeMods, graphics, hotkeys, pakLoader, report, settings as raw, switcher, type GameId, type GameState, type GraphicsTool } from "../lib/api";
import { loadsItself, needsPakLoader } from "../lib/games";
import { record } from "../lib/history";
import { t } from "../lib/i18n";
import { adultPresetOf, backgroundPref, nsfwPref, onlineExtensionsPref, onlineGameDataPref, onlinePicturesPref, onlineSupportersPref, quickstartOpensPref, ratingChoicesPref, loadInstallsPref, reloadAfterChangePref, setAdultPreset, type AdultPreset, type Pref } from "../lib/prefs";
import { autoReloadPref } from "../lib/reload";
import { setGames } from "../lib/store";
import { appUpdateModePref, enableNewPref, installAllPartsPref, keepArchivesPref, modUpdateCheckPref, trashDaysPref, trashGoing, unsourcedPref } from "../screens/settings/automatic";
import { shuffleWhenPref } from "../screens/library/shuffle";
import { No, inTurn, lines, plural, table, type Answer, type Ctx } from "./answer";
import { gameOf } from "./games";
import { oneOf } from "./match";
import { YES, need } from "./risks";

interface Setting {
  name: string;
  about: string;
  /** What it takes, as words. "a number": whole numbers. */
  takes: string[] | "a number";
  /** It's each game's own. */
  perGame?: boolean;
  /** Null: this game doesn't have it. */
  get: (g: GameState | null) => Promise<string | null>;
  /** A line to add to the answer, or nothing. */
  set: (value: string, g: GameState | null, c: Ctx) => Promise<string | void>;
}

const label = (name: string) => t("Changed {setting} from the command line", { setting: name });
const ON_OFF = ["on", "off"];
type Of<T> = Pref<T> | ((g: GameId) => Pref<T>);
const the = <T>(p: Of<T>, g: GameState | null) => (typeof p === "function" ? p(g!.id) : p);

/** A preference with a word for each of its values. */
function words<T>(name: string, about: string, p: Of<T>, values: Array<[string, NoInfer<T>]>): Setting {
  return {
    name, about, takes: values.map(([w]) => w), perGame: typeof p === "function",
    get: async (g) => { const x = the(p, g); await x.ready; return values.find(([, v]) => v === x.get())?.[0] ?? String(x.get()); },
    set: async (v, g) => { const x = the(p, g); await x.ready; await x.set(values.find(([w]) => w === v)![1], label(name)); },
  };
}
const flag = (name: string, about: string, p: Of<boolean>) => words(name, about, p, [["on", true], ["off", false]]);

/** A setting only the backend reads, saved as text. */
function saved(name: string, about: string, key: (g: GameState | null) => string, on: string, off: string, unset: "on" | "off", perGame = false, after?: () => Promise<unknown>): Setting {
  return {
    name, about, takes: ON_OFF, perGame,
    get: async (g) => { const v = await raw.get(key(g)); return v === on ? "on" : v === off ? "off" : unset; },
    set: async (v, g) => {
      const k = key(g), was = await raw.get(k), put = async (x: string) => { await raw.set(k, x); await after?.(); };
      await put(v === "on" ? on : off);
      record({ label: label(name), undo: () => put(was ?? (unset === "on" ? on : off)), redo: () => put(v === "on" ? on : off) }, true);
    },
  };
}

/** A program in the game. */
function inGame(name: string, about: string, has: (g: GameState) => Promise<boolean | null>, put: (g: GameState, on: boolean) => Promise<string | void>): Setting {
  return {
    name, about, takes: ON_OFF, perGame: true,
    get: async (g) => { const on = await has(g!); return on === null ? null : on ? "on" : "off"; },
    set: async (v, g, c) => {
      if (v === "on") c.note("Loading the files");
      return put(g!, v === "on");
    },
  };
}
const drawn = (tool: GraphicsTool) => async (g: GameState) => { const s = await graphics.status(g.id); return s.way && (tool === "reshade" || s.scales) ? s[tool] : null; };
const draw = (tool: GraphicsTool) => async (g: GameState, on: boolean) => {
  const s = await graphics.set(g.id, tool, on);
  if (on && s.way === "xxmi" && !s.listed && s.file) return `One step is left, which only you can do. In XXMI Launcher, pick ${g.importer}, open Settings, Advanced, turn on Inject Libraries, and paste this line: ${s.file}`;
};

const ADULT: AdultPreset[] = ["hide", "nudity", "blur", "show"];

export const SETTINGS: Setting[] = [
  flag("new-mods-on", "Turn a mod on right after it installs", enableNewPref),
  flag("all-parts", "Install every part of a download without asking", installAllPartsPref),
  flag("keep-archives", "Keep the downloaded files after installing", keepArchivesPref),
  flag("check-mod-updates", "Look for mod updates by itself", modUpdateCheckPref),
  words("gachamod-updates", "New versions of gachamod: install them, only tell, or don't look", appUpdateModePref, [["install", "1"], ["tell", "tell"], ["off", "0"]]),
  { name: "trash-days", about: "Days a removed mod's files stay in gachamod's trash. 0 deletes them after 10 minutes", takes: "a number",
    get: async () => { await trashDaysPref.ready; return String(trashDaysPref.get()); },
    set: async (v, _g, c) => {
      const days = Math.min(3650, Number(v)), going = await trashGoing(days);
      // the window asks the same (Settings, Trash and removed mods)
      if (going) need(c.has, { flag: YES, text: `This deletes the files of ${plural(going, "removed mod")} from gachamod's trash right away, and undo can't bring them back.` }, { wouldDelete: going });
      await trashDaysPref.set(days, label("trash-days"));
    } },
  words("unlinked-files", "Files of removed mods without a GameBanana link", unsourcedPref, [["ask", "ask"], ["recycle", "recycle"], ["delete", "delete"]]),
  { name: "adult-mods", about: "Mods for adults: hide them all, hide only nudity, blur the pictures, or show them", takes: ADULT,
    get: async () => { await Promise.all([nsfwPref.ready, ratingChoicesPref.ready]); return adultPresetOf(); }, set: async (v) => { await Promise.all([nsfwPref.ready, ratingChoicesPref.ready]); setAdultPreset(v as AdultPreset); } },
  words("shuffle", "Random outfits when a game starts: never, every time, or once a day", shuffleWhenPref, [["off", "off"], ["play", "play"], ["day", "day"]]),
  saved("one-skin", "Turning a skin on turns the character's other one off", (g) => `${g!.id}.oneSkin`, "auto", "0", "on", true),
  flag("auto-reload", "Reload the game after a change made in the menu over it", autoReloadPref),
  flag("load-installs", "Load mods installed while a game runs into it right away", loadInstallsPref),
  flag("reload-after-change", "Bring the game to the front and reload after every change", reloadAfterChangePref),
  saved("profile-hotkeys", "Switch profiles with their hotkeys while you play", () => "hotkeys.enabled", "1", "0", "on", false, () => hotkeys.sync()),
  flag("background", "Keep gachamod running when the window closes", backgroundPref),
  flag("quickstart-window", "Quickstart opens gachamod's window too", quickstartOpensPref),
  flag("online-pictures", "Load game icons and character pictures", onlinePicturesPref),
  flag("online-game-data", "Load news about games and loaders", onlineGameDataPref),
  flag("online-extensions", "Load the extension lists", onlineExtensionsPref),
  flag("online-supporters", "Load the list of supporters", onlineSupportersPref),
  { name: "usage-counts", about: "Send which parts of gachamod get used", takes: ON_OFF, get: async () => ((await report.state()).usage ? "on" : "off"), set: async (v) => { await report.set({ usage: v === "on" }); } },
  { name: "crash-reports", about: "Send crashes", takes: ON_OFF, get: async () => ((await report.state()).crashes ? "on" : "off"), set: async (v) => { await report.set({ crashes: v === "on" }); } },
  inGame("reshade", "Filters over the game's picture", drawn("reshade"), draw("reshade")),
  inGame("optiscaler", "Sharper upscaling in the game", drawn("optiscaler"), draw("optiscaler")),
  inGame("skin-switching", "Silver Palace and Neverness to Everness: switch skins while the game runs, through Silverium or Anomaly", async (g) => (loadsItself(g) ? (await switcher.status(g.id)).on : null), async (g, on) => { await switcher.set(g.id, on); }),
  inGame("loader", "Neverness to Everness: the loader that lets the game read mods", async (g) => (needsPakLoader(g) ? !!g.loaderOwn : null), async (g, on) => { setGames(await pakLoader.set(g.id, on)); }),
  inGame("program-loader", "Silver Palace and Neverness to Everness: the loader for mods that bring a program or a Lua script", async (g) => (loadsItself(g) ? (await codeMods.state(g.id)).yes : null), async (g, on) => { await codeMods.set(g.id, on); }),
];

const settingNamed = (asked: string) => oneOf(SETTINGS, asked, (s) => ({ id: s.name, name: s.name, more: s.about }), { what: "setting", show: (s) => `${s.name}  ${s.about}`, where: "gachamod-cli settings lists them." });
const takes = (s: Setting) => (typeof s.takes === "string" ? s.takes : s.takes.join(", "));
const gameFor = async (s: Setting, c: Ctx) => (s.perGame ? gameOf(c) : null);

export async function list(c: Ctx): Promise<Answer> {
  const asked = c.args.map((w) => w.toLowerCase()), some = SETTINGS.filter((s) => asked.every((w) => `${s.name} ${s.about}`.toLowerCase().includes(w)));
  const g = some.some((s) => s.perGame) ? await gameOf(c) : null;
  const rows = (await Promise.all(some.map(async (s) => ({ s, value: await s.get(g).catch(() => null) })))).filter((r) => r.value !== null || asked.length > 0);
  return {
    text: rows.length ? lines(table(rows.map(({ s, value }) => [s.name, value ?? "not in this game", `${s.about}${s.perGame ? ` (${g!.name})` : ""} [${takes(s)}]`]))) : `No setting has "${c.args.join(" ")}" in it`,
    data: { game: g?.id ?? null, settings: rows.map(({ s, value }) => ({ name: s.name, value, about: s.about, takes: s.takes, perGame: !!s.perGame })) },
  };
}

export async function get(c: Ctx): Promise<Answer> {
  const s = settingNamed(c.args[0]!), g = await gameFor(s, c), value = await s.get(g);
  return { text: value === null ? `${g!.name} doesn't have ${s.name}` : `${s.name}: ${value}`, data: { name: s.name, value, game: g?.id ?? null } };
}

export const set = (c: Ctx): Promise<Answer> => inTurn(async () => {
  const s = settingNamed(c.args[0]!), g = await gameFor(s, c), asked = c.args[1]!.trim().toLowerCase();
  const value = s.takes === "a number" ? asked : s.takes === ON_OFF || (s.takes.length === 2 && s.takes[0] === "on") ? ({ true: "on", "1": "on", yes: "on", false: "off", "0": "off", no: "off" } as Record<string, string>)[asked] ?? asked : asked;
  if (s.takes === "a number" ? !/^\d{1,5}$/.test(value) : !s.takes.includes(value)) throw new No(`${s.name} takes ${takes(s)}`, "arguments", { name: s.name, takes: s.takes });
  const was = await s.get(g);
  if (was === null) throw new No(`${g!.name} doesn't have ${s.name}`, "not_found");
  if (was === value) return { text: `${s.name} is ${value} already`, data: { name: s.name, value, was, game: g?.id ?? null } };
  const more = await s.set(value, g, c);
  return { text: lines(`${s.name}: ${value}${g ? ` in ${g.name}` : ""} (it was ${was})`, more || null), data: { name: s.name, value, was, game: g?.id ?? null, note: more ?? null } };
});
