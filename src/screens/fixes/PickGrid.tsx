// The grid under every view of Mods > Problems: the row with Select all and what can be done, the cards, and the bar at the
// bottom while that row is scrolled away. Selecting, keys and drawing in batches are the mod grid's own (ui/gridPick.ts,
// library/ListBar.tsx, library/useBatched.ts). Owner: FIXES area.
import { Fragment, useCallback, useRef, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { t } from "../../lib/i18n";
import { openMenu, type MenuEntry } from "../../ui/ContextMenu";
import { behindLayer } from "../../ui/kit";
import { useGridPick, type GridPick } from "../../ui/gridPick";
import { FloatBar, ListBar, useBarSeen } from "../library/ListBar";
import { useBatched } from "../library/useBatched";

/** What a card needs from the grid it's in. Each stays the same function, so only the cards that change draw again. */
export interface CardPick { open: (id: string, e: MouseEvent) => void; tick: (id: string, e: MouseEvent) => void; menu: (id: string, at: Element) => void }

export function PickGrid<T extends { id: string }>({ items, resetKey, label, bar, count, card, head, menu, onOpen }: {
  items: T[];
  /** A new one starts from the first batch again. */
  resetKey: string;
  label: string;
  /** The row's buttons, for the selection or for all of them while nothing is selected. */
  bar: (picked: T[], pick: GridPick<T>) => ReactNode;
  count?: ReactNode;
  card: (item: T, at: number, selected: boolean, on: CardPick) => ReactNode;
  /** A heading in front of a card. */
  head?: (at: number) => ReactNode;
  menu: (item: T, picked: T[]) => MenuEntry[];
  onOpen: (item: T) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const { limit, more, sentinel, reveal } = useBatched(items.length, resetKey);
  const pick = useGridPick({ items, box, reveal });
  const { ref, seen } = useBarSeen(items.length > 0);
  const now = useRef({ items, onOpen, menu });
  now.current = { items, onOpen, menu };
  const find = (id: string) => now.current.items.find((x) => x.id === id);

  const itemsFor = (item: T): MenuEntry[] => {
    const picked = pick.pickedNow.current, inIt = picked.some((x) => x.id === item.id);
    return [
      ...now.current.menu(item, inIt && picked.length > 1 ? picked : [item]),
      "-",
      { label: inIt ? t("Unselect") : t("Select"), icon: "select", keys: "Ctrl+Space", onClick: () => pick.flip(item.id) },
      now.current.items.length > 1 && picked.length < now.current.items.length && { label: t("Select all shown"), icon: "select", keys: "Ctrl+A", onClick: pick.all },
      picked.length > 0 && { label: t("Clear the selection"), icon: "x", keys: "Esc", onClick: pick.clear },
    ];
  };
  const open = useCallback((id: string, e: MouseEvent) => { if (pick.click(id, e)) return; const it = find(id); if (it) now.current.onOpen(it); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // the box takes one more in or out, and with Shift everything up to it
  const tick = useCallback((id: string, e: MouseEvent) => { if (!e.shiftKey || !pick.click(id, e)) pick.flip(id); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const openMenuOf = useCallback((id: string, at: Element) => { const it = find(id); if (it) openMenu(at, itemsFor(it)); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const on = useRef<CardPick>({ open, tick, menu: openMenuOf }).current;

  const onContextMenu = (e: MouseEvent<HTMLDivElement>) => {
    const id = (e.target as HTMLElement).closest<HTMLElement>(".mod-card")?.dataset.card;
    const it = id && find(id);
    if (!it) return;
    e.preventDefault();
    e.stopPropagation();
    openMenu(e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : (e.target as Element), itemsFor(it));
  };
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const hit = (e.target as HTMLElement).closest<HTMLElement>(".mod-card-hit");
    // Alt+Left and Alt+Right are Back and Forward
    if (!hit || behindLayer(hit) || e.altKey) return;
    const at = Number(hit.dataset.idx ?? -1);
    if (pick.key(e, at)) return;
    if (e.key === " " && items[at]) { e.preventDefault(); pick.flip(items[at].id); }
  };

  if (!items.length) return null;
  const actions = bar(pick.picked, pick);
  return (
    <div className="mod-grid-wrap">
      <ListBar ref={ref} n={pick.picked.length} of={items.length} onAll={pick.all} onNone={pick.clear} allTip={t("Select every card shown (Ctrl+A)")} count={count}>{actions}</ListBar>
      <div ref={box} className={`mod-grid cards fix-grid${pick.picked.length ? " is-picking" : ""}`} role="group" aria-label={label} onKeyDown={onKey} onContextMenu={onContextMenu}
        onKeyUp={(e) => { if (e.key === " " && (e.target as HTMLElement).closest(".mod-card-hit")) e.preventDefault(); }}>
        {(more ? items.slice(0, limit) : items).map((it, i) => (
          <Fragment key={it.id}>{head?.(i)}{card(it, i, pick.selected.has(it.id), on)}</Fragment>
        ))}
      </div>
      {more && <div ref={sentinel} style={{ height: 1 }} aria-hidden="true" />}
      {pick.picked.length > 0 && !seen && <FloatBar n={pick.picked.length} label={t("Selected cards")}>{actions}</FloatBar>}
    </div>
  );
}
