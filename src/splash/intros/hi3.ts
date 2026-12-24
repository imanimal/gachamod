// Honkai Impact 3rd's opening: the bridge's Attack key as a hatch. One hexagon stands in the middle of the dark with
// its six neighbours around it. Its broken outline runs together, light climbs up inside it, and then the hatch
// opens: six blades slide outward, so the app shows through a hexagon that grows to the corners, its rim bright and the
// neighbours riding along. The blades are flat colour and only move by transforms. In another theme the night, ink and
// cyan are that theme's background, text and colour. Owner: SHELL area.
import type { First, Intro, View } from "../types";
import { fade, plate } from "../draw";
import { rgbOf } from "../tint";

const BG = "#13152a";
const INK = "#f1f1f4";
const CYAN = "#4fd2f7";
const GEIST = `"Geist", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;

/** Total length (ms). Every piece runs on this one timeline, with keyframes at absolute times. */
const T = 1400;
/** When the blades start to move, and when the hexagon has passed the corners. */
const OPEN = 470;
const WIDE = 1270;
const BLADES = [0, 60, 120, 180, 240, 300];
const NS = "http://www.w3.org/2000/svg";

type Key = [ms: number, frame: Keyframe];
/** One element's whole part, as keyframes at absolute times; the last one holds to the end. */
const track = (target: Element, keys: Key[]) => {
  const frames: Keyframe[] = keys.map(([ms, f]) => ({ ...f, offset: ms / T }));
  const last = keys[keys.length - 1];
  if (last && last[0] < T) frames.push({ ...last[1], easing: "linear", offset: 1 });
  return target.animate(frames, { duration: T, fill: "both" });
};
const add = (parent: HTMLElement, cls: string) => {
  const e = document.createElement("i");
  e.className = cls;
  parent.append(e);
  return e;
};

/** A flat-topped hexagon's corners, `r` from the middle. */
const hex = (r: number) => BLADES.map((a) => { const w = (a * Math.PI) / 180; return `${(Math.cos(w) * r).toFixed(1)},${(Math.sin(w) * r).toFixed(1)}`; }).join(" ");

/** How far the light in the key stands below its place at first. */
const LOW = 86;

/** Before it plays: the key as the opening finds it, a light running round its edge and the tip's icon in it, like a
    skill's on the bridge. */
function first({ W, H, u, tint }: View): First {
  const bg = tint?.bg ?? BG, ink = tint?.ink ?? INK, cyan = tint?.mark ?? CYAN;
  const path = (r: number) => new Path2D(`M${hex(r).replaceAll(" ", "L")}Z`);
  return {
    bg,
    // the key of `build`, drawn with hi3.css's colours
    scene(g) {
      g.fillStyle = bg;
      g.fillRect(0, 0, W, H);
      g.save();
      g.translate(W / 2, H / 2);
      g.save();
      g.clip(path(56));
      g.fillStyle = fade(cyan, 0.55);
      g.fillRect(-60, LOW - 50, 120, 100);
      g.rotate(Math.PI / 4);
      g.fillStyle = fade(ink, 0.22);
      for (let x = -84; x < 84; x += 7) g.fillRect(x, -84, 0.7, 168);
      g.restore();
      g.lineWidth = 2.4; g.strokeStyle = cyan;
      g.stroke(path(56));
      // six dashes, one from each corner: a side is as long as the radius
      g.setLineDash([66 * 0.6, 66 * 0.4]);
      g.lineWidth = 1.2; g.strokeStyle = fade(ink, 0.6);
      g.stroke(path(66));
      g.restore();
    },
    // (the key's size goes by the window's pixels)
    ring: { r: 56 / u, w: 2.4 / u, color: ink, sides: 6, rest: 0, turn: 1.4 },
    name: { font: ["700", 34, GEIST], ink, y: -57 / u - 38 },
    tip: { font: ["400", 17, GEIST], ink: fade(ink, 0.86), y: 57 / u + 34, lead: 29 },
    icon: { size: 30, ink, at: "ring" },
    key: { font: ["600", 13, GEIST], ink, h: 21, pad: 7, plate(g, x, y, w, h) { plate(g, x, y, w, h, 1, fade(ink, 0.14)); } },
  };
}

export const intro: Intro = {
  bg: BG,
  ink: INK,
  length: T,
  from: 40,
  first,

  build({ stage, tint }) {
    if (tint) stage.style.setProperty("--hi3-cyan", tint.mark);
    const turned = (cls: string, a: number) => { const e = add(stage, cls); e.style.setProperty("--a", `${a}deg`); return e; };
    for (const a of BLADES) {
      const b = turned("hi3-blade", a);
      add(b, "hi3-rim");
      add(b, "hi3-line");
    }
    // the neighbours ride along on top: under the blades drawn later they would be hidden
    for (const a of BLADES) add(turned("hi3-arm", a), "hi3-next");
    const key = document.createElementNS(NS, "svg");
    key.setAttribute("class", "hi3-key");
    key.setAttribute("viewBox", "-80 -80 160 160");
    key.innerHTML = `<defs><clipPath id="hi3-in"><polygon points="${hex(56)}"/></clipPath><pattern id="hi3-hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0v7"/></pattern></defs>`
      + `<g clip-path="url(#hi3-in)"><rect class="hi3-fill" x="-60" y="-50" width="120" height="100"/><rect class="hi3-hatch" x="-60" y="-50" width="120" height="100" fill="url(#hi3-hatch)"/></g>`
      + `<polygon class="hi3-edge" points="${hex(56)}"/><polygon class="hi3-out" points="${hex(66)}" pathLength="60"/>`;
    stage.append(key);
    add(stage, "hi3-code");
  },

  async play({ stage, app, tint }) {
    const bg = tint?.bg ?? BG;
    /** How far a blade goes until the hexagon between them has passed the window's corners. */
    const far = Math.hypot(innerWidth, innerHeight) / 2 + 40;
    stage.style.setProperty("--far", `${far}px`);
    const all: Animation[] = [];
    const each = (sel: string, keys: Key[]) => stage.querySelectorAll(sel).forEach((e) => { all.push(track(e, keys)); });
    const move = "cubic-bezier(.62,0,.24,1)";

    // the outline runs together and the light climbs
    each(".hi3-out", [[0, { strokeDasharray: "6 4", strokeDashoffset: "0", opacity: 0.6 }], [60, { strokeDasharray: "6 4", strokeDashoffset: "0", opacity: 0.6, easing: move }], [400, { strokeDasharray: "10 0", strokeDashoffset: "10", opacity: 1 }]]);
    each(".hi3-fill", [[0, { transform: `translateY(${LOW}px)` }], [100, { transform: `translateY(${LOW}px)`, easing: "cubic-bezier(.4,0,.3,1)" }], [440, { transform: "translateY(0px)" }]]);
    each(".hi3-code", [[0, { transform: "scaleX(.1)", opacity: 0 }], [80, { transform: "scaleX(.1)", opacity: 0, easing: "cubic-bezier(.2,.8,.2,1)" }], [330, { transform: "scaleX(1)", opacity: 0.6 }], [OPEN, { transform: "scaleX(1)", opacity: 0.6 }], [OPEN + 150, { transform: "scaleX(1.5)", opacity: 0 }]]);
    each(".hi3-next", [[0, { opacity: 0 }], [90, { opacity: 0 }], [360, { opacity: 0.55 }], [OPEN + 260, { opacity: 0.55 }], [WIDE - 120, { opacity: 0 }]]);

    // the hatch: the key melts into the opening, whose rim starts where the key's edge was
    each(".hi3-key", [[0, { opacity: 1, transform: "none" }], [OPEN, { opacity: 1, transform: "none", easing: "ease-in" }], [OPEN + 190, { opacity: 0, transform: "scale(1.35)" }]]);
    all.push(track(stage, [[0, { backgroundColor: bg }], [OPEN, { backgroundColor: bg, easing: "step-end" }], [OPEN + 1, { backgroundColor: `rgb(${rgbOf(bg).join(" ")} / 0)` }]]));
    stage.querySelectorAll<HTMLElement>(".hi3-blade, .hi3-arm").forEach((b) => {
      const turn = `rotate(${b.style.getPropertyValue("--a")})`;
      all.push(track(b, [[0, { transform: `${turn} translateY(0px)` }], [OPEN, { transform: `${turn} translateY(0px)`, easing: move }], [WIDE, { transform: `${turn} translateY(${far}px)` }]]));
    });
    // as long as the side of the hexagon it belongs to, all the way out
    each(".hi3-rim, .hi3-line", [[0, { transform: "scaleX(0)", opacity: 1 }], [OPEN, { transform: "scaleX(0)", opacity: 1, easing: move }], [WIDE, { transform: "scaleX(1)", opacity: 1 }]]);

    // the app settles from a little close to its place
    all.push(track(app, [[0, { transform: "scale(1.03)" }], [OPEN, { transform: "scale(1.03)", easing: "cubic-bezier(.2,.7,.2,1)" }], [T - 20, { transform: "none" }]]));

    await Promise.all(all.map((a) => a.finished.catch(() => {})));
  },
};
