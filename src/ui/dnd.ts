// Drag mods around the app: a library card (or a selection) or a Browse mod onto an outfit tab, a character, a
// profile, the Mods entry in the sidebar. Pointer events, not HTML5 drag, so the ghost is our own and it behaves the
// same in WebView2 and a browser. A press turns into a drag past DRAG_AT pixels (a shorter one stays a click); the
// ghost shows the pictures, the count and what a drop on the target under it does ("Move to Summer outfit"); lists
// scroll by themselves near their edges; Escape cancels; no text gets selected while dragging.
// A GameBanana payload is installed first (lib/gbDrop.ts installNewest, the card's install button) and the target's
// onDrop gets the installed ids.
// Leaving the window with the button held hands the drag to Windows as real files to copy (lib/gbDrop.ts dragOut,
// src-tauri drag.rs): an installed mod's folder, a GameBanana mod's archive. An archive that isn't here yet is fetched
// first while the ghost waits at the window's edge with its progress; the drag goes out once it's here, if the button
// is still held. Coming back over gachamod during Windows' drag, the files are known as ours (`ownFiles`, DropZone):
// a drop on a target does that target's action, and nothing is installed again.
// Files dragged in from Explorer light up the target under them too (`filesOver`, DropZone), with a ghost naming what
// a drop does after the install.
// Keyboard and controller reach the same actions through the menus (Move to outfit, Set character, Add to profile).
// Owner: dnd.
import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type RefCallback } from "react";
import { drag as dragApi, errorText } from "../lib/api";
import { inTauri } from "../lib/tauri";
import { onWindows } from "../lib/platform";
import { t, tn } from "../lib/i18n";
import { toast } from "./toast";
import { ICONS, type IconName } from "./icons";
import "./dnd.css";

export type DragPayload =
  // name: the mod's, shown on the ghost when there is one (several show "3 mods")
  | { kind: "mods"; game: string; ids: string[]; pictures?: string[]; name?: string }
  | { kind: "gb"; game: string; gbModId: number; name: string; picture?: string };

export interface DropOpts {
  accepts: (p: DragPayload) => boolean;
  /** Gets installed mod ids: for a GameBanana payload, the ones its install made. */
  onDrop: (p: DragPayload, ids: string[]) => Promise<void> | void;
  /** What a drop here does, shown on the ghost ("Move to Summer outfit"). */
  label?: string;
  /** The drop only installs (Mods in the sidebar): a Browse mod's install says what it did in its own toast. Other
   *  targets say it in theirs (library/afterInstall.ts takeInstallNote), so the install's toast stays away. */
  installOnly?: boolean;
}

/** How far the pointer goes before a press turns into a drag. */
const DRAG_AT = 6;
/** The band near a scroll box's edges that scrolls it, and the fastest step per frame. */
const EDGE = 36;
const SPEED = 18;
/** How long after Windows' drag ends a drop of its files on the window still counts as ours. */
const OWN_FOR = 4000;

interface Target { opts: () => DropOpts; setOver: (v: boolean) => void }
const targets = new Map<HTMLElement, Target>();

type GbDrop = typeof import("../lib/gbDrop");
let gb: GbDrop | null = null;
const loadGb = () => import("../lib/gbDrop").then((m) => { gb = m; return m; });

interface Drag {
  payload: DragPayload;
  source: HTMLElement;
  pointerId: number;
  x: number;
  y: number;
  ghost: HTMLElement;
  label: HTMLElement;
  target: Target | null;
  frame: number;
  /** Handed to Windows: the in-app part is paused until it ends. */
  out: boolean;
  /** Outside the window waiting for a GameBanana archive to arrive. */
  waiting: boolean;
  /** The archive fetch for this drag has started. */
  fetching: boolean;
  stop: () => void;
}
let drag: Drag | null = null;

const listeners = new Set<() => void>();
function changed() { for (const f of listeners) f(); }
/** The payload being dragged right now, or null. */
export const dragging = (): DragPayload | null => drag?.payload ?? null;
/** True while a drag has gone out to Windows. */
export const draggingOut = (): boolean => !!drag?.out;
/** Re-renders while a drag starts and ends, for targets that only show during one (a trash bin). */
export function useDragging(): DragPayload | null {
  return useSyncExternalStore((f) => { listeners.add(f); return () => { listeners.delete(f); }; }, dragging, () => null);
}

