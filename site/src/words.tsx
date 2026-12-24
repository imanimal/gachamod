// The page's words. Titles and lines come from docs/brand/brand.md: change them there first.
import type { ReactNode } from "react";
import Out from "./Out";

export const REPO = "https://github.com/imanimal/gachamod";
export const DOWNLOAD = `${REPO}/releases/latest/download/gachamod-setup.exe`;
export const KOFI = "https://ko-fi.com/aanimal";

export const LABEL = "gachamod, a mod manager for Windows";
export const UNDER = "Grab skins off GameBanana and swap them mid-game. gachamod does all the setup, so you don't need to know anything about modding.";

/** By hand, and with gachamod: the page's main argument. */
export const COMPARE: { what: string; hand: string; here: string }[] = [
  { what: "Set up", hand: "Find the right loader, then find the Mods folder", here: "Pick your game" },
  { what: "Get a skin", hand: "Download, unzip, drag into the folder", here: "Press Install" },
  { what: "Change skins", hand: "Rename folders, press F10", here: "Press F7 and pick one" },
  { what: "Toggles", hand: "Set them again every time you switch", here: "Stay how you left them" },
  { what: "Keys", hand: "Look them up on each mod's page", here: "Press F8 and see all of them" },
  { what: "A patch breaks a mod", hand: "Dig through the comments for a fix", here: "See what broke, and fix what can be fixed" },
];

/** One feature card. `game`: the look it wears until a game is picked. `alt`: what its picture shows. `note`: the
 *  small print under the line. */
export interface CardWords { id: string; title: string; line: string; alt: string; game: string; note?: ReactNode }

export const BIG_CARDS: CardWords[] = [
  { id: "install", title: "Installing mods", line: "GameBanana is in the app. Press Install and the mod's on.",
    alt: "Mods from GameBanana in the app, one of them installing", game: "hsr" },
  { id: "swap", title: "Changing skins", line: "F7 opens a menu over the game. Pick a skin and your character's wearing it.",
    alt: "The menu over the game with one character's skins, one being picked", game: "gi",
    note: "On by default in Genshin and ZZZ. A setting in Star Rail, WuWa, Endfield and HI3." },
  { id: "fix", title: "After a patch", line: "Patches break mods. gachamod shows you which ones, and fixes the ones that can be fixed.",
    alt: "The list of broken mods, each with what's wrong and a button to fix it", game: "ww",
    note: "Covers patches up to ZZZ 3.3, WuWa 3.7, Star Rail 3.4 and Genshin 5.4." },
  { id: "move", title: "Switching managers", line: "gachamod finds your old manager and brings over your mods, your presets, and what you had on.",
    alt: "Mod managers found on this PC, each with a Bring in button", game: "zzz",
    note: <a href="#switching">See all 28 managers</a> },
];

export const SMALL_CARDS: CardWords[] = [
  { id: "toggles", title: "Toggles", line: "Set a mod up once, and everything's still like that next time you play.",
    alt: "A mod's options: a jacket switched on and a colour picked", game: "hsr" },
  { id: "profiles", title: "Profiles", line: "Save what you've got on, and switch between setups with a hotkey.",
    alt: "Two profiles with a hotkey each", game: "ef" },
  { id: "keys", title: "Keys", line: "F8 lists every key of every mod you've got on. You can change them there, too.",
    alt: "The key list over the game", game: "gi" },
  { id: "drag", title: "Drag and drop", line: "Drop a mod on a character, an outfit or a profile.",
    alt: "A mod being dragged onto a profile", game: "ww" },
];

export const PLAIN: { title: string; text: string }[] = [
  { title: "3D preview", text: "Turn a mod around before you put it on." },
  { title: "Storage", text: "Shows duplicates and mods you never use." },
  { title: "Undo", text: "Ctrl+Z takes back almost anything you did in the app." },
  { title: "Controller", text: "Works in the app and in the F7 menu." },
  { title: "Languages", text: "English, 简体中文, 繁體中文, 日本語, 한국어, Español, Português and Русский." },
];

