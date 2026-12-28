<img src="docs/brand/readme-banner.png" alt="gachamod, the mod manager for gacha games" width="100%">

# gachamod

The mod manager for gacha games. Grab skins off GameBanana and swap them mid-game. gachamod does all the setup, so you
don't need to know anything about modding.

- **Never modded before?** [Start here.](#get-started)
- **Already use a mod manager?** You can import everything in one click (maybe two).

**[Download for Windows](https://github.com/imanimal/gachamod/releases/latest/download/gachamod-setup.exe)** or see
[every release](https://github.com/imanimal/gachamod/releases)

Free, for Windows 10 and 11 (Linux soon). Runs on XXMI, which gets installed for you.

## By hand, or with gachamod

| | By hand | With gachamod |
| --- | --- | --- |
| Set up | Find the right loader, then find the Mods folder | Pick your game |
| Get a skin | Download, unzip, drag into the folder | Press Install |
| Change skins | Rename folders, press F10 | Press F7 and pick one |
| Toggles | Set them again every time you switch | Stay how you left them |
| Keys | Look them up on each mod's page | Press F8 and see all of them |
| A patch breaks a mod | Dig through GameBanana for a fix | See what broke, and fix what can be fixed |

## What it does

- **Install in one click.** Browse GameBanana right in the app. Press Install and the mod's on.
- **Swap skins mid-game.** Press F7 while you play, pick a skin, and your character's wearing it. I've tested
  it in Genshin, ZZZ, NTE and Silver Palace. It's on in the other XXMI games too, but I haven't tried those yet.
- **Your toggles stay put.** Set a mod up once, and everything's still like that next time you play.
- **Fix mods after patches.** See which mods a patch broke, and fix the ones that can be fixed.
- **Bring your mods over.** From JASM, XXMM, IMM and 28 more, in one click.
- **Swap your whole setup.** Save what you've got on as a profile, and switch with a hotkey.
- **Every key in one list.** Press F8 for every key of every mod you've got on. You can change them there, too.
- **Look at mods in 3D.** Turn them around before you put them on.
- **New characters show up by themselves.** The character list comes from GameBanana and updates every day.
- **More than one mod on a character.** Mods that don't clash can stay on together.
- **Shuffled skins.** Random skins every time you press Play, or once a day.
- **Drag mods where you want them.** Onto a character, an outfit or a profile.
- **Share your mods.** Send them to a friend as a ZIP or as folders, sorted the way their mod manager likes them (they don't
  need gachamod).
- **Get your space back.** Find duplicates and mods you never use.
- **Looks like your game.** Genshin, Star Rail, ZZZ, WuWa, Endfield, NTE and Silver Palace all have a theme that looks like the
  game's own menus.
- **Let a chatbot do it.** Claude Code, Codex, and other chatbots that run on your PC can manage your mods for you. So can
  you, from a terminal. [How that works.](docs/cli.md)

Works with a mouse, a keyboard or a controller, in English, 简体中文, 繁體中文, 日本語, 한국어, Español, Português and
Русский.

## Games

| Game | Loader | Swap mid-game | Fixes patches up to |
| --- | --- | --- | --- |
| Genshin Impact | XXMI | On | 7.2 |
| Honkai: Star Rail | XXMI | On | 3.4, some characters 4.6 |
| Zenless Zone Zero | XXMI | On | 3.4 |
| Wuthering Waves | XXMI | On | 3.8 |
| Arknights: Endfield | XXMI | On | 1.6, not tried in the game yet |
| Honkai Impact 3rd | XXMI | On | No fixes |
| Neverness to Everness | One of its own, which gachamod sets up | Asks the first time | No fixes |
| Silver Palace | None needed | Asks the first time | No fixes |
| Punishing: Gray Raven, Persona 5: The Phantom X, Girls' Frontline 2, Identity V, Stella Sora, Action Taimanin | Their own 3DMigoto loader | No | No fixes |

Swapping mid-game has been tested in Genshin, ZZZ, NTE and Silver Palace. It's on in Star Rail, WuWa, Endfield and HI3
too, but untested there. You can turn it off in Settings, In game. In Silver Palace and Neverness gachamod asks the first time you press Play.

## Get started

1. Run the installer.
2. Pick your game. No XXMI yet? gachamod installs that too.
3. Press Install on a mod, then Play.

New versions download in the background and install when you close gachamod. If you'd rather just hear about them, or not
at all, change that in Settings, About and updates.

## Moving from another manager

On the first start, gachamod finds your old manager and brings over your mods, your presets, and what you had on or off.
One click, and you can undo everything. Your old manager keeps working. Two exceptions: mods from Integrated Mod Manager
and No Reload Mod Manager move out of those for good. You can bring mods over later too, in Settings, Mods, Mods from
other managers. The managers gachamod knows are in [docs/managers.md](docs/managers.md).

## Is it safe?

- **The Windows warning.** The installer isn't signed. Click More info, then Run anyway. Updates after that are signed.
- **Antivirus.** Yours may flag d3d11.dll, the file XXMI loads mods with. Some malware gets into a game's graphics the same
  way.
- **What happens to my data?** Anonymous crash reports and which features you use get sent to me. You can turn both off in
  Settings, Feedback and privacy. I won't ever see what mods you have installed, unless you send me feedback about one.
- **Your files.** Removing a mod deletes the files, but gachamod remembers the name, your settings and the link, so you can
  download the mod again. Mods that aren't on GameBanana go to the Recycle Bin. If you'd rather keep removed mods, there's
  a setting for that, for as long as you like. Uninstalling gachamod leaves your mods where they are.
- **The rules.** Mods are *technically* against these games' rules, whichever manager you use. Players have used skins for
  years, though, and I don't know of any ban wave happening over them.

## Found an issue?

gachamod is huge, so I can't test all of it by myself. If something breaks, press ? at the top of the app, then Send feedback,
or [open an issue](https://github.com/imanimal/gachamod/issues), and I'll fix it as soon as I see it. Want to fix it yourself,
or have your chatbot do it? Send a pull request. [CONTRIBUTING.md](CONTRIBUTING.md) will tell your chatbot what to do.

## Build it yourself

You need Rust, Node 22.12 or newer, WebView2 and the MSVC build tools.

```
npm install
npm run app
```

The rest is in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Share gachamod all you want, as long as you don't change anything ([CC BY-ND 4.0](LICENSE)). Changes go in as pull
requests. gachamod isn't affiliated
with any game company. The people behind XXMI, 3DMigoto and the fix data are in the
[credits](docs/gamebanana/README.md#credits).

Everyone whose mods are in the pictures is in [docs/brand/credits.md](docs/brand/credits.md). If yours is in there and you
want it out, [open an issue](https://github.com/imanimal/gachamod/issues).

Help, I'm poor: [Ko-fi](https://ko-fi.com/aanimal)
