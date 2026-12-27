// The loading ring on a control, the one look of everything that works: what lib/clickWait.ts puts on whatever was
// pressed, and what a kit control draws for its `busy` prop. The control greys out ([data-wait], kit.css) and the ring
// takes the place of its icon. Without one it goes before the first letter, and the words slide over to make room inside
// the control's own padding; where that is too narrow the ring stands alone in place of the words. A card or row has it on
// its picture or where the pointer was, a switch in its knob. It lies over the control and takes no room of its own, so
// neither the control nor what's beside it changes size. It fills when the work says how far it is, pulses when the
// control is pressed again, and closes into a tick when the work is done and the control doesn't show that itself.
// Two callers can want the ring of one control (its own `busy` and the press that caused it): they share it, and it
// goes with the last of them. Owner: UI kit.

export interface Ring {
  /** How far the work is, 0..1, null for unknown. */
  progress(v: number | null): void;
  /** Pressed again: still on it. */
  pulse(): void;
  /** The control says something else now and takes presses (Stop): it keeps the ring and loses the grey. */
  free(on: boolean): void;
  /** Through with it. `done` closes it into a tick, false takes it away at once. */
  end(done: boolean): void;
}

/** How long the tick shows, with the closing before it (kit.css, .wait-ring.is-done). */
const TICK_MS = 720;
export const TICK = "M3.4 8.6l3.1 3.1 6.1-7";

interface Drawn {
  host: HTMLElement | null;
  node: HTMLElement;
  /** The icon it stands in for. */
  icon: Element | null;
  holders: number;
  done: boolean;
  ownBusy: HTMLElement | null;
  shape: string;
  over: boolean;
  watch?: MutationObserver;
}
const drawn = new WeakMap<Element, Drawn>();

/** The ring and its tick, in tags of their own: a screen's or theme's rule for the spans in a control never reaches them. */
function make(): HTMLElement {
  const node = document.createElement("wait-ring");
  node.className = "wait-ring";
  node.setAttribute("aria-hidden", "true");
  const spin = document.createElement("wait-arc");
  spin.className = "spin";
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"), path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", "wait-tick");
  path.setAttribute("d", TICK);
  path.setAttribute("pathLength", "1");
  svg.append(path);
  node.append(spin, svg);
  return node;
}

const seen = (el: Element) => { const r = el.getBoundingClientRect(); return r.width > 2 && r.height > 2 ? r : null; };

/** The picture of a card or row, or a button that is one: the biggest in it, `least` px at least. */
function pictureOf(el: HTMLElement, least: number): DOMRect | null {
  let best: DOMRect | null = null;
  for (const p of el.querySelectorAll("img, .avatar, .skel, [class*='-img']")) {
    const r = seen(p);
    if (r && r.width >= least && r.height >= least && (!best || r.width * r.height > best.width * best.height)) best = r;
  }
  return best;
}

let dot: CanvasRenderingContext2D | null = null;
/** Any CSS colour as red, green, blue and alpha, 0 to 255. */
function rgba(css: string): Uint8ClampedArray {
  dot ??= Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
  if (!dot) return new Uint8ClampedArray(4);
  dot.clearRect(0, 0, 1, 1);
  dot.fillStyle = css;
  dot.fillRect(0, 0, 1, 1);
  return dot.getImageData(0, 0, 1, 1).data;
}
/** How light a colour is, 0 to 1, as WCAG counts it. */
const light = ([r = 0, g = 0, b = 0]: Uint8ClampedArray) => {
  const part = (v: number) => (v / 255 <= .04045 ? v / 255 / 12.92 : ((v / 255 + .055) / 1.055) ** 2.4);
  return .2126 * part(r) + .7152 * part(g) + .0722 * part(b);
};
const WHITE = "#fff", BLACK = "#101010";
const contrast = (a: number, b: number) => (Math.max(a, b) + .05) / (Math.min(a, b) + .05);
/** The stronger of the two on something this light. */
const inkOn = (back: number) => (contrast(1, back) > contrast(.005, back) ? WHITE : BLACK);
/** What is painted behind `el`, a part of `host`, from it outwards: fills and gradients over each other until nothing shows
 *  through. Pictures are left out. Null when something always shows through. `own`: the host itself paints most of it. */
