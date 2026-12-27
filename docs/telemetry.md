# Usage counts, crash reports, feedback and logs

gachamod sends seven kinds of data to my PostHog project. Each one is listed here, along with what it
holds and how to turn it off. All of it is text, apart from a screenshot the player adds to feedback themselves. No
mod folder, mod file, archive or ini is ever uploaded, and the
app says so where it mentions usage counts (the first start and Settings, Feedback and privacy).

| What | When | Off switch |
| --- | --- | --- |
| Usage counts | Every 5 minutes and when the app quits | Settings, Feedback and privacy, Usage counts |
| Crash reports | Same, for crash files not sent yet | Settings, Feedback and privacy, Crash reports |
| Feedback | When the player presses Send (the whole report, below) | Only sent by hand |
| Answers about fixes | Every 5 minutes and when the app quits, after the player pressed "Works" or "Doesn't work" on a fix (only that, below) | Only sent by hand |
| A fix that doesn't work | When the player ticks "Tell me about it" and presses Send (only that fix, below) | Only sent by hand |
| Something in the F7 menu that doesn't work | When the player presses Send in its form (only what the form shows, below) | Only sent by hand |
| Game checks | When the player sends the results of Test the in-game menu | Only sent by hand |

A build sends nothing unless `GACHAMOD_POSTHOG_KEY` was set when it was built (`npm run installer` warns when it
isn't). `GACHAMOD_POSTHOG_HOST` points at the EU server (`https://eu.i.posthog.com`) when the project lives there.
`npm run posthog-key` asks for the key (typed hidden), finds which server knows it and writes both to
`%USERPROFILE%\.tauri\gachamod.env`, which the installer build reads from any checkout.
Debug builds (`npm run app`) send usage counts and crashes only with `GACHAMOD_TELEMETRY_DEV=1`, so my own
clicks don't count. The same goes for answers about fixes. Feedback goes from any build that has the key.

## What every event carries

- `distinct_id`: a random id made for this install (`telemetry.id` in the app's settings). Feedback sent while usage
  counts are off gets a new random id instead, so it can't be tied to the counts. Settings shows the id and can reset it (the next count makes a new one).
- `$process_person_profile: false`, so PostHog keeps counts only and no profile of the player.
- `$ip: "0.0.0.0"` and `$geoip_disable: true`: PostHog would note the sender's address and look up a place for it. The project
  should have "Discard client IP data" on too (Settings, Project, General).
- `app_version`, `$os` (always Windows), `elevated` (gachamod runs as administrator), `dev` (a debug build).

## Usage events

`telemetry.rs` drops any event whose name isn't in this list. It also drops any value that isn't a number, a
true/false or a plain word of up to 60 letters, digits, spaces, dots, dashes and underscores. A path, a mod name with
other characters or a nested value can't get through. Events from the window also carry `game`, the short id of the
game picked in the sidebar (`zzz`, `gi`) or `none`.

| Event | Values | From |
| --- | --- | --- |
| `app started` | `games` (how many are shown), `always_admin` | Backend, once per start |
| `screen` | `view`, `tab`, `section` (from the route) | Every page change, and `overlay` when the menu over the game opens |
| `used` | `command`, `count` | Backend commands the window called since the last send, counted. Reads like `settings_get` aren't counted |
| `setting` | `key`, and `value` when it's `0`, `1`, `true` or `false` | A setting changed |
| `click` | `target` | A click on anything marked `data-t` (the feedback buttons, Restart as administrator, Tell me) |
| `input` | `kind`: `mouse`, `keyboard` or `controller` | The first use of each in a run |
| `f10 note` | `game`, `blocked` | The player was told to press F10 (`blocked`: the game runs as administrator) |
| `game launched` | `game`, `mode`: `modded` or `vanilla` | Play started a game |
| `download queued` | `game`, `kind`: `new` or `update` | A GameBanana file went into the download queue |
| `mods toggled` | `game`, `on`, `count` | Mods turned on or off (`count`: how many were asked for) |
| `profile switched` | `game` | A profile switch from the window. Hotkey switches in the game aren't counted |
| `profile made` | `game`, `from`: `now` (the mods on now), `empty` or `copy` | A new or duplicated profile |
| `extension installed` | `kind`: `theme` or `extension`, `update` | A listed package installed or updated |

## Crash reports

Crash files are written to the logs folder. Each is sent as one `$exception` event, PostHog's error tracking format,
grouped by `$exception_fingerprint`.

- `panic`: a Rust panic. Holds the message, the thread, the source line and a backtrace.
- `ui`: an error in the window's code. Holds the message and the stack (with React's component stack for a screen
  that hit an error). Each message is sent once per run, five at most.
- `exit`: the last run ended without quitting and left no other crash file. Holds the end of the log. A killed
  process, a crash a panic hook can't see, and a Windows shutdown with gachamod open all look like this. Debug builds
  skip it, since `tauri dev` stops the app on every rebuild.
- `render`: a rendering problem the rendering log caught (docs/spec.md): the window black on screen, the page's
  frames stopping, a WebView2 process exiting. Holds what happened, the check of the window then (the screen read,
  how black WebView2's picture of the page was, the page's frame counter, connected controllers), which step brought
  the picture back, system.txt (graphics cards, drivers, screens, Windows drawing settings, WebView2's version and
  folders) and the last events. No picture is sent. Five per run at most, and none while the rendering log is off.

Messages, source lines and stacks go through `logs::scrub`, which replaces the user's home folder with `%USERPROFILE%`
and their Windows account name with `<user>`, and blanks the member id and key in a GameBanana pairing link. `npm run installer` builds with `--remap-path-prefix`, so paths from
the build machine show as `~`. Sent files stay in the logs folder as `crash-*.sent.json`, and only the newest 20 are
kept.

## Feedback

The form asks for the player's words and an optional screenshot (picked, or pasted with Ctrl+V). Everything else
goes by itself, listed on one line under the text box that opens to show it. Each send becomes a report (below),
saved in `<data folder>/reports` first and then sent as one `feedback` event:

| Value | What it is |
| --- | --- |
| `kind` | `feedback` |
| `summary` | The report's one line |
| `message` | The player's words (trimmed, 8,000 characters at most; the report keeps them exactly) |
| `game`, `screen` | Where the player was |
| `report` | The whole report |
| `screenshot_jpeg_base64` | The picture, made a JPEG of at most 1400 px wide; left out past 600,000 characters |

Feedback sent before this version holds `kind` (`problem`, `idea` or `other`), `message`, `contact`, `screen`, `game`,
and `log` and `render_log` when the logs box was ticked. `scripts/reports.mjs --posthog` turns both into reports.

## Reports

Every report is written for an AI to read (Claude), not a person: one JSON file per report in
`<data folder>/reports/` (`%APPDATA%\app.gachamod.desktop\reports`), named `<UTC time>-<kind>.json` so the newest
sorts last, with the screenshot beside it as `<same name>.jpg`. The newest 300 are kept. gacha-core `reports.rs`
writes them:

- `feedback`: the feedback form.
- `crash`: a Rust panic, a run that ended without quitting, or a rendering problem (`extra.crashKind`). Written from
  the panic hook, so it has no `steps`, `settings` or `library`.
- `ui-error`: the window's code failed (a screen's error, an unhandled error).
- `testing`: the Testing page's Copy report for Claude, with the checklist in `extra.checklist`.

