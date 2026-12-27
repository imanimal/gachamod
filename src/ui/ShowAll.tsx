// "Show all" for a row that scrolls sideways (browse/sideScroll.ts): one button lays the whole row out on as many
// lines as it needs, and puts it back in one row. A row stays open while its page does (the next character's strip is the same row) and
// starts as one row the next time (owner, 2026-12-27: Browse's characters).
// The row gets the class `is-all` while open (kit.css).
import { useEffect, useSyncExternalStore } from "react";
import { IconButton } from "./kit";
import { t } from "../lib/i18n";

// they were kept between starts once
try { localStorage.removeItem("gm.rowsOpen"); } catch { /* storage off */ }
const subs = new Set<() => void>();
const open = new Set<string>();
/** How many copies of each row are drawn. */
const drawn = new Map<string, number>();
/** A row that is gone this long is closed: the next character's page takes its place before that. */
const GONE_MS = 400;
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** Whether the row `id` is laid out in full, and a toggle for it. */
export function useRowOpen(id: string): [boolean, () => void] {
  const on = useSyncExternalStore(subscribe, () => open.has(id));
  useEffect(() => {
    drawn.set(id, (drawn.get(id) ?? 0) + 1);
    return () => {
      drawn.set(id, drawn.get(id)! - 1);
      window.setTimeout(() => { if (!drawn.get(id)) open.delete(id); }, GONE_MS);
    };
  }, [id]);
  const toggle = () => {
    if (!open.delete(id)) open.add(id);
    subs.forEach((f) => f());
  };
  return [on, toggle];
}

/** The button. Shown while the row doesn't fit on one line, and while it is open so it can go back. */
export function ShowAll({ open, onToggle, fits, label }: { open: boolean; onToggle: () => void; fits: boolean; label: string }) {
  if (fits && !open) return null;
  return <IconButton size="sm" className="show-all" icon={open ? "collapse" : "grid"} on={open} label={open ? t("Show in one row") : label} onClick={onToggle} />;
}