/** Under those, in a line. */
export const CHIPS = ["Hide or blur adult mods", "Share your library as a file", "Shows which mods have updates"];

export const STEPS: { title: string; text: string }[] = [
  { title: "Run the installer", text: "Windows will warn you, because the installer isn't signed yet. Click More info, then Run anyway." },
  { title: "Pick your game", text: "No XXMI yet? gachamod installs that too." },
  { title: "Press Install on a mod, then Play", text: "Your game starts with the mod on." },
];

/** Under the app's window. */
export const THEME_LINE = "Genshin, Star Rail, ZZZ, WuWa and Endfield have themes that look like the game's own menus. Every other game gets gachamod's own theme.";

/** "Imported" in docs/managers.md, one per row there. The count is in brand.md and BIG_CARDS. */
export const MANAGERS = [
  "JASM and JASM+", "XX Mod Manager", "Integrated Mod Manager", "Integrated Mod Manager (uyujkk)", "No Reload Mod Manager",
  "GB Mod Manager", "FlairX Mod Manager", "Peaky Mod Manager", "ZZZ ModManager", "WZMM", "WuWa Mod Manager", "EFMI Mod Manager",
  "GMM", "Eous Modify", "GIMM", "HoyoModManagerGo", "SkinSelectImpact", "EMMM", "Fairy's Secret Folder", "Hestia",
  "d3dxSkinManage", "d3dxSkinManage-Plus", "ModDeck", "Mod 管家", "Nahida Desktop", "ACGCAG", "Simple ModSwapper",
  "Modmanager (Regalomalo)",
];

/** Managers whose mods move over instead of being copied. */
export const MOVES = ["Integrated Mod Manager", "No Reload Mod Manager"];

export const RISKS: { id: string; title: string; text: ReactNode }[] = [
  { id: "bans", title: "Mods and bans",
    text: "Mods are against the rules in all of these games. Players have used skins for years, though, and we don't know of a ban wave over them. Hide your UID when you post pictures. Genshin sometimes kicks people out over XXMI's d3d11.dll. That's a kick, not a ban, and gachamod warns you before you start." },
  { id: "installer", title: "Windows warns about the installer",
    text: "The installer isn't signed yet. Click More info, then Run anyway. Updates after that are signed." },
  { id: "antivirus", title: "Antivirus may delete d3d11.dll",
    text: <>That file is XXMI&apos;s loader, and XXMI needs it to get into the game&apos;s graphics. Some malware does that too, so Defender flags it now and then. <Out href="https://github.com/SpectrumQT/XXMI-Launcher">XXMI&apos;s GitHub page</Out> has more on&nbsp;that.</> },
  { id: "sends", title: "What gachamod sends",
    text: "Crash reports, and which features get used. All of that is anonymous, and you can turn both off in Settings. Your mods never get uploaded." },
];

export const FAQ: { id: string; q: string; a: ReactNode }[] = [
  { id: "faq-games", q: "Which games work?",
    a: "Genshin Impact, Honkai: Star Rail, Zenless Zone Zero, Wuthering Waves, Honkai Impact 3rd and Arknights: Endfield through XXMI. Punishing: Gray Raven, Identity V and a few others work too, just with their own loaders and without the in-game menu." },
  { id: "faq-xxmi", q: "Do I need XXMI?",
    a: "For most games, yes. gachamod installs XXMI for you, or uses the one you already have. Games with their own loader don't need XXMI." },
  { id: "faq-free", q: "Is gachamod free?",
    a: <>Yes. No ads, and nothing's locked. If you want to leave a tip, there&apos;s a <Out href={KOFI}>Ko-fi</Out>.</> },
  { id: "faq-updates", q: "How do updates work?",
    a: "New versions download in the background and install when you close gachamod. If you'd rather just hear about them, or not at all, you can change that." },
  { id: "faq-os", q: "Mac or Linux?",
    a: "Just Windows 10 and 11 for now." },
  { id: "faq-source", q: "Where's the source?",
    a: <>On <Out href={REPO}>GitHub</Out>. Share gachamod all you want, as long as you don&apos;t change anything (CC BY-ND 4.0).</> },
];
