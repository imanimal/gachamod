# Checking a game

Switching skins while playing (docs/ingame.md) has been tried in Zenless Zone Zero and Genshin Impact. Honkai: Star
Rail and Honkai Impact 3rd have the drawn menu without a check, since they draw the way those two do. They, Wuthering
Waves and Arknights: Endfield use the same kind of loader, but each could differ in whether it
runs as administrator, whether its loader reads keys when the game isn't in front, and how it handles reloads. Help, Test
the in-game menu goes through it with Tester options on (Settings, Feedback and privacy), and the results come to me in
PostHog. The entry shows only for games whose menu isn't confirmed.

Both are testing tools (`src/lib/testing.ts`): only a gachamod run from source has them, never a release. Ctrl+Alt+T hides
and shows all of them there, so hidden is what players see.

## The test

1. Pick the game in the sidebar and start it with mods.
2. Turn on Tester options (Settings, Feedback and privacy, Testing the in-game menu), then open Help (the ? in the
   title bar) and pick Test the in-game menu.
3. If no character switches in game yet, press Switch every character in game. Undo takes it back afterwards.
4. Go through the five steps. Each has Yes, No and Skip, and most take a minute:

| Step | What you do | What gachamod checks by itself |
| --- | --- | --- |
| Pick a skin from gachamod | Pick a skin in the check window | Whether the game saved the pick (it does 5 to 15 seconds later) |
| Open the menu | Press the menu key (F7) in the game | Whether gachamod heard the key and which menu it opened |
| Pick from the menu | Pick a skin in that menu | Whether gachamod read the pick back from the game |
| Reload | Press F10 in the game | Nothing, it asks whether the skins stayed |
| Controller | Press both sticks in | Whether gachamod saw it |

5. Write anything that looked wrong, then press Send. It goes without an account. The window lists what's in it.

Rather not send from the app? Open an issue with the Game check form on GitHub and fill in the same answers.

## For me

### PostHog, once

1. Make an account at posthog.com. It asks for US or EU hosting when you sign up; either works.
2. In the project's settings, copy the project API key (it starts with `phc_`). It can only send events, so it's
   fine inside the installer.
3. Run `npm run posthog-key` and paste the key. Typing is hidden. It asks both PostHog servers which one knows the
   key and saves the key and server to `%USERPROFILE%\.tauri\gachamod.env`, next to the update signing key, so a
   release made from a worktree finds it too. `npm run installer` reads the file and says where it sends. A `.env`
   at the repo root with the same two lines (`GACHAMOD_POSTHOG_KEY`, `GACHAMOD_POSTHOG_HOST`) works as well and wins
   over the saved one.
4. Build with `npm run installer` and hand out that installer. Builds from `npm run app` don't send usage counts or
   crashes (feedback and checks still go, if the key was set when they were built).

### Reading results

In PostHog, open SQL (or a new insight of the SQL kind) and run:

```sql
SELECT timestamp, properties.game, properties.importer, properties.loader_version, properties.window_mode,
       properties.game_admin, properties.elevated,
       properties.pick_changed, properties.pick_saved, properties.menu_opened, properties.menu_heard,
       properties.menu_pick_changed, properties.menu_pick_read, properties.reload_kept, properties.pad_opened,
       properties.notes, properties.contact
FROM events
WHERE event = 'game check'
ORDER BY timestamp DESC
LIMIT 200
```

Save it to a dashboard. A row with `pick_saved = yes` and `pick_changed = no` means the loader took the key but the
mod didn't draw the new skin; `pick_saved = no` with `game_admin = true` and `elevated = false` is Windows keeping
the keys away. `loader_log` holds the end of d3d11_log.txt when the player attached logs (open the event in Activity
to read it).

docs/telemetry.md lists every value. Feedback lands as `feedback` events, crashes under Error tracking.

### When a game passes

Move what was learned into docs/ingame.md (the game's loader, whether it runs as administrator, anything that needed a
fix) and take it off the list there.

### Still to check: fixers, uninstalling and reset

Checked 2026-12-24 without a game: the scripts behind Fix All Character Mods 7.2, Another v3.3 HSR Fix and EFMI 1.1 Fix ran
through gachamod's own code on copies of old mods (their real .ini files with small stand-in buffers): question, run,
backup, Undo, and what the check says after. Not run: the .exe files players get (all three are console programs that hold
the same scripts, compared piece by piece), ZZZ Mod Fixer's window and Wuwa Mod Fixer. Nobody has looked at a repaired mod in
a game.

