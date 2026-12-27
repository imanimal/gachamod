// Keyboard shortcuts for what is used over and over, none of them taken by Windows or the webview. Typing in a
// field is never interrupted (only Escape and Ctrl combinations work there). Ctrl+Z/Y (lib/history.ts) and
// Ctrl+= - 0 (lib/zoom.ts) live with what they change. Owner: SHELL area.
import { KEY_VIEWS, viewLabel } from "../shell/names";
import { currentGame } from "./store";
import { stops, t } from "./i18n";
import { reloadShortcutPref } from "./prefs";
import { isReloadKey, reloadInGame } from "./reload";
import { stillBusy, waitsOn } from "./clickWait";
import { searchField } from "./layers";
import { padNow, type PadButton, type PadKeys } from "./pad";
import { nope } from "../ui/motion";
import { padDom } from "../ui/padGlyphs";
import { CAN_TEST, testingOn } from "./testing";

// The Ctrl+1 ... 6 line lists the pages in sidebar order. It's read each time the list draws.
const viewKeys = ["Ctrl+1 … Ctrl+6", ""] as [string, string];
Object.defineProperty(viewKeys, 1, {
  enumerable: true,
  get: () => KEY_VIEWS.map((v) => viewLabel(v, currentGame()?.id)).join(", "),
});

// The reload line shows the key picked in Settings, Hotkeys. It's read each time the list draws.
const reloadKeys = ["", t("Reload mods in the running game")] as [string, string];
Object.defineProperty(reloadKeys, 0, { enumerable: true, get: () => reloadShortcutPref.get() || t("No key") });

const SHORTCUTS: Array<[string, string]> = [
  [t("Ctrl+K, or start typing"), t("Search everything: pages, mods, characters, settings, actions")],
  ["/", t("Find: the search field of the screen or the open window")],
  ["Ctrl+F", t("Find, too")],
  viewKeys,
  ["Alt+Left, Alt+Right", t("Back, forward (mouse buttons 4 and 5 too)")],
  ["Ctrl+Tab, Ctrl+Shift+Tab", t("Next or previous game")],
  ["Ctrl+Enter", t("Play the current game")],
  reloadKeys,
  ["Ctrl+B", t("Fold the sidebar to icons, or unfold it")],
  ["F6, Shift+F6", t("Move between the page, messages, title bar, and sidebar")],
  [t("Shift+F10, Menu key"), t("The focused thing's right-click menu")],
  ["Escape", t("Close the top window, drawer, or menu")],
  ["Ctrl+Z", t("Undo")],
  ["Ctrl+Y, Ctrl+Shift+Z", t("Redo")],
  ["Ctrl+=, Ctrl+-, Ctrl+0", t("Zoom in, zoom out, reset the zoom")],
  ["F1, ?", t("The list of shortcuts")],
];
/** The same with the testing tools' own key, while those show (testing.ts). */
export const shortcutsNow = (): Array<[string, string]> => (CAN_TEST && testingOn() ? [...SHORTCUTS, ["Shift+` (~)", t("Developer console, when it's turned on in Settings, Feedback and privacy")]] : SHORTCUTS);

/** Keys on a mod card or row, for the shortcuts list. */
export const MOD_SHORTCUTS: Array<[string, string]> = [
  ["Enter", t("Open the details")],
  ["Space", t("Turn it on or off (the selected mods, when it's one of them)")],
  ["Shift+Space", t("Turn it on and keep the character's other mods on too")],
  [t("Ctrl+Space, Ctrl+click"), t("Select it, or take it out of the selection")],
  [t("Shift+arrow keys, Shift+click"), t("Select a range")],
  ["Ctrl+A", t("Select every mod shown")],
  ["F2", t("Rename")],
  ["Del", t("Move to the trash")],
  [t("Arrow keys, Home, End"), t("Move between mods")],
  ["I", t("Install, on a Browse card")],
  ["N", t("Not interested, on a For you card")],
  ["O", t("Mark as owned, on a character's page")],
];

