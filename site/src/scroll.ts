import { gestures } from "./gesture";
import { sketchUnless, streak } from "./streaks";

// The page's scroll and the floaty feel of what's on it, as one piece of physics in one frame loop.
//
// On windows big enough to show a whole screen, the page moves itself, and always onto one. One notch of a wheel goes to the next
// screen. While the wheel keeps turning, the page keeps going at one even speed, without a stop, and lands on the next screen once it
// doesn't (the owner's rule: "1 tick of my mouse should move on to the next element, and scrolling continuously should move
// continuously"). A key does the same. Fingers on a touchpad move it as they go, a swipe by one screen at most, and when they rest it
// settles: on the next screen if it was moved far enough, else back where it was. Below the screens, on the ordinary page at the end,
// all of them move it freely. However hard somebody spins, only so many screens pass in a second: more of them, bright and dark, would
// flicker, which can set off a seizure.
//
// On its own ways it moves like a motor with a brake: it speeds up towards a top speed but never goes faster than it can stop from
// in time, so it brakes steadily into place and the brake catches it on the line. A link to a far part of the page races there,
// and only then it's seen as streaks (streaks.ts), because ten screens in half a second would flicker worst.
//
// Each layer of a screen (data-float: 1 words, 2 pictures, 3 what sits on them) is a mass tied to its place by a spring.
// Drag against the window holds it back while the page moves, so it trails by more the faster the page goes, and it feels
// a little of the page's push and pull. When the page stops, its own momentum carries it a little past its place and the
// spring brings it back. Because this code moves the page, it knows the page's speed every frame, so the layers react
// during the move rather than after it. (Left to the browser, a wheel can jump a whole screen in one frame.)
//
// Elsewhere (touch, small windows) the browser scrolls and snaps, and the layers follow the speed they see.

// px/s, px/s², and how quickly the page answers a change in the speed it wants (seconds)
const PAGE = { top: 3200, brake: 11000, response: 0.04 };
// The wheel. next: a notch adds another screen once the page has at most this share of a window left to go, so a flick of several in
// a moment is one or two screens and not ten, and a wheel that keeps turning never lets the page brake. soft: how much gentler than
// a key's way it brakes. free: how far a notch moves the ordinary page at the end, as a share of the window. follow, pad: how quickly
// the page is where the wheel or the fingers want it (1/s). rest: ms without them until it settles. enough: the share of a window a
// swipe has to have moved it for the next screen. again: ms in which one still adds to one that wasn't enough. on, back: how much
// gentler than a key's way settling is, on the next screen and back.
const WHEEL = { next: 0.88, soft: 0.92, free: 0.25, follow: 22, pad: 40, rest: 200, enough: 0.25, again: 1200, on: 0.75, back: 0.5 };
// Windows a second. Every screen that passes makes a place on the page brighter and darker again, some twice, and three such flashes
// a second are the limit (WCAG 2.3.1; measured: 3 windows a second make four). ONE: for a move of a single screen, which passes none.
const MOST = 2.4, ONE = 3;
// A link's race. time: about how long the page takes over what's left at its top speed (seconds). least: its top speed, as a share of
// PAGE.top, at least. share: how much of the way is for braking. brake: the last bit, which looks like a single screen's landing.
// pull: how slowly it sets off (as PAGE.response), so you see the page being pulled into streaks.
const RACE = { time: 0.6, least: 1.6, share: 0.38, hard: 40000, brake: 16000, pull: 0.085 };
// k: spring stiffness. zeta: damping ratio (under 1 overshoots). pull: drag from the page's speed (per second).
// inertia: how much of the page's push and pull it feels. max: a soft cap on how far it can hang back, in pixels.
const LAYERS = [
  { k: 200, zeta: 0.35, pull: 1.77, inertia: 0, max: 50 },
  { k: 150, zeta: 0.4, pull: 2.7, inertia: 0.1, max: 100 },
  { k: 120, zeta: 0.45, pull: 3.23, inertia: 0.2, max: 150 },
];

