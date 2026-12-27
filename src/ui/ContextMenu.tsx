// Right-click menus, everywhere. A component passes its items with `onContextMenu={menuHandler(() => items)}`; a thing
// that appears on many screens (a mod, a character, a creator, a profile, a game) gets its items from one builder
// registered by the area that owns it (`registerMenu`), so the same thing has the same menu wherever it shows.
// Anything without its own menu still gets a useful one from the shell (App.tsx: copy and paste in fields, back,
// search, undo). Shift+F10, the Menu key and the controller's right stick press open the focused thing's menu.
//
// Every menu and submenu shows its first MENU_ROWS items and a Show more row that opens the rest in place, so a
// builder puts the items players use most first and wraps the rarely used ones in `rare(...)`, which keeps them behind
// Show more however short the menu is. A key shown on a hidden item still works. A menu taller than the window
// scrolls inside itself; only a scroll outside it closes it. Owner: skeleton.
import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type KeyboardEvent as ReactKeyboardEvent, type MouseEvent as ReactMouseEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { GameId, ModEntry } from "../lib/api";
import type { GbCard } from "../lib/gamebanana";
import { Icon, type IconName } from "./Icon";
import { LazyImg } from "./LazyImg";
import { t } from "../lib/i18n";
import { actsFor, opened, pressNow } from "../lib/clickWait";
import { popOut } from "./popOut";

export interface MenuItem {
  label: string;
  icon?: IconName;
  /** A key that does the same, shown on the right ("Ctrl+Z", "Del"). */
  keys?: string;
  /** A hover tip. */
  title?: string;
  danger?: boolean;
  disabled?: boolean;
  /** A check mark: true on, false off (room kept), undefined none. */
  checked?: boolean;
  onClick?: () => void;
  /** A submenu. */
  items?: MenuEntry[];
  /** Picture at the start instead of an icon (a portrait, an avatar). */
  img?: string | null;
  /** Rarely used: behind Show more even when the menu is short. Set it with `rare(...)`. */
  more?: boolean;
}
/** "-" draws a line; `{ header }` a small title; falsy entries are skipped (so `cond && item` works). */
export type MenuEntry = MenuItem | "-" | { header: string } | null | false | undefined;

/** Items a menu shows before its Show more row. */
export const MENU_ROWS = 7;

/** These entries behind Show more, however short the menu (lines and headers pass through as they are). */
export function rare(...entries: MenuEntry[]): MenuEntry[] {
  return entries.map((e) => (e && e !== "-" && !("header" in e) ? { ...e, more: true } : e));
}

type Row = MenuItem | "-" | { header: string };
const isItem = (r: Row): r is MenuItem => r !== "-" && !("header" in r);
/** No line first, last or twice in a row, and no header without an item right under it. */
function tidy(rows: Row[]): Row[] {
  const out = rows.filter((r, n) => r === "-" || isItem(r) || (n + 1 < rows.length && isItem(rows[n + 1]!)));
  return out.filter((r, n, a) => r !== "-" || (n > 0 && n < a.length - 1 && a[n - 1] !== "-"));
}

/** A menu's rows split for Show more: the first `max` items not marked rare, in their order, and the rest. A red one (Delete)
 *  is always among the first. A header goes with the item under it, a line with both sides. `rest` is empty when everything
 *  fits. */
export function splitMore(rows: Row[], max = MENU_ROWS): { shown: Row[]; rest: Row[] } {
  const items = rows.filter(isItem);
  if (items.length <= max && !items.some((i) => i.more)) return { shown: rows, rest: [] };
  const usual = items.filter((i) => !i.more), red = usual.filter((i) => i.danger);
  const front = new Set([...usual.filter((i) => !i.danger).slice(0, max - red.length), ...red]);
  if (front.size === items.length) return { shown: rows, rest: [] };
  const shown: Row[] = [], rest: Row[] = [];
  let header: Row | null = null;
  for (const r of rows) {
    if (r === "-") { shown.push(r); rest.push(r); }
    else if (!isItem(r)) header = r;
    else {
      const side = front.has(r) ? shown : rest;
      if (header) side.push(header);
      header = null;
      side.push(r);
    }
  }
  return { shown: tidy(shown), rest: tidy(rest) };
}

// ── shared builders for things that show on many screens ──