| Field | What it holds |
| --- | --- |
| `summary` | One line: kind, version, game and page, then the player's first line or the first error, and the error count |
| `kind`, `schema`, `id`, `time` | `schema` goes up when a field changes meaning; `time` is UTC |
| `words` | The player's words exactly as typed |
| `app` | `version`, `build` (debug or release), `os` (Windows name, version and build), `arch`, `elevated`, `sandbox`, `lang`, `window` (size, scale, theme, density, the dialog open) |
| `place` | `game` and `route` (the page, tab, character, mod) |
| `steps` | The window's last 50 actions, oldest first, each `{ at, what }`: pages opened, clicks (the control's name and where it sits), shortcut keys, backend calls with their arguments (never a pasted API key, a GameBanana pairing link or what an extension sends; web links without what follows their `?`), result and time, toasts |
| `errors` | Failed calls, error toasts, the window's errors with stacks, and crash files from the last day |
| `settings` | Every saved setting except secrets (tokens, keys, cookies, sessions, contacts) |
| `library` | Per game: mods, on, shown, running, loader and its version, folders found |
| `logs` | `gachamod` (the last 500 lines), `loader` (the last 120 lines of the game's d3d11_log.txt), `render` (the newest rendering incident and system.txt) |
| `extra` | What only that kind has |

Text from logs, settings, crash stacks, steps, errors and the page goes through `logs::scrub` first. The player's own
GameBanana name and member id are taken out of steps, errors, the page and logs too, while they're signed in. `node scripts/reports.mjs` lists the
reports of a data folder (`--data <folder>` for another, like a sandbox's), `show <n>` and `full [n]` print them,
and `--posthog [n]` pulls the newest feedback from PostHog in the same shape. That needs a personal API key with
`query:read` and `project:read`: `GACHAMOD_POSTHOG_READ_KEY=<key>` in `%USERPROFILE%\.tauri\gachamod.env`.
`GACHAMOD_POSTHOG_HOST` there (from `npm run posthog-key`) picks the server, and `GACHAMOD_POSTHOG_PROJECT` the project
when the key sees more than one.

"Doesn't work" on a fix (Mods › Problems, History) sends a report of the same shape with next to nothing in it, only when
"Tell me about it" is ticked and the button pressed: `extra.openedAs` "fix" and `extra.fix` (`fixlog.rs` `facts`) with the fix
in words without the mod's name, the fixer, when, how many files, the game version of the fix data, the mod's GameBanana page
and file id, and the hashes before and after, or the mod's hashes when the fix changed none (200 at most). `steps`, `errors`,
`settings`, `library` and `logs` stay empty. The window shows `extra.fix` before it goes.

"Doesn't work" in the F7 menu (`screens/ingame/OverlayReport.tsx`) sends the same bare report: `extra.openedAs` "f7" and
`extra.facts` with what doesn't work (the skin, a toggle, the menu), the game, the mod's name and GameBanana page, the toggle
and its key, and the log's lines about the last switch in the menu (20 at most, only that game's). The form shows
`extra.facts` before it goes. Without words, `words` says what doesn't work. Without a connection nothing goes and the form
stays, to send again.

A sandbox copy (docs/testing.md) writes reports in its own data folder and sends no
usage counts, crashes or answers about fixes.

## Answers about fixes

"Works" and "Doesn't work" on a fix that was made (Mods › Problems, History, and a mod's details) go out as one `fix vote` event each
(gacha-core `votes.rs`), with the time of the press. They go with usage counts off too, since the player pressed for it. Pressed back and
forth between two sends, only what stands goes. A fix from before gachamod wrote down which one it was sends nothing.

| Value | What it is |
| --- | --- |
| `fix` | Which fix: `zzz/3.0/belle` (gachamod's own for what 3.0 changed on Belle), `zzz/fixer/vonks-zzz-mod-fixer@<file id>`, `zzz/file/orfix`. The list is at the top of `votes.rs` |
| `game` | The game's short id |
| `mod`, `mod_file` | The mod's number on GameBanana and the date of its file (unix seconds), when the mod is linked |
| `works` | `yes`, `no` or `taken back` |
| `voter` | A random id made for these answers alone (`votes.id` in the app's settings), so a changed one takes the place of the first. Reset with the install id |

No mod name, no path, no file. `scripts/fix-votes.mjs` counts them once a day into `curated/votes.json` (docs/game-updates.md, "Without a
release"): the last answer of each `voter` for a fix on one file of a mod, without installs that answered more than 30 times in a minute or
about more than 200 things in a day. Nothing stops somebody from making many ids, so a fix whose numbers jump is worth a look.

## Game checks

Help, Test the in-game menu (only in a gachamod run from source, with Tester options on, in games whose menu isn't confirmed) sends one `game check` event when the player presses Send (docs/testing.md has the steps). Like
feedback, it goes only by hand and with usage counts off.

| Value | What it is |
| --- | --- |
| `game`, `importer`, `via_xxmi`, `loader_version`, `xxmi_version`, `window_mode` | The game and how its mods load |
| `game_running`, `game_admin` | Whether the game ran, and as administrator |
| `foreground_check`, `reload_key` | d3dx.ini's `check_foreground_window` and `reload_config` |
| `live_groups`, `menu_style`, `menu_key`, `menu_pad` | How skin switching was set up |
| `pick_changed`, `menu_opened`, `menu_pick_changed`, `reload_kept`, `pad_opened` | The player's answers: `yes`, `no`, `skip`; for the menu also `window`, `drawn` or `nothing`; for the controller also `no controller` |
| `pick_sent`, `pick_reload`, `pick_saved` | gachamod pressed the keys for the pick, the mod needed a reload, the game saved the pick (`yes`, `no`, `not seen`) |
| `menu_heard`, `pad_heard` | gachamod opened the menu itself: `window`, `drawn` or `none` |
| `menu_pick_read` | gachamod read the menu's pick back from d3dx_user.ini |
| `check_version` | 1. Goes up when the steps change |
| `notes`, `contact` | What the player wrote |
| `log`, `loader_log` | When attached: the end of gachamod.log and of the loader's d3d11_log.txt, scrubbed like crashes |

To see results per game in PostHog, make an insight on `game check` broken down by `game`, or a SQL insight that
lists the answers (docs/testing.md has one).

## Logs

`<data folder>/logs/gachamod.log` (Settings, Feedback and privacy, Open logs folder) gets:

- the starts and quits;
- crashes;
- failed backend calls from the window (`<command> failed: <message>`);
- the window's `console.warn` and `console.error` lines;
- sends that didn't go out;
- turning "always as administrator" on or off.

Past about 1 MB it becomes `gachamod.old.log`.

## Still to check

1. A real send to PostHog. No build here had a key yet: the batch format follows PostHog's `/batch/` API, and the
   tests only check what goes into it.
2. The installer's question (`src-tauri/windows/hooks.nsh`): shown once on a fresh install, Yes writes Windows' "Run
   this program as an administrator" for gachamod.exe, and Run gachamod on the last page starts it as administrator.
   Updates and `/S` or `/P` installs don't ask. An upgrade with the full installer, which uninstalls the old version
   first, keeps the answer (`HKCU\Software\gachamod`, `admin`). Uninstalling removes the exe's flag, and the answer too
   when "Delete the application data" is ticked.
3. Settings, Run as administrator, Always: writes and removes the same setting. Not switched on this machine, since
   that changes how Windows starts the program.
4. While gachamod runs as administrator, a gachamod:// link or a double-clicked .gmod file reaches it
   (`devtools::hand_to_elevated_copy`) instead of starting a second copy.
