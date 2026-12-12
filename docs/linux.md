# Linux support plan

Phase 1 (Build) is in: the app compiles for Linux and the core tests run there on every push. Phases 2 to 5 are
not started, and nothing has run on a Linux desktop yet. This is the plan to follow when told to "implement Linux".
The goal is for gachamod to be the best supported mod manager on Linux, not a port that merely runs. The maintainer
doesn't run Linux, so every Linux build and test runs in CI, and anything that touches a real game needs a Linux
tester or a Steam Deck.

## How the games run on Linux

The games, XXMI and 3DMigoto are Windows programs. On Linux they run inside a Wine/Proton prefix: Steam's
`steamapps/compatdata/<appid>/pfx`, Lutris and Heroic prefixes, or launchers like the anime-game launchers. gachamod
would be a native Linux app that finds those prefixes, manages the Mods folders inside them and starts the game
through whatever runs it. Wine matches file names case-insensitively, Linux doesn't.

IMM already ships deb, rpm, AppImage and flatpak builds (`docs/research.md`).

## State of the code (2026-12-12)

- `.github/workflows/linux.yml` runs on ubuntu-22.04 for every push that touches the app: `npx tsc --noEmit`,
  `npm run build`, `cargo check --workspace --exclude gachamod-setup` and `cargo test -p gacha-core`. `gachamod-setup`
  is the Windows installer and has no Linux build.
- The bundle is NSIS only (`src-tauri/tauri.conf.json`). No AppImage is built yet.
- Windows-only code sits behind `#[cfg(windows)]`, each with a `cfg(not(windows))` twin in the same module that does
  nothing or returns a plain error ("Saving keys works on Windows only").
- Working Linux code so far:
  - Data folder: Tauri's `app_data_dir`, which is `$XDG_DATA_HOME/app.gachamod.desktop` (`~/.local/share/...`).
    `GACHAMOD_DATA` moves it, as on Windows.
  - Trash: `recycle::to_recycle_bin` uses the `trash` crate (freedesktop trash).
  - Processes: `launch::processes` reads `/proc/<pid>/cmdline` and names a process by its program file, so a game
    under Wine shows as `GenshinImpact.exe`. `comm` is only the fallback because Linux cuts it to 15 characters.
  - Logs sent as feedback have `$HOME` and `$USER` taken out (`logs::scrub`).
  - `launch::shell_open` uses `xdg-open`. "Show in folder" opens the folder, since file managers don't share a
    way to select a file.
- Settings hides what needs Windows (`src/lib/platform.ts`, `WINDOWS_ONLY`): desktop shortcuts, 1-click links and
  `.gmod` file types, hardware acceleration, the rendering log, the window cache limit and Run as administrator. A
  hidden panel or row is also left out of both searches. Take an id out of that list when its Linux code lands.

### Checking Linux from the Windows PC

`node scripts/check-linux.mjs` type-checks the core, the app and their tests for `x86_64-unknown-linux-gnu`. It
needs `rustup target add x86_64-unknown-linux-gnu`, MinGW's gcc and g++ on PATH and `npm run build` first. It only
finds compile errors: nothing links or runs, so test failures show up in the Linux workflow and nowhere else.

### Still shows on Linux and doesn't work yet

These compile and fail with a plain message or do nothing. They belong to the phase named.

- Game detection finds nothing: it reads the registry and Windows folders (phase 3). Picking a folder by hand is
  phase 2.
- XXMI: `xxmi::default_root` is `%APPDATA%\XXMI Launcher`, so XXMI is never found or installed (phase 3).
- Launching a game spawns the exe directly, which can't work without Wine (phase 3).
- GameBanana sign-in: `gb_browser` looks for Firefox under `%APPDATA%` and the session is sealed with DPAPI, so
  signing in says "Signing in to GameBanana works on Windows only". Same for saved AI API keys (`dpapi.rs`).
- Keys sent to the game (reload after a change, profile hotkeys, the menu over the game) go nowhere:
  `devtools::win` is empty off Windows.
- Other apps' keys lists nothing, which is right: those apps are Windows programs.
- The update check finds no `linux-x86_64` entry in `latest.json` until phase 4.
- App text says "Recycle Bin", "Explorer" and "Windows" in places.
- Reading other managers' data (`migrate.rs`, `imm.rs`, `nrmm.rs`) looks under `%APPDATA%` and expects Windows
  paths in their files. On Linux those managers run under Wine, so their data is inside a prefix (phase 3).

