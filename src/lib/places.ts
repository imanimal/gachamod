// A message that names a setting or a place gets a button that opens it: "Zenless has no Mods folder yet" comes
// with "Mods folders", which opens that panel in Settings. Toasts pick the button up by themselves (ui/toast.tsx)
// when they have none of their own, and a note drawn in a page asks for it with placeFor. Messages from the backend
// count too, which is why this goes by their words: the English ones, since english() undoes a translation. A new
// message that sends people somewhere gets a line here. A toast that carries its own place (lib/where.ts, the link
// at the end of an Undo toast) already says where to go, so it takes no button from here. Nor does a message shown
// on the page its button opens: "Mods folders" on Settings' Mods page would only open the page already there.
import { about, errorText, shell, xxmi, type GameState } from "./api";
import { restartAsAdmin } from "./elevation";
import { showsPage } from "./here";
import { allGames, currentGame, currentRoute, go, type Route } from "./store";
import { isMenuWindow } from "./tauri";
import { toast, toastHelper, type ToastAction } from "../ui/toast";
import { english, t } from "./i18n";
import { CAN_TEST } from "./testing";
import { sectionOf } from "../screens/settings/settingsSearch";

/** The page each button opens, to leave the button off while that page shows. */
const opens = new Map<() => void, Route>();
const RELEASES = "https://github.com/imanimal/gachamod/releases";
const open = (to: Route) => { const run = () => go(to); opens.set(run, to); return run; };
const settings = (section: string) => open({ view: "settings", section });

/** Whether that page shows now: Settings on the page holding the panel or setting, or a view with those fields. */
function showing(to: Route): boolean {
  if (to.view === "settings" && to.section) return showsPage("settings", sectionOf(to.section) ?? to.section);
  const now = currentRoute();
  return Object.entries(to).every(([k, v]) => now[k as keyof Route] === v);
}

/** The game a "close it first" is about: the one that runs. With two open the message has to say which, so no button guesses. Not in the
 *  menu over the game, which would go away with it. */
function openGame(): GameState | undefined {
  if (isMenuWindow()) return undefined;
  const open = allGames().filter((g) => g.running);
  return open.length === 1 ? open[0] : undefined;
}
const closeIt = () => { const g = openGame(); if (g) void import("../screens/home/PlayButton").then((m) => m.closeGame(g)); };

/** The button for a message's English words: the first match, unless it opens the page showing now or there is nothing to close. */
function buttonFor(en: string): ToastAction | undefined {
  const action = PLACES.find(([re]) => re.test(en))?.[1];
  if (action?.run === closeIt && !openGame()) return undefined;
  const to = action && opens.get(action.run);
  return to && showing(to) ? undefined : action;
}

