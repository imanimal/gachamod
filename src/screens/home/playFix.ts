// The button on a start that didn't work, by the backend's English words (gacha-core launch.rs, xxmi.rs, paks/): what gets the game going from
// there. One that only names a page in Settings has its button from lib/places.ts. Owner: HOME/PROFILES area.
import { errorText, switcher, type GameState } from "../../lib/api";
import { gameShort } from "../../lib/games";
import { t } from "../../lib/i18n";
import { installLoaders, pickGameFolder, setupError } from "../../lib/setup";
import { toast, type ToastAction } from "../../ui/toast";
import { showFolder } from "./gameNews";

/** `again`: press Play once more. `restart`: close the game that runs first. `detail`: the raw part of the error. */
export function playFix(game: GameState, en: string, detail: string | undefined, again: () => void, restart: () => void | Promise<void>): ToastAction | undefined {
  /** The mod loader's files come back, and the start goes on. */
  const loader = async () => {
    if (await installLoaders([game.id], true)) again();
    else toast(t("Couldn't install the mod loaders: {error}", { error: setupError() ?? "" }), true, { label: t("Try again"), run: loader });
  };
  const switches = async () => { try { await switcher.set(game.id, true); again(); } catch (e) { toast(errorText(e), true, { label: t("Try again"), run: switches }); } };
  if (/^Can't find .* on this PC/.test(en)) return { label: t("Pick the game folder"), run: () => void pickGameFolder(game.id) };
  if (/XXMI Launcher\.exe isn't there|couldn't find XXMI Launcher\.exe|'s mod loader is missing /.test(en)) return { label: t("Install it again"), run: loader };
  if (/^(Silverium|Anomaly)'s files are gone/.test(en)) return { label: t("Install it again"), run: switches };
  if (/'s mod loader isn't installed$/.test(en)) return { label: t("Set up {game}", { game: gameShort(game) }), run: loader };
  if (/is already running/.test(en)) return { label: t("Close it and play"), run: restart };
  if (/^Another mod loader is in the game's folder/.test(en) && detail) return showFolder(detail);
  // the admin prompt was refused: Play asks again
  if (/admin prompt|^XXMI Launcher is open|^Windows couldn't start|^Windows is out of memory|Press Play to load them again/.test(en)) return { label: t("Try again"), run: again };
  return undefined;
}
