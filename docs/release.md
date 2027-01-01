# Releasing gachamod

The steps in order, from a finished branch to every GameBanana page and Caimogu. Commands run from the repo root in
PowerShell. `scripts/release.mjs` and `scripts/build-installer.mjs` do the building and publishing; read their top
comments for every flag. The first public release with the GameBanana pages:
`docs/gamebanana/UPLOAD.md`.

## 1. Once per PC

- `gh auth login` (the GitHub CLI, signed in as the repo's owner). `gh auth status` must pass or the release stops.
  To push a changed file in `.github/workflows`, the sign-in needs one more right, once:
  `gh auth refresh -h github.com -s workflow`. Without it GitHub refuses the whole push. `appimage.yml` waits for that.
- The update signing key is `%USERPROFILE%\.tauri\gachamod.key`. Keep a copy off this PC. Without it no installed
  copy takes another update, ever. On a PC that hasn't released before, copy it over from the one that has:
  `Test-Path $env:USERPROFILE\.tauri\gachamod.key` must say True, or the release stops before it builds.
- That key is a new one since 2026-12-24 (id 48E8C64D6A2C9B10, `pubkey` in `src-tauri/tauri.conf.json`). The one before
  (185AEE92DDFBA6C7) is retired: put the new file over it on the other PC. Copies of alpha 3 and 4 only trust the old one.
  They say an update didn't pass the signature check and name the releases page, and need one download by hand.
- `npm run posthog-key`: paste the PostHog **project** key (starts with `phc_`). It writes
  `%USERPROFILE%\.tauri\gachamod.env`, which every build reads. Without it the build sends no feedback, crash reports
  or usage counts, and the AI-read reports in `docs/telemetry.md` never arrive.
- Turn on the website once, before `main` is pushed, or the Website workflow fails:
  `gh api -X POST repos/imanimal/gachamod/pages -f build_type=workflow` (by hand: Settings, Pages, Source: GitHub Actions).

## 2. Before the release

1. Every check passes: `cargo check`, `cargo test -p gacha-core`, `npx tsc --noEmit`, `npm test`. After a change to
   packages, crates, fonts or fix data also `node scripts/notices.mjs`, which writes `THIRD-PARTY-NOTICES.md` (the
   release stops when that file is out of date). Data nobody gave a yes for: `licences.md` in the private notes.
2. Languages: `node scripts/i18n.mjs` shows 100% for every language, nothing missing.
3. The Linux workflow runs on every push (`gh run list -R imanimal/gachamod --limit 5`). Windows releases don't wait for
   it, but know why it's red. alpha 4 (run 51493330081) failed three core tests, all of them the tests' own doing: files
   listed in another order, a drive letter, an import too quick to stop halfway. Fixed since, not run on Linux yet.
4. The cards and pages say what this version does. In this order, since each one uses the one before:
   1. `docs/brand/brand.md`: titles and lines, if a feature changed.
   2. Cards and the README banner: `node docs/brand/render.mjs` captures the app and makes all of them, English and
      Chinese.
      The thumbnails come in editions: `node docs/brand/covers.mjs use <letter>`.
   3. The facts per game in `GAMES` in `docs/gamebanana/posts.html` (`node docs/gamebanana/build.mjs` checks them against
      the code) and `docs/caimogu/posts.html`, and the Games table in `README.md`.
   4. `docs/brand/listings.md`, if a line in it changed.
5. `node scripts/first-mods.mjs`: every mod the first start offers installs whole into a made-up game (loads about 450 MB from GameBanana once).
   One with a ✗ falls out of `src/screens/first/picks.ts`; the script's first lines say how to look for another.
6. Commit everything. `release.mjs` refuses a dirty tree.
7. `npm run release -- <version> --dry-run --notes "..."` runs every check there is before a build and stops.
8. Optional, to try the exact installer first: `npm run installer`. It prints "Sending to PostHog at ..." (if it says
   `GACHAMOD_POSTHOG_KEY isn't set`, fix that first) and makes `target\release\bundle\setup\gachamod-setup.exe`.
   Running it updates your own install.

## 3. Release

```
npm run release -- 1.0.0 --notes "..."
```

- The version is yours to pick, and only a name: copies go by the build number in `crates/gacha-core/build.txt`, which the script
  counts up and nobody sees. The same version again: `--replace` puts the new build in place of the one that is out, page, files
  and tag. Each file goes up beside the old one, is checked, and then takes its name, so the download stays up when an upload fails: run
  the same command again with `--built`. Copies from before 2026-12-27 (1.0.0, 1.1.0) know no builds and only take a release with another version.
  It sets the version in `src-tauri/tauri.conf.json`,
  `package.json`, `package-lock.json` and `Cargo.toml` and commits "Release <version>".
- Without `--notes`, the notes are the commit titles since the last tag. Write them yourself for the first public
  one. The script refuses notes with template wording (`node scripts/wording.mjs notes.txt` checks a file first).
- It builds setup and the installer (slow on this PC), signs the update with the key, writes `latest.json`, pushes,
  and makes the GitHub release `v<version>` marked Latest with `gachamod-setup.exe` (the download),
  `gachamod_update_<build>.exe` with its `.sig` (what installed copies download) and `latest.json`.
- Installed copies see it at their next check (at start and every 6 hours) and install it when they close. After a new
  signing key they can't, and the notes ask for a download by hand by themselves.
- Then `git push origin HEAD:main`. `main` is behind and fast-forwards, once votes.yml's daily commit is in: `git fetch origin main`,
  `git merge origin/main` first (only `curated/votes.json` can differ). That publishes the website (step 6), and the pages'
  pictures and credits load from there. After the release, so the site's button never gives people the version before.
- The release is Windows only. To add the Linux AppImage to it, see "Linux" below.
- `--kind fix` words it as a fix. `--force` installs it on every copy without asking; keep that for a broken release.

Without the signing key (another PC, a test version for a few people):
`npm run release -- <version> --unsigned --notes "..."`. It makes a GitHub prerelease with the same files, never marked
Latest, so installed copies don't hear of it and people download `gachamod-setup.exe` by hand. The website, the pages and
every `releases/latest` link keep giving people the version before, so it's not for a release anybody is told about. Later,
on the PC with the key, `npm run release -- --sign v<version>` signs the update file that is up there, adds `latest.json` and
marks it Latest: from then on every copy updates to it. `--dry-run` shows it first. Nothing is built again. Not for alpha 4:
that one was built for the old key.

If the release is bad: `npm run release -- --promote v<last good version>` moves every copy back to that one (it
reads "going back", never as an upgrade). Then fix and release a new version. It can't go back past a new signing key, so
the first release after alpha 4 has nothing to go back to: fix and release the next one, or delete it from GitHub.

## 4. Check the release

1. https://github.com/imanimal/gachamod/releases/latest: four files.
2. Download `gachamod-setup.exe` from there and run it. Windows SmartScreen warns (the exe isn't code-signed): More
   info, Run anyway. That's expected and every page says so.
3. A copy on the old version offers the update and installs it on close.
4. Trim build output: `node scripts/trim-target.mjs` (runs before every build anyway). Keep only the new installer.

## 5. GameBanana

`docs/gamebanana/UPLOAD.md` has all of it: what only the owner can do, then every step and every field. The text, the pictures
and the credits are in `docs/gamebanana/` (README). `node docs/gamebanana/build.mjs --post` and
`node work/build/release/fill.mjs --online` say what's missing before a page goes up.

Silver Palace first, then a look at it, then Genshin and ZZZ, then NTE, Star Rail, WuWa, Endfield and HI3. The community
games (PGR, P5X, GF2, Identity V, Stella Sora, Action Taimanin) once Play and loader setup are checked there. Once the first
page is up: ask GameBanana staff for 1-click install and Remote Install (README, "Check before posting", last point).

Later versions: on every page, first replace the file with the new `gachamod-setup.exe`, then Add Update with the
version as the title and the changelog. GameBanana only takes an update once the page's file is the new one. Tick
"significant" for a big one: it bumps the page in the game's lists. GameBanana asks not to update several pages in a short
time, so spread them out, and small fixes get the new file without an Update.

## 6. Website

`site/` publishes to GitHub Pages when a push to `main` changes it (`.github/workflows/site.yml`). Pages has to be on
first (step 1). On 2026-12-24 it wasn't, and the address answered 404. To publish again by hand, run the Website workflow
from the Actions tab. The address is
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
- Fix votes, once: `votes.yml` counts what players say about fixes only when the repo has a PostHog key that may read.
  1. PostHog, Settings, Personal API keys: a new one with the scopes `query:read` and `project:read`, for gachamod's project alone.
  2. `gh secret set GACHAMOD_POSTHOG_READ_KEY -R imanimal/gachamod` and paste it. For the EU server also `GACHAMOD_POSTHOG_HOST` (`https://eu.i.posthog.com`).
  3. Actions, Fix votes, Run workflow, once `votes.yml` is on `main`: it should end green. From then on it runs every day by itself.
- Read new reports: `node scripts/reports.mjs` (docs/telemetry.md) pulls feedback and crashes in the AI-read format.
