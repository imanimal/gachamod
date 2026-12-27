# Hyperion theme notes

How the theme reads Honkai Impact 3rd's menus, and the rules the CSS follows. The menus were redone for Part 2: the
bridge, Valkyrie, equipment, team and Attack screens in 7.1 (December 2023), the settings in 7.3 (February 2024).
Mail, Supply, missions and every pop-up kept their blue look, and the game still shows both today. The theme takes
each part from where the game has it now, so pages follow the bridge and dialogs follow the pop-ups.

References, sizes measured at 1280 x 720 and colours sampled from the pictures:

| Screen | Version |
|---|---|
| Bridge (home), five scenes | 7.1 test, and the global version in December 2026 |
| Valkyrie page, three types | 7.1 test, global 2026 |
| Valkyrie list with its filter and sort bar, filter sheet | 7.1 test |
| Level, weapon, stigmata and skill pages, skill detail, equipment picker | 7.1 test |
| Glossary panel, team page, team presets | 7.1 test |
| Attack: recommended, attack, challenge, event | 7.1 test |
| Settings, Keys page | 7.3 |
| Mail, item details, redeem code pop-up, supply results | 9.1 (October 2026) |
| Supply banner, battle pass missions, equipment storage, news | 5.2 to 8.x, only where 9.1 still matches |
| Valkyrie page with leaning cards, blue panels, yellow Back and Home | before 7.1, a picture the owner picked |

No shop page and no picture of the Graphics page turned up. No game art, icons or fonts are used: shapes are CSS,
gradients and inline SVG.

Files: `src/styles/themes/hi3.css` (keyframes, scrollbars, the other accents, imports), `hi3-kit.css` (tokens,
textures, every kit class), `hi3-shell.css` (window, sidebar, page bar, the scene), `hi3-screens.css` (screen classes),
`hi3-cards.css` (the Valkyrie cards).

## The idea

The page is a dim scene with a glow at the horizon, and thin smoked sheets float on it. Each sheet has a second,
broken outline around it, like a targeting frame. What you pick turns into a solid white plate with dark words. Item
cells carry a white name plate under the picture. A pop-up is a different thing: a blue screen with a white rim, cyan
brackets at both sides and two flat keys, sky blue to go back and yellow to go on.

## Rules

1. **Scene**: night blue (`#181e2e` at the top, `#1a1b2c` at the foot) with one band of light at about three quarters
   of the height in the colour of the Valkyrie's type, a little dust and one or two very long thin arcs.
2. **Sheet**: `#23233a` at 60 to 80%, square corners, a 1 px line (`#62616b`, light violet grey), and a weave of tiny
   dots 3 px apart. Corners carry a brighter tick 7 px long.
3. **Broken frame**: cells and big keys have a second 1 px outline 4 px further out. It is open in three places: at
   the right end of the top edge, the upper third of the right edge, the left third of the bottom edge. A dash in the
   type's colour, 18 x 3 px, sits on the top edge near the right corner.
4. **Picked is white**: the open tab, the open settings page, a picked filter. `#e9e9ec` to `#ffffff` with `#35363f`
   words, no rounded corners, no colour. A picked filter also shows a pale green ring with a tick at its right end.
   A picked cell keeps its look and gets a 3 px frame, white inside and the type's colour outside, with a glow.
5. **Tab bar**: one dark band (`#2e2f50`) 30 px high, equal parts, grey words (`#a3a4b8`), the open part white.
6. **Item cell**: picture, then a white plate 24 px high (`#ffffff`, `#eeedf2` on Attack) with dark grey numbers or
   the name, then a 3 px line in the rarity's or type's colour. Under a name comes one line in steel blue. What is
   off or locked gets a dark plate (`#484653`) with white words.
7. **Keys on a page**: white with a fine checker that fades toward the middle and dark words (Select, Details); amber
   (`#ffb439`) for the one main key; a dark box with a grey line for the quiet ones; wine red (`#893560`) to remove;
   teal (`#68bac8`) to copy. 32 px high, square.
8. **Pop-up**: up to 60% of the width, blue from `#18304f` to `#177dae`, a white rim of 2 px that is 5 px thick at the
   ends of both sides, corners of 10 px, a cyan bracket (`#01c3ff`, 4 px) 6 px outside at the left and right, a blue
   glow. A darker title band 66 px high with the title in cyan in the middle and "- DIALOG -" under it, a faint
   exclamation mark in a ring at the left, the cross in a box at the top right. Rows of small dots 16 px apart and a
   small square in each corner. Two keys share the foot, corners of 4 px: the main one `#ffe14b` with dark words, the way back an
   outline. (The game fills that one with `#01c3ff`; here a window has one filled key, spec.md.)
9. **Bridge column**: the buttons on the left are upright hexagons 58 x 66 px with a hatched face that turns cyan
   toward the bottom, a broken outline and a bright lower edge, white icon, label beside it in capitals. Every second
   one stands 40 px further in. The sidebar is that column.
10. **Bridge keys** (Armada, Dorm, Friends): see-through, teal rising from the bottom, a 3 px bright line
    (`#8ef3ff`) as the lower edge, a short cyan dash above the right end, icon left, name right.
11. **Alerts** are a red dot (`#ee235e`) with a white ring and a soft glow; counts sit in the same dot.
12. **Page name**: 30 px bold in white, a dark square with the page's sign at its left. Section names stand on a
    hairline that starts with a small plus.
