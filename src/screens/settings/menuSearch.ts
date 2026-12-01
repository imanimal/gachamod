// The search at the top of Settings: one index of Settings' pages, panels and single settings (settingsSearch.ts) and
// of the lists on Mods' Problems tab, matched by searchMatch.ts the way the global search matches. Settings registers
// its panels here and a matching panel draws in the results (SearchResults.tsx); a Problems list shows as a link that
// opens it in Mods. Owner: SETTINGS/AI area.
import type { ComponentType } from "react";
import type { PageInfo } from "./Paged";
import { PAGES, PROBLEM_LISTS, SECTIONS, SETTINGS, type ProblemList } from "./settingsSearch";
import { aiShown } from "../../lib/ai";
import { t } from "../../lib/i18n";
import { closestPages, matchMenus, type MatchMenu } from "./searchMatch";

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
  const menus = withProblems ? [settingsMenu(), problemsMenu()] : [settingsMenu()];
  return matchMenus(query, menus, (id) => !ai && AI_ROWS.has(id)).flatMap((h): Found[] => {
    if (h.menu === "problems") return [{ kind: "problems", lists: PROBLEM_LISTS.filter((l) => h.panels.includes(l.id)) }];
    const page = PAGES.find((p) => p.id === h.page);
    return page ? [{ kind: "settings", page, panels: h.panels, rows: h.rows }] : [];
  });
}

/** The pages to offer when nothing matches, closest first. */
export const closestSettings = (query: string): PageInfo[] =>
  closestPages(query, settingsMenu()).flatMap((id) => PAGES.filter((p) => p.id === id));
