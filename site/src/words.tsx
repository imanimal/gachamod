// The page's words. Titles and lines come from docs/brand/brand.md: change them there first.
import type { ReactNode } from "react";
import Out from "./Out";

export const REPO = "https://github.com/imanimal/gachamod";
export const DOWNLOAD = `${REPO}/releases/latest/download/gachamod-setup.exe`;
export const KOFI = "https://ko-fi.com/aanimal";
/** Who made Genshin's fixes, wherever they come up: the name, and a link to tip them. */
const SILENT = "https://ko-fi.com/silentnightsound";
const bySilent = <>by <Out href="https://gamebanana.com/tools/16433">SilentNightSound</Out> (<Out href={SILENT}>Ko-fi</Out>)</>;

export const LABEL = "gachamod, a mod manager for Windows";
/** By hand, and with gachamod: the page's main argument. */
export const COMPARE: { what: string; hand: string; here: string }[] = [
  { what: "Set up", hand: "Find a loader, then the Mods folder", here: "Pick your game" },
  { what: "Get a skin", hand: "Download, unzip, drag", here: "Press Install" },
  { what: "Change skins", hand: "Rename folders, press F10", here: "Press F7 and pick one" },
  { what: "A patch breaks a mod", hand: "Search for a fix on GameBanana", here: "See what broke, press Fix all" },
];

interface Says { title: string; line: string; alt: string; note?: ReactNode }
/** One feature card. `game`: the look it wears until a game is picked. `alt`: what its picture shows. `note`: the
 *  small print under the line. `on`: other words for a game whose picture shows something else. */
export interface CardWords extends Says { id: string; game: string; on?: Partial<Record<string, Says>> }
/** The games whose mods are .pak files. gachamod has no fixes for a game update there, and finds other faults. */
const PAKS: Says = { title: "Broken mods", line: "See which mods are broken or get in each other's way, and what to press to sort that out.",
  alt: "The list of mods with problems: one that's only partly there and two for the same character, each with a button" };

export const BIG_CARDS: CardWords[] = [
  { id: "install", title: "Installing mods", line: "GameBanana is in-app. Press Install and gachamod will turn the mod on for you.",
    alt: "Mods from GameBanana in the app, one of them installing", game: "hsr" },
  { id: "swap", title: "Changing skins", line: "Press F7 in the game and pick a skin.",
    alt: "The menu over the game: tabs for mods, keys, profiles, browsing and downloads, and one character's skins, one being picked", game: "gi",
    note: "(Silver Palace and Neverness to Everness will prompt you the first time)" },
  { id: "fix", title: "After a patch", line: "See which mods a patch broke, and fix the ones that can be fixed.",
    alt: "Mods a game update broke, each with its picture and a Fix button, and Fix all over them", game: "ww", on: { sp: PAKS, nte: PAKS },
    note: <>Genshin&apos;s fixes are {bySilent}.</> },
  { id: "move", title: "Switching managers", line: "One click brings over your mods, your presets, and what you had on.",
    alt: "Mod managers found on this PC, each with a Bring in button", game: "zzz",
    note: <>From basically any manager.<a href="#managers" aria-label="Which managers">*</a></> },
];

export const SMALL_CARDS: CardWords[] = [
  { id: "toggles", title: "Toggles", line: "Set a mod up once. Everything stays that way.",
    alt: "A mod's options: a jacket switched on and a colour picked", game: "hsr" },
  { id: "profiles", title: "Profiles", line: "Save a setup, switch with a hotkey.",
    alt: "Two profiles with a hotkey each", game: "ef" },
  { id: "keys", title: "Keys", line: "F8 shows every key of every mod.",
    alt: "The key list over the game", game: "gi" },
  { id: "drag", title: "Drag and drop", line: "Drop a mod on a character or a profile.",
    alt: "A mod being dragged onto a profile", game: "ww" },
];

/** Four under each pair of small cards. */
export const PLAIN: { title: string; text: string }[] = [
  { title: "3D preview", text: "Turn a mod around first." },
  { title: "Command line", text: "Let a chatbot do it." },
  { title: "ReShade", text: "Filters, with presets." },
  { title: "OptiScaler", text: "For Silver Palace and NTE." },
  { title: "Storage", text: "Finds duplicates." },
  { title: "Undo", text: "Ctrl+Z, almost everywhere." },
  { title: "Controller", text: "In the app and in F7." },
  { title: "Languages", text: "Eight of them." },
];

/** Under those, in a line. */
export const CHIPS = ["Hide or blur adult mods", "Share your library as a file", "Shows which mods have updates"];

export const STEPS: { title: string; text: string }[] = [
  { title: "Run the installer", text: "Windows might give you a warning. Click More info, then Run anyway." },
  { title: "Pick your game", text: "No XXMI yet? gachamod will install it for you." },
  { title: "Press Install on a mod, then Play", text: "Your game starts with the mod on." },
];

/** Under the app's window. */
export const THEME_LINE = "gachamod is designed to look like your favorite game. Try out the themes:";

/** "Imported" in docs/managers.md, one per row there. The count is in brand.md and BIG_CARDS. */
export const MANAGERS = [
  "JASM and JASM+", "XX Mod Manager", "Integrated Mod Manager", "Integrated Mod Manager (uyujkk)", "No Reload Mod Manager",
  "GB Mod Manager", "FlairX Mod Manager", "Peaky Mod Manager", "ZZZ ModManager", "WZMM", "WuWa Mod Manager", "EFMI Mod Manager",
  "GMM", "Eous Modify", "GIMM", "HoyoModManagerGo", "SkinSelectImpact", "EMMM", "Fairy's Secret Folder", "Hestia",
  "d3dxSkinManage", "d3dxSkinManage-Plus", "ModDeck", "Mod 管家", "Nahida Desktop", "ACGCAG", "Simple ModSwapper",
  "Modmanager (Regalomalo)", "Aurora Launcher", "Silverium", "Silver Palace Mod Manager",
];

