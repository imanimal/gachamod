// The frame around a row that scrolls sideways (screens/browse/sideScroll.ts). The row fades out at an end with more
// past it (kit.css), and a small round arrow sits in that fade and moves the row a screenful. The arrows are for the
// mouse: the keyboard and a controller step through the row's items and the row follows, so they're no Tab stop.
import type { ReactNode } from "react";
import { IconButton } from "./kit";
import { t } from "../lib/i18n";

export interface SideScroll { left: boolean; right: boolean; page: (dir: -1 | 1) => void }

/** Wrap the row (the element useSideScroll watches) in this. */
export function SideRow({ scroll, children }: { scroll: SideScroll; children: ReactNode }) {
  const arrow = (dir: -1 | 1, on: boolean) => (
    <IconButton className={`side-arrow ${dir < 0 ? "is-l" : "is-r"}${on ? " is-on" : ""}`} variant="secondary" size="sm"
      icon={dir < 0 ? "left" : "right"} label={dir < 0 ? t("Scroll left") : t("Scroll right")} tabIndex={-1} aria-hidden={!on}
      // a click leaves focus where it was, so the keyboard carries on in the row
      onMouseDown={(e) => e.preventDefault()} onClick={() => scroll.page(dir)} />
  );
  return (
    <div className="side-row">
      {children}
      {arrow(-1, scroll.left)}
      {arrow(1, scroll.right)}
    </div>
  );
}
