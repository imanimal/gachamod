# Dot Matrix theme notes

A theme of its own, not tied to a game: a monochrome device you can see into. Black glass or white plastic, titles
in dot-matrix type, small mono labels in caps, hairlines, and one red signal dot that marks what is live. It takes
its cues from minimalist phone interfaces but doesn't copy any of them.

Files: `src/styles/themes/dot.css` (the parts list), `dot-kit.css` (tokens, textures, every kit class), `dot-shell.css`
(window, title bar, sidebar, page header, decoration), `dot-screens.css` (screen classes), `dot-light.css` (the light
scheme's own rules beyond tokens). The opening is `src/splash/intros/dot.ts` and `dot.css`. Fonts are in
`src/styles/fonts.css`: Doto (dot matrix, variable weight and dot roundness), Space Grotesk (text) and Space Mono
(labels and small numbers).

## The idea

Everything is black, white and grey. Colour is a signal, never a fill: a red dot means live or picked, and status
tones show as a small coloured dot beside white text. Big things are dot matrix (page titles, the game name, counts
and timers), small things are mono caps, everything else is a clean grotesk. Shapes are soft and big like a phone:
pill controls, 18 px cards, 28 px sheets. Progress draws as a light strip, a row of short segments that light up.

Dark is the native scheme (Windows' setting decides which one shows). Light is the same device in white: black pills, black dots, the same red.

## Rules

1. **Ground**: pure black (`#000`) with a faint dot grid (1 px dots every 14 px at about 7% white), like a perforated
   panel. Panels and cards are flat slabs (`#111`), no shadow, no border until hovered.
2. **Signal red** (`--sig`, `#ff3d33` dark, `#d71921` light) is only ever a dot or a thin mark: the open view in the
   sidebar, the running game, a live count, the active profile, unread and error marks, the knob of a switch that is
   on. Danger buttons are the one red fill (`#d71921`, white text). The accent picker changes the signal colour:
   red (the default), Game colour (`--game-accent-hi` dark, `--game-accent-dk` light, so a dark game colour still
   shows on black), amber, cyan, mono or any colour from the picker. The opening's signal dot reads `--sig` too.
3. **Monochrome controls**: primary is a white pill with black text (black with white text in light). Secondary is
   a `#1a1a1a` pill with a hairline. Ghost is text only. Picked chips, tabs and segments invert (white with black
   text). Switches: on is a white track with a black knob carrying a red dot; off is a dark track with a grey ring
   knob.
4. **Type**: Doto (round dots, `"ROND" 100`) for page titles, the game name on Home, Play's label and big numbers,
   never below about 20 px. Space Mono in caps with `.08em` spacing for labels: panel titles, section heads, badges,
   key caps, table heads, the breadcrumb. Space Grotesk for everything else.
5. **Status as dots**: badges are hairline pills with mono caps text and a 6 px dot in the tone colour. Toasts and
   notes carry the dot too. A full tone fill only for the danger button.
6. **Light strips**: progress bars, the toast timer, Play while starting and downloads draw as segments (short
   rounded dashes with gaps). Done segments are white, the rest `#262626`. Indeterminate progress runs one lit
   segment along the strip.
7. **Readouts**: numbers that matter (mod counts on Home, download sizes and speeds, the play timer) are dot matrix or
   mono with tabular figures, like a display.
8. **Lines**: dotted rules (a row of 1.5 px dots) under panel titles and between sections, hairlines elsewhere.
9. **Focus** is a 2 px dotted white outline 3 px out. Hover lifts nothing: a row gets `#161616`, a card gets a white
   hairline.
10. **Pictures** keep their colour; the frame around them stays grey. Mod cards are 18 px slabs with the picture
    inset 6 px at 12 px corners.
11. **Play**: a white pill, the triangle and "Play" in dot matrix. Running, it turns black with a red recording dot
    and the timer in dot matrix. Starting, its edge becomes a light strip that fills.
12. **Tips** are inverted: a white bubble with black mono text.
13. **Motion** is quick and mechanical: 120 to 180 ms, `cubic-bezier(.2, 0, 0, 1)`, no bounce. Dots blink on and
    off rather than fade where something turns on. The dot grid never moves; the sidebar ticker above Play scrolls
    only while motion is on and the window isn't idle.

## Colour

| Use | Dark | Light |
|---|---|---|
| Ground, deeper layer | `#000`, `#070707` | `#f2f2f2`, `#e9e9e9` |
| Slabs: panel, raised, hover row | `#111`, `#1a1a1a`, `#242424` | `#fff`, `#f4f4f4`, `#e8e8e8` |
| Hairline, border, 3:1 edge | `#1f1f1f`, `#333`, `#6b6b6b` | `#e3e3e3`, `#cfcfcf`, `#8a8a8a` |
| Text, secondary, faint | `#f2f2f2`, `#a8a8a8`, `#949494` | `#0a0a0a`, `#444`, `#5e5e5e` |
| Signal | `#ff3d33` | `#d71921` |
| ok, warn, bad, info (text) | `#5bd68a`, `#f5c04a`, `#ff5a4f`, `#6cb6ff` | `#196f37`, `#8a5a00`, `#c4161c`, `#1f63c7` |
| Unlit segment, dot grid | `#262626`, white 7% | `#d6d6d6`, black 8% |

Faint text is 5:1 or better on every slab. Signal red on black is 4.7:1, so it can mark but is never body text.
