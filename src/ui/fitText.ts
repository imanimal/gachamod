// A button's label that never ends in dots: the same word is twice as long in another language, or in a theme that writes it
// large, so the text gets smaller until it fits. For a few buttons that have to say what they do in every state (Play);
// everywhere else a cut text keeps its hover tip. work/build/tools/play-fit.mjs measures it. Owner: SHELL area.
import { useEffect, useLayoutEffect, type RefObject } from "react";

/** The least of its size a text shrinks to. */
const LEAST = .6;

export function fitText(box: HTMLElement) {
  box.style.fontSize = "";
  const size = parseFloat(getComputedStyle(box).fontSize);
  let now = size;
  // a width isn't quite in step with the size (whole pixels, padding), so it may take a second look
  for (let i = 0; i < 4; i++) {
    const over = Math.max(...[box, ...box.querySelectorAll("*")].map((x) => (x.clientWidth ? x.scrollWidth / x.clientWidth : 1)));
    if (over <= 1 || now <= size * LEAST) return;
    now = Math.max(size * LEAST, Math.floor(now / over * 10 - 1) / 10);
    box.style.fontSize = `${now}px`;
  }
}

/** Keep the label `find` names inside `root` whole, whatever changes: its words, the button's width, the font. */
export function useFitText(root: RefObject<HTMLElement | null>, find: string) {
  useLayoutEffect(() => { const box = root.current?.querySelector<HTMLElement>(find); if (box) fitText(box); });
  useEffect(() => {
    const fit = () => { const box = root.current?.querySelector<HTMLElement>(find); if (box) fitText(box); };
    const sized = new ResizeObserver(fit);
    if (root.current) sized.observe(root.current);
    document.fonts.addEventListener("loadingdone", fit);
    return () => { sized.disconnect(); document.fonts.removeEventListener("loadingdone", fit); };
  });
}