export interface MenuSubjects {
  /** An installed mod. `selection`: every selected mod when this one is part of a selection. */
  mod: { game: GameId; mod: ModEntry; selection?: ModEntry[] };
  /** A mod on GameBanana. */
  gbmod: { game: GameId; card: GbCard };
  /** A character of a game. */
  character: { game: GameId; name: string };
  /** A GameBanana member. `modId` helps find their id when only the name is known. */
  creator: { id?: number | null; name: string; avatar?: string | null; modId?: number | null };
  /** A profile. */
  profile: { game: GameId; id: number };
  /** A game. */
  game: { id: GameId };
}
type Builder<K extends keyof MenuSubjects> = (d: MenuSubjects[K]) => MenuEntry[];
const builders: { [K in keyof MenuSubjects]?: Builder<K> } = {};

/** Register the menu builder for a kind of thing (each area for its own). */
export function registerMenu<K extends keyof MenuSubjects>(kind: K, build: Builder<K>) { (builders as Record<string, unknown>)[kind] = build; }
/** The registered items for a thing (empty when nothing is registered). */
export function menuFor<K extends keyof MenuSubjects>(kind: K, d: MenuSubjects[K]): MenuEntry[] {
  const b = builders[kind] as Builder<K> | undefined;
  return b ? b(d) : [];
}

// ── opening ──

/** `on`: the control that was pressed for it (a card, its More button), which carries the loading ring for what its
 *  items do (lib/clickWait.ts). */
interface Open { x: number; y: number; items: MenuEntry[]; key: number; from: Element | null; on: Element | null; onClose?: () => void }
let open: Open | null = null;
let seq = 0;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());

const visible = (items: MenuEntry[]) => items.some((i) => i && i !== "-" && !("header" in i));

// A left press on the button that opened the menu closes it. The click that ends that press would open it again,
// so that button opens nothing until the press is over: a second click on a menu button closes its menu.
let shut: Element | null = null;
const unshut = () => { shut = null; };
function holdShut(el: Element) {
  shut = el;
  // the click comes right after mouseup, in the same task
  window.addEventListener("mouseup", () => window.setTimeout(unshut), { capture: true, once: true });
  window.addEventListener("keydown", unshut, { capture: true, once: true });
}

/** Show a menu at a point, or by an element (keyboard). Nothing shows when every entry is empty. `onClose` runs
 *  when it closes, picked or not (before the picked item's own onClick). */
export function openMenu(at: { x: number; y: number } | Element, items: MenuEntry[], onClose?: () => void) {
  if (!visible(items)) return;
  const from = at instanceof Element ? at : document.activeElement;
  if (from && from === shut) { shut = null; return; }
  open?.onClose?.();
  let x: number, y: number;
  if (at instanceof Element) { const r = at.getBoundingClientRect(); x = r.left + Math.min(24, r.width / 2); y = r.top + Math.min(r.height, 28); }
  else { x = at.x; y = at.y; }
  open = { x, y, items, key: ++seq, from, on: at instanceof Element ? at : pressNow()?.el ?? null, onClose };
  emit();
}
export function closeMenu() {
  if (!open) return;
  const { from: f, onClose } = open;
  open = null;
  emit();
  if (f instanceof HTMLElement && f.isConnected) f.focus({ preventScroll: true });
  onClose?.();
}
export const menuIsOpen = () => !!open;

/** onContextMenu handler that opens these items. Stops the event so the shell's default menu stays away. */
export function menuHandler(build: () => MenuEntry[]) {
  return (e: ReactMouseEvent) => {
    const items = build();
    if (!visible(items)) return;
    e.preventDefault();
    e.stopPropagation();
    openMenu(e.nativeEvent instanceof MouseEvent && (e.clientX || e.clientY) ? { x: e.clientX, y: e.clientY } : (e.currentTarget as Element), items);
  };
}

/** Open the focused element's menu (Shift+F10, the Menu key, the controller). */
export function menuForFocus() {
  const el = document.activeElement as HTMLElement | null;
  const target = el && el !== document.body ? el : document.querySelector(".app .view") as HTMLElement | null;
  if (!target) return;
  const r = target.getBoundingClientRect();
  target.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + Math.min(24, r.width / 2), clientY: r.top + Math.min(r.height, 28), button: 2 }));
}

