// The search at the top of Settings: one index of Settings' pages, panels and single settings (settingsSearch.ts) and
// of the lists on Mods' Problems tab, matched by searchMatch.ts the way the global search matches. Settings registers
// its panels here and a matching panel draws in the results (SearchResults.tsx); a Problems list shows as a link that
// opens it in Mods. It finds what's folded away too, and says what a route to it opens on the way. Owner: SETTINGS/AI
// area.
import type { ComponentType } from "react";
import type { PageInfo } from "./Paged";
import { ADVANCED, emptyNow, PAGES, PROBLEM_LISTS, SECTIONS, SETTINGS, type ProblemList } from "./settingsSearch";
import { aiShown } from "../../lib/ai";
import { t } from "../../lib/i18n";
import { loadsItself } from "../../lib/games";
import { currentGame } from "../../lib/store";
import { menuTestShown } from "../ingame/data";
import { runsHere } from "../../lib/platform";
import { CAN_TEST } from "../../lib/testing";

import { closestPages, foldsFor, matchMenus, type MatchMenu } from "./searchMatch";

// ── the panels, by route id ──

let panels: Record<string, ComponentType> = {};
/** Settings' panels by their route id. Two ids can share one component when it draws both panels. */
export function registerPanels(map: Record<string, ComponentType>) { panels = map; }
export const panelOf = (id: string): ComponentType | undefined => panels[id];

// ── matching ──

/** What the search found on one page: Settings' panels to draw there, or lists on Mods' Problems tab to link to. */
export type Found =
  | { kind: "settings"; page: PageInfo; panels: string[]; rows: string[] }
  | { kind: "problems"; lists: ProblemList[] };

const AI_ROWS = new Set(["set-ai-chatbot", "set-ai-adult", "set-ai-jobs"]);
const settingsMenu = (): MatchMenu => ({ id: "settings", where: t("Settings"), pages: PAGES, panels: SECTIONS, rows: SETTINGS });
const problemsMenu = (): MatchMenu => ({ id: "problems", where: t("Problems"), pages: [{ id: "problems", label: t("Problems") }],
  panels: PROBLEM_LISTS.map((l) => ({ ...l, page: "problems" })) });

/** Pages with matching panels, and the Problems lists that match, best first. The lists need a game. */
export function searchSettings(query: string, withProblems: boolean): Found[] {
  const ai = aiShown("useful");
  const menuTest = CAN_TEST && menuTestShown(currentGame()?.id);
  const menus = withProblems ? [settingsMenu(), problemsMenu()] : [settingsMenu()];
  const skip = (id: string) => (!ai && AI_ROWS.has(id)) || (CAN_TEST && !menuTest && id === "set-gamecheck") || (id === "set-switcher" && !loadsItself(currentGame())) || emptyNow(id) || !runsHere(id);
  return matchMenus(query, menus, skip).flatMap((h): Found[] => {
    if (h.menu === "problems") return [{ kind: "problems", lists: PROBLEM_LISTS.filter((l) => h.panels.includes(l.id)) }];
    const page = PAGES.find((p) => p.id === h.page);
    return page ? [{ kind: "settings", page, panels: h.panels, rows: h.rows }] : [];
  });
}

/** The pages to offer when nothing matches, closest first. */
export const closestSettings = (query: string): PageInfo[] =>
  closestPages(query, settingsMenu()).flatMap((id) => PAGES.filter((p) => p.id === id));

// ── what a route opens on the way (Paged.tsx) ──

/** Whether a panel or single setting sits under its page's "Advanced settings", so a route to it opens them. */
export const underMore = (id: string): boolean => !!foldsFor(id, settingsMenu(), ADVANCED)?.more;

/** The panel a single setting sits in, for a route to a row that isn't drawn (a list still empty, a row that shows
 *  only sometimes). */
export const panelFor = (id: string): string | undefined => SETTINGS.find((s) => s[0] === id)?.[1];
