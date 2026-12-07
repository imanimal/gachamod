# Linux support plan

Not started. This is the plan to follow when told to "implement Linux". The goal is for gachamod to be the best
supported mod manager on Linux, not a port that merely runs. The maintainer doesn't run Linux, so every Linux build
and test runs in CI, and anything that touches a real game needs a Linux tester or a Steam Deck.

## How the games run on Linux

The games, XXMI and 3DMigoto are Windows programs. On Linux they run inside a Wine/Proton prefix: Steam's
`steamapps/compatdata/<appid>/pfx`, Lutris and Heroic prefixes, or launchers like the anime-game launchers. gachamod
would be a native Linux app that finds those prefixes, manages the Mods folders inside them and starts the game
through whatever runs it. Wine matches file names case-insensitively, Linux doesn't.

IMM already ships deb, rpm, AppImage and flatpak builds (`docs/research.md`).

## State of the code (2026-12-05)

- Tauri 2, Rust and React all build for Linux. The bundle is NSIS only (`src-tauri/tauri.conf.json`).
- Windows-only code sits behind `#[cfg(windows)]` in about 25 files. Some `cfg(not(windows))` fallbacks exist
  (`launch::shell_open` uses xdg-open, `launch::shell_start` spawns directly, `launch::processes` returns nothing).
- Never compiled for Linux. There's no Linux target or WSL on the dev PC, so expect compile errors.

| Area | Files | On Linux |
| --- | --- | --- |
| Data folder | `extensions.rs`, `chat_cli.rs`, anything reading `APPDATA` | XDG dirs (`~/.local/share/gachamod`) |
| Game detection | `games.rs` (registry, `C:\Program Files`, HoYoPlay/Kuro/Gryphlink configs, Steam libraries) | Scan Steam `libraryfolders.vdf` under `~/.local/share/Steam` and `~/.steam`, compatdata prefixes, Lutris/Heroic configs; then the same config files inside each prefix's `drive_c` |
| XXMI | `xxmi.rs` (`default_root` is `%APPDATA%\XXMI Launcher`) | `<prefix>/drive_c/users/<user>/AppData/Roaming/XXMI Launcher`; paths XXMI writes are Windows paths inside the prefix and need mapping |
| Launching | `launch.rs`, `steam.rs` | `steam steam://rungameid/<id>` for Steam/Proton, the launcher's own command otherwise; XXMI started with the prefix's Wine |
| Processes | `launch::processes` | Read `/proc/*/comm` and `cmdline` (game exes show as `GenshinImpact.exe` under Wine) |
| Links and files | `platform.rs` (registry `gachamod:` scheme, `.gmod`) | `.desktop` file with `MimeType=x-scheme-handler/gachamod`, `xdg-mime default` |
| Trash | `recycle.rs` | freedesktop trash (`trash` crate) |
| Secrets | `dpapi.rs` | Secret Service via the `keyring` crate, plain file fallback with 0600 |
| Shortcuts | `shortcuts.rs` | `.desktop` files in `~/.local/share/applications` and the desktop folder |
| GameBanana sign-in | `gb_browser.rs` | Firefox profiles live in `~/.mozilla/firefox`, flatpak Firefox in `~/.var/app/org.mozilla.firefox` |
| In-game overlay window | `live.rs`, `live/menu.rs`, `src-tauri/src/overlay.rs` | Drop on Wayland (no always-on-top over other apps, no global keys). The drawn menu inside 3DMigoto still works since it runs in the game |
| Global keys, controller | tauri global-shortcut, XInput | X11 only; gamepads through `gilrs` |
| Other apps' keys | `otherkeys.rs` | Hide (Medal and friends are Windows apps) |
| Rendering log, WebView2 | `render_log.rs`, `src-tauri/src/render.rs`, `commands/common.rs` | Hide. Linux uses WebKitGTK |
| Updater, install | NSIS, `tauri-plugin-updater` | AppImage (updater supports it), flatpak later |

## Phases

1. **Build.** Add a GitHub Actions job on ubuntu with the Tauri Linux deps (webkit2gtk-4.1, libayatana-appindicator,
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
