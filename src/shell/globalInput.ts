// App-wide input: the right-click menu for anything without its own (copy and paste in fields, copy and search
// for selected text, else Back, Forward, Search, Undo, Redo, and Settings, or its search when Settings is open), the mouse's side buttons for Back and
// Forward (WebView2 would otherwise run its own history and leave the app), and keys pressed in a text field staying
// with that field until they're let go. Owner: SHELL area.
import { canRedo, canUndo, redo, undo } from "../lib/history";
import { back, currentRoute, forward, go, recentPages } from "../lib/store";
import { openMenu, type MenuEntry } from "../ui/ContextMenu";
import { toast } from "../ui/toast";
import { openPalette, toggleHelp } from "./state";
import { focusSearch } from "../lib/keys";
import { t } from "../lib/i18n";


type Field = HTMLInputElement | HTMLTextAreaElement | HTMLElement;
const TEXT_INPUT = /^(text|search|url|email|password|tel|number)$/;

function fieldOf(target: EventTarget | null): Field | null {
  const el = target as HTMLElement | null;
  if (!el) return null;
  if (el instanceof HTMLTextAreaElement) return el;
  if (el instanceof HTMLInputElement && TEXT_INPUT.test(el.type)) return el;
  const ce = el.closest?.("[contenteditable=''], [contenteditable='true']") as HTMLElement | null;
  return ce;
}

function fieldItems(f: Field): MenuEntry[] {
  const input = f instanceof HTMLInputElement || f instanceof HTMLTextAreaElement ? f : null;
  const readOnly = input ? input.readOnly || input.disabled : false;
  const hasSel = input ? (input.selectionStart ?? 0) !== (input.selectionEnd ?? 0) : !!window.getSelection()?.toString();
  const secret = input instanceof HTMLInputElement && input.type === "password";
  const keep = () => f.focus({ preventScroll: true });
  return [
    { label: t("Cut"), icon: "cut", keys: "Ctrl+X", disabled: !hasSel || readOnly || secret, title: hasSel ? undefined : t("Select some text first"), onClick: () => { keep(); document.execCommand("cut"); } },
    { label: t("Copy"), icon: "copy", keys: "Ctrl+C", disabled: !hasSel || secret, title: hasSel ? undefined : t("Select some text first"), onClick: () => { keep(); document.execCommand("copy"); } },
    { label: t("Paste"), icon: "paste", keys: "Ctrl+V", disabled: readOnly, onClick: () => {
      keep();
      navigator.clipboard?.readText().then((txt) => { if (!txt) { toast(t("There's no text to paste. Copy it first"), "info"); return; } keep(); document.execCommand("insertText", false, txt); })
        .catch(() => toast(t("Paste with Ctrl+V here")));
    } },
    { label: t("Select all"), icon: "select", keys: "Ctrl+A", onClick: () => { keep(); if (input) input.select(); else document.execCommand("selectAll"); } },
  ];
}

/** The menu of a text field, or null for anything else (the menu over the game has a page menu of its own). */
export const fieldMenu = (target: EventTarget | null): MenuEntry[] | null => { const f = fieldOf(target); return f && fieldItems(f); };

/** Back or forward a page, asked for by a key, the controller or the mouse's side buttons: they have no button to grey
 *  out, so having nowhere to go is said. */
export function goBack() { if (!back()) toast(t("Nothing to go back to"), "info"); }
export function goForward() { if (!forward()) toast(t("Nothing to go forward to"), "info"); }

/** The page menu. What's already open offers its counterpart: the settings search in Settings, the shortcuts in the search. */
function pageItems(inSearch: boolean): MenuEntry[] {
  const before = recentPages(-1, 1).length > 0, after = recentPages(1, 1).length > 0;
  return [
    { label: t("Back"), icon: "left", keys: "Alt+Left", disabled: !before, title: before ? undefined : t("Nothing to go back to"), onClick: () => back() },
    { label: t("Forward"), icon: "right", keys: "Alt+Right", disabled: !after, title: after ? undefined : t("Nothing to go forward to"), onClick: () => forward() },
    "-",
    inSearch
      ? { label: t("Keyboard shortcuts"), icon: "keyboard", keys: "F1", onClick: toggleHelp }
      : { label: t("Search"), icon: "search", keys: "Ctrl+K", onClick: () => openPalette() },
    { label: t("Undo"), icon: "undo", keys: "Ctrl+Z", disabled: !canUndo(), title: canUndo() ? undefined : t("Nothing to undo"), onClick: () => void undo() },
    { label: t("Redo"), icon: "redo", keys: "Ctrl+Y", disabled: !canRedo(), title: canRedo() ? undefined : t("Nothing to redo"), onClick: () => void redo() },
    "-",
    currentRoute().view === "settings"
      ? { label: t("Search settings"), icon: "search", keys: "Ctrl+F", onClick: () => { focusSearch(); } }
      : { label: t("Settings"), icon: "settings", keys: "Ctrl+6", onClick: () => go("settings") },
  ];
}