// ── the menu ──

export function ContextMenuHost() {
  const cur = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => open);
  if (!cur) return null;
  return createPortal(<Panel key={cur.key} items={cur.items} x={cur.x} y={cur.y} depth={0} onClose={closeMenu} />, document.querySelector(".app") ?? document.body);
}

function Panel({ items, x, y, depth, onClose, onBack, flipLeft, byKey }: { items: MenuEntry[]; x: number; y: number; depth: number; onClose: () => void; onBack?: () => void; flipLeft?: number; /** opened with the keyboard or controller: focus its first item */ byKey?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const [sub, setSub] = useState<{ index: number; x: number; y: number; left: number; byKey: boolean } | null>(null);
  const hoverTimer = useRef(0);
  // Show more pressed: the rest of the items open under the first ones. `reveal` says where focus goes then: the
  // first new item (keys, controller) or the menu itself (the pointer), since the Show more row is gone
  const [more, setMore] = useState(false);
  const reveal = useRef<"item" | "menu" | null>(null);
  const placed = useRef<{ left: number; top: number } | null>(null);
  useLayoutEffect(opened, []);
  useLayoutEffect(() => { const el = ref.current; return () => popOut(el); }, []);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const w = el.offsetWidth, h = el.offsetHeight, vw = window.innerWidth, vh = window.innerHeight, pad = 6;
    let left = x, top = y;
    // grown by Show more: it stays where it is, moved up and left only as far as the window needs
    if (more && placed.current) {
      left = Math.max(pad, Math.min(placed.current.left, vw - w - pad));
      top = Math.max(pad, Math.min(placed.current.top, vh - h - pad));
    }
    else {
      if (left + w > vw - pad) left = flipLeft !== undefined ? Math.max(pad, flipLeft - w) : Math.max(pad, vw - w - pad);
      if (top + h > vh - pad) top = depth ? Math.max(pad, vh - h - pad) : Math.max(pad, y - h);
    }
    placed.current = { left, top };
    setPos({ left, top });
    const to = reveal.current;
    reveal.current = null;
    if (to === "item") ref.current?.querySelector<HTMLElement>(":scope > .menu > [data-rest]:not(:disabled)")?.focus();
    else if (to === "menu") ref.current?.focus({ preventScroll: true });
  }, [x, y, depth, flipLeft, more]);

  useEffect(() => {
    if (depth) return;
    const down = (e: MouseEvent) => {
      const t = e.target as Element | null;
      if (t?.closest?.(".ctx")) return;
      const from = open?.from;
      if (e.button === 0 && from && from !== document.body && from.contains(t)) holdShut(from);
      onClose();
    };
    const away = () => onClose();
    // the page scrolling away from under the menu closes it; the menu or a submenu scrolling through its own items
    // (the wheel, its scroll bar, the arrow keys in a long one) does not
    const scrolled = (e: Event) => { if (!(e.target instanceof Element && e.target.closest(".ctx"))) onClose(); };
    document.addEventListener("mousedown", down, true);
    window.addEventListener("blur", away);
    window.addEventListener("resize", away);
    document.addEventListener("scroll", scrolled, true);
    return () => { document.removeEventListener("mousedown", down, true); window.removeEventListener("blur", away); window.removeEventListener("resize", away); document.removeEventListener("scroll", scrolled, true); };
  }, [depth, onClose]);

  // The menu itself takes focus with nothing picked, so a key shown on an item does it (Enter opens Details, not
  // the first item) and the arrows start the picking. A submenu opened with Right, Enter or A, and a controller, whose
  // A presses what's focused, land on the first item. A submenu the pointer opened leaves the focus where it was, so
  // nothing in it looks picked before the pointer gets there.
  useEffect(() => {
    if (!pos) return;
    const first = ref.current?.querySelector<HTMLElement>(".menu-i:not(:disabled)");
    if ((depth && byKey) || document.documentElement.classList.contains("pad")) first?.focus({ preventScroll: true });
    else if (!depth) ref.current?.focus({ preventScroll: true });
  }, [pos === null]); // eslint-disable-line react-hooks/exhaustive-deps

  const list = items.filter((i): i is MenuItem | "-" | { header: string } => !!i)
    .filter((i, n, a) => i !== "-" || (n > 0 && n < a.length - 1 && a[n - 1] !== "-"));
  const { shown, rest } = splitMore(list);
  const later = new Set(rest);
  const rows = !rest.length ? shown : more ? tidy([...shown, "-", ...rest]) : shown;
  const hiddenCount = rest.filter(isItem).length;

  const pick = (it: MenuItem) => {
    actsFor(open?.on, true);
    closeMenu();
    it.onClick?.();
  };
  const openSub = (index: number, el: HTMLElement, byKey = false) => {
    const r = el.getBoundingClientRect();
    setSub({ index, x: r.right - 4, y: r.top - 6, left: r.left + 4, byKey });
  };

  const onKey = (e: ReactKeyboardEvent) => {
    const btns = [...(ref.current?.querySelectorAll<HTMLElement>(":scope > .menu > .menu-i:not(:disabled)") ?? [])];
    // keys from an open submenu bubble up through this one: they are the submenu's
    if (e.target !== ref.current && !btns.includes(e.target as HTMLElement)) return;
    const i = btns.indexOf(document.activeElement as HTMLElement);
    const move = (to: number) => { e.preventDefault(); e.stopPropagation(); btns[(to + btns.length) % btns.length]?.focus(); };
    // a key shown on an item does that item. Enter and Space press the picked item once there is one
    const picked = i >= 0 && (e.key === "Enter" || e.key === " ");
    const hit = picked ? undefined : list.find((it): it is MenuItem => !!it && it !== "-" && !("header" in it) && !!it.keys && !it.disabled && !it.items && sameKeys(it.keys, e));
    if (hit) { e.preventDefault(); e.stopPropagation(); pick(hit); return; }
    if (e.key === "ArrowDown") move(i + 1);
    else if (e.key === "ArrowUp") move(i < 0 ? btns.length - 1 : i - 1);
    else if (e.key === "Home") move(0);
    else if (e.key === "End") move(btns.length - 1);
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); (onBack ?? onClose)(); }
    else if (e.key === "ArrowLeft" && onBack) { e.preventDefault(); e.stopPropagation(); onBack(); }
    else if (e.key === "ArrowRight") {
      const el = document.activeElement as HTMLElement | null;
      const idx = Number(el?.dataset.idx ?? -1);
      const it = rows[idx];
      if (el && it && it !== "-" && !("header" in it) && it.items) { e.preventDefault(); e.stopPropagation(); openSub(idx, el, true); }
    } else if (e.key.length === 1 && /\S/.test(e.key) && !e.ctrlKey && !e.altKey) {
      // type a letter to jump to the next item starting with it
      const k = e.key.toLowerCase();
      const start = Math.max(0, i + 1);
      const order = [...btns.slice(start), ...btns.slice(0, start)];
      const hit = order.find((b) => (b.textContent ?? "").trim().toLowerCase().startsWith(k));
      if (hit) { e.preventDefault(); hit.focus(); }
    }
  };

  return (
    <div ref={ref} className="popover ctx" role="menu" tabIndex={-1} onKeyDown={onKey} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); }}
      style={{ left: pos?.left ?? -9999, top: pos?.top ?? 0, visibility: pos ? "visible" : "hidden", zIndex: 95 + depth }}>
      <div className="menu" onScroll={() => { if (sub) setSub(null); }}>
        {rows.map((it, n) => {
          if (it === "-") return <hr key={`-${n}`} />;
          if ("header" in it) return <div key={`h${n}`} className="menu-h">{it.header}</div>;
          const hasSub = !!it.items && visible(it.items);
          const check = it.checked !== undefined ? <span className="menu-c" aria-hidden="true">{it.checked && <Icon name="check" />}</span> : null;
          // the check takes the icon's place; an item with its own icon or picture shows it after the label instead,
          // so every icon stays in one column
          const lead = it.img ? <LazyImg className="menu-img" src={it.img} alt="" /> : it.icon ? <Icon name={it.icon} /> : check ?? <span className="menu-ni" aria-hidden="true" />;
          const trail = (it.img || it.icon) ? check : null;
          return (
            <button key={`${it.label}-${n}`} type="button" role={it.checked !== undefined ? "menuitemcheckbox" : "menuitem"} data-idx={n} data-rest={later.has(it) ? "" : undefined} className={`menu-i${it.danger ? " danger" : ""}${it.checked !== undefined ? " has-check" : ""}${sub?.index === n ? " on" : ""}`}
              disabled={it.disabled || (!!it.items && !hasSub)} title={it.title} aria-haspopup={hasSub ? "menu" : undefined} aria-checked={it.checked}
              onMouseEnter={(e) => {
                window.clearTimeout(hoverTimer.current);
                const el = e.currentTarget;
                hoverTimer.current = window.setTimeout(() => {
                  if (hasSub && sub?.index === n) return;
                  // the submenu about to close or change may hold the focus: hand it back so this menu's keys and Escape still work
                  if (ref.current?.querySelector(":scope > .ctx")?.contains(document.activeElement)) ref.current?.focus({ preventScroll: true });
                  if (hasSub) openSub(n, el); else setSub(null);
                }, hasSub ? 90 : 160);
              }}
              onMouseLeave={() => window.clearTimeout(hoverTimer.current)}
              onClick={(e) => {
                // Enter, Space or A on it is a click with no mouse press (detail 0)
                if (hasSub) { openSub(n, e.currentTarget, e.detail === 0); return; }
                pick(it);
              }}>
              {lead}
              <span className="menu-t">{it.label}</span>
              {trail}
              {it.keys && <kbd className="menu-k">{it.keys}</kbd>}
              {hasSub && <Icon name="chevron" className="menu-sub" />}
            </button>
          );
        })}
        {!more && hiddenCount > 0 && (
          <button type="button" role="menuitem" className="menu-i menu-more" aria-expanded={false} title={t("The other things you can do here")}
            onMouseEnter={() => { window.clearTimeout(hoverTimer.current); hoverTimer.current = window.setTimeout(() => setSub(null), 160); }}
            onMouseLeave={() => window.clearTimeout(hoverTimer.current)}
            onClick={(e) => {
              // Enter, Space or A is a click with no mouse press (detail 0): focus goes on to the first new item
              reveal.current = e.detail === 0 || document.documentElement.classList.contains("pad") ? "item" : "menu";
              setSub(null);
              setMore(true);
            }}>
            <Icon name="more" />
            <span className="menu-t">{t("Show more")}</span>
            <span className="menu-k">{hiddenCount}</span>
          </button>
        )}
      </div>
      {sub && (() => {
        const it = rows[sub.index];
        if (!it || it === "-" || "header" in it || !it.items) return null;
        return <Panel key={`${sub.index}${sub.byKey ? "k" : ""}`} items={it.items} x={sub.x} y={sub.y} depth={depth + 1} flipLeft={sub.left} byKey={sub.byKey} onClose={onClose}
          onBack={() => { const i = sub.index; setSub(null); window.setTimeout(() => ref.current?.querySelector<HTMLElement>(`[data-idx="${i}"]`)?.focus(), 0); }} />;
      })()}
    </div>
  );
}

