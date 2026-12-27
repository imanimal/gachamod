# Starsea theme notes

How the theme reads Petit Planet's menus, and the rules the CSS follows. The game was not out when this was made, so
the references are pre-launch footage: the wardrobe, the inventory and its side tabs, crafting, the build bar, the
dialog box, the photo mode tip and the ribbon banners, all from the
[Pre-Launch Special Program](https://www.youtube.com/watch?v=CTQeBMLVY1M) and the
[A Planet Woven from Dreams](https://www.youtube.com/watch?v=cL54dU9s-so) trailer on the
[official channel](https://www.youtube.com/@PetitPlanetGame). The night sky comes from the
[official site](https://planet.hoyoverse.com/en-us/home), and [r/PetitPlanet](https://www.reddit.com/r/PetitPlanet/)
was checked for player screenshots. No game art, icons or fonts are used: shapes are CSS, gradients and inline SVG.
Hex values were sampled from video frames, so they are close, not exact.

Files: `src/styles/themes/pp.css` (the parts list), `pp-kit.css` (tokens, textures, every kit class), `pp-shell.css`
(window, sidebar, page bar), `pp-screens.css` (screen classes), `pp-night.css` (the dark scheme). The opening is
`src/splash/intros/pp.ts` and `pp.css`.

## The idea

Cream paper with soft round corners, brown ink, and warm charcoal for controls. The menus look like a scrapbook
more than a dashboard: everything is a pill, a disc or a rounded card, nothing has a sharp corner or a hard
outline. Honey yellow is the one loud colour and it means picked. Dotted lines and small rounded stars decorate.

Light is the native scheme, shown only on a light Windows or when it is picked. The dark scheme keeps the same shapes under the night sky from the official site: the
paper turns deep blue, the ink turns cream and the controls swap to cream pills with dark text.

## Rules

1. **Paper**: cream (`#f4f0de`) with a faint speckle of dots and four-point sparkles, lit warm from the top right.
   The view, panels, dialogs and the sidebar are paper. Cards and rows are a lighter sheet (`#fbf8ec`).
2. **Cocoa**: a warm charcoal (`#34302c` to `#57524c`) with cream text. Main buttons, icon discs, menus, toasts,
   the bulk bar and the tab capsule are cocoa, like the wardrobe's tab bar and the build bar's dock.
3. **Honey means picked**: the open view, the open tab, a chosen chip, a switch that is on, the on mark on a mod
   card. A picked item gets a honey ring outside a thin paper gap.
4. **Pills and discs**: buttons, fields, chips and tabs are full capsules. A button's icon sits in its own disc at
   the left end (honey on a cocoa button, cocoa on a paper one). Icon buttons are discs. Close is a cocoa disc in
   the top right corner, as in every menu in the game.
5. **Side tabs**: the sidebar's views copy the inventory's side tabs. Each icon sits in a tan disc; the open one is
   a honey pill with its icon in a cocoa disc.
6. **Cards**: 16 px corners, the picture inset 5 px with 11 px corners, the name under it. Hover draws a cocoa
   ring, picked adds a honey ring. An on mod shows a honey disc with a tick in the picture's corner, like the
   wardrobe's check.
7. **Headings**: panel and dialog titles are brown ink over a dotted line. Section heads are a small star, the
   label, then a dotted line to the edge. Dialog titles are centred.
8. **Page bar**: paper with a cloud edge along its bottom (a row of small half circles), and the page icon in a
   honey disc.
9. **Hover tips** are the photo mode's pale honey bubble (`#f8e07c`) with brown text.
10. **Type**: Rubik, medium weight, bold for titles. The game's own font is a rounded Chinese face (Hanyi) with
    Inter for Latin text; Rubik is the closest open rounded face already in the app.
11. **Motion** is soft and short: dialogs pop up a few pixels, menus drop in, a small star circles a planet at the
    foot of the sidebar and stops when the window is idle or motion is reduced.
12. **Night**: deep blue paper (`#1a2150` to `#36417a`), cream ink, a sky glow at the top right. Menus and toasts
    go a step darker blue; hover rings turn cream so they still show.

## Colour

| Use | Hex |
|---|---|
| Paper, light sheet, page | `#f4f0de`, `#fbf8ec`, `#ebe5d1` |
| Wells and tracks | `#e4dcc6`, `#d8ccbc`, `#cfc4ae`, `#b3a58b` |
| Ink | `#3f3122`, `#5a4632`, `#6b5641` |
| Cocoa | `#34302c`, `#44403c`, `#57524c` |
| Cream (text on cocoa) | `#fffce0`, `#ddd5bf`, `#bdb5a1` |
| Honey | `#fcd46c` (`#f4c858` shade, `#f8e07c` tip, `#7a5400` as text) |
| Leaf, the game's ribbon green | `#7eba72` |
| Lilac, teal (craft screen, rings) | `#a898d8`, `#8cb4bc` |
| Night sky | `#1b2554`, `#24306a`, `#3c5a9c`, horizon `#6cc0de` |
| Night paper and ink | `#1a2150`, `#232c5c`, `#2c3668`; `#f6f0d8`, `#d8d1bb`, `#b2b7d4` |
| Tones on paper | ok `#2f6e2a`, warn `#8a4a00`, bad `#a8352b`, info `#2b62a0` |
| Tones on cocoa and night | ok `#9fd88f`, warn `#ffb35c`, bad `#ff9a8a`, info `#8fc4ff` |

The game's own colour in the app (`accent` in games.rs and the setup look) is the ribbon green `#7eba72`. Inside
the theme the picked colour is honey; Appearance also offers Leaf, Lilac and Sky.

## Textures (custom properties in pp-kit.css)

`--speck` (dots and sparkles for paper; pale ones at night), `--star` and `--star-ink` (a rounded five-point star,
honey and tan), `--tick` (the check on a switch knob and on a mod card), `--dots` (a dotted line in the current
colour).

## Fonts

Rubik (400 to 700), already bundled for New Eridu under `src/styles/fonts/` (OFL). JetBrains Mono for code.

## Still to check after launch

The references are pre-launch footage. Once the game is out, compare against the shipped Settings, shop, phone
and confirm dialogs, and check whether the menu colours or the font changed.
