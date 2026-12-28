# Other mod managers

Every mod manager for 3DMigoto and XXMI games found on 2026-12-21: GameBanana's Tools sections of every supported game
(Genshin 8552, Star Rail 18366, ZZZ 19567, WuWa 20357, HI3 10349, Endfield 21842, and the community games), GitHub
searches ("mod manager" with each game, "3dmigoto mod manager", "xxmi mod manager", "d3dxSkinManage"), Caimogu and
NexusMods (none of these games has a Vortex extension or a Nexus-only manager). Formats come from each manager's source
where it is public, else from its GameBanana page.

How bringing them in works: docs/spec.md, "Moving from other managers". Code: per-mod files `managers.rs`, managers
that keep mods or presets elsewhere `migrate.rs` and `migrate/readers.rs`, IMM `imm.rs`, NRMM `nrmm.rs`. Fake libraries
for each: `fixtures.rs` and `fixtures/managers.rs` (key in the Fixture column); `migrate/fixture_tests.rs` brings each
one in and takes it back. The Testing page's "Start as if moving from" opens a sandbox copy holding one of them.

"In Mods, DISABLED": the mods stay in the importer's Mods folder and the manager turns one off by renaming its folder
with a DISABLED prefix. gachamod reads those as they are, so moving from them needs nothing but a scan; what such a
manager knows beyond the folder (names, links, presets) is listed where gachamod reads it.

## Imported

None of these programs has been run for this. "Its code" means every file and key gachamod reads was looked up on 2026-12-22 or
2026-12-27 in the code of the version named; "its program file" means the same from the program, read without starting it, for the
ones without public code. No library a real player filled has been read. Tests for what the code showed: `migrate/shape_tests.rs`
and `migrate/store_tests.rs`.

