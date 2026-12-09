// The page's scroll and the floaty feel of what's on it, as one piece of physics in one frame loop.
//
// On windows big enough to show a whole screen, the page moves itself. A wheel notch, a touchpad swipe or a key sends
// it to the next screen; below the screens (the ordinary page) the wheel moves it freely. It moves like a motor with a
// brake: it speeds up towards a top speed but never goes faster than it can stop from in time, so it brakes steadily
// into place and the brake catches it on the line.
//
// Each layer of a screen (headlines, videos, the cards on the videos) is a mass tied to its place by a spring. Drag
// against the window holds it back while the page moves, so it trails by more the faster the page goes, and it feels
// a little of the page's push and pull. When the page stops, its own momentum carries it a little past its place and
// the spring brings it back. Because this code moves the page, it knows the page's speed every frame, so the layers
// react during the move rather than after it. (Left to the browser, a wheel can jump a whole screen in one frame.)
//
// Elsewhere (small windows, reduced motion with effects off) the browser scrolls and snaps as usual, and the layers
// follow the speed they see. Writes --f1, --f2 and --f3 (pixels) on <html>; elements use them in `translate`.

// px/s, px/s², and how quickly the page answers a change in the speed it wants (seconds)
const PAGE = { top: 3200, brake: 11000, response: 0.04 };
// k: spring stiffness. zeta: damping ratio (under 1 overshoots). pull: drag from the page's speed (per second).
// inertia: how much of the page's push and pull it feels. max: a soft cap on how far it can hang back, in pixels.
const LAYERS = [
  { k: 200, zeta: 0.35, pull: 1.77, inertia: 0, max: 50 }, // headlines and their lines
  { k: 150, zeta: 0.4, pull: 2.7, inertia: 0.1, max: 100 }, // videos and pictures
  { k: 120, zeta: 0.45, pull: 3.23, inertia: 0.2, max: 150 }, // the cards on the videos
];

const root = document.documentElement;
const reduced = () => { try { return matchMedia("(prefers-reduced-motion: reduce)").matches; } catch { return false; } };
// the page moves itself only where each screen fills the window (the same size the CSS snaps at) and there's a mouse
// or touchpad; on a tablet the finger drags the page and the browser's own snapping stays
const fits = () => matchMedia("(min-width: 900px) and (min-height: 600px) and (pointer: fine)").matches;
const maxY = () => root.scrollHeight - innerHeight;
// where each screen starts, and last where the ordinary page starts
const stops = () => [...document.querySelectorAll(".screen, .rest")].map((el) => Math.round(el.getBoundingClientRect().top + scrollY));

let started = false, steer = false, floating = false;
let y = 0, v = 0, goal: number | null = null, written = -1;
let lastT = 0, frame = 0, lastY = 0, seenV = 0, prevV = 0;
const x = LAYERS.map(() => 0), xv = LAYERS.map(() => 0);
let swipe = 0, swipeLock = false, swipeTimer = 0;

function wake() {
  if (frame) return;
  lastT = performance.now() - 16;
  frame = requestAnimationFrame(tick);
}

function moveTo(to: number) {
  to = Math.max(0, Math.min(maxY(), to));
  if (goal === null) { y = scrollY; v = 0; }
  goal = to;
  wake();
}

// Below the screens the page scrolls freely; from its top, going up goes back to the last screen.
function inScreens(from: number, dir: number) {
  const rest = stops().at(-1) ?? Infinity;
  return from < rest - 2 || (dir < 0 && from <= rest + 2);
}
function nextScreen(dir: number) {
  const from = goal ?? scrollY, s = stops();
  const to = dir > 0 ? s.find((p) => p > from + 2) : [...s].reverse().find((p) => p < from - 2);
  moveTo(to ?? (dir > 0 ? maxY() : 0));
}
function freeBy(dy: number) {
  const from = goal ?? scrollY;
  moveTo(Math.max(stops().at(-1) ?? 0, from + dy));
}

// a box inside the page that can still scroll that way gets the wheel itself
function scrollsInside(el: Element | null, dy: number) {
  for (let n = el; n && n !== document.body && n !== root; n = n.parentElement) {
    if (!/(auto|scroll)/.test(getComputedStyle(n).overflowY)) continue;
    if (dy > 0 ? n.scrollTop + n.clientHeight < n.scrollHeight - 1 : n.scrollTop > 0) return true;
  }
  return false;
}

