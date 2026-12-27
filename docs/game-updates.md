# When a game gets a new version

What to do when someone says "gachamod needs updating for ZZZ 3.4" (or any game and version). The goal is a release
where mods the update broke show up as broken in Mods › Problems and as many as possible get fixed in one click.

`docs/fixers.md` has the details on every fixer, the JSON format and the upstream feeds. This file is the order to do
things in. Work on a new `animal/` branch.

## 1. Find out what changed

Search before touching any data. Useful searches, with the game's short name and version:

- GameBanana tools for the game, newest first (ids in fixers.md, Finding new fixers):
  `https://gamebanana.com/apiv11/Tool/Index?_nPage=1&_nPerpage=50&_aFilters[Generic_Game]=<id>&_sSort=Generic_Newest`.
  Anything posted since the update with fix, hash, remap, repair, update or convert in the name. Open each one's
  `Tool/<id>/ProfilePage` and read the description and file names.
- GameBanana mods and threads posted in the days after the update that say "fixed for <version>": their update
  notes often list which characters broke.
- GitHub: the repos in fixers.md "Upstream" for that game (new commits, new release tags), plus a search for
  `<game> mod fix <version>`, `<game> hash <version>` and, for the HoYoverse games, `<game short> hash变动 <version>`
  and `<version> 修复`. Chinese modders often post the hash log first.
- The importer: the model importer's GitHub repo (`leotorrez/ZZMI-Package`, `SpectrumQT/WWMI-Package`, the list is in
  `crates/gacha-core/src/xxmi_setup.rs`) and `SpectrumQT/XXMI-Launcher`. A game update sometimes needs a new importer
  before any mod loads at all. Its release notes say so.
- The asset repos (`*-Model-Importer-Assets`): a commit that changes `PlayerCharacterData/<Char>/hash.json` after the
  update date is a hash change, and diffing that file gives old and new hashes even when no fixer exists yet.

Write down, per source: what it covers, its licence, and the date checked. Discord servers (AGMG and others) can't be
read, so if everything points there, say so in the report.

## 2. Update the importer side if needed

If the importer or XXMI Launcher has a release for the new version, check that gachamod's XXMI setup still installs
and updates it (`xxmi_setup.rs`, `xxmi.rs`). A changed config key or package layout needs a code change here. If
nothing changed, skip this.

## 3. Add the hash data

Data lives in `crates/gacha-core/data/fixes/<game>.json` and is compiled into the app. Players who don't have the new
release yet get the same changes from files on GitHub (see "Without a release" below).

- Add a `versions[]` block for the new version and source: `{version, source, hashes[], rules[]}`.
- Each hash: `old`, `new` (8 lowercase hex), `character`, `part`, `kind`, `from` (the version the old hash belonged
  to). Mark `current: true` when the new hash is in the source's live table.
- Set `current_version` to the new version and `generated` to today.
- Add the source to `sources[]` if it's new, with `license`, `checked` and `used`, and to `scripts/notices/list.mjs`
  (then `node scripts/notices.mjs`).
- A model rebuilt so that no swap can repair it (parts split or merged, mesh redone) gets a `model_change` rule with
  `trigger_hash` (old hashes that only the old model has) and `tool` (the fixer that comes closest). Those mods show
  "Needs its author".
- A change that needs a buffer rewrite gets a rule with `tool` set to the fixer that does it, so Fix downloads and
  runs that fixer.
- Licences: hashes and rule parameters are facts, so they can come from MIT or GPL tools (credit them in `sources[]`).
  Don't copy GPL files or code: gachamod is CC BY-ND, and GPL material can't go into it. CC BY-NC-ND fixers can't be
  copied either without their author's yes: only link them in `tool`, and gachamod downloads and runs the author's own file.
