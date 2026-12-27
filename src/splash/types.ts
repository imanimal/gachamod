// What an intro is (splash/splash.ts runs them; one file per game in splash/intros). Owner: SHELL area.

import type { Steps } from "./draw";

export interface IntroCtx {
  /** The opening screen: fixed over the whole window, above everything, in the intro's solid colour, letting every click
      through. Holds what the intro adds. Removed by the shell when the intro ends. */
  stage: HTMLElement;
  /** The app's root (#root), behind the stage. It's being drawn while the intro plays, and may still be empty.
      Animate it in if the intro needs to. The shell cancels its animations and clears its inline style afterwards. */
  app: HTMLElement;
  /** The scheme the app shows in. */
  scheme: "dark" | "light";
  /** The game's colour, as a hex value. */
  accent: string;
  /** Set when this intro plays in another theme (New Eridu's while Teyvat is the theme) and Settings lets it take that
      theme's colours: draw in these instead of the intro's own. null: the intro's own look, exactly as designed. The
      shell has already set the stage's --splash-bg, --splash-ink and --splash-mark from it, and data-tint to "light"
      or "dark". */
  tint: IntroTint | null;
  /** Aborted when the opening ends, on its own or hurried off by the first click or key: stop any loops
      (requestAnimationFrame, timers). */
  signal: AbortSignal;
  /** Where the opening is, in ms by the intro's own timings. What an intro draws itself (a canvas) goes by this, never
      by performance.now: the shell holds the first frame until the intro may start, plays it faster than written, and
      draws moments all over its length once beforehand (splash.ts `rehearse`), so time can stand still and jump. */
  now: () => number;
  /** Resolves once there is an app to show. */
  drawn: Promise<void>;
  /** How long its first screen has been in the window, in seconds: what stands in that and moves (Layer.stands) is there where it was then,
      and goes on. It runs on while the opening plays. */
  waited: () => number;
  /** What the opening throws its dice with (draw.ts `seeded`): the first screen before it was drawn with the same. */
  seed: number;
  /** A sixteenth of a rem in pixels, by the text size picked in Settings. */
  u: number;
}

/** A window that a first screen is drawn for: its size in CSS pixels, and the look it opens in. */
export interface View extends Pick<IntroCtx, "scheme" | "accent" | "tint" | "seed" | "u"> { W: number; H: number }

/** A font as a canvas takes it: style and weight, size, families. */
export type Font = [weight: string, size: number, family: string];
/** A line of words round the window's middle: its colour, how far its middle is below the window's, letter spacing in em. */
export interface Words { font: Font; ink: string; y: number; space?: number }

/** A picture with holes over a first screen, in its box as `draw` paints it. `turn`: seconds for one turn round `mid` (its own middle, if
    left out), below 0 the other way; only the circle in the box shows then. `breath`: seconds from see-through to whole and back; with
    `share` that takes so much of them and the rest is dark, `at`: where in them it begins (0 to 1). `on`: it goes along with that cloth. `drift`: it goes so far off its place and back
    in so many seconds. `stands`: it's a part of the scene that moves: it lies under the words and stays when they go, and the opening draws it on
    from there (IntroCtx.waited, draw.ts `layAt`). */
export interface Layer { x: number; y: number; w: number; h: number; turn?: number; mid?: readonly [number, number]; breath?: number; share?: number; at?: number; on?: number; drift?: readonly [x: number, y: number, seconds: number]; stands?: boolean; draw(g: CanvasRenderingContext2D): Steps | void }

/** How a cloth lies at one point of it, all in CSS pixels. `sway`: for each of its two `periods` how far off its place it is as the period
    begins, and a quarter of it later. `crawl`: its paint comes along so far and so directed, fading in and out on the way; `shine`: how much of the light
    that goes over it (0 to 1). `crawlAt` and `shineAt`: where in their turns they begin; they run toward where these are higher. */
export interface Bend { sway?: ReadonlyArray<readonly [x: number, y: number, laterX: number, laterY: number]>; crawl?: readonly [x: number, y: number]; crawlAt?: number; shine?: number; shineAt?: number }
/** A part of the painting that moves as if it lay in water: what `draw` paints in its box, as it lies in the still picture. `bend` says for a
    point of the window how it goes there, asked at every `step`th pixel; without it it lies still. `solid`: the ground, without holes.
    `periods`, `crawl`, `shine`: seconds for one turn of each. `light`: the light's colour. */
export interface Cloth { x: number; y: number; w: number; h: number; solid?: boolean; step?: number; periods?: readonly [number, number]; crawl?: number; shine?: number; light?: string; bend?(x: number, y: number): Bend; draw(g: CanvasRenderingContext2D): Steps | void }
/** Small marks that go along a way, `n` at a time, each a little off it (up to `wide` at that place), one of the `kinds` pictures that `draw` puts
    side by side, `w` by `h` each. `seconds`: how long one takes, `a`: how strong they are. `turned`: they lie along the way, which is to their right.
    They lie on cloth `on` and go along with it. */
