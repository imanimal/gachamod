// The hover light in the Default theme: the button under the pointer gets --rx and --ry (where the pointer is on it),
// and themes/default.css draws a soft light there. Only runs in Default with interface animations on. Owner: THEME area.

const LIT = ".nv, .side-p, .side-game-cur, .btn-secondary, .btn-ghost, .ibtn, .menu-i, .chip, .tb-k, .crumb-b, .card-btn, .list-row, .seg-o";

export function installReveal() {
  const r = document.documentElement;
  let x = 0, y = 0, target: EventTarget | null = null, queued = false;
  const draw = () => {
    queued = false;
    const el = target instanceof Element ? target.closest<HTMLElement>(LIT) : null;
    if (!el) return;
    const b = el.getBoundingClientRect();
    el.style.setProperty("--rx", `${Math.round(x - b.left)}px`);
    el.style.setProperty("--ry", `${Math.round(y - b.top)}px`);
  };
  window.addEventListener("pointermove", (e) => {
    if (e.pointerType !== "mouse" || r.dataset.theme !== "default" || r.dataset.motion !== "full") return;
    x = e.clientX; y = e.clientY; target = e.target;
    if (!queued) { queued = true; requestAnimationFrame(draw); }
  }, { passive: true });
}
