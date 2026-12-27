// Zenless Zone Zero: an old TV turning on. A point of light appears on the black glass,
// the point stretches into a line across the screen, and the line opens into the picture (the app, squashed and
// blown out at first) through a burst of static. The picture overshoots, settles, catches one last vertical roll,
// and the scanlines and curved glass fade away. In another theme's colours (IntroCtx.tint) the black, white and blue
// become its background, text and own colour. Owner: SHELL area.
import { fade, plate, stops } from "../draw";
import { mixHex, rgbOf } from "../tint";
import type { First, Intro, IntroCtx, IntroTint, View } from "../types";

/** The whole opening, in ms. */
const D = 1700;
/** The picture's height before it opens, as a fraction of the window: a line a couple of pixels tall. */
const S0 = 0.003;
const INK = "#f2f2f2";
const RUBIK = `"Rubik", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;
/** The set glows blue, whatever the game's accent (a tint's own colour instead): the dot, the line's edges, the
    flash and the static tint. */
const GLOW = "#3cc8ff";

type Frame = Record<string, string | number>;

/** One animation on the shared timeline: keys at absolute ms, each easing to the next. */
function tl(el: Element, keys: [number, Frame, string?][]): Animation {
  return el.animate(keys.map(([ms, f, easing]) => ({ ...f, offset: ms / D, easing: easing ?? "linear" })), { duration: D, fill: "both" });
}

function div(cls: string, parent: HTMLElement) {
  const e = document.createElement("div");
  e.className = cls;
  parent.append(e);
  return e;
}

/** The set's own colours, as in zzz.css. */
const OWN = { bg: "#000000", ink: "#ffffff", acc: GLOW, shade: "#000000", sheen: "#ffffff" };
/** The set in a theme's colours: the ground is its background, white light its text and the glow its own colour. Lines
    over the picture take the darker of background and text, the sheen the lighter. */
const colours = (t: IntroTint | null): typeof OWN =>
  (t ? { bg: t.bg, ink: t.ink, acc: t.mark, shade: t.light ? t.ink : t.bg, sheen: t.light ? t.bg : t.ink } : OWN);

// ── the first screen: the dark glass the opening finds ──

/** The scanline grid of zzz.css on a canvas: is the row `y` CSS px down in the first `on` of every 3 px? */
const inLine = (y: number, on: number) => ((y % 3) + 3) % 3 < on;

function first({ W, H, tint }: View): First {
  const c = colours(tint);
  return {
    bg: c.bg,
    scene(g) {
      const k = g.getTransform().a, line = 1 / k;
      g.fillStyle = c.bg;
      g.fillRect(0, 0, W, H);
      // the glass: scanlines and a soft sheen (.zz-hold)
      g.fillStyle = fade(c.ink, 0.022);
      for (let y = 0; y < H * k; y++) if (inLine((y + 0.5) / k, 1)) g.fillRect(0, y / k, W, line);
      g.save();
      g.translate(W / 2, H * 0.47); g.scale(W * 0.62, H * 0.56);
      g.fillStyle = stops(g.createRadialGradient(0, 0, 0, 0, 0, 1), [[0, c.sheen, 0.034], [0.72, c.sheen, 0]]);
      g.fillRect(-1, -1, 2, 2);
      g.restore();
    },
    ring: { r: 24, w: 2.5, color: c.acc },
    name: { font: ["italic 900", 34, RUBIK], ink: tint?.ink ?? INK, y: -66 },
    tip: { font: ["400", 17.3, RUBIK], ink: fade(tint?.ink ?? INK, 0.84), y: 60, lead: 29, space: 0.01 },
    icon: { size: 24, ink: fade(tint?.ink ?? INK, 0.66), at: "ring" },
    key: {
      font: ["italic 700", 12.8, RUBIK], ink: c.ink, space: 0.03, h: 21, pad: 9,
      plate(g, x, y, w, h) {
        plate(g, x, y, w, h, h / 2, mixHex(c.bg, c.ink, 0.08), mixHex(c.bg, c.ink, 0.25), 1.5);
        plate(g, x - 2.5, y - 2.5, w + 5, h + 5, h / 2 + 2.5, null, fade(c.ink, 0.2));
      },
    },
  };
}

/** A few tiles of grey static with a little of the accent in it. */
function staticTiles(acc: [number, number, number], count = 3, size = 160): HTMLCanvasElement[] {
  const k = 0.22;
  return Array.from({ length: count }, () => {
    const c = document.createElement("canvas");
    c.width = c.height = size;
    const g = c.getContext("2d")!;
    const img = g.createImageData(size, size);
    const px = new Uint32Array(img.data.buffer);
    for (let i = 0; i < px.length; i++) {
      // pushed toward black and white, like real snow
      const u = Math.random();
      const v = (u < 0.5 ? 2 * u * u : 1 - 2 * (1 - u) * (1 - u)) * 255;
      const r = v * (1 - k + (k * acc[0]) / 255), gg = v * (1 - k + (k * acc[1]) / 255), b = v * (1 - k + (k * acc[2]) / 255);
      px[i] = (255 << 24) | ((b | 0) << 16) | ((gg | 0) << 8) | (r | 0);
    }
    g.putImageData(img, 0, 0);
    return c;
  });
}

/** Static on a canvas from `from` to `to` ms into the opening, about 30 frames a second, until the intro is skipped.
 *  `now` is the opening's clock (IntroCtx.now), so the static keeps time with the animations. */
function runStatic(canvas: HTMLCanvasElement, accent: string, signal: AbortSignal, from: number, to: number, now: () => number) {
  // grains of 1.5 css px: two rows to each scanline of .zz-scan (3 px), so the two never beat
  const w = (canvas.width = Math.ceil(window.innerWidth / 1.5));
  const h = (canvas.height = Math.ceil(window.innerHeight / 1.5));
  canvas.style.height = `${h * 1.5}px`;
  const g = canvas.getContext("2d", { alpha: false });
  if (!g) return;
  const pats = staticTiles(rgbOf(accent)).map((t) => g.createPattern(t, "repeat")!);
  let last = -1e9, raf = 0;
  const draw = (t: number) => {
    const p = pats[(Math.random() * pats.length) | 0]!;
    p.setTransform(new DOMMatrix().translate(Math.random() * 160, Math.random() * 160));
    g.fillStyle = p;
    g.fillRect(0, 0, w, h);
    // thin bright streaks and a dark band that rolls down, like a set between channels
    for (let i = 0; i < 4; i++) {
      g.fillStyle = `rgb(255 255 255 / ${(Math.random() * 0.22).toFixed(2)})`;
      g.fillRect(0, Math.random() * h, w, 1 + Math.random() * 2);
    }
    const y = (((t - from) / 650) % 1) * h * 1.5 - h * 0.25;
    const band = g.createLinearGradient(0, y - h * 0.12, 0, y + h * 0.12);
    band.addColorStop(0, "rgb(0 0 0 / 0)");
    band.addColorStop(0.5, "rgb(0 0 0 / .45)");
    band.addColorStop(1, "rgb(0 0 0 / 0)");
    g.fillStyle = band;
    g.fillRect(0, y - h * 0.12, w, h * 0.24);
  };
  draw(from);
  const tick = () => {
    if (signal.aborted) return;
    const t = now();
    if (t > to) return;
    if (t >= from - 40 && t - last >= 30) { last = t; draw(t); }
    raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);
  signal.addEventListener("abort", () => cancelAnimationFrame(raf), { once: true });
}

export const intro: Intro = {
  bg: "#000",
  ink: INK,
  length: D,
  // the dark glass, just before the point of light
  from: 215,
  first,

  build({ stage, tint }: IntroCtx) {
    for (const [k, v] of Object.entries(colours(tint))) stage.style.setProperty(`--zz-${k}`, v);
    div("zz-hold", stage);
  },

  async play({ stage, app, scheme, tint, signal, now }: IntroCtx) {
    const light = scheme === "light";
    const accent = tint?.mark ?? GLOW;
    stage.style.setProperty("--zz-acc", accent);
    // the set: static, the white of the beam, scanlines, the curved glass, a rolling bar, and black above and below
    // the picture that follows its edges (so the window around it stays black on a light app too)
    const noise = document.createElement("canvas");
    noise.className = "zz-noise";
    stage.append(noise);
    const flash = div("zz-flash", stage);
    const scan = div("zz-scan", stage);
    const roll = div("zz-roll", stage);
    const glass = div("zz-glass", stage);
    const top = div("zz-bar zz-bar-t", stage);
    const bot = div("zz-bar zz-bar-b", stage);
    const edges = [div("zz-edge", top), div("zz-edge", bot)];
    const dot = div("zz-dot", stage);
    const beam = div("zz-beam", stage);
    const hold = stage.querySelector<HTMLElement>(".zz-hold");
    stage.dataset.on = "";

    const anims: Animation[] = [];
    const add = (a: Animation) => { anims.push(a); return a; };

    if (hold) add(tl(hold, [[0, { opacity: 1 }], [300, { opacity: 1 }], [460, { opacity: 0 }], [D, { opacity: 0 }]]));

    // 1. a point of light in the middle, then a line that runs out to both sides
    add(tl(dot, [
      [0, { transform: "scale(0)", opacity: 0 }],
      [265, { transform: "scale(0)", opacity: 0 }, "cubic-bezier(.2, .8, .3, 1)"],
      [320, { transform: "scale(1.6)", opacity: 1 }, "ease-in-out"],
      [390, { transform: "scale(1)", opacity: 1 }],
      [470, { transform: "scale(1.2)", opacity: 1 }, "ease-out"],
      [515, { transform: "scale(.4)", opacity: 0 }],
      [D, { transform: "scale(.4)", opacity: 0 }],
    ]));
    add(tl(beam, [
      [0, { transform: "scale(.004, 1)", opacity: 0 }],
      [350, { transform: "scale(.004, 1)", opacity: 0 }, "steps(1, end)"],
      [360, { transform: "scale(.004, 1)", opacity: 1 }, "cubic-bezier(.3, .7, .2, 1)"],
      [470, { transform: "scale(1, 1)", opacity: 1 }, "ease-out"],
      [510, { transform: "scale(1, 1)", opacity: 0 }],
      [D, { transform: "scale(1, 1)", opacity: 0 }],
    ]));

    // 2. the picture opens from that line: the app scales up from a sliver with an overshoot, settles, then slips a
    // few pixels as the vertical hold catches. The black above and below follows its edges exactly.
    const OPEN: [number, number, number, string][] = [
      [0, S0, 0, "linear"],
      [470, S0, 0, "cubic-bezier(.2, .85, .3, 1)"],
      [820, 1.025, 0, "cubic-bezier(.45, 0, .55, 1)"],
      [950, 0.993, 0, "cubic-bezier(.45, 0, .55, 1)"],
      [1060, 1, 0, "linear"],
      [1140, 1, 0, "cubic-bezier(.3, 0, .5, 1)"],
      [1175, 1, -7, "cubic-bezier(.3, 0, .5, 1)"],
      [1225, 1, 3, "cubic-bezier(.3, 0, .5, 1)"],
      [1270, 1, -1, "ease-out"],
      [1320, 1, 0, "linear"],
      [D, 1, 0, "linear"],
    ];
    add(tl(app, OPEN.map(([ms, s, y, e]) => [ms, { transform: `translateY(${y}px) scale(1, ${s})` }, e])));
    add(tl(top, OPEN.map(([ms, s, y, e]) => [ms, { transform: `translateY(calc(${-s * 100}% + ${y}px))` }, e])));
    add(tl(bot, OPEN.map(([ms, s, y, e]) => [ms, { transform: `translateY(calc(${s * 100}% + ${y}px))` }, e])));

    // blown out and washed of colour as it opens, a little too bright and saturated, then normal
    const fx = (b: number, c: number, s: number) => ({ filter: `brightness(${b}) contrast(${c}) saturate(${s})` });
    const hot = light ? fx(1.6, 1.25, 0.4) : fx(3, 1.5, 0.3);
    add(tl(app, [
      [0, hot], [470, hot, "cubic-bezier(.3, .6, .4, 1)"],
      [820, light ? fx(1.1, 1.08, 1.15) : fx(1.5, 1.15, 1.25)],
      [1175, light ? fx(0.97, 1.04, 1.05) : fx(1.12, 1.04, 1.08), "ease-out"],
      [1500, fx(1, 1, 1)],
      [D, fx(1, 1, 1)],
    ]));

    // the beam's two edges carry its glow out to the top and bottom; the picture starts white and full of static
    for (const e of edges) add(tl(e, [[0, { opacity: 0 }], [455, { opacity: 0 }], [470, { opacity: 1 }, "ease-in"], [780, { opacity: 0 }], [D, { opacity: 0 }]]));
    add(tl(flash, [[0, { opacity: 1 }], [470, { opacity: 1 }, "cubic-bezier(.25, .6, .4, 1)"], [740, { opacity: 0 }], [D, { opacity: 0 }]]));
    add(tl(noise, [[0, { opacity: 0.95 }], [520, { opacity: 0.9 }, "cubic-bezier(.4, 0, .6, 1)"], [780, { opacity: 0.45 }, "ease-out"], [1080, { opacity: 0 }], [D, { opacity: 0 }]]));
    runStatic(noise, accent, signal, 440, 1090, now);

    // 3. a lighter bar rolls down once, and the scanlines and the curved glass fade off
    add(tl(roll, [[0, { transform: "translateY(-100%)", opacity: 0 }], [960, { transform: "translateY(-100%)", opacity: 1 }, "cubic-bezier(.4, 0, .7, 1)"], [1420, { transform: "translateY(640%)", opacity: 1 }], [D, { transform: "translateY(640%)", opacity: 0 }]]));
    add(tl(scan, [[0, { opacity: 1 }], [900, { opacity: 0.85 }, "ease-in-out"], [1620, { opacity: 0 }], [D, { opacity: 0 }]]));
    add(tl(glass, [[0, { opacity: 1 }], [1080, { opacity: 1 }, "cubic-bezier(.4, 0, .2, 1)"], [1660, { opacity: 0 }], [D, { opacity: 0 }]]));

    const aborted = new Promise<void>((res) => signal.addEventListener("abort", () => res(), { once: true }));
    await Promise.race([Promise.all(anims.map((a) => a.finished)).then(() => {}, () => {}), aborted]);
  },
};
