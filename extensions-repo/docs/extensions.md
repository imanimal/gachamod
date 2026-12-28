# Extensions and themes

An extension is a small package of web files that runs inside gachamod, a mod manager for gacha games. An extension can
add a page of its own, a tab on every character's page, entries in the menus of mods and characters, and themes. With the
player's permission it can read their mods, turn them on and off, set their options, switch profiles, and offer mods from
GameBanana.

No build step, no libraries, no framework: plain HTML, CSS and JavaScript files.

## The rules that break most first tries

1. **Scripts go in their own `.js` file**, loaded with `<script src="page.js"></script>` at the end of the body. A script
   written inside the HTML, `onclick="..."` and other `on...=""` attributes, and scripts or styles from the web are
   blocked. Use `addEventListener`. `<style>` and `style=""` are fine.
2. **Nothing from the web loads by itself**: no CDN, no web fonts, no `fetch()`. Use `gachamod.fetch` with
   `permissions.net`. Pictures from `https://images.gamebanana.com` work in `<img>`.
3. **No `localStorage`, `sessionStorage`, cookies or IndexedDB**: they throw. Use `gachamod.storage`.
4. **No `alert`, `confirm` or `prompt`**: draw it in the page.
5. **Changes only work right after a click or a key press** in the page, within 5 seconds. Never on load, in a timer or in
   a `"context"` handler.
6. **Everything on `gachamod` returns a promise** and can fail: `await` it, and show `error.message` when it does.
7. **Put names into the page with `textContent`**, never with `innerHTML`. Mod names come from strangers.

## A full example

The character's mods as buttons: click one to wear it. Three files:

`extension.json`

```json
{
  "format": 1,
  "id": "quick-wear",
  "name": "Quick wear",
  "version": "1.0.0",
  "author": "you",
  "description": "A tab on each character's page: click a mod to wear it.",
  "characterTab": { "title": "Wear", "entry": "wear.html" },
  "permissions": { "library": true, "manage": ["mods"] }
}
```

`wear.html`

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <style>
    main { display: grid; gap: 8px; padding: 2px 2px 12px; }
    button { padding: 8px 12px; text-align: left; border: 1px solid var(--line-2); border-radius: var(--radius-sm); background: var(--surface-2); cursor: pointer; }
    button.on { background: var(--accent); color: var(--on-accent); }
    #say { margin: 0; color: var(--text-2); }
  </style>
</head>
<body>
  <main>
    <p id="say"></p>
    <div id="list"></div>
  </main>
  <script src="wear.js"></script>
</body>
</html>
```

`wear.js`

```js
const say = document.getElementById("say");
const list = document.getElementById("list");

async function draw() {
  const { character } = gachamod.context;
  const mods = await gachamod.mods({ character: character.name });
  say.textContent = mods.length ? "" : `No mods for ${character.name} yet.`;
  list.replaceChildren(...mods.map((mod) => {
    const button = document.createElement("button");
    button.textContent = mod.name;
    button.className = mod.enabled ? "on" : "";
    button.addEventListener("click", async () => {
      try {
        await gachamod.setMods([mod.id], !mod.enabled);
      } catch (error) {
        say.textContent = error.message;
      }
    });
    return button;
  }));
}

gachamod.ready.then(draw);      // the first time
gachamod.on("context", draw);   // another character or game
gachamod.on("mods", draw);      // mods changed, by this page, Undo or anything else
```

## extension.json

| Field | |
|---|---|
| `format` | `1` |
| `id` | Lower case letters, digits and dashes, 2 to 40 long |
| `name`, `author` | Up to 60 characters each |
| `version` | Like `1.0.0`. An update needs a higher one |
| `description` | Optional, up to 300 characters |
| `icon` | Optional: a `.svg`, `.png`, `.jpg` or `.webp` in the package |
| `homepage` | Optional: an `https://` link |
| `games` | Optional: only for these games, any of `gi` (Genshin Impact), `hsr` (Honkai: Star Rail), `zzz` (Zenless Zone Zero), `ww` (Wuthering Waves), `ef` (Arknights: Endfield), `hi3` (Honkai Impact 3rd), `sp` (Silver Palace), `nte` (Neverness to Everness). Leave it out for every game |
| `page` | `{ "title", "entry", "icon" }`: a page of its own, listed in the sidebar |
| `characterTab` | `{ "title", "entry" }`: a tab on every character's page |
| `menus` | Entries in menus, see below. Needs `"menu"` in `permissions.manage` |
| `themes` | Theme files, see below |
| `permissions` | What it may reach, see below. Ask only for what it uses |
| `needs` | Other apps it works with, see below |
| `app` | Optional: the oldest gachamod version it works with |

