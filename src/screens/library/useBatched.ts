// Long card lists drawn in batches: the first cards at once, more each time the end comes near. Used by ModGrid and
// the profile page. Owner: LIBRARY area.
import { useCallback, useEffect, useState } from "react";

/** Cards drawn at first and added each time the end of the list comes near. */
export const BATCH = 60;

/** The nearest box above `el` that scrolls up and down (`.view`), or null for the window. */
export function scroller(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(p).overflowY)) return p;
  }
  return null;
}

/** How many of `count` cards to draw. `sentinel` goes on an element after the cards (only while `more`); `reveal(at)`
 *  draws up to card `at` (and `ahead` more) for keys, ranges and jumps past the end. A new `resetKey` (a game, a tab, a
 *  search) starts from one batch again, already in the render that sees it. */
export function useBatched(count: number, resetKey: unknown) {
  const [key, setKey] = useState(resetKey);
  const [limit, setLimit] = useState(BATCH);
  const fresh = Object.is(key, resetKey);
  if (!fresh) {
    setKey(resetKey);
    setLimit(BATCH);
  }
  const drawn = fresh ? limit : BATCH;
  const more = count > drawn;
  const [el, sentinel] = useState<HTMLElement | null>(null);
  useEffect(() => {
    if (!more || !el) return;
    if (typeof IntersectionObserver === "undefined") { setLimit(Infinity); return; }
    // observed again after each batch, so a tall window keeps filling until the end is out of reach. Three screens
    // ahead, so the cards are there for their pictures to load that far ahead (ui/LazyImg.tsx).
    const io = new IntersectionObserver((es) => { if (es.some((e) => e.isIntersecting)) setLimit((l) => l + BATCH); },
      { root: scroller(el), rootMargin: "300% 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, [more, drawn, el]);
  const reveal = useCallback((at: number, ahead = 0) => setLimit((l) => Math.max(l, at + 1 + ahead)), []);
  return { limit: drawn, more, sentinel, reveal };
}
