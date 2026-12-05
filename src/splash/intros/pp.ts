// Petit Planet's opening, a drop from the night sky through the clouds. The hold screen is the sky from the official
// site with small dots and a few twinkling honey stars. On play the tip lifts away, the sky slides up and off with a
// band of cream cloud on its bottom edge, and the app rises a little into place under the cloud. Everything moves with
// transforms on the stage; #root only moves. In another theme the sky is that theme's background with its colour for
// the honey and its text for the cream. Owner: SHELL area.
import type { Intro, IntroTint } from "../types";
import { mixHex, rgbOf } from "../tint";

const BG = "#1b2554";
const INK = "#f6f0d8";

/** Total length of the opening (ms); every piece runs on this one timeline. */
const T = 1300;
/** When the sky starts to rise, and when it is gone. */
const RISE = 220;
const GONE = 1150;
/** How far the cloud hangs below the sky's edge (px). Keep in step with pp.css (.pp-cloud: 110px tall, 30px of it
    over the sky) plus a little so no puff is left showing. */
const CLOUD = 90;

/** Honey stars on the hold screen: where (as % of the window), size (px) and when each starts its twinkle (s). */
const STARS: Array<[x: number, y: number, s: number, d: number]> = [
  [14, 18, 16, 0], [82, 12, 12, 0.7], [70, 34, 9, 1.3], [24, 70, 11, 0.4], [88, 74, 15, 1.8], [8, 46, 8, 1.1], [52, 10, 8, 2.1],
];

const add = (parent: HTMLElement, cls: string) => {
  const e = document.createElement("div");
  e.className = cls;
  parent.append(e);
  return e;
};

/** The honey star (pp.css --pp-star) in `color`. */
const star = (color: string) => {
  const c = color.replace("#", "%23");
  return `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M12 3.2l2.6 5.4 5.9.8-4.3 4.1 1.1 5.9L12 16.6l-5.3 2.8 1.1-5.9-4.3-4.1 5.9-.8z' fill='${c}' stroke='${c}' stroke-width='2.4' stroke-linejoin='round'/%3E%3C/svg%3E")`;
};

/** Another theme's colours on the stage. The sky is its background, shaded toward its colour at the top and bottom
    with a glow of it below; the dots are its text and the stars its colour. The cloud is a lighter band than the sky
    (on a light background, nearly white) so it shows as it passes over the app. */
function paint(stage: HTMLElement, t: IntroTint) {
  const set = (k: string, v: string) => stage.style.setProperty(k, v);
  set("--pp-bg", t.bg);
  set("--pp-ink", t.ink);
  set("--pp-honey", t.mark);
  set("--pp-star", star(t.mark));
  set("--pp-dot", t.ink);
  set("--pp-dot-2", mixHex(t.ink, t.mark, 0.5));
  set("--pp-glow", `color-mix(in srgb, ${t.mark} ${t.light ? 22 : 30}%, transparent)`);
  set("--pp-sky-t", mixHex(t.bg, t.mark, 0.05));
  set("--pp-sky-b", mixHex(t.bg, t.mark, 0.14));
  set("--pp-c1", t.light ? mixHex(t.bg, "#ffffff", 0.75) : mixHex(t.bg, t.ink, 0.16));
  set("--pp-c2", t.light ? mixHex(t.bg, t.ink, 0.07) : mixHex(t.bg, t.ink, 0.1));
}

type Key = [ms: number, frame: Keyframe];
/** One element's part, as keyframes at absolute times on the shared timeline; the last one holds to the end. */
const track = (target: Element, keys: Key[]) => {
  const frames: Keyframe[] = keys.map(([ms, f]) => ({ ...f, offset: ms / T }));
  const last = keys[keys.length - 1];
  if (last && last[0] < T) frames.push({ ...last[1], easing: "linear", offset: 1 });
  return target.animate(frames, { duration: T, fill: "both" });
};

export const intro: Intro = {
  bg: BG,
  ink: INK,

  build({ stage, scheme, tint }) {
    stage.dataset.scheme = scheme;
    if (tint) paint(stage, tint);
    const sky = add(stage, "pp-sky");
    add(sky, "pp-cloud");
    for (const [x, y, s, d] of STARS) {
      const star = add(sky, "pp-star");
      star.style.setProperty("--x", `${x}%`);
      star.style.setProperty("--y", `${y}%`);
      star.style.setProperty("--s", `${s}px`);
      star.style.setProperty("--d", `${d}s`);
    }
  },

  async play({ stage, tip, app, tint }) {
    const bg = tint?.bg ?? BG;
    const all: Animation[] = [];
    const sky = stage.querySelector<HTMLElement>(".pp-sky");

    // the tip lifts and fades
    all.push(track(tip, [
      [0, { transform: "none", opacity: 1, easing: "cubic-bezier(.4,0,.8,.6)" }],
      [260, { transform: "translateY(-14px)", opacity: 0 }],
    ]));

    // from here the sky sheet is all that covers the app
    all.push(track(stage, [
      [0, { backgroundColor: bg, easing: "step-end" }],
      [1, { backgroundColor: `rgb(${rgbOf(bg).join(" ")} / 0)` }],
    ]));

    // the sky rises off the top, the cloud on its edge passing over the app
    if (sky) all.push(track(sky, [
      [0, { transform: "translateY(0)" }],
      [RISE, { transform: "translateY(0)", easing: "cubic-bezier(.6,0,.25,1)" }],
      [GONE, { transform: `translateY(calc(-100% - ${CLOUD}px))` }],
    ]));

    // the app comes up a little into place as the cloud clears it
    all.push(track(app, [
      [0, { transform: "translateY(18px)" }],
      [RISE + 200, { transform: "translateY(18px)", easing: "cubic-bezier(.2,.8,.3,1)" }],
      [T - 60, { transform: "none" }],
    ]));

    await Promise.all(all.map((a) => a.finished.catch(() => {})));
  },
};