Tests that only run on Windows, besides the ones for Win32 calls: `platform::reads_commands_and_holders` (registry
commands hold Windows paths) and `migrate::hoyomm_store_and_playlists` (HoyoModManagerGo saves its store with a
drive letter).

| Area | Files | On Linux |
| --- | --- | --- |
| Data folder | `src-tauri/src/lib.rs` (`app_data_dir`) | Done: `~/.local/share/app.gachamod.desktop`. `extensions.rs` and `chat_cli.rs` read `APPDATA` only to find other programs |
| Game detection | `games.rs` (registry, `C:\Program Files`, HoYoPlay/Kuro/Gryphlink configs, Steam libraries) | Scan Steam `libraryfolders.vdf` under `~/.local/share/Steam` and `~/.steam`, compatdata prefixes, Lutris/Heroic configs; then the same config files inside each prefix's `drive_c` |
| XXMI | `xxmi.rs` (`default_root` is `%APPDATA%\XXMI Launcher`) | `<prefix>/drive_c/users/<user>/AppData/Roaming/XXMI Launcher`; paths XXMI writes are Windows paths inside the prefix and need mapping |
| Launching | `launch.rs`, `steam.rs` | `steam steam://rungameid/<id>` for Steam/Proton, the launcher's own command otherwise; XXMI started with the prefix's Wine |
| Processes | `launch::processes` | Done: `/proc/*/cmdline`, then `comm` (game exes show as `GenshinImpact.exe` under Wine) |
| Links and files | `platform.rs` (registry `gachamod:` scheme, `.gmod`) | `.desktop` file with `MimeType=x-scheme-handler/gachamod`, `xdg-mime default` |
| Trash | `recycle.rs` | Done: freedesktop trash (`trash` crate) |
| Secrets | `dpapi.rs` | Secret Service via the `keyring` crate, plain file fallback with 0600 |
| Shortcuts | `shortcuts.rs` | `.desktop` files in `~/.local/share/applications` and the desktop folder |
| GameBanana sign-in | `gb_browser.rs` | Firefox profiles live in `~/.mozilla/firefox`, flatpak Firefox in `~/.var/app/org.mozilla.firefox` |
| In-game overlay window | `live.rs`, `live/menu.rs`, `src-tauri/src/overlay.rs` | Drop on Wayland (no always-on-top over other apps, no global keys). The drawn menu inside 3DMigoto still works since it runs in the game |
| Global keys, controller | tauri global-shortcut, XInput | X11 only; gamepads through `gilrs` |
| Other apps' keys | `otherkeys.rs` | Hide (Medal and friends are Windows apps) |
| Rendering log, WebView2 | `render_log.rs`, `src-tauri/src/render.rs`, `commands/common.rs` | Hide. Linux uses WebKitGTK |
| Updater, install | NSIS, `tauri-plugin-updater` | AppImage (updater supports it), flatpak later |

## Phases

1. **Build (done).** Add a GitHub Actions job on ubuntu with the Tauri Linux deps (webkit2gtk-4.1, libayatana-appindicator,
   librsvg) running `cargo check`, `cargo test -p gacha-core`, `npx tsc --noEmit` and `npm run build`. Fix errors
   with cfg splits. Data folder, trash and `/proc` get real Linux code now; the rest returns a plain "not on Linux"
   and its UI hides. Windows build and tests must still pass.
2. **Files.** Everything that works on a folder: library, Mods folder, profiles, packs, GameBanana downloads,
   lint, previews. Match file names from mod .ini files case-insensitively, or lint and previews report files as
   missing that Wine would find. Let the user pick a game folder and XXMI folder by hand.
3. **Find and launch.** Prefix detection for Steam/Proton first (Steam Deck is the biggest Linux audience), then
   Lutris and Heroic. Launch through Steam or the launcher. `gachamod:` links and `.gmod` files via `.desktop`.
4. **Ship.** AppImage in the release workflow with the updater, `linux` entries in the update manifest, a Linux
   line on the download page. Flatpak only if people ask.
5. **Look.** The grey glass leans on `backdrop-filter`, which WebKitGTK supports but draws slower. Check frame
   times on a Steam Deck and cut blur radius there if needed.

## Things to remember

- Steam Deck Game Mode runs under gamescope: only the focused app shows, so no window can sit over the game. Desktop
  Mode behaves like a normal Linux desktop.
- Keep Linux code in the same modules behind cfg, not a separate crate, so a fix on one OS shows up next to the other.
- Every Linux-only gap goes in this file, not in app text.
