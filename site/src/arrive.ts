import { holdBack, moving } from "./scroll";

/** Watches what comes into view, like an IntersectionObserver, but leaves out what a link inside the page flies past
 *  (html.gliding, scroll.ts): it looks again once the page has landed. With `landed` it leaves out every move of the
 *  page: for work that would make one stutter. */
export function watch(els: Iterable<Element>, see: (e: IntersectionObserverEntry, stop: () => void) => void, { landed = false, ...options }: IntersectionObserverInit & { landed?: boolean } = {}): () => void {
  const watched = new Set(els);
  let missed = false;
  const io = new IntersectionObserver((es) => {
    if (landed ? moving() : document.documentElement.classList.contains("gliding")) { missed = true; return; }
    for (const e of es) see(e, () => { watched.delete(e.target); io.unobserve(e.target); });
  }, options);
  const look = () => watched.forEach((el) => io.observe(el));
  const again = () => { if (missed) { missed = false; io.disconnect(); look(); } };
  look();
  addEventListener("landed", again);
  return () => { io.disconnect(); removeEventListener("landed", again); };
}

/** Lets something in: its parts rise, drop and pop into place (".in" in styles.css). Says "arrived" once they all have. */
export function arrive(el: Element, after = 2400) {
  el.classList.add("in");
  setTimeout(() => el.dispatchEvent(new Event("arrived")), after);
}

/** Calls `go` once, when the screen `el` is on begins to come in: with its first pixel where the page moves itself, else when a
 *  good part of `el` can be seen. For somebody racing past it waits until the page rests there. */
export function onArrival(el: HTMLElement, go: () => void): () => void {
  const steered = document.documentElement.classList.contains("steered");
  let here = false, id = 0;
  const look = () => {
    clearTimeout(id);
    if (!here) return;
    const wait = holdBack(el.closest(".screen"));
    if (wait) id = window.setTimeout(look, wait); else { io.disconnect(); go(); }
  };
  const io = new IntersectionObserver((es) => { here = es.at(-1)!.isIntersecting; look(); }, steered ? { rootMargin: "-1px 0px" } : { threshold: 0.35 });
  io.observe(steered ? el.closest(".screen") ?? el : el);
  return () => { clearTimeout(id); io.disconnect(); };
}

/** Every [data-reveal] arrives the first time a good part of it is on screen, except what comes in as the page opens. */
export const arriveOnSight = () => watch(document.querySelectorAll('[data-reveal]:not(.in, [data-reveal="opening"])'),
  (e, stop) => { if (e.isIntersecting) { stop(); arrive(e.target); } }, { threshold: 0.12 });
