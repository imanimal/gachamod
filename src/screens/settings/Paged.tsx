// Settings as pages: the pages listed on the left in groups, one page on the right, which can hold a few panels that
// belong together. Scrolling past the end of a page slides the next one up into view, as if they were one long page,
// and scrolling up past the top brings back the one before. Past the end the page first gives a little and springs
// back like a phone's list (pull.ts), while the next page's name at its end fills as you keep scrolling (.pg-end); it's
// a button too. Ctrl+Page Down and Ctrl+Page Up turn pages from the
// keyboard, a controller's triggers and right stick do it at the ends of a page, and the list works with all three. A
// page, or anything with an id on one (a panel, a row), is a route: go({ view, section: "games" }) opens the page,
// section: "storage" or "set-trash-days" also scrolls to that panel or row and flashes it. A page that renders nothing
// stays out of the list.
// Search comes first: a large field across the top of the content stays put while the page scrolls, and finds pages,
// panels and single settings, and the lists on Mods' Problems tab (menuSearch.ts). While it has text the matching
// panels show in place of the page, and clearing it brings the page back. The screen opens with the focus in it (not
// when a route names a part to show, nor with a controller), typing anywhere outside a text field starts a search,
// Ctrl+F and / jump to it (lib/keys.ts), and Escape clears it and then leaves it. Owner: SETTINGS/AI area.
// What most players come for shows first, and the rest is folded away the way Windows, Android and macOS settings do
// it: a page's panels for tinkerers sit under a closed "Advanced settings" row at its end (More), and pages only for
// tinkerers sit in a last group of the list that starts closed (`fold`), like the Advanced group at the end of Chrome's
// settings. Each stays open once opened, in this PC's browser storage. The search finds everything either way, and a
// route to something folded away opens it on the way.
import { startTransition, useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type AnimationEvent, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { Icon, type IconName } from "../../ui/Icon";
import { SearchField, behindLayer } from "../../ui/kit";
import { consumeRoute, keepOnPage, keptOnPage, useNav, useRoute } from "../../lib/store";
import { opened as pageOpened } from "../../lib/clickWait";
import { setShownPage } from "../../lib/here";
import { glide, glideTarget, scrollToElement, wheelBox } from "../../lib/smoothScroll";
import { oxford } from "../../lib/notes";
import "./paged.css";
import { t } from "../../lib/i18n";
import { SearchResults } from "./SearchResults";
import { makePull, type Pull } from "./pull";
import { useSearchHint } from "./searchHints";

// ── what's open: each page's Advanced settings ("more.<page>") and the folded group ("group"), until the screen is left ──

// they were kept between starts once
try { localStorage.removeItem("gm.settings.open"); } catch { /* storage off */ }
let opened: Record<string, true> = {};
const openSubs = new Set<() => void>();
const GROUP = "group";
const moreKey = (page: string) => `more.${page}`;

function setOpen(key: string, on: boolean) {
  if (!!opened[key] === on) return;
  const next = { ...opened };
  if (on) next[key] = true; else delete next[key];
  opened = next;
  openSubs.forEach((f) => f());
}

function useOpen(key: string): boolean {
  return useSyncExternalStore((f) => { openSubs.add(f); return () => { openSubs.delete(f); }; }, () => !!opened[key]);
}

/** The row at the end of a page that shows the panels for tinkerers under it. They are the panels after it on the page,
 *  which paged.css hides while it's closed (they stay drawn, so a route still finds them by id). `panels` names them
 *  under the row's name while it's closed, the way Android's Advanced row does, and in the tip while it's open, when the
 *  row reads "Hide advanced settings" and the panels under it share a line down their left. With nothing after it, it
 *  doesn't show. */
export function More({ page, panels }: { page: string; panels: string[] }) {
  const open = useOpen(moreKey(page));
  const names = oxford(panels, 12);
  return (
    <button type="button" className={`pg-more${open ? " open" : ""}`} aria-expanded={open} data-more={page}
      title={open ? t("Hides {panels}", { panels: names }) : undefined} onClick={() => setOpen(moreKey(page), !open)}>
      <span className="pg-more-t">
        <span>{open ? t("Hide advanced settings") : t("Advanced settings")}</span>
        {!open && <span className="pg-more-s">{names}</span>}
      </span>
      <Icon name="down" />
    </button>
  );
}

/** The closed "Advanced settings" an element on a page sits under, if any. */
function closedMoreOver(el: Element): HTMLElement | null {
  const more = el.closest(".pg-body")?.querySelector<HTMLElement>(":scope > .pg-more");
  if (!more || more.getAttribute("aria-expanded") === "true" || more.contains(el)) return null;
  return more.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING ? more : null;
}

/** A page body has something on it besides its Advanced settings row. */
const filled = (b: HTMLElement | undefined) => !!b && [...b.children].some((c) => !c.classList.contains("pg-more"));

/** A page: its route id, its name and icon in the list, the group it's listed under, a hover tip that lists what's on
 *  it, and other words the search finds it by. */
export interface PageInfo { id: string; label: string; icon: IconName; group?: string; tip?: string; keywords?: string }

type Dir = 1 | -1;

/** The page each screen was on, so coming back to it in this session opens the same one. */
const lastPage = new Map<string, string>();

/** Pages drawn once that turned out to have nothing on them, so they stay out of the list from the start next time. */
const emptyPages = new Set<string>();

/** What each step in the history keeps (lib/store.ts keepOnPage), so Back and Forward bring back the page and the
 *  search that showed. Their scroll comes back with the step too (data-keep-scroll). */
interface Kept { page: string; query: string }

/** Wheel events further apart than this start a new gesture. */
const QUIET = 250;
/** A gesture starts at the end only when the page has sat there this long. */
const SETTLE = 120;
/** Spinning the wheel down a long page bounces off its end without turning the page, and
 *  scrolling on turns it once the page has sat at its end this long, unless the scroll is only winding down (a
 *  touchpad gliding on after the fingers lift, a free-spinning wheel). A gesture that starts at the end turns it at once. */
const DWELL = 250;

const FOCUSABLE = 'button:not([disabled]), a[href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

const isField = (el: Element | null) => el instanceof HTMLElement && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
/** Somewhere a typed letter goes: a text field, a list to pick from or editable text (a switch or checkbox isn't). */
const takesTyping = (el: Element | null) => isField(el) && !(el instanceof HTMLInputElement && ["checkbox", "radio", "button", "range"].includes(el.type));

function atEdge(el: Element, dir: Dir): boolean {
  return dir > 0 ? el.scrollTop + el.clientHeight >= el.scrollHeight - 2 : el.scrollTop <= 1;
}

/** Something on the page that scrolls by itself (a log, a long list) and can still go that way. */
function innerScroll(target: EventTarget | null, page: Element, dir: Dir): boolean {
  for (let el = target instanceof Element ? target : null; el && el !== page; el = el.parentElement) {
    if (el instanceof HTMLSelectElement) return true;
    const ov = getComputedStyle(el).overflowY;
    if ((ov === "auto" || ov === "scroll") && el.scrollHeight - el.clientHeight > 1 && !atEdge(el, dir)) return true;
  }
  return false;
}

export function Paged({ name, label, pages, fallback, near, under, fold, onShow, children }: {
  /** Which screen this is, to remember its page. */
  name: "settings";
  /** What the list of pages is called, for screen readers. */
  label: string;
  pages: PageInfo[];
  /** The page a route id is on when nothing has that id (a row whose list is still loading, a panel that isn't shown). */
  fallback?: (id: string) => string | undefined;
  /** The panel a row is in, to show when the row itself isn't drawn (a row shown only now and then). */
  near?: (id: string) => string | undefined;
  /** Whether a route id sits under its page's Advanced settings, so the route opens them. */
  under?: (id: string) => boolean;
  /** The group of pages that starts closed ("Advanced"). */
  fold?: string;
  /** Called with the page showing whenever it changes, and with null when the screen closes. */
  onShow?: (id: string | null) => void;
  children: Record<string, ReactNode>;
}) {
  const route = useRoute();
  const navN = useNav().n;
  const [query, setQuery] = useState(() => (route.section ? "" : keptOnPage<Kept>(name)?.query ?? ""));
  const searching = query.trim() !== "";
  const searchRef = useRef(searching);
  searchRef.current = searching;
  const queryRef = useRef(query);
  queryRef.current = query;
  const field = useRef<HTMLDivElement>(null);
  const found = useRef<HTMLElement>(null);
  const [present, setPresent] = useState(() => pages.map((p) => p.id).filter((id) => !emptyPages.has(id)));
  const [active, setActive] = useState(() => {
    const s = route.section;
    const want = s ? (pages.some((p) => p.id === s) ? s : fallback?.(s)) : keptOnPage<Kept>(name)?.page;
    return want || lastPage.get(name) || pages[0]!.id;
  });
  // the pages whose parts are drawn: the one showing, and the others the first time something needs them (a turn, a route
  // to a row on one, the pointer or focus on its name). All seventeen at once was most of what opening Settings took
  const [drawn, setDrawn] = useState<ReadonlySet<string>>(() => new Set([active]));
  const drawnRef = useRef(drawn);
  drawnRef.current = drawn;
  /** Draw a page now, before the next line runs. */
  const draw = useCallback((id: string | undefined) => {
    if (id && !drawnRef.current.has(id)) flushSync(() => setDrawn((d) => (d.has(id) ? d : new Set([...d, id]))));
  }, []);
  /** Draw a page someone is about to open, in the background. */
  const drawSoon = useCallback((id: string | undefined) => {
    if (id && !drawnRef.current.has(id)) startTransition(() => setDrawn((d) => (d.has(id) ? d : new Set([...d, id]))));
  }, []);
  const [turning, setTurning] = useState<{ from: string; dir: Dir } | null>(null);
  const els = useRef(new Map<string, HTMLElement>());
  const bodies = useRef(new Map<string, HTMLElement>());
  const stage = useRef<HTMLDivElement>(null);
  const pull = useRef<Pull | null>(null);
  const nav = useRef<HTMLElement>(null);
  const groupOpen = useOpen(GROUP);
  // a search or a link opens what it leads to, which nobody asked to find open the next time
  useEffect(() => () => { opened = {}; }, []);
  /** Every page with something on it. */
  const shown = pages.filter((p) => present.includes(p.id));
  const current = shown.some((p) => p.id === active) ? active : shown[0]?.id ?? active;
  const cur = useRef(current);
  cur.current = current;
  const all = useRef(shown);
  all.current = shown;
  /** The pages in the list, which turning goes through: a closed group's are left out, but the one showing stays. */
  const listed = shown.filter((p) => groupOpen || !fold || p.group !== fold || p.id === current);
  const list = useRef(listed);
  list.current = listed;
  const moving = useRef(false);
  const hint = useSearchHint(field, query);
  // sent to one setting: that one has the light
  const sent = !!useRef(route.section).current;
  const showRef = useRef(onShow);
  showRef.current = onShow;
  useEffect(() => { setShownPage(name, current); showRef.current?.(current); drawSoon(current); }, [name, current, drawSoon]);
  useEffect(() => () => { setShownPage(name, null); showRef.current?.(null); }, [name]);
  const after = useRef<(() => void) | null>(null);
  /** When the page last scrolled, and when the last turn finished: a page counts as at its end once both are a moment ago. */
  const movedAt = useRef(0);
  const turnedAt = useRef(0);

  const neighbour = useCallback((dir: Dir) => {
    const l = list.current;
    const i = l.findIndex((p) => p.id === cur.current);
    return i < 0 ? undefined : l[i + dir]?.id;
  }, []);

  /** Slide to a page: from below when it comes after this one, from above when before. It shows at its top, at its
   *  end (`at: "bottom"`, coming back up), or with `row` in the middle. */
  const turn = useCallback((to: string, o: { dir?: Dir; at?: "top" | "bottom"; row?: Element | null; focus?: boolean; then?: () => void } = {}) => {
    const from = cur.current;
    const el = els.current.get(to);
    if (!el || to === from) return;
    // the page showing is the answer. What it loads (Storage measures for a while) shows its own wait there, puts no ring on
    // the name in the list and never holds back the next press on it
    pageOpened();
    draw(to);
    // a page pulled past its end leaves from where the pull left it, and the next one comes in without the pull
    const old = els.current.get(from);
    if (old) {
      old.style.translate = getComputedStyle(old).translate;
      pull.current?.stop();
    }
    // a page at rest isn't laid out (data-rest in paged.css), so this one is drawn now to be measured and put in place
    el.style.contentVisibility = "visible";
    const ids = all.current.map((p) => p.id);
    const dir = o.dir ?? (ids.indexOf(to) > ids.indexOf(from) ? 1 : -1);
    if (o.row) {
      // a row sits in the middle; a panel taller than the page starts at its top
      const r = o.row.getBoundingClientRect();
      const top = r.top - el.getBoundingClientRect().top + el.scrollTop;
      el.scrollTo({ top: top - Math.max(8, (el.clientHeight - r.height) / 2), behavior: "instant" });
    } else {
      el.scrollTo({ top: o.at === "bottom" ? el.scrollHeight : 0, behavior: "instant" });
    }
    lastPage.set(name, to);
    moving.current = true;
    after.current = () => {
      if (o.focus) el.querySelector<HTMLElement>(FOCUSABLE)?.focus({ preventScroll: true });
      o.then?.();
    };
    cur.current = to;
    setTurning({ from, dir });
    setActive(to);
  }, [name, draw]);

  const finish = useCallback(() => {
    if (!moving.current) return;
    moving.current = false;
    turnedAt.current = performance.now();
    for (const [id, p] of els.current) { p.style.translate = ""; if (id !== cur.current) p.style.contentVisibility = ""; }
    setTurning(null);
    const then = after.current;
    after.current = null;
    then?.();
  }, []);
  // the slide's own end is what finishes a turn; this is for when it never comes (a hidden window)
  useEffect(() => {
    if (!turning) return;
    const t = window.setTimeout(finish, 900);
    return () => window.clearTimeout(t);
  }, [turning, finish]);

  const reveal = useCallback((page: string, row: Element | null) => {
    const flash = () => {
      if (!row) return;
      row.classList.remove("pg-flash");
      void (row as HTMLElement).offsetWidth;
      row.classList.add("pg-flash");
    };
    if (page !== cur.current) { turn(page, { row, then: flash }); return; }
    const el = els.current.get(page);
    if (!el) return;
    if (row) scrollToElement(el, row, row.getBoundingClientRect().height > el.clientHeight ? "start" : "center", flash);
    else el.scrollTo({ top: 0, behavior: "smooth" });
  }, [turn]);

  // pages whose part renders nothing (or only an empty Advanced settings) stay out of the list, and come back when it
  // renders something
  useLayoutEffect(() => {
    const check = () => {
      for (const id of drawnRef.current) if (filled(bodies.current.get(id))) emptyPages.delete(id); else emptyPages.add(id);
      const next = pages.map((p) => p.id).filter((id) => !emptyPages.has(id));
      setPresent((was) => (was.length === next.length && was.every((x, i) => x === next[i]) ? was : next));
    };
    check();
    const mo = new MutationObserver(check);
    for (const b of bodies.current.values()) mo.observe(b, { childList: true });
    return () => mo.disconnect();
  }, [pages]);

  // the pages before and after this one, which scrolling on opens, are drawn once this one has settled, and so are the
  // ones that had nothing on them last time, in case they do now
  useEffect(() => {
    if (turning) return;
    const id = window.setTimeout(() => { drawSoon(neighbour(1)); drawSoon(neighbour(-1)); emptyPages.forEach(drawSoon); }, 700);
    return () => window.clearTimeout(id);
  }, [current, turning, drawSoon, neighbour]);

  // the page asked for left the list: settle on the one showing instead
  useEffect(() => { if (current !== active && !route.section) setActive(current); }, [current, active, route.section]);

  // the page and the search go with this step in the history. Back and Forward bring back what their step kept; a new
  // step (a link to a setting) starts with what shows, so going back to it later doesn't leave the page that came after
  useEffect(() => { keepOnPage(name, { page: current, query } satisfies Kept); }, [name, current, query]);
  const seenN = useRef(navN);
  useEffect(() => {
    if (seenN.current === navN) return;
    seenN.current = navN;
    const k = keptOnPage<Kept>(name);
    if (!k) { keepOnPage(name, { page: cur.current, query: queryRef.current } satisfies Kept); return; }
    setQuery(k.query);
    if (!all.current.some((p) => p.id === k.page)) return;
    const raf = requestAnimationFrame(() => turn(k.page));
    return () => cancelAnimationFrame(raf);
  }, [navN, name, turn]);

  // a page or a row from the route. A row whose list is still loading may not be there yet, so it waits a moment; a
  // row that still isn't drawn then shows its panel. The closed group and a closed Advanced settings on the way open
  // first (and stay open until Settings is left, as if opened by hand), and the scroll waits for what they show to be laid out.
  useEffect(() => {
    const id = route.section;
    if (!id) return;
    // a route (a result's Open button, the global search) leaves the search for the page it names
    setQuery("");
    const t0 = performance.now();
    let raf = 0, consumed = false;
    const step = () => {
      const isPage = pages.some((p) => p.id === id);
      const late = performance.now() - t0 >= 1000;
      draw(isPage ? id : fallback?.(id));
      let el = isPage ? null : document.getElementById(id);
      if (!el && !isPage && late) { const up = near?.(id); el = up ? document.getElementById(up) : null; }
      const page = isPage ? id : el?.closest<HTMLElement>("[data-page]")?.dataset.page;
      if ((!page || !all.current.some((p) => p.id === page)) && !late) { raf = requestAnimationFrame(step); return; }
      consumed = true;
      consumeRoute(["section"]);
      const to = page ?? fallback?.(id);
      if (!to || !all.current.some((p) => p.id === to)) return;
      if (fold && all.current.find((p) => p.id === to)?.group === fold) setOpen(GROUP, true);
      const more = !isPage && (under?.(id) || (!!el && !!closedMoreOver(el)));
      if (!more) { reveal(to, el); return; }
      setOpen(moreKey(to), true);
      const t1 = performance.now();
      const shows = () => {
        if (el && !el.getClientRects().length && performance.now() - t1 < 500) { raf = requestAnimationFrame(shows); return; }
        reveal(to, el);
      };
      raf = requestAnimationFrame(shows);
    };
    raf = requestAnimationFrame(step);
    // clearing the route re-runs this effect, so once it's cleared the wait for Advanced settings to open has to
    // outlive this cleanup, or the page would open them and never scroll down
    return () => { if (!consumed) cancelAnimationFrame(raf); };
  }, [route.section, pages, fallback, near, under, fold, reveal, draw]);

  // the screen opens with the focus in its search, so typing finds a setting at once. Not when a route names a part
  // to show (the effect above brings it into view), nor with a controller, where the focus stays in the page list
  useEffect(() => {
    if (route.section || document.documentElement.classList.contains("pad")) return;
    const raf = requestAnimationFrame(() => field.current?.querySelector("input")?.focus({ preventScroll: true }));
    return () => cancelAnimationFrame(raf);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // type to search: a printable key pressed outside a text field goes into the search, and the focus with it. Not
  // with a window or menu open, nor with Ctrl, Alt or the Windows key held. / and ? keep their own jobs (lib/keys.ts),
  // and Space still presses what has the focus
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || e.isComposing || e.key.length !== 1 || !e.key.trim() || e.key === "/" || e.key === "?") return;
      const input = field.current?.querySelector("input");
      if (!input || takesTyping(document.activeElement) || behindLayer(input) || document.querySelector(".ctx, .popover, .lightbox")) return;
      e.preventDefault();
      input.focus({ preventScroll: true });
      setQuery((q) => q + e.key);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // the wheel, and a controller's triggers and right stick (lib/gamepad.ts sends "padscroll"), turn the page at its ends
  useEffect(() => {
    const st = stage.current;
    if (!st) return;
    let last = 0;
    let lastDir: Dir = 1;
    let startedAtEdge = false;
    let speeds: number[] = [];
    // past the end the page bounces (pull.ts); reduced motion keeps it still but fills the hint
    const p = makePull(st, () => document.documentElement.dataset.motion === "reduced");
    pull.current = p;
    const letGo = () => p.letGo();
    /** The scroll is still going as fast as it was, not winding down. */
    const keepsUp = () => {
      if (speeds.length < 5) return true;
      const avg = (a: number[]) => a.reduce((x, y) => x + y, 0) / a.length;
      return avg(speeds.slice(-3)) >= avg(speeds.slice(0, 3)) * 0.85;
    };
    /** One push down or up. True when it turned the page or a turn is under way, so the scroll itself stops. `box` is
     *  where a wheel goes (lib/smoothScroll.ts wheelBox); without it, whatever under `target` can still scroll gets it. */
    const push = (target: EventTarget | null, dy: number, box?: Element | null): boolean => {
      const now = performance.now();
      const dir: Dir = dy > 0 ? 1 : -1;
      const gap = now - last;
      const fresh = gap > QUIET || dir !== lastDir;
      last = now;
      lastDir = dir;
      if (fresh) speeds = []; else { speeds.push(Math.abs(dy) / Math.max(gap, 4)); if (speeds.length > 12) speeds.shift(); }
      if (moving.current) return true;
      if (searchRef.current) { letGo(); return false; }
      const page = els.current.get(cur.current);
      const inner = page && (box === undefined ? innerScroll(target, page, dir) : !!box && box !== page && page.contains(box));
      if (!page || inner) { letGo(); startedAtEdge = false; return false; }
      const resting = now - Math.max(movedAt.current, turnedAt.current);
      // the room left before the end, counting a wheel glide still under way, so a notch that runs past the end goes
      // straight on into the bounce instead of stopping there
      const at = glideTarget(page, "y");
      const room = Math.max(0, dir > 0 ? page.scrollHeight - page.clientHeight - at : at);
      const edge = room <= 2;
      if (fresh) startedAtEdge = edge && resting > SETTLE;
      const over = Math.abs(dy) - (edge ? 0 : room);
      if (over <= 0) { letGo(); return false; }
      const to = neighbour(dir);
      // past the end the page bounces and its next page's name fills; the first and last pages only bounce. A
      // scroll that ran into the end holds short of turning until it has sat there a moment, and one winding down never
      // turns it
      const may = !!to && (startedAtEdge || (resting > DWELL && keepsUp()));
      if (!p.push(dir, over, may) || !to) return edge;
      startedAtEdge = false;
      turn(to, { dir, at: dir > 0 ? "top" : "bottom" });
      return true;
    };
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || e.metaKey || e.shiftKey || !e.deltaY || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
      const h = els.current.get(cur.current)?.clientHeight ?? 600;
      const dy = e.deltaMode === 1 ? e.deltaY * 40 : e.deltaMode === 2 ? e.deltaY * h : e.deltaY;
      if (push(e.target, dy, wheelBox(e))) e.preventDefault();
    };
    const onPad = (e: Event) => { if (push(e.target, (e as CustomEvent<number>).detail)) e.preventDefault(); };
    const onScroll = () => { movedAt.current = performance.now(); };
    st.addEventListener("wheel", onWheel, { passive: false });
    st.addEventListener("padscroll", onPad);
    st.addEventListener("scroll", onScroll, true);
    return () => {
      p.stop();
      pull.current = null;
      st.removeEventListener("wheel", onWheel);
      st.removeEventListener("padscroll", onPad);
      st.removeEventListener("scroll", onScroll, true);
    };
  }, [neighbour, turn]);

  // Page Down and Page Up scroll the page and turn it at its ends; with Ctrl they turn it straight away
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey || searchRef.current || (e.key !== "PageDown" && e.key !== "PageUp")) return;
      const t = e.target instanceof HTMLElement ? e.target : null;
      const inPage = !!t && !!stage.current?.contains(t);
      if (t && t !== document.body && !inPage && !nav.current?.contains(t)) return;
      const dir: Dir = e.key === "PageDown" ? 1 : -1;
      if (e.ctrlKey || e.metaKey) {
        const to = neighbour(dir);
        if (!to) return;
        e.preventDefault();
        turn(to, { dir, focus: inPage });
        return;
      }
      const page = els.current.get(cur.current);
      if (!page || e.shiftKey || isField(t) || (inPage && innerScroll(t, page, dir))) return;
      e.preventDefault();
      if (moving.current) return;
      if (!atEdge(page, dir)) { glide(page, "y", dir * page.clientHeight * 0.85); return; }
      const to = neighbour(dir);
      if (to) turn(to, { dir, at: dir > 0 ? "top" : "bottom", focus: inPage });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [neighbour, turn]);

  // arrow keys in the list go to the page above or below, and stop on the folded group's name on the way
  const navKey = (e: ReactKeyboardEvent) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const step = e.key === "ArrowDown" || e.key === "ArrowRight" ? 1 : e.key === "ArrowUp" || e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    const btns = [...(nav.current?.querySelectorAll<HTMLButtonElement>(".pg-nav-i, .pg-fold") ?? [])];
    const i = btns.indexOf(document.activeElement as HTMLButtonElement);
    if (i === 0 && step < 0) { e.preventDefault(); field.current?.querySelector("input")?.focus(); return; }
    const b = btns[i + step];
    if (i < 0 || !b) return;
    e.preventDefault();
    b.focus();
    if (!b.dataset.to) return;
    if (searching) setQuery("");
    turn(b.dataset.to);
  };

  /** A page picked in the list or from the search: the search clears and that page shows, with its group open. */
  const pick = (id: string) => {
    setQuery("");
    if (fold && !list.current.some((p) => p.id === id) && pages.find((p) => p.id === id)?.group === fold) setOpen(GROUP, true);
    turn(id);
  };
  /** Escape on an empty field leaves it for the page list, so the keys and controller carry on from there. */
  const fieldKey = (e: ReactKeyboardEvent) => {
    if (e.key !== "Escape" || query || !(e.target instanceof HTMLInputElement)) return;
    e.preventDefault();
    e.stopPropagation();
    (nav.current?.querySelector<HTMLElement>(".pg-nav-i.on") ?? nav.current?.querySelector<HTMLElement>(".pg-nav-i"))?.focus();
  };

  const groups: Array<[string, PageInfo[]]> = [];
  for (const p of shown) {
    const name = p.group ?? "";
    const g = groups.find((x) => x[0] === name);
    if (g) g[1].push(p); else groups.push([name, [p]]);
  }
  const onEnd = (e: AnimationEvent) => { if (e.target === e.currentTarget) finish(); };
  // the pages scrolling on past either end of this one goes to, named in the hints at its ends
  const at = listed.findIndex((p) => p.id === current);
  const next = at < 0 ? undefined : listed[at + 1];
  const prev = at < 0 ? undefined : listed[at - 1];

  return (
    <div className="pg">
      <div ref={field} className={`pg-search${sent ? "" : " flash"}${hint.fading ? " is-fading" : ""}`} onKeyDown={fieldKey}>
        <SearchField value={query} onChange={setQuery} placeholder={hint.word}
          title={t("Search settings (Ctrl+F or /). Typing anywhere on this page starts a search, and Esc clears it")}
          onDown={() => (searching ? found.current : els.current.get(current))?.querySelector<HTMLElement>(FOCUSABLE)?.focus()} />
      </div>
      <div className="pg-side">
        <nav ref={nav} className="pg-nav bar-quiet" aria-label={label} onKeyDown={navKey}>
          {groups.map(([g, ps]) => {
            const folds = !!fold && g === fold;
            const names = oxford(ps.map((p) => p.label), 12);
            return (
              <div key={g} className="pg-g" role={g ? "group" : undefined} aria-label={g || undefined}>
                {folds ? (
                  <button type="button" className={`pg-group pg-fold${groupOpen ? " open" : ""}`} aria-expanded={groupOpen}
                    title={groupOpen ? t("Hides {pages}", { pages: names }) : t("Shows {pages}", { pages: names })} onClick={() => setOpen(GROUP, !groupOpen)}>
                    <span>{g}</span><Icon name="down" />
                  </button>
                ) : g && <span className="pg-group" aria-hidden="true">{g}</span>}
                {ps.filter((p) => listed.includes(p)).map((p) => (
                  <button key={p.id} type="button" data-to={p.id} className={`pg-nav-i${p.id === current && !searching ? " on" : ""}`}
                    aria-current={p.id === current && !searching ? "page" : undefined} title={p.tip} onClick={() => pick(p.id)}
                    onPointerEnter={() => drawSoon(p.id)} onFocus={() => drawSoon(p.id)}>
                    <Icon name={p.icon} /><span>{p.label}</span>
                  </button>
                ))}
              </div>
            );
          })}
        </nav>
      </div>
      <div ref={stage} className="pg-stage">
        {pages.map((p) => {
          const on = p.id === current && !searching;
          const out = !on && !searching && turning?.from === p.id;
          const motion = turning && (on || out) ? (turning.dir > 0 ? " fwd" : " back") : "";
          return (
            <section key={p.id} data-page={p.id} aria-label={p.label} data-scroller={on ? "" : undefined} data-keep-scroll={on ? p.id : undefined}
              data-rest={p.id === current || out ? undefined : ""}
              ref={(el) => { if (el) els.current.set(p.id, el); else els.current.delete(p.id); }}
              className={`pg-page${on ? " on" : ""}${out ? " out" : ""}${motion}`}
              inert={!on} aria-hidden={on ? undefined : true} onAnimationEnd={on ? onEnd : undefined}>
              <div className="pg-body" ref={(el) => { if (el) bodies.current.set(p.id, el); else bodies.current.delete(p.id); }}>
                {drawn.has(p.id) || p.id === current ? children[p.id] : null}
              </div>
              {/* the end of the page: room under the last panel, and what scrolling on opens, which fills as you pull */}
              <div className="pg-end">
                {on && next && (
                  <button type="button" className="pg-next" onClick={() => turn(next.id, { dir: 1, focus: true })}
                    title={t("Opens {page}. Ctrl+Page Down does it too", { page: next.label })}>
                    <span>{next.label}</span><Icon name="down" />
                    <i className="pg-next-bar" aria-hidden="true" />
                  </button>
                )}
              </div>
            </section>
          );
        })}
        {/* above the page, shown only while it's pulled down past its top */}
        {prev && !searching && (
          <div className="pg-prev" aria-hidden="true"><Icon name="up" /><span>{prev.label}</span></div>
        )}
        {/* after the pages, so a route's lookup by id finds the page's copy of a panel, not this one */}
        {searching && (
          <section ref={found} className="pg-page on pg-results" aria-label={t("Search results")} data-scroller="" data-keep-scroll="search">
            <SearchResults query={query} shown={shown.map((p) => p.id)} onPick={pick} />
          </section>
        )}
      </div>
    </div>
  );
}
