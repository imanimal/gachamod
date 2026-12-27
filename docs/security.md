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
  for more come in turned off (another path, link or download page of a needed app counts, `app_key`), an app, a link or a
  page of gachamod opens only after a click in the page, forwarded keys need focus and user activation, lists other than the default show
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
- `gachamod://rdl/...` pairing links ask first (screens/browse/PairConfirm.tsx). Their key never goes in a report: the call's
  argument is hidden (`SECRET_ARG` in lib/tauri.ts) and `logs::scrub` blanks the link in any spelling. A new call that takes a
  secret goes in `SECRET_ARG`.
- Shared themes: `cssProblem` (lib/theme.ts) reads CSS in the browser's order, comments, strings and url() as they come, and
  lets only `data:` pictures and fonts and `#id` through. Never strip comments or strings from CSS before checking it. `scopeCss`
  checks again what the browser's own parser made of it.
- Extension pages talk over a message port they send with a key Rust put in the page, good once and for that package
  (`new_page_key`): `e.source` and the origin of a sandboxed frame stay the same when it shows another site. The bridge is
  written into the page under a nonce; never serve it at an address of its own, or any page could load a key.
- `permissions.manage`: never add an ability that deletes, writes files, runs programs, or reaches settings, sign-ins, the
  AI helper or other extensions. A new one needs its check in `gate.ts` and `extensions/manage.rs`, a line in `extensionPerms.ts`
  and tests for a call without a click, without the permission, after it was taken away, and with another game's ids.
- Extension pages: a path on another computer is refused before it's touched. Never loosen `connect-src 'none'` in
  commands/extensions.rs: on Windows Tauri's invoke key is in every frame and `gmext.localhost` counts as local, so
  that line alone keeps a page from the app's commands.
- `fileUrl` shows no picture for an asset address on another computer. Reports leave out the GameBanana account: its setting,
  and the name and member id wherever a step, page or log line has them (`without_me` in reports.rs).

## Updates, repair and uninstall

gachamod often runs as administrator, and every program of the player can write to %TEMP% and to gachamod's own folder. So:

- A program gachamod or setup is about to start goes through `crates/gacha-trust`: `Folder::new` (random name, must be new; as
  administrator in C:\ProgramData, where only administrators can write), `Folder::put` or `Held::open` (others can only read
  it), then the check on what the held file holds, then the start, and the hold stays until NSIS is done. Never start an
  installer by a path that was checked and let go.
- As administrator gachamod starts only the setup.exe it was built with, from a copy in that folder: its SHA-256 is in
  gachamod.exe (`GACHAMOD_SETUP_SHA256`, scripts/build-installer.mjs). With another setup.exe an update runs the signed
  installer without setup, and Settings opens setup without administrator rights (`src-tauri/src/own_setup.rs`).
- As administrator setup runs gachamod's uninstall.exe with the signed-in user's rights: nothing says what should be in it.
- The lists of what gachamod put into the games lie where any program can write. Before setup deletes a mod in a game it checks
  the folder by its real path (only the four places the two games load mods from, on a drive of this PC), holds it so that no
  part of the path can change (`gacha_trust::hold_folder`), and takes only `.pak`, `.utoc`, `.ucas` and `.sig` files there that
  have the size and time on the list and in the player's library (`src-setup/src/leave.rs`). Never a path from the list.
- Setup starts and deletes files in gachamod's folder only when they say they are gachamod's (`src-setup/src/files.rs`). That
  keeps other programs' files safe from it; it is no proof against a program that wants to be taken for gachamod, so the rules
  above for administrator rights stay as they are.
