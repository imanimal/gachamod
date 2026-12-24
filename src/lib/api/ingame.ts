// Switching skins in game without a reload (gacha-core live.rs, docs/ingame.md). Owner: INGAME area.
import { pressesKeys, RELOAD_CODE } from "../gameKeys";
import { call } from "../tauri";
import type { ModBackup, ModSkip } from "./modtools";
import type { SwitchReport } from "./library";
import type { GameId, StateChange } from "./types";
import type { AiTask } from "../ai";
import type { Route } from "../store";

export interface LiveMod { modId: string; slot: number; name: string; enabled: boolean; preview: string | null;
  /** The small copy of `preview` for tiles. */
  thumb?: string | null;
  /** The running game hasn't read this skin yet, or not since its files changed: picking it needs a reload. */
  needsReload?: boolean;
}
/** One character's live mods. `active` is the slot showing; 0 is none of them (vanilla). */
/** `waiting`: the app's pick couldn't be keyed into the running game, so it shows at the game's next reload.
 *  `coming`: it is on its way: keys for it are pressed, or held until the game hears them again. */
export interface LiveGroup { group: number; character: string; active: number; mods: LiveMod[]; waiting: boolean; coming?: boolean }
/** A character with two or more mods that aren't all live yet. */
export interface LiveReady { character: string; mods: LiveMod[] }
/** How the skin menu opens while playing. "window": gachamod's menu over the game (in exclusive fullscreen the game
 *  draws its own). "game": always the one the game draws. `key` is written like a hotkey ("F7", "Ctrl+Alt+M"). */
/** `pad`: a controller works the menu too. `binds`: the keys of everything else
 *  the menu does (MENU_BINDS), as 3DMigoto bindings ("VK_UP", "ctrl J", "XB_A"); a thing left out of a change keeps
 *  its keys. */
export interface MenuSettings { style: "window" | "game"; key: string; pad: boolean; binds: Record<string, string[]> }
/** live.rs MENU_BINDS: what a key can do in the skin menu, with its keys until the player picks others. "open" holds
 *  only a controller's buttons; the keyboard key that opens the menu is `MenuSettings.key`. */
export const MENU_BINDS: Readonly<Record<string, string[]>> = {
  open: ["XB_LEFT_THUMB XB_RIGHT_THUMB"],
  up: ["VK_UP", "XB_DPAD_UP"],
  down: ["VK_DOWN", "XB_DPAD_DOWN"],
  show: ["VK_RIGHT", "XB_DPAD_RIGHT", "VK_RETURN", "XB_A"],
  back: ["VK_LEFT", "XB_DPAD_LEFT"],
  close: ["XB_B"],
  keys: ["XB_Y"],
};
/** `blocked`: the game runs as administrator and gachamod doesn't, so gachamod's keys never reach it. `all`: the
 *  panel's one switch: every mod that has a character switches in game, and new ones join by themselves (on by
 *  default in Zenless Zone Zero and Genshin Impact, live.rs CHECKED). `allowed`: the menu the game draws can be used
 *  (live.rs drawn_menu_open: those two, Star Rail and Honkai Impact 3rd; or any game with tester options on,
 *  "ui.testerOk"). `checked`: the drawn menu needs no tester options here; elsewhere "Inside the game" is marked as
 *  a tester option. */
export interface LiveInfo {
  groups: LiveGroup[]; ready: LiveReady[]; running: boolean; menu: MenuSettings; blocked: boolean; all: boolean; allowed: boolean; checked: boolean;
  /** The groups whose character is on screen in the running game, as it last saved them (live.rs `on_screen`), the
   *  one that came on screen last first. Empty while the game is closed. The menu over the game opens on these
   *  characters. */
  onScreen?: number[];
  /** Characters on screen that have no group: they have no mod, or none that switches in game. */
  others?: string[];
  /** The group whose character came on screen last, on screen now or not. Null while the game is closed. The menu
   *  over the game opens on it when nobody is on screen (a menu or a loading screen in the game). */
  lastSeen?: number | null;
  /** `onScreen` is what the game shows now. False while the game saves its values so rarely that it can be a minute
   *  old. */
  onScreenSure?: boolean;
  /** When the game saved `onScreen` (Unix ms). Null while nobody is on screen or the game is closed. */
  onScreenAt?: number | null;
  /** Mods that are off here while the running game still draws them, until it reloads its mods. */
  stillOn?: string[];
  /** Mods that are on here and that the running game hasn't read yet, or not since their files changed. */
  notYet?: string[];
}
export interface LiveChange {
  changed: string[]; skipped: ModSkip[]; backups: ModBackup[]; turnedOn: string[]; turnedOff: string[];
  /** Mods that were on and went on standby: another one that was on (`by`) changes the same parts. */
  replaced?: Array<{ name: string; by: string }>;
  /** For its Undo and Redo, as in ModChange. */
  states?: StateChange;
}
/** `reload`: the running game doesn't have the mod as it is now, so the pick shows after a reload. `send`: the game runs. */
export interface Picked { reload: boolean; send: boolean; note?: string | null }

