// The character filter: one row of portraits that scrolls sideways (wheel, arrows, keys), or every character in a
// grid when expanded, with a search over it that knows their other names too. Fine with 100+ characters. Owner: BROWSE area.
import { memo, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import type { GameId } from "../../lib/api";
import { charNoun } from "../../lib/games";
import type { GbCategoryRef } from "../../lib/gamebanana";
import { usePortraitBatch } from "../../lib/portraits";
import { Button, IconButton, SearchField } from "../../ui/kit";
import { SideRow } from "../../ui/SideRow";
import { Icon } from "../../ui/Icon";
import { menuFor, menuHandler, type MenuEntry } from "../../ui/ContextMenu";
import { Portrait } from "../../ui/Portrait";
import { english, t } from "../../lib/i18n";
import { inWindow, useRest } from "../../ui/firstFrame";
import { placeMatcher, searchNames } from "../library/charSearch";
import { reveal, rowKeys, useRovingTab, useSideScroll } from "./sideScroll";

const EXPAND_KEY = "gm.browse.charsOpen";

/** Drawn again only when its characters or the pick change: Browse draws itself again with every batch of cards, and this
 *  row holds a hundred portraits and more. Its first frame has the ones in view (all when one is picked). */
export const CharRow = memo(function CharRow({ game, chars, value, all, onChange, expanded, onExpanded, here, hereNow }: {
  game: GameId; chars: GbCategoryRef[]; value: string | null;
  /** Every character shows: none picked, and no category either. */
  all: boolean; onChange: (name: string | null) => void;
  expanded: boolean; onExpanded: (v: boolean) => void;
  /** In the menu over a game: who is on screen there (`hereNow`), or was last. One button filters to them. */
  here?: string | null; hereNow?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const rest = useRest() || !!value;
  const [query, setQuery] = useState("");
  const typed = useDeferredValue(expanded ? query : "");
  const found = useMemo(() => { const fits = placeMatcher(typed); return fits ? chars.filter((c) => fits(searchNames(game, c.name))) : chars; }, [game, chars, typed]);
  const scroll = useSideScroll(ref, [found.length, expanded, rest]);
  usePortraitBatch(game, chars.map((c) => c.name));
  // one Tab stop for the whole row; the arrow keys move inside it
  useRovingTab(ref, ".gb-ch");
  const noun = charNoun(game);

  // keep the picked character in view (scrolling the row only: the page stays where it is)
  useEffect(() => {
    if (expanded || !value) return;
    const raf = requestAnimationFrame(() => {
      const row = ref.current, el = row?.querySelector<HTMLElement>(".gb-ch.on");
      if (row && el) reveal(row, el, "center");
    });
    return () => cancelAnimationFrame(raf);
  }, [value, chars.length, expanded]);

  const want = value?.toLowerCase();
  const buttons = useMemo(() => {
    // the shared character menu, but "Find mods online" filters Browse here instead of leaving it
    const browseMenu = (name: string, on: boolean): MenuEntry[] => menuFor("character", { game, name }).map((it) =>
      it && it !== "-" && "label" in it && english(it.label) === "Find mods online"
        ? on ? { label: t("Show all"), icon: "characters", onClick: () => onChange(null) } : { label: t("Show only {name}", { name }), icon: "browse", onClick: () => onChange(name) }
        : it);
    return (rest ? found : found.slice(0, inWindow(60, 260, 24))).map((c) => {
      const on = c.name.toLowerCase() === want;
      return (
        <button key={c.id} type="button" className={`gb-ch${on ? " on" : ""}`} aria-pressed={on} title={on ? t("{name} (click again for all)", { name: c.name }) : c.name}
          onClick={() => onChange(on ? null : c.name)} onContextMenu={menuHandler(() => browseMenu(c.name, on))}>
          <Portrait game={game} name={c.name} icon={c.icon} size="2.6rem" className="gb-ch-img" />
          <span className="gb-ch-t">{c.name}</span>
        </button>
      );
    });
  }, [game, found, want, onChange, rest]);

  if (!chars.length) return null;
  const many = charNoun(game, true).toLowerCase();
  const seen = here ? chars.find((c) => c.name.toLowerCase() === here.toLowerCase()) : undefined;
  const seenOn = !!seen && seen.name.toLowerCase() === want;
  return (
    <div className={`gb-chars${expanded ? " is-open" : ""}`}>
      {expanded && <SearchField value={query} onChange={setQuery} className="gb-chars-find" placeholder={t("Search {noun}", { noun: noun.toLowerCase() })}
        onEnter={() => { const first = found[0]; if (query.trim() && first) onChange(first.name); }} onDown={() => ref.current?.querySelector<HTMLElement>(".gb-ch")?.focus()} />}
      {seen && <Button size="sm" variant={seenOn ? "primary" : "secondary"} className="gb-here" aria-pressed={seenOn} title={seenOn ? t("{name} (click again for all)", { name: seen.name }) : t("Only mods for {name}", { name: seen.name })}
        onClick={() => onChange(seenOn ? null : seen.name)}><Portrait game={game} name={seen.name} icon={seen.icon} size="1.35rem" /><span>{hereNow ? t("On screen: {name}", { name: seen.name }) : seen.name}</span></Button>}
      <SideRow scroll={scroll}>
      <div ref={ref} className="gb-chars-list" role="toolbar" aria-label={noun} onKeyDown={(e) => rowKeys(e, ".gb-ch")}>
        {!typed.trim() && <button type="button" className={`gb-ch gb-ch-all${all ? " on" : ""}`} aria-pressed={all} title={t("Every {noun}", { noun: many })} onClick={() => onChange(null)}>
          <span className="gb-ch-img"><Icon name="characters" /></span>
          <span className="gb-ch-t">{t("All")}</span>
        </button>}
        {buttons}
        {!found.length && <span className="hint gb-chars-none">{t("Nothing matches")}</span>}
      </div>
      </SideRow>
      <IconButton className="gb-chars-more" size="sm" icon={expanded ? "collapse" : "grid"} on={expanded}
        label={expanded ? t("Show {noun} in one row", { noun: noun.toLowerCase() }) : t("Show every {noun} ({n})", { noun: many, n: chars.length })}
        onClick={() => { onExpanded(!expanded); setQuery(""); try { localStorage.setItem(EXPAND_KEY, expanded ? "0" : "1"); } catch { /* storage off */ } }} />
    </div>
  );
});

export const charsOpenAtStart = () => { try { return localStorage.getItem(EXPAND_KEY) === "1"; } catch { return false; } };