- Mods with a program (Silver Palace, Neverness to Everness; `gacha_core::paks::code`): the only place gachamod copies a stranger's
  program into a game's folder, often as administrator. Any program can write into gachamod's data folder and the library, so:
  - the list of what gachamod put there lies beside the game's exe (`gachamod-programs.json`). `guard.rs` has the only names that are ever
    written or deleted (`.asi`, `.dll`, `.lua` and settings files below `Binaries\Win64`, never the anti-cheat's folder, through a link,
    or a file whose SHA-256 isn't the noted one), and the uninstaller compiles the same file.
  - as administrator gachamod only copies programs it brought into the library itself, by SHA-256 in `HKLM\SOFTWARE\gachamod\Programs`
    (`known.rs`). Any other waits for the player's "Use it anyway" in Problems. Without those rights there is nothing to hand on.
  - a program is read once, hashed, and written from those bytes. UE4SS and Ultimate ASI Loader are pinned by SHA-256, checked at every
    use, and UE4SS's settings come out of that release, never from the data folder.
  - a settings file, a pack or a link can't say yes to the loader, and a file GameBanana's virus check flagged isn't downloaded.
  - not covered: a mod's settings files go in without a check, and what a mod does with them is the mod's business.
- Programs of Windows (cmd, ping, explorer) start by their full path: by name, one lying beside setup or in %TEMP% comes first.
- Open: after an update in the background, a setup running as administrator starts the new gachamod.exe as administrator
  without a Windows question (`sys::launch_background`), from gachamod's own folder. A program that swaps gachamod.exe or puts
  a DLL beside it in that moment gets those rights. Asking Windows there closes it, at the price of a question out of nowhere.
- Open by nature: gachamod's folder belongs to the player, so the next Windows question for gachamod could be for a swapped one.

## The command line and administrators

Decision, 2026-12: while gachamod runs as administrator (the installer's default), only administrators get to its pipe. No
smaller set of commands for normal programs. `gachamod_cli::rights` writes the list for the pipe out (Windows and
administrators; plus the user while gachamod runs without), and `who_may_connect` in src-tauri/src/cli.rs tries it.

What was weighed: reading, mods on and off, profiles, and installing a GameBanana mod by its number. None is safe to offer,
because everything gachamod acts on is in places each program of the user can write:

- **Junctions.** Anyone can make one in Mods without special rights. `what_is_done_to_a_linked_mod_lands_where_the_link_leads`
  (gacha-core library/tests.rs) shows it: off renames a folder outside Mods, an install puts the download's files there,
  and a scan alone writes `.gachamod.json` there. As administrator that is a DLL in any program's folder.
- **The database** (`%APPDATA%`) holds the Mods, loader and game folders, the queue, and the launch options with their
  programs. A normal program can write it, so "only ids, no paths in the arguments" keeps nothing out.
- **Checking first loses the race.** The link is swapped between the check and the rename. Players also have real links
  in Mods, so links can't be refused either.
- **Asking the person once** ("allow this terminal?") lets every program of the user in: Windows can't tell them apart,
  and they can write into each other.
- **Reading only** would leave out the scan and need a second way in with fewer rights, for a chatbot that can look and
  not touch. Not worth a hole.

Settings, AI helper has a button that opens a terminal with gachamod's own rights (`cli_terminal`). That opens nothing for
other programs: they can't press buttons in a window that runs as administrator, and `call` refuses the command. It starts
Windows' own cmd by its full path, without the player's AutoRun.

What would be sound: all file work done with the caller's rights (`ImpersonateNamedPipeClient`). The work runs in the
window's page, async tasks and other threads, so that is a rebuild. Or a gachamod without administrator rights that does
the work.

A normal program can already set these traps and wait for the player to press something, change gachamod's files in
`%LOCALAPPDATA%`, or edit the launch options in the database. That is what running a program from a user's folder as
administrator means. The pipe must not add a way to do it at will.

- `call` (src/cli/risks.ts): each registered command is in one list, and one in none is refused. risks.test.ts goes over
  them all and reads their Rust source for the ones called harmless. `settings_set` takes an allow list, letter by letter.
  Only arguments the command has are taken: an extra `on=false` used to pass for turning something off.
- `launch_config_set`: XXMI's fields go through `EXTRA_KEYS`, or `run_pre_launch` would have come in as an extra.

## Files from GitHub (`curated/`)

What gachamod reads from `main` while it's open (`patches.rs`) isn't signed. Whoever can push to `main` can tell every copy that a hash
changed, that bones have other numbers, or that a fix is off. Checked swaps and repairs then go into mods by themselves, each with a
backup. So keep it at that:

- Never a program, command, path or link in these files, and never the version or checksum of one gachamod fetches. A fixer goes by the
  id of a source this version was built with. Names that end up in an ini or a file name are letters and digits (`Split::fits_a_model`), numbers have
  bounds, and a field nobody knows refuses the file.
- `games.json` can name the package of a new game's loader, which runs in that game: only from the people whose packages gachamod installs
  anyway (`OWNERS` in remote_games.rs).
- The day one of them has to name a new program or address, sign them first (the update key, `minisign-verify` as in src-setup).
- `votes.json` comes from what players say, and anybody can make up players: it can take a fix out of Fix all, never put one in, and it names only
  fixers this version was built with. Its numbers are no proof that a program is harmless.
- `main` is worth guarding: two-factor sign-in on the account, and no pushes by anyone else (`votes.yml` pushes `curated/votes.json`, nothing else).

## Still to check or do


- F1 and other F-key shortcuts typed inside an extension page: forwarded keys now need `navigator.userActivation`.
- Fixer downloads still trust GameBanana's MD5 and virus scan; pinning hashes in `data/fixes/*.json` would close it.
- `ai_files.rs` reads whole ini files with no cap.
- The Mods grid still redraws on scan progress through Library.tsx `scanFill` and ModGrid.tsx `fixFill`.
- Removing a mod copies its folder to the trash on the data drive, even when the Mods folder is on another drive.
- `migrate_undo` deletes the pictures its record names wherever they are (migrate.rs `undo`). The window makes the record itself,
  and `call` asks first, but nothing checks that they lie in Mods.
- `npm run app` smoke test: open a link in a description, a mod folder, an extension page, and import a .gmod.
