# Security notes

Threat model: GameBanana content (descriptions, comments, links, archives), .gmod and settings files from other
people, extension packages and lists, and mod files. Links and folders open through `gacha_core::launch::shell_open`
(ShellExecuteW). Never pass an untrusted string to `cmd /C`: Rust only quotes arguments with spaces, so `&`, `|` and
`%` reach cmd.exe.

## What the 2026-12 pass changed

- Links and folders: ShellExecuteW instead of `cmd /C start`; `open_url` parses the URL and needs http(s) with a host.
- Descriptions: link text that names another host is replaced with the real link.
- .gmod: GameBanana links are rebuilt from the mod id, the manifest read and previews are capped, option values and
  key edits with control characters are refused, shell-link files (.url .lnk .scf .library-ms) are left out. A profile's
  icon picture comes only out of the file's media folder, never from a path it names.
- Archives: dense-archive (bomb) check, skipped 7z/RAR entries count toward the budget, shell-link files left out,
  ini reads capped in install.rs.
- Mod ini `filename` paths that are rooted, UNC or streams are treated as missing without touching the disk.
- Settings import: pre-launch commands and launch exes are checked; UNC banners and icons are dropped.
- Extensions: `needs[].open` is an allowlist of plain app links, an extension can't open an exe inside the app's data
  folder or read it, an install is refused when the package asks for more than the list showed, updates that ask
  for more come in turned off, forwarded keys need focus and user activation, lists other than the default show
  their host.
- Fixers: a fixer is not run from inside a mod that ships runnable files; GameBanana fixer URLs must be
  `gamebanana.com/dl/<file id>`; bat fixers get NoDefaultCurrentDirectoryInExePath, Python gets PYTHONSAFEPATH. None
  runs before the player said yes to exactly these files (gacha-core fixers/consent.rs, docs/fixers.md "Asking first"):
  never start one without a `Cleared`, and keep the answers out of the settings table. A script's path reaches cmd in a
  variable, so an `&` in a tool's or mod's name stays part of the path.
- Crash reports on exit keep only the app's own log lines.
- 3D view: recursion and draw list limits in mesh.rs.
- Settings import: paths on another computer are refused before they're touched; `extensions.state`, `linux.runner` and
  `telemetry.id` never go in or out; a file can turn telemetry off, never on.
- `gachamod://rdl/...` pairing links ask first (screens/browse/PairConfirm.tsx).
- Extension pages talk over a message port they send with a key Rust put in the page, good once and for that package
  (`new_page_key`): `e.source` and the origin of a sandboxed frame stay the same when it shows another site. The bridge is
  written into the page under a nonce; never serve it at an address of its own, or any page could load a key.
- `permissions.manage`: never add an ability that deletes, writes files, runs programs, or reaches settings, sign-ins, the
  AI helper or other extensions. A new one needs its check in `gate.ts` and `extensions/manage.rs`, a line in `extensionPerms.ts`
  and tests for a call without a click, without the permission, after it was taken away, and with another game's ids.
- Extension pages: a path on another computer is refused before it's touched. Never loosen `connect-src 'none'` in
  commands/extensions.rs: on Windows Tauri's invoke key is in every frame and `gmext.localhost` counts as local, so
  that line alone keeps a page from the app's commands.
- `fileUrl` shows no picture for an asset address on another computer. Reports leave out the GameBanana account.

## Still to check or do

- F1 and other F-key shortcuts typed inside an extension page: forwarded keys now need `navigator.userActivation`.
- New UI strings in Extensions (From {site}, the turned-off update toast) have no translations yet.
- Fixer downloads still trust GameBanana's MD5 and virus scan; pinning hashes in `data/fixes/*.json` would close it.
- `ai_files.rs` reads whole ini files with no cap; `account.rs:63` still logs the GameBanana member id.
- The Mods grid still redraws on scan progress through Library.tsx `scanFill` and ModGrid.tsx `fixFill`.
- Removing a mod copies its folder to the trash on the data drive, even when the Mods folder is on another drive.
- `npm run app` smoke test: open a link in a description, a mod folder, an extension page, and import a .gmod.
