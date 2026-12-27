// Selecting and moving in a grid or list of cards, one way for every grid that has a selection (ModGrid, the fix cards in
// Mods > Problems): Ctrl+click and Ctrl+Space flip one, Shift+click and Shift+arrows select up to it, Ctrl+A takes all,
// Esc lets go, arrows, Home and End move. The cards sit in `box`, each with a button `.mod-card-hit` that has its place in
// the list as data-idx. Owner: LIBRARY area.
import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { BATCH } from "../screens/library/useBatched";
import { behindLayer } from "./kit";
import { between, useSelectAllKey } from "./selectAll";

/** `ids` without the ones that aren't in the list any more; the same set when nothing goes. */
export function kept(selected: ReadonlySet<string>, ids: readonly string[]): ReadonlySet<string> {
  if (!selected.size) return selected;
  const here = new Set(ids);
  const next = [...selected].filter((id) => here.has(id));
  return next.length === selected.size ? selected : new Set(next);
}

/** The card above or below: in the next row that way, the one that stands nearest. -1 with no row there. `rects` measures one. */
export function rowStep(at: number, dir: 1 | -1, count: number, rect: (i: number) => { left: number; top: number }): number {
  const from = rect(at);
  let best = -1, far = Infinity, row = NaN;
  for (let i = at + dir; i >= 0 && i < count; i += dir) {
    const r = rect(i);
    if (Math.abs(r.top - from.top) < 2) continue;
    if (Number.isNaN(row)) row = r.top;
    else if (Math.abs(r.top - row) >= 2) break;
    const d = Math.abs(r.left - from.left);
    if (d < far) { far = d; best = i; }
  }
  return best;
}

export interface GridPick<T> {
  selected: ReadonlySet<string>;
  /** The selected items, in the list's order. */
  picked: T[];
  /** The same, for handlers that outlive a render. */
  pickedNow: RefObject<T[]>;
  set: (ids: Iterable<string>) => void;
  flip: (id: string) => void;
  all: () => void;
  clear: () => void;
  /** A click on a card: true when it changed the selection (Ctrl, Shift) and shouldn't open the card. */
  click: (id: string, e: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }) => boolean;
  /** A key on a card: true when it was one of the grid's own. */
  key: (e: KeyboardEvent, at: number) => boolean;
}

/** `reveal` draws up to a card that isn't drawn yet (useBatched). */
export function useGridPick<T extends { id: string }>({ items, box, reveal }: {
  items: readonly T[]; box: RefObject<HTMLElement | null>; reveal: (at: number, ahead?: number) => void;
}): GridPick<T> {
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const anchor = useRef<string | null>(null);
  const now = useRef(items);
  now.current = items;
  const ids = () => now.current.map((x) => x.id);

  // the selection only holds what is showing
  useEffect(() => { setSelected((s) => kept(s, items.map((x) => x.id))); }, [items]);
  const picked = useMemo(() => items.filter((x) => selected.has(x.id)), [items, selected]);
  const pickedNow = useRef(picked);
  pickedNow.current = picked;

  const set = useCallback((next: Iterable<string>) => setSelected(new Set(next)), []);
  const all = useCallback(() => setSelected(new Set(ids())), []); // eslint-disable-line react-hooks/exhaustive-deps
  const clear = useCallback(() => setSelected(new Set()), []);
  const flip = useCallback((id: string) => {
    setSelected((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
    anchor.current = id;
  }, []);
  const range = (toId: string, add: boolean) => {
    const list = ids();
    const run = between(list, anchor.current, toId);
    if (!run.length) return false;
    setSelected((s) => new Set([...(add ? s : []), ...run]));
    reveal(list.indexOf(run[run.length - 1]!));
    return true;
  };
  const click = useCallback((id: string, e: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }) => {
    if (e.ctrlKey || e.metaKey) { flip(id); return true; }
    if (e.shiftKey && range(id, true)) return true;
    anchor.current = id;
    return false;
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const key = (e: KeyboardEvent, at: number): boolean => {
    const item = items[at], grid = box.current;
    if (!item || !grid) return false;
    const move = (to: number) => {
      e.preventDefault();
      const cards = grid.querySelectorAll<HTMLElement>(".mod-card-hit");
      const next = Math.max(0, Math.min(items.length - 1, to));
      if (next < cards.length) cards[next]?.focus();
      else {
        // past the cards drawn so far: draw up to it, then focus it
        reveal(next, BATCH / 2);
        requestAnimationFrame(() => grid.querySelector<HTMLElement>(`.mod-card-hit[data-idx="${next}"]`)?.focus());
      }
      const target = items[next];
      if (e.shiftKey && target) { anchor.current ??= item.id; range(target.id, false); }
      return true;
    };
    const row = (dir: 1 | -1) => {
      const cards = grid.querySelectorAll<HTMLElement>(".mod-card-hit");
      const to = rowStep(at, dir, cards.length, (i) => cards[i]!.getBoundingClientRect());
      return move(to >= 0 ? to : dir < 0 ? at : cards.length < items.length ? cards.length : at);
    };
    switch (e.key) {
      case "ArrowRight": return move(at + 1);
      case "ArrowLeft": return move(at - 1);
      case "ArrowDown": return row(1);
      case "ArrowUp": return row(-1);
      case "Home": return move(0);
      case "End": return move(items.length - 1);
      case " ": if (!e.ctrlKey && !e.metaKey) return false; e.preventDefault(); flip(item.id); return true;
      case "Escape": if (!selected.size) return false; e.preventDefault(); e.stopPropagation(); clear(); return true;
      default: return false;
    }
  };

  // Esc lets go from anywhere on the page (not while typing or with a window open)
  useEffect(() => {
    if (!selected.size) return;
    const h = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector(".overlay, .ctx")) return;
      const el = e.target as HTMLElement | null;
      if (el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable)) return;
      if (!box.current || box.current.contains(el) || behindLayer(box.current)) return;
      e.preventDefault();
      clear();
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [selected, box, clear]);
  // Ctrl+A from anywhere on the page (selectAll.ts), not only from a card
  useSelectAllKey(box, items.length ? all : null);

  return { selected, picked, pickedNow, set, flip, all, clear, click, key };
}