/** What does something: a key in words, or a controller's buttons, which the lists draw (ui/Pad.tsx). */
export type Keys = string | PadKeys;

/** The controller's buttons, for the shortcuts list. */
export const PAD_SHORTCUTS: Array<[PadKeys, string]> = [
  [[["dpad"], ["ls"]], t("Move between buttons")],
  [[["a"]], t("Press")],
  [[["b"]], t("Close, or back")],
  [[["x"]], t("The focused mod's main action")],
  [[["y"]], t("Find, or search everything")],
  [[["lb"], ["rb"]], t("Previous, next view")],
  [[["view", "lb"], ["view", "rb"]], t("Previous, next game")],
  [[["view", "y"]], t("The newest message's button")],
  [[["view", "x"]], t("Reload mods in the running game")],
  [[["lt"], ["rt"], ["rs"]], t("Scroll")],
  [[["view"]], t("Back")],
  [[["r3"]], t("The focused thing's menu")],
  [[["menu"]], t("Play")],
];

/** The game's reload key, which XXMI sets. */
export const reloadShortcut = (key: string): [string, string] => [key, t("Reload mods in the game. XXMI sets this key")];

/** Keys while a game runs, with the keys this game uses: the player picks the first two (Settings > Hotkeys, Settings >
 *  In game) and XXMI sets the reload key. A key left out is off in that game. */
export const gameShortcuts = (k: { menu?: string; list?: string; reload?: string }): Array<[string, string]> => [
  ...(k.menu ? [[k.menu, t("Open or close the skin menu")] as [string, string]] : []),
  ...(k.list ? [[k.list, t("Show the key list: the toggle keys of the mods showing now")] as [string, string]] : []),
  ...(k.reload ? [reloadShortcut(k.reload)] : []),
];

/** Keys in gachamod's menu over the game that can't be changed (screens/ingame/Overlay.tsx). The menu's other keys
 *  are the player's to pick (screens/ingame/MenuKeys.tsx). */
export const OVERLAY_SHORTCUTS: Array<[Keys, string]> = [
  [t("Arrow keys"), t("Move between characters, skins, and mods")],
  ["Enter", t("Pick the skin, or press what has focus")],
  ["Shift+Enter", t("Turn a mod on next to the others")],
  ["Tab, Shift+Tab", t("Next or previous tab: My mods, Keys, Browse, Downloads")],
  ["I", t("Details in My mods, install in Browse")],
  [t("/ or start typing"), t("Search")],
  [t("Shift+F10, Menu key"), t("The focused tile's right-click menu")],
  [t("Alt+Left, mouse back button"), t("Back")],
  ["Escape", t("Back, or close the menu")],
  [[["lb"], ["rb"]], t("Next or previous tab: My mods, Keys, Browse, Downloads")],
  [[["y"]], t("Search")],
  [[["menu"], ["r3"]], t("The focused tile's right-click menu")],
];

const typing = (target: EventTarget | null) => {
  const el = target as HTMLElement | null;
  return !!el && (el.isContentEditable || (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) && !["checkbox", "radio", "button"].includes((el as HTMLInputElement).type)));
};

/** Focus the search field of the layer on top. False when there is none. */
export function focusSearch(): boolean {
  const field = searchField();
  if (!field) return false;
  field.focus();
  field.select();
  return true;
}

// F6 regions, in the order F6 visits them. Messages are skipped when none show
const REGIONS = ["main.view", ".toasts", "header.titlebar", "aside.side"];
const visible = (el: HTMLElement) => { const r = el.getBoundingClientRect(); return r.width > 2 && r.height > 2 && getComputedStyle(el).visibility !== "hidden"; };
const FOCUSABLE = 'button:not([disabled]), a[href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** Focus the newest message's button (its action, else Dismiss). False when no message shows. */
export function focusToast(): boolean {
  const all = [...document.querySelectorAll<HTMLElement>(".toasts .toast:not(.gone)")];
  const last = all[all.length - 1];
  const b = last?.querySelector<HTMLElement>(".toast-act") ?? last?.querySelector<HTMLElement>(".toast-x");
  if (!b) return false;
  document.documentElement.classList.add("kbd");
  b.focus();
  return true;
}

