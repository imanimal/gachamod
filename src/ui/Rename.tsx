// Renaming in place, the way Windows Explorer does it. A double-click on a name, or a second click on the name of an
// item that was already selected followed by a pause, turns the name into a field (useRenameClick). A title that is
// only ever one thing, like a profile's page heading, renames on a single click (RenameTitle). In the field Enter or
// clicking away saves and Esc puts the old name back (NameField). F2 on the item and a menu's Rename open the same
// field; those are the caller's. Owner: KIT area.
import { useEffect, useRef, useState, type ElementType, type ReactNode } from "react";
import { t } from "../lib/i18n";
import "./rename.css";

/** How long a slow second click waits for another before it renames: Windows' double-click time. */
const WAIT_MS = 500;

/** Spread on a name: it renames on a double-click, and on a single click that lands while `selected` is already true
 *  and isn't followed by another within half a second (anything else in that time, a key, a press elsewhere, the
 *  window losing focus, calls it off). The item's own click still runs. A double-click doesn't reach the item. */
export function useRenameClick(selected: boolean, rename: () => void) {
  const go = useRef(rename);
  go.current = rename;
  const armed = useRef(false);
  const at = useRef({ x: 0, y: 0 });
  const stop = useRef<(() => void) | null>(null);
  useEffect(() => () => stop.current?.(), []);

  const later = () => {
    stop.current?.();
    const off = () => stop.current?.();
    const timer = window.setTimeout(() => { stop.current?.(); go.current(); }, WAIT_MS);
    // capture, so a press elsewhere is seen before anything it opens
    window.addEventListener("keydown", off, true);
    window.addEventListener("pointerdown", off, true);
    window.addEventListener("wheel", off, { capture: true, passive: true });
    window.addEventListener("blur", off);
    stop.current = () => {
      clearTimeout(timer);
      window.removeEventListener("keydown", off, true);
      window.removeEventListener("pointerdown", off, true);
      window.removeEventListener("wheel", off, true);
      window.removeEventListener("blur", off);
      stop.current = null;
    };
  };

  return {
    onPointerDown: (e: React.PointerEvent) => {
      armed.current = selected && e.button === 0 && e.pointerType === "mouse" && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey;
      at.current = { x: e.clientX, y: e.clientY };
    },
    onClick: (e: React.MouseEvent) => {
      const moved = Math.abs(e.clientX - at.current.x) + Math.abs(e.clientY - at.current.y) > 4;
      if (armed.current && e.detail === 1 && !moved) later();
      armed.current = false;
    },
    onDoubleClick: (e: React.MouseEvent) => {
      if (e.shiftKey || e.ctrlKey || e.metaKey || e.altKey) return;
      stop.current?.();
      e.preventDefault();
      e.stopPropagation();
      // the double-click's words are selected by the browser; the field selects its own
      window.getSelection()?.removeAllRanges();
      go.current();
    },
  };
}

/** The field a name turns into. `onDone` gets the new name, or null when it was left as it was or Esc was pressed.
 *  Keys, clicks and presses in it stay in it, so the item around it doesn't act on them. */
export function NameField({ value, onDone, label, className, maxLength = 120 }: {
  value: string; onDone: (name: string | null) => void; label?: string; className?: string; maxLength?: number;
}) {
  const [v, setV] = useState(value);
  const ended = useRef(false);
  const end = (save: boolean) => {
    // Enter or Esc ends it; the blur that follows must not end it again
    if (ended.current) return;
    ended.current = true;
    const n = v.trim();
    onDone(save && n && n !== value ? n : null);
  };
  const keep = (e: React.SyntheticEvent) => e.stopPropagation();
  return (
    <input className={`name-field${className ? ` ${className}` : ""}`} value={v} autoFocus aria-label={label ?? t("Name")} maxLength={maxLength}
      spellCheck={false} autoComplete="off" title={t("Enter saves, Esc puts the old name back")}
      onChange={(e) => setV(e.target.value)} onFocus={(e) => e.currentTarget.select()} onBlur={() => end(true)}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") { e.preventDefault(); end(true); }
        else if (e.key === "Escape") { e.preventDefault(); end(false); }
      }}
      onClick={keep} onDoubleClick={keep} onPointerDown={keep} onMouseDown={keep} onContextMenu={keep} draggable={false} onDragStart={(e) => e.preventDefault()} />
  );
}

/** Whether the player has just dragged over the text in `el` to select it, so the click that ends the drag isn't one. */
export function picksText(el: Element): boolean {
  const s = window.getSelection();
  return !!s && !s.isCollapsed && s.containsNode(el, true);
}

/** A heading that renames on a click (or Enter, F2 or a controller's A when it has focus): a profile's name on its
 *  page. `as` is the heading's element. `editing` and `onEditing` let the caller open the field too (a menu's
 *  Rename). */
export function RenameTitle({ value, onRename, as: Tag = "h1", className, label, maxLength, children, editing: asked, onEditing }: {
  value: string; onRename: (name: string) => void; as?: ElementType; className?: string; label?: string; maxLength?: number;
  /** What shows in place of the plain name (styled text). */
  children?: ReactNode;
  editing?: boolean; onEditing?: (on: boolean) => void;
}) {
  const [own, setOwn] = useState(false);
  const editing = asked ?? own;
  const setEditing = (on: boolean) => { setOwn(on); onEditing?.(on); };
  const box = useRef<HTMLElement>(null);
  if (editing) {
    return (
      <Tag className={`rename-title is-editing${className ? ` ${className}` : ""}`}>
        <NameField value={value} label={label} maxLength={maxLength} onDone={(n) => {
          setEditing(false);
          if (n) onRename(n);
          window.setTimeout(() => box.current?.focus(), 0);
        }} />
      </Tag>
    );
  }
  return (
    <Tag ref={box} className={`rename-title${className ? ` ${className}` : ""}`} tabIndex={0} role="button"
      title={t("Click to rename (F2)")} aria-label={t("{name}. Click to rename", { name: value })}
      data-no-drag onClick={(e: React.MouseEvent) => { if (!picksText(e.currentTarget)) setEditing(true); }}
      onKeyDown={(e: React.KeyboardEvent) => {
        if (e.key === "Enter" || e.key === " " || e.key === "F2") { e.preventDefault(); setEditing(true); }
      }}>
      {children ?? value}
    </Tag>
  );
}
