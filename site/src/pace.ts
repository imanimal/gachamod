// How finely the canvases draw, as a share of what the screen has. A graphics chip that misses a quarter of the frames gets
// three quarters of that, then half if it still misses some. When half was no help, the drawing wasn't the reason, and all
// of it comes back.
const SHARES = [1, 0.75, 0.5];
let step = 0, over = false, frames = 0, late = 0, lateAtFirst = 0;
const told = new Set<() => void>();
export const fineness = () => SHARES[step];
export const onFineness = (tell: () => void) => { told.add(tell); return () => { told.delete(tell); }; };

/** The time between two frames of a drawing that never stops (ms). */
export function pace(gap: number) {
  if (over || document.documentElement.classList.contains("arriving")) return; // (the page itself is busy while it comes in)
  if (gap > 100) { frames = late = 0; return; } // it did something else
  frames++;
  if (gap > 24) late++;
  if (frames < 60) return;
  const was = step;
  if (late > (step ? 4 : 15)) {
    if (step === 0) lateAtFirst = late;
    if (step < SHARES.length - 1) step++; else { over = true; if (late > lateAtFirst * 0.8) step = 0; }
  }
  frames = late = 0;
  if (step !== was) told.forEach((tell) => tell());
}
