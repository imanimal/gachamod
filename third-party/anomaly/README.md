# Anomaly's "Mod Manager" plugin with gachamod's changes

`mod-manager-3.2.1-gachamod2.dll` is a changed build of the plugin "Mod Manager" from
[Anomaly](https://github.com/AnomalyNTE/Anomaly) 3.2.1 by AnomalyNTE. gachamod puts it into Neverness to Everness in place of
Anomaly's own one when the player turns on skin switching. It is a program of its own, and gachamod doesn't contain or link any
of it: Anomaly's core loads it inside the game.

This folder is not under gachamod's licence. It has Anomaly's: the GNU Affero General Public License 3.0, in `LICENSE`.
`inc/nlohmann/json.hpp` is JSON for Modern C++ 3.11.3 by Niels Lohmann, under the MIT licence.

- `plugins/ModManager` and `include`: the source, from tag `v3.2.1`, with the changes in it, each marked `gachamod:`. Of `include` only
  what the plugin uses.
- `gachamod.patch`: only the changes (2026-12-25).
- `tests`: checks for `on_screen_rules.hpp` that the compiler does, and a made-up game for `on_screen.hpp`. The first lines of each say how.
- `mod-manager-3.2.1-gachamod1.dll`: the build before, for the versions of gachamod that look for it. Its source is this folder in commit
  `0db844d`.
- `build.bat`: builds the file with the C++ build tools of Visual Studio 2022.

What is different:

- Every redraw writes a line `refresh=<result> ...` into Anomaly's log, with the reason when it didn't work.
- A character's own model is redrawn too when a mod goes on over it or comes off it, also with other objects in its package.
- One part that can't change (a component with an animation of its own, a material two slots share) no longer stops the rest.
- When all changes can't be drawn in one go, each character is tried alone.
- The plugin looks for changes every 0.3 seconds instead of every second.
- It tells gachamod which characters the game draws right now, over a page of memory only this Windows user's programs can open
  (`on_screen.hpp`, a file of its own). It only reads, and does nothing while nobody asks.

A changed build gets a new file name, since released versions of gachamod check the file by its SHA-256.
