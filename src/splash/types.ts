// What an intro is (splash/splash.ts runs them; one file per game in splash/intros). Owner: SHELL area.

export interface IntroCtx {
  /** The opening screen: fixed over the whole window, above everything, in the intro's solid colour. Holds the tip and
      anything the intro adds. Removed by the shell when the intro ends. */
  stage: HTMLElement;
  /** The tip, centred in the stage: <div class="splash-tip" data-tip="<id>"> holding an icon (svg.splash-tip-i, a
      24x24 line icon drawn with stroke) over a line of text (span.splash-tip-t, with <kbd>s for keys). Take it away as
      part of the intro. */
  tip: HTMLElement;
  /** The app's root (#root), rendered and ready behind the stage. Animate it in if the intro needs to. The shell
      cancels its animations and clears its inline style afterwards. */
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
  /** Aborted when the user skips: stop any loops (requestAnimationFrame, timers). */
  signal: AbortSignal;
  /** How fast the opening plays (1.25: a fifth shorter than its timings say). The shell sets every animation on the
      stage and on the app to this playback rate while it plays, so keyframe times stay as designed; a clock of the
      intro's own (performance.now in a requestAnimationFrame loop) multiplies its elapsed time by it. */
  rate: number;
}

/** The theme in use as an intro's colours (splash/tint.ts reads them), each "#rrggbb". */
export interface IntroTint {
  /** The theme's background: the hold screen and anything the intro paints as its ground. */
  bg: string;
  /** The theme's text colour: the tip, and what the intro draws as ink or white light. */
  ink: string;
  /** The theme's own colour (Default's signal, New Eridu's orange, Teyvat's gold): stands in for the intro's
      signature colour (Fairy's blue, gold, signal yellow, honey). */
  mark: string;
  /** The background is light, with dark ink. Light drawn on dark (white stars, glows, additive blending) won't show
      on it, so draw those in ink or mark instead. */
  light: boolean;
}

export interface Intro {
  /** The hold screen's solid colour and the tip's colour. index.html paints `bg` before any script runs, so the two
      must match. Left out: the theme's own background and text colours. */
  bg?: string;
  ink?: string;
  /** Add static pieces to the stage for the hold screen (called once, before the app renders). Optional. */
  build?(ctx: IntroCtx): void;
  /** Reveal the app. Resolve once the app shows fully; the shell then removes the stage. Keep it under two seconds. */
  play(ctx: IntroCtx): Promise<void>;
}
