// A wrapping grid that shows only its first rows, with a Show more button under it. Home lists each section this way,
// so nothing on the page scrolls sideways and the wheel always scrolls the page. The columns come from the grid's own
// CSS (repeat(auto-fill, ...)) and a ResizeObserver counts them, so two rows stay two rows at any window size. Show
// more adds two rows a click until every item shows, then Show less goes back to the first rows. Nothing is
// remembered: a grid opens with its first rows each time. gridKeys moves focus with the arrow keys in any row or grid
// that wraps. Owner: UI kit.
import { useCallback, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { flushSync } from "react-dom";
import { Button } from "./kit";
import { t } from "../lib/i18n";
import "./grid-rows.css";

/** Rows each Show more adds. */
const STEP = 2;
const FOCUSABLE = 'button:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';
const KEYS = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"];

export interface GridRows {
  /** Goes on the grid element (display: grid, with repeat(auto-fill, ...) columns). */
  ref: (el: HTMLElement | null) => (() => void) | undefined;
  /** How many items to draw: the rows showing times the columns. */
  limit: number;
  /** true for Show more, false for Show less, null when every item fits in the first rows. */
  more: boolean | null;
  /** What the button does. */
  toggle: (e: MouseEvent) => void;
}

/** How many columns each kind of grid had last, so the next one draws the right number of items at once. */
const lastCols = new Map<string, number>();

/** Shows `start` rows of a grid of `total` items, and two more rows each time Show more is pressed. `kind` names grids
 *  that are as wide as each other with columns alike. */
export function useGridRows(start: number, total: number, kind: string): GridRows {
  const [cols, setCols] = useState(() => lastCols.get(kind) ?? 4);
  const [rows, setRows] = useState(start);
  const grid = useRef<HTMLElement | null>(null);
  const ref = useCallback((el: HTMLElement | null) => {
    grid.current = el;
    if (!el) return undefined;
    const measure = () => {
      const tracks = getComputedStyle(el).gridTemplateColumns;
      const n = tracks && tracks !== "none" ? tracks.split(" ").filter(Boolean).length : 0;
      if (!n) return;
      lastCols.set(kind, n);
      setCols(n);
    };
    // answers first with the page's own layout, before it is painted: the rows a wrong guess left short are there in
    // the same frame, and nothing is measured while the page mounts
    const ro = new ResizeObserver(() => flushSync(measure));
    ro.observe(el);
    return () => {
      ro.disconnect();
      if (grid.current === el) grid.current = null;
    };
  }, [kind]);

  const limit = rows * cols;
  const more = total > limit ? true : rows > start ? false : null;

  // Show more pressed with a key or a controller's A: focus goes to the first item it added
  const focusAt = useRef<number | null>(null);
  // Show less: the section comes back into view when the page had scrolled past its top
  const collapsed = useRef(false);
  useLayoutEffect(() => {
    const el = grid.current;
    const at = focusAt.current;
    focusAt.current = null;
    if (el && at !== null) {
      const cell = el.children[at] as HTMLElement | undefined;
      (cell?.matches(FOCUSABLE) ? cell : cell?.querySelector<HTMLElement>(FOCUSABLE))?.focus();
    }
    if (el && collapsed.current) {
      collapsed.current = false;
      const box = el.closest("section") ?? el;
      const view = scrollBox(box);
      if (box.getBoundingClientRect().top < (view ? view.getBoundingClientRect().top : 0)) box.scrollIntoView({ block: "start", behavior: "instant" });
    }
  }, [rows]);

  const toggle = (e: MouseEvent) => {
    if (more) {
      // a click made with a key or a controller has no pointer behind it (detail 0)
      if (e.detail === 0) focusAt.current = limit;
      setRows((r) => r + STEP);
    } else {
      collapsed.current = true;
      setRows(start);
    }
  };
  return { ref, limit, more, toggle };
}

/** The Show more or Show less button. It goes right after the grid; `items` is the selector gridKeys uses there, so
 *  Up from the button goes back into the grid. */
export function ShowMore({ grid, items }: { grid: GridRows; items: string }) {
  if (grid.more === null) return null;
  const up = (e: KeyboardEvent<HTMLElement>) => {
    if (e.key !== "ArrowUp" || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const from = e.target as HTMLElement;
    const list = e.currentTarget.previousElementSibling?.querySelectorAll<HTMLElement>(items);
    const to = list && nearest([...list], from, -1);
    if (!to) return;
    e.preventDefault();
    to.focus();
  };
  return (
    <div className="grid-more" onKeyDown={up}>
      <Button size="sm" variant="secondary" onClick={grid.toggle}>{grid.more ? t("Show more") : t("Show less")}</Button>
    </div>
  );
}

/** Arrow keys in a row or grid that wraps. Left and Right step through the items in order, Up and Down go to the
 *  closest item on the line above or below (Down from the last line goes to Show more), Home and End to the first
 *  and last. A key with nowhere to go is left to the page. */
export function gridKeys(e: KeyboardEvent<HTMLElement>, selector: string) {
  if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || !KEYS.includes(e.key)) return;
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>(selector)];
  const at = items.findIndex((x) => x === e.target);
  if (at < 0) return;
  const from = items[at]!;
  let to: HTMLElement | undefined;
  if (e.key === "ArrowLeft") to = items[at - 1];
  else if (e.key === "ArrowRight") to = items[at + 1];
  else if (e.key === "Home") to = items[0];
  else if (e.key === "End") to = items[items.length - 1];
  else if (e.key === "ArrowUp") to = nearest(items, from, -1);
  else {
    to = nearest(items, from, 1);
    const next = e.currentTarget.nextElementSibling;
    if (!to && next?.matches(".grid-more")) to = next.querySelector<HTMLElement>("button") ?? undefined;
  }
  if (!to || to === from) return;
  e.preventDefault();
  to.focus();
}

/** The item on the closest line above (-1) or below (1) `from`, and on that line the one closest to it across. */
function nearest(items: HTMLElement[], from: HTMLElement, dir: -1 | 1): HTMLElement | undefined {
  const a = from.getBoundingClientRect();
  const mid = a.left + a.width / 2;
  const boxes = items.map((el) => ({ el, r: el.getBoundingClientRect() }));
  let line: number | null = null;
  for (const { r } of boxes) {
    const off = (r.top - a.top) * dir;
    if (off > 2 && (line === null || off < (line - a.top) * dir)) line = r.top;
  }
  if (line === null) return undefined;
  let best: HTMLElement | undefined, gap = Infinity;
  for (const { el, r } of boxes) {
    if (Math.abs(r.top - line) > 2) continue;
    const d = Math.abs(r.left + r.width / 2 - mid);
    if (d < gap) { gap = d; best = el; }
  }
  return best;
}

/** The nearest box above `el` that scrolls up and down, or null for the window. */
function scrollBox(el: Element): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(p).overflowY)) return p;
  }
  return null;
}
