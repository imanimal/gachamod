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

Every feature picture anywhere is a card, never a bare screenshot. (GameBanana's covers are something else, below.) A card is
three things:

1. The stage: a gradient from the game's three `shader` colours (`site/src/games.ts`), lit from one side, with the
   site's fine grain.
2. One title (4 words at most) and one line under it. Words from the list below.
3. One piece of the real app, cropped to the part the title is about, enlarged until its text reads, rounded, with a
   soft shadow, running off one or two edges of the card.

The capsule sits small in the same corner of every card. No arrows, stickers, badges, glows, fake UI, made-up numbers
or quotes. No character art outside the app's own window. Mods shown in a card are fully dressed: nothing revealing,
nothing suggestive, on any card, page or clip.

Sizes: 1600x900 master. App text inside a card is at least 22 px on it.

### Covers

The first picture of a GameBanana page, which its lists show at 218x122. The owner, 2026-12-24: "just do a somewhat simple logo
readout in the center, big, and then a blurred background related to the game." Edition g in `covers.js`:

- The mark and the name in the exact middle, 70 % of the width, the same on every game. Nothing else.
- Behind it a place in the game, blurred until only light and colours are left: two or three rich ones, never grey. The middle is
  darker and has one light in it, so the logo seems to glow. Colour is what catches the eye in the list.
- The place comes from a mod's own page (a player's picture, credited like the others), or it's drawn. Never the makers' art.

## Voice

How the owner writes, from their own edits of the site, README and notes (2026-12-27):
- "I" for promises, opinions and thanks, "you" for the reader. gachamod by name, and it "will ... for you".
- Words go to what a reader worries about (warnings, data, bugs). Feature lists, changelogs and test status get cut.
- One long, easygoing sentence, then a very short one. Caveats and jokes in parentheses, right where they come up.
- Hedges a person would use (might, technically, though). At most one dry joke a text, where nothing is at stake.
- A worry gets the reader's own question as its heading ("What happens to my data?"). Other headings name the thing.
- Names again instead of "that" or "these seven". Say where: "on GameBanana".

Labels and buttons stay short and blunt. Sentence case, contractions, US spelling (favorite, license). No marketing words
(seamless, powerful, ultimate, elevate, effortless, supercharge), no em dashes, no "not just X but Y", no rule-of-three
slogans. Exclamation marks only for Ko-fi and thanks. Every number and every "all", "never" and "immediately" is looked up
first. Not "open source": the license allows no changed versions. Honest about risk: the unsigned installer, antivirus. Bans get one plain line in the README and one in the website's questions, and are named nowhere
else: not in the app, the posts or the command line (the owner, 2026-12-24). Never "safe" or "no risk" either, except in
the owner's own words.

The owner's own lines (2026-12-24, "GameBanana's lines" below) are headings as they are and exempt from all this.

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
| A patch breaks a mod | Dig through GameBanana for a fix | See what broke, and fix what can be fixed |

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
- Have a manager: 31 managers so far, then only their names
- Facts: Free, for Windows 10 and 11. Runs on XXMI, which gets installed for you. (The site puts the installer's size after
  "Free".)
- Small facts in a row (site, `CHIPS`): Hide or blur adult mods. Share your mods as a ZIP. Shows which mods have updates.
- Button: Download for Windows