function onWheel(e: WheelEvent) {
  if (!steer || e.ctrlKey || e.shiftKey || e.defaultPrevented || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
  if (scrollsInside(e.target as Element, e.deltaY)) return;
  e.preventDefault();
  const dy = e.deltaY * (e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? innerHeight : 1);
  const dir = Math.sign(dy);
  if (!dir) return;
  if (!inScreens(goal ?? scrollY, dir)) { freeBy(dy); return; }
  // A mouse wheel moves a screen per notch. A touchpad sends a stream of small steps and keeps sending them while its
  // momentum runs on, so it moves one screen per swipe and waits for the stream to stop.
  if (e.deltaMode !== 0 || Math.abs(dy) >= 50) { nextScreen(dir); return; }
  clearTimeout(swipeTimer);
  swipeTimer = window.setTimeout(() => { swipe = 0; swipeLock = false; }, 160);
  if (swipeLock) return;
  swipe += dy;
  if (Math.abs(swipe) > 40) { swipeLock = true; nextScreen(dir); }
}

function onKey(e: KeyboardEvent) {
  if (!steer || e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
  const t = e.target as Element;
  if (t.closest?.("input, textarea, select, [contenteditable]")) return;
  let dir = 0, free = 0;
  switch (e.key) {
    case "ArrowDown": dir = 1; free = 80; break;
    case "ArrowUp": dir = -1; free = 80; break;
    case "PageDown": dir = 1; free = innerHeight * 0.85; break;
    case "PageUp": dir = -1; free = innerHeight * 0.85; break;
    case " ": if (t.closest?.("button, summary")) return; dir = e.shiftKey ? -1 : 1; free = innerHeight * 0.85; break;
    case "Home": e.preventDefault(); moveTo(0); return;
    case "End": e.preventDefault(); moveTo(maxY()); return;
    default: return;
  }
  e.preventDefault();
  if (inScreens(goal ?? scrollY, dir)) nextScreen(dir); else freeBy(dir * free);
}

function onScroll() {
  // something else moved the page mid-move (the scrollbar, find in page): it wins
  if (goal !== null && Math.abs(scrollY - written) > 2) { goal = null; v = 0; root.classList.remove("gliding"); }
  wake();
}
// A scroll the page didn't make (the scrollbar, find in page, Tab to something off screen) can end between two
// screens: it settles onto the nearer one.
function settle() {
  if (!steer || goal !== null) return;
  const s = stops(), now = scrollY;
  if (!s.length || now >= (s.at(-1) ?? 0) - 2) return;
  const near = s.reduce((a, b) => (Math.abs(b - now) < Math.abs(a - now) ? b : a));
  if (Math.abs(near - now) > 2) moveTo(near);
}
let settleTimer = 0;
const onScrollEnd = () => settle();
const onScrollQuiet = () => { clearTimeout(settleTimer); settleTimer = window.setTimeout(settle, 180); };
const onResize = () => {
  steer = started && fits();
  root.classList.toggle("steered", steer);
  settle();
};

function tick(now: number) {
  frame = 0;
  const dt = Math.min(1 / 30, Math.max(1 / 240, (now - lastT) / 1000));
  lastT = now;
  let pv: number;
  if (goal !== null) {
    for (let n = 0, h = dt / 4; n < 4; n++) {
      const d = goal - y;
      const want = Math.sign(d) * Math.min(PAGE.top, Math.sqrt(2 * PAGE.brake * Math.abs(d)));
      v += ((want - v) / PAGE.response) * h;
      const ny = y + v * h;
      // the brake catches it on the line, so it stops there instead of creeping up to it or passing it
      if ((goal - y) * (goal - ny) <= 0) { y = goal; v = 0; break; }
      y = ny;
    }
    written = y;
    scrollTo(0, y);
    if (y === goal) { goal = null; root.classList.remove("gliding"); }
    pv = v;
  } else {
    // the browser moved the page: follow the speed it went at, smoothed over a few frames
    seenV += ((scrollY - lastY) / dt - seenV) * (1 - Math.exp(-dt / 0.03));
    pv = seenV;
  }
  lastY = scrollY;
  const pa = (pv - prevV) / dt;
  prevV = pv;
  let busy = goal !== null || Math.abs(pv) > 5;
  if (floating) {
    LAYERS.forEach(({ k, zeta, pull, inertia, max }, i) => {
      const c = 2 * zeta * Math.sqrt(k);
      for (let n = 0, h = dt / 4; n < 4; n++) {
        xv[i] += (-k * x[i] - c * xv[i] + pull * pv + inertia * pa) * h;
        x[i] += xv[i] * h;
      }
      if (Math.abs(x[i]) > 0.05 || Math.abs(xv[i]) > 1) busy = true;
      // scrolling down carries the page up, so a layer that hangs back shows a little lower
      root.style.setProperty(`--f${i + 1}`, `${(max * Math.tanh(x[i] / max)).toFixed(2)}px`);
    });
  }
  if (busy) frame = requestAnimationFrame(tick);
  else {
    seenV = prevV = 0;
    LAYERS.forEach((_, i) => { x[i] = xv[i] = 0; if (floating) root.style.setProperty(`--f${i + 1}`, "0px"); });
  }
}

// A refresh (or Back) opens on the screen you were on, or at your place below the screens; any other visit opens at
// the top. For a moment after the page loads nothing else may move it (a browser, or a page that shows this one in a
// frame, can try to put back an older place), until you scroll, press a key, click or touch.
const PLACE = "gachamod-site-place";
type Place = { screen: number } | { below: number };
function readPlace(): Place | null {
  try {
    const nav = performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined;
    if (nav?.type !== "reload" && nav?.type !== "back_forward") return null;
    const v = JSON.parse(sessionStorage.getItem(PLACE) ?? "null");
    if (v && typeof v.screen === "number") return { screen: v.screen };
    if (v && typeof v.below === "number") return { below: v.below };
  } catch { /* nowhere to keep it: start at the top */ }
  return null;
}
const place = readPlace();
// whether this visit opens somewhere below the top (the logo's pour only plays at the top)
export const opensBelow = !!place && !("screen" in place && place.screen === 0);

function savePlace() {
  try {
    const s = stops(), at = goal ?? scrollY, rest = s.at(-1) ?? 0;
    const p: Place = s.length && at >= rest - 2 ? { below: Math.round(at - rest) }
      : { screen: s.reduce((best, top, i) => (Math.abs(top - at) < Math.abs(s[best] - at) ? i : best), 0) };
    sessionStorage.setItem(PLACE, JSON.stringify(p));
  } catch { /* nowhere to keep it */ }
}

export function keepPlace(): () => void {
  const where = () => {
    if (!place) return 0;
    const s = stops();
    if ("below" in place) return Math.min(maxY(), (s.at(-1) ?? 0) + place.below);
    return Math.min(maxY(), s[Math.min(place.screen, s.length - 1)] ?? 0);
  };
  const inputs = ["wheel", "keydown", "pointerdown", "touchstart"];
  const until = performance.now() + 1500;
  let id = 0;
  const hold = () => {
    const to = where();
    // put back, without the floating layers reading it as a fast scroll
    if (Math.abs(scrollY - to) > 1) { scrollTo(0, to); lastY = scrollY; }
    id = performance.now() < until ? requestAnimationFrame(hold) : 0;
  };
  const release = () => {
    cancelAnimationFrame(id);
    inputs.forEach((t) => removeEventListener(t, release, true));
  };
  inputs.forEach((t) => addEventListener(t, release, { capture: true, passive: true }));
  addEventListener("pagehide", savePlace);
  hold();
  return () => { release(); removeEventListener("pagehide", savePlace); };
}

// For in-page links: moves to a part of the page the same way. Native snapping is off while it moves.
export function glideTo(el: Element) {
  const top = el.getBoundingClientRect().top + scrollY - (el.matches(".screen, .rest") ? 0 : 96);
  if (reduced()) { scrollTo(0, top); return; }
  root.classList.add("gliding");
  moveTo(top);
}

// Turns on the page moving itself and the floating layers (the nav's effects switch turns both off).
export function startScroll(): () => void {
  if (reduced()) return () => {};
  started = floating = true;
  lastY = scrollY;
  onResize();
  addEventListener("wheel", onWheel, { passive: false });
  addEventListener("keydown", onKey);
  addEventListener("scroll", onScroll, { passive: true });
  const ends = "onscrollend" in window;
  addEventListener(ends ? "scrollend" : "scroll", ends ? onScrollEnd : onScrollQuiet, { passive: true });
  addEventListener("resize", onResize);
  return () => {
    started = floating = steer = false;
    root.classList.remove("steered");
    removeEventListener("wheel", onWheel);
    removeEventListener("keydown", onKey);
    removeEventListener("scroll", onScroll);
    removeEventListener(ends ? "scrollend" : "scroll", ends ? onScrollEnd : onScrollQuiet);
    removeEventListener("resize", onResize);
    LAYERS.forEach((_, i) => { x[i] = xv[i] = 0; root.style.removeProperty(`--f${i + 1}`); });
  };
}