function behind(el: Element, host: Element): { fill: Uint8ClampedArray | null; own: boolean } {
  const sum = [0, 0, 0];
  let through = 1, own = false;
  for (let p: Element | null = el; p && through > .04; p = p.parentElement) {
    // the parts of a control that works fade (kit.css)
    const cs = getComputedStyle(p), inside = host.contains(p), faded = p !== host && inside && p.matches(".avatar, .badge, kbd") ? .55 : 1;
    // a gradient counts as the mean of its colours: "linear-gradient(rgb(…) 0%, color(srgb …) 45%), radial-gradient(…)".
    // One that draws a line or a corner (a small size, not repeated) doesn't
    const sizes = cs.backgroundSize.split(", "), repeats = cs.backgroundRepeat.split(", ");
    const fills = cs.backgroundImage.split(/,\s*(?=(?:repeating-)?(?:linear|radial|conic)-gradient\(|url\()/).filter((l, i) => {
      const wide = sizes[i % sizes.length]!.split(" ")[0]!, share = parseFloat(wide) / (wide.endsWith("%") ? 100 : p.clientWidth || 1);
      return l.includes("gradient(") && !(repeats[i % repeats.length] === "no-repeat" && share < .6);
    });
    for (const colours of [...fills.map((l) => l.match(/(?:rgba?|color|oklab|oklch|lab|lch)\([^()]*\)/g) ?? []), [cs.backgroundColor]]) {
      const all = colours.map(rgba), a = all.reduce((s, c) => s + c[3]!, 0) / 255;
      if (!a) continue;
      const share = through * faded * a / all.length;
      sum.forEach((_, i) => { sum[i]! += share * all.reduce((s, c) => s + c[i]! * c[3]!, 0) / 255 / a; });
      through -= share;
    }
    if (inside) own = through < .45;
  }
  return { fill: through > .3 ? null : new Uint8ClampedArray(sum.map((v) => v / (1 - through))), own };
}
/** An icon some themes cut out of a fill: the fill is the icon, not a plate under it. */
const isCut = (icon: Element) => { const m = getComputedStyle(icon).maskImage; return !!m && m !== "none"; };
/** The strongest ink for a ring that stands where `el` does on `host`. What the control paints itself counts. Around it,
 *  words that couldn't be read on what seems to be behind them are on something drawn another way (a ::before), and tell
 *  better what it is. */
function inkFor(el: Element, host: HTMLElement): string {
  const from = host.matches(".select") ? host.querySelector("select") ?? el : el !== host && isCut(el) ? el.parentElement! : el;
  const words = light(rgba(getComputedStyle(el).color)), { fill, own } = behind(from, host), back = fill ? light(fill) : 0;
  if (fill && (own || contrast(words, back) >= 2 || (words > .12 && words < .45))) return inkOn(back);
  return words > .18 ? WHITE : BLACK;
}
/** How much of its ink a greyed label keeps (kit.css). */
const LABEL = .7;
/** A label in an accent colour (a hovered button's) can be too dim to read once it's grey: it takes the strong ink too.
 *  [data-still] ends the control's fades (kit.css): one that turns from gold to black as the ring comes counts as black. */
function labelInk(el: HTMLElement) {
  el.style.removeProperty("--wait-ink");
  el.setAttribute("data-still", "");
  const words = rgba(getComputedStyle(el).color), { fill, own } = behind(el, el);
  el.removeAttribute("data-still");
  if (!fill || !own) return;
  const grey = new Uint8ClampedArray([0, 1, 2].map((i) => words[i]! * LABEL + fill[i]! * (1 - LABEL)));
  if (contrast(light(grey), light(fill)) < 4) el.style.setProperty("--wait-ink", inkOn(light(fill)));
}
/** The plate under a ring on a picture is the theme's surface; one that lets the picture through gets a black one. */
function plateColours(node: HTMLElement) {
  node.style.removeProperty("--ring-plate");
  const plate = rgba(getComputedStyle(node, "::before").backgroundColor), solid = plate[3]! > 200;
  if (!solid) node.style.setProperty("--ring-plate", BLACK);
  node.style.color = solid ? inkOn(light(plate)) : WHITE;
}
/** A plate for the ring on a knob: a light knob's own colour with black on it, else black with white on it. */
function knobColours(knob: HTMLElement, node: HTMLElement) {
  const back = rgba(getComputedStyle(knob).backgroundColor);
  const pale = (back[3] ?? 0) > 200 && light(back) > .3;
  node.style.setProperty("--knob-plate", pale ? `rgb(${back[0]} ${back[1]} ${back[2]})` : BLACK);
  node.style.setProperty("--knob-ink", pale ? BLACK : WHITE);
}

/** The words on a control: the box of their first line, and the size of their letters. */
function wordsOn(el: HTMLElement): { left: number; right: number; y: number; font: number } | null {
  const texts = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let line: { left: number; right: number; top: number; bottom: number; font: number } | null = null;
  for (let n = texts.nextNode(); n; n = texts.nextNode()) {
    if (!n.nodeValue?.trim() || n.parentElement?.closest(".wait-ring, .sr-only")) continue;
    const range = document.createRange();
    range.selectNodeContents(n);
    for (const r of range.getClientRects()) {
      if (r.width < 1) continue;
      if (!line) line = { left: r.left, right: r.right, top: r.top, bottom: r.bottom, font: parseFloat(getComputedStyle(n.parentElement!).fontSize) || 14 };
      else if (r.top < line.bottom - 2) { line.left = Math.min(line.left, r.left); line.right = Math.max(line.right, r.right); }
    }
  }
  return line && { left: line.left, right: line.right, y: (line.top + line.bottom) / 2, font: line.font };
}

/** The least room between the ring or the words and the control's edge, px. */
const EDGE = 2.5;
/** The ring before the first letter: how big it is, where, and how far the words slide to make room for it. Null where the
 *  control is too narrow for both. */
function beforeWords(el: HTMLElement, w: NonNullable<ReturnType<typeof wordsOn>>): { x: number; size: number; slide: number } | null {
  const b = el.getBoundingClientRect(), left = b.left + el.clientLeft, right = b.right - el.clientLeft;
  const size = Math.round(Math.max(11, Math.min(16, w.font * .85))), gap = Math.round(w.font * .36);
  // words in the middle stay in the middle with their ring; words at one side move no further than they have to
  const middle = Math.abs(w.left - left - (right - w.right)) <= 5;
  const slide = Math.max(middle ? (size + gap) / 2 : 0, left + EDGE + size + gap - w.left);
  if (w.right + slide > right - EDGE) return null;
  return { x: w.left + slide - gap - size / 2, size, slide };
}
const bareText = (el: HTMLElement) => [...el.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && !!n.nodeValue?.trim());

/** A ring the control draws itself, at the end of a row. This one takes its place, so it fills and ends like any other. */
const ownRing = (el: HTMLElement) => [...el.querySelectorAll(".spin")].find((s) => !s.closest(".img-wait, .wait-ring"));

/** Where on a picture the ring goes and how big: the middle, or the first place no tag lies over, a smaller one under rows
 *  of them. */
function clearOf(el: HTMLElement, pic: DOMRect): { x: number; y: number; size: number } {
  const full = Math.max(14, Math.min(30, Math.min(pic.width, pic.height) * .42)), small = Math.max(14, full * .52);
  const places = [[.5, .5, full], [.5, .72, full], [.72, .5, full], [.74, .74, full], [.5, .28, full], [.5, .85, small], [.82, .85, small]]
    .map(([fx, fy, size]) => ({ x: pic.left + pic.width * fx!, y: pic.top + pic.height * fy!, size: size! }));
  const free = (x: number, y: number) => { const top = document.elementFromPoint(x, y); return !top || el.contains(top) || top.contains(el); };
  // a cross over the ring and its plate, close enough together to meet a low tag
  return places.find(({ x, y, size }) => [0, -.8, -.4, .4, .8].every((k) => free(x + k * size, y) && free(x, y + k * size))) ?? places[0]!;
}

type Spot = { at: "knob" | "box" | "icon" | "picture" | "words" | "bare" | "end" | "point"; into: HTMLElement; icon?: Element; x: number | null; y: number; size: number; slide?: number };
/** Where on the control the ring goes. `px`, `py`: where the pointer was. */
function spotOn(el: HTMLElement, px: number | null, py: number | null): Spot {
  const knob = el.matches("label.toggle") ? el.querySelector<HTMLElement>(".toggle-knob") : null;
  // as tall as the track lets it be: some knobs are a thin bar or a small dot
  if (knob) return { at: "knob", into: knob, x: null, y: 0, size: Math.max(12, (knob.parentElement?.clientHeight ?? 16) - 5) };
  const tickBox = el.matches("label.check") ? el.querySelector<HTMLElement>(".check-box") : null;
  if (tickBox) return { at: "box", into: tickBox, x: null, y: 0, size: 12 };
  const r = el.getBoundingClientRect();
  if (el.matches("input, textarea")) return { at: "end", into: el.parentElement!, x: r.right - 18, y: r.top + Math.min(r.height / 2, 20), size: 14 };
  const words = r.height <= 52 ? wordsOn(el) : null;
  const pic = r.height > 40 || r.width > 150 || !words ? pictureOf(el, words ? 24 : 18) : null;
  // a small control with an icon: the first one that shows
  const icon = ownRing(el) ?? (pic ? undefined : [...el.querySelectorAll("svg.i")].find((i) => { const b = seen(i); return b && b.width < 44; }));
  if (icon) {
    const b = icon.getBoundingClientRect(), drawnWidth = parseFloat(getComputedStyle(icon).width) || b.width;
    return { at: "icon", into: el, icon, x: b.left + b.width / 2, y: b.top + b.height / 2, size: Math.max(13, Math.min(drawnWidth, 26)) };
  }
  if (pic) return { at: "picture", into: el, ...clearOf(el, pic) };
  const before = words && beforeWords(el, words);
  if (words && before) return { at: "words", into: el, x: before.x, y: words.y, size: before.size, slide: before.slide };
  return withoutWords(el, r, px, py);
}

/** No room before the words: a card or a wide row has the ring where the pointer was, a button has it alone. */
function withoutWords(el: HTMLElement, r: DOMRect, px: number | null, py: number | null): Spot {
  if (r.height > 52 || r.width > 200) return { at: "point", into: el, x: px !== null && px >= r.left && px <= r.right ? px : r.left + 22, y: py !== null && py >= r.top && py <= r.bottom ? py : r.top + r.height / 2, size: Math.min(18, r.height - 6) };
  return { at: "bare", into: el, x: null, y: 0, size: Math.max(13, Math.min(18, r.height - 8)) };
}

/** Make room before the words, or give it back (0). False where the control can't make it without changing size. */
function slideWords(el: HTMLElement, by: number): boolean {
  el.style.removeProperty("--wait-slide");
  if (el.hasAttribute("data-wait-pad")) { el.style.paddingLeft = el.style.paddingRight = ""; el.removeAttribute("data-wait-pad"); }
  if (!by) return true;
  if (!bareText(el)) { el.style.setProperty("--wait-slide", `${by}px`); return true; }
  // letters straight in the control move by its padding: as much more on the left as less on the right
  const cs = getComputedStyle(el), was = [el.offsetWidth, el.offsetHeight, wordsOn(el)?.left ?? 0] as const;
  const [left, right] = [parseFloat(cs.paddingLeft), parseFloat(cs.paddingRight)];
  el.setAttribute("data-wait-pad", "");
  el.style.paddingLeft = `${left + by}px`;
  el.style.paddingRight = `${Math.max(0, right - by)}px`;
  if (el.offsetWidth === was[0] && el.offsetHeight === was[1] && (wordsOn(el)?.left ?? 0) - was[2] > by - 1) return true;
  slideWords(el, 0);
  return false;
}

/** The ring stands on what the control paints itself. */
const onControl = (node: HTMLElement) => ["icon", "words", "bare"].includes(node.dataset.at ?? "");

/** The control was switched off or on under its ring, and a theme may paint that another way: black words picked for a gold
 *  button can't be read on the dark one it turns into. */
function inkAgain(d: Drawn, el: HTMLElement) {
  labelInk(el);
  if (onControl(d.node)) d.node.style.color = inkFor(d.icon ?? el, el);
}

function put(d: Drawn, el: HTMLElement, px: number | null, py: number | null) {
  // measured as the control is without the ring
  slideWords(el, 0);
  labelInk(el);
  delete el.dataset.ring;
  const { node } = d;
  let s = spotOn(el, px, py);
  if (s.slide && !slideWords(el, s.slide)) s = withoutWords(el, el.getBoundingClientRect(), px, py);
  if (d.icon && d.icon !== s.icon) d.icon.classList.remove("under-ring", "is-cut");
  d.icon = s.icon ?? null;
  d.icon?.classList.add("under-ring");
  d.icon?.classList.toggle("is-cut", isCut(d.icon));
  node.dataset.at = s.at;
  el.dataset.ring = s.at;
  if (node.parentElement !== s.into) s.into.append(node);
  if (getComputedStyle(s.into).position === "static") s.into.setAttribute("data-wait-in", "");
  if (s.at === "knob") knobColours(s.into, node);
  else if (s.at === "picture" || s.at === "point") plateColours(node);
  else node.style.color = onControl(node) ? inkFor(s.icon ?? el, el) : "";
  node.style.setProperty("--ring-size", `${s.size}px`);
  if (s.x === null) { node.style.left = node.style.top = ""; return; }
  // in the box's own pixels: something around it may be scaled
  const b = s.into.getBoundingClientRect(), k = s.into.offsetWidth ? b.width / s.into.offsetWidth : 1;
  node.style.left = `${(s.x - b.left) / k - s.into.clientLeft + s.into.scrollLeft}px`;
  node.style.top = `${(s.y - b.top) / k - s.into.clientTop + s.into.scrollTop}px`;
}

/** What the ring's place was worked out for: the control's size and its words. */
const shapeOf = (el: HTMLElement) => `${el.offsetWidth}x${el.offsetHeight} ${!!ownRing(el)} ${el.textContent}`;

/** The ring on `el`, or at a point of the window when the place that was pressed isn't a control. */
export function drawRing(el: HTMLElement | null, px: number | null, py: number | null): Ring {
  let d = el ? drawn.get(el) : undefined;
  if (!d || d.over) {
    if (el && d) clear(d, el);
    d = { host: el, node: make(), icon: null, holders: 0, done: false, ownBusy: null, shape: "", over: false };
    if (el) {
      drawn.set(el, d);
      put(d, el, px, py);
      d.shape = shapeOf(el);
      el.setAttribute("data-wait", "");
      const now = d;
      d.watch = new MutationObserver(() => inkAgain(now, el));
      d.watch.observe(el, { attributeFilter: ["disabled", "class"] });
      const busy = el.matches("label") ? el.querySelector("input") ?? el : el;
      if (busy.getAttribute("aria-busy") !== "true") { busy.setAttribute("aria-busy", "true"); d.ownBusy = busy; }
    } else {
      d.node.dataset.at = "loose";
      d.node.style.left = `${px ?? window.innerWidth / 2}px`;
      d.node.style.top = `${py ?? window.innerHeight / 2}px`;
      d.node.style.setProperty("--ring-size", "18px");
      (document.querySelector(".app, .ov, .setup") ?? document.body).append(d.node);
      plateColours(d.node);
    }
  }
  const mine = d;
  mine.holders++;
  let ended = false;
  return {
    progress(v) {
      // what it lies on changed size or drew itself again
      if (el && !mine.over && (!mine.node.isConnected || shapeOf(el) !== mine.shape || (mine.icon && !mine.icon.classList.contains("under-ring")))) { put(mine, el, px, py); mine.shape = shapeOf(el); }
      if (v === null) { mine.node.removeAttribute("data-far"); mine.node.style.removeProperty("--ring-p"); }
      else { mine.node.setAttribute("data-far", ""); mine.node.style.setProperty("--ring-p", String(Math.max(.03, v))); }
    },
    pulse() { pulse(mine.node); },
    free(on) { if (el && !mine.over) el.setAttribute("data-wait", on ? "free" : ""); },
    end(done) {
      if (ended) return;
      ended = true;
      mine.done ||= done;
      if (--mine.holders > 0 || mine.over) return;
      mine.over = true;
      // a row whose own ring is gone already shows what came of it there
      if (!mine.done || (el && !el.isConnected) || (mine.icon?.matches(".spin") && !mine.icon.isConnected)) { clear(mine, el); return; }
      mine.node.classList.remove("pulse");
      mine.node.classList.add("is-done");
      unbusy(mine);
      el?.setAttribute("data-wait", "done");
      window.setTimeout(() => { if (!el || drawn.get(el) === mine) clear(mine, el); }, TICK_MS);
    },
  };
}

function pulse(node: HTMLElement) {
  node.classList.remove("pulse");
  void node.offsetWidth;
  node.classList.add("pulse");
  window.setTimeout(() => node.classList.remove("pulse"), 520);
}

function unbusy(d: Drawn) { d.ownBusy?.removeAttribute("aria-busy"); d.ownBusy = null; }

function clear(d: Drawn, el: HTMLElement | null) {
  d.over = true;
  d.watch?.disconnect();
  unbusy(d);
  d.node.parentElement?.removeAttribute("data-wait-in");
  d.node.remove();
  d.icon?.classList.remove("under-ring", "is-cut");
  if (!el || drawn.get(el) !== d) return;
  drawn.delete(el);
  el.removeAttribute("data-wait");
  el.removeAttribute("data-ring");
  el.style.removeProperty("--wait-ink");
  slideWords(el, 0);
}

/** A press on `el` while it carries a ring: still on it. */
export function pulseRing(el: Element) { const d = drawn.get(el); if (d && !d.over) pulse(d.node); }

/** The ring said `aria-busy` for `el`, not the app. */
export const ringSaysBusy = (el: Element) => !!drawn.get(el)?.ownBusy;

/** A key or the controller pressed `el`: it shows the pressed look a mouse button would have given it. */
export function flashPress(el: HTMLElement) {
  el.setAttribute("data-press", "");
  window.setTimeout(() => el.removeAttribute("data-press"), 130);
}