/** Managers whose mods move over instead of being copied. */
export const MOVES = ["Integrated Mod Manager", "No Reload Mod Manager"];

/** Whose tables gachamod's fixes go by (`sources` in crates/gacha-core/data/fixes). They said yes on the word that everyone
 *  is named with a link, SilentNightSound with their Ko-fi. */
export const FIXED_BY: { game: string; people: [name: string, link: string, kofi?: string][] }[] = [
  { game: "Genshin", people: [["SilentNightSound", "https://gamebanana.com/tools/16433", SILENT], ["Gustav0_", "https://gamebanana.com/members/2890460"], ["leotorrez", "https://github.com/leotorrez"]] },
  { game: "Star Rail", people: [["petrascyll", "https://github.com/petrascyll/hsr-scripts"], ["leotorrez", "https://github.com/leotorrez/SR-Model-Importer-Assets"]] },
  { game: "ZZZ", people: [["Vonksdesu", "https://github.com/Vonksdesu/ZZZ-Mod-Fixer"], ["hefengchang", "https://github.com/hefengchang/ZZZ-Model-Hash"], ["petrascyll", "https://github.com/petrascyll/zzz-scripts"], ["Satan1c", "https://github.com/Satan1c/ZZMI_tools"], ["leotorrez", "https://github.com/leotorrez/ZZ-Model-Importer-Assets"]] },
  { game: "WuWa", people: [["Moonholder", "https://github.com/Moonholder/Wuwa_Mod_Fixer"]] },
];

export const RISKS: { id: string; title: string; text: ReactNode }[] = [
  { id: "installer", title: "The Windows warning",
    text: "The installer isn't signed, and you might've encountered this with other free apps. Click More info, then Run anyway. I promise no harm will come to you." },
  { id: "antivirus", title: "Antivirus may delete d3d11.dll",
    text: <>XXMI needs d3d11.dll, and Defender flags it now and then. <Out href="https://github.com/SpectrumQT/XXMI-Launcher">XXMI&apos;s GitHub page</Out> has more on&nbsp;that.</> },
  { id: "sends", title: "What happens to my data?",
    text: "Anonymous crash reports and which features you use get sent to me. You can turn both off. gachamod can use your mods to generate \"For you\" suggestions on-device. I won't ever see what mods you have installed, unless you send me feedback about one. Trust me. I don't want to know." },
];

export const FAQ: { id: string; q: string; a: ReactNode }[] = [
  { id: "faq-games", q: "Which games work?",
    a: "Genshin Impact, Honkai: Star Rail, Zenless Zone Zero, Wuthering Waves, Arknights: Endfield and Honkai Impact 3rd through XXMI. Silver Palace doesn't need a mod loader, and gachamod sets up the one Neverness to Everness needs. Both show changes the next time they start, unless you turn on changing skins mid-game. Punishing: Gray Raven, Identity V and a few others work too, just with their own loaders and without the in-game menu." },
  { id: "faq-xxmi", q: "Do I need XXMI?",
    a: "For Genshin, Star Rail, ZZZ, WuWa, Endfield and HI3, yes. gachamod installs XXMI for you, or uses the one you already have. Silver Palace, NTE and the games with their own loader don't need XXMI." },
  { id: "faq-cli", q: "Can a chatbot do it for me?",
    a: <>Yes, if it can run programs on your PC, like Claude Code, Codex or Gemini CLI. Open Settings, AI helper in gachamod, press Copy instructions, and paste them into your chatbot. Then say what you&nbsp;want.</> },
  { id: "faq-fixes", q: "Which patches can it fix?",
    a: <>ZZZ up to 3.4, WuWa up to 3.8, Star Rail up to 3.4 (some characters 4.6) and Genshin up to 7.2. Endfield up to 1.6. Your mileage may vary. Genshin&apos;s fixes are {bySilent}.</> },
  { id: "faq-rules", q: "Are mods allowed?",
    a: <>Mods are <em>technically</em> against these games&apos; rules, whichever manager you use. Players have used skins for years, though, and I don&apos;t know of any ban wave happening over&nbsp;them.</> },
  { id: "faq-broken", q: "Something broke?",
    a: <>gachamod is huge, so I can&apos;t test all of it by myself. Tell me what broke on gachamod&apos;s GameBanana page or <Out href={`${REPO}/issues`}>open an issue</Out>. I&apos;ll fix it as soon as I&nbsp;see your issue. Want to fix it yourself, or have your chatbot do it? Send a pull&nbsp;request.</> },
  { id: "faq-free", q: "Is gachamod free?",
    a: <>Yes. No ads, and nothing's locked. If you want to leave a tip, there&apos;s a <Out href={KOFI}>Ko-fi</Out>.</> },
  { id: "faq-updates", q: "How do updates work?",
    a: "New versions download in the background and install when you close gachamod. If you'd rather just hear about them, or not at all, you can change that." },
  { id: "faq-os", q: "Mac or Linux?",
    a: "Just Windows 10 and 11 for now. Linux soon." },
  { id: "faq-source", q: "Where's the source?",
    a: <>On <Out href={REPO}>GitHub</Out>. Share gachamod all you want, as long as you don&apos;t change anything (CC BY-ND 4.0). Changes go in as pull&nbsp;requests.</> },
];