function focusRegion(sel: string): boolean {
  if (sel === ".toasts") return focusToast();
  const root = document.querySelector<HTMLElement>(sel);
  if (!root) return false;
  const el = [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].find(visible);
  if (!el) return false;
  el.focus();
  el.scrollIntoView({ block: "nearest", inline: "nearest" });
  return true;
}

/** F6: jump to the next part of the window (page, messages, title bar, sidebar), skipping long runs of Tab stops. */
export function nextRegion(d: 1 | -1) {
  const a = document.activeElement;
  const at = REGIONS.findIndex((sel) => a?.closest(sel));
  for (let n = 1; n <= REGIONS.length; n++) {
    const i = ((at < 0 ? (d > 0 ? -1 : 0) : at) + d * n + REGIONS.length * 2) % REGIONS.length;
    if (i === at) break;
    if (focusRegion(REGIONS[i]!)) return;
  }
}

export interface KeyActions {
  views: string[];
  go: (view: string) => void;
  help: () => void;
  back: () => void;
  forward: () => void;
  nextGame: (d: number) => void;
  play: () => void;
  /** Open the search, with text already typed when given. */
  palette: (text?: string) => void;
  sidebar: () => void;
  menu: () => void;
}

export function installKeys(opts: KeyActions): () => void {
  const h = (e: KeyboardEvent) => {
    if (e.defaultPrevented) return;
    const inField = typing(e.target);
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (ctrl && !e.altKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
      // Ctrl+7 was Settings until Tools moved into it, so it still opens Settings (no hint shows it)
      const v = opts.views[Number(e.key) - 1] ?? (e.key === "7" ? "settings" : undefined);
      if (v) { e.preventDefault(); opts.go(v); }
      return;
    }
    if (ctrl && !e.altKey && !e.shiftKey && k === "k") { e.preventDefault(); opts.palette(); return; }
    if (ctrl && !e.altKey && !e.shiftKey && k === "b" && !(e.target as HTMLElement | null)?.isContentEditable) { e.preventDefault(); opts.sidebar(); return; }
    // a screen without a search field of its own: search everything
    const find = () => { if (focusSearch()) e.preventDefault(); else if (!document.querySelector(".overlay, .ctx, .popover, .lightbox")) { e.preventDefault(); opts.palette(); } };
    if (ctrl && !e.altKey && k === "f") { find(); return; }
    if (ctrl && e.key === "Tab") { e.preventDefault(); opts.nextGame(e.shiftKey ? -1 : 1); return; }
    // Play only from the screen: in a field or with a window or menu open, Ctrl+Enter belongs to that
    if (ctrl && e.key === "Enter") {
      if (inField || document.querySelector(".overlay, .popover, .ctx, .lightbox")) return;
      e.preventDefault(); opts.play(); return;
    }
    if (e.altKey && !ctrl && e.key === "ArrowLeft" && !inField) { e.preventDefault(); opts.back(); return; }
    if (e.altKey && !ctrl && e.key === "ArrowRight" && !inField) { e.preventDefault(); opts.forward(); return; }
    if ((e.shiftKey && e.key === "F10") || e.key === "ContextMenu") { e.preventDefault(); opts.menu(); return; }
    if (e.key === "F6" && !ctrl && !e.altKey) {
      // inside a window or menu, F6 stays there
      if (document.querySelector(".overlay, .popover, .ctx, .lightbox")) return;
      e.preventDefault(); nextRegion(e.shiftKey ? -1 : 1); return;
    }
    if (e.key === "BrowserBack") { e.preventDefault(); opts.back(); return; }
    if (e.key === "BrowserForward") { e.preventDefault(); opts.forward(); return; }
    // the key picked in Settings, Hotkeys (F10 unless changed): reload mods in the running game. Never while typing
    if (!inField && isReloadKey(e)) { e.preventDefault(); void reloadInGame(); return; }
    // F1 opens the shortcuts list like ? does, without needing Shift, from a field too
    if (e.key === "F1" && !ctrl && !e.altKey && !e.shiftKey) {
      e.preventDefault();
      if (!document.querySelector(".overlay, .ctx, .popover, .lightbox")) opts.help();
      return;
    }
    if (inField || ctrl || e.altKey) return;
    // a link takes Space like a button does: by itself it would only scroll the page
    if (e.key === " " && !e.shiftKey && !e.repeat && e.target instanceof HTMLElement && e.target.matches("[role=link], a[href]")) { e.preventDefault(); e.target.click(); return; }
    if (e.key === "/") { find(); return; }
    // the shortcuts list opens over the screen, not over a window or menu that is already open
    if (e.key === "?") { if (!document.querySelector(".overlay, .ctx, .popover, .lightbox")) { e.preventDefault(); opts.help(); } return; }
    // type to search: a letter or digit with nothing to type into opens the search with it. Screens with their own
    // letter keys (I on a card, O on a character page) handle them first, and anything open on top keeps them
    if (e.key.length === 1 && /[\p{L}\p{N}]/u.test(e.key) && !document.querySelector(".overlay, .ctx, .popover, .lightbox")) {
      const key = e.key;
      window.setTimeout(() => { if (!e.defaultPrevented) opts.palette(key); }, 0);
    }
  };
  window.addEventListener("keydown", h);
  return () => window.removeEventListener("keydown", h);
}

