// A picture that loads before it scrolls into view. One observer watches every picture with a lead of three screens
// up and down; a queue then starts the loads closest to the screen first, up to three screens ahead in the way the
// page last scrolled and one screen behind it. Pictures on screen start at once; the others share a limit of loads at
// a time, so the next screen never waits behind pictures far below it. A load still running when its picture leaves
// the lead is cancelled, and starts again if it comes back. A hidden page (display: none) asks for nothing.
//
// Cards with `content-visibility: auto` don't lay out their insides while far away, so the observer watches the card
// rather than the picture in it. The lead is a scroll margin as well as a root margin: pictures sit inside scrolling
// boxes (.view, sideways strips), and a root margin only grows the window's edge, which those boxes clip. A picture
// shown once shows at once after that, so a list that re-renders doesn't blink, and a picture whose address changes
// keeps the old one up until the new one starts loading. What GameBanana's image host allows: docs/research.md,
// "Images". Owner: KIT area.
import { useEffect, useRef, useState, type ComponentProps } from "react";

/** Screens ahead of the scroll that pictures load. One behind the scroll counts three times as far. */
const AHEAD = 3;
/** Loads at a time for pictures off screen (soft) and for all of them (hard). GameBanana's image host serves 100 at
 *  once on one connection; local files come through the app's asset protocol. */
const LIMITS = { web: { soft: 24, hard: 64 }, local: { soft: 16, hard: 48 } } as const;
type Kind = keyof typeof LIMITS;

interface Box { el: Element; near: boolean; jobs: Set<Job> }
interface Job {
  kind: Kind;
  box: Box;
  running: boolean;
  /** Set the picture's address. `width`: the watched box's width in device pixels, 0 when unknown. */
  start: (width: number) => void;
  cancel: () => void;
}

const boxes = new Map<Element, Box>();
const waiting = new Set<Job>();
const running: Record<Kind, number> = { web: 0, local: 0 };
let io: IntersectionObserver | null = null;
/** The way the page last scrolled: 1 down or right, -1 up or left. */
const dir = { x: 1, y: 1 };
const scrolled = new WeakMap<Element, { x: number; y: number }>();
let pumping = false;

function kindOf(url: string): Kind | null {
  if (/^(data|blob):/i.test(url)) return null;
  return /^(asset:|https?:\/\/asset\.localhost\/)/i.test(url) ? "local" : "web";
}

/** The card the picture sits in when the card has `content-visibility: auto`, or else the picture. */
function boxOf(img: Element): Element {
  let p = img.parentElement;
  for (let i = 0; p && i < 4; i++, p = p.parentElement) {
    if (getComputedStyle(p).getPropertyValue("content-visibility") === "auto") return p;
  }
  return img;
}

/** How many screens a box is from the screen along one axis. Behind the way the page scrolls counts three times. */
function away(start: number, end: number, size: number, d: number): number {
  const after = start >= size ? (start - size) / size : 0, before = end <= 0 ? -end / size : 0;
  return d > 0 ? after + before * 3 : before + after * 3;
}

/** Start the waiting loads that are close enough, closest first, as far as the limits allow. */
function pump() {
  if (pumping) return;
  pumping = true;
  queueMicrotask(() => {
    pumping = false;
    if (!waiting.size) return;
    const vh = window.innerHeight || 1, vw = window.innerWidth || 1, dpr = window.devicePixelRatio || 1;
    const seen = new Map<Element, { d: number; w: number }>();
    const list: { d: number; w: number; j: Job }[] = [];
    for (const j of waiting) {
      const el = j.box.el;
      let m = seen.get(el);
      if (!m) {
        if (!el.getClientRects().length) m = { d: Infinity, w: 0 };
        else {
          const r = el.getBoundingClientRect();
          m = { d: Math.max(away(r.top, r.bottom, vh, dir.y), away(r.left, r.right, vw, dir.x)), w: Math.round(r.width * dpr) };
        }
        seen.set(el, m);
      }
      if (m.d <= AHEAD) list.push({ ...m, j });
    }
    list.sort((a, b) => a.d - b.d);
    for (const { d, w, j } of list) {
      const n = running[j.kind], lim = LIMITS[j.kind];
      if (n >= lim.hard || (d > 0 && n >= lim.soft)) continue;
      waiting.delete(j);
      j.running = true;
      running[j.kind] = n + 1;
      j.start(w);
    }
  });
}

function stop(j: Job) {
  if (!j.running) return;
  j.running = false;
  running[j.kind]--;
  pump();
}

let pumpedAt = 0;

/** Note which way each box scrolls; turning round starts what is now ahead. While scrolling, the queue is sorted
 *  again every 100 ms, so a picture that reaches the screen while the limit is full starts at once. */
