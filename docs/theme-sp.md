# Silvernia theme notes

How the theme reads Silver Palace's menus, and the rules the CSS follows. The reference was 1920x1080, 60 fps footage of
the first closed beta's menus: the main menu, the bag (Motives), Commissions, Agenda, the guide, pop-ups, sorting, the
clock where the time is set. No game art, icons or fonts are used: shapes are CSS and inline SVG. Colours were sampled
from the footage, so they are close, not exact.

Files: `src/styles/themes/sp.css` (fonts, scrollbars, keyframes, imports), `sp-kit.css` (tokens, shapes, every kit
class), `sp-shell.css` (window, sidebar, page bar, the dial), `sp-screens.css` (screen classes),
`src/splash/intros/sp.ts` with `src/splash/intros/sp/` (the opening screen: `night.ts` the loading picture, `arms.ts` the blue
paint, `title.ts` the title picture, `curls.ts` and `dust.ts` what moves by itself, `brush.ts` colours and strokes).

## Rules

1. **Street at dusk**: warm grey-black, olive gold only along the foot of the window. The city clock's brass dial turns
   behind the pages, once in ten minutes.
2. **Bar**: every page starts with a blue-green black bar (`#131c1f`) on a brass line, a serif title and pale line icons.
3. **The gold bar**: what moves you on is a gold bar (`#ecd27f`) with pointed ends and a thin line inside. The same shape
   in black with a brass edge is every other button; red for deleting. Icon buttons are round, in a double brass ring.
   The shape is one SVG drawn with `border-image`, so it fits any width; `--bh` is the button's height.
4. **Picked is ivory**: a picked row, chip or segment turns to ivory paper (`#f0eee6`) with near-black text. The row in the
   sidebar has a spark at its left edge.
5. **Tabs are lit from below**: the picked one glows gold from its foot, the one under the pointer half as much.
6. **Cards**: the upper left corner is round (14 px), the others nearly square. The colour of the rarity rises from the foot
   of the picture, the name stands on a black strip. Picked: a 3 px gold frame. Mods that are off lose the glow.
7. **Cases**: rows of a list are dark plates with an olive frame, one round corner and a coloured edge at the left (blue;
   green when done, orange and red for conflicts and problems).
8. **Headings in lists** are flags of blue that run out to the right, with a spark.
9. **Windows** open frame first: a double brass line with an arch in the middle and a star that flares on it, then what is
   inside fades in. The way out is four gold wedges pointing in.
10. **Numbers** worth a card stand on ivory cards with an arched head and two thin lines, like the exploration cards.
11. **Type**: Source Serif 4 for everything that is a name, a title, a button or a number, always in its display cut
    (`opsz` 28; the cut for small print is much heavier than the game's). Source Sans 3 for long text.
12. **Light scheme**: the game is dark, so dark is the default. In light the ivory becomes the page and the picked row
    turns dark. Badges on pictures stay black.
13. **Opening screen**: after the game's own opening, every piece painted new by code. The first screen is the loading picture:
    a black sun with an arch and a line of light, a circle of moons, silver tendrils, the city as a mosaic of little tiles. Then
    blue paint spirals into the sun, it swells and rises to the top, silver wings run together into the neck, blue roots grow,
    gold washes in and curls, the palace comes together, and all of it goes to silver dust from the palace outward. Ground
    `#03031c`. The name and the tip stand outside the circle, the ring runs round it.
14. **Engraving**, each piece from one screen: gold dust, a thin frame and a curved lower right corner on cards, the gold mark on
    their strip (Motives); a second line, a curl in the free upper corner and a cut lower corner on rows and panels, the winged star
    at the picked row (Commissions); scrollwork in a window's upper corners, stars in all four (Agenda); a flourish after a heading
    (Time). Nothing runs under text. The sign for loading a mod is the clock's hand over a crescent, with a gap between them: closed,
    it reads as an anchor.
