// The bounce past the end of a settings page (Paged.tsx), the way a phone's list overshoots its end: each push past the
// end kicks the page a little way on, and a spring brings it straight back with a soft landing. Nothing holds it out
// there: a single notch is a quick overshoot and return, and only pushes that keep coming keep it stretched. The kicks
// give less the further out it already is. Separately, the pushes charge up the page turn, and the charge drains
// when they stop, so a few notches in a row turn the page and stray ones don't. It writes three things on the stage
// for paged.css: --pull-y, how far the page sits from its place (px, up is positive), and --pull-next and
// --pull-prev, the charge toward turning to the next page or the page before (0 to 1). Owner: SETTINGS/AI area.

type Dir = 1 | -1;

/** The charge that turns the page: about two and a half wheel notches in a row (a notch is about 100), or a firm swipe
 *  on a touchpad. */
export const TURN_AT = 240;
/** How fast the charge drains once pushes stop (ms to fall to about a third), and how fast when the push went elsewhere. */
const DRAIN = 600;
const DRAIN_FAST = 120;
/** A push that may not turn the page yet charges at most this share of the way. */
const HOLD = 0.9;
/** The page never goes further out than this (px). */
const REACH = 64;
/** The spring, critically damped so it comes back without wobbling: the overshoot peaks about 1/OMEGA s after a kick
 *  (50 ms) and is nearly home after about 0.3 s. */
const OMEGA = 20;
/** Kick per px of push past the end: a wheel notch overshoots about 16 px. */
const KICK = 9;

export interface Pull {
  /** A push of `dy` px past the end. True once the charge is full and the page should turn, which it only does when
   *  `may`; otherwise the charge stops just short. */
  push(dir: Dir, dy: number, may: boolean): boolean;
  /** The pushes went elsewhere: the charge drains quickly. */
  letGo(): void;
  /** A page turn took over: drop the bounce and the charge at once. */
  stop(): void;
}

export function makePull(stage: HTMLElement, still: () => boolean): Pull {
  let dir: Dir = 1;
  let pos = 0;
  let vel = 0;
  let charge = 0;
  let drain = DRAIN;
  let raf = 0;
  let last = 0;

  const paint = () => {
    const p = Math.min(1, charge / TURN_AT).toFixed(3);
    stage.style.setProperty("--pull-y", `${(still() ? 0 : dir * pos).toFixed(2)}px`);
    stage.style.setProperty("--pull-next", dir > 0 ? p : "0");
    stage.style.setProperty("--pull-prev", dir < 0 ? p : "0");
  };
  const frame = (now: number) => {
    const dt = Math.min((now - last) / 1000, 1 / 30);
    last = now;
    vel += (-OMEGA * OMEGA * pos - 2 * OMEGA * vel) * dt;
    pos = Math.max(0, Math.min(REACH, pos + vel * dt));
    if (pos === 0 && vel < 0) vel = 0;
    charge *= Math.exp((-dt * 1000) / drain);
    if (pos < 0.2 && Math.abs(vel) < 4 && charge < 1) { pos = vel = charge = 0; raf = 0; paint(); return; }
    paint();
    raf = requestAnimationFrame(frame);
  };
  const run = () => { if (!raf) { last = performance.now(); raf = requestAnimationFrame(frame); } };

  return {
    push(d, dy, may) {
      // a push the other way starts over
      if (d !== dir) { dir = d; pos = vel = charge = 0; }
      const over = Math.min(Math.abs(dy), 160);
      // a kick outward, weaker the further out it already is
      const room = 1 - pos / REACH;
      vel += KICK * over * room * room;
      drain = DRAIN;
      charge += over;
      if (!may) charge = Math.min(charge, TURN_AT * HOLD);
      run();
      return charge >= TURN_AT;
    },
    letGo() {
      if (!charge) return;
      drain = DRAIN_FAST;
      run();
    },
    stop() {
      cancelAnimationFrame(raf);
      raf = 0;
      pos = vel = charge = 0;
      paint();
    },
  };
}
