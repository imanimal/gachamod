# GameBanana pages

Drafts of gachamod's GameBanana pages. Open `posts.html` in a browser (or `npm run dev`, then
http://localhost:1420/docs/gamebanana/posts.html), pick a game, read it, and use the copy buttons.

The titles and lines come from `docs/brand/brand.md`, the same words the cards, the site and Caimogu use. Change a line
there first, then here.

## How the pages fit together

- A GameBanana tool belongs to one game, so each game gets its own page in its Tools section: Genshin, Star Rail,
  ZZZ, WuWa, Endfield and HI3. The community games (PGR, P5X, GF2, Identity V, Stella Sora, Action Taimanin) share
  one template; only post those once Play and the loader setup work there. The other pages list a community game once
  its address is in `LINKS`.
- Every page has the installer. People download from the game they play, and "get it from the Genshin page" loses
  them. JASM, FlairX and Mod Manager Pro do the same.
- Every page has the same shape: what it is, a line for people new to mods, a line for people with a manager, then a
  heading, a line or two and a card for each thing it does, one short list for the rest, three steps to start, what to
  know before downloading, links, whose mods are in the pictures, and the other languages. The English part stays under
  340 words, not counting that list. A new feature goes in
  the short list unless it gets a card, and something weaker comes out.
- `docs/brand/brand.md`, "Pitch", says who the pages speak to. Never name another manager as worse, never write "best".
- What's true for a game is in `GAMES` at the top of the text: whether swapping mid-game is on by default (`live`), the
  newest patch in its fix data (`fixTo`), and how many managers it brings mods over from (`from`, `more`, `moves`).
  A section without its fact isn't shown.
- To edit on the page, click any text in the summary or body, type, and press Save or Ctrl+S. The change goes into
  the string it came from in `posts.html`, so shared text changes on every page. Under `npm run dev` Save writes the
  file through the dev server; opened as a file, it asks for `posts.html` once (Chrome and Edge) or downloads a copy.
- "Mods in the pictures" is `MODS` at the top of `posts.html`: only the mods in that page's own pictures.
  `node docs/brand/credits.mjs` writes it after the pictures were taken again. Never by hand.
- Each page ends with links to the others. Post all of them, put their addresses in `LINKS` at the top of
  `posts.html`, then paste every body again so each page links to the rest.
- GameBanana's rule R.11 bans submitting the same thing to several games. Managers do it anyway and their pages stay
  up. If a moderator objects, keep the Genshin page whole and cut the others down to the opening plus a link to it
  (what IMM does).

## Filling in each page

- Title: gachamod. Summary: the line `posts.html` shows (under 110 characters).
- File: the installer (`gachamod-setup.exe` from the GitHub release). GameBanana marks exes "contains exe", which is
  normal for tools. Add https://github.com/imanimal/gachamod/releases/latest as an alternate source.
