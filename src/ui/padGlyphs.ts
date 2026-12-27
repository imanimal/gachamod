// The controller's buttons as drawings of our own: plain shapes in the theme's colours and line weight (ui/pad.css), no
// console maker's artwork. A glyph is a list of shapes, so React (ui/Pad.tsx) and the tips, which are plain DOM
// (lib/keys.ts), draw the same one. Every glyph is 24 high; bumpers, triggers and the pair of sticks are wider.
// Classes: padb-cap the button, padb-ink what's written on it (a line), padb-dot the same filled, padb-lit the part that is
// pressed or meant, padb-lit-ink what's written on that, padb-out an arrow beside the button, padb-trim a second line inside
// the edge (a theme shows it).
// padb-round and padb-cut are the soft and the angular outline of a bumper; a theme with cut corners swaps them.
import { isSticks, padWords, type PadButton, type PadCombo, type PadKeys, type PadKind } from "../lib/pad";

export type Shape = [tag: "path" | "circle" | "rect", cls: string, at: Record<string, string | number>];
export interface Glyph { w: number; shapes: Shape[] }

// letters 10 high, absolute M, L and C only: [width, path]
const LETTERS: Record<string, [number, string]> = {
  A: [8, "M0 10L4 0L8 10M1.5 6.7L6.5 6.7"], B: [6.8, "M0 0L0 10M0 0L3.6 0C6.6 0 6.6 4.7 3.6 4.7L0 4.7M3.6 4.7C7.8 4.7 7.8 10 3.8 10L0 10"],
  X: [7.2, "M0 0L7.2 10M7.2 0L0 10"], Y: [7.6, "M0 0L3.8 5.2L7.6 0M3.8 5.2L3.8 10"], L: [5.2, "M0 0L0 10L5.2 10"],
  R: [6.6, "M0 10L0 0L3.6 0C7.2 0 7.2 5.4 3.6 5.4L0 5.4M3.4 5.4L6.6 10"], T: [6.8, "M0 0L6.8 0M3.4 0L3.4 10"],
  1: [2.6, "M0 2.2L2.6 0L2.6 10"], 2: [5.6, "M.1 2.6C.5 -.9 5.6 -.9 5.4 2.8C5.3 5 1.4 7 0 10L5.6 10"],
};
/** A path of LETTERS with its corner at x, y, `k` times as big. */
const put = (d: string, x: number, y: number, k: number) => {
  let i = 0;
  return d.replace(/-?\d*\.?\d+/g, (n) => String(Math.round((Number(n) * k + (i++ % 2 ? y : x)) * 100) / 100).concat(" ")).replace(/ (?=[A-Z]|$)/g, "");
};
/** Words around a middle point, `h` high. */
const write = (text: string, cx: number, cy: number, h: number, cls = "padb-ink"): Shape => {
  const k = h / 10, gap = 2.9 * k, all = [...text].map((c) => LETTERS[c]!);
  let x = cx - (all.reduce((s, [w]) => s + w * k, 0) + gap * (all.length - 1)) / 2;
  return ["path", cls, { d: all.map(([w, d]) => { const at = put(d, x, cy - h / 2, k); x += w * k + gap; return at; }).join("") }];
};
const ink = (d: string, cls = "padb-ink"): Shape => ["path", cls, { d }];
const round = (cls: string, cx: number, cy: number, r: number): Shape => ["circle", cls, { cx, cy, r }];
const face = (on: Shape[]): Glyph => ({ w: 24, shapes: [round("padb-cap", 12, 12, 10.6), round("padb-trim", 12, 12, 8.6), ...on] });

const PLUS = "M10 1.6H14Q16 1.6 16 3.6V8H20.4Q22.4 8 22.4 10V14Q22.4 16 20.4 16H16V20.4Q16 22.4 14 22.4H10Q8 22.4 8 20.4V16H3.6Q1.6 16 1.6 14V10Q1.6 8 3.6 8H8V3.6Q8 1.6 10 1.6Z";
/** One way of the D-pad, drawn for up and turned. */
const ARM = "M10 1.6H14Q16 1.6 16 3.6V8L12 12L8 8V3.6Q8 1.6 10 1.6Z", TIP = "M12 3.6L14.3 6.7H9.7Z";
const TURN = { up: 0, right: 90, down: 180, left: 270 };
const turned = (cls: string, d: string, by: keyof typeof TURN): Shape => ["path", cls, { d, transform: `rotate(${TURN[by]} 12 12)` }];
const WAYS = Object.keys(TURN) as Array<keyof typeof TURN>;

