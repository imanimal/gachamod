# The GameBanana pages in other languages

One file per language, all with the same keys. `../posts.html` builds the pages out of them: on every page each language is
one folded part under the name of the language, and has to work alone for somebody who reads nothing else there. Write it the
way a player of these games writes in that language. The English below says what has to be in a text, not how to put it.

- Short, blunt, casual, the way you'd tell a friend. No ads, no announcing, no three things in a row because it sounds nice.
  Leave out what isn't needed.
- The owner's lines (headline, moveTitle, lookTitle, helpTitle, helpText) keep their punch. A line that sounds stiff word
  for word gets said the way players there would say it.
- Say only what the English says: no more games, fixes or promises. Nothing is "safe".
- `{words}` in curly brackets are filled in for each game. Keep every one of them, spelled the same, wherever it fits.
- Plain text only: no HTML, no `&amp;`, no em dashes. Bold and colors come from the page.
- Buttons and pages of the app go by the app's own names (`src/lib/i18n/<code>.json`), the other words by
  `docs/i18n/glossary.md`, where the tone for each language is too (你 or 您, tú, вы).
- "At most" counts letters: the first number for Spanish, Portuguese and Russian, the second for Chinese, Japanese and
  Korean. A line on the page holds about 60 or 30 of them, so a short title beats an exact one.
- An empty text ("") isn't done yet. The page shows the English there until it is.

When you're done: `node docs/gamebanana/build.mjs` lists what's missing, too long, or lost one of the `{words}`. Then open
`posts.html` and read the part once from top to bottom for `sp`, `gi`, `nte` and `pgr`: together they use every text.

## The words that get filled in

| | |
| --- | --- |
| `{game}`, `{short}` | the game's full and short name, from `games` in the same file. Word the sentence so any of them fits |
| `{from}`, `{more}` | "JASM, XXMM, IMM" and how many managers more |
| `{moves}` | "IMM" or "IMM and No Reload Mod Manager" |
| `{all}` | how many managers it knows over all games |
| `{fix}`, `{fixSome}` | a game version, like 3.4 |
| `{fixer}`, `{fixerBy}` | "Fix All Character Mods" as a link, and "SilentNightSound" |
| `{loader}` | the name of a mod loader, as a link |
| `{site}` | the website's address, as a link |
| `{issues}` | the text `issues`, as a link |

## The texts

`␣` is a space at the start or end.