export const live = {
  info: (game: GameId) => call<LiveInfo>("live_info", { game }),
  /** Make mods live: each joins its character's group. Takes a reload to start working (sent by itself). */
  add: (game: GameId, ids: string[]) => call<LiveChange>("live_add", { game, ids }),
  /** Stop switching them live. The one showing stays on, the others are turned off. */
  remove: (game: GameId, ids: string[]) => call<LiveChange>("live_remove", { game, ids }),
  /** Show slot `slot` of a group (0: none). Sent to the game when it runs, saved for its next start either way. */
  pick: (game: GameId, group: number, slot: number) => call<Picked>("live_pick", { game, group, slot }),
  /** Change how the skin menu opens. The game reloads once to pick it up. */
  setMenu: (game: GameId, menu: MenuSettings) => call<MenuSettings>("live_menu_set", { game, menu }),
  /** Make every mod that has a character switch in game, now and as new ones arrive. Off only stops new ones. */
  setAll: (game: GameId, on: boolean) => call<LiveChange>("live_set_all", { game, on }),
  /** Start gachamod again as administrator (Windows asks first), so its keys reach a game that runs as one. False
   *  when the player said no there. */
  restartAsAdmin: () => call<boolean>("app_restart_admin"),
};

let lastTurn = 0;
/** Each click in the menu gets a number, bigger than the ones before it: the backend goes by the newest. */
const turn = () => (lastTurn = Math.max(lastTurn + 1, Date.now()));

/** The skin menu's own window over the game (src-tauri overlay.rs). */
export const skinMenu = {
  /** The game the menu was opened for. */
  game: () => call<GameId | null>("overlay_game"),
  /** Close the menu and bring the game back to the front. */
  hide: (game: GameId) => call<void>("overlay_hide", { game }),
  /** The menu is drawn on screen. Until then a press of its key doesn't close it. */
  seen: () => call<void>("overlay_seen"),
  /** `close`: a skin that shows at once closes the menu and leaves the game in front. */
  pick: (game: GameId, group: number, slot: number, close = false) => call<Picked>("overlay_pick", { game, group, slot, close, turn: turn() }),
  /** Something was clicked whose change comes a moment later: an older pick of `group` on its way ends, and none closes the menu. */
  clicked: (game: GameId, group = 0) => call<void>("overlay_clicked", { game, group, turn: turn() }),
  /** Change a mod's toggle: its own key (or the one that steps back) pressed `times` times in the game. The menu stays.
   *  `took`: the game got it; `why`: the reason when it didn't. */
  toggle: (game: GameId, modId: string, row: { ini: string; section: string; codes?: number[] }, back: boolean, times: number) =>
    pressesKeys(call<{ took: boolean; why: string | null }>("overlay_toggle", { game, modId, ini: row.ini, section: row.section, back, times }), row.codes ?? []),
  /** Switch to a profile from the menu: its live skins go to the game at once, and the menu stays open. */
  profile: (game: GameId, id: number) => pressesKeys(call<SwitchReport>("overlay_profile", { game, id, turn: turn() }), [RELOAD_CODE]),
  /** Show a page the menu doesn't have (Settings, Mods' Problems tab), or start a job for the AI helper, in gachamod's own
   *  window. That window comes to the front, so the menu closes. */
  openInApp: (game: GameId, route: Route | null, ai: AiTask | null = null) => call<void>("overlay_open_app", { game, route, ai }),
};
