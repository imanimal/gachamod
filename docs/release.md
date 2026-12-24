# Releasing gachamod

The steps in order, from a finished branch to every GameBanana page and Caimogu. Commands run from the repo root in
PowerShell. `scripts/release.mjs` and `scripts/build-installer.mjs` do the building and publishing; read their top
comments for every flag.

## 1. Once per PC

- `gh auth login` (the GitHub CLI, signed in as the repo's owner). `gh auth status` must pass or the release stops.
- The update signing key is `%USERPROFILE%\.tauri\gachamod.key`. Keep a copy off this PC. Without it no installed
  copy takes another update, ever. On a PC that hasn't released before, copy it over from the one that has:
  `Test-Path $env:USERPROFILE\.tauri\gachamod.key` must say True, or the release stops before it builds.
- `npm run posthog-key`: paste the PostHog **project** key (starts with `phc_`). It writes
  `%USERPROFILE%\.tauri\gachamod.env`, which every build reads. Without it the build sends no feedback, crash reports
  or usage counts, and the AI-read reports in `docs/telemetry.md` never arrive.
- Turn on the website once: github.com/imanimal/gachamod, Settings, Pages, Source: GitHub Actions. Do it before `main`
  is pushed, or the Website workflow fails.

## 2. Before the release

1. Every check passes: `cargo check`, `cargo test -p gacha-core`, `npx tsc --noEmit`, `npm test`.
2. Languages: `node scripts/i18n.mjs` shows 100% for every language, nothing missing.
3. The Linux workflow is green on the branch (`gh run list -R imanimal/gachamod --limit 5`). Its last run on
   `animal/collegiapp-pass` failed one core test on Linux,
   `live::reload_tests::a_showing_mod_whose_folder_went_is_hidden_by_keys` (run 50795470095): fix it or know why.
4. The cards and pages say what this version does. In this order, since each one uses the one before:
   1. `docs/brand/brand.md`: titles and lines, if a feature changed.
   2. Cards and the README banner: `node docs/brand/render.mjs` captures the app and makes all of them, English and
      Chinese.
   3. The facts per game in `GAMES` in `docs/gamebanana/posts.html` and `docs/caimogu/posts.html` (`fixTo`, `live`,
      `more`: `docs/gamebanana/README.md`, "Check before posting"), and the Games table in `README.md`.
   4. `docs/brand/listings.md`, if a line in it changed.
5. Commit everything. `release.mjs` refuses a dirty tree.
6. Push the branch and wait for its Linux run (point 3), then put it on `main`. `main` is behind; it fast-forwards:
   `git checkout main`, `git merge --ff-only animal/collegiapp-pass`, `git push origin main`. Releasing from another
   branch works but warns. Pushing `main` also publishes the website (step 6).
7. Optional, to try the exact installer first: `npm run installer`. It prints "Sending to PostHog at ..." (if it says
   `GACHAMOD_POSTHOG_KEY isn't set`, fix that first) and makes `target\release\bundle\setup\gachamod-setup.exe`.
   Running it updates your own install.

## 3. Release

```
npm run release -- 1.0.0 --notes "..."
```

- The version is yours to pick (now `1.0.0-alpha.3`). It sets the version in `src-tauri/tauri.conf.json`,
  `package.json`, `package-lock.json` and `Cargo.toml` and commits "Release <version>".
- Without `--notes`, the notes are the commit titles since the last tag. Write them yourself for the first public
  one. The script refuses notes with template wording (`node scripts/wording.mjs notes.txt` checks a file first).
- It builds setup and the installer (slow on this PC), signs the update with the key, writes `latest.json`, pushes,
  and makes the GitHub release `v<version>` marked Latest with `gachamod-setup.exe` (the download),
  `gachamod_<version>_update.exe` with its `.sig` (what installed copies download) and `latest.json`.
- Installed copies see it at their next check (at start and every 6 hours) and install it when they close.
- The release is Windows only. To add the Linux AppImage to it, see "Linux" below.
- `--kind fix` words it as a fix. `--force` installs it on every copy without asking; keep that for a broken release.

Without the signing key (another PC, a test version for a few people):
`npm run release -- <version> --unsigned --notes "..."`. It makes a GitHub prerelease with the same files, never marked
Latest, so installed copies don't hear of it and people download `gachamod-setup.exe` by hand. Later, on the PC with the
key, `npm run release -- --sign v<version>` signs the update file that is up there, adds `latest.json` and marks it Latest:
from then on every copy updates to it. `--dry-run` shows it first. Nothing is built again.

If the release is bad: `npm run release -- --promote v<last good version>` moves every copy back to that one (it
reads "going back", never as an upgrade). Then fix and release a new version.

## 4. Check the release

1. https://github.com/imanimal/gachamod/releases/latest: four files.
2. Download `gachamod-setup.exe` from there and run it. Windows SmartScreen warns (the exe isn't code-signed): More
   info, Run anyway. That's expected and every page says so.
3. A copy on the old version offers the update and installs it on close.
4. Trim build output: `node scripts/trim-target.mjs` (runs before every build anyway). Keep only the new installer.

## 5. GameBanana

The pages, their text and their pictures are in `docs/gamebanana/` (its README has the details).

1. Pictures: the cards from step 2 are in `docs/gamebanana/pictures/`, numbered in gallery order.
2. Open `posts.html` (`npm run dev`, then http://localhost:1420/docs/gamebanana/posts.html). Pick a game.
3. On GameBanana: Submit, Tool, pick the game. Title `gachamod`, the summary from the page, file `gachamod-setup.exe`
   from the release, the game's cards as the gallery in number order (the cover is the thumbnail), credits in the
   credits module (README list), tags Windows, development state, Rust and TypeScript. Add the GitHub release page as
   an alternate download.
4. Body pictures: upload the cards the body shows through the editor's image button (or imgur) and put each address in
   `IMAGES` at the top of `posts.html`. Then "Copy formatted" and paste. A card without an address comes out as
   `[picture: ...]`.
5. Post Genshin, Star Rail, ZZZ, WuWa, Endfield and HI3. The community games (PGR, P5X, GF2, Identity V, Stella Sora,
   Action Taimanin) once Play and loader setup are checked there.
6. When all are up, put their addresses in `LINKS` in `posts.html`, copy each body again and edit every page, so
   each links to the rest.
7. Once, after the first release: ask GameBanana staff for 1-click install and Remote Install (README, "Check
   before posting", last point).

Later versions: on every page, first replace the file with the new `gachamod-setup.exe`, then Add Update with the
version as the title and the changelog. GameBanana only takes an update once the page's file is the new one. Tick
"significant" for a big one: it bumps the page in the game's lists.

## 6. Website

`site/` publishes to GitHub Pages when a push to `main` changes it (`.github/workflows/site.yml`). Pages has to be on
first (step 1). To publish again by hand, run the Website workflow from the Actions tab. The address is
https://imanimal.github.io/gachamod/. Put it in the repo's About box with the description and topics from
`docs/brand/listings.md`. The download button always points at the latest release. `FALLBACK` in
`site/src/release.ts` is only shown when GitHub can't be reached: bump it with each release.

## 7. Caimogu

`docs/caimogu/README.md`: which circles, the post format, and the posts in Simplified Chinese
(`docs/caimogu/posts.html`, copy buttons). The Chinese cards are in `docs/caimogu/pictures/` (step 2). Post after the
GameBanana pages are up, since the posts link to them.

## 8. Linux

Not part of a release until someone has opened the AppImage on a Linux desktop and started a game with it
(`docs/linux.md`, "Needs a tester"). To try one: Actions, AppImage, Run workflow, tag empty, then download it from the
run's page. To put one on a release that is out:

1. The repo needs the signing key as a secret:
   `Get-Content $env:USERPROFILE\.tauri\gachamod.key -Raw | gh secret set TAURI_SIGNING_PRIVATE_KEY -R imanimal/gachamod`.
   It is the key every Windows copy trusts, so set it only for this. `GACHAMOD_POSTHOG_KEY` as a second secret makes
   the AppImage send feedback too.
2. Actions, AppImage, Run workflow, tag `v<version>` (about 15 minutes).
3. Say it in the README, the website's "Mac or Linux?" and the GameBanana links.

## 9. After

- Paste the release post and the Ko-fi text from `docs/brand/listings.md` where you want them.
- `README.md` and `site/` say what the app does now; check them against the release notes.
- Read new reports: `node scripts/reports.mjs` (docs/telemetry.md) pulls feedback and crashes in the AI-read format.
