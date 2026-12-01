// Reorder a list by dragging its items with the mouse, or with Alt+Up and Alt+Down on the focused one. Works for a
// column, a row or a grid of same-size items. Whatever scrolls the list (the list itself or the page around it)
// scrolls by itself while an item is held near its top or bottom edge, and by the wheel. The held item stays inside
// the container (`ref`). Items mark themselves with `item(id)`.
// Touch and controller reorder through each list's menu (Move up, Move down), which calls `moveBy`.
// Owner: skeleton.
import { useLayoutEffect, useRef, type DragEvent as ReactDragEvent, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import { t } from "../lib/i18n";
import type { MenuEntry } from "./ContextMenu";

/** How far the pointer goes before a press turns into a drag (a shorter press stays a click). */
const DRAG_AT = 5;
/** The band near the scroll box's edges that scrolls it, and the fastest step per frame. */
const EDGE = 28;
const SPEED = 14;

/** The nearest box that scrolls `el` up and down (the list itself when it does). */
function scrollerOf(el: HTMLElement): HTMLElement {
  for (let n: HTMLElement | null = el; n; n = n.parentElement) {
    const y = getComputedStyle(n).overflowY;
    if ((y === "auto" || y === "scroll") && n.scrollHeight > n.clientHeight) return n;
  }
  return (document.scrollingElement as HTMLElement | null) ?? el;
}

export interface DragSort<K, E extends HTMLElement> {
  ref: RefObject<E | null>;
  /** Props for one item. */
  item: (id: K) => {
    "data-sort": string;
    onPointerDown: (e: ReactPointerEvent<HTMLElement>) => void;
    onKeyDown: (e: ReactKeyboardEvent<HTMLElement>) => void;
    onDragStart: (e: ReactDragEvent<HTMLElement>) => void;
  };
  /** Move an item one place up (-1) or down (1). False when it can't go further. */
  moveBy: (id: K, by: -1 | 1) => boolean;
  canMove: (id: K, by: -1 | 1) => boolean;
}

/** `onMove` gets the whole new order and the id that moved. */
export function useDragSort<K extends string | number, E extends HTMLElement = HTMLDivElement>(ids: K[], onMove: (ids: K[], moved: K) => void, disabled = false): DragSort<K, E> {
  const ref = useRef<E | null>(null);
  const latest = useRef({ ids, onMove, disabled });
  latest.current = { ids, onMove, disabled };
  // a keyboard move re-renders the list; whatever had focus in the moved item gets it back once it has
  const refocus = useRef<HTMLElement | null>(null);
  useLayoutEffect(() => {
    const el = refocus.current;
    if (!el) return;
    refocus.current = null;
    if (el.isConnected && document.activeElement !== el) el.focus();
  });

  const move = (from: number, to: number): boolean => {
    const { ids, onMove } = latest.current;
    if (from < 0 || to < 0 || from >= ids.length || to >= ids.length || from === to) return false;
    const next = ids.slice();
    const [x] = next.splice(from, 1);
    next.splice(to, 0, x);
    onMove(next, x);
    return true;
  };
  const canMove = (id: K, by: -1 | 1) => {
    const at = latest.current.ids.indexOf(id);
    return at >= 0 && at + by >= 0 && at + by < latest.current.ids.length && !latest.current.disabled;
  };
  const moveBy = (id: K, by: -1 | 1) => {
    if (!canMove(id, by)) return false;
    const at = latest.current.ids.indexOf(id);
    return move(at, at + by);
  };
  // items are matched to ids by their mark, not their place, so an unmarked element in the list changes nothing
  const indexOf = (mark: string | undefined) => latest.current.ids.findIndex((id) => String(id) === mark);

  const onPointerDown = (e: ReactPointerEvent<HTMLElement>) => {
    if (latest.current.disabled || e.button !== 0 || e.pointerType === "touch" || e.ctrlKey || e.shiftKey || e.altKey || e.metaKey) return;
    // a press in a text field selects text
    if ((e.target as HTMLElement).closest("input, textarea, select, [contenteditable]")) return;
    const box = ref.current;
    const el = e.currentTarget;
    if (!box) return;
    const sx = e.clientX, sy = e.clientY;
    let px = sx, py = sy;
    let items: HTMLElement[] = [];
    let rects: DOMRect[] = [];
    let from = -1, to = -1, scroll0 = 0, raf = 0, live = false;
    let scroller: HTMLElement = box;

    const begin = () => {
      items = Array.from(box.querySelectorAll<HTMLElement>("[data-sort]"));
      from = to = items.indexOf(el);
      if (from < 0) return false;
      rects = items.map((i) => i.getBoundingClientRect());
      scroller = scrollerOf(box);
      scroll0 = scroller.scrollTop;
      scroller.addEventListener("scroll", place, { passive: true });
      live = true;
      box.classList.add("is-sorting");
      el.classList.add("is-dragged");
      document.documentElement.classList.add("is-dragging");
      return true;
    };
    // where everything sits for the pointer now: the held item under it, the others shifted to make room
    const place = () => {
      if (!live) return;
      const ds = scroller.scrollTop - scroll0;
      const b = box.getBoundingClientRect();
      const own = rects[from];
      // the held item stays inside the list's visible box (rects are from the start, before any scrolling)
      const dx = Math.min(Math.max(px - sx, b.left - own.left), b.right - own.right);
      const dy = Math.min(Math.max(py - sy + ds, b.top + ds - own.top), b.bottom + ds - own.bottom);
      const cx = own.left + own.width / 2 + dx, cy = own.top + own.height / 2 + dy;
      let best = from, bestD = Infinity;
      rects.forEach((r, k) => {
        const d = (cx - (r.left + r.width / 2)) ** 2 + (cy - (r.top + r.height / 2)) ** 2;
        if (d < bestD) { bestD = d; best = k; }
      });
      to = best;
      items.forEach((it, k) => {
        if (k === from) { it.style.transform = `translate(${dx}px, ${dy}px)`; return; }
        const n = from < to && k > from && k <= to ? k - 1 : from > to && k < from && k >= to ? k + 1 : k;
        it.style.transform = n === k ? "" : `translate(${rects[n].left - rects[k].left}px, ${rects[n].top - rects[k].top}px)`;
      });
    };
    const edgeScroll = () => {
      raf = 0;
      if (!live || scroller.scrollHeight <= scroller.clientHeight) return;
      const r = scroller.getBoundingClientRect();
      const top = Math.max(r.top, 0), bottom = Math.min(r.bottom, window.innerHeight);
      const step = py < top + EDGE ? -Math.ceil(SPEED * (top + EDGE - py) / EDGE) : py > bottom - EDGE ? Math.ceil(SPEED * (py - bottom + EDGE) / EDGE) : 0;
      if (!step) return;
      // the scroll event moves everything into place
      scroller.scrollTop += step;
      raf = requestAnimationFrame(edgeScroll);
    };
    const reset = () => {
      scroller.removeEventListener("scroll", place);
      // no transition while the list settles into its new order
      box.classList.remove("is-sorting");
      el.classList.remove("is-dragged");
      document.documentElement.classList.remove("is-dragging");
      for (const it of items) it.style.transform = "";
    };
    const onMovePtr = (ev: PointerEvent) => {
      if (ev.pointerId !== e.pointerId) return;
      px = ev.clientX; py = ev.clientY;
      if (!live) {
        if (Math.abs(px - sx) < DRAG_AT && Math.abs(py - sy) < DRAG_AT) return;
        if (!begin()) { end(); return; }
        window.getSelection()?.removeAllRanges();
      }
      ev.preventDefault();
      place();
      if (!raf) raf = requestAnimationFrame(edgeScroll);
    };
    // the click that ends a drag isn't a click on the item
    const eatClick = () => {
      const stop = (ev: MouseEvent) => { ev.stopPropagation(); ev.preventDefault(); };
      window.addEventListener("click", stop, { capture: true, once: true });
      window.setTimeout(() => window.removeEventListener("click", stop, { capture: true }));
    };
    const end = (drop = false) => {
      window.removeEventListener("pointermove", onMovePtr);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onCancel);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", onCancel);
      if (raf) cancelAnimationFrame(raf);
      if (!live) return;
      live = false;
      eatClick();
      const [a, b] = [items[from]?.dataset.sort, items[to]?.dataset.sort];
      reset();
      if (drop) move(indexOf(a), indexOf(b));
    };
    const onUp = (ev: PointerEvent) => { if (ev.pointerId === e.pointerId) end(true); };
    const onCancel = () => end(false);
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key !== "Escape" || !live) return;
      ev.preventDefault(); ev.stopPropagation();
      end(false);
    };
    window.addEventListener("pointermove", onMovePtr);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onCancel);
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", onCancel);
  };

  const item = (id: K) => ({
    "data-sort": String(id),
    onPointerDown,
    // a picture inside (a game icon, a profile thumb) would start the browser's own drag instead
    onDragStart: (e: ReactDragEvent<HTMLElement>) => e.preventDefault(),
    onKeyDown: (e: ReactKeyboardEvent<HTMLElement>) => {
      if (!e.altKey || e.ctrlKey || e.shiftKey || e.metaKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
      e.preventDefault(); e.stopPropagation();
      refocus.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      if (!moveBy(id, e.key === "ArrowUp" ? -1 : 1)) refocus.current = null;
    },
  });

  return { ref, item, moveBy, canMove };
}

/** Move up and Move down for a list's menu (how touch and the controller reorder it). */
export function moveMenu<K extends string | number, E extends HTMLElement>(sort: DragSort<K, E>, id: K): MenuEntry[] {
  return [
    { label: t("Move up"), icon: "up", keys: "Alt+Up", title: t("Or drag it"), disabled: !sort.canMove(id, -1), onClick: () => void sort.moveBy(id, -1) },
    { label: t("Move down"), icon: "down", keys: "Alt+Down", title: t("Or drag it"), disabled: !sort.canMove(id, 1), onClick: () => void sort.moveBy(id, 1) },
  ];
}