- Genshin: SilentNightSound lets us use the table of Fix All Character Mods (GameBanana 16433) with credit. Download the source zip
  of the new version, read it, then `py -3 -I -X utf8 scripts/gi-fix-table.py <the .py>` says what is in it and how it compares with
  our own pairs, and `write=1` puts it in place of the last version. The script is never run. The tool stops when the program part
  changed, a comment names somebody it doesn't know, or there is a new bone table: read what that does first. `out=1` takes
  everything of it out again, should the author ask.
- Run into the same old hash going to two different new hashes? Add it to `conflicts[]` with what was chosen.
- Check every pair from an asset dump before adding it. Compare it with the fixer scripts for that version when
  there are any. Leave it out if the new hash belonged to another character's folder before the commit, if the old
  hash is still used by mods made after the update, or if a fixer maps the old hash somewhere else. Mark it
  `unconfirmed: true` if its version is a guess and nothing backs it, or if a texture's new hash is another slot's
  old hash. A wrong pair calls a working mod broken and its swap can stop the mod loading (GI 5.2, fixers.md).
- Then `py -3 -I -X utf8 work/build/tools/after-install/undo_pairs.py <game> write=1`: takes pairs out of use that mods disprove and
  writes beside every other one how many authors of new mods go by the old and the new hash (`uses`). The tests refuse a pair
  without those numbers, or one whose old hash new mods still use.
- A pair that was in a release and turns out wrong stays, with `"unconfirmed":true,"wrong":true`: gachamod then offers mods it
  changed that way their old hash back (fixers.md, "Wrong pairs").

Mods themselves say more than any fixer, a week or two after an update: `work/build/tools/after-install/` reads the hashes
of every mod on GameBanana and finds the pairs that changed (docs/fixers.md, "The mod survey").

### Without a release

Players' copies read six files from `curated/` on GitHub's `main`: when gachamod starts, every 2 hours while no game runs, at once
when a game's own files changed, and when the player presses the button under Fixes (`crates/gacha-core/src/patches.rs`, the switch
"Game data" in Settings). GitHub's copy lags up to 5 minutes.

| File | Says | Made |
|---|---|---|
| `fixes.json` | hashes that changed, pairs that are wrong (`wrong`) or have too little behind them (`off`), index counts | by the script |
| `rules.json` | new models, changes for a fixer, bones, moved texture slots, and pairs a swap alone isn't enough for | by the script |
| `characters.json` | new characters and outfits: names, model, body and outfit hashes | by the script |
| `known-bad.json` | fixes, fixers and mods to stay away from (below) | by hand |
| `games.json` | a game that came out (docs/petit-planet.md) | by hand |
| `votes.json` | for how many players each fix worked: `{ "<fix>": { "yes": 41, "no": 4 } }`, the names at the top of `crates/gacha-core/src/votes.rs` | once a day by `.github/workflows/votes.yml` |

They hold data only: no program, link, path or command. A fixer is named by its `sources[]` id, and one the player's version
doesn't know needs a release. One entry that doesn't fit drops its file, and the copy read before stays. What GitHub says counts
only when it is newer than the built-in data (`votes.json` has no date: the copy read last counts). New hashes and rules are treated like built-in ones: checked fixes go in by
themselves, with a backup and Undo, the rest is offered.

1. Bring this tree's data up to date (above). For pairs from mods: `node work/build/mod-corpus/crawl.mjs`, then in
   `work/build/tools/after-install/` `crawl_inis.py`, `crawl_api.py talk`, a line for the update in `succession.py` (PATCHES),
   `facts.py`, `talk.py mods`, and `update.py since=<last release tag> write=1`, which stops at a pair that would break mods that work.
2. `node scripts/patches.mjs` makes the first three files from what changed since the last release (`--since <tag>` for another one,
   `--dry-run` to only look). It says in words what players get and what waits for the release, checks every file with the app's own
   reader, and stops when a released copy with the files would do anything else than this tree's build.
