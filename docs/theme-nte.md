# Hethereau theme notes

How the theme reads Neverness to Everness' menus, and the rules the CSS follows. Measured in 1920x1080 footage of the
character pages (Info, Arc, Console, Awaken, Esper Ability, Profile), the Exploration Guide, Event, the guild's reward
track, Hethereau Hobbies, commissions, item details, the phone and the settings. No game art, icons or fonts are used:
shapes are CSS and inline SVG. Colours were sampled from the footage, so they are close, not exact.

Files: `src/styles/themes/nte.css` (scrollbars, keyframes, imports), `nte-kit.css` (tokens, shapes, every kit class),
`nte-shell.css` (window, sidebar, page bar, the tape), `nte-screens.css` (screen classes), `src/splash/intros/nte.ts`
and `nte/` (the opening screen).

## Rules

1. **Page** (character page): near black (`#121213`) with the game's name pressed into it in broad leaning letters, 14
   degrees up, and a crimson tape (`#641a3b`) across the upper corner, its round start cut off by the sidebar.
2. **Bar**: black. The page's name is bold and leaning in a capsule, its sign in a ringed disc at the left end. The way
   out of a window is a cross in a round key.
3. **Keys**: a light grey pill (`#e3e3e5`) with near-black bold words in a dark ring with a thin grey line (Ascend, Go,
   Enhance). The rest are black capsules with a grey line. Red deletes.
4. **Tabs** (Exploration Guide): one black capsule in a grey line; the picked one is a hot pink pill (`#fe478f`) with
   near-black words. Two to four short choices (Attributes, Effects) are a light pill in a black capsule instead.
5. **Picked in a list** (Event): wine red (`#5e1039`) with a pink edge. In the sidebar, as on the character page, the
   sign stands on a pale turned tile over a pink one, and the words turn white.
6. **Values** (settings): what picks a value is a light pill with a triangle. A row is a thin capsule and gets a white,
   glowing edge under the pointer.
7. **Rows** (Exploration Guide): a grey plate (`#242527`) in a black frame with a grey line round it, pink when picked.
8. **Cards** (commissions, Hobbies): a grey plate with the picture let into it and the name below; pink frame when
   picked. Characters have the colour of their rarity along the foot of the picture.
9. **Faces** are discs in a pale ring; the one you are on has a yellow one.
10. **Progress** is the reward track's blue bar in a black groove.
11. **Account card**: the phone's black card with the lime corner of the hunter's level.
12. **Type**: Figtree, 500 to 800. Titles lean.
13. **Light scheme**: the white of the city map and the Hobbies board. The main pill turns black, the picked tab stays
    pink. Window heads stay black.
14. **Opening screen**: what the game shows when it starts (recordings). First its logo's moment: pure black, a flat white mark in the
    middle, thin dark grey brush arcs round it. The mark is gachamod's and the arcs are ours: never the game's or the studio's logo or
    lettering. That is the loading picture, and it moves (`nte.ts` `roundsOf`): arcs turn both ways, each at its own pace, wide dry ones out
    to the window's edges, the mark opens a little and closes over the light in it, small stars come and go. A still city as the loading
    picture was tried and went (owner, 2026-12-25: "seeing the city its.. pretty rough"); the city is only seen on the way through it.
    Then its title: high up beside a leaning glass tower with a green ring spreading on it, one long street straight away from the viewer with
    red and white signs, low houses, pink-violet trees, a wooded hill, a skyline with a needle and a tower with a red crown, a mountain with a
    mast on the left, the bay and a bridge on the right. The figure on the tower is left out. Everything is painted by code
    (`src/splash/intros/nte/`), no picture of the game is used.
    It's one flight: the arcs come closer and open like an iris, just where they were in the loading picture, the viewer leaves the tower, dives to the street and along it to a big screen
    on the corner house at its end, and the app is what that screen shows. The screen is a thing in the city, never a flat
    picture on top: seen from the side and from above until the last metres, with a steel case, lamps, cables and a mast before
    it and its light on the street, and the app lies on its glass corner for corner until the glass is the window. The game
    shows the title by day, at dusk and at night; what decides that isn't known, so here the PC's clock does: day from 7 to 17,
    dusk from 5 to 7 and 17 to 19, else night.
    By day the sun stands over the viewer's left shoulder, as in the recordings: navy shade, near-white roofs, blue fill. The shades are
    worked out once (`nte/shade.ts`) and only looked up in a frame; the print (contrast, soft white, darker corners) is part of the pass there is.
    Without a graphics card for the city the iris opens on the app.
