// A list of mods (or anything with a picture) as tiles like the Mods grid, or as rows with a small picture. Settings ›
// Storage (biggest mods, copies, backups), Mods › Trash and Mods › Updates use it, so each has the same Grid and List
// switch, remembered per list. Arrow keys move between items, Enter opens one, the menu key or right-click opens its
// menu and a controller's X too. An item that leaves (moved to the trash, restored) hands focus to the one now in its
// place. A list that can select (`selected`, `onSelect`) does it like Mods: a click picks one item (or opens it, when
// it opens), Ctrl+click and Ctrl+Space add or take out one, Shift+click and Shift+arrows a range, Ctrl+A all
// (ui/selectAll.ts) and Esc none; the item's menu has the same, for a controller. Owner: LIBRARY area.
import { useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { pref, type Pref } from "../../lib/prefs";
import { t, tn } from "../../lib/i18n";
import { menuHandler, openMenu, type MenuEntry } from "../../ui/ContextMenu";
import type { IconName } from "../../ui/Icon";
import { Button, IconButton, Segmented } from "../../ui/kit";
import { moveInGrid } from "./gridNav";
import { useSelectAllKey } from "../../ui/selectAll";
import { Preview } from "./Preview";
import "./thumblist.css";

export type ListView = "grid" | "list";

export interface ThumbItem {
  key: string;
  title: string;
  /** The line under the title (character, game, what changed). */
  sub?: ReactNode;
  /** Small facts (size, when): a row under the text on a tile, a column on the right in a list. */
  meta?: ReactNode;
  picture: { src: string | null | undefined; thumb?: string | null; blur?: boolean; icon?: IconName };
  /** A tag: on the picture's corner on a tile, after the text in a list. */
  badge?: ReactNode;
  /** Before everything: a checkbox. */
  lead?: ReactNode;
  actions?: ReactNode;
  /** Selected. */
  on?: boolean;
  /** Dimmed, like a mod that is off. */
  off?: boolean;
  /** Click or Enter. */
  open?: () => void;
  /** The item's hover tip. */
  tip?: string;
  /** Its menu: right-click, the ... button and a controller's X. */
  menu?: () => MenuEntry[];
  /** More keys on the item itself. True when one was handled. */
  keys?: (e: KeyboardEvent<HTMLElement>) => boolean;
}

const views = new Map<string, Pref<ListView>>();
const viewPref = (id: string, fallback: ListView) => {
  let p = views.get(id);
  if (!p) views.set(id, (p = pref<ListView>(`view.${id}`, fallback, (r) => (r === "grid" || r === "list" ? r : undefined), (v) => v)));
  return p;
};

/** The Grid or List choice of one list, saved under `view.<id>`. */
export function useListView(id: string, fallback: ListView = "list"): [ListView, (v: ListView) => void] {
  const p = viewPref(id, fallback);
  return [p.use(), (v) => void p.set(v)];
}

export function ViewSwitch({ value, onChange }: { value: ListView; onChange: (v: ListView) => void }) {
  return (
    <Segmented size="sm" label={t("Layout")} value={value} onChange={onChange}
      options={[{ value: "grid", label: "", icon: "grid", title: t("Grid") }, { value: "list", label: "", icon: "list", title: t("List") }]} />
  );
}

/** The bar that shows while a list has a selection: how many, what to do with them, and Clear (Esc). */
export function SelectionBar({ count, onClear, label, children }: { count: number; onClear: () => void; label?: string; children: ReactNode }) {
  if (!count) return null;
  return (
    <div className="floatbar tl-selbar" role="toolbar" aria-label={label ?? t("Selected mods")}>
      <span className="floatbar-n">{t("{n} selected", { n: count })}</span>
      {children}
      <IconButton size="sm" icon="x" label={t("Clear the selection (Esc)")} onClick={onClear} />
    </div>
  );
}

/** True when every word of the search is in one of the texts. */
export function matchesSearch(words: string[], ...texts: Array<string | null | undefined>): boolean {
  if (!words.length) return true;
  const hay = texts.filter(Boolean).join(" ").toLowerCase();
  return words.every((w) => hay.includes(w));
}

const cx = (...c: Array<string | false | null | undefined>) => c.filter(Boolean).join(" ");
const EMPTY: ReadonlySet<string> = new Set();
const ownClick = (e: MouseEvent) => !(e.target as HTMLElement).closest("button, a, label, input, select, [role='link'], [role='checkbox']");

/** `page`: how many show before a Show more button (all when left out); `reset` starts over at that many when it
 *  changes (a new search or filter). `min` is the tile width, like the Mods grid's --tile-min. `selected` and
 *  `onSelect` make it a list that selects (see above). */
export function ThumbList({ items, view, label, className, page, reset, min, selected, onSelect }:
  { items: ThumbItem[]; view: ListView; label: string; className?: string; page?: number; reset?: string; min?: string;
    selected?: ReadonlySet<string>; onSelect?: (keys: Set<string>) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const last = useRef<{ key: string; at: number } | null>(null);
  const anchor = useRef<string | null>(null);
  const picks = selected ?? EMPTY;
  const select = onSelect && ((keys: Iterable<string>) => onSelect(new Set(keys)));
  const flip = (key: string) => {
    if (!select) return;
    const n = new Set(picks);
    if (n.has(key)) n.delete(key); else n.add(key);
    anchor.current = key;
    select(n);
  };
  /** From the anchor to `key`, added to what's picked when `add`. */
  const range = (key: string, add: boolean) => {
    if (!select) return false;
    const keys = items.map((x) => x.key);
    const a = anchor.current ? keys.indexOf(anchor.current) : -1, b = keys.indexOf(key);
    if (a < 0 || b < 0) return false;
    const [lo, hi] = a < b ? [a, b] : [b, a];
    select([...(add ? picks : []), ...keys.slice(lo, hi + 1)]);
    return true;
  };
  useSelectAllKey(box, select && items.length ? () => select(items.map((x) => x.key)) : null);
  const [shown, setShown] = useState(page ?? Infinity);
  const [was, setWas] = useState(reset);
  if (was !== reset) { setWas(reset); setShown(page ?? Infinity); }

  useLayoutEffect(() => {
    const f = last.current;
    if (!f || items.some((x) => x.key === f.key)) return;
    const a = document.activeElement;
    if (a && a !== document.body) return;
    const all = [...(box.current?.querySelectorAll<HTMLElement>(".tl-item") ?? [])];
    all[Math.min(f.at, all.length - 1)]?.focus();
  }, [items]);

  const list = items.slice(0, shown);
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const el = e.target as HTMLElement;
    if (el.classList.contains("tl-item")) {
      const it = list[[...box.current!.querySelectorAll(".tl-item")].indexOf(el)];
      if (it?.keys?.(e)) return;
      if (e.key === "Enter" && it?.open) { e.preventDefault(); it.open(); return; }
      if (select && it && e.key === " " && (e.ctrlKey || e.metaKey)) { e.preventDefault(); flip(it.key); return; }
    }
    if (select && e.key === "Escape" && picks.size) { e.preventDefault(); e.stopPropagation(); select([]); return; }
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) && (el as HTMLInputElement).type !== "checkbox") return;
    const from = list.find((x) => x.key === (el.closest<HTMLElement>(".tl-item")?.dataset.key ?? ""));
    if (!moveInGrid(e, box.current, ".tl-item") || !e.shiftKey || !select || !from) return;
    const to = (document.activeElement as HTMLElement | null)?.dataset.key;
    if (!anchor.current) anchor.current = from.key;
    if (to) range(to, false);
  };
  /** The item's menu, with selecting at the end when the list selects. */
  const menuOf = (x: ThumbItem): MenuEntry[] => {
    const own = x.menu?.() ?? [];
    if (!select) return own;
    const on = picks.has(x.key);
    return [...own, own.length ? "-" : false,
      { label: on ? t("Unselect") : t("Select"), icon: "select", keys: "Ctrl+Space", onClick: () => flip(x.key) },
      items.length > 1 && picks.size < items.length && { label: t("Select all"), icon: "select", keys: "Ctrl+A", onClick: () => select(items.map((y) => y.key)) },
      picks.size > 0 && { label: t("Clear the selection"), icon: "x", keys: "Esc", onClick: () => select([]) },
    ].filter(Boolean) as MenuEntry[];
  };

  const grid = view === "grid";
  return (
    <>
      <div ref={box} role={select ? "listbox" : "list"} aria-multiselectable={select ? true : undefined} aria-label={label} onKeyDown={onKey}
        className={cx(grid ? "tiles tl-grid" : "tl-rows", className)} style={grid && min ? ({ "--tile-min": min } as React.CSSProperties) : undefined}>
        {list.map((x, i) => {
          const hasMenu = !!x.menu || !!select;
          const more = hasMenu && <IconButton icon="more" size="sm" label={t("More actions (right-click or Shift+F10)")} data-pad-x-target data-pad-tip="x" pad="x"
            onClick={(e) => openMenu(e.currentTarget, menuOf(x))} />;
          const acts = (x.actions || more) && <span className="tl-acts">{x.actions}{more}</span>;
          const pic = <Preview className="tl-img" src={x.picture.src} thumb={x.picture.thumb} blur={x.picture.blur} icon={x.picture.icon ?? "mods"} />;
          const own = {
            role: select ? "option" : "listitem", "aria-selected": select ? picks.has(x.key) : undefined, "data-key": x.key,
            tabIndex: 0, title: x.tip, "data-pad-x": hasMenu ? "" : undefined,
            onFocus: () => { last.current = { key: x.key, at: i }; },
            onClick: x.open || select ? (e: MouseEvent) => {
              if (!ownClick(e)) return;
              if (select && (e.ctrlKey || e.metaKey)) { flip(x.key); return; }
              if (select && e.shiftKey && range(x.key, true)) return;
              anchor.current = x.key;
              if (x.open) x.open();
              else if (select) select(picks.size === 1 && picks.has(x.key) ? [] : [x.key]);
            } : undefined,
            onContextMenu: hasMenu ? menuHandler(() => menuOf(x)) : undefined,
          };
          return grid ? (
            <div key={x.key} {...own} className={cx("tile tl-item", (x.open || select) && "click", (x.on || picks.has(x.key)) && "sel", x.off && "off")}>
              <div className="tile-img">
                {pic}
                {x.lead && <span className="tile-tl">{x.lead}</span>}
                {x.badge && <span className="tile-tr">{x.badge}</span>}
              </div>
              <div className="tile-body">
                <span className="tile-t" title={x.title}>{x.title}</span>
                {x.sub && <span className="tile-sub">{x.sub}</span>}
                {x.meta && <span className="tile-meta">{x.meta}</span>}
                {acts}
              </div>
            </div>
          ) : (
            <div key={x.key} {...own} className={cx("tl-row tl-item", (x.open || select) && "click", (x.on || picks.has(x.key)) && "sel", x.off && "off")}>
              {x.lead}
              {pic}
              <span className="tl-text">
                <b className="tl-t" title={x.title}>{x.title}</b>
                {x.sub && <span className="tl-sub">{x.sub}</span>}
              </span>
              {x.badge}
              {x.meta && <span className="tl-meta">{x.meta}</span>}
              {acts}
            </div>
          );
        })}
      </div>
      {items.length > shown && (
        <Button size="sm" variant="ghost" className="tl-more" onClick={() => setShown(shown + (page ?? 0) * 2)}>
          {tn(Math.min((page ?? 0) * 2, items.length - shown), "Show {n} more", "Show {n} more")}
        </Button>
      )}
    </>
  );
}
