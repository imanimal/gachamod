// Mods' Problems tab: what's wrong with the current game's mods, on one page under the same header as Updates.
// Problems in a mod's files (ProblemsPanel), mods a game update broke with the fixers and its Muted and Dismissed
// fixers lists (FixesPanel), conflicts between mods that are on (ConflictsPanel) and keys two mods both use
// (KeyClashesPanel), each with its fixes. The route holds where to look: { view: "library", tab: "problems", section }
// with a panel ("problems", "fixes", "conflicts", "key-clashes") or a folded list in one ("fixes-muted",
// "fixes-dismissed") scrolls there, opens the list and flashes it, then clears the section (problemsPlace.ts builds
// these routes). Arrow keys move between the buttons, as a controller's d-pad does. Looking at the tab clears the red
// count on Mods and on the tab (modtools/toolsBadge.ts, ModtoolsOverlays.tsx). Owner: LIBRARY area; MODTOOLS and
// FIXES own the panels.
import { useEffect, useRef, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import type { GameId } from "../../lib/api";
import { moveFocusFrom } from "../../lib/gamepad";
import { t } from "../../lib/i18n";
import { jumpToElement } from "../../lib/smoothScroll";
import { consumeRoute, useRoute } from "../../lib/store";
import { PageHeader } from "../../ui/kit";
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
  useSection(box);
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
        <ProblemsPanel />
        <FixesPanel game={game} />
        <ConflictsPanel />
        <KeyClashesPanel />
      </div>
    </>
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
