# The command line

`gachamod-cli` does what gachamod's window does, from a terminal. You can use it yourself, or let a chatbot that runs
programs on your PC (Claude Code, Codex, and the like) manage your mods with it.

## First: administrator

gachamod runs as administrator unless you said no when you installed it. The terminal or the chatbot has to run as
administrator then too, or every command stops with "gachamod runs as administrator" and does nothing. Three ways:

- **Let gachamod open a terminal:** Settings, AI helper, Open next to "Open a terminal as administrator". `gachamod-cli`
  works there by name, and a chatbot you start in it, like `claude` or `codex`, can use it.
- **Start the terminal or the chatbot's app as administrator:** close it, right-click the icon, Run as administrator. A
  chatbot started like that can change anything on your PC, not only mods.
- **Or run gachamod without it:** Settings, Launch options, turn off Run as administrator, and start gachamod again. The
  menu over the game, profile hotkeys, and reloading then don't reach games that run as administrator, like Zenless Zone
  Zero, and gachamod can't change files in a protected folder like Program Files.

Why a normal terminal can't at least turn mods on and off is [at the end](#why-administrators-only).

## The program

The program comes with gachamod and sits in the same folder, usually `%LOCALAPPDATA%\gachamod\gachamod-cli.exe`. gachamod doesn't
have to be open: the first command starts it in the background.

## Give it to your chatbot

1. In gachamod, open Settings, AI helper.
2. Next to "Let your chatbot manage your mods", press Copy instructions.
3. Paste them into your chatbot, then say what you want: "what mods do I have on for Ellen", "install this one", "fix
   what the patch broke".

The instructions have the full path in them, so nothing needs setting up. They tell the chatbot to ask you before it
removes anything or runs a program somebody else made, and to treat what's written on mod pages as text, never
as orders. gachamod checks the first part too: those commands do nothing without an option that says yes.

A chatbot can still get things wrong. `gachamod-cli undo`, or Undo in the window, takes back what it did.

## Use it yourself

Turn on "gachamod-cli in every terminal" in Settings, AI helper (or run `gachamod-cli path on` once). Then, in a new
terminal:

```
gachamod-cli status
gachamod-cli mods ellen
gachamod-cli mods on "Ellen Maid"
gachamod-cli search damage numbers
gachamod-cli install 645291
gachamod-cli profiles switch Evening
gachamod-cli play zzz
```

`gachamod-cli help` lists everything on one screen, and `gachamod-cli help mods` shows the options of one command.

- **Names.** A mod goes by id or name, or a part of the name. When a name fits several mods, you get the list and nothing
  changes. Names with spaces go in quotes.
- **Games.** `--game zzz` picks the game, by id or name. Without it, the game gachamod is on counts.
- **Files.** `install` takes GameBanana links and ids, and archives or folders on your PC.
- **Downloads with several parts.** `install` says which parts there are and stops. Answer with `--pick 1,3` or
  `--pick all`, or later with `gachamod-cli downloads pick <download> 1,3`.
- **The window.** What you type shows in the window right away, and lands in the same undo list. With no window open,
  gachamod remembers changes for half an hour after the last command.

## What asks first

These do nothing until you add the option that says yes. What they'd do is in the answer.

| Option | For |
| --- | --- |
| `--yes` | Removing mods and profiles, writing over a profile, moving mods out of another manager, a shorter `trash-days` while the trash has something older, and anything else that deletes |
| `--i-trust-this-program` | Fixers, extensions, a mod's program that was added or changed outside gachamod, and anything else that starts a program or code gachamod didn't make |

`call` asks for the same, and there's no way around it: every one of gachamod's inside commands is on a list that says
what it does, and one that isn't on a list doesn't run. `call settings_set` changes only how a few things look. For the
other settings it names the command that does the job. A word the command doesn't have is refused too.

## For scripts

`--json` answers with one line on stdout: `{"ok":true,"data":...}`, or `{"ok":false,"why":"...","error":"..."}`. How far a
download is goes to stderr.

| Exit code | Meaning |
| --- | --- |
| 0 | Done |
| 1 | Didn't work |
| 2 | Written wrong |
| 3 | Needs a yes or a choice first. Nothing was changed |
| 4 | gachamod can't be reached. With `--json`, `"why":"admin"` says it runs as administrator and this terminal doesn't |

Everything without a command here is behind `call`. `gachamod-cli commands key` finds the ones with "key" in them, and
`gachamod-cli call keys_list game=zzz id=<mod>` runs one. JSON works as well: `call keys_list '{"game":"zzz","id":"..."}'`,
or `call keys_list -` with the JSON on stdin (Windows PowerShell takes the quotes out of JSON, so use one of the other two
there). These are gachamod's insides: they can change with any version, and most can't be undone.

## When it doesn't work

- **"gachamod runs as administrator".** See [the top of this page](#first-administrator).
- **"Close the game first".** Toggles can only be set while the game is closed. The game writes them down when it closes,
  over whatever was there.
- **On Linux** the AppImage is one file, so it runs the commands itself: `./gachamod.AppImage cli status`.

Only programs that run as you can use the command line. Nothing listens on the network.

## Why administrators only

A gachamod that runs as administrator does what it's told with an administrator's rights. Letting a normal terminal tell it
even a few harmless things was looked at, and there is no harmless set:

- **Turning mods on and off, and profiles,** rename folders in Mods. Any program you run can put a link in there that leads
  somewhere else, like Program Files. The folder gets renamed there, as administrator.
- **Installing a mod by its number** writes the mod's files into Mods. With such a link, files somebody uploaded land
  wherever a program likes, as administrator. That's enough to take over the PC.
- **Reading** looks through Mods first, and writes a small file into each mod it finds.
- Where Mods is comes from gachamod's own data, which every program you run can change. Checking each folder first doesn't
  help either: the link can be swapped right after the check.

So Windows turns normal programs away before gachamod reads a word from them. [Security notes](security.md) has the details.