export interface Stream { way: ReadonlyArray<readonly [x: number, y: number, wide: number]>; n: number; seconds: number; a: number; on: number; turned?: boolean; w: number; h: number; kinds: number; draw(g: CanvasRenderingContext2D): void }

/** What stands in the window from its first moment until the opening plays (first.ts): the opening's own first frame, and
    round the window's middle the name, a turning ring and a tip in its type. The program shows a picture of it
    (src-tauri firstscreen.rs), Linux and a reloaded page draw it themselves. In the end the words and the ring fade and
    everything else stays where it is, so `scene` and `moves` have to look just like the intro at `from`:
    work/build/start/first-check.mjs compares them. Their lengths are CSS pixels, all others are in `u`. */
export interface First {
  bg: string;
  /** All that stands still in the window, its ground included. `g` starts in the window's top left corner. One that takes long does it
      in steps (draw.ts). */
  scene(g: CanvasRenderingContext2D): Steps | void;
  /** What moves in it meanwhile, each on its own part of the window: `n` pictures of `ms` each, then again from picture
      `from`. `draw` paints it over the scene as it is after `t` ms, or as the intro finds it (null). */
  moves?: Array<{ x: number; y: number; w: number; h: number; n: number; ms: number; from: number; draw(g: CanvasRenderingContext2D, t: number | null): void }>;
  /** The painting itself in parts that lie on each other, for a picture that lives: together they look like `scene`, and with animations on they
      take its place as soon as they are there, starting from rest. In the end they come to rest again. */
  cloths?: Cloth[];
  streams?: Stream[];
  /** Pictures that turn and breathe over the scene and the words, one on the other. They go with the words. For what would take too many
      pictures in `moves`: these are one each, and the program turns them. */
  layers?: Layer[];
  /** The ring round the window's middle: its line's radius, width and colour. With `sides` it's a polygon with a corner at
      the right and `r` reaches its corners. `rest`: how strong the part is that isn't lit. `turn`: seconds for one turn. `lit`: a light goes
      round with it, and what `draw` paints (0,0 is the window's middle, `reach` how far it goes) shows where the light is and
      fades behind it over `tail` of a turn. */
  ring: { r: number; w: number; color: string; sides?: number; rest?: number; turn?: number; lit?: { reach: number; tail: number; draw(g: CanvasRenderingContext2D): Steps | void } };
  name: Words;
  /** `lead`: from line to line. */
  tip: Words & { lead: number };
  /** The tip's icon, in the ring or before the words. */
  icon?: { size: number; ink: string; at: "ring" | "tip" };
  /** A key in the tip: its words, its height, the room beside them, and what they stand on. */
  key: { font: Font; ink: string; space?: number; caps?: boolean; h: number; pad: number; plate(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number): void };
  /** Goes with the words: what is round the ring, and what ends the tip. 0,0 is the window's middle, `last` the middle of the tip's
      last line. */
  around?(g: CanvasRenderingContext2D, last: number): void;
}

/** The theme in use as an intro's colours (splash/tint.ts reads them), each "#rrggbb". */
export interface IntroTint {
  /** The theme's background: anything the intro paints as its ground. */
  bg: string;
  /** The theme's text colour: what the intro draws as ink or white light. */
  ink: string;
  /** The theme's own colour (Default's signal, New Eridu's orange, Teyvat's gold): stands in for the intro's
      signature colour (the TV's blue, gold, signal yellow, honey). */
  mark: string;
  /** The background is light, with dark ink. Light drawn on dark (white stars, glows, additive blending) won't show
      on it, so draw those in ink or mark instead. */
  light: boolean;
}

export interface Intro {
  /** The stage's solid colour and ink. index.html paints `bg` before any script runs, so the two must match. Left out:
      the theme's own background and text colours. */
  bg?: string;
  ink?: string;
  /** How long the opening is by its own timings (ms), and where in them it starts (below 0: its first frame holds a
      little). The shell plays it fast enough to fit (splash.ts LONGEST), at least a quarter faster than written. */
  length?: number;
  from?: number;
  /** What stands in the window before it plays. Left out: name, ring and tip on the theme's own background. */
  first?(v: View): First;
  /** Add static pieces to the stage (called once, right before play). Optional. */
  build?(ctx: IntroCtx): void;
  /** Reveal the app. Every animation is made before anything is awaited: the shell holds them all at `from` first.
      Resolve once the app shows fully; the shell then removes the stage. */
  play(ctx: IntroCtx): Promise<void>;
}
