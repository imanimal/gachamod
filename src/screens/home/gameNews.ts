// The messages about a game that runs or ran, with what can be done about each: it runs without the mods, it closed right after it started,
// Genshin Impact's kick, another mod loader in the game's folder. The core says when (gacha-core launch/loaded.rs). Owner: HOME/PROFILES area.
import { errorText, shell, type ToastEvent } from "../../lib/api";
import { t, tb } from "../../lib/i18n";
import { openKickGuide } from "../../lib/kickFix";
import { runningNow } from "../../lib/running";
import { allGames, currentGame, currentRoute, goIn } from "../../lib/store";
import { isMenuWindow } from "../../lib/tauri";
import { sideCollapsed } from "../../shell/state";
import { dismissToast, toast } from "../../ui/toast";
import { problemsRoute } from "../library/problemsPlace";
import { play, restartWithMods } from "./PlayButton";

export const showFolder = (path: string) => ({ label: t("Show folder"), run: () => { shell.openPath(path).catch((e) => toast(errorText(e), true)); } });

/** The message about each game that is only true until it starts, closes or has its mods. */
const shown = new Map<string, number>();
export function newsGone(game: string) { const n = shown.get(game); if (n) dismissToast(n); shown.delete(game); }

/** The line under the run button says it, with the same button (RunLine.tsx): on Home, and in the sidebar while that isn't folded. The menu
 *  over the game has no such line. */
const lineSays = (game: string) => !isMenuWindow() && currentGame()?.id === game && runningNow(game)?.without === "outside" && (currentRoute().view === "home" || !sideCollapsed());

export function sayGameNews(text: string, { game, about, detail }: NonNullable<ToastEvent["news"]>) {
  if (about === "without" && lineSays(game)) return;
  const bare = { label: t("Play without mods"), run: () => { const g = allGames().find((x) => x.id === game); if (g) void play(g, true); } };
  const more = detail ? { detail: tb(detail) } : undefined;
  if (about === "other-loader") { toast(text, true, detail ? showFolder(detail) : undefined, undefined, more); return; }
  shown.set(game, about === "without" ? toast(text, true, { label: t("Restart with mods"), run: () => restartWithMods(game) }, undefined, more)
    : about === "closed" ? toast(text, true, bare, { label: t("View problems"), run: () => goIn(game, problemsRoute()) }, more)
    : toast(text, true, { label: t("Open the guide"), run: openKickGuide }, bare));
}
