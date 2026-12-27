// Toast buttons that go somewhere: each is left off when that place is already on screen, where it would go nowhere
// (Show downloads while on Downloads, View mod while that mod's details are open). Checked when the toast shows.
// View mod opens the details on the mod's own page in Mods (its character's, on its outfit's tab), so closing them
// leaves the mod in its list. Owner: SHELL area.
import type { GameId } from "./api";
import { t } from "./i18n";
import { currentGame, currentRoute, go } from "./store";
import type { ToastAction } from "../ui/toast";
import { showModIdInMods } from "../screens/library/reveal";

/** Show downloads, unless Downloads is the page on screen. */
export function showDownloads(): ToastAction | undefined {
  return currentRoute().view === "downloads" ? undefined : { label: t("Show downloads"), run: () => go("downloads") };
}

/** Whether `modId`'s details in Mods are open for `game`. */
export function viewingMod(game: GameId, modId: string): boolean {
  const r = currentRoute();
  return r.view === "library" && r.modId === modId && currentGame()?.id === game;
}

/** View mod (its details on its page in Mods, switching to its game first), unless they're open already. `page`: its GameBanana page,
 *  which has the button to its place in Mods itself while it is open. */
export function viewMod(game: GameId, modId: string, page?: number | null): ToastAction | undefined {
  if (viewingMod(game, modId) || (page && Number(currentRoute().modId) === page)) return undefined;
  return { label: t("View mod"), run: () => showModIdInMods(game, modId, true) };
}