- Fix on a mod that needs a fixer, for each game with one (GI Fix All Character Mods, HSR 3.3 fix, ZZZ fixers, EFMI
  1.1 fix): the fixer downloads, runs without a window it waits on, changes the mod, and the mod stops showing as
  broken. Note any fixer that wants arguments, a different working folder, or keys pressed, and teach `launch` that.
- An old Genshin mod of Amber, Barbara, Diluc, Mona, Ningguang, Venti or Xiao after Fix All Character Mods: arms, legs and
  hair move the right way (their bones got new numbers). The same with one that gachamod itself had updated before.
- Wuthering Waves: Wuwa Mod Fixer works without a window now (its command line). The mod shows right after, with XXMI's
  loader files 1.3.3 or later.
- A mod's menu, Show more › Run <fixer> on a mod gachamod finds nothing wrong with.
- The question before a fixer's first run (docs/fixers.md, "Asking first"), with a real fixer of each kind (own window,
  console .exe, .py): the maker and page are right, Run it starts it, the next Attempt fix doesn't ask, also after a
  restart and after the fixer wrote its own logs. Once with gachamod as administrator.
- Undo after a fixer run puts every changed file back, and files the fixer created are removed.
- Add ORFix call on a real Genshin character mod that lacks the call (the Yelan Qipao mod: Head, Body, Dress and Extra
  bind only `ps-t0` and `ps-t1`): Tools > Problems shows the warning with the button already visible, one click
  adds `run = CommandList\global\ORFix\NNFix` after the light map binding of each part, and in game the green fur and
  yellow hair colors are gone. Undo puts the file back exactly as it was, and a mod that already has the call (any
  ORFix, NNFix or GIMI API call) is not flagged. Also a three-slot mod (the Varesa one) gets `ORFix`, not `NNFix`.
- A fixer with its own window (ZZZ Mod Fixer): it opens once for every mod that needs it, gachamod carries on about
  6 seconds after the fixer stops changing files without the window being closed, "Stop waiting" works, and each
  mod gets its own result and backup.
- A mod the fixer leaves broken shows what the fixer did and "Try again" in its details and under No fix in Mods ›
  Problems, and still does after a restart.
- Mods › Problems, on a real library: Fix all and Try all, each undone from the message and, after a restart, from the run's
  heading in History; an Undo of a fixer's run that rewrote buffers; "Doesn't work" with "Tell me about it" arriving in
  PostHog with only the fix; "Works" on a fix arriving there as `fix vote` within 5 minutes, and "Did the fix work in the game?" in the mod's
  details after the game ran and closed; the page with a few hundred mods in it; a controller through cards, box, menu and details.
- The menu over the game: picking a skin keeps the menu open and the keyboard comes back to it once the keys have
  gone to the game. Clicking into the game still closes it. Browse installs a mod while the game runs.
- Settings, Games and mod loaders, Uninstall mod loader for one game, then Install again: the Mods folder and d3dx_user.ini are where
  they were and XXMI Launcher shows the loader as not installed in between.
- Uninstall XXMI Launcher: the launcher, loaders and shortcuts are in the Recycle Bin, the Mods folders are still in
  the XXMI folder, and Play and Install offer to set the game up again.
- Reset gachamod: the app restarts on the first-start page, the old database is in `backups/before-reset-<time>/`,
  and logs and older backups are still there.

### Still to check: repairs from the mod survey

Everything here ran on copies: the library's mods and mods from GameBanana, fixed, checked again and undone to the byte. No repaired mod
has been looked at in a game. For each: note how the mod looks before, press the fix, reload (F10), look again, then Undo.

- A hash swap that comes from the survey (docs/fixers.md, "The mod survey"): a Star Rail mod for Stelle or Sparxie, a Genshin weapon
  from before 4.3, a ZZZ mod for Belle from before 3.0.
- A Genshin mod for Amber, Mona, Ningguang, Diluc, Xiao or Venti from before 4.4, or for Barbara from before 3.6 (a possible fix). Before: the
  game's own outfit shows. After: the mod's, with hair, skirt and arms that move with the body and nothing stretched to a point. When
  one is right, put `"reviewed":"Seen right in the game on a real mod (<day>)"` in place of `"unseen":true` in that rule of `gi.json`
  and in SEEN of `scripts/gi-fix-table.py`, so the fix goes in by itself from then on. Also a merged mod with several skins, and one that an older gachamod changed the hashes of only.