- Screenshots: the gallery below. At least one is required.
- Body pictures: host them (the editor's image upload, imgur or postimg), add each address to `IMAGES` by its file name,
  then copy. The copied body says `[picture: ...]` wherever an address is missing. The editor keeps headings, lists,
  links, `<details>` and `<kbd>`, but drops tables and inline styles.
- Other languages: GameBanana has one description per page, so each body names the other languages near the top and ends
  with a collapsed block for each one (zh-CN, zh-TW, ja, ko, es, pt-BR, ru): the same page, shorter. They name buttons
  and pages by the app's own translated labels (`src/lib/i18n/<lang>.json`). Edit them in `LANGS` in `posts.html`. Title
  and summary stay in English.
- Credits: in GameBanana's credits module, not the text (rule R.23). List below. The mods in the pictures are listed in
  the text, because the text is what shows them.
- Embedded media: a YouTube video if you make one.
- Tags: Windows, development state, Rust and TypeScript.
- Content rating: none needed. Every mod in the cards is fully dressed.
- Releases: post a GameBanana Update on every page with the changelog. GameBanana only accepts one when the page's
  file is the new version. Ticking "significant" bumps the page in the game's lists.

## Pictures

Every picture is a card: the game's colours, one title, one line and a piece of the app big enough to read
(`docs/brand/brand.md`, "Cards"). `node docs/brand/render.mjs` captures the app and makes them all; its top comment
says how to redo only some. They come out as `pictures/<game>-<number>-<card>.jpg`, 1600x900, numbered in gallery
order. Upload them in that order: the cover is the thumbnail in GameBanana's lists. `pictures/` is ignored by git.

- Genshin: cover, install, swap, toggles, move, profiles, keys
- ZZZ: cover, install, swap, toggles, fix, move, profiles, keys
- WuWa: cover, install, toggles, fix, move, profiles
- Star Rail, Endfield and HI3: cover, install, toggles, move, profiles
- PGR, P5X, GF2, Identity V, Stella Sora: cover, install, profiles
- Action Taimanin: none yet

The body shows install, swap, toggles, fix, move and profiles where the game has the card. A game without one has no picture
there, never another game's. The list is `KINDS` in `docs/brand/cards.mjs`; when it changes, change `SHOTS` at the top
of `posts.html` and `CARDS` in `docs/caimogu/posts.html` to match.

Moving pictures sell it better than another still. Worth making: a GIF from Install in Browse to the mod showing up in
Mods (under 10 seconds), a clip of a skin changing in the game from the F7 menu with no F10, and a mod dragged from
Browse onto a character.

## Check before posting

- `fixTo` in `GAMES` is the newest patch with hash pairs in `crates/gacha-core/data/fixes/<game>.json`. Genshin's data
  stops at 5.4 (the game is at 7.2) and Star Rail's at 3.4, and the pages say so. Raise it when the data grows. Try a
  fix after a real update in each game (`docs/fixers.md`). Endfield has no data and HI3 has no fixer, so neither page has a fix section.
- `more` is the managers in "Imported" of `docs/managers.md` whose Games column has the game, minus the ones in `from`.
  Recount when that table changes. IMM's and No Reload Mod Manager's mods move instead of being copied, so Undo can't
  bring those back (`src/lib/bringIn.ts`).
- Swapping mid-game is on by default in Genshin and ZZZ (`CHECKED` in `crates/gacha-core/src/live.rs`). Once another game
  checks out, set `live: true` for it in `GAMES`, here and in `docs/caimogu/posts.html`.
- Toggles: gachamod keeps a mod's saved toggle values when it's turned off and writes them back when it's turned on
  (`crates/gacha-core/src/library.rs`, "Saved options"). While the game runs they wait until it
  closes (`library::game_closed`), so a mod turned on mid-game and loaded with F10 shows its defaults until the next start.
  That's why the pages say "next time you play", not "next time you turn it on". Only values the mod's author made the game save (`persist`) can be kept.
- "Shuffle your skins" is a setting, off by default (Settings, Mods, Shuffle outfits).
- Setting up XXMI from the app has only run against the demo (`docs/testing.md`, "Still to check: installing XXMI from
  the app"), and every page says it does that. Try it on a PC without XXMI first.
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

### Fixers gachamod links to

- Gustav0_: Genshin and Endfield fixes, HSR pipeline convert fix
- Wo_ju: WuWa MOD WojuFixer
- Nooble_: WWMI mod updater
- wxt01: WWMI Mod Repair Assistant
- agungmubarak1453: Universal HSR Mod Fixer
- KatTheDev, Aksell94 and WuDunYaKuSya: Endfield fix tools
- CaveRabbit, ZumwaltDDG1000 and ZesilinaVT: kept from the first credits list (not traced to a file in the data)
- the AGMG community

### Libraries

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
  Lato (Lukasz Dziedzic) and Sofia Sans (Lettersoup)

### Pictures and lists

- Community wikis for character portraits and outfit lists: genshin-impact, honkai-star-rail, zenless-zone-zero,
  wutheringwaves, honkaiimpact3, punishing-gray-raven, megamitensei and id5 on fandom.com, endfield.wiki.gg and
  iopwiki.com
- game8.co: Genshin outfit list cross-check
- GameBanana: mod listings, categories and character icons through its API