const root = document.documentElement;
const calm = () => { try { return matchMedia("(prefers-reduced-motion: reduce)").matches; } catch { return false; } };
/** Where every screen fits the window (the same size as in styles.css). */
const WHOLE = "(min-width: 900px) and (min-height: 540px)";
// the page moves itself only there, and with a mouse or touchpad: on a tablet the finger drags the page
const fits = () => matchMedia(`${WHOLE} and (pointer: fine)`).matches;
const maxY = () => root.scrollHeight - innerHeight;
const SCREENS = ".screen, .rest"; // the last one is where the ordinary page starts
const topOf = (el: Element) => Math.round(el.getBoundingClientRect().top + scrollY);
const stops = () => [...document.querySelectorAll(SCREENS)].map(topOf);
const nearest = (s: number[], at: number) => s.reduce((best, top, i) => (Math.abs(top - at) < Math.abs(s[best] - at) ? i : best), 0);
const jump = (top: number) => scrollTo({ top, behavior: "instant" });

let steer = false, floating = false;
let finger = false; // the page was last moved by a finger, which moves it smoothly; a wheel moves a small window in jumps
let y = 0, v = 0, goal: number | null = null, written = -1, pace = 1, gentle = 1, limit = Infinity; // goal: where the page is going by itself, how gently (1: as for a key), and how fast at most (px/s)
let aim: number | null = null, stiff = WHEEL.follow; // where the wheel or the fingers want the page while they move it, and how closely it follows
let stepped = -1e9; // when the last key brought in a screen
let heading = 1, movedAt = -1e9, owed = 0; // which way they last moved it, when (ms), and how far that way the page has glided back since
let lastT = 0, late = 0, frame = 0, lastY = 0, seenV = 0, prevV = 0; // late: frames in a row that took too long
let into = 0, landed = -1e9; // how long this move has been going, and when the last one ended (ms)
let race = false, most = PAGE.top, hard = RACE.hard; // whether this is one, its top speed and its brake
let blur = 0; // how far the page is in its streaks, 0 to 1
let place = 0; // the screen the page rests on, which it keeps when the window changes size
let passing: { el: HTMLElement; top: number }[] = []; // the screens a race passes
let layers: { el: HTMLElement; layer: number; screen: Element | null }[] = [], moved: HTMLElement[] = [];
const x = LAYERS.map(() => 0), xv = LAYERS.map(() => 0);

/** Whether the page is being moved right now. It says "landed" to the window when it has arrived. */
export const moving = () => goal !== null || aim !== null;

function wake() {
  if (frame) return;
  lastT = performance.now() - 16;
  frame = requestAnimationFrame(tick);
}