// a bumper is a low bar, a trigger a high one with a round back; the right ones are the left ones mirrored
const BAR = { round: "M2 17.6V11.2C2 6.6 5.2 4.6 9.6 4.6H27.4Q30 4.6 30 7.2V17.6Q30 19.4 28.2 19.4H3.8Q2 19.4 2 17.6Z", cut: "M2 19.4V9.8L7.4 4.6H30V19.4Z" };
const PULL = { round: "M2 20.4V13C2 5.6 7 1.6 14 1.6H27.2Q30 1.6 30 4.4V20.4Q30 22.4 28 22.4H4Q2 22.4 2 20.4Z", cut: "M2 22.4V10.6L11 1.6H30V22.4Z" };
const shoulder = (shape: typeof BAR, right: boolean, text: string, y: number): Glyph => {
  const at: Record<string, string> = right ? { transform: "translate(32 0) scale(-1 1)" } : {};
  return { w: 32, shapes: [["path", "padb-cap padb-round", { d: shape.round, ...at }], ["path", "padb-cap padb-cut", { d: shape.cut, ...at }], write(text, 16, y, 8.6)] };
};
/** A stick seen from above: moved, with a tip each way, or pressed in, lit with an arrow onto it. */
const stick = (l: string): Glyph => ({ w: 24, shapes: [round("padb-cap", 12, 12, 7.4), ...WAYS.map((w) => turned("padb-out", "M12 .9L14.4 3.6H9.6Z", w)), write(l, 12, 12, 7)] });
const push = (l: string, cx: number): Shape[] => [round("padb-lit", cx, 15.2, 7.4), ink(`M${cx - 3.6} .9H${cx + 3.6}L${cx} 5.7Z`, "padb-out"), write(l, cx, 15.2, 7, "padb-lit-ink")];

const LINES = ink("M7.6 8.2H16.4M7.6 12H16.4M7.6 15.8H16.4");
const XBOX: Record<PadButton, Glyph> = {
  a: face([write("A", 12, 11.7, 9.8)]), b: face([write("B", 12.2, 12, 9.4)]), x: face([write("X", 12, 12, 9.4)]), y: face([write("Y", 12, 12.3, 9.6)]),
  lb: shoulder(BAR, false, "LB", 12.1), rb: shoulder(BAR, true, "RB", 12.1), lt: shoulder(PULL, false, "LT", 12.8), rt: shoulder(PULL, true, "RT", 12.8),
  ls: stick("L"), rs: stick("R"), l3: { w: 24, shapes: push("L", 12) }, r3: { w: 24, shapes: push("R", 12) },
  view: face([ink("M9.2 13.4H6.8V7.2H14V9.6M9.8 10.4H17.2V16.6H9.8Z")]), menu: face([LINES]), guide: face([round("padb-dot", 12, 12, 3.4)]),
  dpad: { w: 24, shapes: [ink(PLUS, "padb-cap"), ...WAYS.map((w) => turned("padb-dot", TIP, w))] },
  ...(Object.fromEntries(WAYS.map((w) => [w, { w: 24, shapes: [ink(PLUS, "padb-cap"), turned("padb-lit", ARM, w), turned("padb-lit-dot", TIP, w)] }])) as Record<keyof typeof TURN, Glyph>),
};
const PS: Partial<Record<PadButton, Glyph>> = {
  a: face([ink("M7.8 7.8L16.2 16.2M16.2 7.8L7.8 16.2")]), b: face([round("padb-ink", 12, 12, 4.8)]), x: face([ink("M7.8 7.8H16.2V16.2H7.8Z")]), y: face([ink("M12 6.4L17 15H7Z")]),
  lb: shoulder(BAR, false, "L1", 12.1), rb: shoulder(BAR, true, "R1", 12.1), lt: shoulder(PULL, false, "L2", 12.8), rt: shoulder(PULL, true, "R2", 12.8),
  view: face([ink("M8.4 17V11.6M12 14V6.6M15.6 17V11.6")]),
};
const BOTH: Glyph = { w: 36, shapes: [...push("L", 9), ...push("R", 27)] };

export const glyphOf = (b: PadButton, kind: PadKind): Glyph => (kind === "ps" ? PS[b] : undefined) ?? XBOX[b];
/** The pictures of buttons held together: one each, or the pair of sticks as one. */
export const glyphsOf = (c: PadCombo, kind: PadKind): Glyph[] => (isSticks(c) ? [BOTH] : c.map((b) => glyphOf(b, kind)));

const SVG = "http://www.w3.org/2000/svg";
/** Buttons as plain DOM, for the tips. The words beside them are what a screen reader gets. */
export function padDom(keys: PadKeys, kind: PadKind): HTMLElement {
  const box = document.createElement("span");
  box.className = "padk";
  box.setAttribute("role", "img");
  box.setAttribute("aria-label", padWords(keys, kind));
  for (const c of keys) {
    const one = box.appendChild(document.createElement("span"));
    one.className = "padk-c";
    glyphsOf(c, kind).forEach((g, i) => {
      if (i) { const plus = one.appendChild(document.createElement("span")); plus.className = "padk-plus"; plus.textContent = "+"; }
      const svg = document.createElementNS(SVG, "svg");
      svg.setAttribute("class", "padb");
      svg.setAttribute("viewBox", `0 0 ${g.w} 24`);
      svg.style.setProperty("--padb-ar", String(g.w / 24));
      for (const [tag, cls, at] of g.shapes) {
        const el = svg.appendChild(document.createElementNS(SVG, tag));
        el.setAttribute("class", cls);
        for (const [k, v] of Object.entries(at)) el.setAttribute(k, String(v));
      }
      one.appendChild(svg);
    });
  }
  return box;
}
