// What the search at the top of Settings found (menuSearch.ts): the matching panels themselves, live and straight in
// the page body like any page's panels, so they keep the page look. Each page's panels sit under a line saying where
// they normally live, with a button that goes there, and single settings that matched are lit. Lists on Mods'
// Problems tab show as links that open them there. With nothing found it says so in one line, with the closest pages
// and the global search, which looks through mods too. Owner: SETTINGS/AI area.
import { Fragment, useLayoutEffect, useMemo, useRef, type ComponentType } from "react";
import { Button } from "../../ui/kit";
import { Icon } from "../../ui/Icon";
import { openPalette } from "../../shell/state";
import { go, useGame } from "../../lib/store";
import { t } from "../../lib/i18n";
import { closestSettings, panelOf, searchSettings, type Found } from "./menuSearch";
import { openProblems } from "../library/problemsPlace";

/** Where a page's button goes: its one lit setting, its one panel, or the page. */
const target = (f: Extract<Found, { kind: "settings" }>) => (f.rows.length === 1 ? f.rows[0]! : f.panels.length === 1 ? f.panels[0]! : f.page.id);

/** `shown`: the pages in the list now, which the closest pages are picked from; `onPick` leaves the search for one. */
export function SearchResults({ query, shown, onPick }: { query: string; shown: string[]; onPick: (page: string) => void }) {
  const hasGame = !!useGame();
  const found = useMemo(() => searchSettings(query, hasGame), [query, hasGame]);
  const box = useRef<HTMLDivElement>(null);

  // light the matching rows, again when a list inside a panel finishes loading or redraws them
  useLayoutEffect(() => {
    const el = box.current;
    const ids = found.flatMap((f) => (f.kind === "settings" ? f.rows : []));
    if (!el || !ids.length) return;
    const sel = ids.map((id) => `[id="${CSS.escape(id)}"]`).join(",");
    const mark = () => el.querySelectorAll(sel).forEach((r) => { if (!r.classList.contains("pg-hit")) r.classList.add("pg-hit"); });
    mark();
    const mo = new MutationObserver(mark);
    mo.observe(el, { childList: true, subtree: true, attributes: true, attributeFilter: ["class"] });
    return () => { mo.disconnect(); el.querySelectorAll(".pg-hit").forEach((r) => r.classList.remove("pg-hit")); };
  }, [found]);

  const text = query.trim();
  if (!found.length) {
    const closest = closestSettings(text).filter((p) => shown.includes(p.id));
    return (
      <div className="pg-body">
        <div className="pg-none" role="status">
          <span>{t("Nothing in Settings matches “{text}”.", { text })}</span>
          {closest.length > 0 && <span className="hint">{t("Closest:")}</span>}
          {closest.map((p) => (
            <Button key={p.id} size="sm" icon={p.icon} onClick={() => onPick(p.id)} title={p.tip}>{p.label}</Button>
          ))}
          <Button size="sm" variant="ghost" icon="search" onClick={() => openPalette(text)} title={t("Opens the search for “{text}” (Ctrl+K)", { text })}>{t("Search everything")}</Button>
        </div>
      </div>
    );
  }
  return (
    <div className="pg-body" ref={box}>
      {found.map((f) => {
        if (f.kind === "problems") {
          return (
            <Fragment key="problems">
              <div className="pg-from"><span>{t("Mods › Problems")}</span></div>
              <div className="pg-links">
                {f.lists.map((l) => (
                  <button key={l.id} type="button" className="pg-link" onClick={() => openProblems(l.id)}
                    title={t("Opens Mods › Problems › {list}", { list: l.label })}>
                    <Icon name={l.icon} />
                    <span><b>{l.label}</b><span className="hint">{l.tip}</span></span>
                    <Icon name="right" />
                  </button>
                ))}
              </div>
            </Fragment>
          );
        }
        // a component that draws two panels draws once
        const parts: Array<[string, ComponentType]> = [];
        for (const id of f.panels) {
          const C = panelOf(id);
          if (C && !parts.some((p) => p[1] === C)) parts.push([id, C]);
        }
        return (
          <Fragment key={f.page.id}>
            <div className="pg-from">
              <span>{t("Settings › {page}", { page: f.page.label })}</span>
              <Button size="sm" variant="ghost" icon="right" onClick={() => go({ view: "settings", section: target(f) })}
                title={t("Leaves the search and opens {page}", { page: f.page.label })}>{t("Open page")}</Button>
            </div>
            {parts.map(([id, C]) => <C key={id} />)}
          </Fragment>
        );
      })}
    </div>
  );
}
