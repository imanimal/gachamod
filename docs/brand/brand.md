# gachamod brand

One look and one set of words for the site, the store pages (GameBanana, Caimogu), GitHub, Ko-fi and link previews.
Change a line or a rule here first, then where it's used.

## Mark and type

- Name: `gachamod`, always lowercase, one word.
- Mark: the open capsule with its star (`site/src/capsule.svg`), wordmark `site/src/wordmark.svg`. The hero's liquid
  metal capsule (`site/src/Mark.tsx`) is the brand's one big graphic; the owner likes it, its intro and the theming.
- Lid colour carries the game: purple `#8f80ff` for gachamod itself, the game's `lid` from `site/src/games.ts`
  elsewhere. Base stays silver. Nothing else in the mark changes.
- Ground: warm near-black `#0d0b0c`, text `#f5f0ea`. Never a flat colour behind a picture: always the stage (below).
- Titles: Science Gothic 680, 84% width, tight. Text: Geist. Small facts: JetBrains Mono. Fonts in `site/src/fonts`.
  Chinese, Japanese and Korean titles: the system's heaviest sans (Microsoft YaHei Bold, Yu Gothic Bold, Malgun Bold).

## Cards

Every feature picture anywhere is a card, never a bare screenshot. A card is three things:

1. The stage: a gradient from the game's three `shader` colours (`site/src/games.ts`), lit from one side, with the
   site's fine grain.
2. One title (4 words at most) and, except on covers, one line under it. Words from the list below.
3. One piece of the real app, cropped to the part the title is about, enlarged until its text reads, rounded, with a
   soft shadow, running off one or two edges of the card.

The capsule sits small in the same corner of every card. No arrows, stickers, badges, glows, fake UI, made-up numbers
or quotes. No character art outside the app's own window. Mods shown in a card are fully dressed: nothing revealing,
nothing suggestive, on any card, page or clip.

Sizes: 1600x900 master. GameBanana's lists show the first picture at 218x122, so a cover's title is at least 130 px
tall type and the card still says what it is at 218 px wide. App text inside a card is at least 22 px on the master.

## Voice

Short, blunt, how a player would say it to a friend. Sentence case, contractions. Say what it does, then stop. No
marketing words (seamless, powerful, ultimate, elevate, effortless, supercharge), no exclamation marks, no em dashes, no
"not just X but Y", no rule-of-three slogans, no questions as headlines except in the FAQ. Honest about risk: the
unsigned installer, antivirus, bans. Bans get one calm line, never a headline or "you can get banned": against the rules,
no ban wave over skins that we know of, hide your UID. Never "safe" or "no risk" either.

No sentence starts with "It": name the thing, or tell the reader what to do. "See which mods a patch broke", not "It finds
the mods a patch broke". `node scripts/wording.mjs <files>` finds the usual slips.

## Pitch

Who it is for, in this order. Every page speaks to 1 first.
1. People who have never modded, or do it by hand (XXMI, unzip, drop in a folder, F10). By far the most people: the
   loaders have 540k to 1.4M views a game on GameBanana, most managers 20k to 190k. What they need to hear: you do not
   have to know any of that.
2. People with a manager. They hear: your mods come with you, and it does what you kept asking the old one for.

