// The field over a list of characters that narrows the list as you type: down the left in the Character list and Three
// panes layouts, at the start of the row in the others (ModsScreen.tsx, the search there is charSearch.ts). Arrow down
// goes to the first match, arrow up from the first match comes back, Enter goes to the first match (or opens it, with
// onEnter), Esc clears. It is a plain text field, not a search box, so "/" and Ctrl+F from the page still go to the
// page's search and it draws no key hint; the list sends them here (ModsScreen.tsx). Owner: LIBRARY area.
import { useEffect, useState, type KeyboardEvent, type Ref, type RefObject } from "react";
import { flushSync } from "react-dom";
import { Icon } from "../../ui/Icon";
import { t } from "../../lib/i18n";

let wasNarrow = false;
/** True while `ref` is too narrow for the field: the narrow-window layout keeps only the pictures (library.css). */
export function useNarrow(ref: RefObject<HTMLElement | null>, on: boolean): boolean {
  const [narrow, setNarrow] = useState(wasNarrow);
  useEffect(() => {
    const el = ref.current;
    if (!on || !el) return;
    const check = () => {
      // the list folded out over the page while it is searched (library.css .is-peek) is wider than its column
      if (el.classList.contains("is-peek")) return;
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
      wasNarrow = el.getBoundingClientRect().width < 7 * rem;
      setNarrow(wasNarrow);
    };
    // the first answer comes with the page's own layout, before it is painted
    const ro = new ResizeObserver(() => flushSync(check));
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref, on]);
  return on && narrow;
}

/** Arrow up (or `key`) on the first item of `list` goes back to the field, or the button that opens it. True when it
 *  handled the key. */
export function upToField(e: KeyboardEvent, list: HTMLElement | null, selector: string, field: HTMLElement | null, key = "ArrowUp"): boolean {
  if (e.key !== key || !list || !field || e.altKey || e.ctrlKey || e.metaKey) return false;
  const first = list.querySelector<HTMLElement>(selector);
  if (!first || (e.target as HTMLElement).closest(selector) !== first) return false;
  e.preventDefault();
  field.focus();
  return true;
}

/** True for the keys that open a list's own search from inside it: / and Ctrl+F. */
export const isFindKey = (e: KeyboardEvent) => !e.altKey && !e.shiftKey
  && ((e.key === "/" && !e.ctrlKey && !e.metaKey) || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f"));

export function SideSearch({ value, onChange, list, selector, pinned, placeholder, tip, onEnter, onEscape, onBlur, className, ref }: {
  value: string; onChange: (v: string) => void;
  /** The list it narrows, and its items, for the arrow keys. */
  list: RefObject<HTMLElement | null>; selector: string;
  /** Items that stay whatever is typed ("All mods"): arrow down skips them while something is typed. */
  pinned?: string;
  placeholder: string;
  /** The hover tip, when the default one doesn't say enough. */
  tip?: string;
  /** Enter: open the first match, instead of going to it. */
  onEnter?: () => void;
  /** After Esc cleared the field (also when it was empty): fold it away. */
  onEscape?: () => void;
  onBlur?: () => void;
  className?: string;
  ref?: Ref<HTMLInputElement>;
}) {
  const toFirst = () => {
    const el = list.current;
    const match = value && pinned ? el?.querySelector<HTMLElement>(`${selector}:not(${pinned})`) : null;
    (match ?? el?.querySelector<HTMLElement>(selector))?.focus();
  };
  return (
    <label className={`search lib-side-search${className ? ` ${className}` : ""}`} title={tip ?? t("Shows only the names that match. Arrow down goes to the first one, Esc clears")}>
      <Icon name="search" />
      <input ref={ref} type="text" role="searchbox" value={value} placeholder={placeholder} aria-label={placeholder} spellCheck={false} autoComplete="off"
        onChange={(e) => onChange(e.target.value)} onBlur={onBlur}
        onKeyDown={(e) => {
          if (e.key === "Enter" && onEnter) { e.preventDefault(); onEnter(); }
          else if (e.key === "ArrowDown" || e.key === "Enter") { e.preventDefault(); toFirst(); }
          else if (e.key === "Escape" && (value || onEscape)) { e.preventDefault(); e.stopPropagation(); onChange(""); onEscape?.(); }
        }} />
      {value && <button type="button" className="search-x" aria-label={t("Clear")} title={t("Clear (Esc)")} onClick={() => onChange("")}><Icon name="x" /></button>}
    </label>
  );
}
