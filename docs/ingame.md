# In-game switching and toggle menu: research

Checked 2026-11-13. Read: No-Reload Mod Manager (NRMM) v3.3.1 source at commit 6bff7db and its issue tracker, XXMI-Libs-Package
(the 3DMigoto DLL source) master, ZZMI-Package, ZZZ Mod Hub source, and this repo's `ini.rs`, `xxmi.rs`, `devtools.rs` and
`docs/research.md`. Nothing from another project was run. Items marked UNCONFIRMED were not seen working and need a test in a
real game before we depend on them (list in section 9).

## In short

- NRMM draws nothing inside the game. There is no shader or HLSL file in its repo. Its "in-game menu" is its own always-on-top
  window, shown over a windowed or borderless game. It talks to the game with synthetic key presses and the mouse position.
- Switching without F10 works because every mod of a character stays loaded, and the app edits each mod's .ini once so its
  draw commands only run while a per-character number equals that mod's slot. Changing the number is instant.
- NRMM has no licence. We study the technique and write our own code, names and assets.
- NRMM's toggle buttons only press the mod's own key. It never reads variables, so it shows no state and no values. The
  toggle menu we want (global, built from detected binds, customisable) is not in NRMM. ZZZ Mod Hub (GPLv3) draws a real
  in-engine HUD with 3DMigoto shaders and is the closest thing to it.

## 1. NRMM at a glance

| | |
|---|---|
| Repo | Flutter/Dart desktop app plus a small C++ DLL. Windows, and Linux through a helper that runs inside Wine |
| Size | 125 stars, 17 forks, 73 issues and pull requests (6 open). Created 2025-04-24, v3.3.1 released 2026-10-28 |
| Users | About 10,000 downloads each on its ZZZ and Endfield GameBanana pages |
| Games | Wuthering Waves, Genshin, Honkai: Star Rail, Zenless Zone Zero, Arknights: Endfield. Not HI3 |
| Needs | An XXMI/3DMigoto folder with `d3dx.ini` and `d3d11.dll` next to `Mods` |

## 2. How NRMM works

### 2.1 What it writes into Mods

- `Mods\_MANAGED_\group_1` to `group_500`. One group is meant to hold the mods of one character, at most 500 mods per group.
  The user drags mod folders in. A mod's slot number is its place in the folder listing, so adding or removing a folder shifts
  later slots and the user has to press "Update Mod Data" again.
- `group_N.ini` in each group folder (generated), `manager_group.ini`, `nrmm_keypress.txt` and `nrmm_include.ini` in `_MANAGED_`.
- Every mod `.ini` is rewritten in place. Before the first write the original is copied next to it as `<name>.ini_managed_backup`.
  Writes go to `<file>.tmp` and are renamed over the original.
- Small sidecar files in group and mod folders: `groupname`, `modname`, `selectedindex`, `fav`, icon images, and flag files
  (`modforced`, `modsyntaxerrorremoved`, `modunoptimized`, `modnamespaced`).
- Removed mods move to `Mods\DISABLED_MANAGED_REMOVED`. A mod folder starting with `disabled` is skipped by 3DMigoto and by NRMM.
- Slot 0 of every group is "No skin": nothing from that group is active.

### 2.2 What it changes in a mod's .ini

The rewrite is idempotent: lines it added earlier are recognised and stripped, then added again. In order:

1. Every `.ini` under the mod is read (skipping `desktop.ini` and anything under a `disabled*` folder).
2. Sections that run draw commands get their whole body wrapped in `if <mod slot> == <group active slot>` ... `endif`.
   These are `[Present]`, the four `[Clear...View...]` sections, `[ShaderOverride*]`, `[TextureOverride*]` and the main
   `[ShaderRegex*]` section (names with no dot). Setting keys of those sections stay above the `if` (TextureOverride: `hash`,
   `match_*`, `format`, `width`, `height`, `filter_index` and the like; ShaderOverride: `hash`, `allow_duplicate_hash`,
   `depth_filter`, `partner`, `model`, `disable_scissor`, `filter_index`). `[CommandList*]`, `[CustomShader*]`, `[Resource*]`
   and `[Constants]` are never wrapped, because they only run when something wrapped calls them.
3. Every `[Key*]` section gets `condition = (<old condition>) && <same gate>`, or a new `condition` line when it had none.
   So an inactive mod's keys do nothing.
4. `[Constants]` gets `global $managed_slot_id = <slot>` (the section is created when missing; once per namespace).
5. TextureOverride sections with no `match_*` key get `match_priority = 0`, and ShaderOverride sections get
   `allow_duplicate_hash = true`, so XXMI stops showing warnings for the duplicate hashes several skins create.
6. The `if` and its `endif` must pair with the right lines. A mod with a stray `if` or `endif` would pair them wrongly, so NRMM
   runs a copy of the XXMI ini parser (a C++ DLL, `GetErroredFlowControlLines`) and puts `;-;` in front of lines it flags
   (unbalanced flow control, bad key conditions, a few lines that crash XXMI). Marks are removed again when the line is valid.