/** The drop target under a point that takes `p`: the innermost one that accepts it. */
function targetAt(x: number, y: number, p: DragPayload): Target | null {
  for (let n = document.elementFromPoint(x, y) as HTMLElement | null; n; n = n.parentElement) {
    const tg = targets.get(n);
    if (tg && tg.opts().accepts(p)) return tg;
  }
  return null;
}

const scrolls = (v: string) => v === "auto" || v === "scroll";

/** One frame of edge scrolling. For each direction, the innermost box under the pointer that scrolls that way and has
 *  the pointer near one of its edges moves, faster the closer the pointer is: a sideways row inside a page scrolls
 *  the row at its ends and the page at the page's top and bottom. Instant, whatever the box's scroll-behavior. */
function edgeScroll(x: number, y: number) {
  const step = (near: number) => Math.ceil(SPEED * (1 - Math.max(0, near) / EDGE));
  let doneY = false, doneX = false;
  for (let n = document.elementFromPoint(x, y) as HTMLElement | null; n && !(doneY && doneX); n = n.parentElement) {
    const s = getComputedStyle(n);
    const r = n.getBoundingClientRect();
    if (!doneY && scrolls(s.overflowY) && n.scrollHeight > n.clientHeight + 1) {
      if (y - r.top < EDGE && n.scrollTop > 0) { n.scrollBy({ top: -step(y - r.top), behavior: "instant" }); doneY = true; }
      else if (r.bottom - y < EDGE && n.scrollTop + n.clientHeight < n.scrollHeight - 1) { n.scrollBy({ top: step(r.bottom - y), behavior: "instant" }); doneY = true; }
    }
    if (!doneX && scrolls(s.overflowX) && n.scrollWidth > n.clientWidth + 1) {
      if (x - r.left < EDGE && n.scrollLeft > 0) { n.scrollBy({ left: -step(x - r.left), behavior: "instant" }); doneX = true; }
      else if (r.right - x < EDGE && n.scrollLeft + n.clientWidth < n.scrollWidth - 1) { n.scrollBy({ left: step(r.right - x), behavior: "instant" }); doneX = true; }
    }
  }
}

/** The ghost: up to three pictures stacked, with the count on them (or a tile with `icon`), a name and a line for
 *  what a drop does. */
function makeGhost(pictures: string[], count: number, name: string, icon: IconName): { ghost: HTMLElement; label: HTMLElement } {
  const ghost = document.createElement("div");
  ghost.className = "dnd-ghost";
  ghost.setAttribute("aria-hidden", "true");
  const pics = document.createElement("div");
  pics.className = "dnd-ghost-pics";
  const list = pictures.filter(Boolean).slice(0, 3);
  if (!list.length) {
    pics.classList.add("empty");
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 256 256");
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", ICONS[icon]);
    svg.appendChild(path);
    pics.appendChild(svg);
  }
  for (const src of list) {
    const img = document.createElement("img");
    img.src = src;
    img.alt = "";
    img.draggable = false;
    pics.appendChild(img);
  }
  ghost.appendChild(pics);
  if (count > 1 && list.length) {
    const c = document.createElement("span");
    c.className = "dnd-ghost-count";
    c.textContent = String(count);
    ghost.appendChild(c);
  }
  const text = document.createElement("div");
  text.className = "dnd-ghost-text";
  const nm = document.createElement("span");
  nm.className = "dnd-ghost-name";
  nm.textContent = name;
  const label = document.createElement("span");
  label.className = "dnd-ghost-label";
  text.append(nm, label);
  ghost.appendChild(text);
  document.body.appendChild(ghost);
  return { ghost, label };
}

function payloadGhost(p: DragPayload) {
  const n = p.kind === "mods" ? p.ids.length : 1;
  return makeGhost(p.kind === "mods" ? p.pictures ?? [] : p.picture ? [p.picture] : [], n, p.kind === "gb" ? p.name : n === 1 && p.name ? p.name : tn(n, "{n} mod", "{n} mods"), "mods");
}

/** Put the ghost by the pointer, kept inside the window. */
function placeGhost(ghost: HTMLElement, x: number, y: number) {
  const w = ghost.offsetWidth, h = ghost.offsetHeight;
  const gx = Math.max(4, Math.min(x + 14, window.innerWidth - w - 4));
  const gy = Math.max(4, Math.min(y + 12, window.innerHeight - h - 4));
  ghost.style.transform = `translate(${gx}px, ${gy}px)`;
}

function setLabel(ghost: HTMLElement, label: HTMLElement, text: string) {
  label.textContent = text;
  ghost.classList.toggle("labelled", !!text);
}

