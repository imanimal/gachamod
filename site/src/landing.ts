// A game picked in the hero lets a drop fall (Mark.tsx), and the page puts its look on when that lands. The icon and its ring answer at once.
let pending: ((x: number) => void) | null = null, timer = 0;
let lid = ""; // the picked game's colour, which the ring and the drop wear before the page does
export const pickedLid = () => lid;
export const wearLid = (l: string) => { lid = l; };

const LATEST = 1500; // ms: nothing fell after all (the hero is out of sight, or isn't drawn)
const leaves = () => { if (scrollY > innerHeight * 0.12) lands(innerWidth / 2); };
/** Calls `go` with where the drop lands (pixels from the window's left). For somebody who goes on before that, at once. */
export function whenItLands(go: (x: number) => void) {
  forget();
  pending = go;
  falls();
  addEventListener("scroll", leaves, { passive: true });
}
/** It's on its way (Mark.tsx, every frame): on a slow PC that takes longer. */
export function falls() { if (pending) { clearTimeout(timer); timer = window.setTimeout(() => lands(innerWidth / 2), LATEST); } }
/** The drop has reached the bottom of the window. */
export function lands(x: number) { const go = pending; forget(); go?.(x); }
/** Another pick came first. */
export function forget() { pending = null; clearTimeout(timer); removeEventListener("scroll", leaves); }