/** A key name as items write it ("Del", "Shift+Space", "Ctrl+K", "F2", "?") and as a key press gives it, the same
 *  way: lower case, modifiers in one order. */
const KEY_NAMES: Record<string, string> = { " ": "space", delete: "del", escape: "esc", arrowup: "up", arrowdown: "down", arrowleft: "left", arrowright: "right" };
function sameKeys(keys: string, e: ReactKeyboardEvent): boolean {
  const parts = keys.toLowerCase().split("+").map((p) => p.trim());
  const key = parts.pop() ?? "";
  const want = [parts.includes("ctrl"), parts.includes("alt"), parts.includes("shift"), KEY_NAMES[key] ?? key].join("+");
  const k = e.key.toLowerCase();
  // "?" already needs Shift: a symbol's Shift is part of the symbol
  const symbol = e.key.length === 1 && !/[\p{L}\p{N} ]/u.test(e.key);
  return want === [e.ctrlKey || e.metaKey, e.altKey, e.shiftKey && !symbol, KEY_NAMES[k] ?? k].join("+");
}

/** A small wrapper that gives its child area a menu (for places that aren't a single element). */
export function WithMenu({ items, children, className }: { items: () => MenuEntry[]; children: ReactNode; className?: string }) {
  return <div className={className} onContextMenu={menuHandler(items)}>{children}</div>;
}
