// What is left after a fix, and the words for it: a mod whose card stays in Mods > Problems never counts as fixed. Every
// message about a fix goes by this, so it says the same as the number To fix. Owner: FIXES area.
import type { GameId } from "../../lib/api";
import { fixWarningsPref, healthNow } from "../../lib/fixes";
import { loadsItself } from "../../lib/games";
import { holdsNow } from "../../lib/holds";
import { stops, t, tn } from "../../lib/i18n";
import type { ToastAction } from "../../ui/toast";
import { openProblemOf } from "../library/problemsPlace";
import { ignoredPref, lintNow, shownProblems } from "../modtools/problems";

/** How many things are still wrong with a mod, the way its card counts them. */
export function leftIn(game: GameId, modId: string): number {
  const m = lintNow(game)?.find((x) => x.modId === modId), h = healthNow(game).get(modId);
  const update = !!h && h.status !== "fixed" && h.status !== "ok" && fixWarningsPref.get() && !loadsItself(game) && !holdsNow(game)[modId];
  return (m ? shownProblems(ignoredPref.get(), game, m).length : 0) + (update ? 1 : 0);
}

/** One mod that `made` fixes went into. `all`: what to say when nothing is left. */
export const oneFixed = (made: number, left: number, all = t("Fixed the mod")) => (left ? t("Fixed {n} of {total} problems in the mod", { n: made, total: made + left }) : all);

export function manyFixed(game: GameId, ids: string[]): string {
  const more = ids.filter((id) => leftIn(game, id)).length, n = ids.length - more;
  if (!n) return tn(more, "Fixed a problem in {n} mod, and something else is still wrong there", "Fixed a problem in {n} mods, and something else is still wrong there");
  const fixed = tn(n, "Fixed {n} mod", "Fixed {n} mods");
  return more ? stops([fixed, tn(more, "{n} more still has another problem", "{n} more still have another problem")]) : fixed;
}

/** The way to what is left in one mod. */
export const seeLeft = (game: GameId, modId: string, left: number): ToastAction | undefined => (left ? { label: tn(left, "See the other one", "See the other {n}"), run: () => openProblemOf(modId, game) } : undefined);