function setTarget(d: Drag, tg: Target | null) {
  if (tg === d.target) return;
  d.target?.setOver(false);
  d.target = tg;
  tg?.setOver(true);
  setLabel(d.ghost, d.label, tg?.opts().label ?? "");
  d.ghost.classList.toggle("over", !!tg);
}

const outside = (x: number, y: number) => x < 0 || y < 0 || x >= window.innerWidth || y >= window.innerHeight;
/** Windows can take a drag out of this window (not a browser, not Linux yet). */
const canGoOut = () => inTauri() && onWindows;

function end(d: Drag) {
  if (drag !== d) return;
  drag = null;
  cancelAnimationFrame(d.frame);
  d.target?.setOver(false);
  d.ghost.remove();
  document.documentElement.classList.remove("dnd-dragging");
  try { if (d.source.hasPointerCapture(d.pointerId)) d.source.releasePointerCapture(d.pointerId); } catch { /* gone */ }
  d.stop();
  changed();
}

/** Do a target's action with `p`: a GameBanana mod is installed first. */
async function dropOn(tg: Target, p: DragPayload) {
  const o = tg.opts();
  try {
    let ids: string[];
    if (p.kind === "gb") {
      ids = await (gb ?? await loadGb()).installNewest(p.game, p.gbModId, !!o.installOnly);
      if (!ids.length) return;
    } else ids = p.ids;
    await o.onDrop(p, ids);
  } catch (e) { toast(errorText(e), true); }
}

// ── out of the window ──

/** The drag Windows has or just had, with the paths it was handed ("drag-out", drag.rs), so its files coming back
 *  over the window are known as ours. */
let own: { payload: DragPayload; paths: Set<string> | null; until: number } | null = null;
let ownHot: Target | null = null;
const norm = (p: string) => p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
let hearing = false;
function hearOut() {
  if (hearing || !inTauri()) return;
  hearing = true;
  void dragApi.onOut((e) => { if (own) own.paths = new Set(e.paths.map(norm)); });
}

/** Windows takes the drag: real files, copied wherever they're dropped. Back in the app afterwards the in-app drag is
 *  over (Windows had the mouse, so the drop already happened somewhere or was cancelled). */
async function goOut(d: Drag, m: GbDrop) {
  d.out = true;
  d.waiting = false;
  d.ghost.classList.add("gone");
  setTarget(d, null);
  own = { payload: d.payload, paths: null, until: Infinity };
  changed();
  try { await m.dragOut(d.payload); } catch (e) { toast(errorText(e), true); }
  if (own?.payload === d.payload) own.until = Date.now() + OWN_FOR;
  setOwnHot(null);
  end(d);
}

/** The pointer left the window during a drag: out to Windows now, or for a GameBanana mod whose archive isn't here
 *  yet, fetch it with the ghost waiting at the edge, and go out once it's here if the button is still held. */
function leave(d: Drag) {
  setTarget(d, null);
  const m = gb;
  if (!m) return;
  if (m.outReady(d.payload)) { void goOut(d, m); return; }
  if (d.payload.kind !== "gb") return;
  d.waiting = true;
  d.ghost.classList.add("waiting");
  showFetch(d);
  if (d.fetching) return;
  d.fetching = true;
  const p = d.payload;
  const off = m.onArchiveFetch(() => { if (drag === d && d.waiting) showFetch(d); });
  m.fetchArchive(p.game, p.gbModId).then(() => {
    if (drag === d && !d.out && outside(d.x, d.y)) void goOut(d, m);
    // let go outside before it came: say it's ready for the next drag
    else if (drag !== d && d.waiting) toast(t("The mod's file is here. Drag it out of the window again to drop it"), "info");
  }, (e) => {
    toast(errorText(e), true);
    // leaving the window again tries again
    d.fetching = false;
    if (drag === d && d.waiting) { d.waiting = false; d.ghost.classList.remove("waiting"); setLabel(d.ghost, d.label, ""); }
  }).finally(off);
}

function showFetch(d: Drag) {
  if (d.payload.kind !== "gb") return;
  const f = gb?.archiveFetch(d.payload.gbModId);
  const pct = f?.part != null ? Math.floor(f.part * 100) : null;
  setLabel(d.ghost, d.label, pct == null ? t("Getting the file. Keep holding to drag it out") : t("Getting the file: {pct}%. Keep holding to drag it out", { pct }));
}

function setOwnHot(tg: Target | null) {
  if (tg === ownHot) return;
  ownHot?.setOver(false);
  ownHot = tg;
  tg?.setOver(true);
}

