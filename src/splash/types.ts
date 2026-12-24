// What an intro is (splash/splash.ts runs them; one file per game in splash/intros). Owner: SHELL area.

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

/** What stands in the window from its first moment until the opening plays (first.ts): the opening's own first frame, and
    round the window's middle the name, a turning ring and a tip in its type. The program shows a picture of it
    (src-tauri firstscreen.rs), Linux and a reloaded page draw it themselves. In the end the words and the ring fade and
    everything else stays where it is, so `scene` and `moves` have to look just like the intro at `from`:
    work/build/start/first-check.mjs compares them. Their lengths are CSS pixels, all others are in `u`. */
export interface First {
  bg: string;
  /** All that stands still in the window, its ground included. `g` starts in the window's top left corner. */
  scene(g: CanvasRenderingContext2D): void;
  /** What moves in it meanwhile, each on its own part of the window: `n` pictures of `ms` each, then again from picture
      `from`. `draw` paints it over the scene as it is after `t` ms, or as the intro finds it (null). */
  moves?: Array<{ x: number; y: number; w: number; h: number; n: number; ms: number; from: number; draw(g: CanvasRenderingContext2D, t: number | null): void }>;
  /** The ring round the window's middle: its line's radius, width and colour. With `sides` it's a polygon with a corner at
      the right and `r` reaches its corners. `rest`: how strong the part is that isn't lit. `turn`: seconds for one turn. */
  ring: { r: number; w: number; color: string; sides?: number; rest?: number; turn?: number };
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
      signature colour (Fairy's blue, gold, signal yellow, honey). */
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
