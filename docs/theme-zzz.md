# New Eridu theme notes

How the theme reads Zenless Zone Zero's menus, and the rules the CSS follows. References were the Schedule
notebook (Errands tab), the outfit accessories menu, the Intel Board and the Settings and Agents screens. Skinned
menus (the green hardware Function Menu and its other themes) are skins on top of this language, not the language.
No game art, icons or fonts are used: shapes are CSS, gradients and inline SVG. Hex values were sampled from
screenshots, so they are close, not exact.

Files: `src/styles/themes/zzz.css` (tokens, textures, every kit class), `zzz-shell.css` (window, sidebar, page
bar, the wall), `zzz-screens.css` (screen classes), `src/ui/Deco.tsx` (decoration markup).

## The idea

Menus are drawn as objects, in two tones. A grey frame holds a black well, the well holds grey cards, a card holds
a black inset. Each step flips the tone, so depth reads without soft shadows. Colour is saved for state: one
saturated colour per element, on a neutral body.

## Rules

1. **Frame**: grey (`#383838` to `#464646`) with felt noise, a 2.5 to 3 px near-black outline, a 1.5 px light line
   on the top inner edge and a hard drop shadow (`0 3px 0 #000`). Panels, drawers, the sidebar and cards are frames.
   **A window over a page** (dialogs, the search palette) is black instead: a thin grey line, three round corners and
   a square one at the top right, a dotted title band with a lighter edge, an upright light grey title (the game's
   Confirm Exchange). **A list that opens** is flat grey (`#2f2f2f`) without a frame, the row pointed at a pill of the
   accent (Settings, Graphics).
2. **Well**: near black (`#121212`) with a dense 4 px dot matrix and an inner shadow. Panel bodies, dialog bodies,
   the nav list, picture boxes and menus are wells.
3. **Capsule controls**: black fill with dots, a dark grey ring (`#262626`), then a thin lighter line outside it
   (`#5c5c5c`). Bold italic white label. An icon sits in a round yellow puck at the left end. Hover turns the
   outer line and the label the accent colour. One that can't be pressed goes black with a grey ring and grey words.
   A list button ends in a solid white triangle. Keys are black, round and white lettered. A setting is a grey bar
   (`#212121`) with round ends and its control in the right end, no lines between them.
4. **One accent per element**: the accent means selected or go (current nav row, picked segment, primary key,
   switches that are on). It is orange (`#ff7a1c`) by default; Settings offers lime, yellow, cyan and pink
   (`data-accent` on the root, variables `--acc`, `--acc-hi`, `--acc-lo`, `--acc-dk`). Yellow (`#ffd21a`) marks
   the open tab, numbers and secondary lines. Red closes and warns, green is done or running.
5. **Tabs are tabs**: grey folder tabs with outlined italic text that stand on the frame's edge. The open one is
   yellow, taller, with black text.
6. **Red shield keys**: closing is filled red with a thick black X, going back a red outline on black. Each has one side
   leaning in toward the foot.
7. **Type**: Rubik heavy italic for anything you press and for titles (caps for page titles), bold upright for
   reading text, grey bold for small labels. Anton only for ghost type and pressed labels.
8. **Stickers**: badges are small skewed tags with a black outline and a solid tone. Notification counts on red
   are shield shaped.
9. **Translucent surfaces** (the sticky page bar, scrims, the banner band): blur behind, a dark tint, and the dot
   matrix on top.
10. **Idle motion**: a tilted wall of huge words and textured blocks drifts behind everything (`Backdrop`), and
    strips of made-up glyphs scroll in the title bar and on the sidebar plate (`Glyphs`). Both stop with reduced
    motion.
11. **No empty areas**: grids pack tight (about 0.6 rem gutters), panels fill the width, and spare room carries
    pressed type, hatching or a glyph strip.
12. **Motion** is short and snappy (80 to 220 ms) with a little overshoot: pop with a slight tilt for dialogs, a
    skewed slide for drawers and views, a wipe for the current nav row.

## Selected, open, pressed

Measured frame by frame in the game (3.4 and 2.5 footage, and the owner's own game). Sizes are shares of the height.

- **Picked part of a bar**: a flat block that covers the bar and its ring exactly, leans 26.5 degrees, corners 29 %, round
  at the bar's ends. It jumps to a new tab in one frame, it never slides.
- **Pulse**: every edge goes out by 16 % every 0.667 s (0.27 s out, 0.17 s back, 0.23 s still), the first peak 0.17 s
  after picking. The words stay still. Only a page's main bar (Mods) pulses, and only one thing at a time: while a list is
  open that is the ring on its button. Nothing in the menu over a game.
- **Shine**: a lighter middle on that tab, over 4.5 s. Ours; the owner likes it. The game drifts from lime to yellow in
  1.5 s instead, which we don't copy, since the accent is the player's own.
- **List**: there in one frame, slides down 14 px in 0.1 s; closing it goes back up and fades in 0.1 s
  (`src/ui/popOut.ts`, a picture of the closed list, for any theme that sets `--pop-out`).
- **Press**: a black capsule fills with the accent. The game blinks two or three times then, which we never do.
- **Settings' column**: the open page is a flat block, 4 px corners. **Picked card**: a 5 px ring right on its grey rim.
- **The sidebar's row** keeps its dots, gradient and pill (the owner's wish).
- Still with interface animations off, while the window isn't in front, and with keyboard focus on the tab.

## Colour

| Use | Hex |
|---|---|
| Ink (outlines) | `#090909` |
| Frame grey | `#2b2b2b` to `#464646` |
| Well | `#121212` |
| Ring, outer line | `#262626`, `#5c5c5c` |
| Accent, orange | `#ff7a1c` (`#ff9d4a` to `#f25a06`) |
| Accent, lime | `#d6f900` (`#e9ff52` to `#b4dc00`) |
| Yellow | `#ffd21a` (`#f0ae00`) |
| Orange, red, green | `#ff6a1f`, `#e8291c`, `#46e02c` |
| Text | `#ffffff`, `#c6c6c6`, `#8f8f8f` |

## Textures (custom properties in zzz.css)

`--dots` (dot matrix for dark surfaces), `--dots-ink` (the same in black, for accent and yellow fills), `--hatch`,
`--noise` (felt), `--glyphs` (the glyph strip, used as a mask).

## Fonts

Rubik with italics, Anton and JetBrains Mono, all OFL and bundled under `src/styles/fonts/`.
