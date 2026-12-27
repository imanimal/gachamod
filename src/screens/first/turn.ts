// The first start going over into another game's look, and at the end into the app: a plain fade of the whole window, only for what
// the player picks, never for pointing (owner, 2026-12-24: "theres a huge, SWEEPING transition for each game when you just HOVER on
// them"). The browser's view transitions hold both as pictures meanwhile, so nothing is half dark and half light. One at a time, and
// the last wish wins. Owner: THEME area.
import { flushSync } from "react-dom";
import { splashOver } from "../../splash/splash";

// While a turn runs the browser shows pictures of the page and no control on it can be hit: everything lands on <html>. So
// the press and the pointer are handed to what lies there, at once. A press that a turn starts or ends in the middle of
// lands on <html> too, whatever runs by the time it's let go.
const turned = () => !!document.documentElement.dataset.turn;
function under(x: number, y: number): HTMLElement | null {
  let hit: HTMLElement | null = null;
  for (const el of document.querySelectorAll<HTMLElement>(".first :is(button, a, label, select, input)")) {
    const r = el.getBoundingClientRect();
    if (x >= r.left && x < r.right && y >= r.top && y < r.bottom) hit = el.closest("label") ?? el;
  }
  return hit;
}
if (typeof document !== "undefined") {
  let on: HTMLElement | null = null, pressed: HTMLElement | null = null;
  const missed = (e: Event) => e.isTrusted && turned() && e.target === document.documentElement;
  window.addEventListener("pointerdown", (e) => { pressed = under(e.clientX, e.clientY); }, true);
  window.addEventListener("click", (e) => {
    if (e.isTrusted && e.target === document.documentElement && pressed === under(e.clientX, e.clientY)) pressed?.click();
  }, true);
  window.addEventListener("pointermove", (e) => {
    const to = { bubbles: true, clientX: e.clientX, clientY: e.clientY, pointerType: e.pointerType };
    if (!missed(e)) {
      if (on && !on.contains(e.target as Node)) on.dispatchEvent(new PointerEvent("pointerout", to));
      on = null;
      return;
    }
    const now = under(e.clientX, e.clientY);
    if (now === on) return;
    on?.dispatchEvent(new PointerEvent("pointerout", to));
    on = now;
    on?.dispatchEvent(new PointerEvent("pointerover", to));
  }, true);
}

const still = () => document.documentElement.dataset.motion === "reduced" || document.hidden || !document.startViewTransition || !!document.querySelector(".overlay");
let turning = false;

/** `apply` changes the page; what was there fades into what is. `done`: it has changed. `over`: the fade is through. */
function change(how: "fade" | "step", apply: () => void): { done: Promise<void>; over: Promise<void> } {
  const html = document.documentElement;
  turning = true;
  html.dataset.turn = how;
  const vt = document.startViewTransition(() => flushSync(apply));
  return { done: vt.updateCallbackDone, over: vt.finished.catch(() => {}).then(() => { delete html.dataset.turn; turning = false; }) };
}
let wish: (() => void) | null = null;
async function next() { while (wish && !turning) { const now = wish; wish = null; await change("fade", now).over; } }
/** Put on another look. */
export function turnTo(apply: () => void) {
  if (still()) { wish = null; apply(); return; }
  wish = apply;
  void splashOver.then(next);
}
/** Off the page, into the app. Resolves once the app stands there. */
export async function fadeOut(apply: () => void) {
  wish = null;
  if (still() || turning) apply(); else await change("fade", apply).done;
}
/** A step of the page: what stays glides to its new place, the rest fades. */
export function step(apply: () => void) {
  if (still() || turning) { apply(); return; }
  void change("step", apply).over.then(next);
}
