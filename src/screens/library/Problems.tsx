// Mods' Problems tab: what's wrong with the current game's mods, on one page under the same header as Updates.
// Problems in a mod's files (ProblemsPanel), mods a game update broke with the fixers and its Muted and Dismissed
// fixers lists (FixesPanel), conflicts between mods that are on (ConflictsPanel) and keys two mods both use
// (KeyClashesPanel), each with its fixes. The route holds where to look: { view: "library", tab: "problems", section }
// with a panel ("problems", "fixes", "conflicts", "key-clashes") or a folded list in one ("fixes-muted",
// "fixes-dismissed") scrolls there, opens the list and flashes it, then clears the section (problemsPlace.ts builds
// these routes). A search (mod name, character, what is wrong) and filters (kind of problem, game, fixed or not) sit
// above the panels, which read them from modtools/problemFilter.ts. Arrow keys move between the buttons, as a
// controller's d-pad does, and ArrowDown in the search goes to the first result. Looking at the tab clears the red
// count on Mods and on the tab (modtools/toolsBadge.ts, ModtoolsOverlays.tsx). Owner: LIBRARY area; MODTOOLS and
// FIXES own the panels.
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import type { GameId } from "../../lib/api";
import { moveFocusFrom } from "../../lib/gamepad";
import { gameName } from "../../lib/games";
import { t } from "../../lib/i18n";
import { jumpToElement } from "../../lib/smoothScroll";
import { consumeRoute, goIn, keepOnPage, keptOnPage, useNav, useRoute, useShownGames } from "../../lib/store";
import { Button, PageHeader, SearchField, Segmented, Select } from "../../ui/kit";
import {
  filtering, NO_FILTER, ProblemFilterContext, type ProblemFilter, type ProblemKind, type ProblemState,
} from "../modtools/problemFilter";
import { ConflictsPanel, KeyClashesPanel, ProblemsPanel } from "../modtools/ToolsPanels";
import { FixesPanel } from "../tools/FixesPanel";
import type { ProblemsSection } from "./problemsPlace";

/** What the tab lists, for its hover tip and the page's subtitle. */
export const problemsTip = () => t("Broken files, mods a game update broke, conflicts, and key clashes");

/** The panel each folded list is in. The list only draws once its panel has loaded, and not at all when it's empty. */
const IN_PANEL: Partial<Record<ProblemsSection, ProblemsSection>> = { "fixes-muted": "fixes", "fixes-dismissed": "fixes" };
const ARROWS: Record<string, [number, number]> = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] };
const MOVES_FROM = "button, a[href], input[type='checkbox'], [role='button']";

export function Problems({ game, tabs }: { game: GameId; tabs: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  // the filters go with this step of the history, so Back from a mod's page finds them
  const [filter, setFilter] = useState<ProblemFilter>(() => keptOnPage<ProblemFilter>("problems.filter") ?? NO_FILTER);
  const { n: step } = useNav();
  useEffect(() => { keepOnPage("problems.filter", filter); }, [step, filter]);
  useSection(box);
  // a route to one panel or list shows it, whatever the filters hid
  const section = useRoute().section;
  useEffect(() => { if (section) setFilter((f) => (f.kind === "all" && f.state === "all" ? f : { ...f, kind: "all", state: "all" })); }, [section]);
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const d = ARROWS[e.key];
    if (!d || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    const el = e.target as HTMLElement;
    // not from a menu or window a panel opened over the page
    if (!e.currentTarget.contains(el)) return;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) && (el as HTMLInputElement).type !== "checkbox") return;
    // the d-pad's moves start from a button, link or box; from anything else (a list's fold) the arrow scrolls
    if (!el.matches(MOVES_FROM)) return;
    moveFocusFrom(el, d[0], d[1]);
    // with nothing that way the arrow scrolls the page as usual
    if (document.activeElement !== el) e.preventDefault();
  };
  return (
    <>
      <PageHeader title={t("Mods")} icon="mods" sub={problemsTip()} actions={tabs} />
      <div ref={box} className="lib-problems" onKeyDown={onKey}>
        <ProblemFilters game={game} filter={filter} onChange={setFilter} box={box} />
        <ProblemFilterContext.Provider value={filter}>
          {/* a mod that shows broken in game is why most people come here */}
          <FixesPanel game={game} />
          <ProblemsPanel />
          <ConflictsPanel />
          <KeyClashesPanel />
        </ProblemFilterContext.Provider>
      </div>
    </>
  );
}

/** The search and filters above the panels, in the row style of the mod screens' own (ModTools.tsx). The game
 *  picker switches the tab's game, since each game's mods have their own problems. */
