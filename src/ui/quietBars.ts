// The scrollbar of a list that stands beside the page it belongs to: Settings' pages, the characters in Mods, the
// sidebar's profiles, a docked details pane, the in-game menu's characters. Such a list (.bar-quiet, base.css) has no
// bar of its own, so its rows use the whole width and never move. Instead one thin bar comes while such a list scrolls or
// the pointer is at its end, and goes a moment after. Never just because the pointer is on a row: it would lie over the
// row that is picked. `--bar-out` moves it out beside the rows, where the page leaves room (Settings' pages). It is
// dragged like any other and grows under the pointer.
// Owner: SHELL area.
const QUIET = ".bar-quiet, .is-docked > .drawer-b";
/** How long it stays after a scroll by the keys, a controller or the wheel elsewhere. */
const STAY_MS = 900;
const LEAST = 36, PAD = 3;
/** How near the end of the list the pointer has to be, in pixels. */
const EDGE = 16;

export function installQuietBars(): () => void {
  const bar = document.createElement("div");
  bar.className = "quiet-bar";
  bar.setAttribute("aria-hidden", "true");
  let list: HTMLElement | null = null;
  /** The list the pointer is on, with or without its bar. */
  let inside: HTMLElement | null = null;
  let out = 0;
  let pointed = false, timer = 0;
  let drag: { y: number; top: number } | null = null;

  const quietOf = (t: EventTarget | null) => {
    const el = t instanceof Element ? t.closest<HTMLElement>(QUIET) : null;
    return el && el.scrollHeight - el.clientHeight > 1 && getComputedStyle(el).overflowY !== "hidden" ? el : null;
  };
  /** Where it goes: the track inside the list's box, and how much of it the thumb takes. */
  const measure = (el: HTMLElement) => {
    const r = el.getBoundingClientRect(), track = r.height - PAD * 2;
    const h = Math.max(LEAST, track * (el.clientHeight / el.scrollHeight));
    return { r, room: track - h, h, max: el.scrollHeight - el.clientHeight };
  };
  const place = () => {
    if (!list) return;
    if (!list.isConnected || list.scrollHeight - list.clientHeight <= 1) { hide(); return; }
    const m = measure(list);
    bar.style.height = `${m.h}px`;
    bar.style.transform = `translate(${m.r.right + out}px, ${m.r.top + PAD + m.room * (list.scrollTop / m.max)}px) translateX(-100%)`;
  };
  const show = (el: HTMLElement) => {
    if (list !== el) {
      list = el;
      const cs = getComputedStyle(el);
      for (const k of ["--scroll", "--scroll-on", "--scroll-press"]) bar.style.setProperty(k, cs.getPropertyValue(k));
      out = parseFloat(cs.getPropertyValue("--bar-out")) || 0;
      document.body.appendChild(bar);
      void bar.offsetWidth;
    }
    place();
    bar.classList.add("on");
  };
  const hide = () => { clearTimeout(timer); list = null; drag = null; bar.classList.remove("on", "held"); };
  const later = () => { clearTimeout(timer); timer = window.setTimeout(() => { if (!pointed && !drag) hide(); }, STAY_MS); };

  const near = (e: MouseEvent) => {
    if (drag || !inside) return;
    const at = e.clientX >= inside.getBoundingClientRect().right - EDGE;
    if (at === pointed) return;
    pointed = at;
    if (at) { clearTimeout(timer); show(inside); } else later();
  };
  const enter = (el: HTMLElement | null) => {
    if (el === inside) return;
    inside?.removeEventListener("mousemove", near);
    inside = el;
    pointed = false;
    el?.addEventListener("mousemove", near, { passive: true });
    if (list && list !== el) hide();
  };
  const over = (e: Event) => { if (!drag && e.target !== bar) enter(quietOf(e.target)); };
  const onBar = () => { pointed = true; clearTimeout(timer); };
  const offBar = () => { pointed = false; later(); };
  const scrolled = (e: Event) => {
    const el = e.target;
    if (el === list) { place(); if (!pointed) later(); return; }
    // the page moved under it
    if (list && el instanceof Element && el.contains(list)) { place(); return; }
    if (!drag && el instanceof HTMLElement && el.matches(QUIET) && quietOf(el)) { show(el); later(); }
  };
  const down = (e: PointerEvent) => {
    if (e.button !== 0 || !list) return;
    e.preventDefault();
    e.stopPropagation();
    drag = { y: e.clientY, top: list.scrollTop };
    bar.setPointerCapture(e.pointerId);
    bar.classList.add("held");
  };
  const moved = (e: PointerEvent) => {
    if (!drag || !list) return;
    const m = measure(list);
    if (m.room > 0) list.scrollTo({ top: drag.top + ((e.clientY - drag.y) / m.room) * m.max, behavior: "instant" });
  };
  const up = () => { drag = null; bar.classList.remove("held"); later(); };
  // it lies over the list, so the wheel on it is the list's
  const wheel = (e: WheelEvent) => { if (list) { e.preventDefault(); e.stopPropagation(); list.scrollBy({ top: e.deltaMode === 1 ? e.deltaY * 40 : e.deltaY, behavior: "instant" }); } };
  const gone = () => { enter(null); pointed = false; if (!drag) hide(); };

  bar.addEventListener("mouseenter", onBar);
  bar.addEventListener("mouseleave", offBar);
  bar.addEventListener("pointerdown", down);
  bar.addEventListener("pointermove", moved);
  bar.addEventListener("pointerup", up);
  bar.addEventListener("pointercancel", up);
  bar.addEventListener("wheel", wheel, { passive: false });
  document.addEventListener("mouseover", over);
  document.documentElement.addEventListener("mouseleave", gone);
  window.addEventListener("scroll", scrolled, { capture: true, passive: true });
  window.addEventListener("resize", place);
  return () => {
    enter(null);
    hide();
    bar.remove();
    document.removeEventListener("mouseover", over);
    document.documentElement.removeEventListener("mouseleave", gone);
    window.removeEventListener("scroll", scrolled, { capture: true });
    window.removeEventListener("resize", place);
  };
}
