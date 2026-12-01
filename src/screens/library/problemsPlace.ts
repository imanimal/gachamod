// The way to Mods' Problems tab (Problems.tsx) and to a panel or folded list on it, for links and for the place at the
// end of an Undo toast (lib/where.ts). Kept apart from the tab so the panels can link to their own lists without
// importing the tab that draws them. Owner: LIBRARY area.
import { go, type Route } from "../../lib/store";
import { place, type Place } from "../../lib/where";
import { t } from "../../lib/i18n";

/** A panel on the tab, or a folded list in one, by its element id. */
export type ProblemsSection = "problems" | "fixes" | "fixes-muted" | "fixes-dismissed" | "conflicts" | "key-clashes";

/** The Problems tab, scrolled to `section` when one is given. */
export const problemsRoute = (section?: ProblemsSection): Route => ({ view: "library", tab: "problems", section });

/** Open the Problems tab, at `section` when one is given. */
export const openProblems = (section?: ProblemsSection) => go(problemsRoute(section));

/** Where a list on the tab is, for an Undo toast's link: problemsPlace("fixes-muted", t("Muted")) reads
 *  "Mods › Problems › Muted" and opens that list. */
export const problemsPlace = (section: ProblemsSection, name: string): Place =>
  place(t("Mods › Problems › {list}", { list: name }), () => openProblems(section), t("Open this list"));