- An old texture in Wuthering Waves from before 3.5. It keeps its section and gets a second one, so the mod should look right with every
  texture quality setting.
- An Endfield mod from before 1.1 (new hashes and index counts), and one from before 1.5 or 1.6 (its texture slots move, a possible fix).
- "An earlier gachamod fix went wrong in 10 mods. Take that fix back?": shows once, for mods fixed by a pair that turned out wrong
  (docs/fixers.md, "Wrong pairs"). Before: with such a mod on, other characters have wrong light on them. After "Take back": they look normal,
  and the mod looks the same as before.
- The possible fixes for variables nobody declares, an `if` without an end and a second section of one name: do the toggles work after?
- Old copies of .ini files turned off (Problems, "old copies"): does the mod look the same as before, with its toggles?
- A mod with a newer file on GameBanana that is called broken: "Update" in the row gets that file.

### Still to check: the black window on more than one monitor

Players on 0.1.1-beta.3 with more than one monitor saw the main window go black after switching to another window
(and on one PC whenever it had focus); it only drew while the mouse moved over it. It doesn't happen on a single
monitor. Every window now starts with WebView2's occlusion check off, and its page draws a frame by itself every
second and after each focus change (docs/spec.md). Check, on such a PC:

- Switch to another window on the same monitor and on the other one, open a window over gachamod, and alt-tab back:
  the window keeps drawing each time.
- If it still goes black, turn Hardware acceleration off (Settings, Appearance) and try again.
- Restart from that setting's toast opens the window every time (the closing copy's WebView2 may still be running
  with the other flags; `main_window` tries again for a few seconds).
- `gachamod.exe --disable-gpu`, with gachamod closed and while it runs.
- The menu over a game still opens, with hardware acceleration on and off.
- After a blackout, `logs/rendering` holds an incident file. Check whether the screen read was black while WebView2's
  own picture (`incident-*.png`) wasn't: that points at Windows or the driver showing the window, not at the page.
  The rendering log's probe (WebView2's picture, the page's answer) has only run in unit tests and a normal start.
- The page's own redraws (`lib/redraw.ts`) and `recover` in `render.rs` (WebView2's view resized, then hidden and
  shown) have not run on a PC that blacks out. The incident file's last lines say which step brought the picture
  back, and the same summary arrives as a `render` crash report.
- Starting gachamod with `--browser-log` writes `%LOCALAPPDATA%\app.gachamod.desktop\EBWebView\chrome_debug.log` and
  opens a console window while it runs. A normal start opens no console window.

### Still to check: installing XXMI from the app

The first start's "Set up" (gacha-core `xxmi_setup.rs`) has only run against the demo and unit tests. On a
PC without XXMI, check:

- A full run for each game on the PC: XXMI Launcher opens afterwards, shows the importers as installed, and starts
  the game with mods.
- XXMI Launcher asks for administrator rights when it starts. Whether that prompt shows when gachamod starts it.
- Whether the loaders need the Visual C++ runtime on a fresh Windows, and what the game does without it.
- GitHub's limit for downloads without an account (60 API calls an hour per address) and the message it gives.
- Antivirus holding or removing `d3d11.dll` or `3dmloader.dll` right after the copy.

### Still to check: desktop shortcuts and setup's choices

Built with `cargo check`, `tsc` and the demo only. With an installer from `npm run installer`:

- A fresh install with all three boxes on: both shortcuts on the desktop, quickstart's with the purple play icon,
  `quickstart.ico` next to gachamod.exe, and Windows asks for administrator when either one opens gachamod.
- Quickstart with gachamod closed, and again with it open: the game gachamod last had open starts with mods.
- Quickstart with gachamod closed: no window shows, a tray icon does, F7 opens the menu over the game, and about 5 s
  after the game is up Task Manager shows no msedgewebview2.exe under gachamod. After the game closes gachamod stays
  in the tray (or is gone 15 s later with Keep running in the background off). With Open gachamod with quickstart on,
  the window opens as before. With a game's folders unset, the window shows with the toast.
