// The one movement of Silver Palace's opening, in real milliseconds: a fall into the black sun. Everything in it goes by these
// few curves, and each of them is a speed that builds up, has one height and dies away, summed up. None of them turns back or stops.
// Owner: SHELL area.
import { smooth, span } from "./brush";

/** How long it takes on the screen. */
export const LONG = 1168;
const STEP = 4, KNOTS = LONG / STEP;

/** What a speed adds up to, over the whole length. */
function sum(speed: (t: number) => number): (t: number) => number {
  const all = [0];
  for (let i = 0; i < KNOTS; i++) all.push(all[i]! + speed((i + .5) * STEP) * STEP);
  return (t) => { const at = span(t, 0, LONG) * KNOTS, i = Math.min(KNOTS - 1, Math.floor(at)); return all[i]! + (all[i + 1]! - all[i]!) * (at - i); };
}
/** From 0 to 1: a speed that grows e-fold every `up` ms, is highest at `peak`, falls e-fold every `down` ms and is let go between the last two times. */
function run(peak: number, up: number, down: number, off: number, gone: number): [way: (t: number) => number, speed: (t: number) => number] {
  const raw = (t: number) => smooth(span(t, 0, 70)) * (1 - smooth(span(t, off, gone))) / (Math.exp((peak - t) / up) + Math.exp((t - peak) / down)), way = sum(raw), all = way(LONG);
  return [(t) => way(t) / all, (t) => raw(t) / all];
}

/** What is round the sun is drawn into it. It goes ahead of the fall, since it's what sets it off, and is over once the fall has caught up. */
export const [pull] = run(440, 240, 150, 400, 560);
/** The fall: how near the sun is, in log scale. */
export const [fall, falling] = run(600, 150, 95, LONG - 260, LONG);
/** The app comes after, and takes longest to settle. */
export const [come] = run(630, 120, 125, LONG - 200, LONG);

/** How much of the fall's speed the paint round the sun has. At first it only runs in; then it comes nearer too, from the picture's edges
 *  in, until all of it goes by. */
const share = (t: number) => .6 * smooth(span(t, 300, 430)) + .45 * smooth(span(t, 480, 600));
/** How near the paint is, on the fall's scale. */
export const nearer = sum((t) => share(t) * falling(t));
/** How far the paint's strokes wind round the sun on their way out from it: less and less, as they straighten into the way they go. */
export const WIND = 1.15;
export const lean = (t: number) => WIND - .7 * smooth(span(t, 310, 720));
/** How far they have turned round the sun while it grew under them, on the fall's scale. They straighten round the point halfway to the
 *  window's corners, so nothing swings far. */
export const turned = sum((t) => lean(t) * (1 - share(t)) * falling(t) + (lean(t - 2) - lean(t + 2)) / 4 * Math.max(0, 1 - fall(t) - .3));