What people keep asking other managers for (522 comments on 9 managers' GameBanana pages, read 2026-12-21), most common
first, and what gachamod does:
- New characters missing until the author updates it: the list comes from GameBanana, refreshed daily.
- It will not start without the right runtime: one installer.
- I do not get how to set it up: pick your game, it sets up XXMI.
- Let me use more than one mod on a character: mods that do not clash stay on together, and Keep both overrides.
- It lost or moved my mods: they stay where they are, and undo is one key.
- My toggles reset each time I switch: they are saved with the mod and come back with it.
- A random button: Shuffle outfits, each Play or once a day.

Rules: never name another manager as worse, never claim "best", show it. The comparison is with doing it by hand.

By hand / with gachamod (one table, site and README):

| | By hand | With gachamod |
| --- | --- | --- |
| Set up | Find the right loader, then find the Mods folder | Pick your game |
| Get a skin | Download, unzip, drag into the folder | Press Install |
| Change skins | Rename folders, press F10 | Press F7 and pick one |
| Toggles | Set them again every time you switch | Stay how you left them |
| Keys | Look them up on each mod's page | Press F8 and see all of them |
| A patch breaks a mod | Dig through the comments for a fix | See what broke, and fix what can be fixed |

## Words

The website's are in `site/src/words.tsx`. The same words go everywhere else, shorter where there's less room.

- Titles name the thing, the way the app's own menus do. No slogans, no "your X does Y", no two-word sentences side by side
  (owner, 2026-12-22: "catchphrases and one-liners ... AI-first and lifeless"). The store cards and posts still have the old
  titles: change them with the next redraw.
- Headline (site hero, release posts): Mods for gacha games
- Label (above the headline): gachamod, a mod manager for Windows
- Under it: Grab skins off GameBanana and swap them mid-game. gachamod does all the setup, so you don't need to know
  anything about modding.
- Under it, short (GameBanana's summary line, chats): Grab skins off GameBanana and swap them mid-game. gachamod does all
  the setup.
- New to this: Modding for the first time
- Have a manager: 28 managers so far, then only their names
- Facts: Free, for Windows 10 and 11. Runs on XXMI, which gets installed for you. (The site puts the installer's size after
  "Free".)
- Small facts in a row (site, `CHIPS`): Hide or blur adult mods. Share your library as a file. Shows which mods have updates.
- Button: Download for Windows

| Card | Title | Line | Shows |
| --- | --- | --- | --- |
| cover | gachamod / <game> | (none) | the app's window in that game's theme |
| install | Installing mods | GameBanana is in the app. Press Install and the mod's on. | Browse: a few mod cards, one installing |
| swap | Changing skins | F7 opens a menu over the game. Pick a skin and your character's wearing it. | the F7 menu, a character's skins |
| fix | After a patch | Patches break mods. gachamod shows you which ones, and fixes the ones that can be fixed. | Problems: broken mods, one just fixed |
| move | Switching managers | From JASM, XXMM, IMM and 25 more, in one click. (That is all games: a game's own card and page say its own count, Genshin 15 more, Star Rail 13, ZZZ 19, WuWa 12. Endfield: From JASM, IMM, Hestia and 6 more, in one click. HI3: From FlairX and Nahida Desktop, in one click.) | Mods from other managers |
| profiles | Profiles | Save what you've got on, and switch between setups with a hotkey. | Profiles with hotkeys |
| themes | Themes | Genshin, Star Rail, ZZZ, WuWa and Endfield have themes that look like the game's own menus. Every other game gets gachamod's own theme. | the same screen in several themes |
| keys | Keys | F8 lists every key of every mod you've got on. You can change them there, too. | the key list |
| toggles | Toggles | Set a mod up once, and everything's still like that next time you play. | a mod's Toggles, a few set |
| 3d | 3D preview | Turn a mod around before you put it on. | no card: text only (the demo has no real model to show) |
| drag | Drag and drop | Drop a mod on a character, an outfit or a profile. | a mod mid-drag over a character |
| storage | Storage | Shows duplicates and mods you never use. | Storage |

Start steps (in order): 1. Run the installer. 2. Pick your game. No XXMI yet? gachamod installs that too. 3. Press Install
on a mod, then Play.

## True things to keep true

- Swapping mid-game is on by default in Genshin and ZZZ, where it was tested. In Star Rail, WuWa, Endfield and HI3 it's
  a setting. PGR and Identity V don't have it.
- Fixes only cover patches in `crates/gacha-core/data/fixes`: ZZZ to 3.3, WuWa to 3.7, Star Rail to 3.4, Genshin to 5.4.
  Say how far wherever a fix is promised for one game. Fix cards only for ZZZ and WuWa, whose data is current; Genshin and
  Star Rail say it in text. Endfield gets a warning only, HI3 has nothing.
- Bringing mods over can be undone, except from IMM and No Reload Mod Manager, whose mods move instead of being copied.
- A removed mod's files are deleted right away by default ("trash.days" 0). The app keeps its name, settings and link, and a
  mod with no GameBanana link goes to the Recycle Bin. Never say removed mods go to a trash.
- Toggles of a mod turned on mid-game come back at the next start, so say "next time you play".
- The website's longer texts (steps, Before you install, Questions) are in `site/src/words.tsx`.
- The 3D view shows toggles as they are; it doesn't redraw when one changes.
- HI3 and the community games have no theme of their own: they get gachamod's. So wherever a game is picked, only the five
  with a theme get a button, and the last one is gachamod's icon with "Other games" (owner, 2026-12-22).
- Managers it brings mods over from: 28, counted from "Imported" in `docs/managers.md`. Recount when that changes.
- Mods break the games' terms. Any manager carries that risk. Say it wherever someone downloads.
- The first installer isn't signed (More info, Run anyway). Updates are signed.
- Free, CC BY-ND 4.0, source on GitHub. Not affiliated with any game company.
