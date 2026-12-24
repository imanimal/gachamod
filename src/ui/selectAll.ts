// Ctrl+A selects every item of the list on screen, not the page's text, wherever focus is on the page (a text field
// keeps Ctrl+A for its own text). Each list with a selection registers its box with useSelectAllKey. When several
// show, the one holding focus answers, else the first one registered; a list behind a window (a dialog, a drawer)
// doesn't answer while the window's own list does, and nothing answers while a menu is open. Owner: KIT area.
import { useEffect, useRef, type RefObject } from "react";
import { behindLayer } from "./kit";

/** The items from `a` to `b` in a list, both with it, whichever comes first (Shift+click, Shift+arrows). Empty when one
 *  isn't in it. */
export function between<T>(ids: readonly T[], a: T | null, b: T): T[] {
  const from = a === null ? -1 : ids.indexOf(a), to = ids.indexOf(b);
  return from < 0 || to < 0 ? [] : ids.slice(Math.min(from, to), Math.max(from, to) + 1);
}

interface Entry { box: RefObject<HTMLElement | null>; run: () => void }
const lists: Entry[] = [];

const typing = (el: Element | null) => !!el && ((el instanceof HTMLInputElement && !/^(checkbox|radio|button|submit|range|color)$/.test(el.type))
  || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement || (el instanceof HTMLElement && el.isContentEditable));

function onKey(e: KeyboardEvent) {
  if (e.key.toLowerCase() !== "a" || !(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.defaultPrevented) return;
  if (typing(document.activeElement) || document.querySelector(".ctx")) return;
  const live = lists.filter(({ box }) => {
    const el = box.current;
    return !!el && el.isConnected && el.getClientRects().length > 0 && !behindLayer(el);
  });
  const pick = live.find(({ box }) => box.current!.contains(document.activeElement)) ?? live[0];
  if (!pick) return;
  e.preventDefault();
  pick.run();
}

/** Ctrl+A anywhere on the page calls `selectAll` while `box` shows (see above). Pass null to turn it off. */
export function useSelectAllKey(box: RefObject<HTMLElement | null>, selectAll: (() => void) | null | undefined) {
  const run = useRef(selectAll);
  run.current = selectAll;
  const on = !!selectAll;
  useEffect(() => {
    if (!on) return;
    const entry: Entry = { box, run: () => run.current?.() };
    if (!lists.length) window.addEventListener("keydown", onKey);
    lists.push(entry);
    return () => {
      lists.splice(lists.indexOf(entry), 1);
      if (!lists.length) window.removeEventListener("keydown", onKey);
    };
  }, [on, box]);
}