7. Duplicate `namespace =` values across mods are renamed (`name_1`, `name_2`) and every `\name\` reference is rewritten.
   Known library namespaces (RabbitFx, ORFix, SlotFix, HealthBar, GIMI/SRMI/WWMI/ZZMI/EFMI cores, TexFx) are never renamed and
   must live outside `_MANAGED_`. NRMM reports missing and duplicated libraries.
8. The key editor disables a key by putting `;+;` in front of its section header and every line of the section.
9. A Restorer strips the manager lines again (pattern based, not from the backup) so mods can be shared.

The backup is made before the first rewrite only, but duplicate namespaces are renamed before it, so a mod's
`.ini_managed_backup` can hold either the author's namespace or NRMM's `name_1`. Key rebinds and `;+;` are only in the
rewritten file. gachamod reads this layout (the scan treats `_MANAGED_` and `group_<N>` as groups and reads each
group's active slot) and moves mods out of it (nrmm.rs, docs/spec.md "Moving from No Reload Mod Manager").

### 2.3 The group file and how a pick reaches the game

Each `group_N.ini` has an explicit `namespace` (`modmanageragl\group_N`) and one persisted variable, `$active_slot`.
A mod's gate reads it by absolute name: `$\modmanageragl\group_N\active_slot`. Persisting means 3DMigoto saves it to
`d3dx_user.ini`, so the pick survives a restart.

How a number gets into that variable without a reload (the core trick):

- 3DMigoto exposes the Windows cursor to ini code as `cursor_screen_x` and `cursor_screen_y` (pixels, from `GetCursorInfo`).
- `group_N.ini` has a key section bound to `VK_CLEAR VK_RETURN` that runs `$active_slot = cursor_screen_x`, guarded by
  `$group_id == $\modmanageragl\group_manager\active_group_id`. `manager_group.ini` binds `VK_CLEAR VK_SPACE` to
  `$active_group_id = cursor_screen_y`.
- To pick slot S of group G the app: moves the cursor to (S, G), clips the cursor to a 1x1 pixel box, holds `VK_CLEAR`, taps
  `VK_SPACE` for 50 ms, taps `VK_RETURN` for 50 ms, releases, unclips and puts the cursor back. So the mouse position is the data
  channel and the key taps are the "send".
- Limits: coordinates must fit the screen, hence 500 groups and 500 slots.

### 2.4 Getting key presses into 3DMigoto

3DMigoto polls keys once per frame with `GetAsyncKeyState` (and XInput for pads), so `SendInput` taps work if held for a frame
or two. By default XXMI sets `check_foreground_window = 1` in `d3dx.ini [System]`: keys are only read while the foreground
window belongs to the game process. A manager window in front would be ignored. NRMM writes one of these, by what the DLL supports:

| DLL | What NRMM writes in `nrmm_keypress.txt` |
|---|---|
| Current XXMI libs (the string `additional_foreground_window` is in the DLL) | `[System] additional_foreground_window = <window title>` |
| NRMM's own old XXMI fork (now deprecated) | `[Loader] manager = <window title>` |
| Anything else, and Linux | `[System] check_foreground_window = 0` (keys work even when the game is not focused) |

`nrmm_include.ini` holds an `[IncludeKeypress]` section with `include = nrmm_keypress.txt`, so a `[System]` section in a file inside
`Mods` takes effect without editing `d3dx.ini`. The first time, the user presses F10. The XXMI source confirms the title match is
an exact string compare (`wcscmp`). NRMM's window title is `No Reload Mod Manager <Game_Name>`, set by the app per game.
The DLL probe reads `.rdata` of `d3d11.dll` and looks for the UTF-16 string.

### 2.5 The window and its inputs

- A frameless, always-on-top, skip-taskbar Flutter window, hidden by default. Alt+W (also Alt+S, Alt+A, Alt+D) is a system-wide
  hotkey. It shows the window only when the foreground process matches the configured process name for a game, otherwise it opens
  the tray menu. The window hides when it loses focus unless pinned.
- Gamepad: XInput polled by the app. Open with a button combo (LS+B, LS+A, LS+RB, Back+Start or LS+RS). The left stick moves like
  WASD, buttons act like F and Enter. Mouse works as normal.
- It has to show over the game, so the game must be windowed or borderless. Its own help text tells Linux users to avoid Fullscreen.
- Games are told apart by process name: `Client-Win64-Shipping.exe`, `GenshinImpact.exe`, `StarRail.exe`, `ZenlessZoneZero.exe`,
  `Endfield.exe` (editable). One manager instance serves several games at once.

### 2.6 Toggle buttons and keybinds

The Keys tab lists every `[Key*]` section of the selected mod: section name, `key` and `back` lines. Clicking a button parses the
key string and sends those keys with `SendInput` (shift keys last, 30 ms between keys). That is all. It does not read `type`,
`$var = list`, `condition`, or the current value, so there is no on/off state and no way to jump to a value. Keys can be edited
(text) or disabled (`;+;`). "Save mod customizations" copies values from `d3dx_user.ini` into the mod's `[Constants]` defaults.

### 2.7 Characters

There is no detection of the character on screen. A group is a folder the user makes per character. The group icon is guessed by
reading `hash =` lines of the group's first mods and looking them up in a community JSON (hash to character image, about 8 hex
digits, filled by form submissions). The "active" mod of a group is just the slot number.

## 3. Games and loaders

Why only five games: the game list, process names, default folders and icon tables are hard-coded. The path check wants
`d3dx.ini` and `d3d11.dll` beside `Mods`. The rewrite also needs a 3DMigoto that supports namespaces, cross-namespace variable
names (`$\ns\var`) and `persist` for namespaced variables. Old standalone 3DMigoto builds and 3rd-party DLLs fail the last part:
issues 10 and 11 are picks that were not remembered (fix: use the official XXMI libs, Unsafe Mode off). HI3 is not in its game list,
though nothing in the mechanism stops it.

| Loader | Game | Process | Notes for this feature |
|---|---|---|---|
| ZZMI | Zenless Zone Zero | `ZenlessZoneZero.exe` | Core namespace `ZZMIv1`, libraries SlotFix, HP bar and TTLib. Core ships a GPU text printer (section 6) |
| GIMI | Genshin Impact | `GenshinImpact.exe`, `YuanShen.exe` | Older mod style, often with the ORFix and RabbitFx libraries. Core namespaces `gimi`, `gimiv8` |
| SRMI | Honkai: Star Rail | `StarRail.exe` | Same style as GIMI. Core namespaces `srmi`, `srmiv1` |
| WWMI | Wuthering Waves | `Client-Win64-Shipping.exe` | Direct injection. Mods refer to the core by namespace `WWMIv1` (NRMM treats it as a library that must not be wrapped) |
| EFMI | Arknights: Endfield | `Endfield.exe` | Direct injection, same lineage as WWMI, core `EFMIv1`. Exporter bug with `(` in names (issue 37) |
| HIMI | Honkai Impact 3rd | `BH3.exe` | Not in NRMM. Core namespace UNCONFIRMED |
| Plain 3DMigoto | PGR, P5X, GF2 and others | per game | Works only if the DLL passes the checks above. `additional_foreground_window` may be missing, so fall back to `check_foreground_window = 0` (keys then fire when unfocused) |

All loaders share: `Mods` folder, `DISABLED*` exclusion, `d3dx_user.ini` next to `d3dx.ini`, F10 reload, `settings_auto_save_interval = 60`
and `clear_unknown_settings = 1` (saved values of variables that no longer exist are dropped after one more reload). The mechanism
in section 2 is loader-independent. Only the library list and process names differ.

## 4. Known limits and bugs (issue tracker)

- One active mod per group (issues 45, 1). Two mods for one character at once need two groups.
- No auto-quit with the game (57, 8), and with `check_foreground_window = 0` mod keys fire while the game is unfocused (8).
- Picks not remembered after restart: unofficial DLLs, or non-ASCII folder names with old DLLs (10, 11).
- Stray `if` or `endif` in a mod broke the gate (17). A mod that misbehaved only inside a group (5) was another mod interfering.
- Parentheses in names flagged as errors (37, an exporter bug). Intel GPU "model disappears" is not NRMM (21, 22).
- Reload time grows with the number of enabled mods. A third-party developer measured about 1.5 s of freeze per F10 with many
  mods (72). Disabling rarely used groups is the advice.
- Utility and shader mods (HealthBar, censor removers) must be single copies outside managed groups (2).
- Open requests: notes for toggles (12), randomise slot on start (20), update check from GameBanana links (36, 60).

## 5. Licence and what it means for us

- NRMM has no `LICENSE` file, the GitHub API reports no licence, and the README has none. That means all rights are reserved by
  default. Reading it is fine. Copying code, the `.ini` templates as written, icons or the hash JSON is not.
- On issue 72 (2026-10-30) another developer asked to reuse some of its ini rules with credit, and the author answered "It's fine, go
  ahead". That is a comment, not a licence, and it covers ideas and rules, not code. We use the ideas and write everything
  ourselves, with our own names (`gachamod\...`, not `modmanageragl`), our own templates and our own images. We credit NRMM in the
  About screen as the idea source.
- NRMM's C++ ini checker is derived from XXMI-Libs-Package, which is GPLv3 (3DMigoto is GPLv3). Do not copy it. We write our
  own flow-control check in Rust.
- ZZZ Mod Hub is GPLv3. This repo is CC BY-ND, so we read it for technique only and copy nothing. Same for 3DMigoto and XXMI source.
- Files we generate (ini, shaders, bitmaps) must be ours. Do not ship game art. Character images come from GameBanana or the wiki
  as the portraits module already does.

## 6. Other tools worth knowing

ZZZ Mod Hub (also listed as Fairy's Secret Folder, ZZZ focused) generates a real in-engine HUD. Its approach, in our words:

- A generator writes one ini per mod into a folder inside `Mods`, plus shared assets: one HLSL file that draws a rectangle, and PNG icons.
- It finds the mod's own mesh hashes and adds a `TextureOverride` that sets `$active_<id> = 1` whenever that mesh is drawn. The
  `[Present]` section clears it after each frame (`post`). So the HUD only exists for the character on screen. This is the only
  tool seen that tracks the on-screen character.
- A key toggles the HUD. Mouse position comes from `cursor_x`/`cursor_y` (fallbacks `cursor_window_*`, `cursor_screen_*`,
  divided by the window size). Click and drag are Key sections on `VK_LBUTTON` (`type = hold` for drag), gated by "hovering"
  variables computed with plain `if` arithmetic.
- Drawing is a `CustomShader` with `vs` and `ps` from the same file, `topology = triangle_strip`, `Draw = 4,0` (no vertex buffer, the
  vertex shader builds the corners from `SV_VertexID`), `blend = ADD SRC_ALPHA INV_SRC_ALPHA`, `cull = none`,
  `o0 = set_viewport bb` after `run = BuiltInCommandListUnbindAllRenderTargets`. Rectangle position and size go in as `IniParams`
  slot 87 (`x87`, `y87`, `z87`, `w87`), and the image is bound to `ps-t100`.
- Clicking a slot changes a variable: toggle `v = 1 - v`, cycle `v = v + 1` wrapping at the max, or `run =` a command list.
  State is shown by drawing the icon normally or with a dimmed shader. Eight slots per page. Icons only, no text.
- An older "classic" mode uses the loader core's text printer. ZZMI core has it: set `Resource\ZZMIv1\Text` (character bytes, `R8_UINT`)
  and `TextParams` (a structured buffer: rectangle, colours, background, border, anchors, alignment, font scale) and
  `run = CommandList\ZZMIv1\PrintText`. Inside, a compute shader lays the characters out and a vertex plus geometry shader emits one
  quad per character from a font texture (`Core/ZZMI/Fonts/LiberationSans-Bold.dds`; text at `t113`, params at `t114`, font at `t100`).
  Text is a static buffer, so changing wording means choosing between pre-made buffers. Other cores UNCONFIRMED.
- Unclear: it writes bare `$var` names in a namespaced HUD ini, which would not reach the mod's own variables, so it probably also
  injects lines into the mod's ini (its cleanup code strips marked injections). We do not copy this.

IMM (research.md) switches by renaming folders and sending F10, which costs the 1 to 2 s reload.

## 7. Techniques for our own implementation

Names below are ours. Check each against the spike list in section 9 before building on it.

### 7.1 Live groups (the no-reload gate)

A "live group" is a set of mutually exclusive mods, normally one character's skins. The library already knows characters from
GameBanana categories, so groups are made by the app, not by the user. One central generated ini, for example
`Mods\gachamod live\live.ini`, holds one persisted variable per group:

```
namespace = gachamod\live

[Constants]
global persist $g7 = 0
```

Each live mod's draw sections are wrapped, with the slot as a literal (no per-mod variable needed):

```
[TextureOverrideBody]
hash = 1a2b3c4d
match_priority = 0
; gachamod:begin
if $\gachamod\live\g7 == 3
    vb0 = ResourceBodyVB
    drawindexed = auto
endif
; gachamod:end
```

Keys get `condition = (<old>) && $\gachamod\live\g7 == 3`. Rules we keep from the NRMM analysis: the section lists in 2.2, settings keys
stay outside the `if`, never wrap CommandList, CustomShader, Resource or Constants, and never wrap library mods.

Differences we choose:

- Slot numbers come from our database and are never reused while a mod is in the group, not from folder order. Moving, adding or
  removing a mod then never shifts another mod's slot.
- We do not use `.ini_managed_backup` sidecars or flag files in mod folders. The original goes through `crate::backups`, the
  record of what was wrapped lives in our database, and the fenced `; gachamod:begin/end` comments make unwrapping deterministic
  and let us tell our edits from the author's.
- If a section's `if`/`endif` do not balance, do not wrap and do not comment out the author's lines. Leave the mod alone and show
  "can't be switched live: unbalanced if in <file>". Write the check ourselves.
- `ini.rs::parse` drops comments, blank lines and key case, so it cannot be used to rewrite. Add a separate line-preserving section
  splitter. Keep each file's encoding, BOM and line endings, and write through `xxmi::write_atomic`.
- Detect NRMM-managed mods (`modmanageragl` in an ini, a `_MANAGED_` folder) and refuse until the user restores them.
- Alternative we considered: leave library originals untouched and wrap a hard-linked mirror under `Mods`. It avoids editing the
  originals but splits state into two copies the rest of the app must hide. Not recommended for the first version.

### 7.2 The command channel (app to game, no reload)

Same idea as NRMM, one press instead of two. A central key section on a combination nobody uses, for example `VK_CLEAR VK_F13`
(F13 to F24 are valid key names in 3DMigoto), runs a command list that branches on `cursor_screen_y` and writes
`cursor_screen_x` into the matching variable:

```
[KeyGmSlot]
key = VK_CLEAR VK_F13
run = CommandListGmSlot

[CommandListGmSlot]
if cursor_screen_y == 7
    $g7 = cursor_screen_x
endif
```

Verbs use different keys: F13 pick a slot (y = group, x = slot), F14 apply a profile (x = profile number), F15 set a toggle (y = control
number, x = value). Rules: hold each key at least 90 ms (our `devtools::win::press_f10` already does this), clip the cursor to one
pixel during the tap, restore it after, and keep every coordinate under the smallest screen dimension (about 700). Reuse the
`windows_sys` input code in `devtools.rs`. DPI virtualisation of cursor coordinates in the game process is UNCONFIRMED (test at 125% and 150%).

The app cannot read live values back. It remembers what it sent, and re-syncs from `d3dx_user.ini` (3DMigoto rewrites it every 60 s,
on exit and on F10) using `ini::user_vars`. A profile must set all its values from a known baseline.

Foreground rule: write `[System] additional_foreground_window = <title>` through an included text file the way NRMM does (needs one F10
the first time), or through the XXMI config override `Importers.<CODE>.Importer.d3dx_ini` listed in `docs/research.md`. Our overlay window
title must equal that string exactly. Probe `d3d11.dll` for the UTF-16 string like NRMM, and fall back to `check_foreground_window = 0` with a plain warning.

### 7.3 Toggle detection and writing

`ini.rs` already finds `[Key*]` sections with kind (cycle, toggle, hold, activate), `key`/`back` lines, the variables and their value
lists, `persist`, defaults and current values, and guesses labels. A menu control is built from this:

| Detected | Control | Written how |
|---|---|---|
| `$v = 0,1`, cycle or toggle | switch | set `$v` directly to 0 or 1 |
| `$v = a,b,c,...` cycle | list | set `$v` to the chosen value (not "press until it lands") |
| `run = CommandList...`, activate | button | `run =` the command list, or tap the key |
| hold, or no variable and no run | key button | simulate the key as NRMM does |
| `condition = $active == 1` | note | "only works when the character is on screen" |

Direct writes need the variable to be addressable. Mod namespaces default to the ini path (`mods\furina\furina.ini`), which can hold
spaces and brackets that an expression may not accept (UNCONFIRMED, spike 4). For every live mod add an explicit `namespace = gachamod\m<id>` to each ini that
has none, only when no ini of that mod refers to another by path, and move the saved values in `d3dx_user.ini` to the new names (generalise
`ini::move_user_vars`). If that is not safe for a mod, append a setter block inside the mod's own namespace instead. It reads the channel
and assigns local names, so nothing outside needs the mod's name.

### 7.4 The menu: two ways to show it

| | Overlay window (like NRMM) | In-engine HUD (like ZZZ Mod Hub) |
|---|---|---|
| Effort | Low. A second Tauri window with our React UI, themes, search, icons | High. Generated ini and one shader, bitmaps for text |
| Needs | Windowed or borderless, foreground rule above, the channel | Cursor visible in game, nothing else |
| Exclusive fullscreen | Does not show | Works |
| Mouse | Normal | `cursor_*` variables plus `VK_LBUTTON` keys |
| Controller | XInput polled by the app | `XB_*` key names in Key sections (also move the character, since the game sees the pad) |
| State shown | From what the app remembers | Live, by reading variables |
| Search, filters, huge lists | Easy | Paging by hand |

Recommendation: ship the overlay window first. It reaches every loader and reuses the app's design. Treat the HUD as a second step. If we
build it, pre-render every label as a bitmap in the app (one image per label and state, or an atlas) and draw rectangles. That keeps it
independent of each loader's text printer and works for any language. The on/off look comes from choosing which bitmap to bind.

### 7.5 On-screen tracking (fixes keys of characters not on screen)

Per live mod, add one variable in our namespace, `$\gachamod\vis\m<id>`. Inside each wrapped mesh `TextureOverride` set it to 1. Clear all of
them with `post` in a generated `[Present]`. Add `&& $\gachamod\vis\m<id> == 1` to the mod's key conditions. Keys of characters that are not drawn stop
working. The pattern is the same one many mods already use (`$active`). Make it a per-mod switch: some mods have toggles for things that are
drawn with other hashes (menus, previews). The HUD can use the same flag to show only the characters on screen. UNCONFIRMED: key
evaluation order against the per-frame reset.

### 7.6 Profiles in game

A profile is a list of (group, slot) and (control, value). Generate one command list per profile in `live.ini` that sets every variable.
One channel tap (F14, x = profile) applies it, no F10. The existing in-game profile hotkeys (`hotkeys.rs`) then switch instantly for live
characters and fall back to rename plus F10 for the rest.

## 8. What the app can do better than NRMM

- Groups are automatic from GameBanana characters. No dragging mods into numbered folders. Search, categories and the library
  filters already work on the same mods.
- A live mod is still a normal library mod: enable, disable, trash, update and conflict checks keep working. Live is a per-mod option
  in the mod drawer (`InGameOptions`) and a section in Tools (`InGamePanel`).
- Toggles show real state and values, with names the player recognises. Per mod the user can rename a control, hide it, reorder it,
  pick an icon, group several, or leave a mod out of the menu. Stored in our database, never in the mod folder. Defaults come from
  `ini.rs` labels ("Jacket", "Hat") so most mods need no editing.
- One global menu: pinned toggles from any mod, search, "characters on screen first", recent.
- Profiles including toggle values (7.6).
- Keys of off-screen characters stop firing (7.5).
- Every change is undoable (`history.rs`), files go through `backups`, and unwrapping is exact.
- The first-run check is a plain list: loader version OK, `additional_foreground_window` OK, libraries outside live groups, mods that cannot go live and why.

## 9. Risks and what to test first

Risks:

- Memory and reload time. Every live mod is parsed at each reload, and NRMM's users report slower F10 with many mods. Resource files
  load the first time something binds them and are never unloaded (3DMigoto source), so inactive skins cost nothing until picked,
  but cycling many big skins in one session grows memory until the next reload. Offer "live" per character, not for the whole
  library, and show the number of live mods.
- Wrapping breaks some mods. Libraries and utility mods (SlotFix, HealthBar, ORFix, RabbitFx, cores) must never be wrapped. Mods whose `[Present]` or
  TextureOverride changes global state that other mods read, mods that call each other by path, mods with unbalanced `if`, and mods with
  non-ASCII or very long paths (200 characters or more) can fail. We detect and skip them, with a reason.
- Merged mods (several characters or several outfits in one folder) occupy one slot. They cannot be half live. Detect two or more character hash sets and
  say so. A multi-ini mod needs the same slot in all its inis.
- Mods with their own UI (a custom shader, the core text printer, a key that opens a menu). Mark them and do not add our own menu entries by default.
- The channel moves the real mouse for a few milliseconds, so it can be seen and can interfere with a held drag. Keep taps short.
  Using `SendInput` and `SetCursorPos` against a game with an anti-cheat is the same risk class as injection itself. Say so in the settings text.
- Persisted values orphan when a namespace changes. Migrate them in the same step as the rename and keep a backup.
- Two managers editing the same inis (NRMM, IMM) and unofficial DLLs that cannot save namespaced variables.

Spikes before building (each is a short test in a real game):

1. A wrapped TextureOverride with the same hash in two skins: no warning overlay, only the picked skin draws, pick survives restart.
2. One-press channel with (x, y) at 100%, 125% and 150% display scaling, and at 30 fps.
3. A Tauri window title equal to `additional_foreground_window` keeps keys alive. A `[System]` section from an included text file takes
   effect after one F10.
4. Cross-namespace read and write of a mod variable by an explicit `gachamod\m<id>` namespace, and an expression naming a mod with spaces in its path (to
   confirm we need the namespace step).
5. The on-screen flag against key order (7.5) with a real ZZZ mod that already uses `$active`.
6. If we build the HUD: cursor visibility in each game, click detection with `VK_LBUTTON`, and behaviour in exclusive fullscreen.

Suggested build order: 7.1 and 7.2 first (live groups, channel, foreground rule, a plain list in `InGamePanel` to pick slots), then
7.3 (toggle list and direct writes) with the overlay window, then 7.6 and 7.5, then the HUD if the overlay proves too limited.

## 10. What's built

7.1 and 7.2 are in `crates/gacha-core/src/live.rs`, with Tools > Switch skins in game (`InGamePanel`), the In game panel in a mod's
details (`InGameOptions`) and a Live tag on mod cards. With the game closed a pick is saved to `d3dx_user.ini` for the next start.
While it runs the keys go in from the menu window, or with the game in front for a moment ("Keys without the focus").

The channel in 7.2 was built with the cursor and didn't work in play: a game that hides the cursor puts it back in the
middle of its window every frame, so the loader read the middle, never (slot, group). Seen in ZZZ on 2026-11-14. The
channel is keys only now (`live_ini`, `number_steps`). While the app holds Clear, each of F13 to F22 it holds is one bit of a
number (ten `[KeyGachamodBit<n>]` sections of `type = hold`). A tap of F23 keeps that number as the group, and a tap of
F24 sets that group's `$g` to the number. With no group, the number 3 asks who is on screen (`menu::TELL`). Letting go of
Clear forgets a group whose number never came (`$chold`). A pick is two numbers and takes a little under half a second.
Nothing depends on screen size or display scaling any more.

Mods beside a skin (2026-12-22): a character's mod that goes on next to the skin its page shows (Shift, "Keep both on",
or by itself when it changes other parts: another form, a hair) gets a group of its own (`live::stand_beside`,
`GroupRec.solo`), so on, off and every profile switch are live for it too. Its draws still mark the character's page as
on screen (`Gating.seen`). The one-skin rule reaches across these groups (`library::hide_beside`). Before, such a mod left
live switching, and a profile switch turned it off in the app while the game kept drawing it until F10. `bring_back_beside`
lets those join again, once per game (`<game>.besideLive`), which costs one reload.

A profile switch that still leaves something for a reload (a mod that can't be gated) makes that one reload itself,
whatever the setting for automatic reloads says (`devtools::owe_reload`): at once from the menu over the game, else when the game
is in front again. A mod that is off but that the running game still draws is in `LiveInfo.still_on` and reads "Still in
game" on its card and tile.

The pictures of the drawn menu and key list are made on a thread of their own (`live::draw`), after live.ini is written and
with the database free; the watcher doesn't reload a game while one is being drawn. (Reading the mods' keys for the
sheets still happens with the database held.)

The same rule holds when mods go live (`add_some`): one that is on and changes other parts than the skin its page shows
(three forms of a character, a face beside a body) gets a group of its own and stays on. Of two that change the same parts
one goes on standby, and the message says which (`LiveChange.replaced`).

What decides is whose body a mod dresses (2026-12-23, `library/bodies.rs`). Two mods that replace the same body can't both
show, however much else one of them has: a full outfit with weapons and a face shares less than half of its parts with a
plain one, and counting parts put such a skin beside the page ("other mods"). An official outfit is the same body as the
usual look, with no hash in common. Forms that are there at the same time or in turn have bodies of their own (Lindverne,
Dracaene, SAM, Fleurdelys): `data/characters/body-hashes.json`, built from the names 27,000 mods give their sections by
`work/build/mod-corpus/bodies.py`, with the forms by hand in its `forms.json`. A mod without a body (hair, a face, weapons)
goes along, and its parts decide as before. Skins the older rule put beside their page move there while they are off and the
game is closed (`live::regroup`), except one a profile has on together with another (Shift).

A library that live mods use (RabbitFX, ORFix) stays on in every profile (`live::stays_for_live`): off in one profile and on
in the next, it cost a reload at each switch. The switch's message names what a reload is for (`live::needs_reload`).

### Keys without the focus

`crates/gacha-core/src/live/hands.rs`. The loader reads the keyboard only while the game is in front, or a window with one
exact title: `additional_foreground_window` in d3dx.ini's [System], in XXMI's DLL since 2025 (`takes_our_title` looks for the
name in the game's d3d11.dll). gachamod's menu has that title only while it presses something, so what the player types
in it never reaches a mod. The game isn't brought forward, so a game that fences in the cursor whenever it is in front
(ZZZ) never does. Checked with the owner's ZZMI DLL in a host with a faked keyboard (work/build/onscreen/tools); not yet
seen in a game. `loader_settings` writes the title next to the save interval; a title another program put there stays,
and the old way is used then, as for older loaders and until the game loaded the setting (`InGame.quiet`).

Keys that were pressed are no proof that the game heard them (its loader may have read d3dx.ini before gachamod wrote to
it, or another program put the file back). So the first use in a run asks the game something (`ask_from_menu`, `$told`)
and waits up to 1.7 s for the saved answer; without one the game comes to the front for the keys. After a pick
`watch_arrival` compares the saved `$g`: a game that stood still for a moment misses keys, so one that is still the old
one goes in again, the third time with the game in front, then waits for the next load ("Next reload"). Until the answer
is in, what the game saves for that group doesn't count as a pick made in the game (`arriving`). What d3dx.ini says counts only when it is older than the game's process
(`config_loaded`). A player who went to another window never gets the game pulled over it: the pick waits.

Which lists the game has loaded it says itself (2026-12-23, `menu::Lists`, `note_list`): live.ini is written again at every
pick, so the file says nothing about a running game, and a restarted gachamod used to send every character by itself, about
half a second each (37 for one switch of the owner's). Each content of the lists has a number, drawn at random; live.ini
sets it as it loads (`$list`), the game saves it, and gachamod keeps the last lists by it (`live.<game>.lists`, always
those the game may still have). The group that shows a whole profile goes by the number too (601 to 1020), so a message
for other lists than the game's does nothing and its picks go in again one by one. A number gachamod doesn't know, or one saved
before the game's start, counts as unknown. A profile made since the load goes in character by character until the next one.

A profile switch goes in as one message where the game has the profile on its own list (group 1022 before the numbers,
`menu::whole_profile`): every skin changes in one frame, and only groups the list the game loaded has differently follow
one by one (`as_profile`, `Config.lists`). One by one it took 0.55 s for each character.

Each step of a press looks whether the window is still in front. A click elsewhere ends it (`Went::Cut`): the keys are let
go, the pick waits until the player is back in the game, and nothing pulls the game forward. A second copy of gachamod
(`--let-go=<pid>`, `hands::watch_over`) waits beside the first and lets go of keys a killed one left down.

With "Close after picking" a pick closes the menu and gives the game the focus. A toggle never closes it.

Windows gives these keys to the menu window too. Its page drops them (`src/lib/gameKeys.ts`), and the window itself
never goes into Windows' keyboard menu (`src-tauri/src/keymenu.rs`): F10 or Alt would hold up its thread, and with it every
answer to the page, until the next click. That made the menu stand still after a reload in the build of 2026-12-22 18:30.

The app's idea of what shows can be behind (a pick made in the game's own menu), so while the game runs a pick is always
sent, also when the app thinks that skin already shows. The game saves `d3dx_user.ini` about once a minute and on a
reload. What it has there for a character is the player's pick only when the game says so: the drawn menu counts its picks
in `$pick<group>` (`PICKED`), and the app takes one over when that count moved (`load_synced`). A value that is other than
the app's without that is the skin the game still has because it missed the keys: they go in again, twice, and then the pick
waits for the next load, which the menu says under the character. Until 2026-12-23 every newer value was taken over, so a
lost key brought back the skin of the profile before, and the next switch saved it into the profile. Every look notes the
counts, and the game's first save after a profile switch only does that (`Store.switched`): a pick from before the switch
belongs to no profile any more. A pick taken over goes through `profiles::on_change`, like any other. While a game with live characters runs, `devtools::watch` checks the file's time on
every pass (700 ms) and calls `live::follow_game` when it changed; the app's windows then reload (library-changed).

The loaders save only when a value changed, and then at most once per `settings_auto_save_interval` (60 seconds as
shipped), so a pick made in the game's menu reached the app up to a minute late. While a game has live characters,
`live::loader_settings` (from `menu_sync`, so at app start, game start and after a scan) sets it to 1 in d3dx.ini, after a
backup (`d3dx.ini.gachamod.bak`), and keeps the old value in `<game>.saveIntervalWas`. The value goes back when the
game has no live characters left. The game reads it at its next load. Until 2026-12-22 a setting turned this off ("Show
skins picked in the game right away", `<game>.liveFastSave`, not read any more): with it off, who is on screen, picks and
toggles were a minute old. A save writes every saved value of every mod, 7 ms in one frame with the owner's 1,755, so
gachamod's own values only change when the app asks (below).

Reloading by itself (2026-12-23, `devtools/reloads.rs`; on unless `<game>.autoReload` is "0"). The owner's rule: only when
the player expects it. That is a change made in the menu over the game (`mark_changed` or `mark_toggled` while it is open),
"Show in game" (`live_pick`, `reloads::ask`), and a profile switch that can't show without one (`owe_reload`; not for a
change that waited before the switch). A fix, an install, an option or a key changed in gachamod's window, a download that
finishes and a repair at a scan (`mark_behind`) wait for the player's own reload key, and the title bar says which. The message after an
install has "Load it now" and the tickbox "Always load" (owner, 2026-12-26; `reload.installs`, also in Settings, In game): then installs load by
themselves, once for all of them when no download of that game is under way any more (`loadOnceDone`). Ticked, this one loads and its message goes.
- Made in the menu over the game: 1.2 s after the last one, so three mods in a row are one reload. The menu stays open and
  the cursor free (`takes_keys_from_menu`; with an older loader it waits for the menu to close). Closing the menu before
  that reloads at once.
- Asked for in gachamod's window: 2 s after the last change, once the player is back in the game.
- Never while the game still reads its mods (a load is under way, or it started and hasn't saved since, 45 s at most), nor
  while a job of gachamod's runs, nor more than 8 times a minute.
- Never when what is on is what the game loaded: mods turned off and on again need nothing (`waits_for_load`). Changed
  files always need it (`Memory.content`).
- A load is over when the game's count of loads moved, which is seen at its next save, or after 10 s.
- Where gachamod's keys don't reach the game (it runs as administrator), the line about F10 stays.
- A skin the running game hasn't read (installed since, or its files changed; `live::not_loaded`, `LiveMod.needsReload`)
  is marked Next reload before the click. A pick of it presses no keys: live.ini asks for it, and the menu reloads the
  game at once (`overlay_pick`), or stays open and names the key when the player has to press it. Picks made while the
  game reads its mods go in right after.
The windows hear each step once as `mods-reload` (`{ game, phase, names }`, phases "soon", "later", "manual", "loading",
"done", "nothing").

Opening and closing over the game (2026-12-23, `live/presses.rs`, `overlay::pressed`): a press means what the player sees. No menu
on screen: every press asks for it, once, however late gachamod gets to it. Only a press made with the menu in view closes
it, and not in the first 0.25 s (0.9 s after a slow opening). "In view" is when the page has drawn it (`overlay_seen`), and
a press counts by when the key went down (`GetMessageTime`). The key's thread never waits: what a combo does is worked out as
it is registered (`hotkeys::Job`), not read from the database, which an install can keep for seconds.

What the player is told: a pick the keys couldn't bring in says so every time (`waiting_line`, after `f10_note`'s longer
line the first time in a run), and its group is `waiting` until the game takes it, which shows as a Next reload tag on
the mod card and a line in Tools. Turning off a live skin the game doesn't show (it picked another in its own menu) says
what the character wears instead (`not_showing`).

Zenless Zone Zero and Genshin Impact are the games the drawn menu was checked in (`live::CHECKED`). The user confirmed
Genshin Impact on 2026-11-16, and it joined `CHECKED` that day. Switching in game itself (groups, Every character, the
window over the game on F7) works in every game, is on by default, and Tools shows the page in all of them.

Honkai: Star Rail and Honkai Impact 3rd have the drawn menu too since 2026-11-16 (`live::SIMILAR`,
`live::drawn_menu_open`), without anyone having tried it there: Genshin Impact worked at the first try, and these two
draw the same way (miHoYo's Unity engine, an XXMI importer of GIMI's line, hook injection). Wuthering Waves (Unreal) and Endfield load by direct injection through WWMI's line, so they
wait for a report from Test the in-game menu.

In the remaining games only the drawn menu is a tester option, which a release doesn't have (`src/lib/testing.ts`; setting `ui.testerOk`, `live::TESTER`, Settings >
Feedback, privacy and logs; `live::allowed`). Turning tester options on asks first (`ingame/TesterConfirm.tsx`): the
drawn menu's pictures load with the mods, so mods load slower and use more memory. The older `ui.tester` was set
without that question and isn't read since 2026-11-16. Without tester options live.ini gets no drawn menu, the panel
hides "Menu while you play" and "Show skins picked in the game right away", and a saved "Inside the game" reads as the
window over the game (`menu_settings`), so F7 always opens a menu. A game that runs as administrator then needs
gachamod as administrator for F7 (the panel's Blocked note says so). With tester options on, "Inside the game" keeps a
Tester option tag (it opens Test the in-game menu) in those games (`LiveInfo.checked` is false).
Until 2026-11-16 the whole feature was the tester option outside ZZZ (the user moved it to the drawn menu only).

The panel has one switch, "Pick skins with F7 while you play" (`<game>.liveAll`, `live::set_all` and `auto_add`). On:
every mod that has a character, has an ini and isn't a sub-mod goes live, and new ones join after a scan. Off: every
character comes out and keeps the skin it shows, and the menu settings are hidden, since the key does nothing then. A
mod taken out by hand is kept in the store's `out` list and stays out until the switch is turned on again.

It is on by default in every game that can (the owner, 2026-12-24: "f7 is vital"). `live::on_start` turns it on once per game that is
set up (`<game>.liveAllSet` marks that it did), and `live::on_by_default` does before the first scan of a game set up later. In the
checked games also where it was off: 0.1.1-beta.3 took live characters apart and turned it off without asking, and that left F7
with nothing to open. In the others an "off" from before is the player's own and stays. After that only the player turns it off.
Silver Palace and Neverness read their mods only when they start. A program in the game switches them there (paks.rs, `switches`):
Silverium and Anomaly. `settings/SkinKey.tsx` offers it once per game, at the first Play with a mod on, and Settings, In game has the
switch. Without it F7 still opens as soon as the game has a mod, and says that a change shows at the next start.

### Who is played and who is drawn in Silver Palace (paks/silverium.rs)

Silverium has no question for it, so gachamod's own build of its runtime goes in under the same name (`silverium::OWN`, source and changes in
`third-party/silverium`, CC0). It is loaded from `main` on GitHub at Play, checked by its sha. Until it is there, or without internet,
Silverium's own goes in: mods switch the same, and nobody is marked in F7.

- The pipe answers `{"cmd":"who"}`: the class of what the player moves (LocalPlayer, PlayerController, Pawn) and the packages of the models
  attached to it. The class needn't tell them apart (the game's own list of classes only has `SPCharacter`), the models do: they are in
  `/Game/ArtRes/CharRes/Hero/<name>/`, and the folder with the most parts is who is played (`who_in`, `heroes_in`).
- The names differ from the ones players know: Lisa is Captain Kaboom, Guna Gucia, Rosy Red Rose, Faessy Feys, Ashley Cinderella, Cynthia
  Cynthia II (`aka` in `data/characters/sp.json`). Checked against the installed game 1.0.1: its `.utoc` files hide the names, but the
  number of each package is the hash of its name, and the one of each character's body is among them.
- The runtime reads on the pipe's thread with its own guards, without a hook and without waiting for the game's thread, and each question has a
  line of its own: a mod switch never waits for it. An answer that isn't one (`"ok":false`) leaves the last one standing for four seconds.
- gachamod.log: `sp: on screen: <who>. The player moves <class (models)>, drawn: <models>` whenever it changes, `[...]` with the first models
  when none is a hero's, and `sp: no word on who is played: <reason>` once for each reason. `SilveriumRuntime.log` beside the game's exe:
  `[Who] Ready ...`.
- Tested without the game (2026-12-25): the runtime's code against a made-up Unreal world in one program (`work/build/tools/silverium-who-test.cpp`:
  no engine, no player, characters, a car, wrong memory, and 60,000 questions while the player was torn down: 94 said so, none was wrong, 0.04 ms
  each), gachamod's side with a stand-in pipe. Seen in the game the same day, for Munin.

Who is on screen (`drawn`, since the build `gachamod2`) comes from the renderer's own marks, so it is the same everywhere: the world, a fight, a
film rendered live, a character's page.

- Unreal's renderer writes the world's time into each component it draws: `LastRenderTime`, and `LastRenderTimeOnScreen` only when it was on
  screen (both float, in `FPrimitiveSceneInfoData`, says Epic's API page for 5.4, and not where in the component that is). They aren't in the
  engine's own lists, so no name leads to them.
- How the place is found: the sizes of the classes (`UStruct::PropertiesSize` at 0x58, proven by Object's 0x28) say which bytes are
  UPrimitiveComponent's own. A component's world is the one pointer of UActorComponent to an object of the engine's class World. In the world
  four doubles in a row are TimeSeconds, UnpausedTimeSeconds, RealTimeSeconds and AudioTimeSeconds (UE4SS's table for 5.4 has them at 0x6C0),
  told by how they go between two questions. Then two floats side by side that both go along with TimeSeconds, found three times or more and
  always at the same place, and with a time or -1000 (never drawn) there on every other mesh looked at. Anything else: `drawn` is left out,
  and the log says why. The older of the two floats counts, so it doesn't matter which is which.
- Any mesh with bones can prove it, not only the player's: a film or a menu can be the first thing that is asked about.
- Drawn is a stamp not more than 0.35 s and three frames behind its world's clock. A paused world's clock stands still: then it has to be the time
  since the last question. A world whose real time stands still too isn't kept up: it counts only while the whole game stands still (the
  last picture stays). Someone drawn in a world that goes on hides those of a paused one, which is behind that menu.
- The list of all objects is gone through at each question, but only what is new at its place is looked at, and one in 32 of the rest. The first
  time takes longer and stops after 0.2 s, the next question goes on from there and looks at none twice before it is through. `drawn` reads
  with ReadProcessMemory on its own process: VirtualQuery before each read, as in the rest of the runtime, takes 0.7 ms for an address in an area
  of 128 MB, and with half a million objects it never got through (2026-12-25).
- Known gaps: whoever was in the last picture before a pause counts until it ends, also when a menu hides them then. An NPC with a hero's model counts
  as that hero. With hardware ray tracing on Unreal also stamps meshes near the camera that aren't in the picture
  (`r.RayTracing.DynamicGeometryLastRenderTimeUpdateDistance`).
- Tested without the game (2026-12-26, the same test program): films, menus, pause, loading, slow motion, an engine built another way, 3,000
  questions while the world was torn down (0 wrong), and half a million objects: known after two questions, then 16 ms each on the pipe's thread.
- NOT SEEN IN THE GAME: all of `drawn`. `SilveriumRuntime.log` says `[Who] Drawn known in <n> ms: +0x<place> ...` or
  `[Who] Drawn not known: <why>`, and after 20 questions `[Who] Drawn takes <n> ms a question`. Whether a page that draws its character into a
  picture of its own (a scene capture) sets the stamp for the screen shows only there.

### Anomaly (Neverness, paks/anomaly.rs)

What only its source says (3.2.1, read 2026-12-24):

- The redraw is in the plugin "Mod Manager", not in the core: it looks once a second for mods that went on or off. The core alone
  mounts and unmounts, and nothing on screen changes. So that plugin comes along, the other 48 don't.
- Without any plugin the core hooks the game's damage functions when its profile has the feature `nte.combat`, and it looks up every
  symbol in there whether a feature uses it or not. So gachamod writes a profile of its own into `profiles-local` with the nine features mods
  need (`FEATURES`) and only their symbols, and the bundled one never goes into the game: with it there, one that doesn't parse would be
  passed over for it.
- Three ways in: dwmapi.dll beside the exe (Windows loads it), attaching at the start and attaching later. The last two map the core
  by hand past the anti-cheat: not used, and AnomalyLauncher.exe isn't brought.
- Left out of the package, each with a way without it in the source: CONTACT, the themes and their pictures, assets/mod-groups, the
  English texts (built in), and for anyone not in Chinese the 16 MB font. The notes have to be there: without them the question stays
  up and can't be answered with anything to read.
- Usage counts are on by default (`[Telemetry]`), and a plugin list loads from GitHub. Both are off in the settings gachamod writes.
- Its first-run notes are a question to the player ("I have read and accept these notes"). gachamod doesn't answer it. The answer is in
  `config/platform-settings.json`, which `take_out` keeps in gachamod's folder and `place` puts back, so it's asked once.
- One mod that changes the layout of the game's own Blueprint classes (`worldReloadPending`) keeps every new mod out, also at the start.
  `show` then lets them in one by one. (Their main branch does that itself since 2026-12-24, so the release after 3.2.1 will.) Such a
  mod needs "Reload world" in Anomaly's window, and after that nothing switches without another one (`fullFidelity`) until the game
  closes, so gachamod sends the player to a start without Anomaly instead.
- It silently leaves out anything named like a tank ("tank", "panzer", Vehicle_045), a "tank top" too. So a set that changes no vehicle goes in
  under a name without those letters in a row (`no_tank`). A real tank counts as not in the game.
- The pipe `\\.\pipe\LOCAL\Anomaly-<pid>` also takes commands that write to the game's memory, from any program of this Windows user.
- That pipe has one end, closed and made anew after every answer. For a moment there is none, and a question right then finds no pipe: `tool::ask`
  tries again for 150 ms (`GAP`), and no answer leaves the last one standing (`ask_who_plays`).
- Who is drawn (`Seen.drawn`) comes from gachamod's build of the plugin (gachamod2 on), not from the pipe: a plugin can't add a question to
  that (3.2.1's `Analyzer::Execute` is a fixed list; `anomaly.ipc` is between plugins, web and MCP need their servers on). Both see a page of
  1 KB memory, `Local\gachamod-nte-screen-<pid>` (`anomaly::Board`, `on_screen.hpp`): gachamod writes when it asks, the plugin the names. No page is
  an older plugin: nobody is said to be drawn, and the played one counts as before.
- How it knows, per model whose mesh lies in `/Player/<number>_<name>/` (an outfit has its own folder there: `051_female_fashion2`):
  `PrimitiveComponent:WasRecentlyRendered` (the world's clock, which stands while a menu pauses the game: `EPausedGameType::PG_OpenUI`; shadows
  count) and `Actor:WasRecentlyRenderedOnScreen(Frames)`, which Epic doesn't document: the game's own, it seems. A character's page has an `HTPreviewActor`
  with a camera of its own (`CaptureComponent`), so there the first answer counts until the second has said yes for a menu once, and a menu's
  characters stand alone. Without the second answer: what lies in front of the camera. The rules are in `on_screen_rules.hpp`, with their checks.
  Names and parameters of those functions are the installed game's own (its `global.utoc` and the tables in HTGame.exe, 2026-12-25).
- A question looks at the models found before, and searches for them again after 0.9 s at the earliest, later where that is slow. About 0.1 ms
  of a frame, the search in one. The first failure inside the game ends it for the run (`onscreen=off ...`), and gachamod shows the played one.
- Not seen in the game yet. `logs/anomaly-runtime.jsonl` gets a line for each change while F7 is open: `onscreen=051_female,036_zankou models=7
  of-menus=0 timed=2 timed-menus=0 framed=2 framed-menus=0 frames-known=world camera=yes searched=1843 search-us=.. all-us=.. longest-frame-us=..`.
  On a character's page `of-menus` must be over 0 and `timed-menus` too: if only that is 0, the menu's camera doesn't count as drawing.
- The mods are in `<data>/anomaly/mods`, not in `~mods`: the game would look at them itself when it starts, with its check on.
- All mods lie there, the ones that are off too (as links, `Job::lay`; not from another drive, where they would be copies), and
  `config/pak-mods.json` says which are off. A click changes that file only. The plugin draws one mod again when that one goes on or
  off, but every mod that is on when a file comes or goes, and one it can't draw stops them all: the skin on screen stays as it was.
- gachamod's own build of that plugin goes in instead (`anomaly::OWN`, source and changes in `third-party/anomaly`): it draws Zero (F) out of
  her own look and back, tries each character alone only when all together didn't work, and writes `refresh=<result>` for every redraw.
  Those lines are in `logs/anomaly-runtime.jsonl` only, not in the `.log`; gachamod.log gets them ("Anomaly drew again: ..."). Seen to
  work by the owner on 2026-12-25 (first build; the one look for all characters is newer).
- It is loaded from `main` on GitHub at Play, checked by its sha. Until it is there, or without internet, the build before stays (`anomaly::OWN`
  knows both; it draws the same, and can't say who is drawn), or Anomaly's own goes in. With
  that one `Game::show` sends each character's sets by themselves, 1.5 s apart, six looks at most (`steps`), since one it can't draw keeps
  all the others from it, and Zero (F) only changes from one mod to another: the player hears that at such a switch
  (`checks::zero_stays`) and in Settings, In game (`SwitcherStatus.draws_all`).
- Time (owner's PC, 2026-12-25): the game reads each new set whole once in a run, 8 to 9 ms for each MB, and draws again within a second.
  `anomaly::takes` says that ahead and follows how long the last ones took. `switcher_shown` waits until the game has drawn, with that as its
  progress: the ring in F7, the bottom line with the seconds left, the title bar in the app. A click is done, and the menu closes, only then.
- A switcher that is busy with the last change is asked again for 20 s, and a change that still got no answer goes round until the game has it (`tool::greet`, `Synced::missed`). Nothing counts as done before the game says so. Nothing else may ask it slow questions: a look at all its objects takes a second each and once kept a change out.

Its issue 149 has a player's run of 3.1.3 in the game of 2026-12-04, loaded four seconds after the start: every feature gachamod keeps
worked, and so did the ones for fights.

First run in the real game on 2026-12-25: the game started with dwmapi.dll there and ran on, "local-override" was taken, ten sets were in
at the start, and one went out at a click in F7. The skin on screen didn't change, though (then still with files that came and went). Only
the real game can show: that F7 changes a skin on screen within about two seconds; the same with two skins of one character; a mod for the menus; Play without mods leaves no `Anomaly` folder in Win64; ReShade
beside it.

Buffer sizes: a mod with more vertices than the game's model has `[TextureOverride...VertexLimitRaise]` sections with
`override_vertex_count` and `override_byte_stride`. The loader reads those when it first meets the buffer, not when a
skin is picked. Gated, a skin that wasn't showing at the last reload drew wrong until one more F10 (seen in ZZZ with a
character whose only mod had been off). Both keys now count as settings and stay above the gate, and every skin of a
character asks for the largest count any of them needs for the same hash (`raises`, with the author's own number kept in
a `; gachamod:was` line). Not yet checked in a game: that a first pick now shows without an F10.

The library's own on/off goes through the same picks. `library::set_enabled` and `apply_states` (profile switches, so
profile hotkeys too) send live skins to `live::switch`: on picks that skin (the last one per character wins), off picks
none when it's the one showing. Their folders never rename, so nothing reloads. A live skin that isn't showing is on
standby: `ModEntry.standby` is set, `enabled` is false, and `loaded()` says the folder is on. Code that cares about the
folder (saved values, reloads) reads `loaded()`; everything the player sees reads `enabled`. Picks made while the game
runs queue up, and the command that made them calls `live::flush_sends` once the database lock is free. A scan or an
install gates a live skin again when its ini lost the gate (an update), and a skin back from the trash that isn't live
loses old gates.

Not built yet: 7.3 (toggles in the menu) and 7.6 (profiles with toggle values).

To check in each game: spikes 1 and 2 above, the gate on `$\gachamod\live\gN` from a mod's own namespace, and the pick surviving
a restart.

## 11. The menu while playing

The player opens a skin menu with one key (F7 by default, since F6 and F12 are the loaders' own and F10 reloads) or by
pressing both sticks of a controller in. The game's setting `<game>.liveMenu` picks which menu, with `<game>.liveMenuKey`
and `<game>.liveMenuPad` beside it (Tools > Switch skins in game, `MenuOptions`).

| Setting | What opens | Where the key lives |
|---|---|---|
| `window` (default) | gachamod's own window over the game | The app holds the key while the game runs |
| `game` | The menu the game draws | A `[KeyMenuOpen]` section in live.ini |

An older `off` reads as `window`: the panel's one switch turns the menu off along with everything else.

The window over the game is the menu in every game. A one-time reset of `game` to `window` ran in 0.1.1-beta.9 and is
gone: a pick of `game` is never changed by the app. With `window` the drawn menu opens only when gachamod can't hear the
key (the game runs as administrator and gachamod doesn't; the panel then shows Run as administrator, the same row as in
Settings, with Always), and then its own key closes it. It is never kept open in that style: `$open` isn't saved, and one
left open by an older version closes at the next load (`menu::closed_at_load`). Until 2026-12-22 F7 opened it whenever
Windows said the game was in exclusive fullscreen, which Windows also says of some borderless games; the next F7 opened the
window instead, and nothing on the keyboard closed the drawn menu. Esc and the menu key close it now, unless the player
gave Esc another job in the menu.

### The window over the game

`src-tauri/src/overlay.rs` and `src/screens/ingame/Overlay.tsx`. A second Tauri window (label `overlay`): no frame, always
on top, not in the taskbar, made when a game with live characters starts and dropped when it stops. The menu key is a
global shortcut registered with the profile hotkeys (`hotkeys.rs`), and a thread reads XInput for both sticks while such a
game runs. Opening places the window down the left side of the game's window and gives it the keyboard
(`devtools::raise`). It lists every live character, the ones picked last first, with each skin as a picture. A search
above the characters filters them by character or skin name, and Enter in it moves to that character's skins (`/`
focuses it). A pick goes through `overlay_pick` (the same `live::pick` and key channel as the app), which brings the
game forward, and the window hides when it loses focus. Esc, the menu key and B close it. Closing the main window ends
the app: the menu window is made again whenever its key is pressed, and would otherwise keep the app running with no
window to close.

The menu has six tabs (Tab, Shift+Tab or the bumpers switch), Keys (below) among them:

- My mods: the characters and their skins, as above.
- Profiles: a click switches. The pencil opens one: its name, and its mods as the same tiles as on My mods, by character,
  with a tick on the ones in it. Each press is saved. On the profile in use it is the press on My mods, on another one only
  the list changes. A mod that goes in takes the place of the ones it would turn off; Shift keeps them. New ones are made
  from the mods on now or with none. Esc and B end the name first, then the open profile, then the menu.
- Problems: the app's own page (`library/Problems.tsx` with `menu`), with the number of what can be fixed on the tab. What only gachamod's
  window can do isn't offered here: the fixers' drawer, other games, renaming, sharing and deleting. What is wrong also stands on the mods
  themselves (`fixes/marks.ts`): "Broken" or "Conflict" on the picture and the sentence under the name, on My mods and in a profile, a
  sign beside the character for what is on, and the sentence with its buttons in a mod's details. Both windows get it from
  `fixes/ProblemsNow.tsx`. The menu reads nothing from the disk for it before it was open once, nor while it's closed.
- Browse: the app's own GameBanana browser (`browse/GbBrowser.tsx`), not a copy of it. Every sort, Trending, the
  Filters button (type, category, creators you follow, mods you have, mods for adults, saved filters), the character
  row, and more mods as the list scrolls. A card opens the mod's page (`browse/ModDrawer.tsx`: pictures, files with
  Install, description, comments), and a creator's name opens their page. Before 2026-11-15 this tab was a list of its
  own: one page of 30 mods, two sorts and no filters.
- Downloads: the app's Downloads screen. The tab's name carries the number running or waiting.

How the app's parts run in this window: it has a page history of its own (`lib/store.ts`; `isMenuWindow` keeps it
from changing the game and page the app opens on). A tab is a view (`library`, `browse`, `downloads`), a mod's page
is a numeric `modId`, a creator's page is `user`. `go({ view: "library", modId })` (a card's Installed tag, a toast's
Open) shows that mod's details in My mods. A character's name on a card in Browse shows their mods there. Elsewhere it shows their skins in My mods, or their mods in Browse
when they have none. Any other page (Settings, Tools) and the AI helper open in gachamod's own window
(`overlay_open_app`, event `app-go`), which comes to the front, so the menu closes. The button next to Close does the
same for the page showing. An install is one window's: it turns the mod on, says so and
loads it (`library/installSays.ts`, the same code in both). The menu does what was downloaded in it, also once it's closed, and
everything while gachamod's own window is closed (`ToastEvent.menu`, background.rs `say`). The rest is the app's window's, and the menu
only shows the message. "Always load" is one setting for both. In the open menu an install loads by itself with "Reload automatically" on.

The bottom row holds the menu's own settings, kept as app settings:

- Close after picking (`overlay.closeAfterPick`, on by default). Every pick, and every mod turned on or off from the
  menu, closes it and leaves the game in front, also when the mod waits for a reload: with the game in front the app
  presses the reload key itself. Only a pick whose keys didn't reach the game, or whose reload the player has to make,
  keeps the menu open, so its note shows. Off, the menu comes back after the pick. Before 2026-11-15 evening a pick that waited for a reload, and every mod
  turned on that doesn't switch in game, kept the menu open, which looked like the setting was off.
- Background (`overlay.background`: 100, 85 or 70, default 85). The window is transparent (`.transparent(true)` in
  overlay.rs) and the menu's background is the theme's `--bg` at that much cover, so the game shows through. Tiles and
  the details sheet stay solid. The page under the menu is cleared with `!important`: index.html paints the first frame
  per theme, and its ZZZ dark rule (`html[data-theme="zzz"]:not([data-scheme="light"])`) outranked the class and kept
  the window black.

A ZZZ in front centres the cursor and fences it in. Where a pick still needs the game in front, the cursor is saved
before and put back, freed, when the menu is raised again (`overlay.rs` `Visit`), unless the player went to another
window meanwhile: then the menu closes and theirs stays in front.

Quick clicks (2026-12-23, `ingame/wishes.ts`): the menu shows what was clicked last from the click on, and one runner per
character brings the game there. The first click goes out at once, the ones after it once 150 ms pass without another, so
ten quick clicks are two picks. A newer pick cuts the older one's keys short before their last tap (`live::flush`,
`hands::press_unless`), ends the wait for its answer (`overtaken`), and an older one that reaches the backend late does nothing
(`overlay_clicked`, `live::is_newest`). Only a refusal puts the old mark back. The last click closes the menu, and Undo goes
back to before the first of them. Mods beside the skins go one after the other, and one that is overtaken by a mod of the
same parts stays out. The ring is the menu's own, on the last control pressed; lib/clickWait.ts sees nothing of a pick.
A tile is on (filled, tick, `aria-checked`) only when the game shows it; on its way (`LiveGroup.coming`) or waiting for a
reload (`waiting`, `LiveInfo.notYet`) it has the accent on its edge alone. Pointer and focus are a neutral outline.

Toggles (2026-12-22, `ingame/toggles.ts`, `OverlayToggles.tsx`): My mods has a column with the toggles of the skin that
shows, and Keys has the toggles of one mod on the left and the mods side by side on the right. A click presses the mod's
own key in the game (`keylist::press`), as often as it takes to get to the look asked for; many clicks are one visit. The
look shown comes from what the game saved (`keylist::values`), read again after a press; a mod that doesn't save it gets
arrows without a number. A key that has to be held, or is only on a controller, can't be pressed for the player.

While a toggle changes, the side of the menu right of the toggles' column clears for 1.65 s (`lookThrough.ts`, one mask
on the menu's root), counted from when the change is in the game; holding the mouse button keeps it clear, moving the
cursor into it or Esc brings the menu back. Only where the menu lies over the middle of the game (`overlay.rs` `place`).

Every control along the bottom of the window, and in the footers of the menu and the key list the game draws, is a
button that does what its key does.

The first time a newly installed skin shows, the game can draw the character wrong until it leaves the screen and comes
back. The menu marks such skins New and says to switch to another character and back, and that a skin still wrong after
that is the mod's own problem. Which skins have shown is kept per game in the window's browser storage
(`ingame.seen.<game>`); the first read counts every live skin as shown, so only skins that join later are New.

The app can't show a window over exclusive fullscreen. `devtools::exclusive_fullscreen(game)` is only a hint (Windows says
it of borderless games too), so the window always opens; a game that really was in exclusive fullscreen is minimized by
that, and then a message says to set its window mode to borderless, with a button to Settings, Launch options
(`overlay.rs` `say_if_minimized`).

`npm run dev` then http://localhost:1420/#overlay shows the window's UI with demo data.

### The menu the game draws

`crates/gacha-core/src/live/menu.rs`. Files next to live.ini, all written by the app:

- `menu.hlsl`: one shader that draws a rectangle, a piece of a picture or a flat colour. No vertex buffer. Position, the
  piece and the window size arrive in IniParams 86 to 89, which the draw list saves and puts back.
- `menu<group>.dds`: one picture per character, a header and one row per skin with the thumbnail and name drawn in.
  Text is drawn by Windows (GDI), so names in any language show. Made for the screen's height and scaled by the shader.
  It is two lists wide: the left half is the menu as it shows, the right half has every row drawn as the picked row
  (and the back button lit), which live.ini lays over the left half where the keys or the mouse are.
- `menu0.dds`: the list of characters, one row each, when there are two or more. Two halves the same way.
- `menu.dds`: the two footers with the key hints, then a strip with the up and down arrows, the same arrows lit, the
  check mark, the check mark for the picked row and the scroll bar's round ends (`Layout::arrow_u`, `chk_u`, `cap_u`).
  In Zenless Zone Zero two more strips follow: the list's top corners and its bottom corners. Last, while a controller may work
  the menu, the same three footers with its buttons (`pad_feet_v`, drawn by live/menu/pad.rs in the shapes of `ui/padGlyphs.ts`).
- `menu.json`: a hash per picture, so only pictures whose names or previews changed are made again.

The menu's own words ("No skin", "Characters", the key hints, the key list's notes) are in the app's language: the window
saves them in the setting `menu.words` (`screens/ingame/menuWords.ts`), and without it they are English. After the
language changes, a game's pictures follow at its next scan, every game's at the next start.

Sections added to live.ini: `[Present]` runs `CommandListMenuFrame` while `$open` is 1, which works out the window size
(the same fallbacks as the ZZMI core's text printer), which row the mouse is over, and draws about a dozen rectangles
through `[CustomShaderMenuQuad]`. Showing a row sets `$g<group>`, the number the gates read, so no tap from the app is
needed.

A list longer than eight rows (`$rows > $vis`) gets a scroll bar along its right side and arrows on its edges. The
bar is a track the length of the list less `Layout::bar_in` at each end, and a thumb `track * $vis / $rows` long (at
least 28 px) whose top is `($top / ($rows - $vis))` of the way down the free part (`$th`, `$ty`, worked out in
`CommandListMenuPointer`). Both are flat rectangles (`$qflat = 1` with the colour in `$qr`, `$qg`, `$qb`); looks with
round ends add half a pill from `menu.dds` at each end. On such a list the rows' art ends `Layout::room` further from
the right so the bar never sits on a pill or a plate, and the check moves in with it (`$cx`). An up arrow straddles the
list's top edge while `$top > 0` and a down arrow its bottom edge while `$top + $vis < $rows`, centred, mostly over the
first and last row in view and 6 px into the header and the footer. 3DMigoto can't read the mouse wheel, so the bar
and the arrows scroll by clicks: an arrow (zones 4 and 5) or the track above or below the thumb (zones 6 and 7) pages
the list by seven rows with the same `CommandListMenuPageUp` and `PageDown` the footer's scroll buttons used to run.
The thumb itself is no zone, and the footer no longer has scroll buttons, so the key hints get its whole width. Keys
and a controller still move the picked row, and the list follows it.

Each game's menu is drawn after its own menus (`Look`, picked from the game id; every size goes through `Layout` so the
pictures and live.ini agree). All of it is shapes drawn in code and Windows fonts: Bahnschrift's widths for the games
with condensed or DIN-like type, Segoe UI for the rest, and Segoe UI for any name the chosen font has no letters for.

- Zenless Zone Zero: a grey frame with a black outline round a black well with a dot matrix. The header holds one
  black capsule as wide as the rows' pills (`zzz_bar`) with the well's dot matrix over it: the back button or an
  orange slanted tag, the name in bold italic condensed capitals, and a right end that is orange with black stripes
  behind a leaning edge. Rows are grey pills with round pictures; the picked one turns orange with black text, a hard
  shadow and stripes that run over its right end, round end included. The check is an orange disc (black on the picked row), key hints are white capsules. The accent is
  the game's orange (`#ff7a1c`, the same as its theme's default); it was lime until 2026-11-16. The gap between two
  pills, above the first, under the last and at their sides is the same 6 px: a pill sits 3 inside its row, and the
  header's last 3 px and the footer's first 3 px are drawn as the list's own background (`Layout::gut`). The well's
  corners are round like the game's own insets (`Layout::round`, 22 px; 12 px on a key sheet). The rows scroll
  under them, so the corners are two more strips at the end of `menu.dds` (`well_corners`) that live.ini lays over
  the first and the last row in view, after the footer. The scroll bar is 8 px wide with round ends: an orange thumb
  on a grey track, 6 px from the frame like the pills, and the pills end 14 px sooner to keep 6 px from it. Its top
  and bottom line up with the first and last pill. The arrows are black capsules with a grey rim, orange under the
  mouse.
- Genshin Impact: see-through navy with a thin gold border, gems on its corners, a four-point star and a gold rule with
  diamond ends. The picked row is a cream pill with dark text and the picture in a dark round cap at its left end. A
  thin gold bar with round ends on a faint gold track, inside the gold border; navy arrow pills with a gold line, cream
  under the mouse.
- Honkai: Star Rail: smoked glass with faint stars and the top right corner cut round. Rows are cells with that cut;
  the picked one is a pale plate with a line set inside it and an orange mark. Gold check, pale key pills. A thin pale
  bar with round ends on a faint white track; glass arrow pills, pale under the mouse.
- Wuthering Waves: see-through black with 3 px corners, faint nested curves and a gold hairline with diamond ends. The
  picked row turns white with a small gold diamond; the check is a gold diamond. A 3 px square bar, muted gold on a
  faint white track; black arrow tabs with a white line, white under the mouse.
- Honkai Impact 3rd: deep blue with cut corners and a cyan edge, slanted cyan ticks. The picked row is a cyan to blue
  plate with a yellow tag. A square cyan bar on a faint cyan track; arrow tabs with cut corners, filled cyan under the
  mouse.
- Arknights: Endfield: a charcoal header with a yellow edge, a ruler and a crosshair over a light grey sheet. The picked
  row is signal yellow with stripes down its left and corner brackets. A square black bar on a faint black track;
  black arrow capsules with a yellow chevron, yellow under the mouse.
- Community games: plain dark panels, the picked row a soft box with a violet edge. A grey bar with round ends; arrow
  tabs violet under the mouse.

Pages: one per character (by name) with its skins, and with two or more characters one more that lists the characters.
Up and down move, right (or A) shows the row, a click on a row shows it (hold Alt for the cursor). Left, or a click on a
character's header, goes to the list of characters with the cursor on the one that was open; right or a click there
opens a character. Enter does the same as right but isn't in the hints, since games open their chat on Enter.

Profiles (since 2026-12-21): with two or more profiles the list of characters ends with a Profiles row (also with
one character, so the list is there then too), which opens the game's profiles in the app's order with the check on
the one in use, as on the Profiles tab of the window over the game (`menuprofiles.dds`: each profile's own picture, a
skin of its character icon, or its initials on its colour; "Default" gets the layers glyph). Its footer reads choose,
switch, characters, close. Showing a profile that isn't in use sets `$prof` (the check), `$pp` (the profile) and counts
up `$pn`, and runs `CommandListMenuProfilePicks`, which sets every live group's `$g` to what that profile shows, so its
skins change in that frame. `$pn` and `$pp` are saved; when the game saves them (within a second), the
watcher's `follow_game` sees a count it hasn't acted on (`Store.prof_asked`) and switches to that profile with
`profiles::activate`, as the app's own Profiles page does: mods that aren't live turn on and off (F10 for those), and of
the skins the switch would key in only the ones the game shows wrong are sent (`profile_from_game`). A count saved
while the game was closed is old news (`load_synced`). `$prof` isn't saved: live.ini's `global $prof = <id>` is the
profile in use at each load, and a switch in the app (any way: Profiles page, hotkey, the window's tab) writes it again
and, with the game running, keys it in as group 1023 (`menu::PROFILE_MARK`, `profile_switched`). The `$prof` line and
the picks section change without asking for a reload (`menu::steady`). A profile added, removed, renamed or moved
reaches the page when live.ini and the pictures are next written (a switch, a pick, a scan, the game's start) and the
game loads them. A profile whose id is 1024 or more isn't keyed in (its check follows at the next load).

Those are the keys a menu starts with. Every one is the player's to change (Tools, Switch skins in game, Menu keys):
`live::MENU_BINDS` lists what a key can do (open with a controller, up, down, show, back, close, show the key list),
each with up to four 3DMigoto bindings, keyboard or controller (`MenuSettings::binds`, saved per game in
`<game>.liveMenuBinds`, only the things that differ). `live::set_menu` writes each binding one way
(`keys::clean_binding`) and refuses a key that already does something else in the menu, the menu key included, and
F10. A thing may have no key. live.ini gets two keys to a `[Key...]` section, the way a keyboard key and a
controller's button always shared one, and further keys a section of their own (`KeyMenuShow2`). The hints in the
footer name each thing's first keyboard key, or the controller's button (one on its face before the D-pad) while the menu was last
worked with a controller: `$pad` in live.ini, 1 after any of its buttons, 0 again after a key or a move of the mouse. PlayStation's
buttons when the window saw such a controller last (setting `menu.pad`, `screens/ingame/menuPad.ts`), else Xbox's; pictures follow at the
next scan. 3DMigoto reads controllers through XInput only, so a PlayStation controller works this menu only through Steam Input,
DS4Windows or the like. With "Use a controller in the menu" off, the controller's bindings are left out. The controller's buttons that open the menu also open the window over the game
(`overlay::watch_pad`, `devtools::pad_down`). In that window a keyboard key bound to up, down, show, back or close
does the same there (`ingame/data.ts` `boundAction`); arrow keys and Enter always keep what they do in a window,
and a controller moves in it as in the rest of the app (`lib/gamepad.ts`), whatever the bindings say. Under "Use a
controller in the menu" a picture of a controller shows what opens, moves, picks and closes, by the player's own Menu keys
(`MenuKeyFields.tsx` `padUses`, `ui/PadMap.tsx`). While a controller is in use the window shows its buttons on the tabs, the
search and Close, and along the bottom in the keys' place; what has no button (Details, With others) is left out there.

How gachamod knows who is on screen, for players:

- The game draws every character from a model of their own, and the mod loader can recognise a model by a number.
- gachamod knows those numbers for the characters of each game, from the mods on GameBanana, and asks the loader to note
  when one of them is drawn. That changes nothing in the picture.
- So a character counts as on screen when their own model was drawn a moment ago, with a mod or without one.
- Many characters have more than one model: one for menus and story scenes, one for a transformation, simpler ones for far
  away. Since 26 December 2026 gachamod asks for every part of every model it knows; before, for three parts of each outfit,
  which were often all of the same model.
- Until 22 December 2026 only characters with a mod could be seen, because only the mod's own files did the noting.
- A mod can also touch things that aren't its character's: a plain square the game uses for posters and screens, a health
  bar, a shadow several characters share. Those don't count any more, nor do a character's weapons, pets and what their
  skills leave behind: a bear or a turret stays there after another character is switched in.
- Someone brand new, whose model gachamod doesn't know yet, is seen through their mod: two parts nobody else has must show
  at the same time.
- Someone counts after about a fifth of a second and stops counting half a second after they leave.
- Characters in the team who aren't in the picture don't count: the game doesn't draw them.
- gachamod asks while its menu is open, and gets the answer in about a second.
- Silver Palace and Neverness are asked in another way: the program that switches their mods says whom the player plays.

The first scan after an update of gachamod takes the lines that no longer count out of the live mods' inis, with a copy in
gachamod's own backups folder. With the game open it waits (`regate`, `same_but_tells`).

`live/who.rs` has the numbers (`data/characters/model-hashes.json`, built by `work/build/mod-corpus/modelhashes.py` from every
mod's inis; `became` follows the hashes game updates changed). A section of a mod marks its character only with a hash
that is theirs alone (`Count::Sure`); unknown ones go through `[CommandListNear<group>]`, which wants two different ones
in a frame; a plain shape's index list (computed, `plain`), shared hashes and another character's never mark. Before,
8 % of the corpus's Zenless mods and 36 % of the Genshin ones also marked from a hash that isn't only theirs.
`menu::watch_sections` watches each character's index buffers itself: with a page they run `Seen<group>`, without one they
note the time, and the numbers of up to eight of them are saved in `$w1` to `$w8` while the app asks (`LiveInfo.others`).

What `modelhashes.py` puts into the file: `own`, every hash only one character has; `look`, the parts of their bodies, which are
watched; `apart`, theirs but drawn without them too (weapons, pets, skills), which never mark (`Table::says_nothing`) and still
count as theirs for everything else (`Table::owns`). What a part is comes from what mods call it and the folder it is in, and from
the model importers' lists. Parts that only one or two mods have (most models for far away) are taken when the mod puts the same
mesh there as on a part that is surely the character's, or calls it by their name. A mod for everybody (a damage meter, a colour
changer) that lists a model says nothing about whose it is: until 2026-12-26 that made the bodies of 22 characters in Wuthering
Waves "shared". Ten of them were watched only by the loader's step for moving faces, nine by a weapon or another loose piece, and
Danjin, Mortefi and Taoqi by nothing that ever matched. `--models` and `--check` print what is covered.

What the loaders look at while the game draws, in every pass and for every target (a menu's portrait as well as the world):
index buffers and the first three vertex buffers in Zenless, Genshin, Star Rail and Honkai Impact 3rd; only the first vertex buffer
in Wuthering Waves, so an index buffer's or a texture's hash there never matches; only index buffers in Endfield.
Endfield keeps many meshes in one buffer and its loader (XXMI 0.8.5 and newer, `track_region_hashes`) looks for a part by the
number of indices first, so a section without `match_index_count` is never looked at: the watching sections carry it
(`Look::counts`, from `counts` in data/fixes/ef.json). Our sections have no `match_first_index`: a mod's own section for a piece,
one that skips the draw, and ours for the whole buffer all run. Turning mods off in the loader (F6) turns this off too.

Where it works, by what mods and their pages say about each game's models (the corpus, 2026-12-26):

| | the world, fights | menus, character and team pages | story scenes the game draws live | far away |
|---|---|---|---|---|
| Zenless Zone Zero | yes | yes, the same models | yes for the usual model and Ellen's as a student; pages say Belle and Nangong Yu have others that no mod has | since 2026-12-26 for the 34 characters whose far models are known, of 67 |
| Genshin Impact | yes, also in transformations | yes, the same models | yes; Ineffa, Anastasya and Danica have models of their own in the story that no mod has | the same model, one other known |
| Honkai: Star Rail | yes, also as SAM and Khaslana | yes | yes, the same models as far as mods show | two others known |
| Wuthering Waves | yes; before 2026-12-26 not by the body for 22 of 60 | yes; six have a model in one piece for it, all watched | yes, those same models | the importer keeps the near model |
| Endfield | since 2026-12-26 without a mod of theirs | yes | yes, as far as mods show | since 2026-12-26 |
| Honkai Impact 3rd, Punishing: Gray Raven | only the 19 and 5 characters mods exist for | the same | the same | not known |

A scene that is a video has no models in it. A character whose model nobody knows is seen through their mod, if they have one.
The real loaders were run with a live.ini and buffers that have these hashes, drawn in software, without a game: every kind of
target, a mod that takes the draw over, seven characters without a mod at once, near and far. What only a game can show is which
model it draws in a given scene.

`live.onScreenLog` (`onscreen on` in the console) notes who the game says is there each time it changes, also those without a
mod that switches: play through a scene with it and compare.

Which character is on screen: a gated TextureOverride that draws the character's model starts with
`run = CommandList\gachamod\live\Seen<group>`, which sets the frame's flag `$s<group>`; `[Present]` reads it and
clears it with `post`. A section counts as the model when it binds or draws a buffer or matches part of an index
buffer (`ib`, `vb0` and up, `draw`, `drawindexed`, `handling`, `match_first_index`, `match_index_count`;
`live::mesh`). One that only swaps a texture doesn't, since a texture can also show in the game's menus or on another
character (`keys::draw_sections` follows the same rule). A mod with no model section at all (a recolour) still marks
from its textures, or it could never be seen; a texture-only ini in a mod whose model sits in another ini doesn't.
Until 2026-11-17 every gated TextureOverride set the flag. A live skin's keys also get `&& $\gachamod\live\open == 0`,
so arrow keys in the menu don't flip its toggles. Mods gated by an older version get both on the next scan.

From those flags live.ini keeps one value per group, `$v<group>` (0 or 1): the character is on screen, and `$ls`, the
group that came on screen last. The app reads copies of them, `$o<group>` and `$last`, which are saved. They follow only
while the app asks (`live::ask_who_is_on`: the menu asks as it opens and every 10 s while it shows, each question holds
for 15) and once a minute otherwise, so swapping characters while playing costs no save. `$told` counts the questions:
`LiveInfo.on_screen_sure` is true once the game saved a higher count than when the app asked. Until then the Keys tab's
first heading says from when the answer is ("On screen at 14:31", `on_screen_at`, `hereBefore`). The rest of this section says
`$o` for what is `$v` in the game since 2026-12-22. It is
declared in `[Constants]` and kept by `[CommandListOnScreen]`, run from `[Present]` whether the drawn menu is on or not.
`$o<group>` turns on once the flag has been on for `menu::HOLD_ON` frames in a row (12: a fifth of a second at 60 fps)
and off once it has been off for `menu::HOLD` (30: half a second at 60 fps, a second at 30), counted in `$h<group>`;
a frame that agrees again starts the count over. So a character who blinks out of view for a moment changes nothing,
and one switched in shows up quickly. Until 2026-11-17 both ways waited 30 frames. `$o` is saved, and a change makes
the game write d3dx_user.ini again, but the loader writes at most once per `settings_auto_save_interval` however
many values changed (`SavePersistentSettings` runs from `RunFrameActions` only when that much time passed since the
last try), so quick swaps cost no more than one write a second. Per frame it costs one comparison and one assignment
per group, and a few more lines on the frames where a flag disagrees. No draws.

When `$o<group>` turns on, `$last` (saved, never cleared) takes the group's number: the character that came on screen
last. `[Constants]` ends with `post $o<group> = 0` for every group, which runs after the loader read d3dx_user.ini
(the `post` part of `[Constants]` runs after the saved values load, and a change it makes counts as one to save). So
the values the last run saved, or the ones from before an F10, are written over with 0 at the next save, and only
characters drawn since come back on. Before 2026-11-17 a character on screen when the game closed stayed "on screen"
at the next start until 30 frames passed and the game saved.

The game writes a new value within a second or two only while `settings_auto_save_interval` is 1 (`live::loader_settings`);
with the loader's own 60 it can be a minute late. The app reads it in `live::info` with one read of
the file (`LiveInfo.on_screen`: the groups whose `$o` is 1, the one in `$last` first and the rest in the order of the
groups; `LiveInfo.last_seen`: `$last`), and only while the game runs, since the values left from the last run say
nothing. The window over the game asks for `live_info` each time it opens, puts those characters first, tags them
"On screen" and opens on the first. With nobody on screen (a menu or a loading screen in the game) it opens on the
character seen last, without the tag. A swap made just before the menu opened reaches d3dx_user.ini a moment later:
the watcher calls `live::on_screen_moved` on every save, and when who is on screen changed, `overlay::on_screen_changed`
sends `overlay-here` to the menu window if it shows for that game. The menu reads `live_info` again and follows the
new answer until the player moves in it (the focus left the tile the menu focused, a character was picked, a mod's
details opened or the search has the focus); after that the list stays put. Before 2026-11-17 the menu took the
first answer after opening and kept it. Since 2026-11-18 one case moves it anyway: a character swap in the game. The
menu remembers the last character the game was sure of (alone on screen, or seen last when the menu opened with
nobody on screen). An answer with exactly one character on screen, a different one, sends the menu to that character
and the focus onto their skin, even after the player moved in it. It doesn't while a pick is on its way, a mod's
details are open or a search is typed. Two or more on screen (a party screen, the moment of a swap) is never sure, and
an answer that names the same character again moves nothing, so a player who went to look at someone else stays
there until the game really swaps. `follow_game` doesn't look at `$o`, so these saves don't make the app's
windows reload their lists. They don't read back as picks either: no pick is counted in them (`$pick`).

Opening the menu (`CommandListMenuToggle`) first copies the `$o` values into `$m<group>` (`CommandListMenuFreeze`), and
that set stays until the menu opens again, so rows don't move while it shows, also after going into a character and
back. `$seen` counts them. One character on screen opens that character's skins. Two or more open the list of
characters with the keys on the first of them. None opens the character seen last (`$here`), as before.

On the list of characters the ones on screen come first, in the list's usual order, each with the check, then
everyone else in the usual order. Freeze gives each group its place on the list, `$p<group>`; `CommandListMenuWho`
turns a place (`$at`) back into a page (`$who`) with one `if` per group. The rows, `$sel`, `$top`, `$hover`, the
scroll bar and the arrows all count places, so keys, the controller, the mouse and the bar work as on any page: Show
and a click open `$who` of the picked place, and going back from a character puts the keys on its place. The list's
picture keeps its usual order. While characters on screen are listed, live.ini draws the rows in view one quad each,
from their character's row in `menu0.dds`, instead of one quad for the whole strip: about eight lookups a frame of
one `if` per group, only while the list shows and only when someone was on screen as the menu opened. In Zenless Zone
Zero the list's picture starts its dot matrix again on each row so rows line up wherever they land. With nobody on
screen the list is drawn and marked as before, the check on `$here`.

Checked without a game: the shader compiles with fxc for vs_5_0 and ps_5_0, the generated sections balance their ifs and
only run lists that exist (tests in `menu.rs`), and the .dds reads back. `GACHAMOD_MENU_PNG=<folder> cargo test -p gacha-core
mock_picture` writes a picture of each look's menu (`menu-<look>.png`: skins, characters, the back button lit, a key
sheet) and the generated sections there; `GACHAMOD_MENU_THUMB=<picture>` puts a preview on every row.

Still to check in a game for the looks: the see-through panels (Genshin, Star Rail, Wuthering Waves, Honkai Impact 3rd)
over bright scenes, and how the pictures read at 1440 and 2160. For the scroll bar and the arrows, on a character with
more than eight skins: the thumb's length and place follow the list as it scrolls by keys and by clicks, its round
ends meet the flat middle with no seam or gap at 1440 and at a window smaller than the screen, the decimal colours in
`$qr`, `$qg`, `$qb` come out as the look's colours, a click on each arrow and on the track above and below the thumb
pages the list (with Alt held for the cursor), a click on the thumb picks nothing, and the arrows don't cover a
skin's name or the footer's hints.

### Games that run as administrator

Zenless Zone Zero runs as administrator. Windows then drops every key an app that isn't one presses for the game
(`SendInput`), and never passes that app a hotkey pressed in the game. Seen in ZZZ on 2026-11-14: gachamod's F7 opened
its window while gachamod was in front and did nothing while the game was, and its F10 never reloaded the game.

- `devtools::keys_blocked` is true while the game runs as administrator and gachamod doesn't. The reload watcher then
  doesn't press F10. `devtools::f10_note` says "Press F10 in the game to load changes" once per game per run of the
  app, the first time a change waits for it; a reload asked for by hand still fails with the longer reason.
- A pick that can't be keyed in (the game runs as administrator, or wouldn't come to the front) waits in live.ini
  (`live::defer`, `Store.waiting` and `Store.ask`). `[CommandListGachamodAsked]`, run from `[Present]`, sets those
  groups once, on the first frame after a load, and stores the request's number in `$asked`, a saved value. Without it
  F10 did nothing for an app pick: the game's saved value wins over live.ini's default at a load, so the app's pick was
  lost, and when the game saved, the app read the old skin back. That is the "couldn't take a skin off" report of
  2026-11-14 (gachamod not an administrator, the game one, picks made in the app and in the game's menu).
- Until the game has saved `asked` equal to the request's number, what it saves for the waiting groups is older than the
  app's pick and isn't read back. A tap that does reach the game takes its group out of the request
  (`live::delivered`). With the game closed, waiting picks go into d3dx_user.ini, unless the game took them before it
  closed (then its saved values are the newer ones).
- A pick stays in the send queue until its tap is done, and those groups aren't read back meanwhile. Taps go one at a
  time (`TAPPING`), the drawn menu's toggle included, since two at once would key in a mix of both numbers.
- The game closed without a save since the app's last tap: the app's picks are newer, so they go into d3dx_user.ini
  rather than being read back from it.
- A group made while the game runs asks for its pick the same way, since its number may be one a removed group used
  and the game may still have that group's pick saved.
- A change to the `global persist $gN` defaults alone (a pick read back from the game) needs no reload, so a scan
  after an in-game pick doesn't press F10.
- live.ini binds the menu key in the game when gachamod can't hear it, which depends on whether gachamod runs as
  administrator in this run. `live::on_start` writes live.ini again when the app starts, and `note_elevation` does when
  the game starts, so switching gachamod between administrator and not doesn't leave F7 doing nothing.
- The app notes whether each game ran as administrator (`<game>.elevated`, `live::note_elevation`, when the game starts).
  While that is set and gachamod isn't an administrator, live.ini binds the menu key itself, whatever the setting, so the
  key opens the menu the game draws. `LiveInfo.blocked` puts a notice in the panel with "Restart as administrator"
  (`devtools::restart_elevated`: ShellExecute `runas`, and the new copy waits for the old one to quit).
- Under `npm run app` that button ends the dev run. Start the terminal as administrator and run `npm run app` from it.

### The key list

`crates/gacha-core/src/keylist.rs`, `src/lib/api/keylist.ts`. While playing, one key (F8 by default) shows each mod's
toggle keys: the key, what it changes ("Jacket"), and a note for keys that are held or cycle through more than two
options. It rides on the skin menu, so it needs a game with live characters (`KeyList.available`).

In the Keys tab every key is a button (`KeyChip`, the same one the key editor uses): click it, or press Enter or A on
it, then press the new keys. That writes the mod's ini through `keys::rebind`, with a backup and an Undo step. A line
under each mod's keys says "Click a key to rebind it"; the key editor and Menu keys carry the same line. Each row has
what a rebind needs (`KeyRow.ini`, `section`, `lines`). After a rebind, a key turned off or an Undo, the list reads
itself again (`onKeysChanged`) and the pictures of the drawn list are made again (`keylist::keys_changed`).

The rule (2026-12-22): a mod that is on can never be missing. "Mods on" lists every mod that is on, in two parts
(`ingame/keyParts.ts`): "On screen" has the characters the game shows now, and "Also on" the rest, in the order they
were played last. "On screen" is only there while the game's answer is fresh (`LiveInfo.on_screen_sure`: it saves at
least every 5 s, `live::SURE_SECS`); with an older answer it is one list. A search looks through both parts, also at
mods left out of the list, says when a mod that is on has no keys, and when only mods that are off match it says so
with a way to "All mods", which has every mod with keys, also with its folder off (`ModKeyList.loaded`). Who is on
screen follows the game while the menu is open, but not while the pointer is over the cards or a key is being recorded.
Before, the tab listed only the characters on screen, from an answer up to 60 s old that also stood still once the
search had the focus and two characters were on screen, so a mod that was on could be missing.

Keys that only work a mod's own menu are in no key list (`keylist::menu_helper`): a left click, a section whose
variables are all the menu's state ("mouse_clicked", "img_x"), and a key that needs the menu open and changes no part
of the mod. The key that opens the menu stays, and the key editor still shows them all.

Where it shows (`<game>.keyListStyle`):

| Setting | What shows | Where the key lives |
|---|---|---|
| `window` (default) | The Keys tab of gachamod's window over the game, every mod that is on | The app holds the key while the game runs (`keylist::window_keys`, `hotkeys.rs`) |
| `game` | Always the panel the game draws | A `[KeyGachamodKeys]` section in live.ini |

As with the skin menu, live.ini binds the key itself when the game runs as administrator and gachamod doesn't. The
window opens on its Keys tab through the event `overlay-open` with `{ game, tab: "keys" }` (`overlay::toggle_keys`), and
a press while the window shows closes it.

Settings, per game: `<game>.keyList` ("0" turns it off), `<game>.keyListKey`, `<game>.keyListOwnHelp` ("0" leaves out
mods with their own key help), and the player's pick per mod in `keyList.pick.<game>`. The key can't be the skin menu
key or a profile hotkey, and the skin menu key can't be changed to the key list key (`keylist::set`, `live::set_menu`).

Every mod with keys is listed. Mods with their own key help are listed too, with a line naming the key that shows it;
the player can leave them out, all of them (`own` off) or one by one. A mod counts as having its own help when a key
section's name names a help panel (`[KeyHelp]`, words like help, info, guide, hotkey, or ui, hud, menu as whole
words), when every variable such a section sets does (`$showinfo`), or when the mod loads a picture with such a name
(`ToggleGuide.dds`). The key that shows the mod's help is kept when found (`helpKey`).

Tools, Key list in game marks those mods "Has menu". Above the list, "Leave out mods with menus" turns `own` off and
puts mods listed by hand back to automatic, and "Leave out all" leaves out every listed mod, in one call (`keylist_choose_many`). Both have Undo,
and each mod's right-click menu has them too.

Until 2026-11-16 mods with their own help were left out by default, and the check was much wider: any variable with
such a word counted, and so did any picture with "toggle" in its name. Most Genshin mods clear a credits picture on
every key (`$creditinfo = 0` in each key section), so "info" matched and about half the mods with keys in a real
library went missing from the list. Names with "credit" in them never count now, a section that changes a part and
also clears a help or credits variable is a plain toggle, and the old setting `<game>.keyListOwn` isn't read any more.

What a key changes comes from `keys::entry_name`: the variable's name, or the section's when the variable is one from
a template (`$swapvar`, `$swapvarg`, `$swaptex2`) or the credits one. A key that sets more than three things is named
by its section ("Reset"), or by the first two and how many more.

Where the mod's GameBanana description names a key ("F6: Toggle jacket"), the lists say that instead, the drawn one
included (since 2026-12-21). The window reads the descriptions (`ingame/keyDesc.ts`, once a day per mod) and sends
the names to `keylist::set_names` (setting `keyList.names.<game>`, mod id -> "ini|section" -> name), which redraws the
changed sheets; `listed_rows` puts them on the rows. They are sent whenever the Keys tab or Settings > In game > Key
list reads a description, and when a game starts, for the live skins the drawn list shows (`installKeyNames`, one
page at a time with 0.4 s between pages not read in the last day). A sheet the game already loaded shows the new name
after its next load.

The panel the game draws (`live/menu.rs`, `key_list_sections`): one picture per listed live skin, `menuk<group>_<slot>.dds`,
with a header holding the mod's name, a row per key (at most 14, the last one "<n> more keys" when cut) and a footer
"F8 hide keys". `[Present]` runs `CommandListKeysFrame` while `$keys` is 1. For each live skin whose character is on
screen (`$o<group>`) and whose slot shows (`$g<group>`), it draws that picture in the top right corner, the next one
under it, so several characters on screen stack. When none was drawn it draws `menukeys.dds`, which says no character
on screen has mod keys, and under it the sheets of the skins that are on, the character seen last first, as many as
fit. With someone on screen the others aren't drawn: they would cover the game while playing. It uses the menu's window size, `CustomShaderMenuQuad` and `menu.hlsl`, and puts IniParams 86
to 89 back after. `menukeys.json` keeps a hash per picture, so only changed ones are made again. Only live skins can
show here: the game knows which character is on screen from their gates. With the key list off, or no live skin with
keys listed, none of these sections or files exist.

A click on a sheet's footer hides the list. With the skin menu's controller option on, Y in the drawn skin menu shows
or hides the key list too (`[KeyMenuKeys]`, `XB_Y`).

F8 is also 3DMigoto's frame analysis key, but only while hunting is on (`hunting = 1` or 2 in d3dx.ini), which players
normally have off.

### Checked in ZZZ on 2026-11-14

With gachamod and the game both running as administrator, the game borderless at 2560x1440 and 125% scaling:

- The drawn menu shows and is laid out right. It opens on the character on screen. Left shows the list of seven
  characters, Enter opens one, up, down and Enter pick a skin, and the outfit changes in the same moment.
- A pick from the app (`live::pick`), from the library's on and off (`set_enabled`) and from the menu window changes the
  skin through the key channel, also when the app's idea of what shows was behind.
- The app's F10 reloads the game, by hand (`dev_reload`) and by itself after a change while the game is in front.
- Still to check in a real game, since changes stopped bringing the game forward (devtools.rs `after_change`): a pick
  or toggle made in gachamod's window while the game runs leaves gachamod in front; going back to the game keys the
  held pick in within a second, without a reload; F10 pressed in gachamod's window (WebView2) reaches the shortcut and
  doesn't open the window's system menu; Reload in game in the title bar and View + X bring the game forward and
  reload; with "Reload the game after each change" on, the game comes forward after a toggle and after an install.
- F7 opens gachamod's window over the game, and the number 1 with no group closes and opens the drawn menu.
- Every character made all seven characters with mods live, turned on the two mods that were off, and the game reloaded.

Checked again later the same day, the game as administrator and gachamod not (keys pressed by a separate elevated
helper, the app's logic driven from a small program on the real library):

- An app pick while the keys can't reach the game: live.ini gets the request, F10 shows the picked skin.
- Then a pick in the game's menu, then F10 again: the game's pick stays, the old request doesn't come back. The app reads
  the game's pick back once the game saves `asked`.
- The loader saves d3dx_user.ini 5 to 15 seconds after a change made by a key (the drawn menu or the key channel), not
  after a reload. F10 a second after a pick in the game's menu keeps that pick.
- The drawn menu: right shows a skin and opens a character on the list, left goes to the list, a click with Alt held
  picks a row, F7 closes. The hints read "→ show" and "→ open".
- A pick keyed in by an administrator copy of the app changes the skin at once, with no note.
- Every Velina skin raises buffer sizes (`override_vertex_count`); after one F10 each skin, also ones not shown at that
  load, drew right on its first pick. That settles the buffer size change above.
- A mod whose ini had an `endif` with no `if` (Pearlescent Angel Velina, hair part) was left out of "every character"
  without a word. The gate now turns such an endif into a comment (the loader skips it anyway); the mod joined and
  shows right, hair included.
- Slips the loader forgives mean something else inside our `if` (`live/flow.rs`, from the loader's own source): an `else`
  or `else if` that lost its `if`, an `if` without its `endif`, a condition the loader can't read, so that its `else` and
  `endif` are left over. A published body had one and never drew while picked. Such a section's lines go as they are
  into a list of their own, `[CommandListGachamod_...]`, which the gate runs. `unwrap` needed no change for it. Files
  gated wrongly before get the list at the next scan. Left out of switching is only a `[Present]` in several pieces with
  an open `if`, since the loader joins the pieces.
- Not seen by this: a condition on another mod's variable (`$\Other\x`) when that mod isn't there.
- A download of a new character's mods joins "every character" at once (`live::settle` after an install), not at the
  next scan.

### Still to check

1. Both sticks pressed in open the menu, and the D-pad and A work in both menus.
2. Exclusive fullscreen with Over the game chosen: F7 opens the drawn menu. If nothing opens, Windows didn't report
   exclusive fullscreen, and Inside the game is the setting to use.
3. A mod toggle bound to an arrow key doesn't fire while the drawn menu is open (the mods here bind arrows only with
   Ctrl, Alt or Shift).
4. The other loaders. Their `check_foreground_window` may differ, and a game that doesn't run as administrator needs
   no administrator rights for gachamod. Help, Test the in-game menu checks it (docs/testing.md).
5. An F10 pressed before the game saved a request it took (no key pressed since): the request runs again at that load.
   It sets the same skin the app picked, so it only matters if the player picked another one in the game and pressed
   F10 within a few seconds.
6. The menu window over ZZZ: the game shows through at 85% and 70%, the cursor comes back where it was after a pick with
   Close after picking off, and the game keeps its own cursor after a pick that closes the menu.
7. The Browse and Downloads tabs over a game (checked in a browser with the demo data only): the list loads more as
   it scrolls, Install from a card and from a mod's page, the mod showing under My mods once it is installed, and a
   page handed to gachamod's own window (the Mods for adults button on an empty list) bringing that window forward.
8. The key list the game draws, in ZZZ: the sheets show in the top right corner at the right size, stack for two
   characters on screen, follow a skin picked in either menu, and "No mod keys" shows for a character without a sheet.
   IniParams put back after it don't disturb other mods. A key rebound in the Keys tab shows on its sheet after the
   game reloads.
9. F8 in exclusive fullscreen with Over the game chosen: the number 2 shows and hides the drawn key list.
10. Y in the drawn skin menu shows the key list, and doesn't also do something in the game that matters.
11. Who is on screen (`$o<group>`), in ZZZ: with the menu open d3dx_user.ini gets the new value about a second after a
    character comes on screen or leaves, and without it not more than once a minute. A character drawn
    only some frames (a cutscene, the party screen, a portrait) doesn't flip it on and off, and 12 frames on and 30
    off are right at the game's real frame rate. The window over the game, opened with two characters on screen, lists
    both first, the one switched in last at the top. Since 2026-11-17: F7 pressed right after a swap opens on the old
    character and moves to the new one about a second later while nothing was touched; `post $o<group> = 0` in
    `[Constants]` clears a character left from the last run at the first save after a start and after F10 (and the
    "Unrecognised persistent variable" overlay doesn't show for it); `$last` survives a restart; a skin whose ini
    only swaps textures next to a model ini no longer marks its character when the texture shows elsewhere (a menu,
    another character with the same texture), and the character on screen is still found for mods whose model
    sections use only `run = CommandList...` plus `match_first_index`.
12. The drawn menu with two characters on screen: it opens on the list with both first and checked, the keys on the
    first; the rows stay put while the game swaps characters under the open menu; the mouse and a click pick the row
    under them, Alt held; on a list longer than eight rows the bar and the arrows scroll the reordered rows with no
    seam between rows, and the per-row draws cost nothing noticeable.

13. The drawn Profiles page (exclusive fullscreen, two or more profiles): the list of characters ends with Profiles;
    it opens with the check on the profile in use; showing another changes the live skins at once, the app switches
    to that profile within a few seconds (its Profiles page shows it in use) and the check stays on it; a mod that
    isn't live changes after F10; the menu stays on the profiles across that F10; a switch made with a profile hotkey
    or in the app moves the check while the game runs.
14. The drawn key list names keys as the mod's GameBanana page does, for a mod whose page lists its keys.

Known limits: the game also sees the keys and buttons pressed in the drawn menu. A pick from the app or the menu window
brings the game forward first and takes most of a second. XXMI Launcher writes `check_foreground_window` into d3dx.ini at
launch (it was 1 in these runs), so the loader only reads keys while the game is in front.

## Sources

NRMM repo and issues (github.com/Aglglg/No-Reload-Mod-Manager), its GameBanana pages (tools 19862, 21978), SpectrumQT/XXMI-Libs-Package
(`DirectX11/input.cpp`, `IniHandler.cpp`, `CommandList.cpp`, `vkeys.h`), leotorrez/ZZMI-Package (`d3dx.ini`, `Core/ZZMI/help.ini`, `main.ini`),
the-sea-man/ZZZ-Mod-Hub (`src-tauri/src/services/ui_generator`), bo3b/3Dmigoto (`COPYING.txt`), `docs/research.md`.
