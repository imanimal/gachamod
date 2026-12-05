# Security notes

Threat model: GameBanana content (descriptions, comments, links, archives), .gmod and settings files from other
people, extension packages and lists, and mod files. Links and folders open through `gacha_core::launch::shell_open`
(ShellExecuteW). Never pass an untrusted string to `cmd /C`: Rust only quotes arguments with spaces, so `&`, `|` and
`%` reach cmd.exe.

## What the 2026-12 pass changed

- Links and folders: ShellExecuteW instead of `cmd /C start`; `open_url` parses the URL and needs http(s) with a host.
- Descriptions: link text that names another host is replaced with the real link.
- .gmod: GameBanana links are rebuilt from the mod id, the manifest read and previews are capped, option values and
  key edits with control characters are refused, shell-link files (.url .lnk .scf .library-ms) are left out.
- Archives: dense-archive (bomb) check, skipped 7z/RAR entries count toward the budget, shell-link files left out,
  ini reads capped in install.rs.
- Mod ini `filename` paths that are rooted, UNC or streams are treated as missing without touching the disk.
- Settings import: pre-launch commands and launch exes are checked; UNC banners and icons are dropped.
- Extensions: `needs[].open` is an allowlist of plain app links, an extension can't open an exe inside the app's data
  folder or read it, an install is refused when the package asks for more than the list showed, updates that ask
  for more come in turned off, forwarded keys need focus and user activation, lists other than the default show
  their host.
- Fixers: a fixer is not run from inside a mod that ships runnable files; GameBanana fixer URLs must be
  `gamebanana.com/dl/<file id>`; bat fixers get NoDefaultCurrentDirectoryInExePath, Python gets PYTHONSAFEPATH.
- Crash reports on exit keep only the app's own log lines.
- 3D view: recursion and draw list limits in mesh.rs.

## Still to check or do

- F1 and other F-key shortcuts typed inside an extension page: forwarded keys now need `navigator.userActivation`.
- New UI strings in Extensions (From {site}, the turned-off update toast) have no translations yet.
- Fixer downloads still trust GameBanana's MD5 and virus scan; pinning hashes in `data/fixes/*.json` would close it.
- `ai_files.rs` reads whole ini files with no cap; `account.rs:63` still logs the GameBanana member id.
- The Mods grid still redraws on scan progress through Library.tsx `scanFill` and ModGrid.tsx `fixFill`.
- Removing a mod copies its folder to the trash on the data drive, even when the Mods folder is on another drive.
- `npm run app` smoke test: open a link in a description, a mod folder, an extension page, and import a .gmod.
