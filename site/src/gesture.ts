// Turns wheel events into gestures: a notch or a flick of a mouse wheel and a swipe on a touchpad each count once, however
// many events they send. Used by scroll.ts, one screen a gesture. On a busy PC events come late and bunched up, so nothing
// here trusts the speed of a single one.

const QUIET = 160; // ms without an event end a gesture
const STALL = 500; // unless the PC stalled that long: then what comes next has kept its speed over the gap...
const HELD = 24; // ms a touchpad gets after such a gap to send what was held back
const HASTY = 300; // what comes in the first ms of a move (by the page's own clock) still belongs to the gesture that started it
const REST = 200; // how long a screen shows before a gesture that keeps going counts again...
const SMALL = 30; // px a swipe has to travel to count
const LASTS = 60; // ms a swipe is faster than the run-out it was taken for
const LULL = 45; // ms: a touchpad that still runs out sends more often than that
const SPAN = 40; // ms a speed is measured over
const PUSH = 40; // px at a rising speed that make a new swipe in the run-out of the last one
const ON = { px: 300, ms: 400 }; // ...and how far and long it has to keep its speed then to move on

/** What the page is doing: moving, for `into` ms so far, or at rest since `landed`. `free`: it's on the ordinary page
 *  below the screens, which scrolls freely that way. */
export interface Page { moving: boolean; into: number; landed: number; free: boolean }

export function gestures() {
  let last = -1e9, way = 0;
  let far = 0, used = false, freed = false; // how far this one went, and whether it brought in a screen or moved the ordinary page
  let trail: { at: number; px: number; speed: number }[] = []; // the last moments: when, how far by then, and how fast
  let speed = 0, peak = 0, low = 0; // px/ms: now, at its fastest, and at its slowest since then
  let was = 0; // the last event's pixels: under 40 it's a touchpad
  let before: { at: number; speed: number; wheel: boolean; rising: boolean; since: number } | null = null; // the one before a pause, until it's clear whether this one is new
  let push = 0, on = 0, since = 0, base = 0, keepsOn = false;
  let tail = 0, quicker = 0; // how fast the one was whose late tail this seems to be, and since when it's been faster than that
  let big = 0, first = 0, rises = 0; // the largest event of this one; and after a short silence the first one, and how often they grew since
  const start = (dir: number) => { way = dir; far = push = on = tail = big = first = 0; used = freed = keepsOn = false; peak = low = speed; };

  /** One wheel event at `at` (ms), `dy` pixels: go a screen on ("on": because the wheel doesn't stop turning), scroll
   *  freely, or nothing. */
  return (at: number, dy: number, page: Page): "step" | "on" | "free" | null => {
    const dir = Math.sign(dy), size = Math.abs(dy), gap = at - last;
    last = at;
    const fresh = dir !== way || (gap > QUIET && !(used && page.moving && page.into < HASTY));
    if (fresh) {
      before = dir === way && used && gap < STALL ? { at: at - gap, speed, wheel: was >= 40, rising: speed > peak * 0.9, since: at } : null;
      if (!before) { trail = []; speed = 0; }
      start(dir);
    }
    const px = (trail.at(-1)?.px ?? 0) + size;
    while (trail.length > 1 && trail[1].at <= at - SPAN) trail.shift();
    if (trail.length) speed = (px - trail[0].px) / Math.max(SPAN / 2, at - trail[0].at);
    trail.push({ at, px, speed });
    if (!fresh) {
      // the fingers left and came back: small steps again after a short silence, and growing, which a run-out never does
      if (gap > LULL && size < big * 0.5) { first = size; rises = 0; }
      else if (first) { if (size > was) rises++; else first = 0; if (first && used && rises > 1 && size > first * 1.8 && size > 12) { start(dir); far = SMALL; } }
      if (speed > peak) peak = low = speed;
      else low = Math.min(low, Math.max(...trail.map((t) => t.speed))); // as slow as it was for a while, not for one event
      push = low < peak * 0.5 && speed > low * 1.6 + 0.12 ? push + size : 0;
      // no late tail after all: those only get slower (one event that carries all that was held up is fast too, but not for long)
      if (!tail || speed <= Math.max(tail * 2.5, 0.6)) quicker = at;
      if (used && push >= PUSH) start(dir);
      else if (used && at - quicker > LASTS) { start(dir); far = SMALL; }
      else if ((used || freed) && !page.moving && at - page.landed > REST) {
        // a run-out slows down on its way, a wheel that's still being turned doesn't
        if (!on) { base = speed; since = at; }
        on += size;
        if (on >= ON.px && at - since >= ON.ms) { if (speed > base * 0.6 && speed > peak * 0.35) { start(dir); keepsOn = true; } else on = 0; }
      }
    }
    was = size;
    big = Math.max(big, size);
    if (page.free) {
      // the ordinary page doesn't take the run-out of the gesture that brought it in
      if (used && (page.moving || at - page.landed < REST)) return null;
      freed = true;
      return "free";
    }
    far += size;
    // (nor does the last screen take the one that scrolled up to the ordinary page's top)
    if (used || freed || far < SMALL) return null;
    if (before && !before.wheel && size < 40 && at - before.since < HELD) return null;
    used = true;
    if (before) {
      const speedThen = before.speed, kept = far / (at - before.at) / speedThen, same = before.wheel ? before.speed > 0.3 && kept > 0.45 : kept > 0.25 && kept < (before.rising ? 4 : 1.5);
      before = null;
      if (same) { tail = speedThen; quicker = at; return null; }
    }
    const answer = keepsOn ? "on" : "step";
    keepsOn = false;
    return answer;
  };
}
