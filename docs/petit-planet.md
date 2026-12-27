# Petit Planet

HoYoverse's life sim, out 2026-12-04 on PC, iOS and Android. gachamod knows the game (game id `pp`) but hides it:
as of 2026-12-04 it has no modding scene and none looks close. `curated/games.json` lists it again, with Browse and
mod loading, the day a GameBanana page and a mod loader exist, with no release needed. Facts checked 2026-12-01.

## What the game is on disk

| Fact | Value | How sure |
| --- | --- | --- |
| Exe and data folder | `PetitPlanet.exe`, `PetitPlanet_Data` | confirmed (client file list) |
| Install folder | HoYoPlay `...\HoYoPlay\games\Petit Planet Game`, CN launcher `...\miHoYo Launcher\games\PetitPlanet Game` (no space) | folder names confirmed, roots are the defaults |
| HoYoPlay ids | global `hyg_global` / `viiywh5G2H`, CN `hyg_cn` / `ERYDdvf0w8` | confirmed (launcher API) |
| Engine | Unity 2022.3.43f1, IL2CPP, xLua | confirmed |
| Graphics API | probably DirectX 11 only: no DX switch in the launcher, none of the DX12 files ZZZ ships | likely, check on launch day |
| Anti-cheat | HoYoKProtect.sys, KProtect.sys, mhypbase.dll, projectpbase.dll, VMProtect | confirmed |
| Settings in the registry | `HKCU\Software\miHoYo\PetitPlanet` (CN `...\miHoYo\星布谷地`) | likely |
| Logs | `%USERPROFILE%\AppData\LocalLow\miHoYo\PetitPlanet` (CN `...\星布谷地`); boot.config has `nolog=` | confirmed folder |
| Screenshots | `<game folder>\PhotoAlbum` | confirmed name |
| Stores | HoYoPlay, the CN launcher, Epic. Not on Steam | confirmed |
| GameBanana | no game page, no mods | confirmed |
| Mod loader | no XXMI importer, no 3DMigoto build, nobody has named one (PPMI would fit XXMI's pattern) | confirmed |
| Keys the game uses | Esc, Tab, M, B, F, Space; F-keys unknown | likely (from an automation tool's key map) |

Sources: HoYoPlay's `getGames`, `getGameConfigs` and `getGameBranches` APIs for both launchers, the Sophon file
list, the official site https://planet.hoyoverse.com, SpectrumQT/XXMI-Launcher's importer list, GameBanana's game
search, and GitHub search. Release dates: technode.com and the official site.

## What gachamod does now

- The game is hidden. Its entry sits in `games.rs` `WAITING`, not the built-in table, so nothing in the app lists,
  detects or starts it until `curated/games.json` sets `"listed": true` for `pp`.
- Once listed, `games.rs` has the game: found through HoYoPlay's and the CN launcher's gamedata.dat, their default folders and
  Windows' exe history. It shows in the sidebar as soon as its folder is found, before it has a mod loader.
- Play starts `PetitPlanet.exe` directly. Settings, Games says there's no mod loader yet and that GameBanana has no
  page, and Browse and Home's GameBanana rows stay empty instead of asking for game 0 (which means every game).
- The Starsea theme (docs/theme-pp.md) is Petit Planet's look, picked by default for the game and listed in
  Appearance.
- `curated/games.json` is read from GitHub at start and every 2 hours, while Settings, Online lookups, Game
  data is on (`patches.rs`, `remote_games.rs`).

## Launch day

1. Install the game and start it once. Check the graphics API: `tasklist /m d3d12.dll /fi "imagename eq PetitPlanet.exe"`
   lists it only if the game loads DirectX 12. If it does, no 3DMigoto loader can work and the rest of this list
   waits for whatever tools appear instead.
2. Check that gachamod found the game (Settings, Games), that Play starts it, and that the registry key and log
   folder above are right. Fix `games.rs` and this file if not.
3. Take screenshots of the menus (Settings, a list or the backpack, a shop, pop-ups, the phone menu) for the theme
   pass in docs/theme-pp.md.

## Listing it again

When modding tools or a GameBanana page show up, set `"listed": true` for `pp` in `curated/games.json`, together
with whatever the two sections below fill in, then bump `updated` and push as in step 3 below. To list it from a
release instead, move its entry from `WAITING` to the built-in table in `games.rs` and put it back in the demo
(`src/lib/demo/db.ts`).

## When GameBanana adds the game

1. Find the id: `https://gamebanana.com/apiv11/Util/Search/Results?_sModelName=Game&_sSearchString=Petit%20Planet`.
   If the game gets character categories, the category whose children are characters is `gbCharacterCategory`.
2. In `curated/games.json` set `gamebananaId` (and `gbCharacterCategory`), and set `updated` to now
   (`2026-12-04T18:00Z`; it must sort after the copy built into the app).
3. Commit only that file and push it to `main`, the branch the app reads (and to `animal/game-themes` while anyone still runs 1.0.0-alpha.3). GitHub's raw files can take
   a few minutes to update. Installed copies pick it up on their next start once 6 hours have passed since their
   last read; turning Game data off and on reads it at once.

## When a mod loader comes out

- An XXMI importer: set `importer` to its code (`PPMI`), `xxmi` to `true` and `packageRepo` to its GitHub package
  repo (`SpectrumQT/PPMI-Package`), bump `updated` and push as above. gachamod's Install mod loader then installs it
  through XXMI's packages, and detection finds its folder. Players need an XXMI Launcher new enough to know the code. A
  package of anyone but SilentNightSound, SpectrumQT or leotorrez needs a release (`OWNERS`).
  Only put a repo there that XXMI's own launcher uses: whatever it names is downloaded and loaded into the game.
- A community 3DMigoto loader: set `loaderUrl` to its GameBanana or GitHub page. Settings, Games shows the link,
  and players point Mod loader at the folder with its d3dx.ini.

Then, in the next release, make the built-in entry match so nothing depends on the file: the importer in
`games.rs`, the repo in `xxmi_setup::package_repo`, the row in docs/research.md, `loader` in `src/lib/games.ts`.

## Left for later

- Character aliases (`data/characters/pp.json`) once GameBanana sorts mods by character. Mods will mostly be for the
  player's avatar and outfits; the neighbours on the official site are Glenn, Mobai, Mors, Esassani, Dorjelang,
  Isaki, Yunguo, Frostia, Medowlyn, Rebella, Nalo and Bhadra.
- Hash fix data (`data/fixes/pp.json`) after the first update that breaks mods (docs/game-updates.md).
- The in-game menu look (`live/menu.rs`) and a check that F7, F10 and the other menu keys don't clash with the game.
- An App Store id in `src/lib/games.ts` for the sharp game icon.