/** The page goes to `to` by itself. A link to a far part races there. */
function moveTo(to: number, link = false, ease = 1, top = Infinity) {
  to = Math.max(0, Math.min(maxY(), to));
  if (calm()) { jump(to); land(); return; }
  const going = moving(), h = innerHeight;
  if (!going) { y = scrollY; v = into = 0; }
  goal = to; aim = null;
  gentle = ease; limit = top;
  pace = Math.max(1, h / 1080);
  const far = Math.abs(to - y);
  if (link && far > h * 1.5) {
    // the screen that was just passed keeps what it had: what comes in by itself comes in where the race ends
    race = true;
    most = Math.max(PAGE.top * pace * RACE.least, far / RACE.time);
    hard = Math.max(RACE.hard * pace, (most * most) / (2 * RACE.share * far));
    root.classList.add("gliding");
    passing = [...document.querySelectorAll<HTMLElement>(SCREENS)].map((el) => ({ el, top: topOf(el) }));
    // what comes out of the streaks is all there, instead of coming in part by part
    passing.find((s) => Math.abs(s.top - to) < 2)?.el.classList.add("at-once", "in");
  } else if (!going || !link) race = false;
  wake();
}
/** How fast it may go with `left` px to go. A race brakes hard, down to a speed from which it lands like any other move. */
function allowed(left: number) {
  const top = PAGE.top * pace;
  if (!race) return Math.min(left > innerHeight * 1.05 ? MOST * innerHeight : limit, top * gentle, Math.sqrt(2 * PAGE.brake * pace * gentle * gentle * left));
  const soft = RACE.brake * pace, last = (top * top) / (2 * soft);
  return Math.min(most, left <= last ? Math.sqrt(2 * soft * left) : Math.sqrt(top * top + 2 * hard * (left - last)));
}
/** Where a move that way goes on from: from where it's going, if that's the same way; turned round, from where it is. */
function start(dir: number) {
  const at = moving() ? y : scrollY, on = aim ?? goal ?? at;
  return (on - at) * dir > 0 ? on : at;
}
/** The wheel or the fingers move the page by `by`, no further than `lo` to `hi`. */
function follow(by: number, lo = 0, hi = maxY()) {
  const dir = Math.sign(by), now = performance.now();
  if (!moving()) { y = scrollY; v = into = 0; }
  if (dir !== heading || now - movedAt > WHEEL.again) owed = 0;
  aim = Math.max(lo, Math.min(hi, start(dir) + by));
  heading = dir; movedAt = now;
  goal = null; race = false;
  root.classList.remove("gliding");
  // screens that are only passed are all there, instead of coming in part by part
  if (Math.abs(aim - y) > innerHeight * 0.9) for (const el of document.querySelectorAll(SCREENS)) { const top = topOf(el); if (top > Math.min(y, aim) - innerHeight && top < Math.max(y, aim) + innerHeight) el.classList.add("at-once", "in"); }
  if (calm()) { jump(aim); y = scrollY; }
  wake();
}
/** The next screen that way from `at`. */
const after = (s: number[], at: number, dir: number) => (dir > 0 ? s.find((p) => p > at + 2) : [...s].reverse().find((p) => p < at - 2));
/** A notch of a wheel. */
function turn(dir: number) {
  const s = stops(), last = s.at(-1) ?? 0, from = start(dir), at = moving() ? y : scrollY;
  if (!inScreens(from, dir)) { stiff = WHEEL.follow; follow(dir * WHEEL.free * innerHeight, last); return; }
  if (goal !== null && !race && (goal - at) * dir > innerHeight * WHEEL.next) return;
  const to = after(s, from, dir) ?? (dir > 0 ? last : 0);
  // what is only passed is all there, instead of coming in part by part
  if (moving()) for (const el of document.querySelectorAll(SCREENS)) { const top = topOf(el); if ((top - at) * dir > 2 && (to - top) * dir > 2) el.classList.add("at-once", "in"); }
  moveTo(to, false, WHEEL.soft, ONE * innerHeight);
}
/** The fingers rest: it settles on a screen. On the ordinary page it stays where it is. */
function rest() {
  const s = stops(), at = aim!, i = Math.max(0, s.findIndex((_, n) => at < (s[n + 1] ?? Infinity)));
  if (i === s.length - 1 && at > s[i] + 2) { if (Math.abs(at - y) < 0.5) { goal = at; aim = null; land(); } return; }
  const [back, on] = heading > 0 ? [s[i], s[i + 1] ?? s[i]] : [s[i + 1] ?? s[i], s[i]], moved = Math.abs(at - back), goes = moved < 2 ? false : moved + owed >= Math.abs(on - back) * WHEEL.enough;
  owed = goes ? 0 : owed + moved;
  moveTo(goes ? on : back, false, goes ? WHEEL.on : WHEEL.back, ONE * innerHeight);
}
const ramp = (x: number, a: number, b: number) => { const k = Math.max(0, Math.min(1, (x - a) / (b - a))); return k * k * (3 - 2 * k); };
/** In a race the screens step aside for the streaks. (Those come in over a screen before it goes: both half there would be darker than
 *  either.) Where they can't be drawn, the screens only go down. */
function pass(streaks: boolean) {
  const stays = 1 - (streaks ? ramp(blur, 0.6, 1) : blur * 0.75);
  for (const { el } of passing) el.style.opacity = stays > 0.999 ? "" : stays.toFixed(3);
}
/** `now`: something else took over the page half way, so what's still faded comes back quickly. */
function passed(now = false) {
  for (const { el } of passing) if (el.style.opacity) { if (now) el.animate({ opacity: [Number(el.style.opacity), 1] }, 200); el.style.opacity = ""; }
  passing = [];
  if (now) { blur = 0; streak(0, 0, 0); }
}
function land() {
  goal = aim = null; v = 0; race = false; landed = performance.now();
  passed();
  place = nearest(stops(), scrollY);
  root.classList.remove("gliding");
  dispatchEvent(new Event("landed"));
}

// Below the screens the page scrolls freely; from its top, going up goes back to the last screen.
function inScreens(from: number, dir: number) {
  const rest = stops().at(-1) ?? Infinity;
  return from < rest - 2 || (dir < 0 && from <= rest + 2);
}
/** One screen on, for a key. */
function step(dir: number) {
  const from = goal ?? aim ?? scrollY, s = stops();
  const to = after(s, from, dir) ?? (dir > 0 ? maxY() : 0);
  if (Math.abs(to - from) < 1) return;
  const now = performance.now(), soon = now - stepped < 1000 / MOST;
  stepped = now;
  moveTo(to, false, 1, soon ? MOST * innerHeight : Infinity);
}

