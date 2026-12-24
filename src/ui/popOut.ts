// A menu that closes is taken out of the page at once. In a theme that sets --pop-out on it, a picture of it stays where it
// was while the theme's animation on .pop-out runs. It takes no click, key or focus, has no ids or names, and it isn't a
// .popover, since shortcuts wait while one is open. Never with interface animations off, or in the menu over a game.
const BOX = ["position", "left", "top", "width", "height", "box-sizing", "z-index", "padding", "border", "border-radius", "background", "box-shadow", "overflow"];
let gone: (() => void) | null = null;

export function popOut(el: HTMLElement | null) {
  gone?.();
  const root = document.documentElement;
  if (!el?.isConnected || root.classList.contains("ov-window") || ["reduced", "0"].includes(root.dataset.motion ?? "")) return;
  const look = getComputedStyle(el);
  if (!look.getPropertyValue("--pop-out").trim()) return;
  const copy = el.cloneNode(true) as HTMLElement;
  for (const n of [copy, ...copy.querySelectorAll("[id], [name], [for]")]) for (const a of ["id", "name", "for"]) n.removeAttribute(a);
  copy.className = "pop-out";
  for (const p of BOX) copy.style.setProperty(p, look.getPropertyValue(p));
  copy.style.pointerEvents = "none";
  copy.inert = true;
  copy.setAttribute("inert", "");
  copy.setAttribute("aria-hidden", "true");
  copy.removeAttribute("role");
  copy.removeAttribute("tabindex");
  el.after(copy);
  copy.scrollTop = el.scrollTop;
  const timer = window.setTimeout(() => gone?.(), 200);
  gone = () => { window.clearTimeout(timer); copy.remove(); gone = null; };
  copy.addEventListener("animationend", (e) => { if (e.target === copy) gone?.(); });
}
