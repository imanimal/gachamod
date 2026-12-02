// Toast buttons that go somewhere: each is left off when that place is already on screen, where it would go nowhere
// (Show downloads while on Downloads, View mod while that mod's details are open). Checked when the toast shows.
// Owner: SHELL area.
import type { GameId } from "./api";
import { t } from "./i18n";
import { currentGame, currentRoute, go, setGame } from "./store";
import type { ToastAction } from "../ui/toast";

/** Show downloads, unless Downloads is the page on screen. */
export function showDownloads(): ToastAction | undefined {
  return currentRoute().view === "downloads" ? undefined : { label: t("Show downloads"), run: () => go("downloads") };
}

/** Whether `modId`'s details in Mods are open for `game`. */
export function viewingMod(game: GameId, modId: string): boolean {
  const r = currentRoute();
  return r.view === "library" && r.modId === modId && currentGame()?.id === game;
}

/** View mod (its details in Mods, switching to its game first), unless they're open already. */
export function viewMod(game: GameId, modId: string): ToastAction | undefined {
  if (viewingMod(game, modId)) return undefined;
  return { label: t("View mod"), run: () => { if (currentGame()?.id !== game) setGame(game); go({ view: "library", modId }); } };
}
