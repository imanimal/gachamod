# GameBanana pages

One page per game, in the order to post them: Silver Palace, Genshin, ZZZ, NTE, Star Rail, WuWa, Endfield, HI3, then the
community games (PGR, P5X, GF2, Identity V, Stella Sora, Action Taimanin).

| File | What it is |
| --- | --- |
| `posts.html` | the English text (`EN`, the form's other fields in `HEAD`, one page's own wording in `ONLY`, lines left out in `GONE`), what's true per game (`GAMES`), and the page to read, edit and copy them. Open it in a browser |
| `lang/<code>.js` | the same texts in seven languages. `lang/README.md` has the rules and the English of every text |
| `build.mjs` | checks everything and writes the finished pages to `out/`: `<game>.html`, `<game>.title.txt`, `<game>.summary.txt`, `<game>.feedback.html`, `<game>.file.txt` |
| `pictures/` | the cards, made by `docs/brand/render.mjs` |

```
node docs/gamebanana/build.mjs            after every change
node docs/gamebanana/build.mjs --post     right before pasting: pictures, credits and links have to be up too
node docs/gamebanana/build.mjs --draft    writes to out/draft although something is wrong, to look at
```

`out/` is emptied first, so what's in there passed. The build fails when a text is missing or too long, a link is broken, a
tag is used that GameBanana drops, a page has over 270 words outside the folds, or `GAMES` says something else than the
code: F7 on by default (live.rs), the newest patch in the fix data, the count of managers (docs/managers.md), themes, names.

## How a page is put together

- GameBanana shows the first 600 px of a description and folds the rest behind "Show More". The text is 502 px wide at every
  window size, so that's about 26 lines. The headline, the website, the feature list, the languages and all six points have
  to end above that line; `posts.html` draws it. Pictures, fixes, steps, warnings and links come after.
- The points are the owner's list (`docs/brand/brand.md`, "GameBanana's lines"). Orange: the headline and the import, the two
  big ones. Blue: the other points. Green is what links look like there, so only things to click are green.
- The feature list is folded: a few words each, only what the game really has, "More to come soon" at the end. A new feature
  goes there (`features`, a key in `EN`, and in every language). A point only gets in when another one goes out.
- Every page has the installer. "Get it from the Genshin page" loses people. JASM, FlairX and Mod Manager Pro do the same.
- Never name another manager as worse, never write "best" or "safe". Not a word about bans.
- "Mods in the pictures" is `MODS`, written by `node docs/brand/credits.mjs` after the pictures were taken again. `SHOTS` is
  written by `build.mjs` from the folder. Neither by hand.
- To edit on the page, click any English text and type. "Every page" or "Only this page" says where it changes; Remove line,
  Put a line back and Undo do what they say. Under `npm run dev` it saves by itself; opened as a file, Save asks for
  `posts.html` once (Chrome and Edge) or downloads a copy. The other languages have to follow by hand in `lang/`.
- Each page lists the others in a fold. Once all are up, put their addresses in `LINKS`, build and paste every body again.
- GameBanana's rule R.11 bans submitting the same thing to several games. Managers do it anyway and their pages stay
  up. If a moderator objects, keep the Genshin page whole and cut the others down to the opening plus a link to it
  (what IMM does).

## What the editor keeps

