# Working on gachamod

This file is for a coding assistant that someone has pointed at this repo to fix a bug or make a change. If that's
you, read this first, then `CLAUDE.md` for the working rules.

## Before changing anything

- The licence is CC BY-ND 4.0 (`LICENSE`). People may change the code for themselves, but a changed build may not be
  shared. A fix reaches other players only as a pull request to this repo. Don't offer to package, upload or
  share a modified build.
- Installed copies update only from releases signed with the maintainer's key. Don't edit `scripts/release.mjs`,
  `scripts/build-installer.mjs`, the updater settings in `src-tauri/tauri.conf.json`, or the version numbers.
- The app moves, renames and deletes files in the player's Mods folders. `npm run dev` touches none of them. With
  `npm run app`, setting `GACHAMOD_DATA` to an empty folder keeps the app's own data (database, trash, downloads)
  apart, but it still finds and changes the player's real games and Mods folders. Say so before running it.

## Where things are

| Path | What it holds |
| --- | --- |
| `crates/gacha-core/src` | All logic: games, library, profiles, mod inis, `.gachamod` packs, installs, the download queue, XXMI, launching. No UI code. |
| `src-tauri/src` | Thin Tauri commands that call gacha-core through `state::blocking`. |
| `src` | React UI. `src/screens` per page, `src/ui` the kit, `src/lib/api` mirrors the Tauri commands, `src/lib/demo` fakes them for the browser demo. |
| `src/lib/i18n` | Translations. English text is the key; `zh-CN.json`, `zh-TW.json`, `ja.json`, `ko.json`, `es.json`, `pt-BR.json` and `ru.json` map it to the other languages. |
| `docs/spec.md` | What each screen does, which area owns which files, and the shared contract between Rust and TypeScript. Read the section for the area you're changing. |
| `docs/research.md` | Facts about the games, GameBanana's API, XXMI and other mod managers. |
| `docs/i18n.md` | Rules for any text a player reads. |

Each Rust file starts with a `//!` comment saying what it does and which area owns it. Read that before editing.

## Setup

Windows only. Needs Rust (stable), Node 22.12 or newer, WebView2 and the MSVC build tools.

```
npm install
npm run app
```

`npm run app` runs the real app with live reload: changes under `src` show in under a second, and Rust changes
rebuild and restart the window. `npm run dev` runs only the UI in a browser at http://localhost:1420 with fake local
data and the real GameBanana, which is enough for most UI bugs. Don't run `npm run installer` or `npm run release`
to test a change.

`npm run app:admin` runs the same as administrator, which the in-game menu needs in games that run as one (Zenless Zone
Zero does). It doesn't restart by itself after Rust changes: press Enter in its window for that. It always
uses your real gachamod data: Windows doesn't pass `GACHAMOD_DATA` on to a program started as administrator.

`npm run app:attach` is `npm run app` on a dev server that already runs on port 1420. `npm run setup` opens the
installer's window from source while `npm run dev` runs. The `.gmod` file format is in `crates/gacha-core/src/pack.rs`.

## Finding the code behind an error

1. Get the exact English text. If the player's app is in another language, search the values in
   `src/lib/i18n/<lang>.json`. The key on that line is the English. Placeholders like `{name}` or `{n}` stand for
   the changing part, so search for the words around them.
2. Search the repo for that text. Messages written in TypeScript are in `src`, inside `t("...")` or `tn(...)`.
   Messages from the backend are in `crates/gacha-core/src` or `src-tauri/src`, often inside `format!` or an error
   type in `crates/gacha-core/src/error.rs`.
3. Read the log. It's `%APPDATA%\app.gachamod.desktop\logs\gachamod.log` (newest lines last, older ones in
   `gachamod.old.log`). A panic leaves `crash-<time>.json` in the same folder.
4. For a UI error, press Shift+` in a gachamod you run from source (a release doesn't have it). The developer console shows
   the window's console and the backend's log lines as they happen.

## Making the change

- Keep it to what the bug needs. Follow the existing code in the file rather than adding a new pattern.
- Logic goes in gacha-core with a unit test next to it. UI code only calls commands.
- A new Tauri command needs its wrapper in `src/lib/api`, a fake in `src/lib/demo` and a line in
  `src/lib/activity.ts` saying what it's waiting on. If a big library can keep it busy for over a second, it runs in
  `blocking_job` and counts what it does (`progress::each`).
- No press may look ignored. The loading ring, the words and the tick come by themselves with any backend call or web
  request, so don't add a spinner. What's left to you: long work that is neither goes through `track()`, a disabled
  control says why in its `title`, a shortcut with nothing to do says so, and an error is never thrown away. "What a press
  shows" in `docs/spec.md` has the rest. Check it with the demo slowed down: `slow 2500` in the developer console, or
  `?slow=2500`.
- Any text a player reads goes through `t()` with a plain string literal (`docs/i18n.md`). A new message from Rust
  gets its pattern in `src/lib/i18n/backend.ts`. Leave the translation files alone unless you're fixing a
  translation.
- Follow the product and writing rules in `CLAUDE.md`: plain sentence-case text, no em dashes, every action works
  with mouse, keyboard and controller, and a player's files are never deleted outright (removed mods go to the
  app's trash).
- No personal names, email addresses or `C:\Users\<name>` paths in code, tests or commit text. Use `%APPDATA%`,
  `%USERPROFILE%` or relative paths.

## Checks

Run all four from the repo root. A pull request should pass every one.

```
cargo check
cargo test -p gacha-core
npx tsc --noEmit
npm test
```

## Pull requests

One fix per pull request, on a branch off `main`. In the description, give the error or behaviour the player saw,
its cause (file and function), what changed, and how it was checked. If it needs a game to confirm and you couldn't
run one, say so in the description.