A package needs at least one of `page`, `characterTab`, `menus` and `themes`. `entry` is an `.html` file in the package. Titles
are up to 30 characters. `icon` of a page or a menu entry is one of: `star heart eye play list grid image folder file link
tag shirt sword gem crown trophy dice gift calendar clock bell flag leaf snow cloud music camera controller sparkle wand
palette sliders filter search edit check info warn help user characters mods layers swap power refresh puzzle`.

### Menus

```json
"menus": [
  { "id": "note", "title": "Write a note", "icon": "edit", "on": "mod", "entry": "note.html" },
  { "id": "team", "title": "Add to my team", "on": "character" }
]
```

- Up to 6. `on` is `"mod"` (a mod's right-click and More menus) or `"character"`. `title` is up to 40 characters.
- With `entry`, that page opens in a small panel. Without it, the extension's `page` opens.
- The page gets what it was opened on: `gachamod.context.menu` is the entry's `id`, `context.mods` the mods
  (`[{ id, name, character, enabled }]`, several when several were selected) and `context.character` the character.
- `gachamod.close()` closes the panel.

### Permissions

```json
"permissions": {
  "library": true,
  "manage": ["mods", "options", "profiles", "install", "menu"],
  "player": true,
  "net": ["https://api.example.com"],
  "files": ["%LOCALAPPDATA%\\Some App\\exports"]
}
```

| | Lets the page |
|---|---|
| `library` | read the mods and characters of the game on screen |
| `manage: "mods"` | turn mods on and off |
| `manage: "options"` | read and set a mod's toggles and options |
| `manage: "profiles"` | list profiles, switch to one, make one from the mods on now |
| `manage: "install"` | ask the player to add a mod from GameBanana |
| `manage: "menu"` | have `menus` |
| `player` | read the player's GameBanana name |
| `net` | call these addresses with `gachamod.fetch`, and show their pictures. https, or http on this PC (`http://127.0.0.1:47900`) |
| `files` | read these folders. Each starts with `%LOCALAPPDATA%`, `%APPDATA%`, `%USERPROFILE%`, `%PROGRAMDATA%`, `%PROGRAMFILES%`, `%PROGRAMFILES(X86)%` or `%PUBLIC%` |

The player sees each one in plain words before the extension runs and can take any of them away later. The call then
fails with a message that says so. An update that asks for more stays off until they say yes. An app in `needs` counts as
one too, with what it starts.

## What a page can call

`gachamod` is there before the page's scripts run.

### Where the page is

| | |
|---|---|
| `gachamod.ready` | A promise. Wait for it before using `gachamod.context` |
| `gachamod.context` | `{ extension: { id, name, version }, slot: "page" \| "characterTab" \| "menu", game: { id, name, short }, character: { name, owned } \| null, menu: string \| null, mods: [] }`. `character` is set on a character's tab and in menus, and `null` on the page |
| `gachamod.on("context", f)` | Another game or character. Not called the first time: use `ready` for that |
| `gachamod.on("mods", f)` | Mods, options or the profile in use changed, by this page, Undo or anything else: read again what the page shows |
| `gachamod.on("theme", f)` | The colours changed. Pages using the CSS variables need nothing |

`on` returns a function that stops listening.

### Reading

| Call | Needs | Gives |
|---|---|---|
| `mods()`, `mods({ character: "Belle" })` | `library` | `[{ id, name, character, enabled, tags, version, favorite, nsfw, installedAt, gamebanana, url, parent }]`. `id` is a string. `character` is a name or `null`. `gamebanana` is the page's number or `null`. `parent` is the id of the mod this one is an add-on to, or `null`. `installedAt` is in seconds |
| `characters()` | `library` | `[{ name, icon, mods, on, owned }]`. `icon` is a picture's address or `null`, `mods` and `on` are counts |
| `options(modId)` | `manage: "options"` | `[{ id, label, kind, value, values, names }]`. `kind` is `"switch"` (values `"0"` and `"1"`) or `"list"`. Values are strings. `names[value]` is a value's name when the mod has one. `[]` when the mod has none |
| `profiles()` | `manage: "profiles"` | `[{ id, name, active, mods }]`. `id` is a number, `mods` a count |
| `player()` | `player` | `{ name, title, uid }`, empty strings when unknown |

Everything is about the game on screen. Mods the player hides because they're for adults are never listed.

### Changing

Each works only right after a click or a key press in the page, needs its permission, and shows the player a message
with Undo that names the extension, so a page needs no message or Undo of its own. One call is one Undo: change several
things with one call where there is one. The app's own rules stay: turning a skin on turns off the character's other skin.

| Call | Needs | Gives |
|---|---|---|
| `setMods(ids, on)` | `manage: "mods"` | `{ changed: [{ id, name, enabled }], notes: [string] }`. `ids` is one id or a list of up to 50. `on` is `true` or `false`. Turn many on with one call, not one call each |
| `setOption(modId, optionId, value)` | `manage: "options"` | `{ id, was, value }`. `value` is one of the option's `values`. Fails while the game runs |
| `setOptions(modId, { [optionId]: value })` | `manage: "options"` | `[{ id, was, value }]`. Several options of one mod in one call: one Undo, and all of them or none |
| `useProfile(id)` | `manage: "profiles"` | `{ id, name, changed }`. `changed` counts the mods that moved |
| `saveProfile(name)` | `manage: "profiles"` | `{ id, name }`. A new profile from the mods on now, which becomes the one in use |
| `install({ page, file })` | `manage: "install"` | `{ queued: true }`, or `{ queued: false }` when the player said no. `page` is the mod's number on GameBanana, `file` the file's number on that page. Leave `file` out for the one gachamod would pick. gachamod shows its own window first |

### The rest

| Call | Needs | Gives |
|---|---|---|
| `storage.get(key)`, `.set(key, value)`, `.remove(key)`, `.all()` | | Data the extension saves, any JSON, 1 MB in all. `get` gives `null` for a key that isn't there |
| `toast(text, bad)` | | Shows a short message. `bad: true` for an error |
| `go({ view, character, search, tab, modId })` | | Opens a page of the app. Only right after a click. `view` is `home`, `library` (Mods), `browse`, `downloads`, `profiles` or `settings`: `go({ view: "library", character: "Furina" })`, `go({ view: "library", modId: mod.id })`, `go({ view: "browse", search: "hat" })` |
| `openUrl(url)` | | Opens an https link. A mod, tool, member, game or category of GameBanana opens in gachamod, everything else in the browser. Only right after a click |
| `close()` | | Closes the panel a menu entry opened |
| `fetch(url, { method, headers, body })` | `net` | `{ status, ok, contentType, body, text(), json() }`. `body` is text. `json()` and `text()` aren't promises. No redirects, no cookies, 8 MB at most |
| `readFile(path)`, `readJson(path)` | `files` | A file's text, or its JSON. 8 MB at most |
| `listDir(path)` | `files` | `[{ name, dir, size, modified }]` |
| `apps()`, `openApp(name)` | `needs` | `[{ name, url, required, installed, path, running, canOpen }]`, and starting one of them, only right after a click |

### When a call fails

The promise rejects with an `Error` whose `message` is a sentence the player can read:

| Message | Why |
|---|---|
| `Quick wear doesn't ask for "options" in permissions.manage` | The permission isn't in `extension.json` |
| `You took away the permission Quick wear needs for this. ...` | The player took it away |
| `setMods() works only right after someone clicks or presses a key in the page` | No click, or it was over 5 seconds ago |
| `Only a page on screen can change something` | The page is scrolled away or hidden |
| `Too many changes at once. Wait a second, then try again` | More than 4 changes in a second |
| `Too many calls at once. ...` | More than 300 calls in a second, or 200 waiting for an answer |
| `50 mods at a time is the most` | Split the list |
| `There's no mod "..." in this game's library` | The id is wrong, or from another game |
| `"7" isn't one of 0, 1` | Not one of the option's `values` |
| `Close the game first. It overwrites saved options when it closes` | `setOption` while the game runs |
| `gachamod is moving mod files right now. Try again when it's done` | An install is running |

## How it looks

The page starts transparent, with the app's font and colours, and the frame grows with its content: no scroll bar of its
own, no `100vh`, no fixed or sticky parts, no big outer padding. Use these variables and it fits every theme, light and
dark:

| | |
|---|---|
| Backgrounds | `--bg`, `--bg-2` (inputs), `--surface` (cards), `--surface-2` (buttons, chips), `--surface-3` (hovered), `--hover` |
| Lines | `--line` (hairline), `--line-2` (border) |
| Text | `--text`, `--text-2` (secondary), `--text-3` (faint) |
| Accent | `--accent` with `--on-accent` on it, `--accent-ink` (accent-coloured text), `--accent-soft` (picked background) |
| Meaning | `--ok`, `--warn`, `--bad` with `--on-bad` on it, `--info` |
| Shapes | `--radius` (cards), `--radius-sm` (buttons, fields), `--radius-xs` (tags), `--shadow` |
| Type | `--font`, `--font-display`, `--font-mono`, `--font-num` |
| Motion | `--dur`, `--dur-fast`, `--ease` |

Buttons, fields and lists have no look of their own: give them a background, a border and padding. `option` needs
`background: var(--surface); color: var(--text)`. A panel from a menu is about 520 px wide. Use real `<button>`s and
`<label>`s: a game controller moves between them.

## What no extension can do

Delete or uninstall mods, write or change files, run programs (but an app in `needs`, after a click), download from any address but a GameBanana page's own files,
change settings, read sign-ins or keys, use the AI helper, see or change other extensions, change another game than the
one on screen, change anything without a click or while its page isn't showing, run in the background, change how the app's
own pages look or work (but for themes), or show the pictures of installed mods.

## Themes

A theme file is the JSON that Settings, Custom themes, Export writes. List them in `themes`. Turning the package off takes
them away again.

```json
{ "format": 1, "id": "sakura-night", "name": "Sakura night", "version": "1.0.0", "author": "you", "themes": ["theme.json"] }
```

## Working with another app

A package can build on an app the player installs separately. Name it in `needs`:

```json
"needs": [{
  "name": "Companion",
  "url": "https://example.com/companion",
  "paths": ["%LOCALAPPDATA%\\Programs\\Companion\\Companion.exe"],
  "uninstallName": "Companion",
  "running": "http://127.0.0.1:47900/ping",
  "open": "companion://",
  "required": true
}],
"permissions": { "net": ["http://127.0.0.1:47900"] }
```

gachamod looks for it at `paths`, then by `uninstallName` in Windows' installed apps. While a required app is missing, the
page shows a note with a button to `url`. `running` is asked to tell whether the app runs, and its address has to be in
`permissions.net`. `open` is a link the app registered. The page then talks to the app with `fetch`, or reads files the
app writes.

`openApp("Companion")` starts `open`, or without one the first of `paths` that is there, when it's an `.exe`. The player reads
that link or file, and `url`, before the install. An update that changes `name`, `url`, `paths`, `uninstallName` or `open`
stays off until they say yes again.

## Making one

- **With a chatbot**: Extensions, Make one. Say what it should do. With the AI helper on, gachamod asks your chatbot and
  shows what came back. With any other chatbot, Copy instructions copies this guide and the answer format, and the answer
  goes back in with Paste, or as a .zip. A problem goes back with Fix this, and Change it changes the same extension later.
- **By hand**: make a folder with the files, then Extensions, More, Link a folder. gachamod uses the folder where it is, so
  saving a file and picking Reload pages from its menu shows the change. Script errors and refused calls show above the
  page.

A package is a folder, or a .zip of it, with `extension.json` at the top: 20 MB zipped, 64 MB and 2000 files unpacked, no
absolute paths or `..`.

## Sharing it

Extensions, More, Share a package zips the folder and opens the page where you send it in. People install it from
Extensions, which lists the packages in [gachamod-extensions](https://github.com/imanimal/gachamod-extensions) and any
other lists added in Settings, or from the file.

A list is an `index.json` on the web. Anyone can host one:

```json
{
  "format": 1,
  "name": "gachamod extensions",
  "submit": "https://github.com/imanimal/gachamod-extensions/issues/new?template=submit.yml",
  "packages": [{
    "id": "character-notes", "name": "Character notes", "version": "1.0.0", "kind": "extension",
    "author": "gachamod", "description": "...", "games": [], "icon": "https://.../icon.svg",
    "download": "https://.../character-notes-1.0.0.zip", "sha256": "...", "size": 4096, "updated": 1794000000,
    "permissions": { "library": true, "manage": [] }, "needs": []
  }]
}
```

gachamod refuses a download whose SHA-256 doesn't match, one with another id or version than its entry, and one that asks
for more than its entry said. Lists are cached for 6 hours. gachamod's own is built by `tools/build_index.py` in
gachamod-extensions from the folders under `packages/`.

## Safety

- Pages run in a sandboxed frame with an origin of their own and rules that block every network call but gachamod's. The
  page and gachamod talk over a private channel that only a page gachamod served for that extension can open, so another
  site in the frame can't use it.
- Each call is checked against the package's permissions in the window and again in Rust, against the package on disk and
  what the player said yes to. `fetch` follows no redirects. File reads resolve links and `..` first.
- What changes the library runs through the app's own code, one Undo step each. Nothing is downloaded before the player
  says yes in gachamod's window.
- gachamod's list reads every package before listing it. A file from somewhere else says "From a file", and gachamod shows
  what it asks for before it's installed.
- Removing or replacing a package moves it to the app's trash, so Undo works. Copies go after 14 days.
