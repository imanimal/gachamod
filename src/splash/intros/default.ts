// The Default theme's opening, in grey glass, on Default's background: "gachamod" comes into focus letter by letter, with
// a short bar in the game's colour beside it
// (the mark the sidebar puts on the open page). Then the screen turns to frosted glass with the app showing through,
// the word lifts off, and the frost clears to the app. The frost is the app itself blurred (a filter the compositor
// runs) under the stage's colour thinning out, never a backdrop blur, which drops frames when it fades. With the GPU
// option off the app isn't blurred, so the glass just thins out. In another theme the grey is that theme's background
// and text, and the bar its colour. Owner: SHELL area.
import type { First, Intro, View } from "../types";
import { fade, plate } from "../draw";

const WORD = "gachamod";
const GEIST = `"Geist", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;
/** Each letter comes into focus this long after the one before. */
const STAGGER = 32;
const LETTERS_IN = 150;
const LETTER = 460;
/** The bar grows beside the word. */
const BAR_IN = 560;
/** The screen frosts over (the app shows through, blurred), then clears. */
const FROST = 760;
const FROSTED = 1000;
const CLEAR = 1560;
/** The word lifts off, and the app settles from a little close. */
const WORD_OUT = 1050;
const APP_IN = 900;

const OUT = "cubic-bezier(.2, .7, .2, 1)";

/** The mark's colour: Default's own (the game's colour, made to read on the background), else the game's colour. */
function markColor(): string {
  const r = document.documentElement;
  const cs = getComputedStyle(r);
  return (r.dataset.theme === "default" && cs.getPropertyValue("--sig").trim()) || cs.getPropertyValue("--game-accent").trim() || "#8b7cff";
}

/** "rgb(16, 16, 18)" at an alpha, for fading the stage without a jump in colour. */
function alpha(color: string, a: number): string {
  const m = /rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)/.exec(color);
  return m ? `rgb(${m[1]} ${m[2]} ${m[3]} / ${a})` : `rgb(16 16 18 / ${a})`;
}

/** Before it plays: the word with its bar over the ring, small, in Geist. */
function first({ W, H, scheme, tint }: View): First {
  const bg = tint?.bg ?? (scheme === "light" ? "#fbfbfb" : "#101012"), ink = tint?.ink ?? (scheme === "light" ? "#18181b" : "#f2f2f3");
  const name: First["name"] = { font: ["600", 34, GEIST], ink, y: -60, space: -0.045 };
  return {
    bg,
    scene(g) { g.fillStyle = bg; g.fillRect(0, 0, W, H); },
    ring: { r: 21, w: 2.6, color: ink },
    name,
    tip: { font: ["450", 17, GEIST], ink: fade(ink, 0.78), y: 52, lead: 28, space: 0.005 },
    icon: { size: 24, ink: fade(ink, 0.6), at: "ring" },
    key: { font: ["550", 13.6, GEIST], ink: fade(ink, 0.78), h: 21, pad: 6, plate(g, x, y, w, h) { plate(g, x, y, w, h, 6, null, fade(ink, 0.26)); } },
    around(g) {
      const [weight, px, family] = name.font;
      g.font = `${weight} ${px}px ${family}`; g.letterSpacing = `${name.space! * px}px`;
      const wide = g.measureText(WORD).width;
      g.fillStyle = tint?.mark ?? markColor();
      g.beginPath(); g.roundRect(-wide / 2 - 0.375 * px, name.y - 0.45 * px, 0.075 * px, 0.72 * px, px); g.fill();
    },
  };
}

export const intro: Intro = {
  length: CLEAR,
  from: LETTERS_IN - 20,
  first,

  build({ stage, tint }) {
    stage.style.setProperty("--gl-mark", tint?.mark ?? markColor());
    const grain = document.createElement("div");
    grain.className = "gl-grain";
    const word = document.createElement("div");
    word.className = "gl-word";
    word.setAttribute("aria-hidden", "true");
    const bar = document.createElement("span");
    bar.className = "gl-bar";
    word.append(bar, ...[...WORD].map((ch) => {
      const s = document.createElement("span");
      s.className = "gl-ch";
      s.textContent = ch;
      return s;
    }));
    stage.append(grain, word);
  },

  async play({ stage, app }) {
    const word = stage.querySelector<HTMLElement>(".gl-word");
    const bar = stage.querySelector<HTMLElement>(".gl-bar");
    const grain = stage.querySelector<HTMLElement>(".gl-grain");
    const letters = [...stage.querySelectorAll<HTMLElement>(".gl-ch")];
    const bg = getComputedStyle(stage).backgroundColor;
    const gpu = document.documentElement.dataset.gpu !== "off";
    const at = (delay: number, duration: number, easing = OUT): KeyframeAnimationOptions => ({ delay, duration, easing, fill: "both" });
    const all: Animation[] = [];

    letters.forEach((s, i) => all.push(s.animate(
      [{ opacity: 0, filter: "blur(12px)", transform: "translateY(.2em)" }, { opacity: 1, filter: "blur(0px)", transform: "none" }],
      at(LETTERS_IN + i * STAGGER, LETTER))));
    if (bar) all.push(bar.animate([{ transform: "scaleY(0)" }, { transform: "none" }], at(BAR_IN, 260)));
    if (word) all.push(word.animate([{ opacity: 1, filter: "blur(0px)", transform: "none" }, { opacity: 0, filter: "blur(10px)", transform: "scale(1.05)" }],
      at(WORD_OUT, 340, "cubic-bezier(.4, 0, 1, 1)")));

    // the glass: solid until FROST, see-through at FROSTED with the app blurred under it, then clear
    all.push(stage.animate([
      { offset: 0, backgroundColor: alpha(bg, 1) },
      { offset: FROST / CLEAR, backgroundColor: alpha(bg, 1), easing: "ease-out" },
      { offset: FROSTED / CLEAR, backgroundColor: alpha(bg, 0.45), easing: "cubic-bezier(.4, 0, .2, 1)" },
      { offset: 1, backgroundColor: alpha(bg, 0) },
    ], { duration: CLEAR, fill: "both" }));
    // (the grain comes in with the letters: the first screen before has none)
    if (grain) all.push(grain.animate([
      { offset: 0, opacity: 0 }, { offset: LETTERS_IN / CLEAR, opacity: 0 }, { offset: (LETTERS_IN + LETTER) / CLEAR, opacity: 1 },
      { offset: FROSTED / CLEAR, opacity: 1, easing: "ease-in" }, { offset: 1, opacity: 0 },
    ], { duration: CLEAR, fill: "both" }));
    // the app under the glass: blurred and a little close, then sharp as the glass clears
    const blur = (px: number, sat: number) => (gpu ? { filter: `blur(${px}px) saturate(${sat})` } : {});
    all.push(app.animate([
      { offset: 0, transform: "scale(1.025)", ...blur(24, 1.25) },
      { offset: APP_IN / CLEAR, transform: "scale(1.025)", ...blur(24, 1.25), easing: OUT },
      { offset: 1, transform: "none", ...blur(0, 1) },
    ], { duration: CLEAR, fill: "both" }));

    await Promise.all(all.map((a) => a.finished));
  },
};
