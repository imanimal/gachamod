# Linux support

gachamod builds for Linux as an AppImage. The code for every phase below is in, and the Linux workflows compile it
and run the core tests on every push. Nothing has run on a Linux desktop yet: the maintainer doesn't run Linux, so
anything that touches a real game, a real prefix or a real desktop still needs a Linux tester or a Steam Deck. The
list of what to try first is under "Needs a tester".

## How the games run on Linux

The games, XXMI Launcher and 3DMigoto are Windows programs. On Linux they run inside a Wine or Proton prefix, a
folder with `drive_c` in it: Steam's `steamapps/compatdata/<appid>/pfx`, Lutris, Heroic and Bottles prefixes, or the
anime game launchers' own. gachamod is a native Linux app that finds those prefixes, manages the Mods folders inside
them and starts XXMI Launcher in its prefix, which starts the game. Wine matches file names in any case, Linux
doesn't.

XXMI Launcher has no Linux build. Its README covers Linux in one line ("Portable, for Windows and Linux via WINE
9.22+"): unzip the portable build and run `Resources\Bin\XXMI Launcher.exe` under Wine. The guide people follow for
the Steam copy of Zenless puts XXMI inside the game's Steam prefix (`C:\XXMI`) and starts it with
`--nogui --xxmi ZZMI`, with `SteamAppId` and `SteamGameId` set. gachamod does the same.

IMM already ships deb, rpm, AppImage and flatpak builds (`docs/research.md`).

## What is where

| Area | Files | On Linux |
| --- | --- | --- |
| Prefixes, path mapping, starting an exe | `wine.rs` | Finds prefixes, turns `C:\...` and `Z:\...` into Linux paths and back, picks the command that runs a Windows exe |
| Data folder | `src-tauri/src/lib.rs` (`app_data_dir`) | `~/.local/share/app.gachamod.desktop`, or `GACHAMOD_DATA` |
| Game detection | `games.rs` | XXMI's config first, then HoYoPlay and Kuro settings inside every prefix, their default folders in every prefix, the anime game launchers' `config.json`, then Steam libraries |
| XXMI | `xxmi.rs`, `xxmi_setup.rs` | Found in a prefix or the home folder; folders in its config are mapped both ways; a new install goes to `C:\XXMI Launcher` of the first prefix |
| Launching | `launch.rs`, `xxmi.rs`, `wine.rs` | XXMI Launcher runs in its prefix with `--nogui --xxmi <CODE>`; a Steam-only game without mods starts through `steam -applaunch` |
| Processes | `launch::processes` | `/proc/*/cmdline`, then `comm` (a game under Wine shows as `GenshinImpact.exe`) |
| Links and files | `platform.rs`, `platform/xdg.rs` | A desktop entry, defaults in `~/.config/mimeapps.list`, a MIME type for `.gmod` |
| Trash | `recycle.rs` | freedesktop trash (`trash` crate) |
| Secrets | `dpapi.rs`, `gb_account.rs` | Plain bytes in a file only the user can read (mode 0600) |
| GameBanana sign-in | `gb_browser.rs` | Firefox, Zen, LibreWolf, Waterfox and Floorp profiles under the home folder, flatpak and snap too |
| File names from mods | `ini::find_ci` and its callers | Matched in any case, `\` read as a separator |
| Updates | `commands/app.rs`, `scripts/build-appimage.mjs` | The updater swaps the AppImage file |
| Settings | `src/lib/platform.ts` | Hides what needs Windows, shows the Wine and Proton panel |

### Prefixes and paths (`wine.rs`)

- `prefixes()` lists every prefix, Steam's first: each Steam library's `compatdata/*/pfx` (libraries come from
  `libraryfolders.vdf` under `~/.local/share/Steam`, `~/.steam`, flatpak and snap Steam), the anime game launchers'
  folders and the prefix their `config.json` names, anything with a `drive_c` up to four folders deep under
  `~/Games` (Lutris, Heroic), Bottles, and `~/.wine`. `$WINEPREFIX` goes first when set.
- `to_host` turns a Windows path into a Linux one: `Z:` is `/`, `C:` is the prefix's `drive_c`, another letter is
  the prefix's `dosdevices/<letter>:` link. Each part takes the disk's spelling when a folder there has the name in
  another case. `to_windows` goes back: `C:\...` inside the prefix, else `Z:\...`.
- `from_config` and `for_config` wrap those for one program's settings file. The prefix is the one the file is in.
  On Windows both hand the text back unchanged, so callers don't need a cfg.
- gachamod's own database always holds Linux paths. Only what is written into XXMI's config is converted.

### Starting a Windows exe (`wine::command`)

In this order:

1. The user's own command (Settings, Launch, Wine and Proton; setting `linux.runner`). It runs through `sh -c`,
   so `WINEPREFIX=/x wine` and `MANGOHUD=1 umu-run` work. The exe and its options are passed as `"$@"`, which the
   shell doesn't read.
2. A prefix Steam made: the Proton named in the `config_info` beside it, else the newest Proton Steam has. Through
   `umu-run` when it is installed (`PROTONPATH`, `GAMEID`), else Proton's own `proton run` with
   `STEAM_COMPAT_DATA_PATH`, `STEAM_COMPAT_CLIENT_INSTALL_PATH`, `SteamAppId` and `SteamGameId`.
3. `wine` on PATH, with `WINEPREFIX`.
4. `umu-run` with its own Proton.

The prefix is the one the exe is in. An XXMI Launcher outside any prefix (a folder in the home folder) runs in the
prefix Steam made for the game. With nothing to run it, Play says so and points at Settings.

Steam's restart-and-write-launch-options step is Windows only (`launch::plan`): it reads Steam's registry notes,
which Linux doesn't have.

### Links, files and the app menu (`platform/xdg.rs`)

At every start `register_free` writes `~/.local/share/applications/gachamod.desktop` for whatever is free, as on
Windows. `Exec` is the AppImage file (`$APPIMAGE`), since the exe inside an AppImage is in a mount that goes away.
A moved AppImage is noticed at the next start and the entry is rewritten. The entry also puts gachamod in the app
menu. Defaults are lines in `~/.config/mimeapps.list`, edited in place; `update-desktop-database` and
`update-mime-database` run when they exist.

### File names

- `ini::find_ci(base, rel)` is the one lookup for a name that came from a mod's ini, a sidecar or another manager's
  file. It reads `\` as a separator and matches each part in any case. Lint, previews, the 3D preview's buffers,
  merged mods and the "files outside the mod" check all use it.
- `library::unique_child` treats names that differ only in case as taken on Linux, and unpacking an archive puts
  `textures/` into an existing `Textures/` (`archive::target`). Otherwise the game under Wine would see two folders
  with one name.
- Archives inside an archive unpack in name order. Linux lists a folder in no order.
- `platform::fit_name` cuts a name to 200 bytes on Linux, which counts bytes where Windows counts characters.
- Still compared the Windows way: `storage::path_key`, `migrate::pkey`, `ini::norm_dir`, `xxmi_setup::low`
  lowercase whole paths, so two folders that differ only in case count as one.

### Settings (`src/lib/platform.ts`)

`WINDOWS_ONLY` hides desktop shortcuts, hardware acceleration, the rendering log, the window cache limit and Run as
administrator, and leaves them out of both searches. `LINUX_ONLY` shows the Wine and Proton panel. Take an id out of
`WINDOWS_ONLY` when its Linux code lands.

## Building and releasing

- `.github/workflows/linux.yml` runs on every push that touches the app: `npx tsc --noEmit`, `npm run build`,
  `cargo check --workspace --exclude gachamod-setup` and `cargo test -p gacha-core` on ubuntu-22.04.
  `gachamod-setup` is the Windows installer and has no Linux build.
- `.github/workflows/appimage.yml` builds the AppImage with `scripts/build-appimage.mjs`:
  - On a push to an `animal/linux-*` branch, or run by hand with no tag: an AppImage to download from the run's
    page. It is unsigned unless the signing secret is set.
  - Run by hand with a release's tag: built from the release's commit, signed, added to the release, and
    `linux-x86_64` is added to the release's `latest.json`. This needs the repository secret
    `TAURI_SIGNING_PRIVATE_KEY` (the contents of `%USERPROFILE%\.tauri\gachamod.key`), and
    `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` when the key has one. Without the secret the job fails.
- Releases are Windows only until someone has tried the AppImage: publishing one doesn't start the AppImage job.
  `--promote` keeps the Linux entry, since it only rewrites the `gachamod` block of `latest.json`.
- `src-tauri/tauri.linux.conf.json` sets the Linux bundle target, so `tauri.conf.json` and the Windows build are
  untouched.
- On a release without that entry, a Linux copy's update check finds no build for it and tries again at the next
  check.

### Checking Linux from the Windows PC

`node scripts/check-linux.mjs` type-checks the core, the app and their tests for `x86_64-unknown-linux-gnu`. It
needs `rustup target add x86_64-unknown-linux-gnu`, MinGW's gcc and g++ on PATH and `npm run build` first. It only
finds compile errors: nothing links or runs, so test failures show up in the Linux workflow and nowhere else.

## Needs a tester

None of this has run on Linux. In the order it would show:

1. The AppImage opens and draws. `WEBKIT_DISABLE_DMABUF_RENDERER=1` is set at start (`src-tauri/src/lib.rs`)
   because WebKitGTK's DMA-BUF renderer leaves a blank window with some NVIDIA drivers.
2. XXMI Launcher is found, and each game's Mods folder with it. If not, the XXMI Launcher folder and each game's
   folders can be picked by hand in Settings, Games.
3. Mods install, turn on and off, and lint reports nothing that the game finds fine.
4. Play starts XXMI Launcher in the right prefix and the game comes up with mods. If gachamod picks the wrong
   runner, the start command in Settings, Launch overrides it.
5. A `gachamod:` link from GameBanana's 1-click button opens the app, and so does a double-clicked `.gmod`.
6. An update replaces the AppImage.
7. The grey glass leans on `backdrop-filter`, which WebKitGTK draws slower than WebView2. Check frame times on a
   Steam Deck and cut the blur radius there if needed.

## Not on Linux

These compile and do nothing, or are hidden.

- Keys sent to the game: reload after a change, profile hotkeys' reload, the skin menu over the game
  (`devtools::win` is empty off Windows). The menu drawn inside the game by 3DMigoto works, since it runs in the
  game. Global keys come from the tauri plugin, which is X11 only.
- The window over the game. Steam Deck Game Mode runs under gamescope, where only the focused app shows, and
  Wayland has no always-on-top over other apps.
- Desktop shortcuts and quickstart (`shortcuts.rs` writes `.lnk` files).
- Other apps' keys (Medal and the rest are Windows programs), the rendering log and WebView2's settings.
- Run as administrator.
- Installing XXMI Launcher from gachamod unpacks it into a prefix but does not install the Visual C++ runtime XXMI
  asks for. Proton prefixes usually have it; a plain Wine prefix may need `winetricks vcrun2022`.
- Reading other managers' data (`migrate.rs`, `imm.rs`, `nrmm.rs`) looks under `%APPDATA%` and expects Windows
  paths in their files, so nothing is found.
- Extensions that ask for folders by `%APPDATA%`-style names get none (`extensions::expand_env`).
- Gryphlink (Endfield's launcher) is found through the Windows registry only.
- Flatpak Steam is found, but `steam` has to be on PATH for a Steam-only game to start without mods.
- App text says "Recycle Bin", "Explorer" and "Windows" in places.

Tests that only run on Windows, besides the ones for Win32 calls: `platform::reads_commands_and_holders` (registry
commands hold Windows paths) and `migrate::hoyomm_store_and_playlists` (HoyoModManagerGo saves its store with a
drive letter). Two of `wine.rs`'s path tests only run on Linux, where `d:` is a folder name and not a drive.

## Things to remember

- Keep Linux code in the same modules behind cfg, not a separate crate, so a fix on one OS shows up next to the
  other. Code that only reads its arguments is built on both, so its tests run on the Windows PC too.
- Every Linux-only gap goes in this file, not in app text.
- A flatpak build only if people ask.

## Heroic

An Epic copy of Silver Palace or Neverness to Everness that Heroic installed starts through Heroic (`xdg-open heroic://launch?appName=...&runner=legendary`).
gachamod reads Heroic's list of installed games in `~/.config/heroic` or the Flatpak's config folder. Nobody has tried this on Linux yet.
ReShade and OptiScaler in gachamod are for Windows only.