/** When `paths` are the files of our own drag that went out to Windows, coming back over the window: where they are
 *  and where they're dropped (CSS pixels), so a drop on a target does its action and nothing is installed again. */
export function ownFiles(paths: string[]): { over: (x: number, y: number) => void; leave: () => void; drop: (x: number, y: number) => void } | null {
  const o = own;
  if (!o || o.until < Date.now() || !paths.length) return null;
  // the paths arrive before Windows' drag starts; without them, a drag still out is ours
  if (o.paths ? !paths.every((p) => o.paths!.has(norm(p))) : !drag?.out) return null;
  return {
    over: (x, y) => setOwnHot(targetAt(x, y, o.payload)),
    leave: () => setOwnHot(null),
    drop: (x, y) => {
      setOwnHot(null);
      own = null;
      const tg = targetAt(x, y, o.payload);
      if (tg) void dropOn(tg, o.payload);
    },
  };
}

// ── files from Explorer ──

let fileHot: Target | null = null;
let fileGhost: { ghost: HTMLElement; label: HTMLElement } | null = null;
const filePayload = (game: string): DragPayload => ({ kind: "mods", game, ids: [] });

/** Files dragged in from Explorer at a point (CSS pixels): light up the target there that takes mods of `game`, with
 *  a ghost saying they install first and what a drop then does. True when there is one; null for x clears it all. */
export function filesOver(x: number | null, y = 0, game = "", count = 0): boolean {
  const tg = x == null || !game ? null : targetAt(x, y, filePayload(game));
  if (tg !== fileHot) {
    fileHot?.setOver(false);
    fileHot = tg;
    tg?.setOver(true);
  }
  if (!tg) { fileGhost?.ghost.remove(); fileGhost = null; return false; }
  fileGhost ??= makeGhost([], count, tn(count, "{n} file to install", "{n} files to install"), "import");
  setLabel(fileGhost.ghost, fileGhost.label, tg.opts().label ?? t("Install here"));
  fileGhost.ghost.classList.add("over");
  placeGhost(fileGhost.ghost, x!, y);
  return true;
}

/** The action of the target under a drop of Explorer files, for the mods their install made; null when there is none
 *  (the drop installs as usual). It is the target's action at the drop: by the time the install is done, the same
 *  outfit tab can be another character's. */
export function filesTarget(x: number, y: number, game: string): ((ids: string[]) => Promise<void> | void) | null {
  const o = game ? targetAt(x, y, filePayload(game))?.opts() : null;
  if (!o) return null;
  return (ids) => o.onDrop(filePayload(game), ids);
}

// ── a drag in the app ──

function begin(source: HTMLElement, payload: DragPayload, e: PointerEvent): Drag {
  const { ghost, label } = payloadGhost(payload);
  document.documentElement.classList.add("dnd-dragging");
  window.getSelection()?.removeAllRanges();
  try { source.setPointerCapture(e.pointerId); } catch { /* already released */ }
  if (canGoOut() || payload.kind === "gb") { void loadGb(); hearOut(); }
  const d: Drag = { payload, source, pointerId: e.pointerId, x: e.clientX, y: e.clientY, ghost, label, target: null, frame: 0, out: false, waiting: false, fetching: false, stop: () => {} };
  const tick = () => {
    if (drag !== d) return;
    if (!d.out && !outside(d.x, d.y)) edgeScroll(d.x, d.y);
    d.frame = requestAnimationFrame(tick);
  };
  const onMove = (ev: PointerEvent) => {
    if (ev.pointerId !== d.pointerId || d.out) return;
    d.x = ev.clientX; d.y = ev.clientY;
    if (outside(d.x, d.y)) {
      if (canGoOut()) leave(d);
      else setTarget(d, null);
      if (d.out) return;
    } else {
      if (d.waiting) { d.waiting = false; d.ghost.classList.remove("waiting"); setLabel(d.ghost, d.label, ""); }
      setTarget(d, targetAt(d.x, d.y, d.payload));
    }
    placeGhost(d.ghost, d.x, d.y);
  };
  const onUp = (ev: PointerEvent) => {
    if (ev.pointerId !== d.pointerId || d.out) return;
    const tg = outside(ev.clientX, ev.clientY) ? null : targetAt(ev.clientX, ev.clientY, d.payload);
    end(d);
    swallowClick();
    if (tg) void dropOn(tg, d.payload);
  };
  const onCancel = () => { if (!d.out) end(d); };
  const onKey = (ev: KeyboardEvent) => {
    if (ev.key !== "Escape" || d.out) return;
    ev.preventDefault(); ev.stopPropagation();
    end(d);
    // letting go after Esc isn't a click on the card either
    const up = (u: PointerEvent) => { if (u.pointerId === d.pointerId) { window.removeEventListener("pointerup", up, true); swallowClick(); } };
    window.addEventListener("pointerup", up, true);
    setTimeout(() => window.removeEventListener("pointerup", up, true), 30_000);
  };
  const noSelect = (ev: Event) => ev.preventDefault();
  window.addEventListener("pointermove", onMove, true);
  window.addEventListener("pointerup", onUp, true);
  window.addEventListener("pointercancel", onCancel, true);
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("blur", onCancel);
  document.addEventListener("selectstart", noSelect, true);
  d.stop = () => {
    window.removeEventListener("pointermove", onMove, true);
    window.removeEventListener("pointerup", onUp, true);
    window.removeEventListener("pointercancel", onCancel, true);
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("blur", onCancel);
    document.removeEventListener("selectstart", noSelect, true);
  };
  drag = d;
  placeGhost(ghost, d.x, d.y);
  setTarget(d, targetAt(d.x, d.y, payload));
  d.frame = requestAnimationFrame(tick);
  changed();
  return d;
}