3. Show the owner that text and `git diff curated`. After their yes, and only `curated/`, on `main`:
   `git fetch origin main`, `git worktree add ../gachamod-main origin/main`, copy the changed files into its `curated/`, commit there,
   `git push origin HEAD:main`, `git worktree remove ../gachamod-main`. Commit the same files on the working branch, so the next
   release has them built in.
4. Look at `https://raw.githubusercontent.com/imanimal/gachamod/main/curated/<file>` after 5 minutes. To take something back, publish
   the file again without it and with a later `updated`. Deleting a file changes nothing: the last copy read stays.

**A file's form never changes once a release reads it.** Every version refuses a file with a field it doesn't know, so one new field
takes the whole file away from everybody who hasn't updated. A new field or kind of data gets a new file (and a line in `FEEDS`), and
the old file goes on beside it. New games, sources and fixers in a file are fine, except in `fixes.json`: 1.0.0-alpha.4 refuses it for any game
other than gi, hsr, zzz, ww and ef. That version reads only `fixes.json`.

### When a fix fails for most players

`votes.json` lists only fixes with 10 answers or more, and one mod by itself (`<fix>#<GameBanana id>`) once it has 10 of its own. gachamod says
the numbers beside the fix. When it failed for more than half, it's only a possible fix: never made by itself, never by Fix all or Try all.
Look at those: `curated/known-bad.json` below switches a fix off for good.

### When a fix does harm

`curated/known-bad.json` switches it off for everybody within about 2 hours. By game id:

- `fixes`: `{"version":"3.5","character":"Belle"}`: gachamod's own fix for what 3.5 changed on Belle isn't made any more. Without `character`:
  on nobody. The names are the ones in `data/fixes`. A mod that already got it keeps it: `wrong` in `fixes.json` offers those their old hash back.
- `fixers`: `{"fixer":"<source id>"}`: neither offered nor run.
- `mods`: `{"id":<GameBanana id>,"why":"crash","since":"3.5","before":"2026-12-30"}`: the mod says so under Fixes. `why` is `crash`, `broken` (only its
  author can repair it) or `fix` (gachamod's fix breaks it, so it's left alone, without a word). `before`: only copies uploaded before that day.

`note` on any entry is for whoever reads it next. Change `updated` (`2026-12-25T18:00Z`), run `node scripts/patches.mjs`, which finds names
the data doesn't have, then steps 3 and 4.

New characters in the update go in `crates/gacha-core/data/characters/<game>.json` (name as GameBanana spells it,
plus `aka`).

New official outfits go in `crates/gacha-core/data/characters/outfits.json` (`id`, the English `name`, `since`, and
`aka` for what modders call it). Once the asset repos have a dump of the outfit, add its folder to `models` and
run `node scripts/outfit-hashes.mjs` (delete `target/outfit-hashes` first so it fetches again); new fix pairs that
name an outfit feed it too. `cargo test -p gacha-core` checks the ids. docs/research.md, section 5, has the sources.

## 4. Check it

- `cargo test -p gacha-core`. Add a test in `fixes.rs` for one new pair and, if there is one, the new model change
  rule (the existing tests show the shape).
- `cargo check`, `npx tsc --noEmit`, `npm run build`.
- If a real mod broken by the update is around (or one can be downloaded from GameBanana), put it in the Mods folder
  and look at Mods › Problems in `npm run app`: it should be listed with the right reason, and Fix should either swap
  the hashes or run the named fixer. Note in `docs/testing.md` what was and wasn't tried.

## 5. Update the docs

In `docs/fixers.md`: the game's "Newest game version in the data", the pair counts, new fixers in the table with
link, licence and status, the checked date at the top, and anything still missing under Gaps.

## 6. Report and release

Tell the user, in a few lines: which characters and parts changed, how many pairs were added, which fixers are new,
and what couldn't be found. Don't release without asking. When they say go, commit and run
`npm run release -- <next version>` (scripts/release.mjs has the details).