/** Keys whose press in a text field must not reach whatever has the focus once the field is done: Enter saves a
 *  rename and focus goes back to the card or button it came from, Escape closes the window the field was in. */
const FIELD_KEYS = new Set(["Enter", " ", "Escape", "Delete", "Backspace"]);

/** A key pressed in a text field belongs to that field until it's let go. Saving a name with Enter puts the focus
 *  back on the mod's card or its "..." button, and the held key's repeats, its keypress and its release would press
 *  that (opening the details or the menu) or the card's own keys would act on it. Only the field where it started
 *  gets them; anywhere else they're dropped. Arrow keys and Tab aren't held back: they move on from a search box
 *  into its list on purpose. */
function installFieldKeys(): () => void {
  const held = new Map<string, Element>();
  const id = (e: KeyboardEvent) => e.code || e.key;
  const drop = (e: KeyboardEvent) => { e.preventDefault(); e.stopImmediatePropagation(); };
  const stray = (e: KeyboardEvent) => {
    const from = held.get(id(e));
    return !!from && from !== fieldOf(e.target);
  };
  const down = (e: KeyboardEvent) => {
    if (!FIELD_KEYS.has(e.key)) return;
    if (e.repeat) { if (stray(e)) drop(e); return; }
    const f = fieldOf(e.target);
    if (f) held.set(id(e), f); else held.delete(id(e));
  };
  // a keydown handler that moved the focus (a rename that closed) sends the keypress to the new place: Enter's
  // keypress is what presses a button
  const press = (e: KeyboardEvent) => { if (stray(e)) drop(e); };
  const up = (e: KeyboardEvent) => {
    if (stray(e)) drop(e);
    held.delete(id(e));
  };
  const reset = () => held.clear();
  window.addEventListener("keydown", down, true);
  window.addEventListener("keypress", press, true);
  window.addEventListener("keyup", up, true);
  window.addEventListener("blur", reset);
  return () => {
    window.removeEventListener("keydown", down, true);
    window.removeEventListener("keypress", press, true);
    window.removeEventListener("keyup", up, true);
    window.removeEventListener("blur", reset);
  };
}

export function installGlobalInput(): () => void {
  const offFieldKeys = installFieldKeys();
  // React's handlers (menuHandler) stop the event before it gets here
  const ctx = (e: MouseEvent) => {
    if (e.defaultPrevented) return;
    e.preventDefault();
    const where = e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : (e.target as Element);
    const f = fieldOf(e.target);
    if (f) { openMenu(where, fieldItems(f)); return; }
    const inSearch = !!(e.target as Element | null)?.closest?.(".palette");
    const sel = window.getSelection()?.toString().trim() ?? "";
    if (sel) {
      const short = sel.length > 28 ? `${sel.slice(0, 26)}...` : sel;
      openMenu(where, [
        { label: t("Copy"), icon: "copy", keys: "Ctrl+C", onClick: () => { navigator.clipboard?.writeText(sel).catch(() => document.execCommand("copy")); } },
        { label: t("Search for \"{text}\"", { text: short }), icon: "search", onClick: () => openPalette(sel.slice(0, 80)) },
        "-",
        ...pageItems(inSearch),
      ]);
      return;
    }
    openMenu(where, pageItems(inSearch));
  };

  // mouse buttons 4 and 5 (button 3 and 4 in the event): stop WebView2's own navigation, then go back or forward
  const down = (e: MouseEvent) => { if (e.button === 3 || e.button === 4) e.preventDefault(); };
  const up = (e: MouseEvent) => {
    if (e.button !== 3 && e.button !== 4) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.button === 3) goBack(); else goForward();
  };
  const aux = (e: MouseEvent) => { if (e.button === 3 || e.button === 4) e.preventDefault(); };
  // Nothing in the app is dragged, so pressing a picture or link and moving stays a plain press. A browser drag stops
  // mouse events until it ends: the row it started on keeps its hover look while the pointer is elsewhere, and if it
  // ends outside the window, until the pointer comes back. Selected text and fields still drag.
  const noDrag = (e: DragEvent) => {
    const el = e.target instanceof Element ? e.target : null;
    if (!el) return;
    if (el.closest("input, textarea, [contenteditable='true'], [contenteditable='']")) return;
    if (el.tagName !== "IMG" && el.closest(".selectable") && window.getSelection()?.toString()) return;
    e.preventDefault();
  };

  window.addEventListener("dragstart", noDrag, true);
  window.addEventListener("contextmenu", ctx);
  window.addEventListener("mousedown", down, true);
  window.addEventListener("mouseup", up, true);
  window.addEventListener("auxclick", aux, true);
  return () => {
    offFieldKeys();
    window.removeEventListener("contextmenu", ctx);
    window.removeEventListener("mousedown", down, true);
    window.removeEventListener("mouseup", up, true);
    window.removeEventListener("auxclick", aux, true);
    window.removeEventListener("dragstart", noDrag, true);
  };
}