- A window that comes back from the tray (click, Open gachamod, the desktop shortcut, a GameBanana link, the menu
  over the game's Settings) has its normal size (maximized on a small screen), draws, not black, and the link or page
  it was opened for shows.
- Closing a fresh install closes it, without a question. The next start says once that it can wait in the tray; Turn on is
  remembered, and the start after that says nothing. The tray menu's words are in the app's language. Play time on the year card counts a session
  played with the window closed.
- In the background with an update downloaded: it installs with no window and gachamod comes back in the tray on the
  new version.
- Boxes off, then Repair: the desktop stays as chosen. Settings, General's Remove, then Repair: the shortcut stays off.
- Quickstart's icon on the desktop turns into the open game's icon with the quickstart badge bottom right, and
  changes when you switch games (after a Repair too). A game's own quickstart from Settings has that game's icon,
  reads well at small desktop icon sizes, and starts that game whichever game was open.
- Uninstall takes both shortcuts, the games' own quickstarts and `quickstart.ico` away, and the folder goes.

### Still to check: quickstart without the administrator shield

Quickstarts now open `quickstart.gachamod://play` through explorer.exe instead of gachamod.exe, so the shield Windows
draws for "Run this program as an administrator" stays off them. Built with `cargo check`, the tests and `tsc` only.
With Always as administrator on (Settings, Games):

- After the first start on this version, the old quickstart turns into the new one by itself: Properties shows
  `explorer.exe quickstart.gachamod://play` as the target, and `HKCU\Software\Classes\quickstart.gachamod` opens this
  gachamod.exe. gachamod's own `gachamod.lnk` keeps its shield.
- No shield on the quickstart or a game's own quickstart, at the desktop's small, medium and large icon sizes and in
  Explorer's details view. The badge shows bottom right and the shortcut arrow bottom left.
- Double-clicking it with gachamod closed: Windows asks for administrator once, no File Explorer window opens, the game
  starts with mods, F7 opens the menu over a game that runs as administrator (Zenless Zone Zero), and F10 reloads
  without the "runs as administrator" note. Again with gachamod open in the tray: the game starts and no second copy
  stays running.
- Saying No to Windows' prompt starts nothing and shows no error.
- With Always off, the quickstart still starts the game, without a prompt.
- A fresh install with the Quickstart box on makes the new shortcut and the scheme before gachamod first starts.
  Uninstall takes the quickstarts and the scheme away; with a second copy (a build) holding the scheme, uninstall
  leaves both.

### Still to check: the AI helper answering in the app

Claude Code was run with the helper's flags and streamed an answer. The rest were built from their docs.

- Codex signed in with a ChatGPT plan: Tidy mod names streams an answer and the window reads it.
- Antigravity (`agy`) signed in with a Google account: it's found in `%LOCALAPPDATA%\agy\bin`, Gemini asks it, the
  answer streams, and the process ends after the result. Signed out, Sign in opens the browser sign-in. Check that the
  stream-json input is read and that no update prompt or folder trust question blocks the run.
- A free Gemini key: a wrong key is refused with Google's reason, a good one saves and Gemini answers here. Restart
  gachamod: the key is still saved. Remove key, then the website opens again. Run past the daily limit once: the
  message gives the reset time.
- Stop during a run ends it (Task Manager shows no leftover `claude`, `codex`, `agy` or `node`).
- Reference files. Claude Code reading a run folder was checked with a small job: it read both files, the window
  named each one, and only the last message came back. Still to check in the app:
  - Make a theme with Claude Code. It reads a few stylesheets, the wait line names them, and the theme restyles more
    parts than one made by pasting.
  - Gemini CLI in plan mode reads its folder without asking to trust it.
  - Set characters for a whole library of a few hundred mods: the files are read in a few seconds and the prompt
    stays under the CLI's limit.
  - `<data>/ai` has no `run-` folders left after a run, a Stop or a timeout.
- Model and thinking. Claude Code 2.1.316 took `--effort` and streamed thinking summaries with
  `--thinking-display summarized`; its usage and context window were read from a live run. Still to check:
  - Opus and Haiku with each thinking level. Haiku may refuse some levels; the failure should name the option.
  - Codex with a typed model and each thinking level (`-m`, `-c model_reasoning_effort`), and whether its JSON has
    reasoning items and `reasoning_output_tokens`.
  - Gemini CLI with `-m pro`, `-m flash` and `-m flash-lite`, and whether its `init` and `result` lines carry the model
    and token counts.
  - The Gemini key with Flash-Lite and Pro, and each thinking level: `thinkingLevel` works on the current Flash, and a
    model that refuses it falls back to a budget without an error showing.
  - An older Claude Code that doesn't know `--thinking-display`: the run is asked again and answers.
  - Read 5 or more files in one run: the details list some under "at once".

### Still to check: starting games and the reload key

- Arknights: Endfield outside Steam, Play without mods (or Play with XXMI turned off): gachamod opens the GRYPHLINK
  launcher instead of `Endfield.exe`, and pressing Start there plays the game. Check the launcher is found from the
  game folder, the registry and `C:\Program Files\GRYPHLINK`.
- Zenless Zone Zero from Steam: Play, with XXMI Launcher closed, switches XXMI's Game Launch to Steam, a toast says
  so after playing, and the game starts with mods (XXMI may restart Steam once to set the launch options). Play without mods starts
  it through Steam with no "launch from Steam" message. Detection finds the Steam folder, including when the game sits
  a folder below `steamapps\common\<app folder>`.
- A community game, Play without mods while its 3DMigoto loader is still open from the last run: the line under the run button says the
  loader is running and to close it.
- A game started from HoYoPlay or Steam with mods on: "Running without mods" under Stop after about 40 s, and one message once gachamod is in
  front again. Restart with mods closes it and starts it with mods. Nothing of that after Play, or after Play without mods.
- What each game's exit code is: `gachamod.log` has "closed after N s, code ..." after every game. Closing it by its X, its own menu and Alt+F4 has to
  give 0, or a quick close would say "A mod may be the cause". Genshin Impact's "Illegal tool detected" must not give 0, or the guide is never offered.
- Close gachamod's window while a game with the F7 menu runs: F7 still opens it, the tray icon's tip says why, and gachamod is gone 15 s after the game.
- A game whose d3dx.ini binds `reload_config` to something other than F10 (try `ctrl VK_F5`): Reload in Tools,
  the automatic reload after a change and every message name and press that key.
- A Mods folder with another name inside the loader folder (`Mods_Custom`, included from d3dx.ini): a mod's saved
  options show in its details and survive turning it off and on.
- ZZZ with live characters: after gachamod starts, d3dx.ini has `settings_auto_save_interval = 1` and a
  `d3dx.ini.gachamod.bak`. Pick a skin in the game's own menu (F7): My Mods and Tools show it within about two seconds.
  Turn off "Show skins picked in the game right away" and the value goes back to 60.
- Shift+click a live skin that isn't showing (My Mods and the F7 overlay): it turns on next to the skin showing, leaves
  in-game switching, and both show after a reload. Turn on a hair recolour next to an outfit of the same character: the
  outfit stays on. Another outfit turns the first one off.
- Change several mods quickly with the game in front: gachamod presses the reload key once, then waits at least 10
  seconds before the next press, and never more than three times a minute.
- Install a ShaderFixes-only download (ZZZ's Censor Remover): its files land in the loader's ShaderFixes folder, a
  backup is made, and after a restart the effect shows. Restoring the backup removes them again.
- Install a download with a `BufferValues` folder (LeoTools' FixDash.ini): it lands in `Mods/BufferValues` and fixes
  the mods it's meant for. Only LeoTools documents that folder, so check it loads from there.

### Still to check: 1-click links and moving from other managers

The readers and the link handling are covered by unit tests on folders built to match each manager's docs and
issues. None of these formats was checked against the managers' source or a file a user made, so check each one with
a real install, on a copy of the Mods folder, before telling people it works.

- 1-click links: install from GameBanana's 1-click button for gachamod with gachamod closed and with it open. Note the
  exact text the browser hands over (`gachamod:https://gamebanana.com/mmdl/<file>,Mod,<mod>`, percent-encoded, a
  trailing slash, an archive URL) and that the mod lands in its own game. Click the same file again: "already in
  Mods", no second copy. Click the newest file of a mod with an update: the old copy is replaced. A game with no Mods
  folder asks first and the download carries on after. A tool's 1-click opens its page.
- Remote Install, once GameBanana registers gachamod: pair from Settings, GameBanana account, and from the site's
  Enroll & Pair link. Send a mod with Remote Install from a phone and check it installs within a minute. Check the
  alias GameBanana gave matches `REMOTE_ALIAS` and that the queue empties after it's read.
- Dragging a link onto the window does nothing, since the window only gets file paths from a drop. Pasting it works.
- Integrated Mod Manager, per game: the store and links folder names, whether links are symlinks or junctions, what
  they're called (the mod's name or its category), the `config<CODE>.json` shape (`data`, `presets` with `name`,
  `data`, `hotkey`), the hotkey format and `.USER_PREFS\<Category>\<mod>.ini`. Move a library with mods on and off, a
  mod named like one already in Mods, a Japanese mod name and a preset with a deleted mod, then check every mod loads
  in game, the presets became profiles, and IMM's folders are empty apart from restore points and `IGNORE`.
- JASM: presets come in the order JASM lists them (its `Index` field), and option values come over.
- Peaky Mod Manager: `Presets_Backup_<date>.json` keeps the order Peaky shows presets in.
- WuWa Mod Manager: `presets.json` keeps the order the app shows.
- SkinSelectImpact: no preset file has been seen at all; the reader guesses where the name sits.
- XX Mod Manager (both the newer `{name, modIds}` presets and the older arrays), WZMM, GMM, GIMM, HoyoModManagerGo,
  EMMM, Fairy's Secret Folder backups, GB Mod Manager and ZZZ ModManager: one real library each, Copy and then Move,
  then Undo. Every mod and preset comes over, nothing is left behind in the manager's folder after Move, and Undo
  puts it all back.
- XXMI Launcher keeps no profiles or presets, so there is nothing to bring over from it.

### Still to check: official outfits

Outfit detection (outfits.rs, docs/research.md section 5) has unit tests on made-up hashes and names only. Check it
against mods people actually use:
- One current GameBanana mod per hashed outfit (Jean's Sea Breeze Dandelion and Gunnhildr's Legacy, Xingqiu's Bamboo
  Rain, a ZZZ agent outfit, Zani's and the Rovers' Wuthering Waves outfits): its card says "Needs <outfit>", and a mod
  for the same character's usual outfit says nothing. The Genshin dumps stop around 4.3, so a mod remade after a later
  re-hash may show nothing.
- Xingqiu, JeanCN and JeanSea hashes come from an older commit of GI-Model-Importer-Assets (main has wrong copies).
  Check a Bamboo Rain mod and a plain Xingqiu mod both land right.
- Wuthering Waves: the fixer's `Skin1` labels were read as the one outfit each character has. If a second outfit
  comes out for a character, the labels need checking again.
- Name-only outfits (Phoenix, Severian, Mornye, Hiyuki, the newer Genshin and Star Rail ones): a mod named after
  the outfit gets the tag, and one with the outfit name after "over" or "on" doesn't.
- In game: turn on a mod tagged for an outfit, put the outfit on in game, and the mod shows; switch back and it
  doesn't. That's what the tag's hover tip promises.
- Not in the list yet: ZZZ 3.4's Robin (Cosmic Beat) and Sunbringer (Moonlit Promenade), out on 2026-12-02. Genshin's
  Night Hunt in Snow is left out on purpose (only worn in the shooter sections).

### Still to check: the window cache limit

The limit (Settings > Storage, docs/spec.md "storage.window-cache") has unit tests for the setting, the trim plan and
the start's partial clear. Check it in the real app:
- `--disk-cache-size` in WebView2: with the limit at 100 MB, browse GameBanana for a while and measure
  `%LOCALAPPDATA%\app.gachamod.desktop\EBWebView\Default\Cache` and `Code Cache`. Each should stay near 75 MB. If they
  grow past it, WebView2 ignores the flag and only the trim at the next start keeps the cache down.
- Lower the limit with a big cache: the toast names what the next start frees, Restart frees it, and the Window cache
  row shows the new size after Measure again. Saved settings (Window data) stay.
- Pick Automatic: no `--disk-cache-size` in the WebView2 flags line of `logs/rendering/system.txt`.

### Still to check: dragging mods (ui/dnd.ts, src-tauri drag.rs)

The in-app drag is checked in the browser demo; the drag out of the window has a unit test that the files Windows
gets are the right ones, but no drop into another app has been tried. In the real app:
- Drag a mod card out to an Explorer window and to the desktop: a copy of its folder lands there, named without
  DISABLED for a mod that's off and without .gachamod.json, and the mod is still in Mods and still works. Hold Shift
  while dropping: still a copy, never a move. With the Mods folder on another drive than %APPDATA% the folder goes as
  it is (DISABLED name and .gachamod.json included).
- Drag a selection of three mods out: three folders land.
- Drag a Browse card out to Explorer: a mod never downloaded shows "Getting the file" with its percent at the
  window's edge while you hold; once it's there Windows' drag picture appears and the archive drops under its own
  name. Let go before it's there: a toast says the file is ready, and the next drag out is immediate.
- Drop a mod into a Discord message box: the folder or archive attaches (Discord zips a folder or refuses it; an
  archive attaches as is).
- Drag a mod out, then back over gachamod without letting go, and drop it on a profile in the sidebar: it goes in the
  profile and nothing is installed twice. Drop it on an empty part of the window: nothing happens.
- Press Esc while dragging out: Windows' drag ends, nothing is copied, and the app still answers clicks right away.
- Drop an archive from Explorer on a profile in the sidebar, an outfit tab and a character: the ghost says
  "N files to install" with the action over each, it installs, then the action runs with one Undo toast.

## Sandbox copies and the Testing page

A sandbox copy is gachamod started with `GACHAMOD_SANDBOX=<folder>` (or `--sandbox=<folder>`). It keeps its data,
logs, reports and window profile in `<folder>\data` and sees only the fake installs fixtures.rs makes in the folder:
`Games\` (fake game folders), `XXMI Launcher\` (an XXMI config and one importer folder per game, each with Mods),
`Loaders\<game>\` (community loaders), `AppData\Roaming`, `AppData\Local`, `Home` (where other managers keep their
files), and what each game's launcher leaves behind (files under `AppData` and `ProgramData`, and `registry.json`). It
never reads the real launchers, registry or profile folders for games, only uses folders inside its own, and refuses Play,
Open XXMI Launcher, desktop shortcuts, file links, updating, gachamod setup and starting as administrator with a line
saying so. What it deletes goes to its own `Recycle Bin` folder. It runs beside the real
gachamod (no single-instance check either way), sends no usage counts or crashes, doesn't update itself, and shows an
orange bar along the bottom with its folder and Close sandbox. Sandboxes live in `%TEMP%\gachamod-sandboxes`.

### For the owner: Help > Testing

Open the ? in the title bar, then Testing (also in the command palette, and `testing` in the console).

1. Start fresh: another gachamod opens as a brand-new player. The PC has no games and no XXMI, the games with their
   launchers but no XXMI, or both; with every game, or one. Installing XXMI there really downloads it, into the sandbox.
2. Start as if moving from: pick a manager and a game; the copy holds that manager's fake library (6 to 60 mods,
   some off, some with links and pictures) and its own files, so the first-start page and Settings find it.
3. Test with a copy of my real folder: pick another manager's Mods folder (or a loader folder). It's copied into a
   sandbox as that game's Mods folder and only read.
4. Sandboxes made before: Open starts a copy in one again with what was done in it.
5. Checklist: every hand test for this release, grouped by area, with Pass, Fail, Skip and a note. Results are kept in
   `<data>\testing\checks.json` of the real copy, and a sandbox copy started from the page ticks the same list.
6. Copy report for Claude: one block with the results, notes, this PC's setup and the newest reports, saved in
   `reports` too. Paste it to Claude with the fix list.

### For agents: scripts/sandbox.mjs

```
node scripts/sandbox.mjs fresh [game ...]        brand-new player (every game, or the ones named), with XXMI
                          --has nothing|games    ... on a PC with nothing, or with the games but no XXMI
node scripts/sandbox.mjs from <manager> [game]   moving from a manager (list shows the keys)
node scripts/sandbox.mjs copy <folder> [game]    a copy of a real Mods folder, only read
node scripts/sandbox.mjs open [name]             start a copy in a sandbox again (newest when no name)
node scripts/sandbox.mjs list                    sandboxes, newest first, and the fake managers
node scripts/sandbox.mjs clean [name]            delete every sandbox, or one
```

It builds the folder through `cargo run -p gacha-core --example sandbox`, prints it, and starts the newest
`target\release` or `target\debug` gachamod.exe (or `--exe <path>`, or the installed one) in it, but only an exe that
knows sandboxes, so an older build can never open as the real gachamod. A debug exe loads its window from
http://localhost:1420: run `npx vite --port 1420 --strictPort` first. `--no-start` only makes the folder. The copy's
reports: `node scripts/reports.mjs --data <sandbox>\data`.
