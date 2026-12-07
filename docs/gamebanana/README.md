# GameBanana pages

Drafts of gachamod's GameBanana pages. Open `posts.html` in a browser (or `npm run dev`, then
http://localhost:1420/docs/gamebanana/posts.html), pick a game, read it, and use the copy buttons.

## How the pages fit together

- A GameBanana tool belongs to one game, so each game gets its own page in its Tools section: Genshin, Star Rail,
  ZZZ, WuWa, Endfield and HI3. The community games (PGR, P5X, GF2, Identity V, Stella Sora, Action Taimanin) share
  one template; only post those once Play and the loader setup work there.
- Every page has the installer. People download from the game they play, and "get it from the Genshin page" loses
  them. JASM, FlairX and Mod Manager Pro do the same.
- Most of the text is shared. Each page changes the opening, the theme, the example names and the fixes part. Edit
  the text once in `posts.html` and every page follows.
- To edit on the page, click any text in the summary or body, type, and press Save or Ctrl+S. The change goes into
  the string it came from in `posts.html`, so shared text changes on every page. Under `npm run dev` Save writes the
  file through the dev server; opened as a file, it asks for `posts.html` once (Chrome and Edge) or downloads a copy.
- Each page ends with links to the others. Post all of them, put their addresses in `LINKS` at the top of
  `posts.html`, then paste every body again so each page links to the rest.
- GameBanana's rule R.11 bans submitting the same thing to several games. Managers do it anyway and their pages stay
  up. If a moderator objects, keep the Genshin page whole and cut the others down to the opening plus a link to it
  (what IMM does).

## Filling in each page

- Title: gachamod. Summary: the line `posts.html` shows (about 110 characters).
- File: the installer. GameBanana marks exes "contains exe", which is normal for tools. Add the GitHub releases page
  as an alternate source once it's public.
- Screenshots: the gallery below. At least one is required.
- Body pictures: host them (the editor's image upload, imgur or postimg), add each address to `IMAGES`, then copy.
  The copied body says `[picture: ...]` wherever an address is missing. The editor keeps headings, lists, links,
  `<details>` and `<kbd>`, but drops tables and inline styles.
- Other languages: GameBanana has one description per page, so each body opens with a line naming the other
  languages and ends with a collapsed block for each language the app ships in (zh-CN, es, pt-BR, ru). They're
  short versions, not full translations, and name buttons and pages by the app's own translated labels. Edit them
  in `LANGS` in `posts.html`. Title and summary stay in English.
- Credits: in GameBanana's credits module, not the text (rule R.23). List below.
- Embedded media: a YouTube video if you make one.
- Tags: Windows, development state, Rust and TypeScript.
- Content rating: none needed while every picture keeps adult mods blurred, which is the app's default.
- Releases: post a GameBanana Update on every page with the changelog. GameBanana only accepts one when the page's
  file is the new version. Ticking "significant" bumps the page in the game's lists.

## Pictures

Gallery for each game, in this order. The first one is the thumbnail in GameBanana's lists, so make it the best.

1. Home in the game's theme, with updates showing and a few mods on
2. Browse filtered to one character
3. A mod opened from Browse, showing its files and Install
4. Mods (the library)
5. A mod's page at Toggles, ideally mid-rebind
6. The 3D view of a mod with a few toggles
7. Profiles with hotkeys set
8. Characters
9. Fixes with a few mods broken by an update
10. The plain theme, for people who don't want the game look

The body uses `home`, `browse`, `profiles`, `mod-keys`, `mod-3d` and `tools`, named `<game>-<picture>` (`ww-browse`).

Moving pictures sell it better than another still. Worth making: a GIF from Install in Browse to the mod showing up in
Mods (under 10 seconds), a clip of a profile hotkey changing skins in the game, and a key being rebound.

`shots/` holds drafts from the browser demo: fake libraries, a stand-in 3D model, and empty libraries for Star Rail, HI3, Endfield and the community games. They're
ignored by git. Retake them from the finished app with a real library. For the demo,
`node docs/gamebanana/shoot.mjs docs/gamebanana/shots` takes them all at 1600×900 while `npm run dev` runs.

## Check before posting

- Fixes: the pages say most broken mods get fixed in one click. Try it after a real update in each game, and check
  what each game's data covers (`docs/fixers.md`). Endfield has no data and HI3 has no fixer, so their pages say so.
- Profile hotkeys switching and reloading mods in each game.
- The app's update check reads the GitHub releases of `imanimal/gachamod`, which is private. Make the releases public
  before launch or the check never finds anything.
- Switching skins without F10, GameBanana sign-in and extensions: check each one in the app, then add a line for it
  to the "Everything else" list.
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