Read on 2026-12-24 from the descriptions of 78 popular tools and mods (Silver Palace, NTE, ZZZ, Genshin; `_sText` in
apiv11's ProfilePage), and the look measured on the site itself. `build.mjs` lets through only what's in the first two rows.

| | |
| --- | --- |
| Tags | h1 h2 h3, b, u, i, ul ol li, code, hr, br, details and summary, a, span, img |
| Attributes | href; class on span; src, alt and width ("100%") on img |
| Colors, as a class on span | OrangeColor #ff7238, BlueColor #6cb1e1, GreenColor #6ee16c (the same as links and code), RedColor #ff4e4e |
| In the text but no color | YellowColor. PurpleColor comes out pink |
| Seen, not used | font color="#..." (6 pages, two of them from 2026), strong, em, del, mark, pre, iframe (YouTube, Streamable) |
| Gone | inline styles (none on 78 pages, though much is pasted from elsewhere with other attributes intact), tables (none seen) |
| Pictures load from | images.gamebanana.com, raw.githubusercontent.com, i.postimg.cc |

- Headings are small there: h1 18 px, h2 and h3 16 px bold. A color does more than a bigger heading.
- Nobody on those pages has a fold inside a fold. Ours do (the languages after Chinese, and each language's feature list).
  Look at the first page after pasting: if the folds came apart, set `NEST` in `posts.html` to false and build again.
- The longest description seen has 26 KB. Ours have 30 to 40 KB, and the limit isn't known. If GameBanana refuses one, take
  languages out of `ORDER` from the end.

## Languages

GameBanana has one description per page, so every page carries all of them. In the comments of 18 Silver Palace pages
(2026-12-24) 60 of 232 were Chinese and none in Japanese, Korean or Russian; on nine NTE pages 37 of 134 were Chinese. (Counted
by script and common words, so a short Spanish or Portuguese one can hide among the English.) Nine in ten of the Chinese ones
were Simplified. So 简体中文 has a row of its own on every page and the rest share the next one. Title and summary stay in
English.

## Filling in each page

- Title and summary: from `out/`. Body: `out/<game>.html` in the editor's source view.
- Homepage (a field of its own, shown as a button): https://imanimal.github.io/gachamod/
- File: the installer (`gachamod-setup.exe` from the GitHub release). GameBanana marks exes "contains exe", which is
  normal for tools. Alternate source: https://github.com/imanimal/gachamod/releases/latest.
- Requirements: Windows 10 or 11.
- Screenshots: the cards in number order. The first one is the thumbnail in the lists. At least one is required.
- Credits: in GameBanana's credits module, not the text (rule R.23). List below. The mods in the pictures are in the text.
- Tags: Windows, development state, Rust and TypeScript. Content rating: none, every mod in the cards is fully dressed.
- Releases: post a GameBanana Update on every page with the changelog. GameBanana only accepts one when the page's
  file is the new version. Ticking "significant" bumps the page in the game's lists.

## Pictures

Every picture is a card: the game's colors, one title, one line and a piece of the app big enough to read
(`docs/brand/brand.md`, "Cards"). They come out as `pictures/<game>-<number>-<card>.jpg`, 1600x900, in gallery order.

The ones in the text load from GitHub (`PICTURES` in `posts.html`), so nobody uploads them. For that `pictures/` has to be in
git, on `main`, and pushed before the pages are pasted. The text shows swap, install, move, toggles, profiles and fix where
the game has the card. One that isn't there is left out, on the page and in the copied text.

## Check before posting

- The website has to be up: its address is the first link on every page. On 2026-12-24 it still answered 404 (GitHub Pages
  off, `docs/release.md`).
- The command line (`crates/gachamod-cli`) has to be in the installer people get, with Claude Code, Codex and Gemini CLI tried.
- Genshin: the page promises that gachamod gets SilentNightSound's fixer and runs it after a yes. On 2026-12-24 the rule for
  it in `data/fixes/gi.json` had no `trigger_hash`, so `fixes.rs` skipped it and no mod was ever offered that fixer. Take the
  sentence out (`fixer` in `GAMES.gi`) if that isn't in the released app.
- Silver Palace: that mods show up in the game without a loader, and that F7 works through Silverium, has only been checked
  without the game (`claude-docs/silver-palace.md`). NTE: the same for gachamod's mod loader (`claude-docs/neverness.md`).
- Endfield: nobody has seen a fix from the data work in the game, and the page says so. Change `fixNew` once somebody has.
- After a game update: raise `fix` in `GAMES` when the data grew. `build.mjs` says when the two differ.
- F7 is on by default in every XXMI game (live.rs `on_start`). In Silver Palace gachamod asks the first time, and in Neverness a change shows at the next start.
- Toggles of a mod turned on mid-game come back at the next start, so never write "next time you turn it on".
- After the first release, ask GameBanana staff for 1-click install and Remote Install (their wiki page 1999). The app
  already handles both; `docs/research.md` section 2.6 has the formats. Tell them: scheme `gachamod`, link
  `gachamod:<archive URL>,Mod,<modId>` (or `gachamod://gb/Mod/<modId>/<archive URL>`), Remote Install alias
  `Gachamod`, every game in `games.rs` (their `gamebanana_id`s), any archive (zip, rar, 7z) with no required file. If they
  pick another alias, change `REMOTE_ALIAS` in gb_account.rs and the alias in `docs/spec.md`.

## Credits

For the credits module on every page. One group per heading, one entry per line as `name: role (link)`. Checked
against the code and data on 2026-12-05. three.js pulls in neither meshoptimizer nor genshin-db (meshoptimizer is
only in the dev-only three.js type package, genshin-db isn't used), so they're not credited.

### Mod loading

- SpectrumQT: XXMI Launcher, which gachamod installs and launches games through (github.com/SpectrumQT/XXMI-Launcher)
- SilentNightSound, leotorrez, Gustav0_ and contributors: the model importers XXMI loads (GIMI, SRMI, ZZMI, WWMI,
  HIMI, EFMI)
- bo3b, Chiri, DarkStarSword and contributors: 3DMigoto, the mod loader under every importer (github.com/bo3b/3Dmigoto)

### Fix data (hashes and rules gachamod's fixer uses)

- SilentNightSound, leotorrez and contributors: GI-Model-Importer-Assets hash history (Genshin)
- leotorrez, petrascyll, SilentNightSound and contributors: SR-Model-Importer-Assets hash history (Star Rail)
- leotorrez, Satan1c and contributors: ZZ-Model-Importer-Assets (Zenless cross-check)
- petrascyll: HSR fix scripts, hash facts and rule parameters (Star Rail), and the original ZZZ fix scripts
- zlevir and sora_: thanked in petrascyll's HSR fix
- Vonksdesu: ZZZ-Mod-Fixer community update, the main Zenless data (github.com/Vonksdesu/ZZZ-Mod-Fixer)
- HummyCatte, shaojiang, ConfoundedHermit and EnteleJiang: earlier ZZZ fixer work the Vonksdesu update continues
- hefengchang (GreenLzz): ZZZ-Model-Hash table and ZZZ-Model-Fix-Tool rules (Zenless)
- Satan1c: ZZMI_tools rules (Zenless)
- the-sea-man: ZZZ Mod Hub database (Zenless cross-check)
- Moonholder: Wuwa Mod Fixer, the Wuthering Waves data and character list (github.com/Moonholder/Wuwa_Mod_Fixer)
- ZaRe4p3r: Genshin 5.7 fix (rule description)
- golanah921 and LeoMods_: ORFix applier (Genshin rule description)
- Sanddino: Face Fix Updated (Genshin)
- solomoncyj: RabbitFX slot converter (Star Rail rule description)

- SilentNightSound and Gustav0_: Fix All Character Mods (Genshin), which gachamod downloads from GameBanana and runs after a
  yes (gamebanana.com/tools/16433)

### Fixers gachamod links to

- Gustav0_: Genshin and Endfield fixes, HSR pipeline convert fix
- Wo_ju: WuWa MOD WojuFixer
- Nooble_: WWMI mod updater
- wxt01: WWMI Mod Repair Assistant
- agungmubarak1453: Universal HSR Mod Fixer
- KatTheDev, Aksell94 and WuDunYaKuSya: Endfield fix tools
- CaveRabbit, ZumwaltDDG1000 and ZesilinaVT: kept from the first credits list (not traced to a file in the data)
- the AGMG community

### Programs gachamod sets up when the player asks (added 2026-12-24)

- Three2001: Silverium, switches Silver Palace skins while the game runs (github.com/Three2001/Silverium---open-source)
- ThirteenAG: Ultimate ASI Loader, starts Silverium and NTE's mod loader (github.com/ThirteenAG/Ultimate-ASI-Loader)
- rm-NoobInCoding: UniversalSigBypasser, NTE's mod loader (github.com/rm-NoobInCoding/UniversalSigBypasser)
- crosire: ReShade (reshade.me)
- The OptiScaler team: OptiScaler (github.com/optiscaler/OptiScaler)

### Libraries

- Mozilla: Bergamot, translates mod pages on the player's PC (MPL-2.0)
- Tauri contributors: the app framework (tauri.app, MIT / Apache-2.0)
- Meta and React contributors: React, the interface (MIT)
- three.js authors (mrdoob and contributors): the 3D view (MIT)
- Alexander Roshal: UnRAR source, used through the unrar crate to open .rar mods
- SQLite authors (public domain), bundled through rusqlite: the mod library database
- The zip, image, reqwest, tokio and serde crate authors, and every other crate in Cargo.lock

### Fonts and icons

- Phosphor Icons (Helena Zhang and Tobias Fried): every icon (MIT)
- Fonts, all SIL Open Font License 1.1: Rubik, Manrope, Geist (Vercel), JetBrains Mono (JetBrains), Space Grotesk
  (Florian Karsten), Space Mono, Anton, Doto (Oliver Lalan), Figtree (Erik Kennedy), Laila (Indian Type Foundry),
  Lato (Lukasz Dziedzic), Sofia Sans (Lettersoup), Source Serif 4 and Source Sans 3 (Adobe)

### Pictures and lists

- Community wikis for character portraits and outfit lists: genshin-impact, honkai-star-rail, zenless-zone-zero,
  wutheringwaves, honkaiimpact3, punishing-gray-raven, megamitensei and id5 on fandom.com, endfield.wiki.gg and
  iopwiki.com
- game8.co: Genshin outfit list cross-check
- GameBanana: mod listings, categories and character icons through its API