function onScroll(e: Event) {
  const el = e.target instanceof Element ? e.target : document.scrollingElement;
  if (!el) return;
  const at = { x: el.scrollLeft, y: el.scrollTop }, was = scrolled.get(el);
  scrolled.set(el, at);
  if (!was) return;
  const dx = Math.sign(at.x - was.x), dy = Math.sign(at.y - was.y);
  const turned = (dx && dx !== dir.x) || (dy && dy !== dir.y);
  if (dx) dir.x = dx;
  if (dy) dir.y = dy;
  const now = performance.now();
  if (waiting.size && (turned || now - pumpedAt > 100)) { pumpedAt = now; pump(); }
}

function observer(): IntersectionObserver {
  if (io) return io;
  io = new IntersectionObserver((entries) => {
    for (const e of entries) {
      const b = boxes.get(e.target);
      if (!b) continue;
      b.near = e.isIntersecting;
      for (const j of b.jobs) {
        if (b.near) { if (!j.running) waiting.add(j); }
        else { waiting.delete(j); if (j.running) { stop(j); j.cancel(); } }
      }
    }
    pump();
  }, { rootMargin: `${AHEAD * 100}% 50%`, scrollMargin: `${AHEAD * 100}% 100%` } as IntersectionObserverInit & { scrollMargin?: string });
  document.addEventListener("scroll", onScroll, { capture: true, passive: true });
  return io;
}

/** Watch a picture until `start` has been called and the returned function ends it. */
function watch(img: HTMLImageElement, kind: Kind, start: Job["start"], cancel: () => void): () => void {
  if (typeof IntersectionObserver === "undefined") { start(0); return () => {}; }
  const obs = observer();
  const el = boxOf(img);
  const box = boxes.get(el) ?? { el, near: false, jobs: new Set<Job>() };
  if (!boxes.has(el)) { boxes.set(el, box); obs.observe(el); }
  const j: Job = { kind, box, running: false, start, cancel };
  box.jobs.add(j);
  // a box watched already won't be reported again until it moves, so a new picture in it goes by what's known
  if (box.near) { waiting.add(j); pump(); }
  let ended = false;
  return () => {
    if (ended) return;
    ended = true;
    waiting.delete(j);
    stop(j);
    box.jobs.delete(j);
    if (!box.jobs.size && boxes.get(el) === box) { boxes.delete(el); io?.unobserve(el); }
  };
}

/** A picture that arrives before it's on screen is decoded now, off the main thread, so it shows without a blank
 *  frame. Big ones are left to the browser. */
function decodeAhead(img: HTMLImageElement) {
  if (img.naturalWidth * img.naturalHeight <= 2_500_000) img.decode().catch(() => {});
}

/** Addresses of pictures that have loaded, by the `src` they were asked for (srcFor may have picked another). */
const loaded = new Map<string, string>();

export function LazyImg({ src, srcFor, ref: outer, onLoad, onError, ...rest }: ComponentProps<"img"> & {
  /** Picks the address when the picture is about to load, from the width of its card (or of the picture) in device
   *  pixels: for pictures that come in several sizes. `src` is used when it gives nothing. */
  srcFor?: (width: number) => string | undefined;
}) {
  const own = useRef<HTMLImageElement | null>(null);
  const pick = useRef(srcFor);
  pick.current = srcFor;
  const [url, setUrl] = useState(() => (src ? loaded.get(src) : undefined));
  // the load under way: what it was asked for, the address it got, and how to stop watching
  const busy = useRef<{ src: string; url: string; end: () => void } | null>(null);
  useEffect(() => {
    if (!src) { setUrl(undefined); return; }
    const known = loaded.get(src);
    if (known) { setUrl(known); return; }
    const kind = kindOf(src);
    // data: and blob: pictures are here already
    if (!kind) { setUrl(src); return; }
    const el = own.current;
    if (!el) return;
    let end = () => {};
    end = watch(el, kind, (width) => {
      const u = (width > 0 && pick.current?.(width)) || src;
      busy.current = { src, url: u, end: () => end() };
      setUrl(u);
    }, () => { busy.current = null; setUrl(undefined); });
    return () => { if (busy.current?.src === src) busy.current = null; end(); };
  }, [src]);
  const settle = (ok: boolean, img: HTMLImageElement) => {
    const b = busy.current;
    if (!b) return;
    busy.current = null;
    if (ok) { loaded.set(b.src, b.url); decodeAhead(img); }
    b.end();
  };
  const setRef = (el: HTMLImageElement | null) => {
    own.current = el;
    if (typeof outer === "function") outer(el);
    else if (outer) outer.current = el;
  };
  return <img ref={setRef} {...rest} src={url}
    onLoad={(e) => { settle(true, e.currentTarget); onLoad?.(e); }}
    onError={(e) => { settle(false, e.currentTarget); onError?.(e); }} />;
}
