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

None of these programs has been run for this. "Its code" means every file and key gachamod reads was looked up on 2026-12-22 in
the code of the version named (for SkinSelectImpact, in its program file); "our notes" means the page and code as noted down on
2026-12-21, not compared again. Tests for what the code showed: `migrate/shape_tests.rs`.

| Manager | Games | Mods and on/off | Own data | Version checked | Source | Fixture | Compared with |
| --- | --- | --- | --- | --- | --- | --- | --- |
| JASM, JASM+ | GI, HSR, ZZZ, WW, EF | In Mods (`<category>/<character>/<mod>`), DISABLED_; `.JASM_ModConfig.json` and `.JASM_Cover.*` per mod | `%LOCALAPPDATA%\JASM\ApplicationData_<Game>`: `LocalSettings.json`, `Presets\*.json` (mods and option values) | JASM+ 3.1.1 | github.com/zurce/JASM (JASM: Jorixon/JASM) | jasm | Its code, 3.1.1 |
| XX Mod Manager | ZZZ, GI, HSR, WW | Its own folder with `mod.json`; on mods are links in Mods | `%APPDATA%\xx-mod-manager\config.json`, and one `config\<name>\config.json` for each other setup (a second game); presets `<presetPath>\<name>.json`, which can take in other presets' mods (`inheritPresets`) | 1.4.0 | github.com/XiaoLinXiaoZhu/XX-Mod-Manager | xxmm | Its code, 1.4.0 |
| ZZZ ModManager | ZZZ | Its own folder with `mod.json`; on mods are links in Mods | Paths in localStorage; presets `<Mods>\..\presets\*.json` | 1.10.4 | github.com/XiaoLinXiaoZhu/Mods-Manager-for-3Dmigoto | zzmm | Its code, 1.10.4. Its folder is found from its links only: the paths are in localStorage |
| Peaky Mod Manager | ZZZ | Its library with `modinfo.json`; on mods are links in Mods | `%APPDATA%\peakymodmanager-v3\config.json`; presets in localStorage, read from its "Back up presets" file | 1.4.0 | github.com/Tian-W001/PeakyModManager_v3 | peaky | Its code. Live presets sit in localStorage |
| WZMM | ZZZ | On in Mods, off moved to `<ZZMI>\dismods`; `modmeta.json` | `%APPDATA%\wzmm\settings.json`, `groups\*.json` | 0.3.3 | github.com/whityx/WZMM | wzmm | Our notes |
| GMM (GenshinModManager) | GI, ZZZ | In Mods, DISABLED_ | `%APPDATA%\GenshinModManager\app_data*.sqlite` (assets, presets) | 3.0.3 | github.com/Eidenz/GMM | gmm | Its code, 3.0.3 |
| Eous Modify (GMM for ZZZ, new name) | ZZZ | In Mods, DISABLED_ | `%APPDATA%\com.eousmodify.modmanager\eous-modify.db` (mods, agents, groups) | 0.0.8 | github.com/khawpunkp/Eous-Modify | eous | Our notes; SQLite, a beta |
| GIMM | GI | Its collection; on mods are copies in Mods | `%APPDATA%\gimm\config.json` | 2023-05 (last release) | github.com/knifoon/GIMM | gimm | Our notes |
| HoyoModManagerGo | GI, HSR, ZZZ, WW | Its store `<root>\<Game>\<character>\<mod>`; on mods are copies `<id>_<mod>` in Mods | `%LOCALAPPDATA%\HoyoModManagerGo\cache\hmm.db`, root in its rosedb files | 0.0.82 | github.com/SilvVF/HoyoModManagerGo | hoyomm | Our notes; the rosedb file is read by searching bytes |
| SkinSelectImpact | GI, HSR, ZZZ, WW, EF | `Mods\SkinSelectImpact\<Character>\<mod>`, DISABLED; `SSI.txt`, `preview.png` | Portable: `Data\App_Settings.json`, `Data\<GS|SR|WW|ZZ|AE>_Presets.json` (`[{Name, Mods: ["<character>/<mod>"]}]`) | 8.2 | closed (GameBanana 12839) | ssi | Its program file, 8.2 |
| EMMM, EMMM.V2 | GI, HSR, ZZZ, WW | In Mods, DISABLED; `info.json`, `preview_custom.*` | `%APPDATA%\com.reynalivan.emmm\app.db` (collections, and one hidden draft a game) | 2.0.2 | GameBanana 24559 / 20342 | emmm | Its code, 2.0.2; the older EMMM from our notes |
| Fairy's Secret Folder | ZZZ | In Mods under tab folders, DISABLED_; `.zmm-meta.json`, `category.json` | WebView2 storage; profiles read from its Settings > Backup file (picked by the user) | page 2026-12-20 | github.com/the-sea-man/ZZZ-Mod-Hub | fairy | Our notes |
| WuWa Mod Manager | WW | In Mods, "disabled "; `mod.json`, `thumbnail.png` | `<Mods>\presets.json` | app-v0.1.40 | github.com/AymanLyesri/wuwa-mod-manager | wuwamoma | Its code, 0.2.0 |
| GB Mod Manager | GI, HSR, ZZZ, WW | In Mods; off only in its store (still loads) | `%USERPROFILE%\.gb-mod-manager\store.json` | 0.0.9 | github.com/bmanke/gamebanana-mod-manager | gbmm | Its code, 0.0.9 |
| Integrated Mod Manager (IMM) | GI, HSR, ZZZ, WW, EF | Its store inside Mods, or in the player's own "Source Dir" (another drive); on mods are links in its links folder in Mods | `%LOCALAPPDATA%\Integrated Mod Manager (IMM)\config<CODE>.json` (details, presets, hotkeys) | 4.0.0 | github.com/jpbhatt21/integrated-mod-manager | imm | Its code, 4.0.0 |
| Integrated Mod Manager (uyujkk) | GI, HSR, ZZZ, WW, EF | Its own folder; on mods are links in Mods | Its own database | page 2026-12-17 | github.com/uyujkk/Integrated_Mod_Manager | linked | Our notes; only the linked folder is read, not its database |
| No Reload Mod Manager | GI, HSR, ZZZ, EF | `Mods\_MANAGED_\group_<n>\<mod>`, inis rewritten with slot gates (one mod per group shows) | `%APPDATA%\com.aglg\No Reload Mod Manager\shared_preferences.json`, slots in d3dx_user.ini | 3.3.2 | github.com/Aglglg/No-Reload-Mod-Manager | nrmm | Its code, 3.3.2: folders and files. Real rewritten inis vary |
| FlairX Mod Manager | GI, HSR, ZZZ, WW, HI3 | In Mods, DISABLED_; `mod.json` | Its own XXMI copy (not brought over) | page 2026-12-17 | github.com/Dyendless | flairx | Our notes |
| Hestia | EF, ZZZ, WW | In Mods; off = files moved into `<mod>\DISABLED_BY_HESTIA`; `⬢HESTIA\metadata.json` | Profiles are full copies of Mods (not brought over) | 1.10.1 | github.com/HenryNugraha/Hestia | hestia | Our notes |
| d3dxSkinManage-Plus | GI, HSR, ZZZ, WW | Deployed copies in Mods with `.d3dxmeta\info.json`; its library keeps every mod packed in containers | Beside the app or `%LOCALAPPDATA%\d3dxSkinManage-Plus` (`data\mod_index.db`, `data\presets.json`) | V1.1.2 | github.com/CHN-HelloWorld/d3dxSkinManage-Plus | d3dxplus | Our notes; only deployed mods come in, packed ones and presets need its SQLite index |
| d3dxSkinManage | GI, HSR, ZZZ | Its own 3DMigoto per user `home\<user>\work\Mods\<SHA>` (`disabled-<SHA>`), and mods put there by hand as `_<name>`; every mod packed in `resources\mods\<SHA>` | Portable: `home\<user>\modsIndex\*.json`, `configuration`, `resources\preview` | 1.6.4 | github.com/numlinka/d3dxSkinManage | d3dxsm | Its code, 1.6.4. Real archives are 7z |
| ModDeck | ZZZ, HSR, WW, EF (and custom) | In Mods `<Character>\<mod>`, DISABLED_ | `%APPDATA%\ModDeck` (portable `ModDeck-data`): `settings.json`, roster schemes, per-mod variant presets (option values) | 3.2.0 | github.com/yuzhoujun/ModDeck | moddeck | Our notes |
| Mod 管家 (XXMI Mod Manager) | ZZZ, HSR, WW | In Mods, DISABLED_; a repository folder outside Mods | `%USERPROFILE%\.mod-manager\config.json`, `presets.json` | 1.5.83 | github.com/782838/XXMI-Mod-Manager | butler | Our notes |
| Nahida Desktop | GI, HSR, ZZZ, WW, HI3, EF | Its mod folder (Mods, or linked to it), "DISABLED " or DISABLED_ | `%USERPROFILE%\.nahida-desktop\data.db` (presets) | 3.66.0 | github.com/myparsleycat/nahida-desktop | nahida | Its code, 3.66.0; its folder compression not |
| ACGCAG | GI | Its own GIMI `3dmigoto\Mods\<id>`; every mod as an archive in `acgcag_mods\<id>` | Portable: `acgcag_mods\<id>\<id>.json` | 2023-09 | github.com/SkinnyDevi/acgcag | acgcag | Our notes |
| Simple ModSwapper | GI, HSR | On in Mods, off moved to `disabledMods` beside it | Profiles (format unknown, not brought over) | 3.0 | closed (GameBanana 17221) | modswapper | Our notes; its profiles aren't read |
| EFMI Mod Manager | EF | On in Mods, off moved to `Disabled_Mods` beside it | None | 2.0 | closed (GameBanana 22938) | efmimm | Our notes |
| Modmanager (Regalomalo) | GI | On in Mods, off in `Mods Disabled` beside it | None | 2024-10 | closed (GameBanana 18141) | modmanager | Our notes |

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
