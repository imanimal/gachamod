// A screen draws what is in view first and the rest right after, so a click on a page shows it at once however long it is.
// Owner: UI kit.
import { startTransition, useEffect, useState } from "react";
import { restoringScroll } from "../lib/store";

/** False while the screen draws its first frame, true once that frame is painted: draw what is below the window then.
 *  React does that part in small steps, so clicks and scrolling never wait for it. True from the start when Back or
 *  Forward is about to scroll the page to where it was. */
export function useRest(): boolean {
  const [rest, setRest] = useState(restoringScroll);
  useEffect(() => {
    if (rest) return;
    let timer = 0;
    const raf = requestAnimationFrame(() => { timer = window.setTimeout(() => startTransition(() => setRest(true)), 0); });
    return () => { cancelAnimationFrame(raf); window.clearTimeout(timer); };
  }, [rest]);
  return rest;
}

/** About how many things of this size (px, with their gap) the window has room for, `min` at least. */
export const inWindow = (w: number, h: number, min: number) => Math.max(min, Math.ceil((window.innerWidth * window.innerHeight) / (w * h)));
