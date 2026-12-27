// The row over a grid with a selection (All mods, the fix cards in Mods > Problems): a box that selects all, then what can be
// done with all of them or with the selected ones, and a count on the right. Once the row is scrolled away, the selection's
// actions float at the bottom instead. Owner: LIBRARY area.
import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { Icon } from "../../ui/Icon";
import { t } from "../../lib/i18n";
import { scroller } from "./useBatched";

/** Whether the row `ref` is on is in sight (not scrolled away or under a theme's header that stays at the top). */
export function useBarSeen(on: boolean): { ref: RefObject<HTMLDivElement | null>; seen: boolean } {
  const ref = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(true);
  useEffect(() => {
    const el = ref.current;
    if (!on || !el || typeof IntersectionObserver === "undefined") { setSeen(on); return; }
    // in the next frame, once the page has mounted: this measures it
    let io: IntersectionObserver | null = null;
    const raf = requestAnimationFrame(() => {
      const root = scroller(el);
      const head = root?.querySelector<HTMLElement>(".page-h");
      const cover = head && getComputedStyle(head).position === "sticky" ? head.offsetHeight : 0;
      io = new IntersectionObserver(([e]) => setSeen(!!e?.isIntersecting), { root, rootMargin: `-${cover}px 0px 0px 0px` });
      io.observe(el);
    });
    return () => { cancelAnimationFrame(raf); io?.disconnect(); };
  }, [on]);
  return { ref, seen };
}

/** `n` of `of` are selected. `allTip`: what the box says while not all are. */
export function ListBar({ ref, n, of, onAll, onNone, allTip, count, children }: {
  ref: RefObject<HTMLDivElement | null>; n: number; of: number; onAll: () => void; onNone: () => void; allTip: string; count?: ReactNode; children: ReactNode;
}) {
  const every = n === of && of > 0;
  return (
    <div ref={ref} className="mod-listbar" role="toolbar" aria-label={t("The list")}>
      <button type="button" role="checkbox" aria-checked={every ? true : n ? "mixed" : false}
        className={`check mod-listbar-all${n ? " on" : ""}`} title={every ? t("Clear the selection (Esc)") : allTip} onClick={every ? onNone : onAll}>
        <span className="check-box" aria-hidden="true"><Icon name={n && !every ? "minus" : "check"} /></span>
        <span className="check-t">{n ? t("{n} selected", { n }) : t("Select all")}</span>
      </button>
      {children}
      {count && <span className="hint mod-listbar-n">{count}</span>}
    </div>
  );
}

/** The selection's actions at the bottom of the view. */
export function FloatBar({ n, label, children }: { n: number; label: string; children: ReactNode }) {
  return (
    <div className="floatbar mod-bulk" role="toolbar" aria-label={label}>
      <span className="floatbar-n">{t("{n} selected", { n })}</span>
      {children}
    </div>
  );
}