function ProblemFilters({ game, filter, onChange, box }: {
  game: GameId; filter: ProblemFilter; onChange: (f: ProblemFilter) => void; box: RefObject<HTMLDivElement | null>;
}) {
  const games = useShownGames();
  const set = (p: Partial<ProblemFilter>) => onChange({ ...filter, ...p });
  // ArrowDown or Enter in the search goes to the first button under the filters
  const first = () => box.current?.querySelector<HTMLElement>(".tp :is(.tp-list, .kc-list, .tp-none) :is(a[href], button:not([disabled]))")?.focus();
  return (
    <div className="mods-tools lib-problems-tools" role="search">
      <SearchField value={filter.search} onChange={(search) => set({ search })} className="library-search" placeholder={t("Search problems")}
        title={t("Finds problems by mod name, character, or what is wrong. Arrow down or Enter goes to the first match")} onEnter={first} />
      <Select<ProblemKind> value={filter.kind} onChange={(kind) => set({ kind })} title={t("Kind of problem")}
        options={[
          { value: "all", label: t("Every kind") },
          { value: "broken", label: t("Broken files") },
          { value: "warnings", label: t("Warnings") },
          { value: "update", label: t("Broken by a game update") },
          { value: "conflicts", label: t("Conflicts") },
          { value: "keys", label: t("Key clashes") },
        ]} />
      {games.length > 1 && (
        <Select<GameId> value={game} title={t("Game")} onChange={(id) => goIn(id, { view: "library", tab: "problems" })}
          options={games.map((g) => ({ value: g.id, label: gameName(g) }))} />
      )}
      <Segmented<ProblemState> size="sm" label={t("Fixed or not")} value={filter.state} onChange={(state) => set({ state })}
        options={[
          { value: "all", label: t("All"), title: t("Problems to fix and the ones fixed") },
          { value: "open", label: t("Not fixed"), title: t("Only what still needs fixing") },
          { value: "fixed", label: t("Fixed"), title: t("Mods fixed for a game update, and fixes made since gachamod started, each with an Undo") },
        ]} />
      {filtering(filter) && <Button size="sm" variant="ghost" icon="x" onClick={() => onChange(NO_FILTER)} title={t("Show every problem again")}>{t("Clear filters")}</Button>}
    </div>
  );
}

/** Go to the panel or list the route names, once. A list that isn't drawn yet gets its panel first, then the list
 *  itself if it shows up within a few seconds. */
function useSection(box: RefObject<HTMLDivElement | null>) {
  const section = useRoute().section as ProblemsSection | undefined;
  useEffect(() => {
    const root = box.current;
    if (!section || !root) return;
    const find = (id: string) => root.querySelector<HTMLElement>(`#${CSS.escape(id)}`);
    const now = find(section);
    const panel = IN_PANEL[section];
    if (now || !panel) { consumeRoute(["section"]); if (now) reveal(now); return; }
    const inPanel = find(panel);
    if (inPanel) reveal(inPanel);
    const watch = new MutationObserver(() => { const el = find(section); if (el) { done(); reveal(el); } });
    const timer = window.setTimeout(() => done(), 4000);
    const done = () => { watch.disconnect(); window.clearTimeout(timer); consumeRoute(["section"]); };
    watch.observe(root, { childList: true, subtree: true });
    return () => { watch.disconnect(); window.clearTimeout(timer); };
  }, [section, box]);
}

/** Open the list if it's folded, bring it into view and light it up, the way Settings shows a section
 *  (settings/paged.css .pg-flash). */
function reveal(el: HTMLElement) {
  for (let d = el.closest("details"); d; d = d.parentElement?.closest("details") ?? null) d.open = true;
  const block = el.getBoundingClientRect().height > window.innerHeight * 0.7 ? "start" : "center";
  jumpWhenScrolls(el, block);
  el.classList.remove("pg-flash");
  void el.offsetWidth;
  el.classList.add("pg-flash");
}

const STOPPERS = ["wheel", "pointerdown", "keydown", "touchstart"] as const;

/** Whether a box around `el` scrolls up and down. */
function scrolls(el: HTMLElement): boolean {
  for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
    const ov = getComputedStyle(p).overflowY;
    if ((ov === "auto" || ov === "scroll") && p.scrollHeight > p.clientHeight + 1) return true;
  }
  return false;
}

/** jumpToElement moves a page that scrolls. A page still too short to scroll, while its panels load, gets the jump
 *  once it grows enough to, unless the user scrolls, clicks or presses a key first. */
function jumpWhenScrolls(el: HTMLElement, block: ScrollLogicalPosition) {
  if (scrolls(el)) { jumpToElement(el, block); return; }
  const page = el.closest<HTMLElement>(".page") ?? document.body;
  const stop = () => {
    watch.disconnect();
    window.clearTimeout(timer);
    for (const e of STOPPERS) window.removeEventListener(e, stop, true);
  };
  const watch = new ResizeObserver(() => {
    if (!el.isConnected) stop();
    else if (scrolls(el)) { stop(); jumpToElement(el, block); }
  });
  const timer = window.setTimeout(stop, 4000);
  for (const e of STOPPERS) window.addEventListener(e, stop, { capture: true, passive: true });
  watch.observe(page);
}
