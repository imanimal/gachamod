// The way to Mods' Problems tab (Problems.tsx) and to a view, a kind of problem or the fixers on it, for links and for the
// place at the end of an Undo toast (lib/where.ts). Kept apart from the tab so its parts can link there without importing
// it. Owner: LIBRARY area.
import type { GameId } from "../../lib/api";
import { go, goIn, type Route } from "../../lib/store";
import { place, type Place } from "../../lib/where";
import { t } from "../../lib/i18n";

/** What on the tab. "problems": To fix; "fixes": the mods a game update broke; "conflicts" and "key-clashes": those kinds;
 *  "no-fix", "ignored" and "history": the other views; "fixers": the drawer with the fixers. "fixes-muted" (Ignored now)
 *  and "fixes-dismissed" (in that drawer) are from when the tab had a panel for each. */
export type ProblemsSection = "problems" | "fixes" | "conflicts" | "key-clashes" | "no-fix" | "ignored" | "history" | "fixers" | "fixes-muted" | "fixes-dismissed";
/** Every one of them, for routes from outside the app's code (lib/store.ts movedRoute) and the dev console. */
export const PROBLEM_SECTIONS: ProblemsSection[] = ["problems", "fixes", "conflicts", "key-clashes", "no-fix", "ignored", "history", "fixers", "fixes-muted", "fixes-dismissed"];

/** The Problems tab, at `section` when one is given. */
export const problemsRoute = (section?: ProblemsSection): Route => ({ view: "library", tab: "problems", section });

/** Open the Problems tab, at `section` when one is given. */
export const openProblems = (section?: ProblemsSection) => go(problemsRoute(section));

/** Open the details of what is wrong with a mod there. */
export const openProblemOf = (modId: string, game?: GameId) => { const to: Route = { view: "library", tab: "problems", section: MOD_CARD + modId }; if (game) goIn(game, to); else go(to); };
/** What the section of such a route starts with. */
export const MOD_CARD = "mod:";

/** Where something on the tab is, for an Undo toast's link: problemsPlace("ignored", t("Ignored")) reads
 *  "Mods › Problems › Ignored" and opens that view. */
export const problemsPlace = (section: ProblemsSection, name: string): Place =>
  place(t("Mods › Problems › {list}", { list: name }), () => openProblems(section), t("Open this list"));