<!-- texts: written by build.mjs -->
| Key | English | At most | |
| --- | --- | --- | --- |
| comma | ,␣ | 3 / 2 | between names in a list |
| gap | ␣ | 1 / 1 | between two sentences: a space, or nothing in Chinese and Japanese |
| and | ␣and␣ | 6 / 4 | before the last name in a list, with the spaces it needs |
| headline | Name a feature, we have it | 40 / 24 | the owner's line |
| what | Everything for {game} mods in one app. Free. | 80 / 48 |  |
| site | Website, with clips: {site} | 70 / 42 |  |
| moveTitle | One click import. The last mod manager you'll ever need | 66 / 40 | the owner's lines, the biggest point of the page |
| moveMany | Your mods, presets and what you had on, from {from} and {more} more. | 118 / 71 | under a title: two lines at most |
| moveFew | Your mods and what you had on, from {from}. | 118 / 71 | under a title: two lines at most |
| movePak | Your mods and what you had on, from {from} or straight out of the game's folder. | 118 / 71 | under a title: two lines at most |
| lastTitle | The last mod manager you'll ever need | 56 / 34 | community games: nothing to import there, so only this line |
| lastText | Pick your Mods folder, and everything in there shows up. Same app for all your other gacha games. | 118 / 71 | under a title: two lines at most |
| f7Title | F7 menu in the game | 56 / 34 | a point's title: one line |
| f7Text | Install mods, change toggles, switch skins and profiles mid-game. Profiles get their own keys. | 118 / 71 | under a title: two lines at most |
| f7Silverium | Install mods, switch skins and profiles mid-game. gachamod will ask you the first time, since that puts {switcher} into the game. | 160 / 96 | Silver Palace and NTE. {switcher} (Silverium, Anomaly) is somebody else's program that switches skins while the game runs |
| keyTitle | Switch all your mods with one key | 56 / 34 | a point's title: one line |
| keyText | Save what you've got on as a profile, give it a key, and switch. | 118 / 71 | under a title: two lines at most |
| easyTitle | Pick your game, press Install, press Play | 56 / 34 | three things to press, by the app's own words |
| easyXxmi | gachamod will set up XXMI and the rest for you. | 118 / 71 | under a title: two lines at most |
| easyNte | gachamod sets up the mod loader too, once you say yes. | 118 / 71 | under a title: two lines at most |
| easySp | No mod loader, no folders to find. | 118 / 71 | under a title: two lines at most |
| easyLoader | You need {loader} first. The steps are below. | 118 / 71 | under a title: two lines at most |
| loaderAny | a 3DMigoto loader for {short} | 50 / 30 | stands where {loader} is, when I know of no loader page |
| lookTitle | Looks just like your game | 56 / 34 | the owner's line |
| lookText | The app looks like {short}'s own menus. | 118 / 71 | under a title: two lines at most |
| cliTitle | You don't even have to touch your mods | 56 / 34 | a point's title: one line |
| cliText | There's a command line, so Claude Code, Codex or Gemini CLI can do it all for you. | 130 / 78 | never say a chatbot on a website can do this: only one with a terminal |
| newTitle | Constant updates | 56 / 34 | a point's title: one line |
| newText | From what you write on GitHub and in the comments here. | 118 / 71 | under a title: two lines at most |
| listTitle | The whole feature list | 40 / 24 | opens the feature list |
| listMore | More to come soon. | 40 / 24 |  |
| inInstall | Installing | 32 / 20 | a group in the feature list |
| hasBrowse | GameBanana inside the app | 60 / 36 | feature list: a few words, no period |
| hasInstall | One press to install, update or remove | 60 / 36 | feature list: a few words, no period |
| hasDrop | Drag in folders, zip, rar, 7z, or paste a link | 60 / 36 | feature list: a few words, no period |
| hasUpdates | Tells you which mods have updates | 60 / 36 | feature list: a few words, no period |
| hasAccount | Like, follow and subscribe from the app | 60 / 36 | feature list: a few words, no period |
| hasTranslate | Translates mod pages for you | 60 / 36 | feature list: a few words, no period |
| hasAdult | Blurs or hides adult mods | 60 / 36 | feature list: a few words, no period |
| hasChars | New characters show up by themselves | 60 / 36 | feature list: a few words, no period |
| inGame | In the game | 32 / 20 | a group in the feature list |
| hasF7 | F7: skins, toggles, profiles, GameBanana, downloads | 60 / 36 | feature list: a few words, no period |
| hasF7Pak | F7: skins, profiles, GameBanana, downloads | 60 / 36 | feature list: a few words, no period |
| hasNoF10 | Skins change without F10 | 60 / 36 | feature list: a few words, no period |
| hasF8 | F8: every key of every mod, and you can change them | 60 / 36 | feature list: a few words, no period |
| hasPad | Works with a controller | 60 / 36 | feature list: a few words, no period |
| inMods | Your mods | 32 / 20 | a group in the feature list |
| hasSort | Sorted by character and outfit | 60 / 36 | feature list: a few words, no period |
| hasProfiles | Profiles, each with a key | 60 / 36 | feature list: a few words, no period |
| hasToggles | Toggles stay how you left them | 60 / 36 | feature list: a few words, no period |
| hasKeys | Shows a mod's keys, and you can change them | 60 / 36 | feature list: a few words, no period |
| hasMany | More than one mod on a character | 60 / 36 | feature list: a few words, no period |
| hasShuffle | Random skins each time you press Play | 60 / 36 | feature list: a few words, no period |
| has3d | 3D preview | 60 / 36 | feature list: a few words, no period |
| hasUndo | Ctrl+Z takes back almost anything | 60 / 36 | feature list: a few words, no period |
| hasSpace | Finds duplicates and mods you never use | 60 / 36 | feature list: a few words, no period |
| hasShare | Share your mods in one file, or as a ZIP for other managers | 60 / 36 | feature list: a few words, no period |
| inBroken | When a mod breaks | 32 / 20 | a group in the feature list |
| hasFind | Shows which mods a patch broke | 60 / 36 | feature list: a few words, no period |
| hasFix | Fixes what can be fixed, and keeps a backup | 60 / 36 | feature list: a few words, no period |
| hasFixers | Runs other people's fixers once you say yes | 60 / 36 | feature list: a few words, no period |
| hasClash | Finds mods that clash | 60 / 36 | feature list: a few words, no period |
| inOld | Coming from another manager | 32 / 20 | a group in the feature list |
| hasImport | Knows {all} managers, over all games | 60 / 36 | feature list: a few words, no period |
| hasKept | Keeps names, links, pictures and what was on | 60 / 36 | feature list: a few words, no period |
| inLook | Looks | 32 / 20 | a group in the feature list |
| hasTheme | Looks like {short}'s menus, dark or light | 60 / 36 | feature list: a few words, no period |
| hasDark | Dark or light, in the colors you pick | 60 / 36 | feature list: a few words, no period |
| hasOwn | Make your own theme | 60 / 36 | feature list: a few words, no period |
| hasSeason | Snow at Christmas, bats on Halloween | 60 / 36 | feature list: a few words, no period |
| hasLangs | 8 languages | 60 / 36 | feature list: a few words, no period |
| inMore | And | 32 / 20 | a group in the feature list |
| hasReshade | ReShade setup | 60 / 36 | feature list: a few words, no period |
| hasOpti | OptiScaler setup | 60 / 36 | feature list: a few words, no period |
| hasExt | Extensions, and a chatbot can write you one | 60 / 36 | feature list: a few words, no period |
| hasAi | AI helper that names, sorts and tags your mods | 60 / 36 | feature list: a few words, no period |
| hasCli | Command line, for you or your chatbot | 60 / 36 | feature list: a few words, no period |
| hasSelf | Updates itself | 60 / 36 | feature list: a few words, no period |
| fixTitle | After a patch | 40 / 24 |  |
| fixText | See which mods a patch broke, and fix what can be fixed. | 100 / 60 |  |
| fixAll | Covers {short} up to {fix}. | 60 / 36 |  |
| fixSome | Covers {short} up to {fix}, and some characters up to {fixSome}. | 90 / 54 |  |
| fixNew | Covers {short} up to {fix}. Your mileage may vary, so tell me how it goes. | 150 / 90 | honest: nobody has seen these fixes in the game |
| fixTool | Covers {short} up to {fix}, with the data from {fixer} by {fixerBy}. | 170 / 102 | Genshin. {fixer} is a link to SilentNightSound's page |
| fixNone | No fixes for {short} mods yet. When a patch breaks one, that's up to the author. | 130 / 78 |  |
| startTitle | How to start | 30 / 18 |  |
| start1 | Run the installer (Windows 10 or 11). | 90 / 54 |  |
| start2Xxmi | Pick {short}. No XXMI yet? gachamod will install it for you. | 80 / 48 |  |
| start2Sp | Pick {short}. | 40 / 24 |  |
| start2Nte | Pick {short}. Your first Play asks about the mod loader, then sets it up. | 110 / 66 |  |
| start2Loader | Get {loader}, then pick the folder with d3dx.ini in gachamod. | 110 / 66 |  |
| start3 | Press Install on a mod, then Play. | 60 / 36 | Install and Play by the app's own words |
| knowTitle | Before you download | 40 / 24 |  |
| unsigned | Windows might give you a warning, since the installer isn't signed. Click More info, then Run anyway. | 130 / 78 | More info and Run anyway: the words on Windows' own message in that language |
| antiXxmi | Antivirus may flag d3d11.dll, the file XXMI loads mods with. | 110 / 66 |  |
| antiLoader | Antivirus may flag d3d11.dll, the file the loader loads mods with. | 110 / 66 |  |
| antiSp | Antivirus may block the two files the F7 menu needs. | 90 / 54 |  |
| antiNte | Antivirus may flag version.dll, the file the mod loader starts from. | 110 / 66 |  |
| smallTitle | Small print | 30 / 18 |  |
| later | {short} reads mods when it starts, so a new skin shows the next time you play. | 120 / 72 |  |
| laterSp | With the F7 menu off, a new skin shows the next time you play. | 100 / 60 | Silver Palace |
| noUndo | You can undo an import, except from {moves}. Those mods move instead of being copied. | 130 / 78 |  |
| sends | Crash reports and which features you use get sent to me, never your mods. You can turn both off in Settings. | 150 / 90 | Settings by the app's own word |
| helpTitle | Something broken? | 40 / 24 | the owner's line |
| helpText | gachamod is huge, so I can't test all of it by myself. Comment here or {issues}, and I'll fix it as soon as I see it. Want to fix it yourself, or have your chatbot do it? Send a pull request. | 240 / 144 | the owner's line. Say they can write in their own language. {issues} is the link below |
| issues | open an issue on GitHub | 40 / 24 | the link's words, as they stand inside helpText |
<!-- /texts -->
