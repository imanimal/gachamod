# Marketing pictures

Every picture for GameBanana, Caimogu, GitHub, Ko-fi and link previews is a card made here from the real app. The look
and the words are in `brand.md`: change them there first, then in `cards.mjs`.

```
node docs/brand/render.mjs                 captures the app again and renders everything (about 10 minutes)
node docs/brand/render.mjs zzz fix         only what the words match: games, kinds of card, en or zh, or part of a name
node docs/brand/render.mjs --keep zzz      renders from the captures already there (seconds a card)
node docs/brand/render.mjs --serve         the cards page, to work on one: http://localhost:1452/docs/brand/cards.html
```

Run it before a release, then `node docs/brand/covers.mjs use g` for the covers. Look at `out/sheet-en.jpg`, `out/sheet-zh.jpg` and
`covers/sheet.jpg` (the covers, also at GameBanana's list size). It ends with an error and
a list when a capture failed or a card's title or line touches the app's picture. Cards that left the lists are deleted.

| File | What it is |
| --- | --- |
| `cards.mjs` | every card: words, games and their card lists (`KINDS`), and which part of which capture each shows |
| `cards.html`, `cards.css`, `cards.js` | the one template that draws them |
| `render.mjs` | takes the pictures of the cards and makes the contact sheets |
| `covers.mjs`, `covers.js`, `covers-app.mjs` | the covers, first picture of each GameBanana page, in several editions. `node docs/brand/covers.mjs use g` puts the one in use into the galleries. Again after `render.mjs`, which still draws older covers |
| `capture.mjs` | takes the pictures of the app from the browser demo, into `captures/` (not in git) |
| `gifs.mjs` | the GameBanana GIFs (`<game>-motion.gif`, `<game>-skins.gif`), recorded from the demo on port 1453 |
| `mods.mjs`, `mods.json` | the GameBanana mods the pictures may show, picked by eye |
| `shown.mjs` | asks the page whose mods are on screen when a picture is taken, and keeps the answer in `shown.json` next to the pictures. This folder's `shown.json` is for the banner here, `out/` and `site/public/og.png` |
| `credits.mjs` | makes the credits from those lists: `credits.json`, `credits.md` (linked in the README), `credits-site.json` and `MODS` in both `posts.html`. `--check` only looks, and `render.mjs` runs that after every retake |
| `credits-more.json` | who a mod's text credits and the Credits box on its page doesn't have. Filled in by hand |
| `readme-banner.png` | the README's banner, the one rendered picture in git here besides `site/public/og.png` |

Pictures go to `docs/gamebanana/pictures/<game>-<number>-<card>.jpg` and `docs/caimogu/pictures/` (Chinese). The
number is the card's place in the game's list in `KINDS`, which is the order to upload them in. `posts.html` on both
pages uses the same names.

This replaces `docs/gamebanana/shoot.mjs` and `site/scripts/shots.mjs`. The website makes its own pictures with
`site/scripts/pictures.mjs`, from the same mods (`mods.json`) and a copy of `GAMES` in `capture.mjs`: change a game's
installed mods in both.

## Changing a card

- Words: `brand.md`, then `WORDS` in `cards.mjs`, in both languages. A title is one row on a `wide` card, two or three
  on the others (`\n`).
- What it shows: `PIECE` in `cards.mjs`, or `OWN` for one game. A piece starts at a named part of a capture (`boxes` in
  `capture.mjs`), so it follows the app when its layout moves.
- A new card: a shot in `capture.mjs` (`SHOTS`) with its parts, its words, its `PIECE`, and its name in `KINDS`.
- App text on a card is at least 22 px: take the capture in a smaller window instead of shrinking it.

## Credit for the mods

Everyone whose mod can be seen in a picture gets credit, also when it's small, cut off or only in a clip for a moment.
After taking pictures again, here or for the website (`site/scripts/pictures.mjs`, `clips.mjs`):

```
node docs/brand/credits.mjs
```

It says what's missing. For a mod it doesn't know yet, read the mod's page: who the text credits goes in
`credits-more.json` (`[]` for nobody), and an author who doesn't want the mod shown gets another one in its place. A mod
taken out on its author's request leaves `mods.json` and `GAMES` in `capture.mjs` and `site/scripts/demo.mjs`, then the
pictures are taken again.

## Mods in the pictures

Every mod shown has to be fully dressed. The demo's Browse and library only show what `mods.json` holds, never
GameBanana's live lists. To swap one: `node docs/brand/mods.mjs sheet zzz` draws the game's most liked mods with their
ids, `add` or `keep` saves the ones you pick, and `GAMES` in `capture.mjs` says which are installed.