/** The first match wins, so the narrower message comes first. */
const PLACES: Array<[RegExp, ToastAction]> = [
  [/signed out of GameBanana|Sign in again in Settings/i, { label: t("GameBanana settings"), run: settings("account") }],
  [/IMM manages this mod|No Reload Mod Manager (manages|picks)/i, { label: t("Move mods"), run: settings("others") }],
  [/XXMI Launcher isn't installed|XXMI Launcher\.exe isn't there|couldn't find XXMI Launcher\.exe|prefix to put XXMI Launcher in/i, { label: t("XXMI Launcher settings"), run: settings("xxmi") }],
  // Linux: nothing to run a Windows program with (gacha-core wine.rs)
  [/no Wine or Proton to start/i, { label: t("Wine and Proton"), run: settings("runner") }],
  [/Open XXMI Launcher (once|and)|Set it in XXMI Launcher|launch in XXMI Launcher|Only XXMI Launcher can/i,
    { label: t("Open XXMI Launcher"), run: () => xxmi.open().catch((e) => { toast(errorText(e), true); }) }],
  [/no Mods folder/i, { label: t("Mods folders"), run: settings("mod-folders") }],
  [/The drive is full/i, { label: t("View storage"), run: settings("disk") }],
  [/Not enough free space/i, { label: t("View storage"), run: settings("disk") }],
  // a file in a protected folder like Program Files (error.rs io_text)
  [/restart gachamod as administrator/i, { label: t("Restart as administrator"), run: restartAsAdmin }],
  // the database or the download list hangs: only a new start frees it
  [/\bRestart gachamod(\.|,|$)/, { label: t("Restart gachamod"), run: () => about.relaunch().catch((e) => { toast(errorText(e), true); }) }],
  // what can't change while the game has it open (the game closes as with Stop)
  [/^Close the game first\b|is running\. Close it, then try again|\bClose the game or (the tool|any program) using it\b/, { label: t("Close the game"), run: closeIt }],
  [/hardware acceleration/i, { label: t("Hardware acceleration"), run: settings("set-gpu") }],
  // an update that didn't download or install (commands/app.rs)
  [/releases page on GitHub/i, { label: t("Open releases"), run: () => { shell.openUrl(RELEASES).catch((e) => { toast(errorText(e), true); }); } }],
  [/game folder (isn't set|is gone)|game folder again in Settings|loader folder in Settings|Settings, Games|isn't set up|Set up a game first/i,
    { label: t("Game folders"), run: settings("games") }],
  [/Hide adult mods from the chatbot/i, { label: t("AI helper settings"), run: settings("set-ai-adult") }],
  [/Key list in game/i, { label: t("Key list settings"), run: settings("keylist") }],
  // a key Windows wouldn't give gachamod (src-tauri hotkeys.rs): the button opens that key's setting
  [/can't open the skin menu\. Pick another key/i, { label: t("Switch skins in game"), run: settings("ingame") }],
  [/can't show the key list\. Pick another key/i, { label: t("Key list settings"), run: settings("keylist") }],
  [/can't switch profiles\. Pick another key/i, { label: t("Hotkey settings"), run: settings("hotkeys") }],
  ...(CAN_TEST ? [[/Tester options in Settings/i, { label: t("Tester options"), run: settings("set-tester") }] satisfies [RegExp, ToastAction]] : []),
  [/exclusive fullscreen.*window mode/i, { label: t("Launch options"), run: settings("launch") }],
  [/(Different exe|pre-launch command) in Launch options/i, { label: t("Launch options"), run: settings("launch") }],
  [/Restart Steam when Play needs it|Steam restarted first|through Steam, since the Steam copy|FPS limit was .+, now /i, { label: t("Launch options"), run: settings("launch") }],
  // a ReShade preset that came as a download (gacha-core install.rs)
  [/Settings, ReShade/i, { label: t("ReShade"), run: settings("filters") }],
  [/Settings, In game/i, { label: t("Switch skins in game"), run: settings("ingame") }],

  [/Settings, Appearance/i, { label: t("Appearance"), run: settings("appearance") }],
  [/Settings, Custom themes/i, { label: t("Custom themes"), run: settings("themes") }],
  // a mod that moved or went away outside gachamod ("Jane's folder is gone. Rescan to refresh the list"), or a list that
  // didn't refresh after a move ("Press Rescan in Mods"): the button rescans, which is what the message asks for
  [/\bPress Rescan in Mods\b|\bRescan to (refresh|update) the list\b/i, { label: t("Rescan"), run: () => {
    const game = currentGame();
    if (game) void import("../shell/commands").then((c) => c.rescan(game));
  } }],
  // an update check's result ("3 mods have an update"): the Updates tab in Mods
  [/\b\d+ mods? (has|have) an update\b/i, { label: t("View updates"), run: open({ view: "library", tab: "updates" }) }],
];

/** The button for a message that names a setting or a place, if it names one and that place isn't showing. */
export const placeFor = (text: string | null | undefined): ToastAction | undefined =>
  text ? buttonFor(english(text)) : undefined;

for (const [, action] of PLACES) toastHelper((en) => buttonFor(en) === action, action);