What still doesn't come over from a manager listed here:
- HoyoModManagerGo: keys changed there and textures swapped there, for a mod that is off (one that is on has them in its copy).
- Integrated Mod Manager (uyujkk): saved states of a mod other than the one put on last, and pictures of presets.
- d3dxSkinManage-Plus: saved option values that no preset uses.
- ModDeck: which inis a variant preset turns off, notes and covers of characters.
- WZMM, GIMM, Eous Modify, FlairX: their categories and collections (Eous' groups are tags).
- EFMI Mod Manager: files from Patreon come in without a page, since gachamod only knows GameBanana's.
- XX Mod Manager and every other one that links its mods: gachamod keeps a `.gachamod.json` in each mod it shows, also through a
  link, so those files are in the manager's folder for as long as its links are in Mods. None of them reads it.

| Manager | Games | Mods and on/off | Own data | Version checked | Source | Fixture | Compared with |
| --- | --- | --- | --- | --- | --- | --- | --- |
| JASM, JASM+ | GI, HSR, ZZZ, WW, EF | In Mods (`<category>/<character>/<mod>`), DISABLED_; `.JASM_ModConfig.json` and `.JASM_Cover.*` per mod | `%LOCALAPPDATA%\JASM\ApplicationData_<Game>`: `LocalSettings.json`, `Presets\*.json` (mods and option values) | JASM+ 3.1.1 | github.com/zurce/JASM (JASM: Jorixon/JASM) | jasm | Its code, 3.1.1 |
| XX Mod Manager | ZZZ, GI, HSR, WW | Its own folder with `mod.json`; on mods are links in Mods | `%APPDATA%\xx-mod-manager\config.json`, and one `config\<name>\config.json` for each other setup (a second game); presets `<presetPath>\<name>.json`, which can take in other presets' mods (`inheritPresets`) | 1.4.0 | github.com/XiaoLinXiaoZhu/XX-Mod-Manager | xxmm | Its code, 1.4.0 |
| ZZZ ModManager | ZZZ | Its own folder with `mod.json`; on mods are links in Mods | Paths in localStorage; presets `<Mods>\..\presets\*.json` | 1.10.4 | github.com/XiaoLinXiaoZhu/Mods-Manager-for-3Dmigoto | zzmm | Its code, 1.10.4. Its folder is found from its links only: the paths are in localStorage |
| Peaky Mod Manager | ZZZ | Its library with `modinfo.json`; on mods are links in Mods | `%APPDATA%\peakymodmanager-v3\config.json`; presets in localStorage, read from its "Back up presets" file | 1.4.0 | github.com/Tian-W001/PeakyModManager_v3 | peaky | Its code. Live presets sit in localStorage |
| WZMM | ZZZ | On in Mods, off moved to `<ZZMI>\dismods`; `modmeta.json` in each, which a rename leaves as it was. `<ZZMI>\modvars\<mod>\<version>` keeps every version it downloaded, `.active_var` names the one in Mods | `%APPDATA%\wzmm`: `settings.json`, `modmeta.json` (every mod by its folder's name in small letters), `dowlinks.json`, `groups\*.json` | 0.3.3 | github.com/whityx/WZMM | wzmm | Its code of 2026-11-26 (0.3.3) |
| GMM (GenshinModManager) | GI, ZZZ | In Mods, DISABLED_ | `%APPDATA%\GenshinModManager\app_data*.sqlite` (assets, presets) | 3.0.3 | github.com/Eidenz/GMM | gmm | Its code, 3.0.3 |
| Eous Modify (GMM for ZZZ, new name) | ZZZ | In Mods, DISABLED_; `mod_preview.*` is a picture the player picked | `%APPDATA%\com.eousmodify.modmanager\eous-modify.db` (mods, agents, groups; it has no presets since an early version) | 0.0.8 | github.com/khawpunkp/Eous-Modify | eous | Its code, 0.0.8 |
| GIMM | GI | Its collection; on mods are copies in Mods, called like the folder with the inis, which can be one below the mod's. `GIMM.jsonc` is in that folder too | `%APPDATA%\gimm\config.json` | 0.2.2 (2024-02) | github.com/knifoon/GIMM | gimm | Its code, 0.2.2 |
| HoyoModManagerGo | GI, HSR, ZZZ, WW | Its store `<root>\<Game>\<character>\<mod>\` with the mod as a zip (a folder when saving space is off) beside its own `keymaps`, `config` and `textures`; on mods are copies `<id>_<mod>` in Mods | `%LOCALAPPDATA%\HoyoModManagerGo\cache\hmm.db`; the root is `cache\mods` until it is moved, then in its rosedb files | 0.0.82 | github.com/SilvVF/HoyoModManagerGo | hoyomm | Its code of 2026-11-26 (after 0.0.82), and rosedb's for the settings file |
| SkinSelectImpact | GI, HSR, ZZZ, WW, EF | `Mods\SkinSelectImpact\<Character>\<mod>`, DISABLED; `SSI.txt`, `preview.png` | Portable: `Data\App_Settings.json`, `Data\<GS|SR|WW|ZZ|AE>_Presets.json` (`[{Name, Mods: ["<character>/<mod>"]}]`) | 8.2 | closed (GameBanana 12839) | ssi | Its program file, 8.2 |
| EMMM, EMMM.V2 | GI, HSR, ZZZ, WW | In Mods, DISABLED; `info.json`, `preview_custom.*` | `%APPDATA%\com.reynalivan.emmm\app.db` (collections, and one hidden draft a game) | 2.0.2 | GameBanana 24559 / 20342 | emmm | Its code, 2.0.2; the older EMMM from our notes |
| Fairy's Secret Folder (ZZZ Mod Hub) | ZZZ | In Mods under tab folders, "DISABLED "; `.zmm-meta.json`, `category.json` | WebView2 storage; profiles read from its Settings > Backup file, found in the Downloads when it is about this Mods folder, or picked by the user | 2.4.0 | github.com/the-sea-man/ZZZ-Mod-Hub | fairy | Its code, 2.4.0. Live profiles sit in its window's storage |
| WuWa Mod Manager | WW | In Mods, "disabled "; `mod.json`, `thumbnail.png` | `<Mods>\presets.json` | app-v0.1.40 | github.com/AymanLyesri/wuwa-mod-manager | wuwamoma | Its code, 0.2.0 |
| GB Mod Manager | GI, HSR, ZZZ, WW | In Mods; off only in its store (still loads) | `%USERPROFILE%\.gb-mod-manager\store.json` | 0.0.9 | github.com/bmanke/gamebanana-mod-manager | gbmm | Its code, 0.0.9 |
| Integrated Mod Manager (IMM) | GI, HSR, ZZZ, WW, EF | Its store inside Mods, or in the player's own "Source Dir" (another drive); on mods are links in its links folder in Mods | `%LOCALAPPDATA%\Integrated Mod Manager (IMM)\config<CODE>.json` (details, presets, hotkeys) | 4.0.0 | github.com/jpbhatt21/integrated-mod-manager | imm | Its code, 4.0.0 |
| Integrated Mod Manager (uyujkk) | GI, HSR, ZZZ, WW, EF | Its repositories `<character>\<mod>`; on mods are links in Mods, or copies it has on a list | Beside its program (`%LOCALAPPDATA%\Programs\Integrated Mod Manager\WinUI3`): `beta-shell.json` (repositories, copies, combinations, outfits, saved states, tags), `config.ini` (pages, Base64). Its SQLite file is only a cache | 5.0.0 | github.com/uyujkk/Integrated_Mod_Manager | uyujkk | Its code, 5.0.0 |
| No Reload Mod Manager | GI, HSR, ZZZ, EF | `Mods\_MANAGED_\group_<n>\<mod>`, inis rewritten with slot gates (one mod per group shows) | `%APPDATA%\com.aglg\No Reload Mod Manager\shared_preferences.json`, slots in d3dx_user.ini | 3.3.2 | github.com/Aglglg/No-Reload-Mod-Manager | nrmm | Its code, 3.3.2: folders and files. Real rewritten inis vary |
| FlairX Mod Manager | GI, HSR, ZZZ, WW, HI3, EF | In Mods, DISABLED_; `mod.json`. Mods is in its own XXMI copy (`app\XXMI`) unless it was told another | Portable: `app\Settings\Settings.json`, `Presets\<GI|HI|SR|WW|ZZ|EF>\*.json`, `Favorites.json` | 4.0.8 | github.com/Dyendless/FlairX-Mod-Manager | flairx | Its code, 4.0.8 |
| Hestia | EF, ZZZ, WW, GI, HSR, HI3, NTE | In Mods; off = files moved into `<mod>\DISABLED_BY_HESTIA`; `⬢HESTIA\metadata.json`. Put away: `Mods_Archived` beside Mods. NTE: off in `Content\~mods-disabledByHestia` | `%APPDATA%\Hestia\hestia.toml` (settings). Each profile that isn't on is a whole library in `Mods_Profiles\<name> [<id>]`, a folder or packed (`.tzst`) | 1.10.2 | github.com/HenryNugraha/Hestia | hestia | Its code, 1.10.2 |
| d3dxSkinManage-Plus | GI, HSR, ZZZ, WW | Its library keeps every mod packed in containers (`data\<game>\mods\...`); one that is on is unpacked in Mods with only its id in `.d3dxmod` | Beside the app or `%LOCALAPPDATA%\d3dxSkinManage-Plus`: `config\games.json`, `data\mod_index.db`, `data\presets.json`, saved option values and changed inis in each container's `.d3dxmeta` | V1.1.2 | github.com/CHN-HelloWorld/d3dxSkinManage-Plus | d3dxplus | Its code, 1.1.2 |
| d3dxSkinManage | GI, HSR, ZZZ | Its own 3DMigoto per user `home\<user>\work\Mods\<SHA>` (`disabled-<SHA>`), and mods put there by hand as `_<name>`; every mod packed in `resources\mods\<SHA>` | Portable: `home\<user>\modsIndex\*.json`, `configuration`, `resources\preview` | 1.6.4 | github.com/numlinka/d3dxSkinManage | d3dxsm | Its code, 1.6.4. Real archives are 7z |
| ModDeck | ZZZ, HSR, WW, EF, GI, HI3 (and custom) | In Mods `<Character>\<mod>`, DISABLED_ | `%APPDATA%\ModDeck` (portable `ModDeck-data`): `settings.json`, `characters.json` (who a folder is), roster schemes, per-mod variant presets (option values) | 3.2.0, 4.0.0-beta.1 | github.com/yuzhoujun/ModDeck | moddeck | Its code of 2026-12-27 (4.0.0-beta.1, which reads 3.x's files as they are) |
| Mod 管家 (XXMI Mod Manager) | ZZZ, HSR, WW | In Mods, DISABLED_; repository folders anywhere | `%USERPROFILE%\.mod-manager\config.json`, `presets.json` (`.zzmi-manager` before 1.5.72) | 1.5.83 | github.com/782838/XXMI-Mod-Manager | butler | Its code, 1.5.83 |
| Nahida Desktop | GI, HSR, ZZZ, WW, HI3, EF | Its mod folder (Mods, or linked to it), "DISABLED " or DISABLED_ | `%USERPROFILE%\.nahida-desktop\data.db` (presets) | 3.66.0 | github.com/myparsleycat/nahida-desktop | nahida | Its code, 3.66.0; its folder compression not |
| ACGCAG | GI | Its own GIMI `3dmigoto\Mods\<id>`; every mod as an archive in `acgcag_mods\<id>` | Portable: `acgcag_mods\<id>\<id>.json` | 1.0.1 (2023-09) | github.com/SkinnyDevi/acgcag | acgcag | Its code of 2025-10 (after 1.0.1) |
| Simple ModSwapper | GI, HSR | On in Mods, off moved to `disabledMods` beside it, broken ones to `brokenMods` | Beside its program: `mod_presets.json` (presets by the path of Mods), `modswapper.json` (NSFW, SFW, favourite) | 3.0 | github.com/watanguy/ModManager (2.x), GameBanana 17221 | modswapper | Its code of 2024-06, and the program file of 3.0 |
| EFMI Mod Manager | EF | On in Mods, off moved to `Disabled_Mods` beside it; `.efmi_mod_manager\source.json` and `cover.*` in the ones it installed | Beside its program: `mod_manager_config.json` (names, pictures, groups) | 2.0 | closed (GameBanana 22938) | efmimm | Its program file, 2.0: names, keys and its README. The order inside its functions wasn't looked into |
| Modmanager (Regalomalo) | GI | `Mods Disabled` beside Mods has every mod; turning one on copies it into Mods | None | 0.2.0 (2024-10) | closed (GameBanana 18141) | modmanager | Its program file, 0.2.0 |
| Aurora Launcher | SP, NTE | In the game: `Content\Paks\AuroraMods\<any folders>` of its project folder (`SilverPalace`, `Client\WindowsNoEditor\HT`); off = `X.pak.disabled`. Its modules (`.asi`): `%APPDATA%\Aurora\UserData\ThirdParty\<sp or nte>\Modules`, off = `X.asi.disabled`; its Lua scripts: `ue4ss\Mods` in its program folder; each comes in as a mod of its own; a group is a folder `AU GRP - <name>`; `.aurora-source.json` (GameBanana id, name, author), `icon.png` | `%APPDATA%\Aurora\UserData\config.json` (notes, names, settings) | 2.4.1 | github.com/Daturaxoxo/Aurora | aurora | Its code, 2.4.1; its settings, groups, and notes from the code of 2026-12-24 |
| Silverium | SP | `%APPDATA%\Silverium\Library\<mod>` (or `managedLibraryPath`), `.silverium-gb.json`; on = a copy in the game's `Binaries\Win64\SilveriumMods` | `%APPDATA%\Silverium\config.json`, `library-db.json` (names, characters, notes, tags, favourites, presets) | 2.1.0 | github.com/Three2001/Silverium---open-source | silverium | Its code, 2.1.0 |
| Silver Palace Mod Manager | SP | Portable: `data\library\<key>` | `data\mods.json`, `data\config.json` beside its exe | 1.3.0 | github.com/azuretilt7/Silver-Palace-Mod-Manager | spmm | Its code, 1.3.0 |
| Put in the game's folder by hand, or by a manager without a list of its own | SP, NTE | NTE: `HT\Content\Paks\~mods`. SP: `SilverPalace\Mods\SpLocalContent\Content\Paks\WindowsClient`, and `Content\Paks\~mods`, which the game stopped reading. Both: `.asi` files in `Binaries\Win64` and its `plugins`, scripts in `Binaries\Win64\ue4ss\Mods` (on with enabled.txt or in mods.txt) | None | | | byhand | Mod pages |
| None: a loader unpacked by hand (GIMI, SRMI, ZZMI, WWMI, HIMI, EFMI, another 3DMigoto) | XXMI games, and community games that are set up | In its own Mods, DISABLED | `d3dx.ini` (`target`: which game), `d3dx_user.ini` (option values) | GIMI, SRMI, ZZMI, WWMI as XXMI has them, 2026-12 | | loader | Their d3dx.ini |
| None: a Mods folder called after its game ("ZZZ Mods", `Genshin Impact\Mods`), no loader beside it | XXMI games, and community games that are set up | In it, DISABLED; without one that is off all come in off | None | | | | |
| ARG Mod Manager | XXMI games, NTE, SP | For SP it manages Aurora's folder; for XXMI games Mods, DISABLED_ | Its presets (not brought over) | 0.6.2 | closed (GameBanana 25438) | aurora | Its page |

## Settings, notes and groups

What else a manager knows comes over in the same click where gachamod has a place for it (`migrate/settings.rs`; tests with
files in each manager's own shape: `migrate/settings_tests.rs`). The page names it before the click, and Undo puts every
value back. Only what the player changed in the manager counts, and nothing they have set in gachamod is written over.
Read in each manager's code on 2026-12-24.

| Manager | Comes over | Stays there |
| --- | --- | --- |
| Aurora Launcher | Notes and names the player typed, groups (the character, else a tag), GameBanana link, author, `icon.png`; language, window zoom, ReShade presets, OptiScaler's settings; on Linux the Epic launcher picked | Launch arguments (its own words, which it writes into `Engine.ini`, where they stay), start method, screenshots marked as favourites, its look, how its lists are sorted |
| Silverium | Names, characters, favourites, tags, notes, authors, pictures, presets with their description; language, adult mods hidden, the player's own ReShade presets, launch arguments (ticked) | Whether ReShade or OptiScaler was on, changes to the game's settings, characters the player added, the key of its menu |
| Silver Palace Mod Manager | Adult mods hidden, new mods stay off, several mods at once | - |
| JASM, JASM+ | Language, light or dark, hidden and turned-off characters | Pinned characters, characters the player added, commands (they start programs) |
| Integrated Mod Manager | Keys of presets, language, adult mods hidden, automatic reload off | Categories of the player's own, how many downloads run at once |
| XX Mod Manager | Light look | Its plugins' settings |
| WZMM | Language, adult mods hidden, favourite authors (by their GameBanana number) | Its list of useful mods, its colours |
| ModDeck | Hidden characters, language, launch arguments (ticked) | The order of characters and mods, notes on characters |
| Mod 管家 | Pictures the player picked for mods, light look | Pinned characters, photo settings, tools |
| Nahida Desktop | Descriptions of presets, language, light or dark, window zoom | Backups, downloads, its tools. Its table also holds passwords and tokens: only the three keys are asked for |
| Hestia | Language, window zoom, new mods stay off | Tools |
| Integrated Mod Manager (uyujkk) | Light or dark | Language, its overlay, wheel and hotkeys, notes on repositories |
| Fairy's Secret Folder | From its backup file: language, window zoom | Its look, the photo tool |
| XXMI Launcher | Nothing to bring: gachamod reads and writes its settings as they are (`launch.rs`) | - |
| GMM, GB Mod Manager, Eous Modify, GIMM | Nothing: beyond the mods and presets they keep only folders and programs to start | - |
| No Reload Mod Manager, d3dxSkinManage, HoyoModManagerGo, SkinSelectImpact, EMMM, WuWa Mod Manager, Peaky, ZZZ ModManager | Nothing: No Reload Mod Manager and d3dxSkinManage keep only the keys and look of their own window; WuWa Mod Manager keeps none | Peaky's language and HoyoModManagerGo's light look sit in stores gachamod doesn't read. SkinSelectImpact and EMMM are closed: their settings weren't looked into |

Never taken: accounts, keys and tokens, telemetry, a switch that shows adult mods, and programs or commands to start.
A ReShade or OptiScaler switch stays off, since each needs the player's yes to its warning; paths and plugin switches in
OptiScaler's file are set to `auto`, since they load other files.

## Folder names for a ZIP or folder

What a pack for another manager (`pack/folders.rs`) calls its folders. Read on 2026-12-27 in each manager's code; the tables are in
`crates/gacha-core/data/folders/`, made by `work/build/tools/folder-names.py`, with the commit in `about`.

| Manager | Games | A mod's place | Names from |
| --- | --- | --- | --- |
| JASM, JASM+ | GI, HSR, ZZZ, WW, EF | `character\<InternalName in small letters>\<mod>`, nobody's in `character\others` | `Assets/Games/*/characters.json`, `InternalName.cs`, `SkinManagerService.cs` |
| GMM | GI, ZZZ, WW (its Star Rail list is empty) | `characters\<slug>\<mod>`, nobody's in `characters\characters-other` | `definitions/*.toml`, `main.rs` |
| Eous Modify | ZZZ | `agents\<slug>\<mod>`, nobody's in `_uncategorized` | `definitions/zzz.toml`, `scanner/mod.rs` |
| Fairy's Secret Folder | ZZZ | `<agent>\<mod>`, nobody's in `Unassigned` | `src/characters.json`, `src/types.ts` |
| Integrated Mod Manager (jpbhatt21) | GI, HSR, ZZZ, WW, EF | `<GameBanana category>\<mod>`, nobody's in `Uncategorized` | It asks GameBanana for them, as gachamod does (`init.ts`, `filesys.ts`) |
| ModDeck | HSR, ZZZ, WW, EF, SP, NTE | `<character>\<mod>`, nobody's in `Others` | `roster.json`, `roster.rs` (it knows a folder by any name in there) |
| Aurora Launcher | SP, NTE | `AU GRP - <any name>\<mod>`, only mods with a `.pak` | `pages/modmanager.rs` |
| Silverium | SP | `<mod>`: every folder in its library is one mod | `modManager.ts` |
| XX Mod Manager | GI, HSR, ZZZ, WW | `<mod>` | `packages/core/src/ModLoader.ts` |
| Peaky Mod Manager | ZZZ | `<mod>` | `src/main/domain/modLibrary.ts` |

Without fixed names of their own, so the plain layout fits: Nahida Desktop, Integrated Mod Manager by uyujkk and Mod 管家 (any folder),
HoyoModManagerGo and WuWa Mod Manager (names read from a website while they run). Silver Palace Mod Manager takes one mod at a time.

## In Mods, DISABLED: nothing more to read

GIMI-MUI (jvill171/GIMI-MUI), XXMI Mods Manager by kxdekxde (renames inis to DISABLED), Mod Manager by Kalli0001 (WW, ZZZ),
Simple Mod Enabler/Disabler (ZZZ), Mod Toggler (Chromragon/WinUIModToggler), EasyModManager for GIMI/SRMI (closed),
Mods Mover Manager and FolderTidy (they sort folders), XXMI-Mod-Manager by lz-fkn, and the small GitHub managers with no
users (zzz-mod-manager forks, wwmm2, OWWMM, FictionArchive, modforge, EndfieldModManager, Endfield-mod-manager).

## Not brought over

| Manager | Why |
| --- | --- |
| MIMM (GameBanana 20731) | Rewrites mods' inis into its own slot groups; its mods are in Mods and come in as they are, its slots don't. |
| D3dxSkinManager by JiarongGu (C#, 19 stars) | Keeps every mod packed in a per-profile SQLite library; its deployed mods in Mods come in as they are. Real install needed (needsUser). |
| Simple Folder Manager (GameBanana 13586) | Off mods sit in a folder the user named in `sfm_config.json` (keys unknown); "Choose a folder" in Settings, or a copy into the sandbox, covers it. Real install needed. |
| GI Mod Master (GameBanana 16375) | Closed source, own storage format unknown. Real install needed. |
| Mod Manager Pro (CaffeineMod, GameBanana 21660) | Closed source; the linked repo is empty. Real install needed. |
| ARG Mod Manager (GameBanana 24597) | Closed source. Real install needed. |
| Lumina Hub (GI) | Each "instance" is its own 3DMigoto with its own Mods (`Modpack\instances.json`); pick that Mods folder in Settings. |
| ModDini / mod_dini (SilvVF) | The author says not to use it; its newest version compresses unused mods. |
| EMOPM (Endfield) | Keeps outfit presets (option values) per mod only. |
| Outfit Manager, Ultimate Component Toggle Tool, In-Game Mod Manager / Global Merger | Toggle tools that edit or merge inis, not managers. |
| Launchers and viewers | Genshade Mod Loader, QuickModStarter, NeoHanega, 3DMigoto GIMI Launcher+, GugaLauncher, HoYo Launcher Mod, 3DMigoto Mod Viewer, XXMI Toolbox: no mods of their own. |
| Doll Game Mod Launcher (Identity V) | Its own loader for a game gachamod doesn't run through XXMI. |