// a box inside the page that can still scroll that way gets the wheel itself
function scrollsInside(el: Element | null, dy: number) {
  for (let n = el; n && n !== document.body && n !== root; n = n.parentElement) {
    if (!/(auto|scroll)/.test(getComputedStyle(n).overflowY)) continue;
    if (dy > 0 ? n.scrollTop + n.clientHeight < n.scrollHeight - 1 : n.scrollTop > 0) return true;
  }
  return false;
}

const read = gestures();
let turned = -1e9, notch = 0; // when the last notch of a mouse wheel came, and how far one goes
/** Whether this event is a mouse wheel's. A touchpad's swipes start small and change all the time, while a wheel sends the same again and
 *  again. A busy browser can send several as one. */
function isNotch(e: WheelEvent, size: number): boolean {
  const ticks = Math.abs((e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY ?? 0) / 120, whole = ticks >= 1 && Number.isInteger(ticks);
  const goes = e.timeStamp - turned < 200, times = whole ? ticks : goes ? size / notch : 1;
  if (size < 40 || (goes && Math.abs(times - Math.round(times)) > 0.03) || e.timeStamp - swiped < 200) { swiped = e.timeStamp; return false; }
  if (!goes) notch = size / (whole ? ticks : 1);
  turned = e.timeStamp;
  return true;
}
let swiped = -1e9; // when the last touchpad event came
// A swipe on a touchpad: the screen it left, the one it can bring in, whether it has counted and whether it has done that, and how fast it was at most and is (px/ms).
let swipe: { from: number; to: number; dir: number; counted: boolean; done: boolean; peak: number; speed: number; at: number } | null = null;
function newSwipe(dir: number, at: number) {
  const s = stops(), now = goal !== null && (goal - y) * dir > 0 ? goal : scrollY;
  const from = (dir > 0 ? [...s].reverse().find((p) => p <= now + 2) : s.find((p) => p >= now - 2)) ?? now, to = after(s, now, dir) ?? from;
  return { from, to, dir, counted: false, done: from === to, peak: 0, speed: 0, at };
}
function onPad(at: number, dy: number, dir: number) {
  const kind = read(at, dy, { moving: moving(), into, landed, free: !inScreens(goal ?? aim ?? scrollY, dir) });
  stiff = WHEEL.pad;
  if (kind === "free") { swipe = null; follow(dy, stops().at(-1)); return; }
  if (!inScreens(goal ?? aim ?? scrollY, dir) && !swipe) return;
  // the fingers came back while the last swipe was still running out
  if (!swipe || swipe.dir !== dir || at - swipe.at > WHEEL.rest || (kind && swipe.counted)) swipe = newSwipe(dir, at);
  if (kind) swipe.counted = true;
  swipe.speed += (Math.abs(dy) / Math.max(4, at - swipe.at) - swipe.speed) * 0.35;
  swipe.peak = Math.max(swipe.peak, swipe.speed);
  swipe.at = at;
  if (swipe.done) return; // (it only runs out)
  follow(dy, Math.min(swipe.from, swipe.to), Math.max(swipe.from, swipe.to));
  const moved = Math.abs(aim! - swipe.from) / Math.abs(swipe.to - swipe.from);
  if (moved >= 1 || (moved >= WHEEL.enough && swipe.speed < swipe.peak * 0.4)) { swipe.done = true; moveTo(swipe.to, false, WHEEL.on, ONE * innerHeight); }
}
function onWheel(e: WheelEvent) {
  if (!steer || e.ctrlKey || e.shiftKey || e.defaultPrevented || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
  if (scrollsInside(e.target as Element, e.deltaY)) return;
  e.preventDefault();
  const dy = e.deltaY * (e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? innerHeight : 1), dir = Math.sign(dy);
  if (!dir) return;
  if (!isNotch(e, Math.abs(dy))) { onPad(e.timeStamp, dy, dir); return; }
  swipe = null;
  turn(dir);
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
    case " ": if (t.closest?.("button, summary, a")) return; dir = e.shiftKey ? -1 : 1; free = innerHeight * 0.85; break;
    // (at once: that far it would be a race, and only links have streaks)
    case "Home": case "End": e.preventDefault(); jump(e.key === "Home" ? 0 : maxY()); y = lastY = written = scrollY; seenV = 0; land(); return;
    default: return;
  }
  e.preventDefault();
  if (!inScreens(goal ?? aim ?? scrollY, dir)) { moveTo(Math.max(stops().at(-1) ?? 0, (goal ?? aim ?? scrollY) + dir * free)); return; }
  // a held key keeps the page going, but not so far ahead that it runs on long after it's let go
  if (!e.repeat || goal === null || (goal - y) * dir < innerHeight * 0.6) step(dir);
}

function onScroll() {
  // something else moved the page mid-move (the scrollbar, find in page): it wins
  if (moving() && Math.abs(scrollY - written) > 2) { goal = aim = null; v = 0; race = false; passed(true); root.classList.remove("gliding"); }
  wake();
}
// A scroll the page didn't make (the scrollbar, find in page, Tab to something off screen) can end between two screens:
// it settles onto the nearer one, or the one the keyboard went to.
let tabbed: Element | null = null, tabbedAt = -1e9;
function onFocus(e: FocusEvent) {
  const t = e.target as Element;
  if (t.matches(":focus-visible")) { tabbed = t.closest(SCREENS); tabbedAt = performance.now(); }
}
function settle() {
  if (!steer || moving()) return;
  const s = stops(), now = scrollY;
  if (!s.length) return;
  if (tabbed?.matches(".screen") && performance.now() - tabbedAt < 900) { if (Math.abs(topOf(tabbed) - now) > 2) moveTo(topOf(tabbed)); return; }
  if (now >= s.at(-1)! - 2) { place = s.length - 1; return; }
  place = nearest(s, now);
  if (Math.abs(s[place] - now) > 2) moveTo(s[place]);
}
let settleTimer = 0;
const onScrollQuiet = () => { clearTimeout(settleTimer); settleTimer = window.setTimeout(settle, 180); };
const onResize = () => {
  const was = steer;
  steer = fits();
  root.classList.toggle("steered", steer);
  // the screens have a new height: stay on the same one
  const s = stops();
  passed(true);
  if (steer && was && place < s.length - 1) { goal = aim = null; race = false; jump(s[place]); lastY = scrollY; } else settle();
};

/** The things that float, on the screens that can be seen while the page moves. */
function near() {
  const h = innerHeight, seen = new Map<Element | null, boolean>();
  return layers.filter((l) => {
    if (!seen.has(l.screen)) { const r = l.screen?.getBoundingClientRect(); seen.set(l.screen, !!r && r.bottom > -h * 0.2 && r.top < h * 1.2); }
    return seen.get(l.screen);
  });
}
function float(on: boolean) {
  const now = on ? near() : [];
  for (const el of moved) if (!now.some((l) => l.el === el)) el.style.translate = "";
  moved = now.map((l) => l.el);
  // scrolling down carries the page up, so a layer that hangs back shows a little lower
  const at = LAYERS.map(({ max }, i) => `0 ${(max * Math.tanh(x[i] / max)).toFixed(2)}px`);
  for (const l of now) l.el.style.translate = at[l.layer];
}

function tick(now: number) {
  frame = 0;
  const since = (now - lastT) / 1000;
  late = since > 1 / 30 ? late + 1 : 0;
  // (one late frame doesn't make a step jump; on a PC that's slow all the time, it still arrives on time)
  const dt = Math.min(race || late > 1 ? 0.1 : 1 / 30, Math.max(1 / 240, since));
  lastT = now;
  let pv: number;
  if (goal !== null) {
    into += dt * 1000;
    for (let n = 0, h = dt / 4; n < 4; n++) {
      const d = goal - y;
      const want = Math.sign(d) * allowed(Math.abs(d));
      v += ((want - v) / (race && Math.abs(want) > Math.abs(v) ? RACE.pull : PAGE.response)) * h;
      const ny = y + v * h;
      // the brake catches it on the line, so it stops there instead of creeping up to it or passing it
      if ((goal - y) * (goal - ny) <= 0) { y = goal; v = 0; break; }
      y = ny;
    }
    jump(y);
    written = scrollY;
    pv = v;
  } else if (aim !== null) {
    // like a page on a spring that never swings over: it sets off at once, and is there when the wheel is
    into += dt * 1000;
    const cap = MOST * innerHeight, n = Math.ceil((dt * stiff) / 0.15);
    for (let i = 0; i < n; i++) { v += ((stiff * stiff * (aim - y) - 2 * stiff * v) * dt) / n; v = Math.max(-cap, Math.min(cap, v)); y += (v * dt) / n; }
    jump(y);
    written = scrollY;
    pv = v;
    if (performance.now() - movedAt > WHEEL.rest) rest();
  } else {
    // the browser moved the page: follow the speed it went at, smoothed over a few frames
    seenV += ((scrollY - lastY) / dt - seenV) * (1 - Math.exp(-dt / 0.03));
    pv = seenV;
  }
  if (race || blur) {
    // into the streaks as it gets faster than one screen ever goes, and out of them on the last screen
    const top = PAGE.top * pace, deep = race && goal !== null ? ramp(Math.abs(v), top * 0.9, Math.max(top * 1.45, Math.min(top * 2.4, most * 0.7))) * ramp(Math.abs(goal - y), innerHeight * 0.25, innerHeight * 0.95) : 0;
    blur += (deep - blur) * (1 - Math.exp(-dt / 0.02));
    if (blur < 0.01) blur = 0;
    pass(streak(scrollY, v, blur));
    if (!blur && !race) passed();
  }
  if (goal !== null && y === goal && !blur) land(); // (it's there when it can be seen)
  lastY = scrollY;
  const pa = (pv - prevV) / dt;
  prevV = pv;
  let busy = moving() || blur > 0 || Math.abs(pv) > 5;
  if (floating && !steer && goal === null && !finger) { x.fill(0); xv.fill(0); if (moved.length) float(false); }
  else if (floating) {
    LAYERS.forEach(({ k, zeta, pull, inertia, max }, i) => {
      const c = 2 * zeta * Math.sqrt(k);
      for (let n = 0, h = dt / 4; n < 4; n++) {
        xv[i] += (-k * x[i] - c * xv[i] + pull * pv + inertia * pa) * h;
        x[i] += xv[i] * h;
      }
      if (Math.abs(x[i]) > 0.05 || Math.abs(xv[i]) > 1) busy = true;
      x[i] = Math.max(-4 * max, Math.min(4 * max, x[i]));
    });
    if (busy) float(true);
  }
  if (!busy) { seenV = prevV = 0; still(); }
  if (busy) frame ||= requestAnimationFrame(tick);
}
function still() { x.fill(0); xv.fill(0); if (moved.length) float(false); }

// A refresh (or Back) opens on the screen you were on, or at your place below the screens; any other visit opens at
// the top. For a moment after the page loads nothing else may move it (a browser, or a page that shows this one in a
// frame, can try to put back an older place), until you scroll, press a key, click or touch.
const PLACE = "gachamod-site-place";
type Place = { screen: number } | { below: number };
function readPlace(): Place | null {
  try {
    const nav = performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined;
    if (nav?.type !== "reload" && nav?.type !== "back_forward") return null;
    const p = JSON.parse(sessionStorage.getItem(PLACE) ?? "null");
    if (typeof p?.screen === "number") return { screen: p.screen };
    if (typeof p?.below === "number") return { below: p.below };
  } catch { /* nowhere to keep it: start at the top */ }
  return null;
}
const kept = readPlace();
/** Whether this visit opens somewhere below the top (the logo's pour only plays at the top). */
export const opensBelow = !!kept && !("screen" in kept && kept.screen === 0);

function savePlace() {
  try {
    const s = stops(), at = goal ?? scrollY, rest = s.at(-1) ?? 0;
    const p: Place = s.length && at >= rest - 2 ? { below: Math.round(at - rest) } : { screen: nearest(s, at) };
    sessionStorage.setItem(PLACE, JSON.stringify(p));
  } catch { /* nowhere to keep it */ }
}

/** Puts the page back at its place, and remembers it when the page closes. */
export function keepPlace(): () => void {
  const where = () => {
    if (!kept) return 0;
    const s = stops();
    if ("below" in kept) return Math.min(maxY(), (s.at(-1) ?? 0) + kept.below);
    return Math.min(maxY(), s[Math.min(kept.screen, s.length - 1)] ?? 0);
  };
  const inputs = ["wheel", "keydown", "pointerdown", "touchstart"];
  const until = performance.now() + 1500;
  let id = 0;
  const hold = () => {
    const to = where();
    // put back, without the floating layers reading it as a fast scroll
    if (Math.abs(scrollY - to) > 1) { jump(to); lastY = scrollY; }
    place = nearest(stops(), scrollY);
    id = performance.now() < until ? requestAnimationFrame(hold) : 0;
  };
  const release = () => {
    cancelAnimationFrame(id);
    inputs.forEach((t) => removeEventListener(t, release, true));
  };
  inputs.forEach((t) => addEventListener(t, release, { capture: true, passive: true }));
  hold();
  return release;
}
/** Remembers where the page is when it closes. */
export function rememberPlace(): () => void {
  addEventListener("pagehide", savePlace);
  return () => removeEventListener("pagehide", savePlace);
}

/** For links inside the page: moves to a part of it, and the keyboard goes on from there. Something on a screen brings in
 *  its whole screen. Native snapping is off while the page moves. */
export function glideTo(el: Element) {
  const to = el.closest(".screen") ?? el;
  root.classList.add("gliding");
  moveTo(topOf(to) - (to.matches(SCREENS) ? 0 : 96), true);
  if (el instanceof HTMLElement) {
    if (el.tabIndex < 0) el.tabIndex = -1;
    el.focus({ preventScroll: true });
  }
}

/** Turns on the page moving itself. */
export function startScroll(): () => void {
  lastY = scrollY;
  place = nearest(stops(), scrollY);
  sketchUnless(moving);
  onResize();
  addEventListener("wheel", onWheel, { passive: false });
  addEventListener("keydown", onKey);
  addEventListener("scroll", onScroll, { passive: true });
  document.addEventListener("focusin", onFocus);
  const ends = "onscrollend" in window, quiet = ends ? settle : onScrollQuiet;
  addEventListener(ends ? "scrollend" : "scroll", quiet, { passive: true });
  addEventListener("resize", onResize);
  return () => {
    steer = false; goal = aim = null; race = false;
    passed(true);
    root.classList.remove("steered", "gliding");
    removeEventListener("wheel", onWheel);
    removeEventListener("keydown", onKey);
    removeEventListener("scroll", onScroll);
    document.removeEventListener("focusin", onFocus);
    removeEventListener(ends ? "scrollend" : "scroll", quiet);
    removeEventListener("resize", onResize);
  };
}

/** Turns on the floating layers, which are an effect (the nav's switch turns them off). */
export function startFloating(): () => void {
  if (calm()) return () => {};
  layers = [...document.querySelectorAll<HTMLElement>("[data-float]")].map((el) => ({ el, layer: Number(el.dataset.float) - 1, screen: el.closest(SCREENS) }));
  floating = true;
  const touch = () => { finger = true; }, wheel = () => { finger = false; };
  addEventListener("touchstart", touch, { passive: true });
  addEventListener("wheel", wheel, { passive: true });
  return () => { floating = false; still(); layers = []; removeEventListener("touchstart", touch); removeEventListener("wheel", wheel); };
}

/** The top bar. Where every screen fits the window it's always there, and between the first screen and the ordinary page below the last one
 *  it has no plate (html.bar-clear). Elsewhere it slides away on the way down the page and comes back on the way up and at the top (html.bar-away). */
export function hideBar(): () => void {
  let last = scrollY, run = 0; // how far the page has gone in one direction
  const whole = matchMedia(WHOLE), below = document.querySelector(".rest");
  const onMove = () => {
    const now = Math.max(0, Math.min(scrollY, maxY())), by = now - last;
    last = now;
    root.classList.toggle("bar-clear", whole.matches && now > innerHeight * 0.5 && (below?.getBoundingClientRect().top ?? 1e9) > innerHeight * 0.5);
    if (whole.matches) { root.classList.remove("bar-away"); return; }
    run = by * run > 0 ? run + by : by || run;
    if (now < 8 || run < -12) root.classList.remove("bar-away"); else if (run > 12) root.classList.add("bar-away");
  };
  onMove();
  addEventListener("scroll", onMove, { passive: true });
  whole.addEventListener("change", onMove);
  return () => { removeEventListener("scroll", onMove); whole.removeEventListener("change", onMove); root.classList.remove("bar-away", "bar-clear"); };
}
