# gachamod spec

gachamod is a Windows mod manager for gacha games that load mods through a 3DMigoto model importer (GIMI, SRMI,
ZZMI, WWMI, HIMI, EFMI and community 3DMigoto loaders). Mods come from GameBanana. It works with XXMI Launcher instead
of replacing it. Facts about the games, GameBanana's API, XXMI and IMM are in `docs/research.md`; read the parts your
area needs before writing code.

Stack: Tauri 2 (Rust) + React 19 + TypeScript + Vite. `crates/gacha-core` holds all logic (no UI). `src-tauri` is a
thin command layer. `src` is the UI. The UI runs in a plain browser with a demo backend (`npm run dev`, then open
http://localhost:1420) so screens can be built without Tauri.

## Product rules (every area)

- The common case is one click. Nothing asks a question it can answer itself. No modal where a toast will do.
  Changes that can be undone just happen and offer Undo (`lib/history.ts` `record()`); only things that can't be
  undone ask (`Confirm` in the kit).
- A toast's time only runs while gachamod is in front. One from while it was behind the game, minimized or in the tray waits, and none
  of those is pushed out by newer ones (`ui/toast.tsx`; without a window the backend keeps them, `background::say`).
- No toast confirms a control that shows its own new state: a switch, checkbox, segmented choice, menu check or
  follow button is its own undo. Those record quietly (`record(op, true)`, a pref `.set(v, label)` without `say`), so
  Ctrl+Z and the title bar's undo list still have them. An Undo toast is for changes that reach past the screen: an
  item vanishes, other mods turn off, files move, something changes on GameBanana. Toast text never lists names
  ("Hid the mod, and For you shows fewer like it"); a record's `brief` holds those words and its `label` keeps the names for the undo list.
  Named are the mods where the message asks for something or says what went wrong: a download that waits for a choice, a game's first mod, a failure.
- Every click, key and drop answers ("I clicked and nothing happened" is the one thing gachamod never does): pressed in
  the frame it's held down, greyed with the loading ring on it from 0.1 s, words from 1 s, then a tick or what went
  wrong. The tick only comes where the control looks as it did before (Rescan). Where the control shows the result itself, or
  something was turned off or taken away, the ring just goes: after Unfollow a tick reads as the opposite. It comes by itself with any backend call or web request ("What a press shows", under The window). A press that
  can't do anything says why: a control that is off shakes and shows its `title`, a key says it ("Nothing to undo"), a
  link to the page that's open says that (`follow` in `ui/Links.tsx`; `refuse(el, why)` for anything else). Back always
  leads to another page: a page that fills in its own route uses `fillRoute`, so opening it twice makes no second step.
- A word with a hint is a kit `Hint`: underlined, with the question mark cursor. Pointing shows it; a click, a tap, Enter,
  Space or A opens it until a second press, a press elsewhere, Escape, or the word scrolling out of sight.
- Scrollbars are the app's own everywhere (`styles/base.css`): slim, no arrows, no track, colours from `--scroll`, `--scroll-on`
  and `--scroll-press`. A list beside its page (`.bar-quiet`, `ui/quietBars.ts`) shows one at its end only while it
  scrolls or the pointer is at that edge, beside the rows where there is room (`--bar-out`), never for the pointer on a row. Never `scrollbar-width: thin` or `scrollbar-color` (they bring Windows' bar back; `bars.test.ts`).
- Anything unclear gets a hover tip (`title`). Icon-only buttons always have one (`IconButton` takes `label`). A tip that
  only repeats a name that can be read in full there doesn't show (`repeats` in `lib/keys.ts`); one that's cut off does.
- A right-click menu never offers the page that's already showing. That entry becomes its counterpart: Settings and
  its search, Settings' Games and Launch pages, Mods and Browse, a character's Online tab and their mods in Browse, a profile's page and All profiles,
  Downloads and Browse, open details and the mod's page in Browse. Characters live in Mods, so on a character's page
  their menu has no "Open page". `lib/here.ts` says what's showing.
- Every action works with mouse and keyboard. Lists and grids are reachable with Tab and arrow keys; the gamepad
  helper moves focus between focusable elements, so use real `<button>`s.
- Consistency: every screen starts with `PageHeader`, uses kit components and kit classes, and only theme tokens for
  colour (never a hex value in a screen's CSS). Screen CSS lives next to the screen (`screens/<area>/<name>.css`,
  imported by the screen) and only does layout.
- Advanced options exist for tinkerers but sit out of the way (a page's Advanced settings, Settings' Advanced group).
- Nothing destructive happens to user files without a way back: removed mods keep a record (name, settings,
  GameBanana link) so they can be downloaded again. Their files are deleted at once unless "Keep removed mods' files"
  is on ("trash.days", default 0);
  config files get a backup before gachamod's first write to them, kept from then on.
- Anything automatic that might not work for every mod (like "toggles only while on screen") keeps the author's
  files and can be undone for one mod at a time, not only for all of them at once.

## Writing rules (all UI text, docs, comments, commit text)

Plain, short, specific. Sentence case. No em dashes (use a period, comma, colon or parentheses). No stock words
(seamless, effortless, robust, leverage, unlock, empower, elevate, streamline, supercharge, delve, journey, navigate,
embrace, crucial, cutting-edge, game-changer, revolutionize, pivotal, tapestry, landscape). No "Whether you're",
"Say goodbye to", "It's not just X", "Imagine", "Designed to", "Built for". No tagline fragments ("Fast. Simple.").
Say what a thing does with a concrete example. Never put personal
names, email addresses or `C:\Users\<name>` paths in code, docs or test data (use `%APPDATA%`, `Player`).

## Areas and file ownership

The code is split into six areas. Each owns the files below.

| Area | Rust (crates/gacha-core/src) | Tauri (src-tauri/src) | UI (src) |
|---|---|---|---|
| LIBRARY | library.rs, profiles.rs, watch.rs | commands/library.rs, commands/profiles.rs | lib/api/library.ts, lib/demo/library.ts, screens/library/*, screens/characters/*, screens/profiles/* |
| MODTOOLS | ini.rs, pack.rs, imm.rs, nrmm.rs, merged.rs, migrate.rs | commands/modtools.rs, commands/migrate.rs | lib/api/modtools.ts, lib/demo/modtools.ts, lib/api/migrate.ts, lib/demo/migrate.ts, screens/modtools/* |
| ONLINE | install.rs, queue.rs | commands/online.rs, runner.rs | lib/api/online.ts, lib/demo/online.ts, lib/gamebanana.ts, screens/browse/*, screens/downloads/* |
| SYSTEM | games.rs, xxmi.rs, launch.rs, devtools.rs, platform.rs | commands/system.rs | lib/api/system.ts, lib/demo/system.ts, screens/home/*, screens/tools/*, screens/settings/* |
| THEME | none | none | styles/** (fonts, base, kit, shell, themes), lib/theme.ts, ui/GameBadge.tsx markup, public/ assets for themes |
| EXTENSIONS | extensions.rs | commands/extensions.rs (and the `gmext` protocol) | lib/api/extensions.ts, lib/demo/extensions.ts, lib/extensions.ts, lib/extension-bridge.js, screens/extensions/* |

Shared files (the skeleton's; change only by appending, and only when you must): `crates/gacha-core/src/model.rs`
(shared types), `src/lib/api/types.ts` (their TS twins), `src-tauri/src/lib.rs` (add a new command only inside your
area's block of `generate_handler!`, using Edit, never rewriting the file), `src/lib/demo/db.ts` (demo data),
`src/ui/kit.tsx` (THEME may change markup and add decoration; props stay), `src/App.tsx`, `src/lib/store.ts`.
Cargo.toml dependencies: add a crate to `crates/gacha-core/Cargo.toml` with Edit, one line, only if needed.


## Shared contract

- Types crossing to the UI are camelCase JSON (`#[serde(rename_all = "camelCase")]`). Each Rust type has a TS twin
  with the same field names in `src/lib/api/*.ts`. Change both together.
- Errors: `gacha_core::Error` serialises as `{ kind, message }`. The UI shows `errorText(e)` in a toast. Messages are
  written for players ("Close the game first, then try again"), never raw debug text.
  A raw part (an OS error, a path, an exit code) goes apart from the sentence: `Error::detailed(base, raw)`, and file
  errors on their own (`Error::parts`). Those errors also send `brief` (the sentence) and `detail` (the raw part); a
  toast of a failure shows both, news keeps `detail` behind its expand, and `message` stays whole for the log.
- Toasts are at most three lines of text. A longer one, or one with a detail, gets a chevron beside Dismiss that
  opens the rest in place (a box that scrolls past about ten lines, with Copy). Buttons that would squeeze the text
  go on a row of their own under it.
- Commands run blocking work through `state::blocking`. Long file work (scan, install, pack import/export, IMM move)
  takes `&db::Shared` and locks only around row reads and writes, never during big copies.
- Events (model.rs `events`): `library-changed {game}`, `queue` (QueueSnapshot, on state changes only),
  `queue-progress` (runner.rs, see Downloads), `variants-needed`, `game-state
  {game, running}`, `deep-link {url}`, `open-file {path}`, `toast {text, bad}`, `pack-progress {done, total}`.
- UI cross-area events (lib/store.ts `emitApp` / `onApp`): `open-pack {path}` (MODTOOLS opens its import window),
  `install-paths {paths}` (ONLINE installs dropped archives/folders into the current game), `export-mods {game,
  modIds}`, `export-profile {game, profileId}` and `export-pack {game, scope: "game" | "all"}` (MODTOOLS opens its
  share window), `open-gb-link {url}` (ONLINE
  opens that GameBanana mod in Browse, or queues the file for gachamod:// links), `library-refresh {game}` (LIBRARY
  reloads its list; ONLINE and MODTOOLS emit it after they add mods).
- Navigation: `go({ view, modId?, character?, search?, section?, tab? })` from lib/store.ts. Library opens the drawer
  of `modId` (a library id); Browse opens GameBanana mod `modId` (a number). Characters live in Mods: `character` on
  "library" opens that character's page (`tab: "online"` its Online tab), and on "browse" it filters. Mods' `tab` is
  "roster", "all", "updates", "problems" or "archive"; without one Mods opens on the roster or All mods, whichever was
  used last. Settings scrolls to the element with id `section`, and so does Mods' Problems tab
  (`{ view: "library", tab: "problems", section }`, see Library).
- Nav badges: `setBadge(view, { count, tone })`. LIBRARY sets "library" to the number of mods with updates. ONLINE
  sets "downloads" (running: tone "run"; finished with failures: tone "bad"). The number on Mods is always how many cards
  stand under To fix (`useToFix` in fixes/found.ts), in the sidebar, on the Problems tab and on a character's page, so it
  never changes when pressed; the tip says "9 to fix, 3 new". It is red while one of those cards is new, else in the
  row's own ink. New (`useNewProblems` in modtools/toolsBadge.ts): enabled-mod conflicts, broken problems in mods that are
  on and mods a game update broke that need a fixer or their author, until they were looked at. Warnings, notes and mods
  that are off are never new, and what the user ignored isn't counted at all. The number opens the Problems tab.
  Mods with updates have their number on the Updates tab only; the tip of Mods and its menu name them.
- Current game: `useGame()`; switching games re-mounts the view (App keys `main.view` by game and view).
- Renaming in place (`ui/Rename.tsx`) works like Windows Explorer in every list: a double-click on a name, or a
  click on the name of the item that is already selected (or open) followed by a pause, turns it into a field
  (`useRenameClick`, `NameField`). F2 and a menu's Rename open the same field. Enter or clicking away saves, Esc puts
  the old name back. A heading that is only ever one thing, like a profile's page title, renames on one click
  (`RenameTitle`).
- Selecting: a list with a selection registers with `useSelectAllKey` (`ui/selectAll.ts`), so Ctrl+A selects its
  items wherever focus is, unless a text field has it or a menu is open. With several lists on screen the one holding
  focus answers, and a list behind a window waits. `ThumbList` selects with `selected` and `onSelect` (Ctrl+click,
  Shift+click, Ctrl+Space, Shift+arrows, Esc, and menu entries for a controller); `SelectionBar` is the bar a
  selection shows.
- A picture that changes says so: `LazyImg`'s `wait` names what is loading ("Loading picture 3 of 6") in a pill
  over the old picture, which dims until the new one arrives; past ten seconds the pill says what could be slow.
  `Preview` and `Portrait` pass `wait` on. Every LazyImg marks itself `img[data-loading]` meanwhile.
- No pointless prompts: a toast button that goes somewhere (`lib/toastGo.ts`: Show downloads, View mod) is left off
  when that place is on screen already, and nothing offers what the current state can't do. Game actions wait for the
  game (or for it to close, like clearing the shader cache), Undo and Redo with nothing to do stay quiet, and a choice
  the player already made (switching in game off) isn't asked about again.
- Settings: small strings via `settings.get/set` (UI) or `Db::setting` (Rust). Key names are dotted and per game when
  per game: `"<game>.oneSkin"`, `"ui.nsfw"`, `"player"` (JSON, from older versions; only extensions read it now), `"xxmi.root"`, `"<game>.launch"` (JSON).

## Mods on disk

- A game's Mods folder comes only from `games::mods_dir(db, game)` (importer folder: `games::importer_dir`).
  A missing Mods folder is made again only when its parent still has d3dx.ini (a fresh loader install). One picked
  somewhere else (D:\ZZZ Mods) is never remade, since an empty folder would wipe the library on the next scan.
  Otherwise `mods_dir` returns NotSetUp ("has no Mods folder at ... right now"), the games list sets `modsMissing`
  (`games::mods_missing`), a scan fails before touching the rows so the library stays, and the Mods page shows
  "Mods folder not found" with a way to pick it again or install the loader.
- A mod is a folder under Mods. It is off when its name starts with `DISABLED` (3DMigoto's d3dx.ini has
  `exclude_recursive = DISABLED*`, case-insensitive, at every level). gachamod writes the prefix `DISABLED ` (with a
  space) and reads any case and separator (`library::display_folder`, `library::is_disabled_name`).
- Each mod folder holds `.gachamod.json` (model::Sidecar): a stable 32-hex id, display name, character, GameBanana
  source, version, install time, tags, notes, favourite, nsfw, preview file. Folders without one are adopted on scan
  (sidecar written, name from the folder, character guessed). Moving or renaming a folder never loses the id.
  A sidecar that is there but can't be read (another program holds it, or it is online only and OneDrive isn't running)
  is never written over: the library's row stands until a scan can read it. One with damaged text is written again from
  the row and kept as `.gachamod.json.bad`. A scan doesn't download the online-only sidecar of a mod it knows, nor its
  inis while the mod is off.
- New installs go to `Mods/<Character>/<Mod name>` when the character is known, else `Mods/<GameBanana category or
  "Other">/<Mod name>`. Existing mods stay where they are.
- Saved mod variables live in `<importer>/d3dx_user.ini` as `$\mods\<path of the .ini relative to Mods, lowercased,
  backslashes>\<var> = <value>` (exact format: docs/research.md section 3). Renaming a mod folder orphans them, so
  every rename or move calls `ini::move_user_vars(importer_dir, from_rel, to_rel)` (MODTOOLS implements; LIBRARY,
  ONLINE and MODTOOLS call it).
- Writing d3dx_user.ini while the game runs is pointless (3DMigoto rewrites it). Check `launch::running(game)`
  and return `Error::GameRunning`, or hold the write and say so.
- Preview images: `preview.(png|jpg|jpeg|webp|gif)` in the mod root wins; else the sidecar's `preview` (a file name
  in the folder or a URL); else the first image file in the mod root. `ModEntry.preview` is an absolute path or URL;
  the UI shows paths through `fileUrl()` (lib/api/common.ts, Tauri asset protocol). `ModEntry.thumb` is a copy
  about 400 px on its shorter side (see Previews); cards and lists use it, the drawer and lightbox use `preview`.

### Finding mods (library::scan, install::find_roots)

Walk the tree from the root (Mods, or a staging folder). Skip `desktop.ini`, `.git`, `ShaderFixes`, `ShaderCache`,
other tools' own folders at any depth (SkinSelectImpact's `AdditionalFiles_SSI`, Fairy's Secret Folder's
`zzzzzz_ZZZModManagerUI` and `000_ZzzManager_UI`, Hestia's `⬢HESTIA` details folder), and folders gachamod or IMM
manage for themselves only as noted below.
1. A folder with `.gachamod.json` is a mod. Stop there.
2. A folder that directly holds at least one `*.ini` file (not `desktop.ini`) is a mod. Stop there. (A mod may hold
   sub-mods; they belong to it.)
3. Otherwise, if exactly one child folder (and only junk files like readme.txt, images, .url) leads to inis, the
   folder is a wrapper: the mod is that folder (keep the outer name when the inner name is generic like "mod",
   "Mods", "files" or equal to the outer one).
4. If exactly one child folder holds an ini and that ini loads files from the folders beside it
   (`resources/Roxy.ini` loading `../toggles/Menu.dds`), this folder is the mod, unless that child has a
   `.gachamod.json`: it was a mod beside others that shared a folder, and stays one when they go.
5. If another manager keeps the folder as one mod (`managers::own`: its file for a mod is in there, like
   `.JASM_ModConfig.json` or `mod.json`, or it is where SkinSelectImpact keeps a mod), the folder is the mod and the
   folders with inis in it are its parts, as when gachamod installs such an archive. Not when it is several mods
   (`are_parts`): it is at the top of Mods and named like a character, one of several mods in it has a file of its own
   about another page, they are for different characters, or gachamod has them as mods already. Those stay the mods they
   are.
6. Otherwise the folder is a group (a character folder like "Ellen Joe", or GIMI's "character", "npc", "weapon"
   categories); recurse into each child.
Mods that gachamod split before rule 5 ("body" and "face" as two) can go back together (library/splits.rs). `splits` finds
the folders in the library's rows by the same rule 5, and the Mods page offers it once, with the list to look at first and
one Undo. Two looks of one thing (`same_look`) stay two mods, and an icon pack beside an outfit stays a mod of its own
(its folder moves out, next to the whole's); icons in a folder of their own are one mod. The folder becomes the mod where
it is, so nothing in it moves. It has the id and details of the part that was on (else of the one that draws most), the
other manager's name, picture and page, a place in every profile that had a part of it on, and all saved options. With a
part on, the ones the player had off stay off; with none on, all parts are on and the mod is off or waits in game.
`<game>.splitsLeft` holds the folders already answered.

At the Mods root, IMM's own folders "DISABLED - ALL MODS ARE STORED HERE (Managed by IMM)" and "DO NOT MODIFY
(Managed by IMM)" are groups (their mods count; MODTOOLS offers to move them out). A mod's `group` is its parent
folder relative to Mods (None at the top level). A group's name that matches a character makes that the mod's
character when the sidecar has none.

No Reload Mod Manager's `_MANAGED_` folder and its `group_<N>` folders hold its own inis beside the mods, so they
are groups, never mods (nrmm.rs). A mod in a group that NRMM gated (`global $managed_slot_id = k`) is on only when
`$\modmanageragl\group_<N>\active_slot` in d3dx_user.ini is k (in a group the game has saved nothing for: when it's the one
NRMM shows as picked, `selectedindex`, the place in NRMM's list); gachamod won't turn those on or off ("No Reload Mod
Manager picks which mod of this group shows ...", with the move offered). Hestia turns a mod off by moving its files
into `DISABLED_BY_HESTIA` inside the mod's folder: that folder is the mod, off, and turning it on moves them back up.

Installs (install::place) first move files that have a fixed place: anything in a `ShaderFixes` folder goes to the
importer's ShaderFixes, anything in a `BufferValues` folder to `Mods/BufferValues` (LeoTools' FixDash.ini), and with
no mod in the archive, loose shader files (`<16 hex>-ps_replace.txt`) go to ShaderFixes too. Files there that would
change get a backup whose restore takes the install back out. `d3dx.ini` and `d3dx_user.ini` don't make a folder a
mod; packed with one, they start off (`DISABLED_`), since the loader would read them like any ini in Mods. An author's own
copy of the loader (a folder with d3dx.ini and d3d11.dll) is left out, but for its Mods folder; shaders the author put in it are
named in the message, since they fit that loader's version and settings (2 pages of 27,000).

An archive with no ini the loader reads can still be a mod (install/outside.rs, `Goes`): sounds and other files of the game, lines for
its settings files, mods for Endfield Framework (EFF), ReShade presets with their effects. Those go into Mods like any mod, so on and off,
profiles, updates, the trash, sharing and the search work the same, with `goes` in the sidecar and every ini under a name the loader
doesn't read (`mod.ini.gachamod`). placed.rs keeps the place they are for in step with the ones that are on: after a change, when the game
closes and right before it starts, never while it runs (EFF's folder and the presets excepted).
- Sounds (zzz, hsr): only the sounds that differ from the game's own are kept (a whole package of an older version would mute every sound
  that came since). The package in `<Game>_Data/Persistent` is made from the one in `StreamingAssets` with the sounds of every mod that is
  on. From a `.pck`, a `.zzar` file, or loose `.wem` files in folders named after their place.
- Files: where the archive is laid out like the game's folder, else the one folder where the game has files of all those names. The game's
  own lies beside as `<name>.gachamod-original` and comes back.
- Settings (ww, sp): the mod's lines go into the player's `Engine.ini` and the like and come out one by one. `[Core.System]` never. Silver
  Palace drops lines it doesn't know when it closes, and they go back in then. The Icons-Only edition of 756981 is a script that writes
  one line: gachamod knows the line and never runs the script.
- EFF (ef): `plugin/mods/<folder>`, only with `plugin/eff.dll` there. What EFF writes (`state.ini`) comes back into the library's copy.
- ReShade: `graphics/<game>/presets` and `graphics/effects/mod-<id>`; the newest one is the one that shows.
What lies in those places is on a list (`<data>/placed/<game>.json`, placed/out.rs, which the uninstaller compiles too), each file known by
its size and time. A file somebody else put there stays, the mod's stays out, and the Mods page offers to bring it into the library
(`placed::by_hand`, `take_in`). Several versions of the same files are the player's to pick (`looks`). No program ever goes along, by its
name or its first bytes.

An archive that is none of that puts nothing in Mods (install/kind.rs): the outcome's `elsewhere` says in one line what it is (a program, a
Blender file, Special K textures, pictures, a text with a link), the Downloads row shows that line and keeps the file, and `next` is a
button: get the mod the files are for, open the page of what it needs, pick the game's folder, Mods > Problems for a fixer, or install it in its own game (a dropped mod whose hashes, three or more, are another
game's characters' and none of this one's, `live::who::other_game`). Textures,
meshes and shaders without an ini go over the files of
the mod they are for (install/mod_files.rs): one from the same page, one the page lists as needed or links to
(`InstallMeta::needs`), else the only mod with files of all those names. Several looks of the same files are the player's to
pick, whatever `downloads.allParts` says (`looks`). When the player picked such a file on a page whose mod isn't here, the page's main file
goes in first (`QueueRequest::main`), and one that waits for a mod of another page goes in by itself once that is there
(`QueueItem::waited_for`).

Silver Palace and Neverness to Everness load `.pak` sets (paks.rs) and programs and scripts, `.asi`, `.dll`, `.lua` (paks/code.rs;
program-mods.md in the private notes has which mods there are and what each needs). An archive with one of those comes into shape at the install:
what belongs beside the game's exe goes into a folder `Win64` of the mod, and a loader that came along is left out. The same program in
several folders are versions: parts of one mod, one of them on. Such a mod shows "Program" in Mods. The first one that is on brings one
question per game (`library/CodeAsk.tsx`): gachamod sets up the loader they need, Ultimate ASI Loader and for scripts UE4SS, by hash. After that
they go in and out of `Binaries\Win64` with their switch, like any mod. "Not now" keeps them out and doesn't ask again by itself; Problems says so
at each, and Settings, Games has the button. What the player or the script changed in the game comes back into the mod and survives off, updates
and the trash. A running game keeps the files it has until it is closed. Of two mods with the same file one is in the game, by the player's pick
in Problems. After a start gachamod reads UE4SS's log and says when it doesn't know this version of the game. Programs a player starts
(`.exe`, `.bat`) stay in the mod's folder and are only named; an archive with nothing else isn't installed. One line about bans, in the
details and on the mod's page, only for mods in `lib/banReports.ts`.

An archive whose inis draw meshes that mostly (6 in 10) didn't come with it, or that has none of the index buffers they draw
with, is an update, a fix or an add-on (install/addon.rs, one in 75, mostly a page's newest file). Meshes count by name, as a
merged mod may ship few of the variants its ini names; with no meshes the textures count, by path. One without any line to
draw hides something on purpose and is a mod. It goes over the mod that has those files, the mod's own ini that uses the same
files goes off, and all of it can be undone (the outcome's `undo`, a button on the message and in the mod's details).
Which mod: the one it updates, one from the same page, else the only one that the page links to or names (its text, the
download's comments and readme: `InstallMeta::says`), when that one has every file the inis look for, whatever else has
them; one that no mod of the character has doesn't count. Two such mods, most of the files, the same author or the files alone
are a question (`home`, "Which mod is this for?", the likeliest first, "As a separate
mod" last), as the tools that make mods call files the same in every mod of a character; nothing goes into Mods before the
answer, which is kept for the page (`<game>.fixHome`). An ini alone beside a bigger file of its page waits for that one, unless
its file is called like the mod the page names. A mod that says it
removes something isn't asked about. New textures that draw by themselves get the same question when the page says to put them
into another mod's folder (`into_other`) and names one that is here. When no mod has the files it goes in as it is, because a
whole mod turned away is worse, unless it surely does nothing alone: 8 in 10 are missing and the page names a mod that isn't
here (or is here with other files), or all are missing and the page has a bigger file. Then it waits (`elsewhere`), and the
line says for what. An update of a mod takes out the fixes that went into it, and says which (`Backup::from`). Fixes installed
as mods before this are offered their place once, on the Mods page and in Problems (`loose_fixes`: every file they lack is in
exactly one other mod of the character).

Several mod folders in one archive are the parts of one mod (install/parts.rs). Side by side they stay in the author's
folder; nested ones become parts side by side. A part is off at first only when it is another look of one before it
(`library::parts::same_look`: both draw most of the same meshes, or with no meshes swap most of the same textures) or the
author shipped it off. A page is one mod; only skins of different characters split it, each its own mod: not on a page filed
under a character, and only when at least half of the folders are a character's. A file from this PC also splits by the
archives inside it.

Characters are matched through the game's alias table (see Characters below), so "raiden ei", "Shougun",
"雷电将军" and JASM's lowercase "raiden shogun" folder all land on Raiden Shogun. The group folders are tried first,
then the mod's own folder name.

A mod is off when any folder on its path has a DISABLED prefix (any case, with a space, `_` or `-`). Other managers
also turn mods off by renaming the inis (ModDeck's `DISABLED_mod.ini`, `mod.ini.disabled`): a folder whose inis are
all renamed like that is a mod that is off, and turning it on renames them back, in its parts too. Turning on a mod inside a DISABLED
folder (`DISABLED_old.zip/Jane Gym`) names that folder back (`old.zip`); the other mods in it get DISABLED on their own
folders first, so only the one picked comes on.

Folders another manager set up come in with what it knew (managers.rs). A new folder is adopted with that manager's
name, character, GameBanana link, author, version, tags, notes, picture, favourite and NSFW flags; a known mod only
gets the gaps filled (the roster in Mods: "Bring them in", with Undo). Files read, never changed:
- JASM and JASM+: `.JASM_ModConfig.json` and `.JASM_Cover.<ext>` (`Mods/<category>/<character>/<mod>`), including
  the date added and the skin it replaces. JASM+ variants and add-ons are folders in the mod, so they are its parts.
- SkinSelectImpact: `SSI.txt` (link and notes), older `SkinSelectImpact.txt` and `Url.txt`, `preview.png`; the
  character is the folder in `Mods/SkinSelectImpact/<Character>/<mod>`.
- `mod.json`, told apart by its keys: XX Mod Manager, FlairX (previews as `preview001.jpg`), ZZZ Mod Manager
  (`imagePath`, `keyswap`) and WuWa Mod Manager (`category` is the character, picture `thumbnail.png`). Placeholders
  like "Unknown" and "no description" are skipped.
- Peaky Mod Manager: `modinfo.json` (title, source, coverImage, character; other mod types become a tag).
- Hestia: `⬢HESTIA/metadata.json` and `⬢HESTIA/Personal Note.txt`; a mod it turned off has its files in
  `<mod>/DISABLED_BY_HESTIA`.
- EMMM: `info.json` and `preview_custom.<ext>` (pinned counts as favourite, `is_safe: false` as NSFW).
- d3dxSkinManage-Plus: `.d3dxmod` says that a folder is one mod of its; a mod it exported has `.d3dxmeta/info.json` and
  pictures (age rating R or X is NSFW).
- Fairy's Secret Folder: `.zmm-meta.json`, and `category.json` in the `<Character> - <Skin>` folder above.
- No Reload Mod Manager: `modname`, `modlink`, `icon.png`, `fav` and the group folder's `groupname`
  (`Mods/_MANAGED_/group_3/<mod>`).
- WZMM `modmeta.json` (character "Other" is nobody), GIMM `GIMM.json(c)`, EFMI Mod Manager `.efmi_mod_manager/source.json`.
A name that is a link becomes the mod's page. uyujkk's Integrated Mod Manager and HoyoModManagerGo keep nothing per
mod (their details are in files of their own).

## Library (LIBRARY)

Mods layouts (layout pref "format" in `gm.layout`, `lib/theme.ts` `ModsFormat`; picked in Settings, Appearance,
Mods layout, and at the end of the first start for people with another manager, `screens/settings/FormatPicker.tsx`). Custom themes can't
set it. Every layout has the same features, keys and controller moves:
- Cards ("cards", default): a character's screen lists the types and characters as a row of round chips under the
  top bar, details in a drawer. Closest to SkinSelectImpact.
- Character list ("chars"): the same list down the left, the mods beside it. A field over the list narrows it as you
  type (`library/SideSearch.tsx`; a plain text field, so "/" and Ctrl+F stay with the mods search). Like JASM and ARG
  Mod Manager.
- Three panes ("panes"): the list, the mods, and the details docked on the right (kit `Drawer docked`), with a hint
  while no mod is picked. All mods has no list, so it is the mods and the details. Picking another mod replaces the route instead of pushing one. Like Integrated Mod Manager
  and XX Mod Manager.
- Compact list ("rows"): every grid as rows of one height, switch first, then picture, name, character, size, each kind
  of badge and the "..." key in columns shared by every row (a CSS subgrid). The grid/list switch on Mods hides (the
  per-game choice is kept).
The first start picks the layout resembling a manager found on this PC (Integrated Mod Manager's folders: Three panes;
JASM's files: Character list; XX Mod Manager's: Three panes) unless one was picked already, and says so.

Rust: `library.rs` and `profiles.rs` as stubbed. Notes:
- scan: walk, adopt, upsert the `mods` table (data = ModEntry JSON), delete rows whose folders are gone, fill
  `size_bytes`, `file_count`, `ini_count` and `has_keys`/`conflicts` from `ini::quick_facts` (MODTOOLS; a stub
  returns defaults until then; compute conflicts by counting other enabled mods sharing any hash from quick_facts).
  Emits nothing itself (commands return the list). Must handle 1,000+ mods in under 2 seconds on an SSD: don't hash
  files, read each mod's folder once (`library/listing.rs`: names, sizes and times in one go) and take every fact
  from that list, open an ini, a sidecar or a picture only when its size or time changed.
- watch.rs watches each set-up, shown game's Mods folder (notify, ReadDirectoryChangesW; recursive) and the folder
  above it (not recursive, so the Mods folder deleted and made again gets its watch back; the folder going away
  starts no scan, so its rows stay). A burst of changes settles
  per game into one scan: 700 ms after the last change, at most 4 s after the first. The scan is `library::scan`, the
  one Rescan runs, and `library-changed {game}` goes out only when the list differs. Ignored: paths the scan never
  reads (dot files such as sidecars, `gachamod live`, shader caches, d3dx_user.ini, logs, temp files) and a folder's
  own "modified" (its child's change comes as its own event). Installs, pack imports, IMM moves, toggles, moves,
  removes and scans `watch::hold` their game; a settled change waits until they let go. Scans write only what changed,
  so the scan after one finds nothing; a writer that answers every scan is ignored after two rounds. A folder that
  can't be watched is logged once and tried again on `watch::resync`, which runs when a game's folders or its shown
  flag change. Watching is always on.
- set_enabled: rename `X` to `DISABLED X` and back; if the target name exists, add " (2)". Move the saved variables
  (ini::move_user_vars) so turning a mod off and on keeps its options. One skin per character: when turning on a mod
  with a character, turn off the other enabled mods with the same character and say so in `notes` ("Turned off Coca
  Cola (Ellen Joe)"). `set_enabled_with(.., turn_off_others)` takes the user's answer; without one, setting
  `"<game>.oneSkin"` decides ("0" keeps them on, anything else turns them off). Afterwards call `profiles::on_change`.
- Asking (UI, `screens/library/overlap.ts`): turning one mod on from its switch, its details or its menu while its
  character has another mod on opens a small menu by the switch: "Turn off Coca Cola", "Keep both on", "Make it a
  sub-mod of Coca Cola". Closing it leaves the mod off. `"<game>.oneSkin"` "auto" turns the other off without asking,
  "0" keeps both; "ask" (default, and the old "1") asks. Settings, Mods: "Another skin already on" per game. Bulk
  turn-ons, profiles and hotkeys don't ask (the last one of each character wins, as before).
- Sub-mods: `Sidecar.parent` (an id; `ModEntry.parent`) marks an add-on that goes with another mod (a hair recolour
  for one outfit). Set through update_meta `parent` ("" unlinks); a sub-mod's parent stands in when picked as a parent,
  and a mod with sub-mods can't become one. Mods with the same root (parent or self) never trip the one-skin rule and
  are never a conflict (`bodies::fit_together`), as one is made to go over the other. A repair that comes along with a
  page's main file (`patchesFor`) and draws by itself is one from the start (`InstallMeta::goes_with`), "<mod> (fix)".
  Turning a sub-mod on turns its parent on; turning a parent off turns its sub-mods off and marks them
  `off_with_parent`, and turning it on again brings those back. Profile switches set states as saved, without these
  rules. UI: "Make sub-mod of" / "Unlink from X" in the mod menu, a "Sub-mod" tag on the card that opens the parent,
  and in the details a "Sub-mod of X" line or the list of its sub-mods with switches.
- Undo and Redo of everything that turns mods on or off (`library/states.rs`): `set_enabled_with`, `remove` and
  live.rs's `add`, `remove` and `set_all` say in `states` how each mod they touched was before and after: on, off or
  standby, off with its parent, and its group and number in in-game switching when the change moved it there or out.
  `put_back` (the `states` argument of `mods_set_enabled`) makes those mods exactly that again, option values that wait
  for the game to close included. It runs no one-skin rule and touches no other mod. A mod renamed or moved in Explorer
  is found by a scan first. The ones that are gone are named in one note and the rest go back; with none left the step
  leaves the undo list (`Error::Gone`). Every step of the window records `flips` (`screens/library/data.ts`), never
  `setEnabled` the other way round. A removed mod that Undo has to download again is put back the same way when it
  installs (`takeAwaited`), not turned on as a new mod. Profiles go back through their own rows, which are exact too.
- update_meta writes the sidecar and the row. Changing `character` does not move the folder.
- remove: move the folder to `<data>/trash/<game>/<trash id>/`; `trash` row; restore puts it back at its original
  relative path (or with " (2)"). What happens after that is in "Trash and archive" below.
- characters_sync: replace the game's `characters` rows (keep order as `sort`). characters(): every character row
  with counts, plus characters that only appear on mods (no icon), sorted by enabled mods then name.
- infer_character: case- and punctuation-insensitive match of any hint against character names and their parts
  ("Ellen Joe" matches "ellen", "EllenJoe", "ellen_joe_bunny"); prefer the longest match; ignore matches of 3
  letters or less unless exact.
- Profiles: a profile is an on/off list of the game's mods (plus their option values); see the module doc in
  profiles.rs. Creating the first profile "Default" happens in `list`. The profile in use is the game's state: a mod
  turned on or off anywhere writes its row, and mods added while it is in use join it as they are (new installs are
  off). Another profile's rows change only that list. Only what the player does writes rows (`on_change`), and a switch
  writes none: activate saves the outgoing profile's vars (`store_values`; a mod without a row gets one), never which mods
  the library shows as on, which can be something else (a folder that couldn't be renamed, a pick the game missed; the log
  names the difference). Then it sets enabled states to match the incoming profile (a mod it has no row for
  is off), writes the incoming vars, and marks it active. A running game writes its own values over d3dx_user.ini, so
  there live.ini has a variable for every profile and option of a mod that two profiles have on, and the game puts one
  profile's away and takes the other's in the frame the skins change (live/options.rs). What it can't take that way comes
  with one reload, and only when a value really differs. The player is never asked to close the game for it. A
  toggle goes to the profile it was made in, also when the game saves it after a switch. A switch that fails before any
  mod changed leaves the profile before in use. Values that wait (the game runs, or d3dx_user.ini couldn't be written)
  are written when the game closes or at the next scan, and until then switching away keeps the profile's own. Deleting
  the profile in use switches to the next one first (one that isn't hidden, if there is one) and returns that
  SwitchReport, so the game never runs on a list that isn't in use. A profile the user deletes stays in `profile_trash`
  for 30 days (`delete_kept`, `deleted`, `restore_deleted`).

UI:
- `screens/library/Library.tsx` (view "library", label "Mods") picks the page: the roster, All mods, Problems and
  Trash share one header with the switch, or a character or a type opens its own screen.
  - The mod controls (`screens/library/ModTools.tsx`, their state in `modFilters.ts`, the same on both): search, All / On / Off, Updates and
    Favourites (shown when they have a count; All mods has the Updates tab instead of the first), Update all (while Updates is picked), sort (Recently added, Name,
    Character, Size), grid/list, then Rescan and Shuffle at the end. In All mods sort, grid/list, Rescan and Shuffle stand beside the title
    (`PageHeader`'s `end`), like the roster's tile size and Share, so the tabs' row is one row at 1280 in every theme. On / Off, the flag and All mods' picks are kept
    per game until Mods is left, All mods' apart from the characters' and types' screens, and so is each page's own search,
    so nothing picked or typed in All mods leaves mods out of a character's page. Back from another page (a mod's page in Browse) brings them back as they were on that step. Show in Mods takes
    off filters that hide the mod. Sort and grid/list are remembered per game in localStorage.
  - Notices about the mods (names an import didn't match, details another manager saved, mods split into parts) are rows
    under the header of both the roster and All mods, from one component (`library/ModsNotices.tsx`); closing one closes it
    on both. A character's screen shows the split mods row for its own mods only.
  - The roster's minus and plus set the tile size (`TILE_SIZES` in `characters/roster.ts`, kept in `characters.view`); CSS `zoom`
    shrinks a tile whole, so a theme needs no rules for it.
  - All mods (`screens/library/AllMods.tsx`, `tab` "all"): every mod, under the same header as the roster, with the
    mod controls in its action row. Beside the search, the "Agents" filter (named with `charNoun`) opens a list of the
    types and characters that have mods, with a search field; ticking any number of them shows only their mods, and
    the counts and the subtitle follow. The chip names the picks ("Ellen Joe +2") and grows or shrinks to
    them with a short animation; the list stays where it opened while picks change the page behind it (Popover
    `stay`). "Show every mod" in the list and Clear filters take them off. Favourites shows while any mod
    has one, so picking doesn't make it come and go.
    A row over the list (ModGrid `bar`): a Select all box (Ctrl+A; a dash while only some are selected), Turn all on
    and Turn all off for the mods shown, and "12 of 46 mods" on the right. With a selection the row holds its actions
    (Turn on, Turn off, Profile, Character, Tags, favourite, fix, update, more, Trash); the bar at the bottom with the
    same actions shows only while the row is scrolled out of sight.
  - A character's or a type's screen (`screens/library/ModsScreen.tsx`): its own top bar with a back button. Opened
    from All mods (a card's character link) it says "All mods" and goes back there; otherwise it is named after the
    roster ("Agents") and goes there, making it the page Mods opens on. Then the character's portrait or the
    type's icon, the name with a count line, and previous / next ([ and ]). Both get Installed / Online tabs (a
    type's Online is route `tab: "online"` with `kind`, GbBrowser's fixed `kind`: no type, character or category
    filters). Other's Online, like Browse's Other type, reads every Other category at once (`listOther` in
    lib/gamebanana.ts: each top category that isn't skins or UI, the NPC and entity ones under Skins, and the skins
    filed under no character, straight in Skins or in Characters), one request a category a page, since GameBanana
    takes one category a request. A character also gets extension tabs, Turn all off and Mark as owned. Under them, on a line of their own, the mod controls, with
    Problems (with the number on Mods) and Trash after Shuffle. Then the list of the others: the types for
    mods without a character (UI, Tools and fixes, Weapons, Other, from `libKind` in library/kinds.ts: group folder
    and tags first, then the name, with RabbitFX, ORFix and similar libraries always tools; route `kind` with `tab`
    "all"), then the characters with portraits (from characters.list). Picking one replaces the route, so Back still
    goes to the roster. A row that scrolls sideways (wheel, arrow buttons, arrow keys, "Show all") in Cards and
    Compact list, down the left in Character list and Three panes.
  Mod cards: preview image (for a mod for adults blurred with setting "ui.nsfw" "blur", and none at all with "hide".
  "hide" keeps mods for adults out of Browse; the player's own stay in Mods, the roster, profiles, Home, Updates, Storage,
  Trash, Downloads and the in-game menu, and look there like a mod that came without a picture: portrait or icon, and
  name. Every such picture comes from `pictureOf` or `pictureAs` in `library/Preview.tsx`, never from `mod.preview`), name, character (or the type, a link to that type's chip), a Toggle that turns the mod on/off immediately (with Undo
  through history.record), badges (Update, Conflict, Keys), a "..." menu (Open folder, Move to character, Export as
  .gmod: `emitApp({type:"export-mods"})`, Open on GameBanana, Remove). Multi-select with Ctrl/Shift click and a
  bulk bar (Turn on, Turn off, Export, Remove). Renaming works like Windows Explorer (`ui/Rename.tsx`): a double-click
  on a card's name, a slow second click on the name of the mod whose details are open, F2 or the menu's Rename. It
  happens where the mod shows (`library/renaming.ts`): in the details' heading when they show that mod, else on the
  card, else in the rename dialog. In the pop-over layout a double-click's second press lands on the backdrop, which
  ignores it, so the details open and their heading renames. A mod's menu and its details set its problems aside (`lib/holds.ts`,
  setting "problems.held"): "Ignore problems" hides every warning (red marks, the Problems tab, the number on Mods)
  and ignores its conflicts on both sides until "Show problems again"; "Wait for an update" hides the game update
  warning until the mod's file, version or install time changes, and its card says "Waiting for update". A mod set to "Ignore problems" shows an "Ignored" tag in the conflict spot of its card, which opens its details.
  Mods › Problems lists both under Ignored, and "Turn off and wait" there waits for an update. "Rescan" button and an automatic scan when the screen opens if the
  last scan is over 30 seconds old; while Mods folders are watched, only the session's first visit scans. Empty state explains where mods come from (Browse, or drop an archive).
- Mod drawer (`Drawer` from the kit) on card click: big preview (a click picks a new picture, or drop one on it),
  name (a click, Enter or F2 renames it in place, `RenameTitle`), and beside it View in Browse and, when the details
  are open away from the mod's list (a profile, Updates, another character), Show in Mods (`library/reveal.ts`, also in
  the mod's menu): its character's page on its outfit's tab, or its type's, with the card scrolled to, focused and
  ringed for a moment; the details close unless the Mods layout keeps them in a pane. Every Show in Mods (Downloads,
  Browse's cards, details and menu, toasts, and View mod through `lib/toastGo.ts`) goes through `showInMods` or
  `showModIdInMods` there. The mod's switch is at the top and again at the left of the bar at the bottom (both call
  `setOn` the same way); while the drawer is open, toasts sit above that bar (`useToastFloor` in `ui/toast.tsx`).
  Character picker (combobox
  over characters), tags, notes, source link, version, size, folder path with Open, then `<ModInsides mod={mod} />`
  from `screens/modtools/ModInsides.tsx` (MODTOOLS fills it), then Remove. Opens directly for `route.modId`.
- The roster, All mods, Updates, Problems and Trash (`route.tab` "roster", "all", "updates", "problems", "archive"): a
  switch, first in the header's action row (Updates shows, with a count, while any mod has an update or the tab is open), which always has its own line under the title, so switching only changes what is
  under it. The roster's option is labelled with the game's character noun ("Agents" in Zenless Zone Zero); Trash is an
  icon only. A character's screen has no
  switch: its back button goes to the roster and Problems and Trash sit at the end of its controls.
  Mods opens on the roster or All mods, whichever was used last (setting "mods.start", `modsStartPref` in lib/prefs).
- Problems (`screens/library/Problems.tsx` and `screens/fixes/`; the search finds it as "Problems", Mods › Problems): what's
  wrong with the game's mods, as a grid of cards under the same header as Updates. One card for each mod with something wrong
  (its files, a game update or both, with "1 more problem" under the sentence), one for each group of mods that change the same
  parts and one for each group of mods that share keys, the last two with the pictures of two mods. A card has the mod's picture (`library/Preview.tsx`, the
  same rules for adult mods as everywhere), its character, what exactly is wrong (`fixes/words.ts`: files, versions, parts and mods by name with what is seen of it in game, never only that something is) and one button.
  What is wrong is put together once (`fixes/found.ts`), for the tab, the number in the sidebar, the triangle on the card of a mod
  that doesn't work (broken by an update, or a "bad" problem of its files while it is on; a click opens its card here), the same
  triangle on a character's tile while such a mod is on there, and a mod's details, which name the card's problem and next step first.
  - Views, with counts: To fix (a press here can help), No fix (nothing here can), Ignored (only while something is) and
    History. The search and the kind of problem narrow all of them. `fixes/cards.ts` decides view and button, from the best
    thing to press down. A mod only its author can repair says that first, whatever else is wrong: "Get the update" when there is a
    newer file, else "Turn off and wait" ("Turn off" or "Hide" for a mod without a page). Then the checked fixes ("Fix"), a newer file, a choice ("Choose a version", "Choose
    one", "Change a key"), a fix nobody checked ("Try a fix"), a way elsewhere ("Get RabbitFX", which finds and installs it, and "Update XXMI" from
    `modtools/libraries.ts`, "Turn on ..."), a new download. Shared keys come after everything that is broken: "Only while on screen" for
    mods that are never on screen together, "Use a free key" for mods of one character or one that can't wait (the first keeps its key), and
    "Change a key" where no key is free. A name on a card opens that mod.
  - The cards stand still from a press until it is done and the pointer is off the cards (`fixes/still.ts`): a solved one says Done in its
    place, then the list sorts.
  - Every message about a fix counts what is left (`fixes/left.ts`): "Fixed 3 mods. 2 more still have another problem", "Fixed 1
    of 2 problems in the mod" with "See the other one". A mod whose card stays never counts as fixed.
  - Under "No problems found.", and as a quiet line under the cards: "Does a mod still look wrong in the game?" with Check for
    updates and Pick a mod, which runs the game's own fixer on it (`fixes/StillWrong.tsx`).
  - Fix all (n) takes the cards that say Fix (its tip says "The other 7 need you to choose"), Try all (n) the ones that say Try a fix, both without mods excluded from
    automatic fixes and without fixes that didn't work for most players; with cards selected, Fix n, Try n and Ignore n take those. Each run (`fixes/run.ts`) is one Undo step and
    one message, shows how far it is on the button and on each card, and a second press waits for its turn. Fixers new to the
    player are asked about once for the whole run. Selecting is the mod grid's own (`ui/gridPick.ts`, `library/ListBar.tsx`),
    plus a box on each card.
  - A card's details (drawer, or the pane in the Three panes layout; `fixes/FixDetails.tsx`): each thing that's wrong, what the
    fix does, who made it, whether it was checked, and the exact files and hashes, never folded away. Mods in each other's way stand side by side
    under "Only one of them shows right. The one you don't keep is turned off, not deleted.", the shared parts last, with Keep this one, Take out the shared parts, their key chips and "Only while on screen". Versions of one thing and .ini files that draw
    over each other are rows named by version or folder, each with Use this one (`modtools/PickRows.tsx`).
  - History (`fixes/made.ts`, gacha-core `fixlog.rs`): every fix gachamod or a fixer made or tried, newest first, a heading for
    each run over several mods with Undo all. Fixed, Still broken, Nothing changed, Undone or Doesn't work; an entry without
    an Undo says why (the backup is gone, the files moved, the mod was updated or removed since). Undoing one takes later fixes
    of the same files along. "Doesn't work" (`fixes/WrongDialog.tsx`) undoes it, remembers it for that version of the mod
    (`lib/failedFixes.ts`: only its own card offers it again) and sends it when that is ticked (docs/telemetry.md).
  - "Works" and "Doesn't work" stand on every fix in History, and once in the mod's details as "Did the fix work in the game?"
    (`fixes/FixQuestion.tsx`), after the game ran for 2 minutes and closed with the mod on, until answered or put away. Never a message or
    a dialog. Pressed again, an answer is taken back. They go out by themselves (docs/telemetry.md, "Answers about fixes").
  - What other players said ("Worked for 41 of 45 players", `votesLine` in lib/fixes.ts) stands on the fix button's tip, in the card's details,
    in the question before a fixer runs and in History, from 10 answers on; with fewer nothing is said. A mod with 10 of its own goes by
    those. A fix that failed for more than half says so on its card, says Try a fix, and is only made there: not by Fix all, Try all or itself.
  - Tools (`fixes/FixTools.tsx`, a drawer): new and downloaded fixers, where the fixes come from, the warnings about game
    updates, "Always turn off mods that need their author", and the on-screen check for toggles.
  Every old Tools link comes here: `{ view: "library", tab: "problems", section }` with "problems", "fixes", "conflicts" or
  "key-clashes" (To fix, that kind), "no-fix", "ignored" (also "fixes-muted"), "history", "fixers" (also "fixes-dismissed")
  opens that part, then clears `section`. `problemsPlace(section, name)` in library/problemsPlace.ts is the place an Undo toast
  links to ("Mods › Problems › Ignored"). A mod's own details open over the tab, so closing them goes back to the list.
  Looking at the tab marks everything new as seen (`markProblemsSeen` in modtools/toolsBadge.ts), so the number on Mods turns
  quiet and stays the same.
  `problemsPlace.ts` `openProblemOf(modId)` opens a mod's card there. `screens/library/Archive.tsx` lists removed mods from `library.archive`. A
  mod whose files are still on the PC says "Files on PC" with Put back and Delete; once "trash.days" passes it says
  "Files deleted" (name, settings and GameBanana link stay) with Download again and Remove from list. A mod with files still here
  has "Open folder" in its menu (and its size opens the same folder). The page says plainly
  that the files are what goes after the set days, and the record stays. Ctrl+click, Shift+click and Ctrl+A select
  several; the bar that shows with a selection puts them back, downloads them again or deletes them, with one confirm
  for the ones with files and one Undo toast for the records.
- Update check: on open (and every 30 min while open) call `checkUpdates(mods)` from lib/gamebanana.ts (ONLINE
  provides it; until then it returns []), then `library.markUpdates`. An update is a newer file that takes the place of the
  installed one (`updateOf` in lib/gamebanana.ts, the one rule for the check, every Update button, Update all, a link and the
  command line, which queue its file with `meta.replaces` set). While the installed file is the one the main button takes there
  is none, and never one that is only a part (icons, a weapon, an .ini, a fix), a Blender file, or a file that another mod here has.
  The core has the last word (`install/update.rs` `only_a_part`): a download that shares no mesh and no model file with the mod goes in
  beside it, and the message says the mod stayed. Undo of an update puts the version from before back from the trash.
- Updates (`screens/library/Updates.tsx`, `tab` "updates"; the search finds it as "Mod updates", Mods › Updates):
  every mod with an update, one row each: a box (all start selected), picture (blurred like the cards), name,
  character, the version and file date you have against the newer file's date (`newerFile` in lib/gamebanana.ts,
  from the last check this session), Update (or what the queue is doing with it), Open mod page (Browse) and the mod's
  menu. Over the list: Select all, "Update selected (n)", "Update all (n)", Downloading n updates while any are going,
  and when GameBanana was last asked. Rows leave as the new copies replace the old ones. Keys: arrows, Space selects,
  Enter opens the details, Ctrl+A selects all or none; a row's click opens the details. Every place that says there
  are updates opens it: the number on the sidebar's Mods button (its right-click menu has View updates), Home's
  Updates header, the update check's toast ("View updates", also `lib/places.ts` for any "3 mods have an update").
  "Update all (n)" is in that right-click menu and in the search too (`updateAll` in library/menus.ts), so getting
  every update needs no page. In the search it ranks under "Check mods for updates" when someone types "update".
  A character's page keeps an Updates chip as a filter. No "skip this version": the library has nowhere to keep one.
- Picking a mod's file (`bestFile` in lib/gamebanana.ts): the newest non-archived file, passing over source files
  (`isSourceFile`: a name word like "blend", "source", "psd", or a description starting "Blend File", "Source
  files") while there is anything else. A file gachamod picks itself carries the mod's other files as
  `QueueRequest.alternates`, best first, at most 3. When the unpacked archive has no mod in it (no mod .ini, shader
  fixes or BufferValues: `install::holds`), the runner moves the item to the next file, downloads that and
  lists the skipped name on the item (`skipped`, a "Skipped 1 file" tag in Downloads, a line in the done toast). An
  update or add-on whose mod isn't here yet is put off instead: the main file goes in first, then it (`then`). A
  file the user picked from the list never changes.
- The file one click takes (`mainFile`): of the files posted within a day of the newest, the most downloaded, since they are
  looks of one version; not a small patch or textures beside a mod twenty times its size, not one its author says goes over another
  file or needs it ("you MUST OVERWRITE the other versions with this one", `LEANS`), and not pictures, examples or the
loader (a file named 3dmigoto or d3dx). The
  newest small file that repairs it after a game update follows it (`patchesFor`, `then`). The mod's page names the file
  before ("Most players take: ...") and after ("Installed: ..."), and the message after a card's install ends in "Other files", which opens them. Files numbered "1/2", "2/2" or
  "part 1", "part 2" are all taken (`fileSet`). Files that are other pieces (an outfit and its shield: models of their own, next to none in
  common, `piecesOf`) get a button beside Install that takes them all, "Install both files". Each file goes in under its own part of the title
  ("Dracaene | Tide Pearl Shield", `fileTitle`), or with its words in brackets when another file of the page is in. A library
  (a namespace other mods call, in inis that show nothing themselves: `QuickFacts::library`) goes into Mods/Libraries under its own name, on, without a
  character, also from a mod's page or a tool's; it clashes with nothing and stays on in every profile whose mods call it. After each install gachamod gets the
  libraries the mod calls that aren't here (`libraries.rs`): only a file whose inis declare the namespace counts. An update takes the newer file named most like the installed one
  (`updateFile`), and looks posted with the installed file are no update (`hasNewerFile`).
- Mod details "File changes": each backup of the mod's files taken since its current files were installed (hash
  fix, fixer run, ORFix call, key rebind), newest 3 first, with Undo, or "Undone" and Redo. `backups.list` for one
  mod says which are undone (the files match the copy). The mod's name in the details title opens its page in
  Browse; right-click offers the website.
- `screens/characters/RosterView.tsx` (Mods, `tab` "roster"): a grid of character portraits (GameBanana icons via
  characters.list; characters with mods first). Each tile shows the active skin's preview behind the portrait, a
  count, and a tick when the character is owned. Selecting a character opens their screen (route
  `{ view: "library", character }`). Tiles for mods without a character (UI, Tools and fixes, Weapons, Other, from
  `LIB_KINDS` in library/kinds.ts) each open that type's screen. The roster's search also keeps characters whose
  mods match by name, tag or creator, and such a tile opens the character's page with that search on; when no tile is left, the empty page offers "Show 4 matching mods" in All mods.
  A tile has a small triangle while a mod that is on there doesn't work, and its tip counts them.
  The roster stays as bare as it is: new controls go to All mods. On first open, if characters are empty,
  fetch the list with `characterList(game)` from lib/gamebanana.ts and call `characters.sync`.
  - Owned characters (`owned.ts`): the "Owned" chip shows only them (remembered in the "characters.view" setting),
    even without mods. O on a tile or a character's page, the "Owned" item of the character menu (the controller's
    right stick press opens it) and the page's "Mark as owned" button flip it, each with Undo.
  - "Import owned" (or dropping a .json, .txt or .csv anywhere on the roster) reads an export or a pasted list and ends
    in one toast, "Marked 47 characters as owned", with Undo. A file that belongs to another game goes to that game
    ("... in Star Rail"). Names that matched nothing sit behind a small "3 not recognised" link.
  - When another mod manager left names, characters or links that known mods lack, a quiet row offers "Bring them
    in" (managers.rs, with Undo).
- `screens/profiles/*` (HOME/PROFILES area). `Profiles.tsx` (view "profiles"): cards with a mural of the profile's
  mods (`ProfileThumb` size "card"; a banner the user picked wins), icon, colour stripe, name, mod count, hotkey and
  an "On now" badge. Clicking a card opens its page; its Switch button switches (toast with what changed and Undo).
  "New profile" in the header and the empty state opens the editor in create mode (`startNewProfile`, drawn by
  `NewProfileHost` in App): the name is filled in and selected, "Start with" picks the mods on now or no mods ("Empty
  profile" opens it on no mods), and Enter or Create makes it. The sidebar's New profile and Home's + chip make one from
  the mods on now in one click (`quickNewProfile`, then the card's name is a field); the arrow beside each (and a
  right-click) opens `newProfileMenu`: no mods, or the name and icon first. F2 renames on the card (`NameField` from
  ui/Rename.tsx), Del deletes, arrows move between cards. Ctrl+click, Shift+click, Ctrl+Space and Ctrl+A select cards
  (Esc clears) and a bar at the bottom deletes them as one step (`deleteProfiles`, one profile always stays). Every
  change goes through `profiles/actions.ts` with Undo: create, duplicate, rename, edit (`ProfileEditor`: name,
  description, icon, colour, banner, hotkey), save the mods on now into a profile, restore an earlier version, delete
  (snapshot, delete, Undo restores it whole; deleting the one in use switches to the next, Undo switches back), hide
  (`setHidden`: `shownProfiles` leaves it out of the sidebar, Home and the Profiles tab of the menu over the game while it
  isn't in use, and the next and previous hotkeys step over it). Recently deleted, under the cards, restores a deleted
  profile for 30 days (`restoreDeleted`).
  `menus.ts` registers the "profile" right-click menu (switch, edit, rename, duplicate, save the mods on now into it,
  restore an earlier version, hotkey, export, delete) and the search's profile commands ("Switch to Story mode", "New
  profile with no mods"; "loadout" and "preset" find them). While "hotkeys.enabled" is "0" (`useHotkeysOn` in
  `profiles/data.ts`) the card's key reads "(off)" and opens Settings, Hotkeys; the editor's hint and the menu's tip
  say the key does nothing. `requestEdit(id, "all" | "rename" | "hotkey")` lets a menu anywhere open the editor: it
  goes to Profiles, which answers it (Rename on a profile's own page turns its heading into a field instead; in the menu
  over the game its Profiles tab answers).
  `ProfileIcon`'s `profileFace` picks the fallback picture (line icon, character portrait, the layers glyph for
  "Default", initials) for the cards and the sidebar's mini thumbnails. An emoji stored by an older version shows as
  the closest line icon (`profileIconValue`), and one it doesn't know as no icon.
  - A profile's page (`ProfilePage.tsx`, keyed by the profile so another profile's page never shows the last one's
    mods while its own load): the heading renames on a click (`RenameTitle`), the icon opens the icon and colour
    picker beside it (saved as one step when the picker closes). Tabs "In this profile" (the default: the mods on in
    it) and "Add mods" (the rest), search and a sort (Character, Name, Newest first; setting "profiles.modSort"). Each
    card's switch puts the mod in the profile or takes it out (on the profile in use that is turning it on or off; on
    another only its list changes). A mod added or taken out stays on screen until you leave the tab. A search names
    the matches in the other tab ("3 more in Add mods", a link). On another profile the bar says what switching to it
    will do ("Then 4 mods turn on and 7 mods turn off"). A row over the list: Select all (Ctrl+A), and with a selection
    (Ctrl+click, Shift+click, Shift+arrows, Ctrl+Space) Add to profile, Remove from profile, More (the mod menu) and
    Move to trash; the same bar floats at the bottom once the row is scrolled away. No Add all or Remove all: Select
    all and the selection's buttons do that. In the item menus "Remove from profile" (Del) takes the place of the mod
    menu's trash entry and "Move to trash" (Shift+Del, gone from every profile, back with Undo) comes after it.
    Several mods at once toast with Undo; one card's switch is quiet.
  - Earlier versions: the history button on the page and the menu's "Restore an earlier version" (`openVersions`,
    which goes to the page) open a dialog listing the kept versions, newest first: what changed after each ("Before
    you added Ellen Joe and took out 2 others"), its mod count and when. Restore puts one back (`restoreVersion`,
    Undo puts back what it replaced).
- Sidebar profile list (Sidebar.tsx `ProfileList`, HOME/PROFILES area): a click on the one that's on opens its page;
  with that page open, a slow second click on its name renames it in place (`useRenameClick`), and so does a
  double-click on its name or F2 on any row (Enter saves, Esc puts the old name back). Folded, F2 opens the editor.
- Demo (`lib/demo/library.ts`): seed ~24 believable mods for "zzz" (Ellen Joe, Miyabi, Jane Doe, Zhu Yuan, Burnice,
  Yanagi, Astra Yao, Evelyn ...), ~12 for "gi", ~8 for "ww", with GameBanana-style preview URLs from
  images.gamebanana.com where you can find real ones through the API, or none; characters with real GameBanana
  category icons (fetch once with the API while writing the demo and paste the URLs); two profiles per game.

## Previews, trash and archive, game icons, profile edits (BACKEND)

Rust: `previews.rs`, `library/removed.rs`, `library.rs`, `install.rs`, `profiles.rs`, `games.rs`, `platform.rs`.

### Previews

Mods ship textures as .jpg/.png too, so "the first image in the folder" is often a texture (a "Velina" mod showed
its body texture). A mod's picture, in order: the user's own (set_preview); `preview.*` in the mod root; the
sidecar's `preview` (GameBanana's picture saved at install, a file or a URL); the first root-level image that no ini
loads (`filename = ...`, resolved from the ini's folder) and that doesn't look like a texture (.dds, a folder named
like "Textures" or "tex", names with Diffuse, LightMap, NormalMap, MaterialMap, Texture, or ending in `_d` / `_n`).
Otherwise none, and the UI offers GameBanana's picture.

- Thumbnails (`previews.rs`): a local preview gets a copy 400 px on its shorter side (JPEG, or PNG when it has
  see-through parts) in `<data>/cache/thumbs`, named from the picture's file name, size and modified time, so a
  renamed or turned-off mod keeps it and a changed picture gets a new one. Remote pictures, GIFs and ones already
  that small get none. A scan fills `ModEntry.thumb` from the cache and makes missing ones on background threads
  (half the cores, at most 4, below normal priority). Each one made goes out in the `thumbs-made` event, so a card
  showing the full picture switches to it (`lib/thumbs.ts`); the next scan picks them up too. A single-mod change
  makes it right away.
- Install from GameBanana: the runner's downloaded picture becomes `preview.<ext>` whenever the mod has no
  `preview.*` of its own (other images don't count). If the download failed, the sidecar keeps `preview_url`.
- `mod_fetch_preview(game, id, url)` downloads an https picture (Content-Type png, jpeg, webp or gif, at most 25 MB)
  and saves it as `preview.<ext>`; preview files already there become `preview-original.<ext>`. With a custom preview
  set it is saved as `preview-gamebanana.<ext>` behind it. Returns the ModEntry.

### Trash and archive

- Trash files are kept "trash.days" days (setting, default 0, 0 to 3650), and 10 minutes at least, also over a restart, so Undo
  brings a deleted mod back at once and without a connection. Expired trash
  is purged at startup, when the setting is saved (settings_set), on every archive or trash listing and once
  the 10 minutes after a remove or a start are over. A mod with no
  GameBanana link then goes to the Recycle Bin from the place it had in Mods, and Windows'
  Restore puts it back there (from the trash when that place is taken or on another drive). With "trash.unsourced" at
  "delete" it is deleted right away, after a question. A mod with a link that holds parts its page may not have
  (`origin::holds_others`) goes to the Recycle Bin the same way, whatever that setting says, and so does the copy
  an update replaced, after its 10 minutes, and one that an install of the same mod takes the place of.
- Purging deletes the files and moves the record to the `archive` table: name, character, GameBanana source, tags,
  favourite, nsfw, notes (the ModEntry JSON), what else the player made of it (`own` in that JSON, library/own.rs: the mod
  it is a sub-mod of, its outfit, keys and parts), removedAt, whether it had saved options, and a copy of its preview (up
  to 3 MB, the player's own picture whole) at `<data>/archive/<id>/preview.<ext>`. `mod_vars`, `profile_mods` and `profile_vars` rows stay. A
  "replaced" copy, or a mod whose id is in the library again, is not archived.
- `archive_list(game | null)`: trash entries (`key` "t<id>", `filesUntil` set) and archive entries ("a<id>"),
  newest first. `archive_forget(keys)`: deletes trash files, archive rows and preview copies, then the mod's kept
  values and profile rows once nothing else refers to its id.
- What the player made of a mod in its folder (`Own`, library/own.rs: name, character, tags, notes, favourite, nsfw, no
  automatic fixes, sub-mod of, outfit, keys, parts, own picture) goes into a new copy of it: on an update from the copy it
  replaces, on a reinstall from the trash or the archive. Options and keys follow the mod's only ini when the new version
  calls it something else. Restoring a "replaced" copy while the new one is there makes them change places, under the same
  mod id; the new one is the "replaced" one then.
- Reinstall: installing a GameBanana mod whose mod id matches a trash or archive entry (not "replaced", id not in the
  library) gives the new folder that entry's mod id and what the player made of it. Its kept values are
  written back into d3dx_user.ini (ini::set_user_vars) when the mod is on and the game is closed, and its profile
  rows apply again as they are keyed by mod id. The entry is dropped and old trash files deleted. With several
  variants, an entry whose name matches goes to that variant, else to the first.

### Game icons

`game_icon(game)` takes the first icon of the game's exe (launch::game_exe in its game folder) at 256 px with
PrivateExtractIconsW, reads it as a 32-bit BI_RGB DIB (old icons without alpha use the mask) and saves
`<data>/icons/<game>.png`. It is taken again when the exe's path or modified time changes (setting
"<game>.iconStamp"). Null when the folder or exe is unknown, or off Windows.

### Profile edits

- `profile_members(id)`: ids of mods that are on in a profile.
- `profile_snapshot(id)` -> `{ profile, mods: [{ modId, enabled }], vars: [{ modId, ini, var, value }], sort }` (rows
  of removed mods included). `profile_restore(snapshot)` recreates it with the same id when free, a numbered name when
  another profile took the name, its hotkey, rows, values and place in the list. It comes back not in use, even when
  it was; Undo of deleting the one in use then switches to it (`profile_activate`).
- `profiles_reorder(game, ids)` -> the new list: the sidebar and Profiles page drag profiles into this order (column
  `profiles.sort`). Ids left out follow in their old order; a new profile goes last. The in-game next and previous
  hotkeys and a settings export follow it.
- `profile_set_mods(profileId, modIds, enabled)`: turns mods on or off in a profile. On the active profile a normal
  toggle (one skin per character, files renamed); on another profile only its rows change. Returns a SwitchReport.
  The mod menu's Profiles submenu (ticked where a mod is in) uses it too, without switching.
- `profile_delete(id)` -> SwitchReport or null: deleting the profile in use switches to the next one first.
- Versions (`profile_versions`): before a change to which mods a profile has on or to its saved values, its rows are
  kept in `profile_versions` (`why`: "toggle" for one or two mods, "mods" for more, "switch" when switching away saved
  new values, "capture", "restore"), the last 20 per profile. A "toggle" within ten minutes of the newest version,
  itself a "toggle", joins it, so a run of clicks is one version. `profile_versions(id)` lists them newest first with
  the installed mods on in each and what changed after it (`added`, `removed` by name, `options`).
  `profile_restore_version(versionId)` writes its rows back (mods it doesn't name keep theirs) and keeps what it
  replaced as a "restore" version; on the active profile it reads the values in the game first, then turns mods on
  and off and writes the values like a switch. A deleted profile keeps its versions until the next start, so Undo of
  the delete gets them back.

### Characters

Characters come from GameBanana's category tree at runtime (characters_sync); nothing in Rust lists them. Character
categories (checked 2026-11-13): gi 18140, hsr 22832, zzz 30305, ww 29524, hi3 23620, ef 42770, pgr 35542, at 51169, sp 52707 (2026-12-23).
p5x, gf2, idv and ss have no character categories on GameBanana.

Other names for characters live in `crates/gacha-core/data/characters/<game>.json` (aliases.rs reads them at build
time). Each entry has `name` (GameBanana's category name), `ids` (in-game ids that exports use) and `aka` (nicknames,
in-game file names, optimizer keys, other languages). `groups` name a pair that one word covers (Traveler is Aether
and Lumine, Trailblazer is Caelus and Stelle, Rover is both Rovers); they only count when importing owned
characters. `skip` lists categories that are not characters ("NPCs & Entities"). To add a name, add it to `aka`; a
test checks that no name points at two characters. Spacing, case and punctuation never need an entry
("HuTao", "hu_tao" and "Hu Tao" are the same).

Matching rules (aliases.rs): a whole name wins, then a name found as whole words ("Raiden Shogun Bikini"), then a
name of five or more letters inside a longer word ("RaidenShogunBikini"), then a part of a roster name ("Miyabi"
for Hoshimi Miyabi) when no other character shares it. Short names like "Ei" only match as a whole word, so "Eight"
and "Eileen" stay unmatched. Everyday words in names ("White", "Bigger") don't count on their own. In "Yixuan on
Lucia" or "Valeriy over Varka" the character after "on", "over" or "as" is the one the mod is for. GameBanana names
missing from a table still match by these rules.

Owned characters (owned.rs, table `owned_characters`) are kept per game. Imports read:
- Genshin: GOOD (Genshin Optimizer, Inventory Kamera, Irminsul), Enka.Network profiles.
- Star Rail: SROD, HSR-Scanner and reliquary_archiver exports (`metadata.trailblazer` picks Stelle or Caelus),
  Fribbels optimizer saves, Enka.Network profiles.
- Zenless: ZOD, Enka.Network profiles.
- Wuthering Waves: Inventory Kamera (resonator ids as keys), wuwatracker pull history.
- HoYoLAB character lists and any other JSON: ids and names under the usual keys (`id`, `avatarId`, `name`,
  `character` ...), and lists of names.
- Plain text: one name per line, or separated by commas.
A format that names its game sends the characters there; otherwise the current game, or the game that matches when
the current one matches nothing.

Official outfits (outfits.rs, `data/characters/outfits.json` and `outfit-hashes.json`, `src/lib/outfits.ts`): a mod
for an alternate outfit only shows while the character wears it, so `ModEntry.outfit` holds the outfit id a mod needs
(null for the usual outfit) and `outfitSet` says the user picked it. The pick is the sidecar's `outfit` ("default" for
the usual one), set with `MetaPatch.outfit` ("" finds it again). Without a pick, the mod's ini hashes decide, then its
names, where an outfit that a name adds with "+" or "&" says nothing; research.md, section 5, has the rules. The UI (screens/library/OutfitTag.tsx): a character with official
outfits has tabs above its mods on its page (`SkinTabs`): Usual outfit first, then one per official outfit, each with its
picture (the wiki's for the outfit's name, through lib/portraits.ts, else the character's) and a count. A mod is under
its outfit's tab, and under Usual outfit when it has none, which includes a mod for the usual look and an outfit
(`skinOf`). Mods for different looks don't take each other's place (`library/bodies.rs`), and a page that has a file for
each look gives one of each at install, or later from the mod's details (`gamebanana.ts` `otherLooks`,
`screens/library/OtherLooks.tsx`). `route.outfit` holds the tab (undefined for the usual one), so Back comes back to it. Left and Right on the tabs,
Q and E anywhere on the page, and the controller's bumpers (a `padtabs` window event App.tsx sends first) switch them.
A "Needs <outfit>" tag in the mod's details and in Browse's details, which opens that tab; an Outfit submenu in the
mod menu and an Outfit field in details; the outfit after the mod's name in the F7 window. Cards carry no outfit tag.

## Mod internals, .gmod and IMM (MODTOOLS)

Rust `ini.rs`:
- Parse 3DMigoto ini syntax leniently: `[Section]`, `key = value`, `;` comments, `namespace = x` at the top,
  `global persist $var = 0` in [Constants], `[Key*]` sections (key, back, type, condition, `$var = 0,1,2`),
  `[TextureOverride*]` / `[ShaderOverride*]` sections with `hash = xxxxxxxx`, `[Resource*]` sections with
  `filename = path` (relative to the ini). Skip inis named `DISABLED*` and anything under a `DISABLED*` folder.
  Handle UTF-8 with or without BOM and UTF-16 LE (some mods ship it); never panic on bad input.
- quick_facts: ini count, has_keys (any Key section with key=), the TextureOverride hashes. Fast.
- inspect: keys with readable labels ("ctrl alt VK_UP" -> "Ctrl+Alt+Up", "no_modifiers x" -> "X", "VK_NUMPAD1" ->
  "Num 1", XB_ buttons -> "Pad A"), vars with current values from d3dx_user.ini and the values the key steps
  through, label guessed from the var name (`swapvar` -> "Swap", "jacket" -> "Jacket") or the key section name
  (`[KeyJacket]` -> "Jacket"), problems (missing Resource files, unreadable inis, no inis), conflicts (other enabled
  mods sharing hashes), readmes (txt/md files under 64 KB in the mod root, first 8 KB).
- d3dx_user.ini read/write per research section 3: keep all other lines exactly; write a backup
  `d3dx_user.ini.gachamod.bak` before gachamod's first write ever (never replaced after); values formatted like 3DMigoto (%.9g: "1", "0.5").
- conflicts: group enabled mods by shared hashes. Ignore hashes that 5 or more enabled mods share (common shared
  buffers, often UI or effects). Include the character when all mods in a group share one.
- lint: problems for every mod, on or off, worst first. Severity says what happens in game:
  - "bad" (Broken): an ini can't be read, the mod has no ini at all (inis that are only turned off don't count), or
    two inis draw the same meshes (at least half of each, two or more in common; with no mesh on either side, most of the
    textures they swap: `library::same_look`) with no `match_priority` and at least one of them without an `if`
    (variants left on together draw over each other). Sections that only set a variable or hide something don't count.
    Also what a part is drawn with isn't in the folder: a Position, Blend or Texcoord buffer, or its index buffer where the ini
    draws the part itself (`drawindexed` with numbers) or the vertices are gone too (`ini::undrawn`). An index buffer missing alone
    beside `drawindexed = auto` or none is how authors hide a part, so that stays a warning.
  - "warn" (Warning): another file that a used `[Resource]` needs is missing (authors often leave lines for textures they
    didn't ship and the mod still shows fine, so it doesn't count on Mods), a missing file named like a remap
    (`*RemapBlend.buf`, made by remap fix scripts for another look of the character; only Genshin's says "or the Raiden boss"), or
    `run = CommandListX` with no such section in the mod, a namespace the mod uses that nothing installed defines
    (`run = CommandList\RabbitFX\Run` with no RabbitFX in Core or Mods: "missing_library"), and a `[ShaderRegex*]`
    with no `.pattern` section that runs CheckTextureOverride itself or in a command list it runs ("global_trigger",
    an FPS cost in every scene; XXMI Launcher asks about these on start), and a character mod that never calls
    ORFix ("missing_orfix", Genshin only: see below).
  - "bad" also: an ini whose `namespace` is one the loader already loads from `Core\<importer>\Libraries`
    (ORFix, RabbitFX, SlotFix): "duplicate_library", fixed by "off".
  - "warn" also: an old copy of an ini that loads beside it ("old_copy", ini/copies.rs, fixed by "copies"). The name has to
    say copy (`BACKUP_*`, `RABBITFXBACKUP_*`, `x - Copy.ini`, `x (2).ini`, `old x.ini`, the same in other languages), the
    file it was made from has to load from the same folder, and the copy may hold nothing of its own: every section
    is in the other file too, four in five word for word, nine in ten hashes. An ini with fewer than five sections has
    to be the same all through. Problems shows all mods with copies in one line with one button and one Undo; Fix all
    leaves them alone. Everything else is checked as if the copies weren't there.
  - What the loader refuses (ini/refused.rs has the loader's rules). "warn": a condition on a variable nothing declares
    ("undeclared", fixed by "declare"), an `if` without `endif` ("open_if", fixed by "endif" where the body's end is plain),
    a second section of one name with another hash or key ("second_section", fixed by "rename"), a key the loader can't
    read ("bad_key"). "bad": the mod names a newer WWMI or EFMI than the installed one, which then leaves it off
    ("old_loader"; "Update XXMI" opens XXMI Launcher, which updates them at start). The three ini repairs are possible fixes.
  - "warn" also: files in Mods that are no mod for the loader (one made for Timbre, Endfield Framework, Better Endfield, ZZAR
    or XXCR, a ReShade preset, a program, Special K textures, only pictures), in the installer's words
    (`install::what_it_is`). Any other mod with no ini is "bad".
  - "info" (Note): an empty ini next to inis that load, an ini over 16 MB gachamod didn't read, a `[Key]` with no
    key line.
  - Not a problem: a missing file whose `[Resource]` nothing names. 3DMigoto loads a resource's file the first time
    a command uses it, so it never loads, and exporters leave these for parts drawn inside another (a dress drawn
    with the body's .ib).
  A problem carries a fix when one is certain: "point" (the same file name is elsewhere in the mod: the one whose
  folder name starts like the wanted folder, the only one, or any when all copies are identical; the `filename =`
  lines change to its path from the ini's folder), "keep" (rename the other overlapping inis DISABLED_<name>) and
  "off" (rename `ini` DISABLED_<name>). The loader and Mods folder come from the game's paths (lint, inspect), else
  from the first folder above the mod with a d3dx.ini.
  lint_fix applies one after taking a backup (backups.rs), so it can be undone.
  "missing_orfix" (a "warn", so it never turns the number on Mods red, and the fold with the warnings in Mods › Problems
  opens by itself when one of them has a fix): a Genshin character mod whose parts set their textures by slot while
  nothing in the mod calls ORFix. Outlines and reflections then draw in the wrong colors (green fur, yellow hair). A
  part is a `[TextureOverride*]` or `[CommandList*]` section that isn't a face (no "face" in the name) and binds `ps-t0`
  and `ps-t1` as resources (`ResourceX`, with or without `ref`, never a shadow). With `ps-t2` bound too it needs
  ORFix (normal map, diffuse, light map); with only the first two it needs NNFix (no normal map), but only when the
  mod has a character (weapons and items are never judged by two slots). A call is a `run` line (cut at the first `;`)
  naming a command list under `global\ORFix`, or any use of the GIMI API (`CommandList\GIMI\...`, which runs ORFix
  itself); words in comments, file names and variable names don't count. Gates, cheapest first: the game is Genshin
  (`LintCtx` knows it from the game id), the loader has the ORFix library in `Core\<importer>\Libraries`, the mod
  isn't in the loader's Core folder and has no ini that is a library (`namespace = global\...`) or couldn't be read,
  nothing in any ini of the mod calls ORFix, and at least one part needs it. Mod-wide on purpose: a face or a dress with
  no normal map leaves the call out, so one call anywhere means the author handled it. One problem per mod naming the
  inis and parts, and the fix is of kind "orfix" (`inis`: every ini with a part that needs it).
  `apply_fix` reads the mod again with the same detection (`orfix_parts`, shared with lint), and puts
  `run = CommandList\global\ORFix\ORFix` (or `\NNFix`) on a new line right after the last texture binding of each group
  of bindings in a part (a part with `if`/`else` branches gets one per branch), indented like that binding. Line
  endings, encoding and every other line stay as they were (a file gachamod can't write back exactly is refused),
  each ini is written through a temporary file, and a failed write puts the earlier ones back. One backup of the
  changed inis comes first, so Undo works like for "point" and "off". A second run finds the call there and says the
  mod changed. "Fix all" includes it.
- hash_lookup: which mods (on or off) mention a hash, any case, with or without 0x.
`merged.rs`: mods made by GIMI's merge script (`genshin_merge_mods.py`): an ini (any name, `-n` renames it) whose
first line is `; Merged Mod: <ini>, <ini>...` in swap order, or whose footer names the "mod merger script" (then the
`[Resource<name>.<n>]` folders give the variants). Each listed ini is found as `DISABLED<name>.ini` (or live, `-s`).
inspect sets `merged` (variants named after their folder, the folder path or ini name when two match) and
`VarInfo.names` on the swap var ("1" -> "Raiden Kimono"). merged_split makes each variant folder a mod of its own:
the variant the swap value shows gets its ini name back and the mod's sidecar (same id), the others get new
sidecars and stay off (`DISABLED...ini`), the merged ini and the old sidecar go; character from the sidecar, else
from the ini name. Files a `-c` merge kept only in another variant's folder are copied in (`copyFiles`,
`copyBytes`). Refused, with the reason in `blocked`: a listed ini is gone, a variant sits in the main folder or
shares a folder, an ini that isn't part of the merge, a shared file whose kept copy is gone. One backup (mod id
`<id>-split`) undoes it; rescan after.
`pack.rs` (.gmod): a zip (deflate, level 6; zip64 on) with `gachamod.json` (Manifest) first. Format 2 holds
`games: [{game, mods, profiles}]`; format 1 (`game`, `mods`, `profile`) is still read. Each PackedMod carries its
sidecar (name, character, tags, notes, GameBanana source), rel_path without `DISABLED`, on or off, picked option
values, key changes (keys::shared_changes: rebinds, keys turned off, "only while on screen"), its ini paths and size.
A mod whose files go in sits under `mods/<n>/`, its inis without the gates of in-game switching (live::plain); one with
an empty `dir` is only a link, and then its parts (on or off) and a small copy of the player's own picture go along.
- Scopes (ExportRequest.scope): `mods` (a selection), `profile` (one profile, its mods all on), `game` (every mod and
  profile of a game; the active profile uses the current on/off states), `all` (every set-up game with mods).
- Files (ExportRequest.files): `links` (no mod files: a library is a few KB, small enough for any chat app),
  `unlinked` (links, plus the files of mods without a GameBanana link), `files` (every mod's files, for a backup; the
  default when empty, for older callers). pack_plan counts mods, links and sizes first and suggests `unlinked` when
    those files fit in 20 MB, else `links`. Local profile banners and icon pictures up to 2 MB go under `media/`. A
  profile's hotkey goes only with `game` and `all`.
- Left out on request: `only` (on or off), `leave` (mods by id, "Choose mods"), `skipProfiles`, `skipNotes` (notes, tags
  and favourite marks: private, so the window starts with them out).
- Import: validate the manifest (an unknown higher format is an error with a clear message), skip games that aren't
  set up (the window says so; the import fails only when none is), refuse entries that escape their folder
  (archive::safe_relative). Mods with files: extract to staging, move into Mods at rel_path, always off (" (2)" for
  keep_both; replace sends the old folder to the trash with reason "replaced" and keeps this PC's id), register, stash
  vars. `into` says where the mods go: `file` (the file's profiles, made new), `new` (one called `name`), `profile` (`id`,
  one that is here) or `none`. An import never changes what is on here by itself: a profile is switched to only with
  `switch` (the window's own switch, on by itself only where nothing is on), or it is the one in use that was picked.
  Otherwise the result has what to offer: `offer` (that profile's id) or `on` (new mods that were on there).
  A picked profile gets them through profiles::put_in: on as they were at the sender, its other mods left alone but for
  the ones the one-skin rule turns off (`go_off`; the setting `<game>.oneSkin` counts). `pack_goes_off` tells the window
  which those are before: the file's own inis are read for it, a linked mod counts for its whole character (`upTo`). A
  setup carries the picked profile and the ids of the character's other mods that came along (`profile`, `beside`), so a
  download that lands later, also after a restart, does the same (`profiles::arrived`); one whose profile is deleted by
  then comes in off. Opened again while the downloads wait, the last choice counts (Queue::add). `pack_undo` takes back
  everything one import did: queued downloads, mods, replaced copies, made profiles, the picked one's list, the switch.
  A replaced mod stays on or off as it was. Link
  mods: one QueueRequest per GameBanana file (mods from one archive share it) carrying ModSetup rows in
  InstallMeta.setups; the command resolves them with Mod/Multi (pack::resolve: the shared file while GameBanana has
  it, else the newest; notes for files or mods that are gone) and adds them to the queue. install::place matches each
  setup to an archive candidate by its parts' names, then by variant key, then by ini paths, then one to one, and sets
  name, folder, sidecar, parts, picture, key changes and option values like the sender had them. The profile in use when
  it lands says whether it goes on, and the window leaves it so (`asSent` in the runner's toast). Existing
  mods match by sidecar id, else by file, else by GameBanana mod (unless the variants differ). Profiles are made with
  profiles::restore, rows pointing at mods still downloading by their pre-assigned ids; the one in use when the file was
  made is the one to switch to. One of the same name with the same mods on is used again, and a new PC's untouched "Default"
  makes room for a whole library's. Cancel (pack_stop) leaves no file, or the mods that are in, whole. Emit progress by
  bytes. A plain
  .zip/.7z of mods is not a .gmod; that goes through ONLINE's install_local.
`pack/folders.rs`: a pack for anybody (ExportRequest.files "zip" or "folder", `to`: the manager, empty for any). One game's picked mods in
`<character folder>/<mod>/files`, named by data/folders/<manager>.json, without a manager after gachamod's own characters (nobody's in
`Other`). pack_folders (plan_folders) lists the folders before: `sure` is false when the manager's list has nobody like it, and the
folder keeps gachamod's name. Two of one name for one character: " (2)". Files: mod_files without what is gachamod's, the author's
picture back where the player put another, inis through live::plain. `<title> (mods and authors).txt` at the top names each mod, its
character, author and page. `left`: mods that stay out ("goes", see placed.rs; "code" for a manager that shows only `.pak` mods). A file
or folder that is there is never written over (" (2)"), a folder isn't made inside a game's Mods, and Cancel leaves nothing.
Back: install::parts asks `folders::apart` for every file of this PC. With the text each listed folder is one mod with its name,
character and page. Without it, folders by character count when one character has several mods beside another's, or when a manager's own
folder or files are there; every folder below a character's is a mod, and folders with inis inside that one are its parts.
`imm.rs`: detect IMM's config folder (%LOCALAPPDATA%\Integrated Mod Manager (IMM)), map its game codes (WW, ZZ, GI,
SR, EF) to ours, count mods in IMM's two managed folders inside each game's Mods; takeover moves them to
`Mods/<Category>/<mod>` (the first path part of IMM's `data` key; it becomes the sidecar's character only when it
names a roster character, so "Uncategorized" or "UI" don't), DISABLED prefix for mods from the DISABLED store, writes
sidecars from IMM's `data[...]` (`source` GameBanana URL -> mod id, `tags`, `note`, `installedAt` or `addedAt` ->
installed time, `updatedAt` -> `remoteUpdated`; ms or s by size), moves saved vars (ini::move_user_vars), removes
IMM's now-empty folders, rescans. IMM's own folders are never mods: restore points (`<store>\RESTORE\RESTORE-<date>`,
also `DISABLED_RESTORE`) and `IGNORE` stay where they are (the result's notes say how many restore points were left),
and `<links>\.USER_PREFS\<Category>\<mod>.ini` (the values IMM sets at load) is read, its values plus
`data[...].vars[<ini>][<var>].pref` written for the moved mods where d3dx_user.ini has none (kept values for mods
that are off), then sent to the Recycle Bin. Each IMM preset becomes a profile (" (IMM)" on a name clash) with its
mods on and the other moved mods off, and its hotkey when hotkeys::normalize takes it and no profile of the game
has it. IMM's `<mod>\DISABLED_IMM_INI_BACKUP\default\...` copies go to originals::adopt, so "Put back original
files" undoes IMM's key edits too (only put back uses them). Refuse while IMM runs ("integrated-mod-manager.exe").
A mod is on when a link in IMM's links folder points at it or at a folder above it, whatever the link is called. A
name already taken in Mods, on or off (`Bunny` against `DISABLED Bunny`), gets " (2)". Each link is removed just
before its mod moves and made again when the move fails; links to folders outside IMM's store stay, so those mods
keep loading, and the notes say so. A preset notes how many of its mods weren't found, and one with none of them here
is skipped.
`nrmm.rs` ("Moving from No Reload Mod Manager"): `nrmm_detect` lists each game whose Mods folder has `_MANAGED_`
(groups, mods, how many show) and whether NRMM's settings file is there (%APPDATA%\com.aglg\No Reload Mod
Manager\shared_preferences.json). `nrmm_takeover` refuses while No_Reload_Mod_Manager.exe or the game runs, then for
each mod: writes each ini back from its `.ini_managed_backup` (gates, `;-;` marks, `match_priority` and
`allow_duplicate_hash` gone), keeps the user's NRMM key choices as gachamod's key changes (a rebind keeps the author's
line above it, a `;+;` key becomes "turned this key off"; originals.rs keeps the author's copy), gives a renamed
namespace (`name_1`) its own name back unless another moved mod has it, moves the mod to `Mods/<Character>/<modname>`
(the group's `groupname` matched to the roster; " (2)" when the name is taken; DISABLED unless it is its group's
active slot), moves saved values to the new path and namespace, and writes a sidecar with the name, `modlink`
(GameBanana id), `icon.png` and favourite. A mod with a gated ini and no copy stays where it is, with a note, and then
NRMM's folders stay too. NRMM's files (the inis as it left them, its copies, `modname` and the like, and the rest of
`_MANAGED_`) go to `<data>/trash/nrmm/<game>~<time>`. Returns an ImportResult; rescans.

`pack/code.rs` (share codes): the same list of links as one line, `GM1-` + base64 (no padding) of its zlib. No files or
pictures, notes left out, options and key changes in. `pack_code_make { req, copy }` returns `{ code, mods, unlinked,
unlinkedNames, profiles }`. `pack_code_open { text }` reads the clipboard when `text` is null and returns the path of a .gmod file made
in `cache/packs/codes`, which opens with `open-pack` like any other. Buttons: `screens/modtools/shareCode.ts`.

### Moving from other managers (migrate.rs)

Switching from another manager is one click and loses nothing. managers.rs already reads what other managers leave in
each mod folder; migrate.rs covers the rest: mods they keep outside Mods (gachamod only sees the ones turned on),
their presets, and details kept in their own databases.

`detect(game, picked)` reads only (SQLite files open read-only) and lists each manager found: name, settings file,
its own folder, mods gachamod already sees (`inside`), mods outside Mods it can't see (`outside`) with the disk space
a copy takes, presets, whether it is open, and `details`: its mods in Mods it knows a name, character, author or page of
that gachamod doesn't, counted only when it has nothing else to bring in. `picked` is a folder or file the user chose, for programs with no fixed
place. `import(game, manager, {mode, picked})` refuses while that manager or the game runs, then:
1. Places the outside mods in Mods at their path inside the manager's folder (`<Character>/<mod>` for managers that
   sort by character), turned off unless the manager had them on, " (2)" on a name clash. A mod that is here already
   stays out (`migrate/same.rs` compares what is in both, whatever a manager did around it): presets and details mean the
   one here, which gets what it lacks, its picture too. Another version of one that is here gets the manager's name
   behind its own ("Maid (Peaky Mod Manager)"). One that ran in the manager's own 3DMigoto (d3dxSkinManage, ACGCAG)
   comes in off when a mod that is on changes the same parts. A folder beside them that
   holds no mod but files their inis load (`..\Shared\body.dds`) is copied along, in a move too; Undo takes the copy
   away again.
2. Rescans. New folders are adopted with what other managers left in them (managers.rs).
3. Fills names, notes, tags, GameBanana links and favourites the manager kept elsewhere, only where the sidecar has
   nothing (or just the folder name). Option values JASM kept for mods that are off become their kept values. A mod
   with its variants in folders of their own that comes in here is one mod with parts (rule 5 of "Finding mods", or an
   empty `.gachamod.json` that the scan fills in, for a manager with no file in the folder). Variants that lie in Mods
   as mods of their own each get the details, only the first the name and the page: an update is offered once.
   The roster's offer to fill gaps (`managers::import`) does the same for variants found before rule 5.
4. Turns off mods the manager had off without renaming them (GB Mod Manager).
5. Makes a profile from each preset with exactly its mods on (and its option values, from JASM). A name already taken
   gets " (<Manager>)". A preset whose mods are all missing is skipped with a note. Profiles come in the manager's
   order (JASM's `Index`, file order for Peaky and WuWa Mod Manager), and the message names each one as it was made.
   A preset only says a mod was on. In a mod whose variants are folders of their own, the ones that are off (a DISABLED
   folder, inis turned off, Hestia's box) stay off in the profile (`on_in_preset`). With every variant off by its inis
   the whole mod is off now, and the preset turns it on.
   Presets name a mod by the manager's id, a path or a folder name, and `Resolver` finds the folder also when it is
   around the mods gachamod lists (a mod with variants) and when it was turned on or off since. An option value goes to
   the variant whose folder it names. A name is the manager's own mod first. A folder at the top of Mods named like a
   character holds that character's mods, so it is never taken for one mod, except by WZMM, which sees it as one.
   A preset's mod that isn't on this PC but has a GameBanana link (IMM's `source`, JASM's `SourceUrl`) gets a new id
   in the profile, and the result's `downloads` has a queue request for it with that id as its setup's sidecar id.
   Nothing downloads until the user clicks "Download them" in the toast (`migrate_download`, which runs
   `pack::resolve` for the file ids and queues them); the installed mod then lands in its profiles.

Before copying, `import` checks the free space on the drive with Mods: the copies plus 5% and 256 MB must fit, else it
refuses with "Not enough free space" (and a View storage button). Setting `migrate.done` records, per game and
manager, the profile made from each preset and the library id of each copy; `detect` and `import` leave those out
while the profile or copy still exists, so a second Bring in (or the first start after Settings > Mods did one) makes
nothing twice. imm.rs's move records its profiles there too, and `undo` forgets what it took back.

`mode` is "copy" (default) or "move". Copy leaves the manager working: its links in Mods stay and are adopted (the
files stay in its folder; turning one off in gachamod renames the link), and only the mods it has off are copied in,
so the UI shows the disk cost first. Move is for leaving the other manager for good: each link is removed (only the
link, never what it points to) and the real folder moves into its place, and the off mods move in too. Copies a
manager made itself (GIMM, HoyoModManagerGo) are already real folders; their library copies stay where they are.

Settings (`migrate/settings.rs`): what the player changed in the manager and gachamod has a place for comes along in the
same click. `detect` lists it in `settings` (only what would change something: a value the player has set here, or one an
earlier import settled, isn't there), `args` has launch arguments, which come only with `MigrateOptions::args` (a tick on
the page), and `left` names what the player has in there that stays behind. Places: `ui.lang` (from the next start),
`ui.nsfw` (only "hide"), `<game>.autoReload`, `mods.enableNew`, `<game>.oneSkin`, `<game>.epicVia`, `characters.hidden`,
`creators` (favourites), launch arguments (XXMI's `launch_options` when the game goes through XXMI, else `<game>.launch`),
ReShade presets and `OptiScaler.ini` in `<data>/graphics/<game>`, a preset's description and keys on its profile. The zoom
and the light or dark choice are the window's own (localStorage): they go through `undo.settings.window`, and
`lib/bringSettings.ts` takes the ones the window has nothing for. Undo puts back the text each setting had; one the player
changed since keeps their change without what was added, and a preset file they changed stays. A network path in a
manager's file is never looked at. docs/managers.md has what comes from each manager. Aurora's and Silverium's game folder
is one more place games.rs looks in for a game it didn't find (`migrate::game_folders`).

The result has the new mod ids, the profile names, notes and `undo`. `undo` deletes the profiles, puts details, on/off
states and kept option values back, sends copies to the app's trash, and moves moved folders back where they came from
with a link in their place again. States go back as they were (`library::apply_states`), not through the switch that
turns a character's other mods off. Bring in also records the undo in the Undo history (Ctrl+Z), so it works after the
message closes.
Moving from IMM or NRMM has no undo; its message has a button that opens the Mods folder.

What is read, per manager:
- JASM and JASM+: `%LOCALAPPDATA%\JASM\ApplicationData_<Genshin|Honkai|WuWa|ZZZ|Endfield>` (old Genshin:
  `ApplicationData`), `LocalSettings.json` (`ModManagerOptions`, JSON in a string, `ModsFolderPath`), presets
  `Presets\<name>.json` (`Mods: [{ModId, FullPath, Preferences}]`; ModId is the `Id` in the mod's
  `.JASM_ModConfig.json`, FullPath the fallback), and each mod's `Preferences` (`"<ini>\<var>": "<value>"`).
- XX Mod Manager: `%APPDATA%\xx-mod-manager\config.json` (`modSourcePath`, `modTargetPath` = Mods, `presetPath`);
  presets `{name, modIds}` where ids are the `id` in each mod's mod.json (or folder names), older ones an array. A
  second setup (another game) is `config\<name>\config.json` beside it. A preset is named after its file, and one with
  `useExperimentalFeature` takes in the mods of the presets in `experimentalFeatureConfig.inheritPresets` (ids).
- ZZZ ModManager: settings sit in localStorage, so its folder is found from its links in Mods; presets
  `<Mods>\..\presets\<name>.json` (arrays of folder names).
- Peaky Mod Manager: `%APPDATA%\peakymodmanager-v3\config.json` (`libraryPath`, `targetPath`); presets from its newest
  `<library>\Presets_Backup_<date>.json` (`{name: [folder names]}`), since the live ones are in localStorage.
- In `migrate/stores.rs`, each written against the manager's code:
  - WZMM: `%APPDATA%\wzmm` `settings.json` (`xxmiPath`), `modmeta.json` and `dowlinks.json` (details by folder name), groups
    `groups\<id>.json` (`{name, mods}`); off mods in `<ZZMI>\dismods`. A version in `modvars` that isn't the one in use
    comes in off as "<mod> (<version>)", a version with several looks of which some are in use comes whole.
  - GIMM: `%APPDATA%\gimm\config.json` (`modFolder`, `gimiFolder`); a mod is on when the folder with its inis is in Mods.
  - HoyoModManagerGo: `%LOCALAPPDATA%\HoyoModManagerGo\cache\hmm.db` (`mod`, `tag`, `playlist`, `playlist_mod_cross_ref`), the
    store root from `root_mod_dir` in its rosedb files (`wal_records`), else `cache\mods`. In
    `<root>\<Genshin|StarRail|ZZZ|WuWa>\<character>\<folder>` the first thing that isn't `keymaps`, `textures` or `config`
    is the mod, packed or a folder; copies in Mods as `<id>_<folder>`.
  - Integrated Mod Manager by uyujkk: `beta-shell.json` and `config.ini` beside its program. An outfit is a preset of one
    character, so its profile keeps the mods of the others that are on.
  - d3dxSkinManage-Plus: `config\games.json`, `data\mod_index.db` and `data\presets.json`. Off mods are unpacked from their
    containers, with the inis the player changed there laid over (`Outside::over`).
  - FlairX Mod Manager: `Settings\` in its program folder; the mods in its own XXMI copy come in like a loader's.
- Hestia (`migrate/hestia.rs`): `Mods_Archived` beside Mods comes in off, and each profile in `Mods_Profiles` becomes a profile here,
  its mods copied unless the same one is in Mods or in a profile before it (by Hestia's id, file names and sizes). A packed one
  shows its name and size, and is unpacked beside Mods for the import (`open_packed`).
- GMM: `%APPDATA%\GenshinModManager\app_data*.sqlite` whose `settings.mods_folder_path` is this Mods folder; `assets`
  (name, description, author, category_tag by `folder_name`; `entities` for its character), `presets` and
  `preset_assets` (`is_enabled`).
- SkinSelectImpact: a portable folder with `Data\App_Settings.json` (`<GS|SR|WW|ZZ|AE>_Mods_Path`), found where the
  user picked or one level under Desktop, Downloads, Documents, `%LOCALAPPDATA%` and the game's folders (two levels
  when the folder name has "skin"). Presets in `Data\<prefix>_Presets.json`: `[{Name, Mods: ["<character>/<mod>"]}]`
  under `Mods\SkinSelectImpact` (8.2, read from its program file); items with `FolderName` and `SubFolderName` are
  understood too.
- EMMM: `%APPDATA%\com.reynalivan.emmm\app.db` (`games.mods_path`, `collections`, `collection_mods`: `mod_path`, or where
  `mods.folder_path` says `mod_id` is now). Left out: the hidden draft of each game
  (`collection_runtime_state.draft_collection_id`) and objects a collection has off (`collection_objects`).
- Fairy's Secret Folder: its Settings > Backup file, picked by the user or the newest `zzz_mod_hub_backup_*.json` in the
  usual places whose `keys.mods_path` is this Mods folder (`keys.mod_profiles`: JSON text of
  `[{name, description, tab, enabledModRelativePaths}]`, paths from `Mods\<tab's folder>`; `keys.favoriteMods`).
- WuWa Mod Manager: `<Mods>\presets.json` (`{presets: {id: {name, enabled_mods}}}`, ids from each mod.json).
- GB Mod Manager: `%USERPROFILE%\.gb-mod-manager\store.json` (`mods: {id, name, gameId, gbId, installPath, enabled}`; `id` is
  the mod's on GameBanana, `gbId` only there when set by hand). Mods an older version kept for all games in
  `%APPDATA%\GB Mod Manager\mods` come in for their own game.
- Integrated Mod Manager: presets in `config<CODE>.json` (`[{name, data: ["Character\\Mod"], hotkey}]`), found before and
  after imm.rs moves its mods, and `<Mods>\Presets\<name>.txt` (one `Character\Mod` a line), which IMM's own
  uninstall leaves when it puts the mods back in Mods. Its `data` gives each mod's GameBanana link, tags and note; its
  tags `fav` and `nsfw` are the favourite and adult marks. With a "Source Dir" of the player's own (`custom`,
  `sourceDir`) its store is outside Mods: those mods come in here, as copies.
  This row shows only when IMM has no mods left to move; otherwise imm.rs's move makes the profiles. IMM 1.x's
  folders ("DISABLED (Managed by IMM)", "Mods (Managed by IMM)") move like the current ones.
- Any other link in Mods to a folder outside it: that folder is offered as "Another mod manager", all such folders in
  one row. A lone link to a folder of several mods is the
  player's own and is left alone, and a drive, a folder holding Mods, Downloads, Documents and the like are never
  taken for a library: what else sits there can be another game's mods, or Mods itself.
- No manager (`migrate/loaders.rs`): a folder with a d3dx.ini and Mods (or the folder its `include_recursive` names), and a
  Mods folder without a loader that its name or the folder around it gives to a game. Each is an entry of its own, named
  after the end of its path ("Desktop\GIMI"), with `folder` set. Looked for where Windows says a loader ran, at open
  ones, shortcuts on the desktop and in the Start menu, beside the games' programs, then three folders down in Desktop,
  Downloads, Documents and `Games`, and two on each built-in disk: 1.5 seconds in all, one look for every game. A folder the player picks counts wherever it is. The game
  is the d3dx.ini's `target` (one nobody knows: not offered), else the game it lies in, else the importer in the
  folder's name. Left out: XXMI's importers, gachamod's own folders, what another reader has, shared files
  (`BufferValues`), examples, No Reload Mod Manager's rewritten mods, and mods that are in Mods or an earlier folder.
  Always copies. The values in its d3dx_user.ini come along, for the mods that are on too. A note says when its loader is
  open, or starts with the game (d3d11.dll beside the game's exe). `detect` finds these also for a game whose loader
  gachamod can still install, so the first start shows them before it.
- A mod whose variants are folders of their own is one mod when the manager's layout says so: the folders right in
  `disabledMods`, `Mods Disabled` and `Disabled_Mods`, two levels down in Mod 管家's repositories and IMM's Source Dir, and
  as deep as its links point for a manager gachamod doesn't know (`outside_at`).
- Mods a manager's folder holds that are in Mods already (its folder is Mods, or one above it) count as inside. A link
  to a folder of several mods goes once when moving, and each mod moves to where it showed.
- In `migrate/readers.rs`:
  - ModDeck: `%APPDATA%\ModDeck` (portable `ModDeck-data`), `settings.json` (`games.<id>.modsPath`), roster schemes
    `presets\<id>\roster-presets.json`, variant presets `presets\<id>\<character>\<mod>.json` (their values go in
    the profile). A scheme sets only the characters it names, so its profile also keeps the mods on now elsewhere.
  - Eous Modify: `%APPDATA%\com.eousmodify.modmanager\eous-modify.db` (`mods`: name, author, agent as the
    character; a group's name becomes a tag).
  - Mod 管家: `%USERPROFILE%\.mod-manager\config.json` (per game `mods_dir`, repository folders `libraries` and
    `libs_abs`, copied in off, `char_overrides`, `pinned_mods` as favourites) and `presets.json`.
  - Nahida Desktop: `%USERPROFILE%\.nahida-desktop\data.db` (`game_paths`, `mod_presets`, `mod_preset_items`).
  - d3dxSkinManage (portable, found like SkinSelectImpact): each user `home\<user>` whose `configuration` or
    `work\d3dx.ini` names the game; `modsIndex\*.json` gives name, character (`object`), author, notes, tags,
    NSFW (grading R or X); loaded mods `work\Mods\<SHA>` come in on, the rest off, unpacked from
    `resources\mods\<SHA>` when there is no folder; `resources\preview\<SHA>.*` becomes the preview.
  - ACGCAG (Genshin, portable): `acgcag_mods\<id>\<id>.json`; installed mods (`3dmigoto\Mods\<id>`) on, the rest
    unpacked from their archives, off, with the GameBanana link.
  - Folders of off mods beside Mods: `disabledMods` and `brokenMods` (Simple ModSwapper, with `mod_presets.json` and
    `modswapper.json`), `Disabled_Mods` (EFMI Mod Manager, with `mod_manager_config.json`), `Mods Disabled` (Modmanager, which
    keeps every mod there: one that is in Mods too is on).
  A packed mod is unpacked into place (its archive stays), and a picture a manager keeps outside the mod is copied in
  as `preview.<ext>` when the mod has none. One the player picked (`Source::pictures`) goes in front of the mod's own, which
  Undo puts back. A reader's character goes on a mod with no character yet (roster match).

A new manager is a reader function added to `READERS` in migrate.rs, written against the manager's code, with a fake library in
`fixtures/managers.rs`, a test in `migrate/fixture_tests.rs` and one with files in the manager's exact shape in
`migrate/store_tests.rs`. docs/managers.md lists every manager known, what it keeps where, what it was compared with and what
stays behind.

In a sandbox copy (sandbox.rs), %APPDATA%, %LOCALAPPDATA% and %USERPROFILE% are the sandbox's stand-ins
(`migrate::profile_dir`, used by imm.rs and nrmm.rs too), so detection never reads the real ones.

Keys, `keys.rs` (KEYBINDS; tests in `keys/tests.rs`). Every edit changes the ini in place: comments, order, line
endings, BOM and encoding (UTF-8, UTF-16, other bytes) stay as they were, takes a `backups::take` first and returns
the Backup for Undo. Each change leaves a `; gachamod ...` comment line, so "put back" works from the file alone.
Before the first write to an ini, `originals.rs` keeps the author's copy in `<data>/originals/<game>/<mod id>/` with
a fingerprint of every version gachamod writes after it. When an edit leaves an ini with none of gachamod's markers
and the file is still one gachamod wrote, the kept copy is written instead, byte for byte. A file that was updated or
edited by hand since isn't rolled back: its markers come out and the rest stays, and the next write keeps a new copy.
- list: every `[Key*]` section with its `key =` and `back =` lines, readable labels, the author's condition, the
  author's line where gachamod changed it, and the mod's on-screen state: `own` (the mod gates its keys itself),
  `on`, `partial`, `off`, `cant` (nothing found that draws), `global` (no TextureOverride: UI mods), `none`.
- rebind: a binding the user pressed ("ctrl VK_F6", "XB_LEFT_SHOULDER XB_A") written in the line's own style: its
  `no_` guards (minus modifiers now held) and modifier spelling. Refuses F10. Rebinding back to the original drops the
  marker. set_off comments a section's key lines out; put_back takes every change out of a mod (keys, keys turned
  off, the on-screen check) using the kept copies.
- on_screen: sets `$gachamod_onscreen = 1` in the sections that draw the character, `post $gachamod_onscreen = 0` in
  [Present], `global $gachamod_onscreen = 0` in [Constants], and `condition = $gachamod_onscreen == 1` (or
  `(old) && ...`) on key sections that have no on-screen check. Draw sections, best first: ones that already set an
  on-screen variable named like one (`active`, `onscreen`, `visible`, `..detected`; not `$detectskyward`, `$attack`,
  `$position` or gachamod's own flag), Position/Blend with vb or draw, vb or draw, ib or drawindexed, counting what
  the command lists they run do; never texture-only or `override_*`. When some candidates are named after one of the
  game's characters (aliases table, words of four letters or more), the rest (weapons, props) are dropped. A key ini
  that draws nothing uses another ini's flag through its namespace (`$\Ns\gachamod_onscreen`).
  An on-screen check the author already has is a variable set to 1 in an override (or by another ini through its
  namespace) and reset to 0 in [Present] or a command list it runs; keys that need a variable only gated keys set
  (`$menu` opened by a gated `[KeyMenu]`) count too. Those mods are left alone. Off takes everything out again.
  The in-game menu gates the same condition line, before or after this. Each takes out only its own `&& gate`
  (keys::peel_gate) and finds the line past the other's markers; live::unwrap also mends keys older versions left
  with two condition lines or an old group's gate.
  on_screen_all does it for every mod of a game, one backup each; after_install does it for new installs when the
  setting `keys.onScreenOnInstall` is "1" (one call at the end of install.rs's place_inner). on_screen_mods lists
  the mods (on and off) that have gachamod's check, so it can come out of one mod whose toggles stop working.
- clashes: key lines of enabled mods that one press fires together (same keys, guards that allow both). A pair counts
  when either side works off screen, or both are for the same character.
- outline: override section names with up to 6 telling lines each, for the AI helper; on_screen takes the sections
  it picks as `draw`.

UI:
- `ui/KeyEditor.tsx` (in the mod drawer, above the options): the keys as rows (what it does, from the GameBanana
  description when one of its keys matches, else the section name), each key a chip: click, Enter or A, then press
  the new keys, mouse button or controller buttons (Esc or B alone cancels). A toggle per key turns it off; "Toggles
  only while on screen" and "Put back original files" act on the whole mod. Each change records Undo with its backup. The
  Mods menu and bulk bar also have "Toggles only while on screen" for the selected mods with toggles (`keysOnlyOnScreen`).
- `screens/modtools/ModInsides.tsx`: sections "Options" (each persist var as a Segmented or Select over its values, shown by `names`
  when given ("Raiden Kimono", not "2"), current value selected; a merged mod adds "Split into separate mods" with
  Undo, saying what copying shared files costs, or the `blocked` reason,
  change calls modtools.setVar; when the game runs show a note and disable), "Problems", "Conflicts" (with "Keep this
  one" that turns the others off through library.setEnabled), "Readme" (collapsible, monospace).
- `screens/modtools/ModtoolsOverlays.tsx`: listens to onApp: `open-pack` -> PackImport dialog (preview list with
  checkboxes and GameBanana pictures for link rows, badges Download / No link / Off / In library, games that aren't
  set up listed and left out, existing-mod handling Segmented: Skip / Replace / Keep both, "Use its profile" or "Add
  its N profiles" toggle, progress bar from packs.onProgress, result toast with "Show downloads" when it queued
  any, else Undo where possible); `export-mods` / `export-profile` / `export-pack` -> PackExport dialog ("Share ...":
  "Share as" .gmod file, ZIP or Folder (the last two for one game: PackFolders.tsx with "Made for" and the folders),
  packs.plan, title (follows the choices until typed in), "Which mods" Segmented All / On / Off when the mods are a
  mix (not for a profile; `only` in the request), "Include profiles" toggle for a library (`skipProfiles`), what goes
  in the file as a Segmented (Links only / Links + mods without one / Every mod's files) with a size estimate,
  include options and key changes toggle, "Copy links" for pasting in a chat, Save as
  via `dialogs.saveFile`, then a toast with "Show in folder").
- `screens/modtools/ToolsPanels.tsx` panels for Settings: HashLookupPanel (a field and results), PacksPanel (Share this game's library, Share
  every game when more than one has mods, Import a .gmod), MovePanel ("Mods from other managers", at the top of Settings > Mods,
  section "others": a row per manager with mods for the current game. IMM and No Reload Mod Manager get "Move mods"
  with a Confirm, since they move folders; the rest from migrate.detect get "Bring in" (copy, one click, Undo in the
  toast) and "Move instead" with a Confirm when they keep mods outside Mods; a manager that is open shows "Check
  again"; "Choose a folder" and "Choose a backup file" pass `picked` for SkinSelectImpact and Fairy's Secret Folder).
  The first start (`screens/first/run.ts`) brings all of them in with its one press: `lib/bringIn.ts` finds every manager with mods, presets or
  details for each game that has a Mods folder (`findAll`) and brings them in one after another (`bringInAll`): IMM and No
  Reload Mod Manager move, the rest copy. One Undo history entry takes the copies and profiles back
  (`recordBringIn`); the first start's last step has "Take them back out" for it. Settings' panel has the same at its top when there
  is more than one manager or one for another game ("Every manager and game at once", "Bring in everything"), with a
  Confirm first when IMM or No Reload Mod Manager would move mods (Undo can't move those back), and a toast with Undo.
- Demo handlers with believable data for every command.

## Downloads and Browse (ONLINE)

`lib/gamebanana.ts` (TypeScript, fetch, real API in demo and app; research section 2):
- `gameInfo(gbId)`: name, icon, banner (cache in sessionStorage).
- `listMods({ gbGameId, page, perPage<=50, sort, categoryId?, search? })` -> `{ items: GbCard[], total, complete }`
  using Mod/Index (sort keys: newest, updated, downloads, likes, views) or Util/Search/Results for text (15 per page).
  With Relevance, Browse asks for the pages a search starts with (up to 4) at once and shows them together, the mods that have every typed word first
  (`wordsFirst`: in the name, then with character and creator counted in).
  That search ignores who made a mod, so Browse first lists `modsByNamedCreator`: mods by a member named like the
  text (exactly) or like one of its words (close, see `nameClose`), matched against the other words. When no member
  fits and no mod on the plain search's first page has every word (GameBanana drops words it can't place), it reads
  up to 8 pages of a search for the other words for mods by a close name ("burnice haezeker" finds Burnice mods by
  "Haezeker_").
- `modPage(id)` -> GbMod (name, description HTML, summary, images at sizes, files with download URL, md5, size,
  added time, download count, analysis warnings, submitter with avatar, category and super category with ids,
  content ratings, initial visibility, likes, views, version, date added/updated, updates count).
- `modUpdates(id)` changelog; `characterList(game)` from `Mod/Categories?_idCategoryRow=<gbCharacterCategory>`
  (name, id, icon), cached 1 day in localStorage; `categories(game)` root categories.
- `checkUpdates(mods: ModEntry[])` -> ids of library mods whose GameBanana mod has a non-archived file added after
  `source.remoteUpdated` (or after installedAt when that is empty), using Mod/Multi in batches of 50 with
  `_csvProperties=_idRow,_tsDateUpdated,_aFiles`; cache 1 hour.
- `queueModFile(game, mod: GbMod, file, replaces?)` -> builds a QueueRequest (meta with name, character from the
  category when it is a character category, source, version, nsfw from content ratings or visibility, preview URL of
  the first image) and calls queue.add. `parseGbLink(url)` -> `{ modId, fileId? }` for gamebanana.com/mods/<id>,
  /dl/<fileId>, /mmdl/<fileId>,Mod,<modId>, and `gachamod:<same>` links.
- Sanitise description HTML before rendering: allow p, br, b, strong, i, em, u, s, a (https only, opens with
  shell.openUrl), img (https only), ul, ol, li, h1-h4, blockquote, span, div, hr, table bits, iframe only for YouTube
  (convert to a thumbnail link). Strip everything else and all on* attributes and styles.
Rust: `install.rs` (stage with archive::extract into `<data>/staging/<id>`, then unpack archives inside it that
aren't inside a mod folder, up to 5 levels in all and 400 inner archives (a dropped folder gets the same); find_roots
per "Finding mods" over the staging folder. A bundle installs each mod on its own without asking: candidates are
separate mods when they came from different inner archives or match different characters, and the candidates of one
inner archive for one character become one mod with parts. An inner archive that won't open is noted in the toast.
A queue row always says what it is doing (`QueueItem.progress`, filled through `install::with_progress` and
`download::download_noting`): what a waiting row waits behind, connecting, a dropped connection's retry countdown, a
move to another server and why, checking the file, each archive being unpacked with its count and the size out so
far, and for a bundle the list of mods found with a tick for each one in place. A download with no new bytes for ten
seconds says so. Finished rows come in batches (`downloads/Batches.tsx`): a download added before the last one of a
batch finished, or within ten minutes of it, joins that batch. A batch has Turn all on, Turn all off and Clear. Turn all on takes the newest
mod of each character and whatever changes other parts (`library::together`): two skins of one character never go on by it. A game with
`.pak` mods crashes on two sets with one file, so there `set_enabled` itself leaves the older one off, and says so. Clearing a failed or cancelled row also deletes the unfinished download file (never a file picked on this PC), and the tips on the Clear buttons say so. A row
that installed one mod has its switch; a row with several shows "3 of 18 on" and opens a list with a switch per mod,
Turn all on and Turn all off (open by itself for a quarter hour after it finishes). All of these go through
`toggleMods`, so the one-skin rule and Undo work as in Mods;
 place moves (rename, fall back to copy+delete across drives) into Mods; replace keeps the old
sidecar id, enabled state and folder name, moves the old folder to trash with reason "replaced" first (see Updates below);
anything else new comes in off (`DISABLED <name>`): the backend never turns a mod on. The UI then turns new mods on when "Turn on new
mods" (`mods.enableNew`) is on, through `library/afterInstall.ts` with the one-skin rule (see below); with it off the
user turns them on from the details or GameBanana page (which shows a switch once it is installed); preview_url
is downloaded to `preview.jpg` (best effort, short timeout); register with library::add_folder; clean staging.)
`queue.rs` + `runner.rs`: persistent queue (queue_items rows), up to 3 downloads and 2 installs at once (unpacking overlaps,
placing takes turns),
`queue` events with the full QueueSnapshot on state changes only; progress goes out as `queue-progress` (about 8 a
second, all running items together): `[{id, received, total}]` for downloads and `[{id, progress}]` for install
steps, and the UI patches those rows, cancel and retry (cancel keeps the .part file and retry resumes
from it, and the Downloads page offers Undo after a cancel; removing or clearing the row deletes it, and at start .part files no row points at are deleted), NeedsChoice when
an archive holds several candidates (emit variants-needed; `queue_choose` installs the picked keys; every key
installs without asking unless setting "downloads.allParts" is "0", which asks with the picker). Several picked keys install as one mod whose parts are
the picked folders (`library::parts`, `set_part` renames a part's folder with DISABLED); a part that overrides a hash
an earlier part does starts off. `library::merge` combines existing mods the same way, and the first scan of each
game merges mods an older version installed one per folder from the same archive (setting "<game>.partsMerged").

Updates (`install/update.rs`). The whole keeps the first mod's GameBanana page, so an update of it brings only that mod.
What else is in the folder stays. A folder that becomes a part gets a `.gachamod-part.json` (library/origin.rs): `own` when
it came with the mod around it (the first mod of a merge, what came in the same download, each picked folder of an archive),
which folder of the download it was, and the page it had. It goes along when the player renames or moves the part.
- The new copy is the old folder with the mod's own part swapped for the download, so names, on or off, keys, options (also
  in profiles) and pictures of the other parts stay, however deep they sit. The old folder isn't touched and goes to the
  trash whole; the parts are copied, which needs their size free on the drive, and without it the update doesn't go in.
- An own part that the new version doesn't have goes with the old copy. A part with no such file (combined by an older
  gachamod, put there by hand) is the mod's only when the download has a folder of its name, or, for a download that is one
  folder, when it has the whole's name and an ini or set of the same name or draws the same. Else it stays, and a new part
  that draws the same as one of those turns that one off. The message says what stayed and which of it nobody can place.
- A shared copy (.gmod) that replaces a mod replaces all of it.
- The new copy goes beside the old one as "DISABLED gachamod update xxxxxxxx" and is whole, with the old id and details,
  before the old one leaves. Setting "<game>.halfDone" says so until all is in place. Before the first scan and before the
  trash is emptied, the next start deletes the new copy when the old one is still there, and else finishes the update from
  what the old one in the trash has (`finish_half_done`).

Emits
`library-changed {game}` after installs and a `toast` event ("Installed Coca Cola for Ellen Joe") with `open: {game,
modId}`, which gives the toast an Open button for the mod's details. Downloads go to
`<data>/downloads/<game>/`; keep the archive (setting "downloads.keep" default "0": delete after install).
No connection (`Runner::waits_for_site`): a download that ends without an answer asks the site's front page. No answer there: it goes back to
waiting (`QueueItem::offline`), nothing else starts for that site, one question every 30 s finds out when it's back, and all go on from their
.part. Retry on such a row asks at once. The window says it once for all of them (`screens/downloads/news.ts`), until Downloads opens. A site that does answer isn't
this case: the file is tried once more, then it fails. The five tries of a download count only while nothing comes: each MB further gives them back.
Pause (`QueueItem::paused`, P on a row, Pause all) keeps the .part and the row over a restart; only Resume, or Install on the same file, starts it.
A finished file that vanishes before it's installed (an antivirus) is downloaded again by itself once (`QueueItem::vanished`), then the row says so.
At a start, "3 downloads go on from last time" says once that they do.
A file on another site (`direct.rs`, command `direct_files(url)`): the archives of the newest or the named release on GitHub, GitLab and Codeberg,
of a Hugging Face repository, and links that give the file itself (Dropbox, a small file on Google Drive, any https link that ends in .zip, .7z or .rar and
doesn't send a web page). Sites with a page, a wait or a sign-in before the file (Patreon, MEGA, Nexus, ko-fi) have none. The queue takes one by its
link (`QueueRequest.url`, no file id), with a client of its own: https only, no address of this PC or its network whatever the name says, and
redirects only within the site or to where it keeps its files. No checksum, no switching of servers. The mod keeps the GameBanana page the request names;
without one it has no source, since a source means GameBanana everywhere (Browse, updates, bringing a removed mod back).
What a failed row says ends with what to press. A site that refuses gachamod (403 and the like), or sends a web page instead of the file, gets
the button to its page in the browser, on the row and in the message; one whose file is gone or broken gets Open mod page.
The end of an install (`screens/downloads/landing.ts`): the core says it's done before the new mod is turned on, so in the app its row stays
"Installing" until the mod is on (or stays off) and the library here has it, 20 s at most. Cards, the banner, the mod's page, the first start and
Downloads all read the queue from one place, so none of them says "Install", "Installed, off" or "removed since" in between.
On a mod's page a file that goes together with the one that is in (a weapon beside an outfit, an add-on, an .ini that goes over it; `versionsOf` in
`lib/gamebanana.ts`, by the model and texture files GameBanana lists in both) has "Install alongside" as its button and "Use this file instead" as the
quiet one. A version of the same thing has "Use this file". Either way that is a swap (`QueueRequest.swap`), never an update: the message says "Now
using <file>" and its Undo lets the two files change places again, with the state and options each had (`sayNowUsing`).
Rows of one mod name their file. The mod's switch is on the row whose file is in it; the others say "Replaced by <file>" or that it was installed
again, and a batch counts each mod once (`Batches.tsx` `twins`). The same file once more ("Download again") says "Downloaded <mod> again" and
how many missing files are back. A row whose mod is off because another
skin of its character is on says which one (`library::off_for`).
A GameBanana download under 1 MB/s for 8 seconds, with 8 MB or more to go, carries on (a Range request from the
.part) on another `filecache<N>` server picked at random, at most 3 moves per download (`download::GAMEBANANA`).
Another server that fails, can't resume or gives another size sends it back to the `/dl/` link.
Each move is logged. There is no switch for it.
`install_local`: archives (zip/7z/rar) and folders; for a folder, copy it (don't move the user's folder).
gachamod:// links (deep-link event -> app event open-gb-link): `gachamod:https://gamebanana.com/mmdl/<fileId>,Mod,
<modId>` and `gachamod://gb/Mod/<modId>/<archive URL>` (both 1-click shapes GameBanana uses; `Tool` for tools) queue
that file at once; `gachamod://mod/<modId>` opens it in Browse. `gachamod://rdl/<member>/<key>` pairs GameBanana's
Remote Install (lib/remoteInstall.ts, gb_account.rs): while paired, the UI reads
`apiv11/RemoteInstall/<member>/<key>/Gachamod` every minute and on window focus and opens each `gb/Mod/...` item
like a 1-click link. Settings, GameBanana account, "Install mods sent from GameBanana" pairs in one click while signed
in (`RemoteInstall/Enroll/Gachamod`) and unpairs. The link goes to the mod's own game
(lib/gbLinks.ts). A file already in Mods says so with Show in Mods instead of installing a second copy; the newest file
of a mod with an update replaces the old copy. A game without a Mods folder asks to install the loader or find the
folder first, then carries on. Tool links open the tool's page, a file that's gone opens the mod. A link that starts
gachamod waits until the page listens for it (App.tsx), and `gachamod:<archive URL>` is a link, not a file.

UI:
- `screens/browse/Browse.tsx` (view "browse"): GameBanana for the current game. Top: search field, sort Segmented
  (New and popular by default, New, Updated, Most liked and the rest below), character chip strip with portraits (characterList), category menu, NSFW
  setting (Hide, Blur, Show; setting "ui.nsfw", default "blur"). A masonry or uniform grid of large preview cards
  (image, name, character, submitter avatar, likes, views, date, "Installed" or "Update" badge by matching
  source.modId against the library list) with infinite scroll: 50 mods a page, cards shown 36 at a time (18 on
  Home), and the next batch always loaded before it is needed, so scrolling near the end shows it at once. Skeleton
  cards only while that batch hasn't arrived yet. An installed mod's card always shows a heart button on its picture
  (also L, and Like on GameBanana in its menu) that likes it on GameBanana, or takes the like back; a liked heart is
  solid. Signed out, it signs in first and sends the like after. Signed in, each installed card asks GameBanana once a
  session (two at a time) whether the member already liked it there. A mod that has been on for three days without a
  like gets a heart that beats now and then. The member's own mods have no heart.
  Clicking opens the mod page in a wide Drawer: image gallery with a lightbox (arrow keys), title, submitter, stats
  (the heart likes, the bell subscribes, the gift thanks the creator, downloads goes to the files, comments to the
  comments; signed out the heart signs in and then likes, and the gift starts signing in), description (sanitised HTML), files list each with size, date, download count, analysis status and an Install
  button (primary on the best file; "Update" when this mod is installed with an older file, never on a source file,
  which carries a "Source files" tag; "Reinstall" when same),
  "Open on GameBanana". Opening `route.modId` opens that page; `route.character` preselects the character chip.
- `screens/downloads/Downloads.tsx` (view "downloads"): active items with thumbnail, name, progress bar, speed and
  time left, pause (P) and cancel; Pause all and Resume all over the list with several; finished items with "Show in Mods" (`library/reveal.ts` `showInMods`), retry for failures, "Clear
  finished". Failures and pending choices not looked at yet are highlighted; one counts as seen when its row is
  hovered, focused or clicked, or after Downloads has been on screen 5 s (`screens/downloads/seen.ts`, kept in
  localStorage by id, state and finish time, so a retry that fails again is new).
- `screens/browse/OnlineOverlays.tsx`: the variant picker dialog (variants-needed: candidate cards with preview, or
  the part's name in its place, and size; checkboxes; "Install chosen". It opens by itself for the mod whose page is open, on the
  first start, and right after the sheet of `lib/needs.ts` set the mod's game up; for any other a message with Pick, in the info tone, that
  leaves when the window opens. The message, the row in Downloads (without the name, which stands above) and the window say the same, `choiceWords.ts`: "Coat has 3 versions. Pick
  one" where only one can go in, and then only one can be ticked, else "Coat has 3 parts. Pick what to install"), handles `install-paths` (installs.local; needsChoice -> same picker;
  toast result), handles `open-gb-link` (parse; go to Browse with modId, or queue the file for mmdl links), keeps
  the downloads badge current from queue.onChange: running and waiting downloads, then unseen failures.
- `screens/downloads/share.ts`: how far the downloads are together, by size, from the first one queued until nothing
  runs or waits; never falls when more is queued. `ShareBar.tsx` draws it as a line under Downloads in the sidebar and as
  a fill of the Downloads tab in the menu over the game (the owner's pick), with a red end once one failed.
- Demo: queue handlers that fake progress over a few seconds and then add a mod to demoDb.mods.

### Browse in detail (current build)

The banner (`screens/browse/Banner.tsx`, sources in `bannerPicks.ts`) sits above the full Browse grid when nothing is
searched or filtered: GameBanana's top mods added today and this week first (`topMods`, Game/TopSubs filled in from
Mod/Multi), then the mod of the day, one wide slide at a time with the picture, name, character,
creator, likes, the card's main button (`quickAction`, I or X on a controller) and View details. Arrow keys, the
arrow buttons, the thumbnails, a mouse drag and touch move whole slides. It goes on by itself every 8 seconds, the thumbnail of the
one showing fills up until then, and it waits while the pointer or the keyboard is in it, off screen, behind a window, while gachamod
isn't in front, and stays put with less motion. The mod of the
day comes from the hand-picked list `curated/picks.json` (docs/picks.md), read from GitHub's `main`
branch at most once a day (`PICKS_BRANCH`), with the built-in copy until then; the day picks it and it goes round the
list. A game with no pick it can show gets one from TopSubs' month, 3-month, 6-month and year spans only when one
passes every check: an outfit with a picture, not in the trending slides, passes Trending (`filterHq`), not marked for adults, no
content ratings on its mod page and no adult words in its name (`adultName`); one not installed comes first. With
none, there is no mod of the day. Either pick is kept for the day in `gm.motd.day.<game>`. The banner waits only for
TopSubs ("Asking GameBanana for trending mods"), drawing at once from the kept copy when there is one; the mod of the
day joins at the end when it arrives. The sources load once a game a session (`bannerFeeds`: again after half an hour
or on Try again) and nothing cancels a load; hidden mods, blocked creators, installs and ratings coming in only pick
the slides again from what came (`bannerSlides`). Someone without mods in the game yet gets the first
start's picks in place of the trending ones when those are all for adults (`forNew`). With nothing to show after 20 seconds (`BANNER_WAIT_MS`) or a
failed read, the banner's place says "Couldn't get the trending mods" with the reason, Try again and Not interested;
a late answer still shows. The Mod of the day switch
(`fun.motd`, `handPicksPref`; in Settings, Online lookups) stops the picks read, and the banner
then uses the TopSubs pick. Only people who can push to the repository can change the list, so the app needs no
sign-in. Pref `browse.banner` (Settings, GameBanana, Browse; the
Filters popover; the banner's Not interested, with Undo and a link to that setting) turns the banner off. The wheel scrolls the page over the banner; big see-through arrows on its sides, a row of thumbnails under it, the arrow keys, a mouse drag and a touch swipe change slides. A new source of slides is one more entry in
`SOURCES`.

- Browse's search, sort and filters stand in its page header (`GbBrowser`'s `header`), which folds to one row with them and stays while the page is
  scrolled, in every theme whose header stays. A new search, sort or filter from there shows its list from the start. A narrow window drops For
  you's words there. The menu over a game keeps the row itself in place (overlay.css).
- One component, `GbBrowser { game, embedded?, onExpand?, character? }`, is the Browse page, the Home section
  (fixed height, Expand keeps the filters because they live in the per-game store) and the character page list
  (character fixed). `GbStrip` is a Home section: a grid that wraps and shows its first rows with Show more under it
  (`big` for the main sections: larger heading and cards, two rows), with "See all". Both read the creators somebody follows in groups of 8
  (`creatorPages`), each shown as it comes, slower after the first 64; one that doesn't come is said, and Try again asks only for what is missing.
- Which filters stay (`screens/browse/state.ts`, top): Browse, Home's small browser and each character's or type's
  Online tab have a set of their own. Back and Forward bring a page back as it was, filters and place (each step of the
  history keeps its own, `BrowseStep`). One of the player's own mods is never a step of its own: Back goes to the page it was opened on, a character's say, while a closed mod page of Browse's can be opened again. Browse from the sidebar is as it was left for half an hour, unless it was left with
  nothing found. A link, a search, See all or a character from elsewhere shows only what it names (`openBrowse`, or the
  route's `search` and `character`), and is a step of its own even from Browse. After a restart Browse is plain; saved
  filter sets are what lasts. A saved set with the For you sort from an older version loses the sort (`readSaved`).
- A link pasted or typed into Browse's search or Ctrl+K opens what it leads to (`linkInSearch` in `links.ts`): a mod (also a file's and a 1-click
  link, which installs nothing from there), a creator, a fixer or a section. For any other link it says what it is and offers the browser. Pasted
  with no field focused, a mod's link does what a 1-click link does (App.tsx).
- Everything that narrows the list is one table in `GbBrowser` (`narrowed`): chips, Clear filters and the empty list
  come from it. An empty list names the filters that emptied it, each with a button that takes it off, plus Show mods you
  hid, Blocked creators and Mods for adults where those did.
- Mods hidden with Not interested (`browse.hidden`, names in `browse.hidden.names`, what they are in
  `browse.hidden.traits`) are listed under Filters, View hidden mods, and on For you, with Show again for one or all. Home
  strips and creator pages say how many mods they left out (hidden, blocked creator, for adults), and a creator page can
  show the hidden ones. Saved filter sets rename in place: a double-click on the set, a slow second click on the one in
  use, or F2; Delete removes one. Sorts: New and popular (`ripe`, the default; its tip names GameBanana's Ripe tab), New, Updated, Popular this week, Popular this month, Most
  downloaded, Most liked, Most viewed, and Relevance while searching. The button's tip says what the one in use lists. `ripe` is GameBanana's Ripe feed (Game/Subfeed, sort
  "default", mods only, 15 a feed page, so a page of 50 reads four); with a category, character, type or creators it lists
  the latest added or changed instead (Mod/Index `Generic_LatestModified`), and a search uses `udate`. A new search
  switches to Relevance and clearing the search puts the earlier sort back. Week and month are worked out here from the
  newest pages (up to 10) ranked by likes + views/100 + comments/2, because Game/TopSubs only gives three. Picking a
  character clears the category and the other way round.
- The character row and grid come from `useCharacterList(game)`: stale-while-revalidate from
  `gm.gb.chars.<game>`, refetched after a day or when a mod names a character category that isn't in the list
  (at most every 10 minutes). Nothing is hard-coded.
- Type: All types, Outfits, Recolors and textures, Weapons, Tools and fixes, UI, Other (`GbCard.kind`, from
  `kindOf` in gamebanana.ts). GameBanana only has categories, so inside Skins the name decides: "Danica Darker
  Recolor", "Claret Eye Recolour", "arlecchino makeup", "[Tex] ..." are texture edits, "X over Y" and names with
  outfit or body words are outfits, a "+ Makeup" part doesn't count, and a mod whose only "Software Used" tags are
  paint programs is a texture edit. In Other/Misc a mod is a tool when its name (without bracketed version notes)
  names a fix, remover, shader, ReShade, camera and so on. A picked type also narrows the GameBanana request to its
  top category where there is one (Skins, Other/Misc, UI).
- Trending is about the top fifth of each type of a game's mods for their age (outfits against outfits, UI against
  UI; a picked type keeps only that type), and it leaves out mods you have. A = likes + views/100 + comments/2. shape(age) = (0.7(1 - e^(-age/0.9)) +
  0.3(1 - e^(-age/14))) * sqrt(1 + age/365), fitted on the 1,600 newest mods of ZZZ, GI, HSR and WW: a third of a
  mod's attention comes in its first day, about 70% within a week. bar and median are the 80th and 50th percentiles
  of A/shape over the type's mods aged 3 to 60 days among its 200 newest (kept a day, `gm.gb.hqbar.<gb id>[.kind]`).
  The creator's record T is the median A/shape of their mods in the game aged 3+ days (one request per creator,
  kept 3 days in `gm.gb.records`, only fetched when it could change the answer; kept ones are always used and at
  most 16 more are fetched a call). A creator with fewer than two such mods in the game takes their best record
  from another game that has a kept bar, as record / that bar times this game's bar (`borrowedRecord`), else the
  game's median, and T is at most 1.5 bar. When the bar can't be measured, the game's last kept bar is used at any
  age. est = (A + 0.25T) / (shape + 0.25), times 1.2 if featured; a mod passes when est >= bar (`hqScore`
  returns est / bar, `HQ_PASS` = 1). So a new mod by a creator whose mods usually reach the top fifth shows at
  once, and a day-old mod with 30 likes by a creator whose mods stay under 100 doesn't. Prioritised creators always
  pass. About 20% of outfits pass in each game measured.
- For you is a page of its own, `{ view: "browse", tab: "foryou" }` (`ForYou.tsx`, path Browse › For you), opened by the
  button on Browse, Home's See all and the search. It has no filters of Browse's and changes none: the types among the
  picks, Mods you hid, Surprise me, and a line saying what the picks are based on. A Home strip shows the first of them
  (`GbStrip { sort: "foryou" }`). The picks and Surprise me (the dice button, also in Home and the search) come from
  `lib/recommend.ts`. Candidates: the month's most liked mods, the newest and most liked for the 4 characters with the
  most mods in the library, and new mods by followed or favourite creators. score = quality (capped 2.5) * (0.5 +
  character share) * (1 + 0.6 creator) * type weight * rarer; installed, removed, hidden and blocked mods never show, and
  each further pick for the same character or creator counts 18% less. `rarer` is what Not interested teaches: each
  hidden mod takes some off the ones with its character, creator or type, down to a floor that is higher for characters and
  creators the player has mods of, and one of those that would be in the list keeps its best pick there. Showing the mod
  again (Undo) takes it back. Not interested is on every pick's card (or N); the cards on screen stay in place and the ones
  below are picked again. Surprise me opens one of the best 25 at random (better ones more likely, not one it showed
  lately). Right-click the dice for "Ask your chatbot for ideas" (AI shown at "all"), a task of kind "recommend" with the
  library summary.
- Creators: Follow, Favourite, Prioritize and Block (setCreatorFlag, with Undo). Prioritised creators' mods come
  first with a crown; blocked ones are hidden everywhere. "Following only" merges the followed creators' newest
  mods. A creator page is `{ view: "browse", user: <id> }` (profile, support links, their mods for this game newest
  first with Most downloaded one click away, then other games). Support links (`lib/creatorSupport.ts`) come from the
  profile's donation methods and contact lines first, then from the descriptions of their six newest mods
  (`describedSupport`). Only known sites count (Patreon, Ko-fi, Buy Me a Coffee, PayPal, Fanbox, Boosty, Afdian,
  SubscribeStar, Gumroad, GitHub Sponsors, Liberapay, Amazon wishlists), one per site, each rebuilt from its handle.
  A description link needs the profile to have nothing on that site, and a handle that reads as their name, matches
  one on their profile, or shows in two of their descriptions, so a credited collaborator's Patreon isn't offered.
  The mod page puts a support button by the submitter's name (their one page, or a menu of several) from the profile
  and that mod's own description, and the same entries sit in its menu under the creator.
  What a member bought or set on GameBanana comes in as plain values, never their CSS: colours as hex
  (`styleColor`), fonts by GameBanana's name (`styleFont`), pictures only over https from *.gamebanana.com
  (`styleImage`). The name style (`parseNameStyle`: Subject Shaper colour, hover colour, font and Stroke, Drop
  Shadow, Glow or Drop Glow effect, plus the upic) and the hover avatar ride on every submitter record in mod lists
  and the mod page, so cards and the drawer show them through CreatorLink. Comment posters carry only the upic and
  the signature. `nameStyleProps` moves the colour until it reads on the theme's `--bg` (4.5:1, 3:1 for the page
  heading), except a stroke that already reads. The profile (`Member/<id>/ProfilePage`) adds the Cooltip as the
  profile card's look (`parseCardStyle`; the card shows the online state or the custom online/offline title, the
  join date and the bio answers), the honorary title, the signature and the Cubeatar (`ui/Cubeatar.tsx`: the HD
  avatar on a CSS 3D cube, standing at a three-quarter view when animations are off). `Member/Multi` refuses the
  style fields. Pref `gb.creatorStyles` (default on, Settings, Creators) turns all of it off. The member's
  Uberstyle (`memberUberstyle`: `Member/UiConfig` gives the sheet's address, read from images.gamebanana.com since
  the files host redirects without CORS) is never injected: `lib/uberstyle.ts` reads its page colour, wallpaper
  (also from a positioned `html::before`/`body::after`), stickers (small no-repeat pictures on those), content veil,
  text, link, heading and title colours, fonts, glows (text and box shadows), heading case, spacing and underline,
  panel look, buttons, card borders, chips, selection and cursors (`cursor` on body or html, and GameBanana's
  `--defaultCursor`, `--pointerCursor` and `--textCursor`; https pictures only) (`uberTheme`; `:not()` filters are
  read through, `:has()` selectors skipped) and writes them as the page's own tokens on `.gb-creator.uber`
  (`uberVars`, with the theme's colours as the palette; text and links 4.5:1, headings 3:1, over a black or a white
  wallpaper, stickers under the veil; a colour that fails is moved in OKLab lightness so it keeps its hue), plus
  `color-scheme` from `uberScheme`. `screens/browse/uberstyle.css` paints the background, headings, glows, edges and
  cursors; each optional rule applies only when its variable is in the inline style. The Uberstyle wins over the
  app's theme: a PostCSS step (`styles/themeScope.ts`, in `vite.config.ts`) adds `:where(:not([data-uber]))` to the
  element every `[data-theme=...]` rule styles, so no theme rule reaches inside the page and it shows the plain kit. Fonts the sheet uses load
  through the FontFace API under `gm uber <name>` (CSP `font-src https: data:`), so they never replace an app font:
  `@font-face` with https or base64 sources (files.gamebanana.com and Dropbox share links are rewritten to the hosts
  that send CORS), and Google Fonts `@import`s, whose stylesheet is fetched and its faces read with their
  `unicode-range` (`uberSheetFonts`). Other `@import`s, such as snippet sheets on other sites, are never fetched.
  An Uberstyle badge on the page and the page menu open the setting; pref `gb.uberstyles` (default on) turns it off.
  The `gm-find-creator` window event `{ name, modId }` finds a member id and opens that page.
- The author's other places for a mod (`GbMod.sources`): the files of a site that gives them without a visit (`direct_files`, gacha-core direct.rs,
  asked as the page opens and kept half an hour) stand there like the page's own, with Install, Use this file or Installed; any other link, and one
  that doesn't answer, opens in the browser. Such a file goes through the queue by its link (`queueDirectFile`, file id 0) and counts as the page's mod.
- What the page says beyond the mod stands small under the description (`About.tsx`, `parseAbout`), each line only when there is something: videos
  (they open in the browser), credits (not for the uploader alone), "Ported from another game", the licence's name with its uses in few words,
  feedback instructions and developer notes. Of the API's fields, left out on purpose: tags, features, embed pictures, the ripe promotion.
- What a mod needs (`GbMod.needs`, the page's required mods) stands above its files: "Needs X" with Install, its download, or a tick once it's here
  (by its page or its name, as install.rs `say_needed` goes by). Left out: the loader and its libraries (XXMI brings them), and what an author calls
  optional. The message after an install that still lacks something names the mod and has the button that gets the rest. In a run of installs the
  shared message counts them ("Installed 5 mods and turned them on. 1 needs something else"), and See it opens the mod's card in Problems.
- A main button that becomes another one where it stands (Install, Show in Downloads, Show in Mods) takes no press for 1.5 s, or until the pointer
  left it, so a double click on Install installs and leads nowhere (`steady.ts`: cards, banner, the mod's page and its files).
- Any route with a numeric `modId` (Browse, Home, Downloads, character pages) opens the GameBanana drawer on top
  (`openGbMod`, closed with closeRoute(["modId"])). The drawer description keeps GameBanana's headings, colours
  (clamped so they read in light and dark), lists, tables, spoilers (click or Enter) and centring. Inline styles
  and the old `width`, `size`, `face` and `align` attributes keep alignment, weight, size (.8em to 2em), GameBanana's
  fonts, plain background colours, borders and image widths (`lib/inlineStyle.ts`, drawn by `gb-inline.css`); url()
  backgrounds and layout are dropped, and rgb() greys pasted from GameBanana's page don't count as a colour. Images
  open the lightbox, links to GameBanana mods and members open in the app, other links open in the browser, YouTube embeds
  become a link card. A Keys section lists the hotkeys found in the description; comments load when you scroll near
  them. Adult mods get an adult switch in the drawer header.
- Adult content: "Show" draws a small muted 18+ mark, "Blur" blurs the image and shows the red 18+ tag, "Hide"
  leaves the mod out of every list.
- Removed before: `library.archive(game)` (errors count as an empty list). A GameBanana mod whose id matches a
  removed mod says "Removed" (opens Mods, Trash) and its Install button reads "Reinstall".
- Menus: `gbmod` (Copy link to this mod first, Copy name, then install, choose a file, details, character page, creator submenu,
  open on GameBanana, adult options, not interested) and `creator` (Copy link to this creator first on their page).
  Commands: "Search GameBanana for <text>", followed creators, "<character> mods online".
- Links (`screens/browse/links.ts`): right-click anywhere on a mod page or a creator page gives its menu, Copy link
  first; a link in the description gets Open link and Copy link, selected text and fields keep the shell's menus. The
  mod page's and creator page's name is a button (`LinkTitle.tsx`): a click turns it into a field holding the link, all
  selected; any GameBanana mod, fixer, member, game (`/mods/games/<id>`, `/games/<id>`) or category (`/mods/cats/<id>`,
  a character's opens that character) link, or a bare mod id, opens in Browse on Enter (`readBrowseLink`,
  `openBrowseLink`); a link it can't open says why under the field; Escape or clicking away puts the name back.
  Ctrl+Shift+C copies the link of what's on screen (`pageLink`: an open mod or fixer page, a GameBanana mod's details
  in Mods, a creator page, Browse's game, character or category, a character's Online tab). Every copy toasts "Link
  copied". `ModPageLink` (ui/Links.tsx) has Copy link first too.
- A mod without a page (put in by hand, from another manager) gets one by its preview (browse/findPage.ts, the comparing and what it was
  measured on in lib/pictureMatch.ts). Every picture a card or a mod's page shows is compared with the previews of those mods while the page
  is idle; nothing is asked for. "Find on GameBanana" (a mod's menu, never as a fix in Problems) also asks for the character's list, three pages at most. Linked by itself
  only when it is the same picture, the name or the character fits, and one page alone does that: one Undo step and "Found the GameBanana
  page of {n} mods" for all of a scroll. Anything less is asked over that search's results ("Is this {mod}?"), never by itself. Undo, and
  Remove the GameBanana link in a mod's menu, mark the mod (`noPage`): none is found for it by itself any more.
- Drag (ui/dnd.ts): a Browse card (grid, Home strips, creator pages) and a mod page's main picture drag as `{ kind:
  "gb" }`; the card shows the archive fetch of a drag out of the window (`useArchiveFetch`). Banner slides don't (the
  banner pans on a mouse drag).
- Downloads shows the current game's items; the "All games" toggle (remembered, or route tab "all") shows every
  game grouped by game.

## Games, XXMI, launching, tools, settings (SYSTEM)

Rust:
- `games.rs` detect: XXMI first (xxmi::status: for each importer in the config with a game_folder or an existing
  importer folder, save game_dir, importer_dir = `<root>/<importer_folder>`, via_xxmi = true), then for games still
  without a game folder: HoYoPlay gamedata.dat under %APPDATA%\Cognosphere\HYP, KRLauncher kr_starter_game.json,
  GRYPHLINK registry and folders, Steam library folders (libraryfolders.vdf) by steam_app (the game may sit one
  folder below the app's install folder), and the MuiCache / FeatureUsage registry scans (research 1a). A community game (xxmi false) gets an importer folder only from the
  user. Never overwrite a folder the user picked unless it no longer exists (store a `user_set` flag in game_paths
  through `migrate` with an ALTER TABLE guarded by has_column). A newly picked game folder without the game's exe in
  or below it is refused (`save_paths`); a settings import skips it. Where gachamod starts the game itself, that message
  has a button that picks the exe instead (`pickGameFolder`, lib/setup.ts), for a copy whose exe has another name: its
  folder is saved, and the exe as Different exe in Launch options. With XXMI Launcher starting the game Different exe does
  nothing (`merge_config`), so the message doesn't mention it. `list` fills importer_version/latest from XXMI's
  config, `running` from launch::running, and counts from the `mods` table (`SELECT data FROM mods WHERE game=?`,
  count enabled from the JSON).
- A game runs when a process has one of its `process_names`, or is its Different exe (`launch::game_pids`, which every
  "is the game open" goes through). `note_other_exes` keeps those exes at hand from the saved launch options and folders
  (never from a settings file, `clean_launch`): the exe counts when it is the game itself, with its Unity data beside it
  (`ZZZ CN_Data`), or in the game folder when the game's own exe isn't in or below there and it isn't called a launcher.
  One that only starts the game (Steam, HoYoPlay, an FPS unlocker) can be open without it and doesn't count: counted, Play
  would say the game is already running. Another program of the same name in another folder doesn't count either.
- `xxmi.rs` per its module doc. `launch` runs `"<root>\Resources\Bin\XXMI Launcher.exe" --nogui --xxmi <CODE>` with
  the working dir `<root>\Resources\Bin`, detached, no console window.
- `launch.rs`: config reads XXMI fields when via_xxmi (launch_options, process_priority, window_mode, run_pre_launch*,
  run_post_load*, and game-specific extras: configure_game for GIMI, WWMI and ZZMI only (GI: turns off dynamic
  character resolution; XXMI no longer reads disable_dcr); GI unlock_fps, unlock_fps_value, enable_hdr; WW
  unlock_fps, disable_wounded_fx, force_max_lod_bias, mesh_lod_distance_lod_base_fov (these three need
  configure_game on), resource_tier; plus Migoto block, where enforce_rendering is XXMI only) and gachamod's own
  `"<game>.launch"` setting otherwise. set_config writes them back (xxmi::set_importer_config; XXMI must be closed:
  Error::Conflict "Close XXMI Launcher first, it saves its settings when it closes"). launch: via XXMI (vanilla false)
  or the exe directly (vanilla true, or no XXMI). The Steam copy of ZZZ (`STEAM_ONLY`, a game folder under
  `steamapps`) only starts from Steam: a direct start runs `steam.exe -silent -applaunch <app> <args>`, and the first
  start through XXMI while its Game Launch is "DIRECT" sets it to "STEAM" and raises ZZMI's process_timeout to 90 s
  (xxmi::launch_through_steam; an XXMI without `configure_platform_launch_options` is too old and the toast says to
  open it once so it updates). A Steam that has just started drops a `-applaunch` until it is signed in, so both
  paths get Steam ready first (`steam.rs`, `steam::get_ready`): Steam closed is started with `-silent`; then gachamod
  waits for the sign-in (`HKCU\Software\Valve\Steam\ActiveProcess` ActiveUser non-zero with a live pid, 90 s) and 5 s
  more. Through XXMI it also writes the launch options XXMI would (`xxmi::steam_launch_options`, research 1a) into the
  localconfig.vdf XXMI reads, with a backup and every other byte kept. A running Steam has to close for that
  (`-shutdown`, 30 s), so it restarts once and a toast says so once the game is up; XXMI then finds the options equal and only sends its
  `-applaunch`. If XXMI restarts Steam anyway, `steam::watch_restart` sends `-applaunch` once after that Steam signs
  in, while XXMI still runs and Steam's `Apps\<app>` Running is 0. Every wait carries on with the launch when it runs
  out. The switch "Restart Steam when Play needs it" (ZZZ's Launch options, `launch.steamRestart`, on by default)
  covers the XXMI Game Launch switch and the Steam restart: off, Play changes neither (a closed Steam still starts), and
  a start that needed them says so under the run button, with a button to the switch. Genshin Impact's FPS limit
  (`unlock_fps_value`) never goes above `GI_FPS_CAP` (120; above it the game disconnects the player with "Illegal
  tool detected"): the form shows and saves at most 120, and a start through XXMI lowers a higher value in XXMI's config
  first and says so once the game is up. "Keep the FPS limit at 120 or lower" (`gi.fpsCap`, on by default) turns all of that
  off. The same kick at 120 or lower usually means
  it's over XXMI's d3d11.dll. Settings › Launch for Genshin Impact links the community guide
  (gamebanana.com/tuts/19132: an older GIMI d3d11.dll kept in place with XXMI's Unsafe Mode), and the global search finds it under
  "Illegal tool detected". Nothing asks or tells before a start: the first time the game closes by itself, a message offers the guide
  (`launch/loaded.rs`, `gi.kickWarn` = 0 afterwards), unless `launch::kick_check` finds the fix: GIMI's d3d11.dll differs from
  XXMI's own `Resources\Packages\XXMI\d3d11.dll`. gachamod
  only reads the two DLLs and never automates any part of the fix: no swapping, repacking or patching of XXMI's DLLs,
  and no other way of starting the game to get past the anti-cheat. For any game through XXMI, Settings › Launch also
  mirrors XXMI's own DLL settings under "How XXMI loads mods" (`LaunchConfig.dll`, search "How XXMI loads mods"):
  Injection mode (`xxmi_dll_inject_mode`: Hook, Direct, Skip) and Inject libraries (`extra_libraries_enabled`) save
  with the form; the player sets each by hand. XXMI signs Unsafe Mode and the library list (`unsafe_mode_signature`,
  `extra_libraries_signature`; it resets an unsigned one), so gachamod never turns Unsafe Mode on or edits the list,
  never touches either signature, and only turns Unsafe Mode off through its own command (`launch::unsafe_off`, so a
  stale form can't). The page reads the form again whenever the window gets focus, unless an edit is still unsaved.
  The Play warning for Genshin Impact walks through the guide's steps (`tools/KickSteps.tsx`; also under "Steps from
  the guide" on Settings › Launch, sharing the form there): open GIMI's v7.0 release page for
  3dmigoto-GIMI-for-playing-mods.zip, take d3d11.dll out by hand, open the GIMI folder to paste it (keep d3dx.ini), open
  XXMI Launcher to turn on Unsafe Mode, then Injection mode Direct and Inject libraries off as the settings themselves.
  A step shows a check when gachamod sees it done (the DLL steps once `kick_check` says `fixed`), read again whenever
  the window gets focus. gachamod never downloads, extracts or copies the DLL.
  Then a
  background watcher (spawned thread) polls processes every 3
  s for up to 10 minutes and emits game-state through a callback the command passes (add a `on_state` parameter
  pattern in the command, emitting events::GAME_STATE). running: process list via `tasklist /FO CSV /NH` (no extra
  crates) or the Toolhelp API through `windows-sys` if you add it; must take under 150 ms.
- `devtools.rs`: per its doc. reload_in_game: find the game's window (EnumWindows by process id or title), bring it
  forward, send F10 down/up with SendInput or keybd_event (add `windows-sys` with the needed features if you must),
  refuse with a clear message if the window isn't found. A change made in gachamod's window never brings the game
  forward by default: changed files and live picks wait (`waiting_games`, event `reload-waiting`, the title bar's
  "Press F10 in the game" line, whole from 1000 px on) until the player goes back to the game, where the watcher keys in the picks and presses the
  reload key (for changes made in the menu over the game, unless `<game>.autoReload` is "0"; when, and what the windows are told, `mods-reload`: devtools/reloads.rs
  and docs/ingame.md), or asks for it: `dev_reload`, the app shortcut `keys.reloadInGame` (F10
  in gachamod's window), View + X, the palette. `reload.afterChange` ("Reload the game after each change", off) brings
  the game forward after each change instead. The F7 menu over the game still brings the game forward for its picks.
- `platform.rs`: `gachamod` URL scheme (HKCU\Software\Classes\gachamod: default "URL:gachamod", "URL Protocol" "",
  shell\open\command `"<exe>" "%1"`), `.gmod` file association (HKCU\Software\Classes\.gmod, and .gachamod, the name before, -> gachamod.pack,
  with an icon from the exe and open command). Both are on by default: register_free on every start (dev builds too)
  takes whatever is free or held by another copy of gachamod, never one another program holds, and skips one the
  user turned off in Settings (setting `integration.<id>` = "0"; off removes gachamod's entry). The NSIS bundle also
  declares the association (tauri.conf.json).
- Background: a game-state poller for the current shown games every 5 s while the app is open is fine if cheap;
  otherwise only after a launch.

UI:
- `screens/home/*` (HOME/PROFILES area). `Home.tsx` (view "home") is a stack of full-width widgets, in the order
  and with the ones shown that the user set in Customise (setting "home.layout": `{ order, hidden, v }`, see
  `layout.ts`; unknown ids are dropped and new ones added at the end; a layout saved before version 2 gets For you
  and From creators you follow moved to right after Play once, keeping what it hid):
  - Play and profiles: the game's banner, name, loader status and "10 of 24 mods on", the big Play button, one chip
    per profile (one click switches, right-click for the profile menu, + saves the mods on now as a new one; the
    chips that fit on one line show, the one that's on always among them, and a "+N" chip shows the rest on more
    lines and puts them away again) and quick actions: Rescan, Check for updates, Open the Mods folder, Import
    .gmod, Surprise me (dice, opens a random "For you" pick) and Hide/Blur/Show for mods for adults.
  - The main sections, right after Play: For you (`GbStrip { sort: "foryou" }`) and From creators you follow
    (`GbStrip { followed: true }`), with a larger heading and bigger cards, two rows to start. With nobody followed
    the second says how to follow a creator. In every section but Subscribed mods the mods that show clearly come before
    the blurred ones (`clearFirst`), and none is left out for it.
  - With no mods, a card right after Play says what to do: set the game up while it can't take mods (`lackOf`), else Browse.
  - Then Updates (mods with a newer version, Update on each, Update all in the header), Subscribed mods, Trending
    new mods (`GbStrip { hq: true, sort: "new" }`, without mods you have), Your characters (portraits with how many mods are on,
    click opens the character page), Recently installed, and GameBanana (`GbBrowser embedded`, Expand opens Browse).
  - Last, Like the mods you use: the mods on now (or on standby) that came from GameBanana and that the member
    hasn't liked there, one per GameBanana mod, the ones installed longest ago first, without tools or the member's
    own mods. Each tile has a Like button (signed out, it signs in first and likes after). A mod liked here stays as
    Liked, to take back, until Home opens again. Signed in, each tile shown asks GameBanana once a session whether
    the member liked it there already, and those leave the list. Hidden when empty, like the other widgets.
  - Nothing on Home scrolls sideways and nothing on it is a scroll box of its own: the wheel always scrolls the page.
    Each section is a grid that wraps and shows its first rows (`ui/GridRows.tsx`: two for the main sections, one
    for the rest), with Show more under it adding two rows a click, then Show less. Home opens compact every time.
    Arrow keys move between the items (Up and Down by a line, Down from the last line to Show more), and the
    controller's D-pad walks them by position.
  - A widget with nothing to show (no updates, no subscriptions yet) is left out. Customise (the button under the widgets,
    or "Customise Home" in search) shows every widget with Show/Hide and Move up/down (Alt+Up, Alt+Down); Done or
    Esc ends it, and all of it undoes as one step.
- `screens/home/PlayButton.tsx`: the Play button in the sidebar and on Home, always the way out too (`playState.ts`): Play; Cancel while the
  game starts (nothing gachamod waits for starts it after that, a game that comes up from it is closed, launchers stay open); Stop with the
  running time (WM_CLOSE to its window); End task when it doesn't respond, or for a minute when it's still there 8 seconds after Stop (ends
  its processes at once). None of them asks first. A press in the first 0.7 s after the button changed doesn't count. The three-line button next to it
  ("More ways to start") and a right-click have Play without mods, End task, Open XXMI Launcher and Launch options. A game doesn't respond when
  its process shows no window and does nothing for 25 seconds (a crash at the start can leave it behind), or when Windows says for 10
  seconds that its window doesn't answer (`launch/stop.rs`). That only changes the button and shows a message. Ctrl+Enter and the
  controller's Menu press Play and never the others. Its label is never cut:
  the text gets smaller until it fits (`ui/fitText.ts`; `work/build/tools/play-fit.mjs` measures every state, theme,
  language and spacing). After a "Play without mods" on the set-up sheet it says "without mods" under Play, with "Set up mods" below.
  While Home shows "Set up {game}" (a game without mods that isn't set up) that is the filled button there, and both Plays are quiet ones.
- `screens/home/RunLine.tsx`: the quiet place under that button (sidebar and Home), one line at a time: what the player has to do for a start
  that is under way ("Press Start there"), "Running without mods" with Restart with mods, "F7 can't open here, because the game runs as
  administrator" with Restart as administrator, and "F7 in the game: change skins" until the player has opened the menu once (`menu.opened`).
  Nothing about F7 before the mods are seen in the game (`GameNow.mods_in`). A game that runs without its mods is asked for no reload anywhere: no
  line in the title bar, no "Next reload" on cards, nothing in messages or the help window. The reload shortcut then says the same as this place.
  On Home both stand on a nearly solid plate, since the banner under them can be white or black: every word reads at 4.5 to 1 in every look.
  No message comes between Play and the game being up (owner, 2026-12-25: "in what universe does it make sense to have a notification here while
  my game launches?"), only a start that failed says so, with a button that gets it going (`playFix.ts`). None repeats what the button shows.
- What a running game has of its mods (`launch/loaded.rs`, `GameState.now`, `lib/running.ts`): one thread follows each run. An XXMI game has its
  loader when Windows lists it among the processes that have the importer's `d3d11.dll` loaded (asked about the file, never the game's process),
  or when `d3dx_user.ini` was saved since it started. Without it is said only when it's sure: 40 s after the start with a window, XXMI Launcher
  closed or 3 min over, injection mode not Skip, Play going through XXMI. Silver Palace and Neverness ask their switcher (150 s, 180 s) or the mod
  loader's log. Never after Play without mods (`<game>.startedHere` says who started it, over restarts), nor with every mod off. One message a run, and none about a game started
  elsewhere while the line under a run button on screen says it with the same button (`gameNews.ts`: Home, or a sidebar that isn't folded).
- How it ended, from the same thread: a game that Play started with mods and that closes within 60 s (or before its switcher had the mods in) with
  an exit code other than 0, not by Stop, and isn't back 12 s later: "A mod may be the cause", with Play without mods and View problems. A game the
  player closed is never news (owner: "I should NEVER get anything like this ever!").
- Before XXMI starts, `xxmi_setup::lost_file` looks for the loader's own DLLs. One that only the importer's folder lacks is put back from XXMI's copy.
- `shell/AccountCard.tsx`: the GameBanana account at the top of the sidebar, in place of the old player card (its
  classes stay so themes still dress it). Signed out it reads "Sign in" and "GameBanana, optional", and one click opens GameBanana's sign-in
  window (`lib/account.ts`); signed in it shows the GameBanana name and picture, and a click opens: your GameBanana
  page (in Browse), follow who you follow there, sign out. Extensions asking for "player" get the GameBanana name.
  Signed in, "Mods for adults" follows the content settings on the GameBanana account ("Match my GameBanana
  settings", setting `"gb.matchAdult"`, on by default; under Mods for adults and under GameBanana account;
  command `gb_content_settings`). docs/gb-account.md, "Content settings", has when it applies and how the ratings map.
- Mods for adults by rating (`lib/adult.ts`, Settings, GameBanana, Advanced: "Mods for adults by rating", setting
  `"ui.nsfw.ratings"`): Hide, Blur or Show for each of GameBanana's 15 content ratings. The main switch sets the
  ones for adults at once; the others (violence, alcohol, flashing lights) show unless set. Signed in, the account's
  choice for each rating is copied ("warn" is Blur). Every screen asks `adultView` / `useAdult` what a mod gets; none
  reads `nsfw` itself. Lists only give `_sInitialVisibility` (show, warn, hide), so a mod gets the strictest choice
  among the ratings it could have, and its page is read in the background (two at a time, kept in localStorage
  `gm.gb.ratings`) when its ratings would change the answer. Mod/Multi can't say anything about ratings: with Hide
  on, its mods stay out until their pages are read. Adult words in a name ("nude") count as a rating for adults.
  With Hide on, strips and pages read extra pages to fill up, never count "for adults" among what they left out
  (only an empty list says so), the banner fills with popular mods when trending is all for adults, and Home drops
  its quick switch. The first start shows the switch.
- `screens/settings/*` and what is left in `screens/tools/` (fixers, the Genshin guide): owned by SETTINGS/AI now,
  see "Settings, Tools and the AI helper" below.
- First start (`screens/first/`, first-start.md in the private notes): a page of its own over the whole window, not a dialog. It
  shows when "onboarded" isn't "1" and gachamod knows no mods yet (`mods` in the database), so nobody who used it before
  gets it. Settings, About opens it again.
  - One question and one big button. The games found on this PC are tiles, all ticked; what gachamod setup handed over
    (`setup-game.json`) are the tiles instead, and which games isn't asked again. "Set up" (`run.ts`) does all of it in one
    press: which games show, XXMI Launcher and the loaders they lack (`xxmi_install`, gacha-core `xxmi_setup.rs`, progress on
    "xxmi-setup", at most eight times a second like every download's: `src-tauri/src/pace.rs`), then the mods and presets other managers have here (`lib/bringIn.ts`), which are ticked and counted on a line of
    their own (`Bring.tsx`): under it which are copied and which move, and "Pick what comes in" ticks each manager per game. The line under the
    button (`What.tsx`) says what is downloaded, what for, from where and how much. When everything is there
    already and nobody has mods to bring, it opens on its last step.
  - The install: GitHub's API over its hourly limit or out of reach, the release's web page is read instead. The file that
    marks a part as installed goes in last, so an install cut short is done again by the next press. A DLL that is gone
    right after the install is said to be an antivirus's doing.
  - A game is a card with its own art (the banner of its GameBanana page, `lib/gameArt.ts`), its icon and name on it. One game alone stands
    there large, with "This is the only game found on this PC." and "Add another game", which shows the others too; pressing one of those
    says how gachamod finds it.
  - Behind it stands gachamod itself, blurred and still (`Behind.tsx`). The page wears the game that is pressed (`turn.ts`, `looks.ts`), in a
    plain fade of the window; pointing changes nothing but the card. Leaving fades into the app. The browser shows pictures of the page
    meanwhile, so `turn.ts` hands presses and the pointer to the control that lies there. Animations off: it changes at once.
  - While it works: the same button fills with the real progress (one bar by the megabytes, `xxmi_setup::Bar`; the mods that come in after are its
    second half), with the step and its megabytes under it until the page moves on, and three
    picked mods in full clothes (`picks.ts`, without a content rating, none that's here already), one per game that is set up, with Install. Each card fills with
    its download and says when the mod is on. A download that is here before its game is ready waits as "Up next" and goes in by itself. While
    other managers' mods come in, a pick waits for those (`run.ts` `pickMod`), since one of them can be the same mod.
  - The end: "{game} is ready", Play and Browse mods (View mods when some came in), each game with its number of mods, what was brought in with a way back, and for
    people with another manager the Mods layout that looks like it, picked already.
  - Nothing found: "Which game do you play?" with a tile per game that has a look, and under it that starting the game once
    is enough (`Catch.tsx`). The core knows a running game's folder by its program (`launch::running_from`), the page looks again every
    10 s, and the game's shortcut, exe or folder can be dropped anywhere on it (`games_adopt`). Where it looked is behind
    a button; picking the folder by hand comes last.
  - "Skip, just look around" is there until the end. Any other way into the app (a shortcut key, search, a link) leaves the page too. A
    set-up that runs goes on, and a toast says how it ended.
  - The usage counts and crash reports note with their switches, mods for adults and the language are on the page and
    ask for no press. No program that goes into a game is turned on here; Neverness to Everness asks for its loader at the first Play
    with a mod on.
  - Sets "onboarded" = "1". Leaving it turns on the first-start hint for that session (`shell/hints.ts`): the first
    Browse card's Install button and the drawer's Install button get a faint outline until the first install. The
    sidebar has none. It has no setting. There is no tour.
- Without any game set up the whole app works: the game switcher offers every game, Browse shows each one's mods, and a
  download is kept until its game can take it (Downloads says so; it isn't a failure and has no red mark). When a press needs
  something the game lacks (Play, Install, a 1-click link, dropped files, a .gmod file, "Set up" in Mods and Downloads), one sheet offers exactly that
  (`lib/needs.ts`, `shell/NeedSheet.tsx`): the mod loader with one press and its progress on the button, the game by `Catch.tsx`, a loader XXMI
  doesn't have by its page. Then what was pressed goes on by itself: the game starts, the mod goes in, the file opens. It never opens by itself.
  A "Keep the mod for later" holds for that game's installs, a "Play without mods" for its Play button, until the same mod is pressed
  again, "Set up mods" is picked in Play's menu, or the game is set up. The game whose mods are being looked at stays open
  when the first game turns up (`store.ts` setGames).
  - "A mod doesn't show in the game" (`shell/NotShowing.tsx`; its list has libraries like RabbitFX, tools and UI last): opened from the ? menu, the search ("mods not showing", "help") and an empty
    Problems. It asks which mod, the newest on top, then says only what applies, each with the button that solves it: not set up, no mods, a
    folder XXMI Launcher doesn't load, off, another mod on the same parts, a problem (opens Problems on that card, route `search`), another
    outfit, changes the game hasn't loaded, not on screen. A reason is one function in `shell/whyNotShowing.ts`, in `OF_THE_GAME` or `OF_THE_MOD`.
  - `watchSetup` (`lib/setup.ts`) looks for games when the window comes back to the front, when a game closes, and when one starts
    that has no known folder.
  - Settings, Games installs a loader or looks again (`getReady`) as its first button, and picking a folder by hand comes second
    (`pickModsFolder`).
  - Uninstalling (`xxmi_uninstall`, `xxmi_setup::uninstall`): Settings, Games has "Uninstall mod loader" per XXMI game
    and "Uninstall XXMI Launcher" (asks first). Files go to the Recycle Bin (`recycle.rs`); each Mods folder and
    d3dx_user.ini stay. One loader also comes out of XXMI's config (enabled importers, deployed version) so XXMI
    sees it as gone; all of them also takes the shortcuts that point into the XXMI folder. It refuses while XXMI
    Launcher or that game runs. The games forget the loader (`games::forget_loader`) and are looked for again. The
    toast has "Install again".
- Every window's WebView2 starts with `CalculateNativeWinOcclusion` disabled (`browser_flags` in
  `src-tauri/src/lib.rs`): with more than one monitor, WebView2 could decide the window was covered and stop drawing
  it, so it stayed black until the mouse moved over it.
- Every window's page keeps itself drawn (`lib/redraw.ts`): on some PCs the window was left black after another
  window took focus, until the page drew a frame. The page draws one frame a second while it is on screen and every
  frame for 2 s after focus, size or screen changes; `render.rs` asks for the same on the window's own focus, screen
  and scale events. A frame is a change nobody can see: a corner pixel, and for those 2 s a sheet over the window,
  both black at under 2%.
- Hardware acceleration (Settings, General; "app.gpu", default on). Off adds `--disable-gpu
  --disable-gpu-compositing`, from the next start (the toast has Restart). `src-tauri/src/lib.rs` reads it before it
  makes the main window ("create": false in tauri.conf.json), and the menu over the game uses the same flags, since
  WebView2 won't start a second window in the same folder with other flags. Starting `gachamod.exe --disable-gpu`
  saves it off first; a copy already running saves it and restarts.
- Rendering log ("render.log", default on; Settings, Feedback and privacy, and under Hardware acceleration in
  Appearance). `gacha-core render_log.rs` keeps the files in `<data folder>/logs/rendering`, `src-tauri render.rs`
  feeds it and `lib/renderWatch.ts` reports from the page. It logs window focus, moves, size and scale, screens
  changing, sleep gaps, WebView2 processes exiting (`ProcessFailed`), the page's frames stopping or slowing, long
  stalls and lost WebGL contexts. Every 2 s it reads the screen where the main window is (only while no other window
  covers it and the PC was used in the last 50 s). The first black read asks the page for frames; a second in a row
  is a blackout. If WebView2's own picture of the page isn't black then, `recover` makes WebView2's view a pixel
  shorter and back, then hides and shows it, reads the screen after each, and notes which brought the picture back.
  Each problem writes
  `incident-<time>.txt`: the window from every side (Windows, the screen, WebView2's own picture of the page saved as
  `.png`, the page's frame counter), `system.txt` (cards, drivers, screens, GPU scheduling, MPO), the last 400 events,
  graphics driver and WebView2 crash entries from the Windows event log, and the end of WebView2's `chrome_debug.log`
  when there is one. WebView2 only writes that file when gachamod starts with `--browser-log`, which adds
  `--enable-logging --v=0` to every window's flags and makes WebView2 open a console window. While crash reports are
  on, a summary of each incident goes to me as a `render` crash report (docs/telemetry.md). Feedback with logs
  attached sends the newest incident too.
- New mods turn on when they install ("mods.enableNew", default on; Settings, Mods, and the Downloads header). The
  runner's install toast lists the new ids (`installed`) and `library/afterInstall.ts` turns them on with the one-skin
  rule and one quiet Undo step. A game's first mod says how to see it ("Press Play, then switch to Ellen Joe in the game"), with the sidebar's
  Play and, quieter, View mod; the plain words and View mod while Play can't start the game or it runs. It offers nothing else: with
  switching in game on, a new skin joins its character by itself (`live::settle`), and with it off the player chose that.
- One-game mode (Settings, Games, or "Only show X" in a game's menu; "gm.onlyGame"): only that game shows in the
  sidebar, its switcher and Ctrl+Tab. The other games stay set up, the list of games (`GamesPanel.tsx`) still has them, with "Show all games",
  and search still finds them.
- Logs, crash reports, usage counts and feedback (`logs.rs`, `telemetry.rs`, `commands/report.rs`,
  `lib/telemetry.ts`; docs/telemetry.md has every event). The log and crash files live in `<data folder>/logs`.
  Usage counts and crash reports go to PostHog when they're on (both are on by default, with switches in Settings,
  Feedback and privacy, and a line in onboarding). Both send only text, never mods or their files, and the panel and
  both tips say so. The panel shows the install id the counts carry and a "Reset id" button that clears it, so the next count gets a new one. Feedback is sent from a form opened from Settings, the title bar's
  Help menu, the search ("Send feedback") and a screen that hit an error.
- Online lookups (Settings, Feedback and privacy; `screens/settings/OnlineLookups.tsx`): the requests gachamod makes by itself apart from
  GameBanana's mod lists, each with a switch that is on by default and says who is asked and what is sent. Sharp icons and
  portraits (`online.pictures`: App Store icons in `ui/GameBadge.tsx`, game wiki portraits in `lib/portraits.ts`; saved
  answers still show when off), Check extension lists when
  Extensions opens (`online.extensions`, `lib/extensions.ts`; also under Settings, Extensions; off, only "Check the
  lists again" fetches), Game data (`online.gameData`, `lib/patches.ts`, below) and Mod of the day (`fun.motd`).
  Each game's character list refreshes once a day by itself (`lib/warmup.ts`), without a switch. Saved answers live in localStorage (`gm.appicon.<id>`, `gm.portraits.<game>`,
  `gm.charsync.<game>`, `gm.motd`) and the db (`ext-index:<source>` in the cache, `games.remote`).
- What changed after this version (`patches.rs`, `lib/patches.ts`, command `patches_refresh`): `fixes.json`, `rules.json`,
  `known-bad.json`, `characters.json`, `games.json` and `votes.json` (gacha-core `votes.rs`) in `curated/` on GitHub's main, asked for together with the tag of the copy read
  last, so most answers are "not changed". At start, every 2 hours while no game runs, at once when a game's exe or `config.ini` changed (`games::stamp`), and
  when the player asks (`checkForNewFixes`). Settings `fixes.remote`, `games.remote`, `patches.*`; none goes in or out with a settings file. A file with
  one entry that doesn't fit is left out whole. News makes the games checked so far check their mods again. What each file says, how it's
  made, and why a file's form never changes: docs/game-updates.md, "Without a release".
- Remote game data (`remote_games.rs`, `curated/games.json`).
  For the games in `REMOTE` (Petit Planet) it sets whether
  a game from `games::waiting()` is listed at all (Petit Planet is hidden until `listed` is true), the GameBanana game id and character category, the importer code, whether XXMI runs it, the importer's package repo
  (`xxmi_setup::package_repo` falls back to it) and a community loader link (`GameState.loaderUrl`). Each field is
  checked (codes, `owner/name`, gamebanana.com or github.com links only); the copy with the later `updated` wins
  between the built-in one and the last one read. A change runs detection again. `games::GAMES` reads the table with
  the data applied. docs/petit-planet.md has the launch steps.
- Running as administrator: Settings, Games has "Restart as administrator" and an "Always" switch (Windows'
  RUNASADMIN flag for gachamod.exe under HKCU AppCompatFlags\Layers, which the installer also sets when the player
  says yes; `src-tauri/windows/hooks.nsh`). The F10 note for a game that runs as administrator says why, and its toast
  has the restart button (`lib/elevation.ts`). A copy that isn't an administrator hands its link or file to one that is
  (`devtools::hand_to_elevated_copy`), since Windows hides that copy from the single-instance check.
- Desktop shortcuts (`shortcuts.rs`, `screens/settings/DesktopShortcuts.tsx`): gachamod's (`gachamod.lnk`, the exe's
  icon) and quickstart's (`gachamod quickstart.lnk`, `quickstart.ico` next to the exe, from
  `src-tauri/icons/quickstart.ico`), which opens `quickstart.gachamod://play` with explorer.exe. That scheme
  (HKCU\Software\Classes\quickstart.gachamod, written with each quickstart and by `hooks.nsh`) runs
  `gachamod.exe "quickstart.gachamod://play"`, which counts as `gachamod://play`. A shortcut straight to gachamod.exe
  would carry Windows' administrator shield over the badge while the Always switch is on; through Explorer it has none
  and still starts gachamod as administrator. A quickstart falls back to gachamod.exe itself when the scheme can't be
  written. The UI takes that link
  (`screens/home/quickstart.ts`): once the games are read it plays the game gachamod last had open, as Play does
  (`gachamod://play/zzz` plays that game) without showing gachamod's window (see Running in the background below).
  Its icon is the last game's icon cut to gachamod's rounded tile, with a round quickstart badge (purple, play mark,
  speed lines from 48 px) in a notch in the bottom right corner, drawn per size by `shortcuts/icon.rs` into
  `<data>/icons/quickstart-<game>-<drawing>-<time>.ico` from `games::icon` (the plain `quickstart.ico` until a game's
  icon is known). The UI calls `shortcuts_follow` on every game switch: it keeps the game in setting
  `quickstart.game` and writes a quickstart shortcut again only when its icon, its file or the scheme's command
  changed (`quickstart.iconStamp`, `quickstart.iconStamp.<game>`), so a new drawing reaches shortcuts made before and
  quickstarts made before the scheme move to it. Each shown game can also have a
  quickstart of its own ("Zenless Zone Zero quickstart.lnk", `gachamod://play/zzz`, the same icon). Settings, General, Desktop shortcuts has
  Open gachamod with quickstart (`quickstart.open`, off) to show the window too. What happens after playing is
  Keep running in the background (`app.background`). Setup asks for both and `hooks.nsh` makes quickstart's
  (`quickstartShortcut`); Settings, General has Desktop shortcuts with Add to desktop, Recreate and Remove, which write
  the same registry values so a repair agrees. The games' own quickstarts are Settings only; uninstall takes away the
  ones that open that copy, and the scheme when it does. No shortcut carries its own administrator flag: the exe's
  RUNASADMIN covers them all, so the Always switch decides for all of them.
- Running in the background (`src-tauri/src/background.rs`, `shell/trayTip.ts`, Settings, General, Running in the
  background): the tray icon is there from the start until gachamod quits (click: open gachamod or bring it to the
  front; menu: Open gachamod, Quickstart, Quit gachamod, in the UI's language from setting `tray.labels`; on Linux only
  in the background). gachamod can run with no window, only that icon. The main window is destroyed then, so
  WebView2 isn't running; the menu over the game, hotkeys, automatic reloads, downloads, play time
  (`gacha-core playtime.rs`) and update downloads are all in the process.
  - Closing the window (title bar, Alt+F4) goes through `background::close`: setting `app.background` "1" keeps
    running, "0" or unset quits. Unset while a game runs whose F7 menu is gachamod's window: it goes to the tray, whose tip says why, and quits
    by itself 15 s after the game closed (after downloads). Closing never asks (owner, 2026-12-24: "why not actually make this a suggestion notification upon reopening
    the app instead of stopping people from closing it?"): the start after the first close says once that gachamod can wait in the tray,
    with Turn on (`app.closed`). Close gachamod when the game starts (`app_close` with `by_game`) counts unset as keep running.
  - Quickstart: a start (or a second start, or the tray's Quickstart) that only carries play links makes the main
    window hidden so its page can run Play, then destroys it 5 s after the game is up. A second start with one while
    the window is open leaves the window as it is. When the last game closes (and stays closed 15 s), gachamod stays
    in the background, or quits when `app.background` is "0". Anything that needs the player shows the window: nothing
    set up, missing folders, a launch error or a game that didn't start (`play`'s
    `needsYou`), the menu over the game handing over a page, a start without a play link, or no game two minutes
    after a hidden start.
  - A window made again (tray, shortcut, a link) is built hidden and shown once it's there. Links, files and pages
    from the menu over the game wait in `Pending` until its page asks (`startup_opened`, after its listeners are in
    place), then go out as events.
  - In the background with no game and no download running, a downloaded update installs through setup's quiet
    apply and the new version starts with `--background` (no window).
- Test the in-game menu (`gamecheck.rs`, `screens/settings/GameCheck.tsx`; Settings, Feedback and privacy and In game,
  the search and the Tester option tag; one of the testing tools, only with tester options on, in a game whose menu isn't confirmed, see
  Settings below): five steps through switching skins while playing, each answered Yes, No or Skip, next to
  what gachamod saw by itself (the game saved a pick, gachamod opened the menu, it read a pick back). The answers and
  the game's setup go to PostHog as one `game check` event. docs/testing.md is the tester's side.
- `npm run installer` builds the installer and gachamod setup with build-machine folders written as `~`
  (scripts/build-installer.mjs).
- gachamod's own updates (`src-tauri/src/commands/app.rs`, Tauri's updater plugin; `app_update.rs` keeps version
  numbers). The feed is `releases/latest/download/latest.json` on imanimal/gachamod, and the updater only installs an
  installer signed with the key in `%USERPROFILE%\.tauri\gachamod.key` (its public half is in tauri.conf.json, plugins
  > updater). The version of the release GitHub marks Latest is the one every copy runs: any other version, higher or
  lower, is an update (`app_update::is_update`, the updater's version comparator). latest.json's `gachamod` object
  (`app_update::Meta`) says what it is (next, fix or revert: a revert reads "gachamod is going back to X") and whether
  it's forced. A forced update downloads and installs at quit or in the background even under "tell", says nothing
  before, and the new version toasts "gachamod went back to X" or "gachamod updated to X" once (`app_update_done`).
  When the feed stops pointing at a downloaded version, the download is dropped. With "app.updateCheck" on (default),
  it checks 12 s after start and every 6 hours, downloads an update quietly and toasts "gachamod X is ready" with Restart now; at quit (`RunEvent::Exit`) it runs the installer
  without reopening gachamod. Set to "tell" (Only tell me), it checks on the same schedule, downloads nothing and
  emits `app-update-found` once per version, which toasts "gachamod X is out" with Update now. "0" never checks by
  itself. Settings, About shows the state (`app_update_status`) with Check now and Update now or
  Restart to update, and the download as the same step list gachamod setup draws (`ui/Steps.tsx`). Installing hands
  the checked installer to gachamod setup (`hand_to_setup`): `setup.exe --apply <installer> --sig <file>
  --apply-version <v>`, plus `--open` unless gachamod is quitting, from a new `gachamod-setup-<random>` folder in
  `%TEMP%`; from a gachamod that runs as administrator in C:\ProgramData, with setup.exe started from a copy there
  (`docs/security.md`, "Updates, repair and uninstall"). Setup holds the file, checks the signature again, waits up to 10 s for gachamod to close, runs `/S /UPDATE /D=<dir>` with
  its own progress window in gachamod's look (look.json), then opens the new version, or closes itself when gachamod
  was quitting. Without a setup.exe that knows `--apply` (a plain `tauri build`, a dev build, an older setup.exe the
  installer couldn't replace), with a zipped update, or when setup won't start, the updater runs the installer passive
  (NSIS's progress window); so does a gachamod as administrator with a setup.exe it wasn't built with. Per user, no administrator.
- `npm run release -- <version>` sets the version in tauri.conf.json, package.json, package-lock.json and Cargo.toml,
  builds the signed installer, writes latest.json, commits and pushes, and makes the GitHub release v<version>
  (scripts/release.mjs). Without --notes the notes are the commit subjects since the last release.
  - Releasing, by what it is to players. Copies look at start and every 6 hours. Set to Install, they move to whatever
    release is Latest; set to Only tell me, they toast about it, unless it's forced. With updates off they never look,
    forced or not.
    - Next version: `npm run release -- 1.0.1 --notes "..."` (`--kind next` is the default).
    - A fix: `npm run release -- 1.0.2 --kind fix --notes "..."`. Reads "gachamod 1.0.2 is out with fixes".
    - A revert to a release already out: `npm run release -- --promote v1.0.0-alpha`. It builds nothing: it rewrites
      the `gachamod` part of that release's latest.json to `"kind": "revert"` and marks the release Latest, so copies
      go back to it and read "gachamod is going back to 1.0.0-alpha". `--dry-run` downloads and shows the new
      latest.json and changes nothing on GitHub.
    - A forced revert: add `--force` (`npm run release -- --promote v1.0.0-alpha --force`). Copies set to "Only tell
      me" install it too, at quit or in the background, then say so in one toast. `--force` works on a new release
      too.
    - To move everyone forward again, release a new version, or promote the newer release with `--kind next`.
  - latest.json: Tauri's `version`, `notes`, `pub_date`, `platforms`, plus
    `"gachamod": { "kind": "next" | "fix" | "revert", "force": false, "published": <unix seconds> }`, which Tauri
    ignores. Versions must be semver, since Tauri's updater parses them, but any label works (`1.0.0-alpha`,
    `0.9.0-test`) and order doesn't matter.
- Uninstalling removes the program, its RUNASADMIN flag, and the `gachamod:` link and `.gmod` file keys when they
  still open that copy (`hooks.nsh`). Mods stay where they are. NSIS's own "Delete the application data" also removes
  the data folder (settings, profiles, trash) and HKCU\Software\gachamod, for good.
  - The mods of Silver Palace and Neverness to Everness lie in the data folder (`<data>\<game>\Mods`). No tick takes a folder
    there with something in its Mods: `files.nsh` `DeleteData` for NSIS, `leave.rs` for setup, which also spares another folder
    in the data that was picked for a game's mods.
  - The ones that are on stay in those games too, with gachamod's list beside them. The uninstaller leaves an empty file
    `uninstalled` in the data; the next gachamod then takes a new library id (`paks.rs` `library`), so a file in the game only
    counts as gachamod's while its library has the same one. Nothing else is ever taken out.
  - It deletes only gachamod's own files in the install folder: programs whose version info names gachamod as the product, and
    the icon it knows byte for byte (`files.rs`, `files.nsh` `IsOurs`). An uninstall.exe of another program is never started.
- gachamod setup (`src-setup`, page in `src/setup`, `setup.html`): the window people download, install, repair and
  uninstall with. `gachamod-setup.exe` is the setup program with the NSIS installer appended (`payload.rs`;
  `scripts/build-installer.mjs` makes it; it's the only setup a release ships). It runs that installer quietly (`/S /D=`), so
  updates, the uninstall entry and `hooks.nsh` work as before, and any NSIS switch (`/S`, `/P`, `/D=`) passes straight
  to it. Its look (`look.rs`): `--theme <id>`, else a game named in its own file name (a renamed
  `gachamod-setup (zzz).exe`), the page that linked the download or the download's address (Windows' Zone.Identifier,
  `?theme=` or `?game=` too), else the look gachamod last showed, else Default. The shipped `gachamod-setup.exe`
  names no game, so a fresh install from it opens in Default. The app writes that look to `look.json` in its data folder when the
  theme changes (`save_look`, from `lib/theme.ts`), so repair and uninstall show the theme of the game in use.
  - A fresh install asks "Which games do you play?" on the card: a tile per XXMI game (Genshin, Star Rail, ZZZ,
    WuWa, HI3, Endfield, in the app's order; Petit Planet joins once `curated/games.json` lists it, by adding it to
    `games.rs` PICKS), each with only the game's colour as a small mark. `found_games` (`games.rs`) ticks the ones on
    this PC: XXMI Launcher's game folders, HoYoPlay's and the CN launcher's `gamedata.dat`, Kuro's
    `kr_starter_game.json`, GRYPHLINK's registry folders, the usual install folders, and the folders of exes this
    Windows account ran (MuiCache, FeatureUsage), each checked for the game's exe. It's a short copy of gacha-core's
    `discover` (no Steam libraries), since linking gacha-core would make the download several MB bigger. A game a
    link or `--theme` named is ticked too. Install works with none ticked.
  - The picks go to the first start: after a fresh install setup writes `setup-game.json` to the data folder,
    `{"games":["zzz","gi"]}` (app order). The app reads it once (`setup_games`, which removes it). Two or more, before
    `onboarded` is set: the backend shows exactly those games (`game_paths.shown`, the switch in Settings, Games) and
    hides the rest, which stay set up and searchable; the window opens on the first (boot.tsx sets `gm.game` and runs
    the pre-paint again, the store picks the first shown game). One: one-game mode for it, as before. None: no note,
    the usual first start. The first start (`screens/first/`) shows those games as its tiles, opens in the first one's look and
    doesn't ask which ones again.
  - The folder: a picked one gets a `gachamod` folder in it, unless it's empty, is called gachamod or has a gachamod.exe (and no
    other program's setup.exe or uninstall.exe). Options shows the final path once it's picked, the card under its buttons
    (`files.rs` `install_dir`). NSIS does the same for its own window and `/D=` (`files.nsh` `OwnFolder`). A copy that's installed
    already stays where it is, also beside a game; a setup.exe or uninstall.exe the game put back there isn't overwritten.
  - Install: one button. A fresh install shows three check boxes on the card: Desktop shortcut, Quickstart shortcut
    and Start gachamod as administrator, all on by default (an update over a copy that never chose quickstart has it
    off). Options has them too, with the folder, opening when done and setup's own look. The choices go to
    HKCU\Software\gachamod (`adminAsked`, `admin`, `desktopShortcut`, `quickstartShortcut`), which `hooks.nsh` reads
    instead of asking. GitHub's Latest release is what every copy should run, even when its number is lower. A setup
    carrying another version than the installed one offers it: "Update to X" when X is higher (versions compare with
    their beta part, so beta.3 over beta.2 is higher), else "Install X". The same version shows Open, Repair and
    Uninstall.
  - Over an installed copy, when setup carries the installed version (the `setup.exe` next to gachamod, or a download
    of that version), it asks GitHub for the Latest release (`latest`: version and `gachamod.kind` from
    `latest.json`, 10 second limit) and offers it when it differs: "Update to X" when higher, "Go back to X" when the
    release says `revert` or is lower with no kind, else "Install X". `update` downloads that installer like Repair
    does, so a copy of gachamod that won't open can still be updated. While it looks, a line says so; if GitHub
    can't be reached, a line says that with Try again.
  - The installer puts `setup.exe` next to gachamod and points the uninstall entry at it (`UninstallString`
    `setup.exe --uninstall`, `ModifyPath` for Repair or Uninstall, `QuietUninstallString` stays NSIS's). Settings,
    About has Open setup when it's there. Run from the install folder it copies itself to a folder of its own first so the folder
    can go.
  - Repair runs the installer inside setup when it carries the installed version, else downloads the Latest release's
    installer and checks its signature with the updater key. Uninstall runs `uninstall.exe /S _?=<dir>`,
    then removes setup.exe and the empty folder; "Also delete gachamod's data" moves the data folders to the Recycle
    Bin, all but the mods in them, and clears HKCU\Software\gachamod. The size beside it counts only what goes. The uninstall
    page has a Show folder button per data folder (`open_folder`: only the data folders and the Mods folders in them open), a line
    with the place of the mods that lie there, and, while there are any to take, "Also take the mods that are on out of Silver
    Palace and Neverness to Everness" (off). That takes a mod only when every file of it is as gachamod put it there and is in the
    library too, all of them or none: a file that can't be deleted (the game runs, no rights) stops the uninstall before
    anything changed. gachamod writes down where its lists are in `<data>\in-game-mods.txt`. The done page has a Show Recycle Bin
    button. The look for a newer version on
    GitHub has a Skip button.
  - `--apply` (an update from gachamod, above) opens straight into its steps: check the download, close gachamod,
    update gachamod. If it fails: Try again with the same file, the plain installer, or Open gachamod (the old copy).
    Without WebView2 it runs the installer passive, as the updater would.
  - NSIS's own windows (the plain installer, passive updates from versions before `--apply`, PCs without WebView2)
    carry the gachamod icon, a header image and a welcome-page sidebar: `src-tauri/windows/header.bmp` (150x57,
    white like NSIS's header strip) and `sidebar.bmp` (164x314, Default's dark grey #101012), drawn from
    `design/brand/icon-1024.png` with Manrope. Only the mark has colour; the text and background are neutral grey.
    NSIS keeps its own colours, fonts and wording; changing those means replacing Tauri's whole installer template,
    which the updater depends on.
  - Without WebView2 the download falls back to the plain NSIS installer (which installs WebView2, and offers to
    replace an older copy itself) and `--uninstall` to NSIS's uninstaller. Windows' Modify button opens the latest
    release page, whose setup carries the newest installer.
  - It's built with `--profile setup` (Cargo.toml: size over speed), about 6 MB instead of 13. `npm run setup` runs it
    from source against `npm run dev`; the page alone is http://localhost:1420/setup.html, with `?mode=`, `?theme=`,
    `?installed=<version>`, `?latest=<version>`, `?mods=sp,nte`, `?ingame=sp,nte` (or `none`), `?offline=1`, `?running=1` and `?fail=1` for the demo.
  - Checked on one PC: install, repair over the same version, uninstall from the window and with `/S`, closing a
    running gachamod, the desktop shortcut choice, temp cleanup, and the theme from the file name and from look.json.
    Not checked yet: a PC without WebView2, an update from 0.1.0 through the app's updater, repair when the download
    is older than the installed copy (the GitHub download), Update to X from `setup.exe` (also a GitHub download), a
    theme from the page that linked the download, an update through `--apply` (Restart now, Update now and at quit;
    it needs a release with it and a newer one after), and the header and sidebar images in a built installer.
- Demo handlers for every SYSTEM command.

## Settings, Tools and the AI helper (SETTINGS/AI)

Files: `screens/settings/*` (not AccountSection.tsx), `screens/tools/*` (the fixers' parts are FIXES), `screens/ai/*`,
`lib/ai.ts`, `src-tauri/src/commands/ai.rs`, `lib/demo/ai.ts`.

### Settings

- `Settings.tsx` (view "settings"): pages listed on the left in groups (`Paged.tsx`). A page
  holds the panels that belong together, so the list stays short. The groups follow the usual desktop order (the
  app in general, what it manages, the services it connects to, then feedback and the version, and last Advanced),
  and no page is a single tiny panel that belongs with another. Page ids, with their panel ids (the ones after the
  bar are under the page's Advanced settings): General has "general" (general, background, desktop-shortcuts |
  graphics), "appearance" (appearance, layout | themes), "hotkeys" (menu-keys, shortcuts | hotkeys, keylist-key) and
  "fun"; Games and mods has "games" (games | xxmi), "mods" (others, a copy of packs, mods, mod-folders, automatic,
  storage | mods-reload, rescans, broken-mods), "ingame" (In game: ingame | keylist, reload, a copy of tester),
  "downloads" (installing | new-mods) and "disk" (Storage: disk, disk-big, disk-dupes | disk-cache, disk-backups);
  Online has "gamebanana" (account, adult | integrations, creators, browse), "sharing" (packs | a copy of
  integrations), "ai" and "extensions"; App has "feedback" (feedback, privacy | tester, lookups, logs) and "about"
  (about, updates | transfer, repair); Advanced has "launch" (launch, game-start) and "makers" (For mod makers: dev,
  migoto, hash). The pages are `PAGES` and the panels `SECTIONS` in `settingsSearch.ts`. Old page ids that are now
  panels ("account", "creators") still route, to the page that holds them.
- Simple and advanced: a page shows what most people change, and the rest sits under one closed "Advanced settings"
  row at its end (`More` in `Paged.tsx`, a full-width outlined row with a chevron; its tip names the panels in it).
  Opening it shows those panels in place; they stay open until Settings is left.
  Basic: language and startup, theme and layout, game folders and installing the mod loader, bringing mods from other
  managers, Mods folders, mod update checks, the trash, the in-game menu with its switch and key, the GameBanana
  account and mods for adults, usage counts and crash reports, and gachamod's version and updates. Under Advanced
  settings: hardware acceleration and the rendering log, custom themes, profile hotkeys and the key list key, XXMI
  Launcher, reloading the game, watching the Mods folders, mods a game update broke, the key list, new mods' files
  and keys, the picture and window caches, backups, 1-click installs, creators, Browse, testing the in-game menu,
  online lookups, log files, settings transfer, and repair and reset. Pages only tinkerers need (Launch, For mod
  makers) are in the Advanced group at the end of the list, which starts closed and remembers being opened (`fold`,
  key `group`), like the Advanced group at the end of Chrome's settings. A page in it that's showing stays listed.
  The split is per panel: a panel with both kinds became two ("Turning mods on" and "Reloading the game"). Mouse,
  keyboard (Enter, Space, the arrow keys in the list) and controller all open both. `SECTIONS` marks a panel under
  Advanced settings `more: true`, and `settingsSearch.test.ts` checks it against what `Settings.tsx` draws after
  `{more("page")}`.
- The search finds everything, folded or not. A route to a panel or row under a closed Advanced settings or in the
  closed group opens them first and stays that way, as if opened by hand, then scrolls and flashes as usual
  (`foldsFor` in searchMatch.ts, `underMore` and `panelFor` in menuSearch.ts).
- Page names are a word or two: General, Appearance, Hotkeys, Fun, Games, Mods, In game, Downloads, Storage,
  GameBanana, Sharing, AI helper, Extensions, Feedback and privacy, About and updates, Launch, For mod makers. Each page's hover tip lists everything on it, and its `keywords` keep the older long names
  ("Mods and downloads", "About and updates") so the search still finds them. A panel holds one kind of setting under
  a heading that names it: "Downloads and installing", "Mod update checks",
  "Trash and removed mods", "Hardware acceleration and rendering log", "gachamod updates", "Repair, reset or
  uninstall". A setting that fits no panel gets a new panel, not a row under a vague heading. The ids stay short and
  stable; only the names change.
- A large search field runs across the top of Settings, above the page list and the page ("Search settings"). It
  searches Settings' pages, panels and single settings (`settingsSearch.ts`) and the lists on Mods' Problems tab
  (`PROBLEM_LISTS`: problems, fixes, conflicts, key clashes; only with a game). Matching is `searchMatch.ts`, with
  `scoreCommand` from the global search: words in any order, one typo in a word of 4+ letters ("lanuage",
  "banenr"), keywords and translated names. Only panels scoring at least half the best one stay, and at most 12
  draw, so a loose search doesn't fill the page (tests in `searchMatch.test.ts`). While it has text, the page area
  shows the matching panels themselves, live (`SearchResults.tsx`). Each page's panels sit under "Settings ›
  Appearance" with an Open page button, and single settings that matched are lit. Problems lists show as links
  under "Mods › Problems" that open the list there (`openProblems` in library/problemsPlace.ts). With no match it
  says so in one line with the closest pages as buttons ("Closest:", pages whose words share the most letter
  pairs with the search) and Search everything. Opening Settings focuses the field, except when the route names a
  section or a controller is in use (`html.pad`). Ctrl+F and / focus it, typing a letter anywhere on the page
  outside a field, menu or dialog starts a search, Escape clears it and then leaves it for the page, Arrow Down goes
  to the first result, and clearing it or picking a page brings the page back. Settings registers its panels by
  route id (`registerPanels` in menuSearch.ts) for this.
- A panel on a page has no fill
  or theme frame, only a thin outline in the theme's line colour, so a short page isn't a card floating over an
  empty screen. New Eridu blurs its background lettering behind these panels (`themes/zzz-screens.css`).
  Scrolling past the end of a page slides the next one up into view like one long scroll
  (scrolling up past the top brings back the one before, at its end). Spinning down a long page stops at its end;
  a new scroll there turns the page, and so does scrolling on once the page has sat at its end for 350 ms, unless
  the scroll is only winding down (touchpad glide, a free-spinning wheel). Page Down and Page Up do the same at
  the edges, Ctrl+Page Down and Ctrl+Page Up turn straight away, arrow keys move through the list, and a
  controller's triggers and right stick turn pages at the edges too (`padscroll` from lib/gamepad.ts).
  Each screen remembers its page for the session. Every page, panel and single setting is a route:
  `go({ view: "settings", section })` with a page id, a panel id (`storage`, `themes`) or a row id
  (`set-trash-days`, `set-onscreen` ...), which opens its page, scrolls to the panel or row and flashes it. A page
  that renders nothing is left out of the list.
- A setting sits where people look for it, and some show twice. Mods folders (`mod-folders`, on the Mods page) lists
  each game's Mods folder with Detect again, Change and Install mod loader or Find it; the same folders are under Games
  and their folders. Run as administrator is a panel on Launch options and a row under In-game profile hotkeys (one
  shared state in `Feedback.tsx`). The rendering log is under Log files and next to Hardware acceleration. A copy has
  no ids (`copy`), so a route lands on the one that has them: .gmod files on Sharing (copy on Mods), 1-click installs
  on GameBanana (copy on Sharing), Testing the in-game menu on Feedback and privacy (copy on In game). Copies share one
  state.
- Sharing (page "sharing", Online): ".gmod files" (`PacksPanel` in modtools/ToolsPanels.tsx: share this game's
  library, share every game, import a .gmod) and, under Advanced settings, what opens 1-click links and .gmod
  files. Its keywords find it for "share", "send mods to a friend", "export", "import" and "pack".
- Testing tools (`lib/testing.ts`, `CAN_TEST`): the tester options with Test the in-game menu, Help > Testing with sandbox copies, the developer
  console, and Connect and Disconnect in Settings, Games. A released build is made without them, and the backend ignores a tester
  option an older version saved (`live::allowed`). `scripts/no-testing.mjs` stops a release whose built page still has one. Run from source, Ctrl+Alt+T or
  the search hides and shows them ("ui.testing"): hidden is what players see.
- Testing the in-game menu (panel "tester", a testing tool): the Tester options switch (`ui.testerOk`, asks first in
  `ingame/TesterConfirm.tsx`) and, while it's on, "Test the in-game menu" for the game picked in the sidebar when its
  menu isn't confirmed (`LiveInfo.checked`, live.rs `drawn_menu_open`; confirmed: Zenless Zone Zero, Genshin Impact,
  Star Rail, Honkai Impact 3rd). The test walks the player through trying the menu and sends me what worked and what
  didn't, since I can't test every game myself (`GameCheck.tsx`). In a confirmed game nothing about the test shows:
  not the row, not the search entries (`menuTestShown` in ingame/data.ts), and the dialog says the game doesn't need it.
- Launch (`Launch.tsx`, page "launch") has the Launch options panel, and For mod makers (`ModMakers.tsx`, page
  "makers") has Mod maker switches (`MigotoSection`), two views of one launch config per game (`useLaunch`) saved
  together 400 ms after the last change; leaving the page sends an edit that is still waiting. They show the game picked in the sidebar,
  with a game picker when more than one game shows. Any setting XXMI Launcher owns (the backend's lock message says
  "in XXMI Launcher" or "Only XXMI Launcher") shows an "Open XXMI Launcher" button next to it. "Start with" is hidden
  for community games. For mod makers also has Files and logs (3DMigoto's log, the shader cache, frame dumps, saved
  mod options; "dev") and Find a hash ("hash"). Log settings in Files and logs goes to Mod maker switches.
- In game (`InGame.tsx`, page "ingame") has Switch skins in game (InGamePanel) and, under Advanced settings, Key list
  in game (KeyListPanel), Reloading mods in game ("reload": reload after every change, reload when you go back to the
  game, and the reload key, a copy of the one under Hotkeys sharing one pref) and a copy of Testing the in-game menu.
- The developer console (`src/dev/console`, a testing tool) opens on Shift+backquote in a gachamod run from source and the demo. Developer console
  under Settings, Feedback and privacy, Log files ("ui.console", default on) turns the key off. Commands that set up
  dummy data say they only work in the browser demo when run in the app.
- `lib/places.ts` gives a message that names a setting or a place a button that opens it. Toasts without a button
  of their own get it by their words, backend messages included ("has no Mods folder yet" gets "Mods folders",
  "IMM manages this mod" gets "Move from IMM"). `placeFor(text)` gives the same button to a note drawn in a page
  (Launch options uses it for a launch config that couldn't load or save).
- `settingsSearch.ts` also registers every section and setting in the global search with the words people use
  ("recycle bin" finds Keep removed mods' files), plus "Open XXMI Launcher" and the AI jobs (only while AI shows).
- Games: XXMI games, then community games (no XXMI support) with one plain line on what differs: they need their own
  3DMigoto loader (a link to it), and games without a GameBanana character category say so once.
- Appearance: theme per game with previews, light or dark for every theme at once ("Match the game" keeps each game's
  look: as Windows is set by default, in every theme; or all dark, all light, or each like its game's menus, Teyvat and Talos-II light, the rest dark; pref "gm.schemeMode"),
  with a per-theme choice under "Match the game", and accent, a swatch or any colour from the picker (the "Theme and colours" panel); Mods layout (four drawn
  previews), layout (density, sidebar side, nav style, buttons), text size, zoom and animations ("Layout, text size and animations");
  themes keep their designed corners (the old Corners option is gone, and a saved "corners" is ignored). Zoom
  (`lib/zoom.ts`, "gm.zoom") scales the whole window with the webview's zoom (CSS zoom on <html> in the browser demo):
  Ctrl+= and Ctrl+- step it, Ctrl+0 resets, the level shows at the top of the window for a moment, and the Zoom row has minus,
  reset and plus buttons. Text size stays separate. Animations are three switches: Interface animations
  ("gm.motion", html[data-motion]), Smooth scrolling ("gm.motion.scroll", html[data-motion-scroll]) and Theme
  background motion ("gm.motion.bg", html[data-motion-bg]: game themes' moving backgrounds and seasonal touches).
  The first start copies Windows' Animation effects into all three; after that only the switches count.
  hardware acceleration with a copy of the rendering log row ("Hardware acceleration and rendering log"). Custom
  themes: list, apply, delete with Undo, import/export as JSON, an editor with a stylesheet box and the list of parts
  it can style, and "Make one with your chatbot" (AI task "theme"). Applying is lib/theme.ts (THEMES).
- What gachamod does by itself has one switch each, all prefs in `automatic.ts` that other areas read. They sit in
  these panels: on Mods, "Mod update checks" (mod updates); on Downloads, "Downloads and
  installing" (archives, every mod in an archive) and under Advanced settings "New mods' files and
  keys" (files gachamod can't place, on-screen toggles for new mods). gachamod's own updates are not a mod setting: their control is under
  About and updates, gachamod updates, above Check now. The prefs: `appUpdateModePref`
  ("app.updateCheck": Install, Only tell me or Off, shown as "Update gachamod automatically"), `modUpdateCheckPref` ("updates.check"), `keepArchivesPref` ("downloads.keep", shown as "Delete downloaded archives")
  and "keys.onScreenOnInstall" (default off). No switch, because nobody expects these to be off: watching the Mods
  folders and the first scan of a session, moving a slow download to another server, looking for new fixers, the hourly
  check of subscribed mods with its message. Mute and turning off mods that need their author are in Fixes (Mods,
  Problems), next to the mods they are about.
- Trash and removed mods: `trashDaysPref` ("trash.days", 0 to 3650, default 0; 0 deletes files at once, the record stays in
  Mods, Trash). Lowering it asks first when files would go now (that can't be undone). `trashPhrase()` finishes a
  sentence about it for LIBRARY's texts ("stay on your PC for 14 days").
- Creators: "Name styles from GameBanana" (`creatorStylesPref`), "Uberstyles on creator pages" (`uberstylesPref`),
  "Creator support links" (`supportLinksPref`, on; creator and mod pages; off also stops reading descriptions for them),
  then followed, favourite, prioritized and blocked lists from prefs `creators`, each name a link to the creator's
  page, an x to remove (setCreatorFlag, with Undo).
- AI helper: off / most useful (default) / everything, the chatbot, and the jobs as buttons.
- About and updates: "About gachamod" (version, data folder, tip jar), "gachamod updates", "Back up or move your
  settings" (export and import) and "Repair, reset or uninstall", which has "Reset gachamod" (asks first). `app_reset` leaves a note in the data folder, the window clears its own
  storage and `app_relaunch` restarts. At the next start, before the database opens, `reset::finish` deletes what
  can be fetched again (downloads, staging, caches, fixers, the GameBanana sign-in), keeps logs and backups, and
  moves everything else (the database, trash, extensions) to `backups/before-reset-<time>/`. Mods folders, games
  and XXMI Launcher are outside the data folder. The confirm says logs and earlier backups stay, and has Show data
  folder and View backups (Settings, Storage, Backups) buttons.
- Every start reads the whole database once (`db.rs`, `check`) and only then makes the day's copy in `backups/`. A damaged
  one goes to `backups/damaged-<time>.sqlite`, the newest whole copy takes its place (a new one when there is none), and
  the player gets a message that stays until it is closed. A file another program holds or a full drive moves nothing.
- "Turning mods on" (turn on new mods, "Another skin already on" per game) also has "Shuffle outfits" (`screens/library/shuffle.ts`, pref "mods.shuffle": off, each Play, once a day at
  the first Play): every character with two or more mods gets one of them on at random and the others off, as one
  change with Undo. Mods hidden as for adults stay out. Also a dice button on Mods and "Shuffle outfits" in search.
  "Reloading the game" (under Advanced settings) has reload after each change and "Reload when you go back" per game.
- Fun extras (`FunSection.tsx`, `lib/fun.ts`), off by default except seasonal touches:
  - Chill mode ("fun.chill", html[data-chill], `styles/fun.css`): the app's own words in lower case. Content keeps
    its case (mod, character, creator and profile names, descriptions, comments, tags, paths, fields); a line that
    mixes both stays as written. Toasts and tips are lowercased whole.
  - Pull button ("fun.pull", `screens/browse/Pull.tsx`), named for the game (Wish, Warp, Signal Search, Convene,
    Headhunt): while it's on it takes Surprise me's place (a gem button with the word in Browse's bar, an icon in
    Home's quick actions; Surprise me stays in its right-click menu) and opens a random mod after a short flash in its star colour.
    3 star: a page of the newest. 4 star: pages 2 to 4 of the most liked. 5 star: the 50 most liked, one pull in
    sixteen, and every 10th pull without one ("fun.pulls" counts). Hidden mods, blocked creators and, when hidden,
    mods for adults stay out.
  - Seasonal touches ("fun.seasonal", `ui/Seasonal.tsx`, scenes in `ui/season`): off, by the date (the default; Halloween from 24
    October, winter from 20 December to 2 January, Valentine's Day on 14 February, Lunar New Year for 15 days), or one
    season all year. A scene on a canvas over the whole window, under every dialog, menu, drawer and toast, drawn on a
    worker thread; it never takes a click. Winter: snow that settles on the title bar and the floor, a string of lights.
    Halloween: fog, embers, bats, eyes in the sidebar's foot, webs, a spider that climbs away from the pointer, pumpkins.
    Valentine's Day: rose petals, a garland of hearts, a love letter flying past. Lunar New Year: flying lanterns, red
    paper, hung lanterns. The logo wears something for each. `looks.ts` draws all of it each theme's way, `tones.ts` has
    the colours. What floats thins out around the pointer, and fades away while the window isn't in use, a game runs or
    Theme background motion is off; what's hung up stays, and no frame is drawn. Console: `season <name|off|setting>`.
  - Your year in mods: a dialog with mods installed this year, the character with the most mods, the creator of
    the most of them and hours played (`lib/playtime.ts` counts from game start to close, "stats.played").
    A "Count play time" row beside it turns the counting off ("stats.playtime", on by default), says what is kept so far and
    resets it with an Undo toast.
  - Mod of the day (`screens/browse/bannerPicks.ts`): where the banner's mod of the day comes from; see Browse.
- The Konami code (arrows, B, A; keyboard or controller) reveals a hidden theme, Clay ("fun.hiddenTheme"), and
  offers to use it. Hidden themes (`ThemeInfo.hidden`) stay out of Appearance until found. On the keyboard, B and A
  that continue the code don't start a search.
- Opening screen (`src/splash`, Settings, General, "Opening screen", localStorage "gm.intro": missing for the
  theme's own, an intro id, or "0" for off): every start plays an intro of 1.2 seconds at most that reveals the app
  (`splash/intros/<id>.ts`). By default it's the intro of the theme in use (a custom theme's base), so it follows the
  game through the theme's "Match the game": New Eridu, Teyvat, Astral Express, Solaris, Talos-II, Starsea, Hyperion,
  Dot Matrix and Default have their own, the rest the plain fade ("Fade" in the list). Default's is grey glass:
  "gachamod" comes into focus in Geist beside a bar in the game's colour, the screen frosts over the app, and the frost clears.
  An intro picked from another theme plays in the theme's colours (`splash/tint.ts`: its background, text, and its
  signal or accent standing in for the intro's gold, blue or yellow), so New Eridu's TV turns on in Teyvat's cream and
  gold. The theme's own intro (a custom theme's base included) never changes. "Use the theme's colours" under the
  picker turns it off (localStorage "gm.introTint" "0"); it shows only while a specific intro is picked.
  Before it the first screen stands in the window, from its first moment until the app's first page is drawn and the intro
  can run: the intro's own first frame, and in the middle the name, a turning ring and one tip in its type (`Intro.first`
  and `splash/first.ts`; on Windows the program shows it, `src-tauri/src/firstscreen.rs`). When it goes only the words and
  the ring fade, and the intro starts from what is left. The app takes every click, key and controller button from the
  intro's first frame on, and the first of them also takes the intro off within 150 ms, from where it is.
  The tips (`splash/tips.ts`: the Konami tip one time in twenty, Ko-fi's, never on the first screen, about one in five) show
  one at a time under a wait of over 1.5 seconds as well: Browse asking GameBanana, Mods reading the folder, Downloads
  while something runs (`ui/WaitTip.tsx`). Interface animations off: the first screen stands still and fades. "Play it" in
  Settings replays the intro. In dev, `?intro=<id>` picks one and `?hold` stops it at its first frame.

### Tools (gone)

There is no Tools screen any more. Its problem lists are on Mods' Problems tab (problems, fixes, conflicts,
key-clashes) and the rest is in Settings under the same ids: In game (ingame, keylist), Mods (packs, others), For mod
makers (dev, migoto, hash) and AI helper (ai). `movedRoute` in `lib/store.ts` sends an old route there: the last page
saved in "gm.view", the extension API's `go`, the dev console's `go`, or a link in an old file or note. A sidebar
order saved with "tools" in it drops it. Ctrl+6 is Settings now, and Ctrl+7 still opens it with no hint. The
palette commands Clear shader cache, Import a .gmod and Share are registered by Settings.

Tools in Mods › Problems lists the fixer programs downloaded for the game (`fixers_list`: tool, file, size, age) with a button
that opens each folder and one that deletes it (`fixers_remove`; it is downloaded again when a mod needs it). Before a
downloaded fixer runs for the first time, and again when the files change, a question names it, who made it and the page
(`screens/tools/FixerConfirm.tsx`, one for all new fixers of a run); Rust runs none without the yes (`fixers_question`,
`fixers_allow`; docs/fixers.md, "Asking first"). gachamod's own fixes never ask. A mod's menu has Run <fixer> under Show
more, for a mod gachamod found nothing wrong with. `screens/tools/FixerCredit.tsx` names the fixer's author, page and
support link wherever a fixer is offered and beside a fix it made. Settings ›
For mod makers › Files and logs has Open buttons for the shader cache and the frame dumps' folder, and after a wipe of the saved mod
options it shows Show copy and Put back for `d3dx_user.ini.wiped.bak`.

The "ingame" panel sets up which characters switch skins without a reload and how the skin menu opens while playing
(docs/ingame.md, section 11): gachamod's own window over the game (`src-tauri/src/overlay.rs`, `screens/ingame/Overlay.tsx`,
window label `overlay`), or a plainer menu the game draws itself (`crates/gacha-core/src/live/menu.rs`), for players who
pick it (exclusive fullscreen needs it). The panel says which one is better and why.

The window over the game has five tabs: My mods (characters and their skins), Keys, Profiles, Browse and Downloads.
Profiles switches, makes, renames, copies and deletes profiles and picks their mods (`OverlayProfiles.tsx`,
`OverlayProfileMods.tsx`, through `profiles/actions.ts`); icon, colour and banner are the app's. Browse and
Downloads are the app's own `GbBrowser`, `ModDrawer`, `CreatorPage` and `Downloads`, running on that window's own
page history. A change to those shows in the menu too, so check both. Pages the menu doesn't have open in the main
window (`skinMenu.openInApp`, event `app-go`, handled in `App.tsx`).

The key list (`crates/gacha-core/src/keylist.rs`, `lib/api/keylist.ts`, docs/ingame.md "The key list") shows each
mod's toggle keys while playing: the Keys tab of the window over the game (F8 by default), where a click on a key
rebinds it, or a panel the game draws in its top right corner (`live/menu.rs`). A mod that is on is never missing there:
who is on screen only decides who comes first. Its settings and the pick per mod are in the Key list panel on Settings › In game.

Other apps' keys (`crates/gacha-core/src/otherkeys.rs`, `lib/api/otherkeys.ts`, `screens/ingame/otherKeys.ts`,
docs/other-app-keys.md): recorders like Medal listen for keys in every app, so Medal's screenshot key F7 fires
together with the skin menu. gachamod reads those apps' settings and, when one of their keys is also the skin menu
key, the key list key or a profile hotkey, says so in a toast at start and when a game starts, and in a note in the
panel (`KeyClashNote`). "Use F9" moves gachamod's key in every game that used the old one; "Keep F7" stops the
question. For Medal the note also has "Change Medal's key": Medal gets the free key and gachamod keeps its own. That
writes one value in Medal's database, only while Medal is closed, after a copy of the database
(`medal-<user id>.db.gachamod.bak` next to it). No other app's settings are written. Under the key that opens the menu (`KeptKeys`, in Settings › In game and Settings › Hotkeys) every kept
choice is listed with "Ask again" (`otherkeys_kept`), and the copy of Medal's settings is listed with its folder, size
and "Show backup" (`otherkeys_copies`). The toast after changing Medal's key has the same button. In the menu over the
game the tags in a mod's details are buttons that fill the search box, which also matches tags.

### Storage

Settings › Storage (`screens/settings/Storage.tsx`, `crates/gacha-core/src/storage.rs`, `lib/api/storage.ts`) shows where
disk space goes. `storage_measure(false)` reads mod sizes from the library at once; `storage_measure(true)` then walks
the rest on a blocking thread, sending `storage-progress {step, game}` so the wait names what it reads ("Comparing ZZZ
mods that look alike"). Skip calls `storage_cancel`, and the report comes back with what it has (`complete` false).
The first measure starts when the page first shows (Settings draws every page at once, so not when Settings opens),
or when a search draws one of its panels. The report stays for the session; "Measure again" redoes it, and mod changes from anywhere (`onPublish`) keep its mods
current.

What it counts, per game: mods on and off (from the scan), the trash (`<data>/trash/<game>`), kept archives and
unfinished downloads (`<data>/downloads/<game>`), backups of mod files (by their manifest's game), fix tools, the
loader folder's ShaderCache, FrameAnalysis dumps, d3d11_log.txt and the rest of it without Mods (left out when the
loader sits in the game folder), the "gachamod live" folder of menu pictures in Mods (`live-menu`), the author's copies of
changed mod files (`originals`, counted with backups), and mods another manager keeps outside Mods (`migrate::detect`).
Shared by all games: the database, thumbnails, other caches, logs, unpacked downloads, extensions and their saved data,
removed mods' pictures, profile pictures (`media`), game icons, settings and database backups, the removed extensions
(`extensions-trash`), the AI folder (`ai`), the GameBanana sign-in (`login`: `gb-login` and `gb-session.bin`), XXMI
install downloads (`setup`), what No Reload Mod Manager left (`nrmm-trash`, `trash/nrmm`), and each other file or folder
in the data folder as its own named `other` row that opens by itself, XXMI Launcher without the importer and Mods folders, the window's browser profile (the
`EBWebView` folder under the local app data folder) as two rows: "Window cache" (`webview`, the cache folders listed in
`WEBVIEW_CACHES`) and "Window data" (`webview-data`, the rest: saved page data, WebView2's components and crash
reports), and one row the page adds itself, "Saved online data": the caches the window keeps in localStorage
(`lib/cacheKeys.ts` lists the keys; Clear removes only those).

What gachamod can make again has a Clear (`storage_clear`, gacha-core `storage::clear`): thumbnails, other caches (pack
pictures), unpacked downloads (not while a download is in the queue, and not files written in the last 10 minutes), game
icons, the 3DMigoto log (disabled while the game runs), old logs (`logs-old`: the old log, crash files already sent
and rendering incidents; the logs in use and unsent crash files stay), what an XXMI install left in `xxmi-setup`
(`setup`), what No Reload Mod Manager left (`nrmm-trash`, to the Recycle Bin), and the window cache. That one is a note
(`<data>/webview-clear.pending`) that `storage::on_start` carries out at the next start, before the window opens, since
the window holds its files open; the toast offers Restart. It deletes only cache folders of the profile, never saved page
data. Copies that guard against data loss ask first: "Clear all" for the author's copies (Put back original files can't
restore those mods afterwards) and for extension data. "Clear unused" deletes only the copies of mods that are in neither
the library nor the trash, the saved data of extensions that aren't installed, and profile pictures no profile uses.
A mod's original copies also go when its record is forgotten for good (`originals::forget`, from
`forget_if_unused`), and an extension's saved data goes once the extension and its trash copy are gone.
The setting `storage.trim` (default on, under Picture and window caches) deletes thumbnails not made in the last 60 days and
pack pictures older than 30 days at start (`storage::prune_caches`); both are made again when needed. The same setting
lets `leftovers.rs` remove, a minute after start, the temporary files a crash or power cut left behind: atomic-write
temp files in Mods, importer and XXMI folders, `.part` and temp files in the data folder, sign-in cookie copies, setup
and fixer scratch, exports beside a picked path (noted in `temp-files.txt` while written) and old fixer logs and
update installers in the system temp folder. Only gachamod's own names older than 10 minutes go; the module lists
what it leaves alone and why.

The setting `storage.window-cache` ("Window cache limit", under Picture and window caches) caps the window cache: 100, 250
(the default) or 500 MB, or "auto" for WebView2's own size (from the free space on the drive; on a PC with plenty free,
each of its two caches, HTTP and compiled scripts, grows to about 320 MB). src-tauri passes three quarters of the limit
as `--disk-cache-size` to every window (`storage::window_cache_flag`); the app's compiled scripts take a few MB outside
development, so the two together stay under the limit. A minute after start, a thread measures the cache folders once;
over the limit, it writes the clear note with the biggest folders to delete until the rest fits
(`storage::queue_window_cache_trim`), which catches a WebView2 that ignores the flag and the dev server's scripts
piling up under `npm run app`. A note with folder lines deletes only those (only names from `WEBVIEW_CACHES` count); a
note with just the profile is a full Clear, which a trim never replaces. Changing the limit runs the same check
(`storage_clear` kind `webview-trim`, measured without holding the database) and toasts how much the next start frees,
with Restart. Each choice's hint says what it does to speed.

- Panel "disk": the total, a game picker, and a breakdown by category (rows open to their items, each with Show in
  Explorer and its cleanup), by game (a row picks that game) or by character (a row opens Mods on that character).
- Panel "disk-big": the biggest mods, all or only the ones that are off, with open, Show in Explorer and Move to trash
  (`removeMods`, which asks first only when files would be deleted for good; with no GameBanana link and no kept
  files it offers no Undo, and for a mix it says how many stay gone). Ctrl+click,
  Shift+click or Ctrl+A select several for one Move to trash; the Backups panel selects the same way for one Move to
  Recycle Bin. Each row's
  picture is the library's `Preview` with the mod's `preview`, `thumb` and `nsfw` from the report, so a mod whose
  `thumb` is null (a GameBanana URL, a GIF, a small picture, a thumbnail not made yet) still shows its picture.
- Panel "disk-cache" (under Advanced settings, with "disk-backups"): Picture and window caches, the two settings above.
- Panel "disk-dupes": mods installed twice. "same": the files match byte for byte, leaving out dot files (the sidecar)
  and `preview.*` pictures; candidates are grouped by file names and sizes first, and only those are hashed.
  "download": the same GameBanana file and variant installed twice with files that differ now (sub-mods and their
  parents never count). IMM's folders, links to other managers' folders and mod folders inside another mod's folder
  are left out. The copy that stays is the newest of those that are on, else the
  newest. "Keep newest" sends the others to the trash as "replaced" (`storage_remove_copies`), so they wait at least
  10 minutes even when "trash.days" is 0 and Undo puts them back. "Keep one of each" does every "same" group.
- Suggestions show only after a full measure and only past a size: kept archives over 500 MB (Move to Recycle Bin,
  and a button to the archive setting while archives are kept), trash past "trash.days" over 50 MB (Delete now, as
  the setting says), a shader cache over 1 GB, frame dumps over 200 MB, a 3DMigoto log over 100 MB (Log settings),
  another manager's mods over 500 MB (Move them in). Each hides with its x and comes back only once its size has
  doubled (localStorage "gm.storage.tips"). "Show n hidden suggestions" brings the hidden ones back. Every row has a
  tip and a button to where it is managed (Extensions, Fixes, Log files, GameBanana, AI helper, XXMI Launcher).
- Archives go to the Recycle Bin (`storage_recycle_archives`), never the ones a download in the queue uses, .part
  files, or files written in the last two minutes. The shader cache and frame dumps use the `dev_` commands.
- Settings, Mods, Trash and removed mods has a "View storage" button here, and the trash rows here open Mods, Trash
  and the trash setting.

Left out on purpose: "unused for a long time" (the library doesn't record when a mod was last on, and a guess from
the install date would be wrong), deleting backups from the cleanup suggestions (they are what Undo restores; the
Backups panel moves picked ones to the Recycle Bin), and emptying the whole trash from here (Mods, Trash does that with each mod in view).

### The AI helper

No API key and no account. The helper writes a prompt for the chatbot the user already uses (`chatbotPref`: ChatGPT,
Claude, Gemini, Copilot, Grok or another one with an optional web address), copies it and opens the chatbot. ChatGPT
(`chatgpt.com/?q=`), Claude (`claude.ai/new?q=`) and Grok (`grok.com/?q=`) get the prompt in the link when it fits
(7000 characters); the rest open the site and the user pastes. The user pastes the answer back.

A chat CLI on this PC skips the copying. Each one belongs to a chatbot on the same plan: Claude Code to Claude, Codex to
ChatGPT, Antigravity (`agy`) and then Gemini CLI to Gemini (`ai_clis`, found on PATH and in the usual install folders,
including `%LOCALAPPDATA%\agy\bin`). gachamod never installs one. Picking that chatbot asks its CLI whenever it's found;
"Ask Codex on this PC" in Settings (`aiCliPref`, on by default, shown only when the CLI is found) turns that off to use
the API key or the website. Claude Code is the exception: it's off by default and has its own switch
(`aiClaudeCodePref`), whose hint says turning it on is at the user's own risk under Anthropic's terms (see below). Until
it's on, Claude Code counts as not found (`allowedClis`), and Settings never suggests installing it. Chatbots whose CLI
may answer are listed first and picked by default when nothing else was chosen. The helper runs it headless in an empty
folder (`%APPDATA%\app.gachamod.desktop\ai`) with the prompt on stdin, and the answer streams into the window
(`ai-chunk` events), then reads like a pasted one. It answers on the plan the user signed in with: API-key variables are
removed from its environment, so nothing is billed per use and nothing goes through a server. Claude Code runs Sonnet
(or the model picked) with no tools, settings, hooks, MCP servers, slash commands or session, and the helper's rules as
its whole system prompt. Antigravity has no system prompt flag, so the rules head the message, sent as one stream-json
line with auto-update turned off. Stop (or closing the window) ends the run and its process tree; a run gives up after
10 minutes. A CLI that isn't signed in gets a Sign in button that opens it in a console window (`codex login` for Codex,
plain `agy` for Antigravity, which opens Google's sign-in in the browser). Code: `crates/gacha-core/src/chat_cli.rs`,
`src-tauri/src/commands/ai.rs`.

Without a CLI, Claude, ChatGPT and Gemini can still answer in the app with the user's own API key ("API keys" in
Settings, and under the helper's chatbot picker for the picked chatbot, one state): a free key from Google AI Studio
for Gemini, a Claude Console key for Claude, an OpenAI key for ChatGPT. Claude and OpenAI keys are billed to the user's
account per token; the field says so. Settings shows the picked chatbot's key (Gemini's free one for a chatbot without
a key) and every saved one, so any can be removed. A key is checked with its provider before it's saved, stored
encrypted for the Windows user (DPAPI, `<data>/ai/<gemini|claude|openai>.key`, `api_keys.rs`) and never sent back to
the UI (`ai_keys` lists which are saved). With a key saved, its chatbot is picked by default when no CLI is found and
answers like a CLI, streaming. Gemini uses `streamGenerateContent` on `gemini-flash-latest` (another Flash model from
the model list if that one is gone). Claude uses the Messages API (`anthropic-version: 2026-10-21`) on the
newest Claude Opus by default, with adaptive thinking shown as summaries, the picked effort, and Anthropic's server-side refusal fallback
on the models that take it; a model that refuses those options (an older one typed in) is asked again without them.
OpenAI uses the Responses API on the newest Terra by default (`store: false`, reasoning summaries and the picked effort);
a summary, effort or streaming request the model or an unverified organization refuses is sent again without it, and
a default model the key can't use is swapped for the next newest Terra, Luna, Sol or mini model it lists. No model
version is written in the app: the choices are kinds ("opus", "luna"), and `claude_api.rs` and `openai_api.rs` take
the newest of the kind from the provider's model list, read again every 6 hours. Each provider's
errors become the same problems: a rejected key, a rate or daily limit with its reset time, no credit left (with an Add
credit button to the billing page), a refused prompt, busy servers.
Free Gemini keys have a daily limit and Google may use what's sent to improve its models; the field says so. A CLI on
this PC still wins over the key while "Ask ... on this PC" is on. Code: `crates/gacha-core/src/api_keys.rs`,
`gemini_api.rs`, `claude_api.rs`, `openai_api.rs`, `src/screens/ai/ApiKey.tsx`.

When the picked chatbot's CLI isn't found, Settings says what installing it does and has a Get button that opens the
CLI's official install steps (`CLI_INSTALL` in `lib/ai.ts`). Claude gets no such hint; its API key is the way offered.

What the providers allow (checked 2026-12-02): Google's Antigravity FAQ permits running the unmodified `agy -p` from
another program as long as the app never touches its credentials. Anthropic doesn't permit third-party developers to
"route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users" and doesn't address an app
that runs the user's own `claude -p`, which is why Claude Code stays off until the user turns it on. OpenAI's Codex
docs point automation to API keys and don't address it either. All three allow the user's own API key.

An answer that comes back in the app gets a longer prompt and reference files (`screens/ai/context.ts`, `TaskInput.rich`);
a pasted one stays short. A theme gets every stylesheet in the app (loaded only then, as text, through
`import.meta.glob`), the screen showing now as HTML cut down to its structure (no images, links or icon shapes, long
lists cut, explicit words swapped while hiding is on) and the custom theme showing, if any. Mod jobs get a "draws"
column (each mod's TextureOverride section names) and the GameBanana uploader, plus each mod's file list and its ini
and text files (`ai_mod_files`, at most 6 MB of text for the whole job, less per mod when there are many). The keys job
gets the whole inis next to its outline; a question with no mods picked, and mod ideas, get the whole library. Each run
has its own folder under `<data>/ai`, deleted afterwards. Claude Code (`--tools Read,Glob,Grep`) and Gemini CLI (plan
mode) read the files there with read-only tools; Codex, Antigravity and the API keys get as much as fits pasted after
the request (300 thousand characters for Codex, 400 thousand for the free Gemini key, 200 thousand for the rest, since
Claude and OpenAI keys pay per token), the rest named as left out. Only the CLI's last message is the
answer, and the window says which file it's reading meanwhile (`ai-status`). Mod files are copies, so no chatbot ever
works inside the Mods folder. Code: `crates/gacha-core/src/ai_files.rs`.

Each tool that answers in the app has its own model and thinking level ("Model and thinking" under the helper's chatbot
picker and in Settings > AI helper, one state in the `ai.run` setting, `screens/ai/RunOptions.tsx`). Claude Code takes
`--model` (Sonnet by default, Opus, Haiku, Fable or a typed name) and `--effort` (low to max); Codex `-m` and
`model_reasoning_effort`; Gemini CLI `-m` (auto, pro, flash, flash-lite or a name); the Gemini key a model name and a
thinking level, sent as `thinkingLevel` (Gemini 3), then `thinkingBudget` (2.5), then without either when Google
refuses one. Antigravity has neither option. A typed model name goes on the command line only when it looks like one.
An older Claude Code that refuses `--effort` or `--thinking-display` is asked again without them.

Under the answer, a closed line sums up the run ("Read 9 files, some at the same time, 41K tokens, 38s") and opens to
the model, the most it held at once against its context window, tokens read (and how many came from the cache) and
written (and how many were thinking), rounds and time, every step by round, and the thinking as it streams. Tool calls
the model asked for together share a round (`ai-status` carries `round`). Thinking comes as `ai-think` events: Claude
Code's summaries (`--thinking-display summarized`, since printed runs leave thinking out), Codex's reasoning items and
Gemini's thought summaries (`includeThoughts`). Each tool reports different things, so a line shows only when its tool
gave it. The window remembers for the session whether the details were open.

- Every prompt asks for one ```json block in a fixed shape. `screens/ai/tasks.ts` reads it strictly: a reply that
  isn't that shape is refused with a plain reason; single entries that don't fit (an unknown mod number, a character
  the game doesn't have) are left out and listed. The window shows every change (before and after) before Apply.
- Before copying, the window lists what the prompt shares ("Names, folder names, characters and tags of 12 mods");
  "See the prompt" shows all of it. File contents are never sent.
- Adult mods (`aiHideAdultPref`, on by default; `hideFromAi`: marked for adults or explicit words in the name, folder
  or tags) are left out of mod lists without a word. Nothing in a prompt or the helper window says whether a mod is
  for adults: it doesn't matter for these jobs, and chatbots refuse a whole request over it. The toggles task still sends their ini outlines, without
  the mod's name, and swaps explicit words in file, section and key names for "Alt" (`neutralName`), mapping the
  answer back. A request where every mod is left out stops with a note and a button to the setting.
- Tasks (`AiTask.kind`): "mods" (goals: tidy names, set characters, add tags, or free text; applies
  through `library.updateMeta` with one Undo step and then lists what changed), "custom" (free text plus the picked
  mods; an answer and optional changes), "keys-offscreen" (the mods' key sections; the answer names the sections
  that draw the character and is applied through `modKeys.onScreen` with Undo; its `note` says it takes a strong
  chatbot), "recommend" (`detail` from lib/recommend.ts; ideas open as Browse
  searches or GameBanana pages), "theme" (a description; the prompt carries the tokens, how a game theme is built
  and the map of the window's parts, and asks for a stylesheet at that depth in a css block after the json one. An
  answer cut off partway applies up to its last whole rule, and the next answer can be pasted after it ("Paste the
  rest"). The answer is validated with `validateCustomTheme` and saved as a custom theme with Undo).
- Visibility (`aiShowPref`, "ai.show"): "off" hides every AI element (buttons, menu items, search entries, the
  first-run card, the helper itself); "useful" (default) shows entry points that save real work; "all" adds
  extras. Every entry point checks `aiShown("useful" | "extra")`.
- First-run card: once, 10 seconds into a start after the first five, a small card (not a modal) bottom
  right, only while no message stands there, no window is open and nothing to press lies under it (`hasRoom`), with what the helper does, chatbots to pick (apps found on this PC first, from
  `ai_chatbots_installed`, which only checks known folders under %LOCALAPPDATA%), "No thanks" (hides it for good,
  "ai.intro") and "Turn AI off". It never mentions subscriptions.

## Themes (THEME)

- Tokens and kit classes listed in `styles/base.css` and `styles/kit.css`. The rail, sidebar and title bar are part
  of the theme (`styles/shell.css`).
- Default (`themes/default.css`): grey glass, dark and light. The window is greys with no colour in them; the game's
  banner sits behind it (`lib/gameArt.ts` sets `--game-art` and `html[data-art]`), blurred and turned grey so only
  its light and shadow show. The title bar and sidebar sit on it, and the screen is a pane with rounded corners and
  a gap around it. The page header stays at the top and turns to glass once the page scrolls. Menus, tips, toasts,
  the search box, drawers, dialogs and Home's banner strip blur what's behind them, with a faint grain; a blurred
  part inside a rounded box takes that box's corners. The main action is light on dark (dark on light). The game's
  colour is one small mark: the bar on the open view and on the profile in use (`--game-accent-hi` on dark,
  `--game-accent-dk` on light), so the theme reads the same for every game. Geist for text (450 body, 550
  controls, 600 to 650 titles), a soft light under the pointer on hover (`lib/reveal.ts`, only with interface
  animations on). Without hardware acceleration (`html[data-gpu="off"]`) the art and blur go and the surfaces stay
  solid.
- Dot Matrix (`dot`, [theme-dot.md](theme-dot.md)): a monochrome device look, black slabs on a dot grid with dot-matrix
  titles, mono caps labels and one signal dot (red, or the game's colour or any colour picked under Accent). Its own
  identity, not a copy of any product.
- Hethereau (`nte`, [theme-nte.md](theme-nte.md)): Neverness to Everness' menus: near black with the game's name pressed
  into it and a crimson tape across, light grey pills, hot pink for the picked tab, titles that lean.
- Silvernia (`sp`, [theme-sp.md](theme-sp.md)): Silver Palace's menus: warm black plates in brass frames, gold bars with
  pointed ends, ivory for what is picked, a serif face.
- Hyperion (`hi3`, [theme-hi3.md](theme-hi3.md)): Honkai Impact 3rd's menus of today: smoked sheets in broken outlines
  over a dim scene, white for what is picked, characters on leaning cards with a white frame that turns yellow, blue
  pop-ups with cyan brackets. Its accents are the six Valkyrie types. A character's card gets one of three colours by her
  name (`toneOf` in `lib/portraits.ts`, `data-tone`), and `data-on` counts the mods that are on.
- New Eridu (`zzz`): the Zenless Zone Zero menu style, as close as CSS allows, for every kit class, the shell and
  common screen patterns (cards, grids, drawers, dialogs, chips, toggles, page headers, empty states, toasts).
  Applies when the current game is Zenless Zone Zero (or when picked in Settings).
- Fonts: bundle OFL fonts as woff2 under `styles/fonts/` with their licence files (install from npm @fontsource
  packages and copy, or download from Google Fonts' GitHub); never load fonts from the network at runtime.
- A window has one filled button. A ghost or secondary button beside it in the foot (`.dialog-f`) is words or an outline in every theme
  (`styles/foot.test.ts`).
- `lib/theme.ts` owns applying themes; `ui/GameBadge.tsx` markup may change for the rail's look.
- Every theme works fully light and fully dark. A theme whose own look mixes the two (Talos-II's charcoal stage on
  light sheets) gets `html[data-full]` when Appearance asks for all light or all dark, and draws one material
  throughout. Teyvat at night turns its cream sheets to navy (`themes/gi-night.css`).
- Custom themes: a base theme, token values, a layout and up to 160,000 characters of CSS, as much as a game theme
  uses. `scopeCss` reads the CSS with the browser's parser and puts every rule under `:root[data-custom]`, so plain
  `.btn { }` rules apply only while that theme is on and win over its base. `lib/theme-anatomy.ts` is the map of
  parts a theme can style, used by the chatbot prompt and the editor; its test checks every class in it still exists.
- Custom theme cards, in Theme and colours and in Custom themes, delete with their bin button, the Delete key or the
  menu's last entry, with Undo. They rename in place: a double-click on the name, a slow second click on the theme in
  use, F2 or the menu's Rename. Games that used the theme go back to Match the game. A package's theme removes the
  package. The editor's Edit as text box holds the settings as indented JSON and leaves the stylesheet to its own box;
  it also reads one-line JSON with `css` inside, or settings followed by plain CSS (`settings/themeSource.ts`), and
  keeps text that doesn't read, with the line to check, until it's fixed or reset.

## Extensions (EXTENSIONS)

The package format, the page API and the repo layout are in [extensions.md](extensions.md). The public list is the
repo imanimal/gachamod-extensions (public, served from raw.githubusercontent.com). `extensions-repo/` here is the copy
it started from; the demo and tests use its example packages. Its `docs/extensions.md` must match ours (a test checks),
so push that copy to the public repo when the docs change.

- Extensions page (`view: "extensions"`, not in the sidebar): reached from Settings, Extensions, from Get more themes
  under Custom themes and from search. Tabs Available and Installed (`tab: "installed"`), a filter for All, Themes
  and Extensions, search (`/`), Refresh, Install from file, Make one, How to make one and a More menu (Install a package
  folder, Make one with a chatbot, Link a folder, Share a package, How to make one, Extension lists).
- Available cards: Install, Update (when the list has a newer version) or an Installed tag that opens Installed.
  Each card says what the package can reach before it's installed. Installed cards: Update, an on/off toggle and a
  menu (Open folder, Reload pages for linked folders, Homepage, Remove). Tags for its tab, page and themes open them.
- Install, update, remove and turning a package off all toast with Undo. Replaced and removed copies go to the app's
  trash for 14 days.
- Theme packages add their themes to Custom themes (`pkg` set to the package id); they leave with the package. A
  custom theme's menu has Share to the theme list (packs it and opens the submission page).
- Pages run in `ExtensionFrame`: a sandboxed iframe. In the app it loads `http://gmext.localhost/<id>/<file>`
  (Rust serves the package files with a CSP and the bridge script first); in the demo it gets one HTML string.
  `extension-bridge.js` is `window.gachamod`; the frame answers its calls after checking permissions, and Rust checks
  `net`, `files` and `manage` again. The two talk over a message port the page sends with the key it was served with
  (`new_page_key`, good once), so a site or another package's page in the same frame can't speak for the extension.
- What the player agreed to is kept per package (`State::agreed`, `State::taken` in `extensions.state`), one key per
  permission and per app in `needs` (`app_key`: the name with every path and link). `Installed::pending` is what a package asks for beyond that; while there is any, it's off, wherever it came
  from: a list, a file, a linked folder that changed, the AI helper. `AskExtension.tsx` is the one window that asks:
  before installing one that changes things or can start an app, one from a file or a linked folder, and when something new
  is asked for. The
  Permissions submenu in an extension's menu takes one away by itself (`extensions_allow`).
- `permissions.manage` ("mods", "options", "profiles", "install", "menu"): `gate.ts` lets a call through (the ability, a
  click or key press in the page, a page on screen, 4 changes a second, 50 mods), `acts.ts` does it, `extensions/manage.rs`
  checks the ability, the game, the ids and the pace again and runs the app's own function. Each change is one step in
  the undo list with the extension's name (`Op.named`) and a toast with Undo. `install` shows gachamod's own window with
  the mod, the file and the extension's name before anything is queued. Mods the player hides are in no list and can't
  be changed. A flood of calls is refused past 300 a second or 200 waiting (`Line`).
- `menus`: entries in the menus of mods and characters (`screens/extensions/menus.ts`), drawn from the installed list
  alone, so no extension code runs for a menu. An entry opens the page it names in a panel (`ExtPanel.tsx`) or the
  extension's own page, with `{ menu, mods, character }` in the context. More than 3 go in a submenu.
- Making one: the AI helper's task "extension" (`screens/ai/extensionTask.ts`) sends docs/extensions.md up to "Making one"
  and takes `{ files: { path: text } }`; `extensions/made.rs` checks it like any package and for what the page's rules would
  block silently, and keeps it in `<data>/extensions/.made/<id>`, linked. "Fix this" sends a refused answer, script errors
  or refused calls back; "Change it" sends the files and the earlier wishes. With AI off the same window has only Copy
  instructions, Paste and Pick a .zip. Entry points: Extensions, Settings (Extensions, AI helper), search.
- Character tabs show after the app's own tabs on each character page (`tab: "ext:<id>"`). Pages get a sidebar
  entry after the views (`view: "extensions", ext: id`).
- `needs`: when a required app is missing, the tab or page shows a note with a button to get it. `openApp`, `openUrl` and `go`
  take a click or key press in the page.
- Settings, Extensions: count and Browse extensions, Extension lists (extra `index.json` links, setting
  `extensions.sources`), Make your own (How to, Link a folder, Share).

## The window (shell)

- Title bar (`shell/Titlebar.tsx`): Back and Forward, the breadcrumb, then "Search anything" in the middle of the
  window (opens the palette, Ctrl+K), then what a running game loads, Undo, Redo, Help and the window keys. Both sides stay
  empty enough to drag the window. The search box grows in from a key when the app opens and after the first setup; on a
  narrow window it narrows before the breadcrumb does, and sits right of the middle so the breadcrumb gets the room.
- Back and Forward (`lib/store.ts`) bring a page back as it was left: scrolled to the same spot, panes that scroll by
  themselves too (marked `data-keep-scroll`, like a Settings page or the Mods list), and Settings on the same page and
  search (`keepOnPage`). So a link to a setting, then Back, lands where the link was.
- The title bar (`shell/Activity.tsx`) shows a running game loading a change of mods, with the seconds left, and Restart gachamod when several
  of its own jobs stand still for a minute. Nothing else gachamod works on: no list of waits (owner, 2026-12-25). On screen, waits use the
  kit's `Waiting` (a line saying what it's for, a counter after 3 seconds, and past 10 seconds what holds it, only where that is known).
  Network requests time out (30 seconds without an answer) so a dead connection becomes an error instead of a wait.
- What a press shows (`lib/clickWait.ts`, `ui/ring.ts`), the same in the app, the menu over the game and gachamod setup:
  - From 0.1 s what was pressed greys out and carries the ring: in its icon's place, before the first letter when it has
    none (the words slide over inside its padding, or hide where there's no room), in a switch's knob (it flips at once),
    on a card's picture, where the pointer was on a row. Nothing changes size. The ring fills when the work counts.
  - From 1 s a pill where the messages show says what it's doing ("Bringing in mods, 12 of 24", what can hold it up past
    10 s) and turns into the message that says how it went. It comes at 0.1 s when what was pressed is gone (a menu
    item, a closed window) or there was nothing (a shortcut, the controller, a drop, a link). Never for starting or closing a game: the Play
    button says that itself.
  - The end closes the ring into a tick for 0.7 s; a failure takes it away at once. A failure whose handler threw it
    away is still said (`onUntold`). Pressing it again meanwhile pulses the ring and starts nothing.
  - How it knows: the input event gives its press the turn until the browser's next task, and again when its work answers
    or a short timer, frame or browser promise of it comes back. `trackCall` (every backend call), `getJson` and patched
    `fetch` tie what starts in that turn to the press. A page loading, a timer and a check in the background have no turn.
  - What to write yourself: nothing, for a call. `track(promise, what, hold)` for long work that is neither a call nor a
    request, `joins(promise)` when a press asks for something that runs already, `background(f)` for a list read again,
    `opened` in a layout effect of anything that opens (its parts' loading isn't the click's), `actsFor(el)` when the
    pressed thing goes away and acts for another, `pressed(keys, f)` for input without an event, `stillBusy()` in a
    handler that does one thing at a time.
- How far a wait is (`lib/progress.ts`, gacha-core `progress.rs`): a command whose work has a count (mods renamed
  in a profile switch, folders read in a rescan) runs through `blocking_job("its_command", ...)` and goes over them
  with `progress::each(mods)` (or `count(done, total)`; `step` for weights that aren't things, `part` gives a stage its
  slice). The window hears `work-progress` { key, value, done, total }; `useProgress("its_command")` returns 0..1 while
  that call runs and `stepsOf` the numbers. The ring and the pill of what was pressed show it by themselves; a button,
  chip or row can also fill from the left (kit `Button progress`, or `Fill` as the last child of anything else), like
  its line in what's running. Loops the UI runs itself pass their own done/total. No count, no fill: the ring turns,
  never a fill that guesses from time.
- Help menu: Keyboard and controller shortcuts (?), Search anything, Report a problem (GitHub issues).
- A controller's buttons are drawn, never spelled out (`ui/padGlyphs.ts` the shapes, `ui/Pad.tsx` the components,
  `ui/pad.css`). Our own shapes; Sony's pads get cross, circle, L1, Create and so on, every other one Xbox's names
  (`padKindOf` in `lib/pad.ts`). The words stay as the picture's name for screen readers (`padWords`).
  - An explanation uses `PadKeys` (lists of shortcuts in `lib/keys.ts` hold buttons beside keys) or `KeyCap` for a readable
    key that may be a controller's ("Pad LB+Pad A": a mod's toggles, key clashes, Menu keys). `PadMap` is a picture of the
    whole controller with a word for each used button: Xelu's drawing (CC0, `ui/padDiagrams.ts`), an Xbox or a PlayStation
    controller, its lines in the theme's ink and the used buttons filled under them. A tip ends with the buttons in `data-pad-tip` while one is connected.
  - `PadHint` (or `pad` on the kit's Button and IconButton) lies on the control a button presses, only while a controller is
    connected: LB and RB on the pages they open or at the ends of a row of tabs, Y in the search's key, X on the focused
    card's button, B on Back or the top window's Close, Menu on Play, View + Y on the newest message. It's laid over the
    edge, so nothing moves, shrinks or loses a letter. The search key, Ctrl K and the keys along the bottom of the menu over
    the game and the search window swap places with it.
  - The last input counts: a key, a click, the wheel or 12 px of mouse travel fades the hints, the next press on the
    controller brings them back. A page hears of a controller at its first press (the browser's rule). Opening the menu over
    the game counts a connected one as in use again.
  - A theme that draws its own keycaps sets the `--padb-*` colours, line weights and corners next to them in its own file.
- Sidebar views, Ctrl+1 to Ctrl+6 (`KEY_VIEWS` in `shell/names.ts`): Home, Browse, Mods, Downloads,
  Profiles, Settings. Profiles has no view button: its list sits under the views, with "Manage profiles"
  (Ctrl+5) in its header and "New profile" at the end. Views are off until a game has a Mods folder.
- Pictures in lists load ahead of the scroll (`ui/LazyImg.tsx`): up to three screens ahead in the way the page last
  scrolled and one behind, closest first. At most 24 web pictures not on screen yet load at once, and 64 in all (16
  and 48 for local files). A load whose picture moves out of reach is cancelled. Mods and Browse draw their
  cards three screens ahead for this. GameBanana cards take the smallest copy that covers the card at the screen's
  pixel density (`imageToCover`); the 800 copy is for the drawer.
- Game switcher in the sidebar: the shown games' icons on one row; when they don't fit, the last slot is "+N",
  which opens the switch menu.
- Wheel scrolling (`lib/smoothScroll.ts`), the same in every scrolling box of every screen: a wheel gesture stays
  with the box it started on. Scrolling a page past a list or a row of cards keeps scrolling the page, also a notch
  at a time with pauses under 1.5 s. The box under the pointer takes over once the pointer moves, after a longer
  pause, on a click or key press, or when a drawer or window covers the box. A box that runs out of room keeps the
  rest of a fast spin; after a 450 ms pause the wheel goes on to the box around it (not past
  `overscroll-behavior: contain`). Rows marked `data-side-scroll` take an up-and-down wheel as left and right. Each
  notch glides over about 250 ms instead of jumping (off when Smooth scrolling is off). Touchpads keep their own
  scrolling except over sideways rows, and anything that handles the wheel itself is left alone.
