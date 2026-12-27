# Silverium's runtime with gachamod's change

`SilveriumRuntime-2.1.0-gachamod2.asi` is a changed build of `SilveriumRuntime.asi` from
[Silverium](https://github.com/Three2001/Silverium---open-source) 2.1.0 by Three2001. gachamod puts it into Silver Palace in place of
Silverium's own one, under the same name, when the player turns on skin switching. gachamod doesn't contain or link any of it: the game
loads it through the Ultimate ASI Loader.

This folder is not under gachamod's licence. Silverium is in the public domain (CC0 1.0, in `LICENSE`), and so are the changes.
`minhook` is the part of MinHook 1.3.4 that it needs, by Tsuda Kageyu, under the BSD 2-Clause licence (in there). It also needs JSON for
Modern C++ 3.11.3, which is in `../anomaly/inc`.

- `SilveriumRuntime.cpp`: the source from commit `8f6b408da30ef242e4e17324e29ab1f7e3008c0f`, with the changes in it, each marked `gachamod:`.
- `gachamod.patch`: only the changes (2026-12-25). Nothing of Silverium's own is taken out.
- `build.bat`: builds the file with the C++ build tools of Visual Studio 2022, the same one each time.
- `SilveriumRuntime-2.1.0-gachamod1.asi`: the build before, for the gachamods that look for it. It answers `who` without `drawn`.

What is new: the pipe answers `{"cmd":"who"}` with what the player moves and the names of the models it wears:

```json
{"ok":true,"pid":1234,"class":"SPCharacter","object":"SPCharacter","meshes":["/Game/ArtRes/CharRes/Hero/Firtho/Default/Role/Meshes/Combat/SK_FirthoDefault_C_Body01"],
 "drawn":["/Game/ArtRes/CharRes/Hero/Firtho/Default/Role/Meshes/Combat/SK_FirthoDefault_C_Body01"]}
```

An empty `class` is nobody (a loading screen, a film), `"ok":false` is no answer. `drawn` is one model of each hero that is on screen, played
or not, the one with the most parts first. It is left out until the runtime knows where the renderer keeps that (two or three questions, a second
apart), and for good when it doesn't find it. The question only reads, on the thread of the pipe, with the guards the runtime has for its own
looks. No new hook, no call into the game, no waiting for the game's thread, nothing written there.

`SilveriumRuntime.log` gets a line `[Who] Ready ...` at the first answer, or `[Who] No answer: ...` with the reason, and the same for `drawn`:
`[Who] Drawn known in ...` or `[Who] Drawn not known: ...`, then once what a question takes, `[Who] Drawn takes ...`.

A changed build gets a new file name, since released versions of gachamod check the file by its SHA-256.