13. **Colour**: white and grey carry the menus. Cyan (`#7ccad5`, `#5cc8ea`) is level bars, bonuses and small labels.
    Gold (`#ffb84d`) is "max", amber the main key. The type's colour is only light: the glow behind, the frame around
    the picked cell, the dash and the line of a cell.
14. **Type**: a plain grotesque in medium and bold, sentence case, capitals only in the bridge column. Numbers are
    heavy and narrow, white on sheets and dark grey on plates. Nothing leans on the new screens, so only the words on
    a Valkyrie's card do.
15. **Small marks**: a strip of barcode under pictures and names; under a key its shortcut in a tiny dark label
    (Esc, Home). The strip along the foot of the window is black with the shortcuts in grey.
16. **Motion**: short and straight (120 to 240 ms). Sheets slide in 14 px and fade. A frame closes its gaps when you
    point at it.

## Valkyrie cards

The one part taken from the menus before 7.1, because the owner wants it: her card from the old Valkyrie page. Measured
at 1920 x 1080 on a card of 220 x 292 px:

- The sides lean 13.3 degrees to the right (13.5 here), round corners of about 22 px, frame 11 px, the strip at the
  bottom 56 px (a fifth of the height). 28 px stand between two cards. The picture inside stays upright.
- White frame and strip. A star sticks out over the frame at the lower left, the level stands at the right in heavy,
  narrow, leaning digits (`#2f2431`).
- The field behind her is blue, orange or violet, dark at the top right and light below, with a dot screen.
- Picked: frame and strip `#ffe14b` with a soft yellow glow. Not owned: frame `#959597`, picture dimmed, a white
  padlock half over the frame at the top right, a puzzle piece in the strip.

Here the strip has the name and, for the level, the number of mods. The star carries the number of mods that are on
(pale blue and empty when none is), the padlock and the grey stand for a character without mods. The colour comes from
the name, so it stays the same everywhere. Under the pointer, focused or picked the card turns yellow and takes a short
step up. The button itself leans: clicks and the focus ring follow the shape. Small versions (Home, the picker in Browse,
the menu over the game) keep frame, slant, colour and yellow and leave out star, number and puzzle piece.

## The opening, the menu in the game and the setup window

- Opening (`src/splash/intros/hi3.ts`): the bridge's Attack key with its six neighbours. Light climbs in it, then six
  blades slide apart and the app shows through a growing hexagon. 1.09 s, one change of brightness anywhere on screen.
  Before it plays the key stands there with the tip's icon in it, a light running round its edge.
- The menu the game itself draws (`crates/gacha-core/src/live/menu.rs`, `Look::Hi3`) is a pop-up: dark title band with
  cyan words and the faint exclamation mark, white rim, blue rows, white for the picked one, pictures in leaning white
  frames that turn yellow.
- The menu over the game and the setup window use the page's sheets.

## Accents

What glows (rule 13) follows the Valkyrie types, in the game's words: Mecha `#3fc8f0` (the default, as on the
bridge), Biologic `#ffa928`, Psychic `#f56fe0`, Quantum `#8f82ff`, Imaginary `#e8cf94`, Stardust `#ff9a92`.

## Light scheme

The game is dark, so dark is the default. In light the scene turns into the pale violet haze of the Attack page
(`#e6e8f3` with a glow), sheets are white glass with dark words, and what is picked flips to the dark blue of the tab
bar (`#2c2e4c`) with white words. Cells keep picture, white plate and line. Pop-ups turn pale sky blue with the same
rim, brackets and keys.

## Colour

| Use | Hex |
|---|---|
| Scene | `#181e2e`, `#20233a`, `#1a1b2c` |
| Sheet, its line, its bright tick | `#23233a`, `#62616b`, `#b4b5c6` |
| Filter sheet, filter row | `#0a0b1a`, `#32323e` |
| Settings column | `#2b2637` to `#32456c` |
| Tab bar | `#2e2f50` |
| Picked, name plate, plate of what is off | `#f1f1f4`, `#eeedf2`, `#484653` |
| Words on white, second line on white | `#35363f`, `#2b6796` |
| Main key, teal key, remove | `#ffb439`, `#68bac8`, `#893560` |
| Pop-up, title band, bracket | `#1a4067` to `#177dae`, `#18304f`, `#01c3ff` |
| Pop-up keys, remove in a pop-up | `#01c3ff`, `#ffe14b`, `#fe8a73` |
| Alert | `#ee235e` |
| Words on sheets | `#ffffff`, `#c6c7d6`, `#a0a1b6` |

## Textures (custom properties in hi3-kit.css)

`--weave` (the dots of a sheet), `--ticks` (the bright corners), `--frame` (the broken outline), `--checker` (the ends
of a white key), `--grain` (the dots of the amber key), `--barcode` (a mask), `--hex` and `--hex-on` (the column's
hexagons), `--plus` (the start of a hairline), `--dots` (the dots of a pop-up).

## Fonts

Geist for text and Anton for big numbers, with JetBrains Mono for code, all OFL and bundled under
`src/styles/fonts/`. The game's own fonts are not used.

## What differs on purpose

- Words on the amber key are dark. The game's white ones don't reach 2:1.
- The horizon glow is dimmer than behind a Valkyrie, because words lie on it.
- The mods in the menu over the game sit in white frames, the one in use in a yellow one, so they read over any picture.
- The sidebar shows which page is open as a white plate, taken from the settings column. The bridge has no open page.