| Card | Title | Line | Shows |
| --- | --- | --- | --- |
| cover | gachamod | (none) | "Covers" above |
| install | Installing mods | GameBanana is in-app. Press Install and gachamod will turn the mod on for you. | Browse: a few mod cards, one installing |
| swap | Changing skins | F7 opens a menu over the game. Pick a skin and your character's wearing it. (Silver Palace and NTE ask the first time.) | the F7 menu, a character's skins |
| fix | After a patch | Patches break mods. gachamod shows you which ones, and fixes the ones that can be fixed. | Problems: broken mods, one just fixed |
| move | Switching managers | From JASM, XXMM, IMM and 28 more, in one click. (That is all games: a game's own card and page say its own count, Genshin 15 more, Star Rail 13, ZZZ 19, WuWa 12. Endfield: From JASM, IMM, Hestia and 6 more, in one click. HI3: From FlairX and Nahida Desktop, in one click. Silver Palace: From Aurora, Silverium and Silver Palace Mod Manager, in one click. NTE: From Aurora, in one click.) | Mods from other managers |
| profiles | Profiles | Save what you've got on, and switch between setups with a hotkey. | Profiles with hotkeys |
| themes | Themes | gachamod is designed to look like your favorite game. Try out the themes: (the owner's words, on the site as they are; a game's own card: The app looks like Silver Palace's own menus, in dark or light.) | the same screen in several themes; on a game's own card in dark and light |
| keys | Keys | F8 lists every key of every mod you've got on. You can change them there, too. | the key list |
| toggles | Toggles | Set a mod up once, and everything's still like that next time you play. | a mod's Toggles, a few set |
| 3d | 3D preview | Turn a mod around before you put it on. | no card: text only (the demo has no real model to show) |
| drag | Drag and drop | Drop a mod on a character, an outfit or a profile. | a mod mid-drag over a character |
| storage | Storage | See what takes up disk space, and clear out what you don't need. | Storage: the total and its bars |
| downloads | Slow downloads | A download that stays slow moves to another GameBanana server and carries on. (Under 1 MB/s for 8 seconds with 8 MB or more to go, at most 3 moves: download.rs.) | Downloads: one that moved |
| foryou | Mods for you | Picked from the characters you have mods for and the creators you follow. | Browse, For you |
| reshade | ReShade | Filters over the picture. You paste one line into XXMI Launcher, once. | Settings, ReShade |
| sp-reshade, nte-reshade | ReShade, OptiScaler | Filters over the picture and another upscaler, both set up from the app. (OptiScaler: only these two.) | both panels |

Start steps (in order): 1. Run the installer. 2. Pick your game. No XXMI yet? gachamod installs that too. 3. Press Install
on a mod, then Play.

### GameBanana's lines

The owner's list for the store pages (2026-12-24), in this order of weight. `docs/gamebanana/posts.html` has the exact words
(`EN`), `docs/gamebanana/lang` the other languages. Orange there: the first two. Blue: the rest.

1. Name a feature, we have it (the feature list folded up under it, ending in "More to come soon")
2. One click import. The last mod manager you'll ever need
3. F7 menu in the game: installing, toggles, skins, profiles with their own keys
4. Pick your game, press Install, press Play
5. Looks just like your game
6. You don't even have to touch your mods: there's a command line for chatbots
7. Constant updates, from GitHub and the comments. "I'll fix it as soon as I see it."

## True things to keep true

- Swapping mid-game is on by default in every XXMI game. Tested in the game: Genshin, ZZZ, NTE, Silver Palace. Say "not tested" for Star
  Rail, WuWa, Endfield and HI3 wherever F7 is advertised. Silver Palace asks at the first Play, since Silverium goes into the
  game. NTE asks the same way, for Anomaly.
- Fixes cover the patches in `crates/gacha-core/data/fixes` (2026-12-22): ZZZ to 3.4, WuWa to 3.8, Star Rail to 3.4 and some
  characters to 4.6, Genshin to 7.2, Endfield to 1.6 (nobody has seen those in the game yet). Genshin's come from the table of Fix All
  Character Mods by SilentNightSound (gamebanana.com/tools/16433), credited with their name, that link and their Ko-fi (ko-fi.com/silentnightsound). Never write that somebody gave their OK. HI3, Silver Palace, NTE and the community games have no fixes. Say how far wherever a fix is promised for one
  game. Fix cards only for ZZZ and WuWa.
- The command line works for chatbots that can use a terminal (Claude Code, Codex, Gemini CLI). A chatbot on a website can't
  use it: never suggest that.
- Bringing mods over can be undone, except from IMM and No Reload Mod Manager, whose mods move instead of being copied.
- A removed mod's files are deleted right away by default ("trash.days" 0). The app keeps its name, settings and link, and a
  mod with no GameBanana link goes to the Recycle Bin. Never say removed mods go to a trash.
- Toggles of a mod turned on mid-game come back at the next start, so say "next time you play".
- The website's longer texts (steps, Before you install, Questions) are in `site/src/words.tsx`.
- The 3D view shows toggles as they are; it doesn't redraw when one changes.
- The community games have no theme of their own: they get gachamod's. HI3 has one in the app (Hyperion), but the website
  leaves HI3 out for NTE (owner, 2026-12-24) and shows it under gachamod's icon with "Other games".
- Managers it brings mods over from: 31, counted from "Imported" in `docs/managers.md` without the rows that are no manager (mods put in
  by hand, "None: ...") and ARG (its own data isn't read). Recount when that changes; `docs/gamebanana/build.mjs` checks it.
- Mods break the games' terms. Any manager carries that risk. Say it wherever someone downloads.
- The first installer isn't signed (More info, Run anyway). Updates are signed.
- Free, CC BY-ND 4.0, source on GitHub. Not affiliated with any game company.