// ── hover tips ──
// Every `title` in the app shows as the app's own tip (themed, quick, never off screen) instead of the system's slow
// one, on hover and on keyboard or controller focus. The title moves to data-tip while shown, so the two never
// double up.
// A word with a hint (kit.tsx Hint: underlined, with the question mark cursor) also opens it with a press: a click, a
// tap, Enter, Space or the controller's A. It stays open and follows the word until a second press, a press or the focus
// anywhere else, Escape, or the word scrolling out of sight.
// data-pad-tip names the controller's buttons that do the same ("x", "view+x", "lb rb"): while one is connected the tip
// ends with their pictures.
/** A button whose name the "Icons only" layout hides (the same rule as kit.css). */
const ICONS_ONLY = "html[data-buttons=icons] .btn:has(> .i):has(> .btn-t):not(.dialog .btn, .popover .btn, .menu .btn, .toast .btn)";
const TIPPED = `[title], [data-tip], .ibtn[aria-label], .wk[aria-label], ${ICONS_ONLY}`;
const plain = (s: string | null | undefined) => (s ?? "").replace(/\s+/g, " ").trim();
/** All of a text can be read inside `el`: nothing up to it cuts it off (an ellipsis, a line limit, a box that clips). */
function readable(x: Element, el: Element): boolean {
  if (!x.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
  const text = document.createRange();
  text.selectNodeContents(x);
  const r = text.getBoundingClientRect();
  if (r.width < 2) return false;
  for (let a: Element | null = x; a; a = a === el ? null : a.parentElement) {
    const cs = getComputedStyle(a);
    if (cs.overflowX === "visible" && cs.overflowY === "visible") continue;
    const b = a.getBoundingClientRect();
    if (r.left < b.left - 1 || r.right > b.right + 1 || r.top < b.top - 2 || r.bottom > b.bottom + 2) return false;
  }
  return true;
}
/** The tip would only repeat a name that stands there in full, and cover what's below it. */
function repeats(el: HTMLElement, text: string): boolean {
  const want = plain(text), says = (x: Element) => plain(x.textContent) === want;
  // the innermost box with the name: that's the one that may cut it off
  return [el, ...el.querySelectorAll("*")].some((x) => says(x) && ![...x.children].some(says) && readable(x, el));
}
/** A press on something that can't be used just now: a small shake, and why, in its tip (`why`, or what its own says). */
let refusal: ((el: HTMLElement, why?: string) => void) | null = null;
export const refuse = (el: HTMLElement, why?: string) => refusal?.(el, why);

export function installTips(): () => void {
  let tip: HTMLDivElement | null = null;
  let timer = 0;
  let cur: HTMLElement | null = null;
  // the element just clicked: its tip stays away until the pointer leaves it
  let clicked: HTMLElement | null = null;
  // Titles moved to data-tip: the element's and every one above it, since the system tip falls back to the nearest
  // title (a card's, under the tip of a button inside it). `shown` is for the current tip, `held` for the clicked one.
  let shown: HTMLElement[] = [], held: HTMLElement[] = [];
  // Buttons: icons only hides a button's name, so its tip starts with it
  const named = (el: HTMLElement, text: string | null | undefined) => {
    const hidden = el.matches(ICONS_ONLY) ? el.querySelector(":scope > .btn-t")?.textContent?.trim() ?? "" : "";
    return hidden && !(text ?? "").toLowerCase().startsWith(hidden.toLowerCase()) ? (text ? stops([hidden, text]) : hidden) : text;
  };
  // the control's text changed while its tip shows (Play counts the seconds): so does the tip
  let news: ((title: string) => void) | null = null;
  const live = new MutationObserver(() => {
    const title = cur?.getAttribute("title");
    if (!cur || !title) return;
    cur.dataset.tip = title;
    cur.removeAttribute("title");
    if (!shown.includes(cur)) shown.push(cur);
    news?.(title);
  });
  const stash = (el: HTMLElement) => {
    const out: HTMLElement[] = [];
    for (let a: HTMLElement | null = el; a; a = a.parentElement) {
      const title = a.getAttribute("title");
      if (title) { a.dataset.tip = title; a.removeAttribute("title"); out.push(a); }
    }
    return out;
  };
  // a title React changed meanwhile stays as it is
  const restore = (els: HTMLElement[]) => {
    for (const a of els) if (a.dataset.tip !== undefined) { if (!a.getAttribute("title")) a.setAttribute("title", a.dataset.tip); delete a.dataset.tip; }
  };
  const tipped = (target: EventTarget | null) => (target as Element | null)?.closest?.(TIPPED) as HTMLElement | null;
  const hintOf = (target: EventTarget | null) => (target instanceof Element ? target.closest<HTMLElement>("[data-hint]") : null);
  const fill = (box: HTMLElement, text: string, el: HTMLElement) => {
    box.textContent = text;
    const { connected, kind } = padNow();
    if (connected && el.dataset.padTip) box.append(" ", padDom(el.dataset.padTip.split(" ").map((c) => c.split("+") as PadButton[]), kind));
  };
  const draw = (text: string, kind: string, el: HTMLElement) => {
    const box = document.createElement("div");
    box.className = `apptip${kind}`;
    box.setAttribute("role", "tooltip");
    fill(box, text, el);
    (document.querySelector(".app") ?? document.body).appendChild(box);
    return box;
  };
  /** An open menu has the pointer: what lies around or under it says nothing, or its tip would cover the entries. */
  const underMenu = (el: HTMLElement) => !el.closest(".ctx") && !!document.querySelector(".ctx");
  const place = (box: HTMLElement, el: HTMLElement) => {
    const r = el.getBoundingClientRect(), b = box.getBoundingClientRect(), pad = 8;
    let top = r.bottom + 6;
    if (top + b.height > window.innerHeight - pad) top = r.top - b.height - 6;
    box.style.left = `${Math.max(pad, Math.min(window.innerWidth - b.width - pad, r.left + r.width / 2 - b.width / 2))}px`;
    box.style.top = `${Math.max(pad, top)}px`;
  };
  // the hint a press opened, apart from the tip under the pointer
  let open: { el: HTMLElement; box: HTMLElement; kept: HTMLElement[]; watch: IntersectionObserver } | null = null;
  const shut = () => {
    if (!open) return;
    const o = open;
    open = null;
    o.watch.disconnect();
    o.box.remove();
    o.el.removeAttribute("aria-describedby");
    restore(o.kept);
  };
  const hintPress = (e: Event) => {
    const el = hintOf(e.target);
    if (!el) return;
    const again = open?.el === el;
    shut();
    if (again) { clicked = el; held = stash(el); return; }
    const text = el.getAttribute("title") || el.dataset.tip;
    if (!text) return;
    hide();
    restore(held); held = []; clicked = null;
    const box = draw(text, " is-open", el);
    box.id = "open-hint";
    el.setAttribute("aria-describedby", box.id);
    place(box, el);
    const watch = new IntersectionObserver((seen) => { if (!seen[seen.length - 1]!.isIntersecting) shut(); });
    watch.observe(el);
    open = { el, box, kept: stash(el), watch };
  };
  const follow = () => { if (open) place(open.box, open.el); };
  const escape = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || !open) return;
    e.preventDefault(); e.stopPropagation(); e.stopImmediatePropagation();
    shut();
  };
  const away = (e: Event) => { if (open && !open.el.contains(e.target as Node)) shut(); };
  const hide = () => {
    clearTimeout(timer);
    live.disconnect(); news = null;
    restore(shown); shown = [];
    cur = null;
    tip?.remove(); tip = null;
  };
  /** `busy`: a press on a control that can't be used just now, and what runs beside it, if that is why. It says so at once.
   *  `said`: why, where the press knows. */
  const show = (el: HTMLElement, busy?: string | null, said?: string) => {
    const why = busy !== undefined;
    let at = el;
    // an icon-only key with no title says what it is with its label
    let text = named(el, el.getAttribute("title") || el.dataset.tip || el.getAttribute("aria-label"));
    if (said) text = said;
    else if (busy) text = stops([busy, t("Wait for it to finish")]);
    else if (why) text ||= el.parentElement?.title || el.closest(".set-row")?.querySelector(".hint")?.textContent || t("This can't be used right now");
    if (!text || open?.el === el || underMenu(el)) return;
    hide();
    cur = el;
    shown = stash(el);
    // its title is put aside either way, or the system's own tip would show. What it's in may have more to say (a page's
    // key in the sidebar, round its name)
    if (!why && !el.matches("[data-hint]") && repeats(el, text)) {
      const around = tipped(el.parentElement);
      const more = around?.dataset.tip;
      if (!around || !more || plain(more) === plain(text) || repeats(around, more)) return;
      text = more;
      at = around;
    }
    if (!why && at === el) {
      news = (title) => { text = named(el, title); if (tip) { fill(tip, text ?? title, at); place(tip, at); } };
      live.observe(el, { attributes: true, attributeFilter: ["title"] });
    }
    timer = window.setTimeout(() => {
      if (cur !== el || !el.isConnected || underMenu(el)) return;
      tip = draw(text!, why ? " is-why" : "", at);
      place(tip, at);
    }, why ? 0 : 380);
  };
  refusal = (el, said) => {
    nope(el);
    const busy = said ? null : stillBusy(el);
    // after the mouse press that hides tips
    window.setTimeout(() => show(el, busy, said), 0);
  };
  // a control that can't be used just now answers a press too. A disabled button gets no mouse or click events, but the
  // pointer's do get here. One that works on something pulses instead (lib/clickWait.ts)
  const refused = (e: Event) => {
    const by = e as PointerEvent, off = e.target instanceof Element ? e.target.closest<HTMLElement>(":disabled, [aria-disabled='true'], label:is(.toggle, .check).off") : null;
    // a click with no pointer is a key or the controller on one that kept the focus
    if (off && !waitsOn(off) && (e.type === "click" ? by.detail === 0 : by.button === 0)) refuse(off);
  };
  const over = (e: Event) => {
    const el = tipped(e.target);
    if (el && el !== cur && el !== clicked) show(el);
    else if (!el && cur) hide();
  };
  const focus = (e: FocusEvent) => { const el = tipped(e.target); if (el && document.documentElement.classList.contains("kbd")) show(el); };
  const out = (e: MouseEvent) => {
    if (cur && !cur.contains(e.relatedTarget as Node)) hide();
    if (clicked && !clicked.contains(e.relatedTarget as Node)) { clicked = null; restore(held); held = []; }
  };
  // the clicked element keeps its titles aside too, or the system tip shows while the pointer rests on it
  const down = (e: Event) => {
    away(e);
    // a hint's own tip stays through the press that opens it
    if (hintOf(e.target)) return;
    hide(); restore(held);
    clicked = tipped(e.target);
    held = clicked ? stash(clicked) : [];
  };
  // a click can put a field where its button was, under the pointer: once you type in it, its tip would lie over the
  // matches below it, so it goes like a clicked element's
  const typed = (e: Event) => {
    const el = e.target as HTMLElement;
    if (!el.matches(":hover")) hide();
    else if (!clicked?.contains(el)) down(e);
  };
  // keyboard or controller in use: focus shows tips and rings; the mouse puts it back
  // Shift+F10, the Menu key and F6 move focus too, so they turn the rings on before the menu or region takes it
  const kbd = (e: KeyboardEvent) => {
    if (e.key === "Tab" || e.key.startsWith("Arrow") || e.key === "F10" || e.key === "F6" || e.key === "ContextMenu") document.documentElement.classList.add("kbd");
  };
  // mouseover only fires on entering an element, so after a scroll hid the tip, moving the pointer brings it back
  const move = (e: MouseEvent) => {
    document.documentElement.classList.remove("kbd", "pad");
    if (cur) return;
    const el = tipped(e.target);
    if (el && el !== clicked) show(el);
  };
  document.addEventListener("mouseover", over);
  document.addEventListener("mouseout", out);
  document.addEventListener("focusin", focus);
  document.addEventListener("focusout", hide);
  document.addEventListener("mousedown", down, true);
  // a menu opened by a key or the controller, too
  document.addEventListener("contextmenu", hide, true);
  document.addEventListener("pointerdown", refused, true);
  document.addEventListener("click", refused, true);
  document.addEventListener("input", typed, true);
  document.addEventListener("keydown", kbd, true);
  document.addEventListener("mousemove", move);
  document.addEventListener("click", hintPress);
  document.addEventListener("focusin", away);
  window.addEventListener("keydown", escape, true);
  window.addEventListener("scroll", follow, true);
  window.addEventListener("resize", follow);
  window.addEventListener("scroll", hide, true);
  // the window losing focus or hiding (Alt+Tab, the game in front, the in-game menu's key) sends no mouseout
  window.addEventListener("blur", hide);
  document.addEventListener("visibilitychange", hide);
  return () => {
    document.removeEventListener("mouseover", over); document.removeEventListener("mouseout", out); document.removeEventListener("focusin", focus);
    document.removeEventListener("focusout", hide); document.removeEventListener("mousedown", down, true); document.removeEventListener("contextmenu", hide, true); document.removeEventListener("pointerdown", refused, true); document.removeEventListener("click", refused, true); document.removeEventListener("input", typed, true);
    document.removeEventListener("keydown", kbd, true);
    document.removeEventListener("click", hintPress); document.removeEventListener("focusin", away); window.removeEventListener("keydown", escape, true);
    window.removeEventListener("scroll", follow, true); window.removeEventListener("resize", follow); shut();
    document.removeEventListener("mousemove", move); window.removeEventListener("scroll", hide, true);
    window.removeEventListener("blur", hide); document.removeEventListener("visibilitychange", hide);
  };
}