/** The click that ends a drag's press isn't a click on the card. */
function swallowClick() {
  const eat = (ev: MouseEvent) => { ev.preventDefault(); ev.stopPropagation(); };
  window.addEventListener("click", eat, true);
  setTimeout(() => window.removeEventListener("click", eat, true), 0);
}

/** Make `el` draggable. `get` is asked when the drag starts (null: not now). Returns the cleanup. */
export function dragSource(el: HTMLElement, get: () => DragPayload | null): () => void {
  const onDown = (e: PointerEvent) => {
    if (e.button !== 0 || e.pointerType === "touch" || drag || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
    // a press in a field or a switch is that control's, not a drag
    if ((e.target as HTMLElement | null)?.closest("input, textarea, select, [contenteditable=true], [data-no-drag]")) return;
    const sx = e.clientX, sy = e.clientY, id = e.pointerId;
    const move = (ev: PointerEvent) => {
      if (ev.pointerId !== id) return;
      if (Math.abs(ev.clientX - sx) < DRAG_AT && Math.abs(ev.clientY - sy) < DRAG_AT) return;
      quit();
      // a source inside another heard the press first and has the drag
      if (drag) return;
      const p = get();
      if (p && (p.kind === "gb" || p.ids.length)) begin(el, p, ev);
    };
    const quit = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", quit, true);
      window.removeEventListener("pointercancel", quit, true);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", quit, true);
    window.addEventListener("pointercancel", quit, true);
  };
  // pictures and links inside would start the browser's own drag instead
  const noNative = (e: DragEvent) => e.preventDefault();
  el.addEventListener("pointerdown", onDown);
  el.addEventListener("dragstart", noNative);
  return () => {
    el.removeEventListener("pointerdown", onDown);
    el.removeEventListener("dragstart", noNative);
  };
}

/** `dragSource` for a React element. `get` may change every render; the latest one is used. */
export function useDragSource(get: () => DragPayload | null): RefCallback<HTMLElement> {
  const latest = useRef(get);
  latest.current = get;
  const off = useRef<(() => void) | null>(null);
  return useCallback((el: HTMLElement | null) => {
    off.current?.();
    off.current = el ? dragSource(el, () => latest.current()) : null;
  }, []);
}

/** Make an element take drops. `over` is true while a drag it accepts is over it: give it the `dnd-over` class (or
 *  draw it your own way). */
export function useDropTarget(opts: DropOpts): { ref: RefCallback<HTMLElement>; over: boolean } {
  const [over, setOver] = useState(false);
  const latest = useRef(opts);
  latest.current = opts;
  const el = useRef<HTMLElement | null>(null);
  const me = useRef<Target>({ opts: () => latest.current, setOver });
  const ref = useCallback((n: HTMLElement | null) => {
    if (el.current && targets.get(el.current) === me.current) targets.delete(el.current);
    el.current = n;
    if (n) targets.set(n, me.current);
    else me.current.setOver(false);
  }, []);
  // the label follows the target's latest opts while a drag is over it
  useEffect(() => {
    if (drag?.target === me.current && !drag.waiting) setLabel(drag.ghost, drag.label, opts.label ?? "");
  }, [opts.label]);
  useEffect(() => () => { if (drag?.target === me.current) drag.target = null; }, []);
  return { ref, over };
}
