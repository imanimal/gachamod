// Settings' pages, panels and single settings, with the words people use for them ("trash", "recycle bin" and "disk
// space" all find how long removed mods keep their files), and the lists on Mods' Problems tab, which the search finds
// too. The global search lists the panels, settings and lists, and picking one opens it; the search at the top of
// Settings (menuSearch.ts) uses them all. AI jobs show only when AI is on. Owner: SETTINGS/AI area.
import type { IconName } from "../../ui/Icon";
import type { PageInfo } from "./Paged";
import { aiShown, askAi } from "../../lib/ai";
import { ideasTask } from "../../lib/recommend";
import { registerCommands, type Command } from "../../lib/search";
import { allGames, currentGame, emitApp, go } from "../../lib/store";
import { openProblems, type ProblemsSection } from "../library/problemsPlace";
import { dialogs, errorText, PACK_EXTS } from "../../lib/api";
import { toast } from "../../ui/toast";
import { openXxmi } from "./parts";
import { RATINGS } from "../../lib/adult";
import { openFeedback, openGameCheck } from "../../lib/feedback";
import { english, t } from "../../lib/i18n";
import { gameShort, loadsItself } from "../../lib/games";
import { nameSettingRows } from "../../lib/where";
import { menuTestShown } from "../ingame/data";
import { runsHere } from "../../lib/platform";
import { CAN_TEST, testingOn } from "../../lib/testing";
import { copyShareCode, pasteShareCode } from "../modtools/shareCode";


/** Search words for "Mods from other managers": the names people know their old manager by. */
export const MOVE_KEYWORDS = "other mod manager move switch from import migrate take over imm integrated mod manager no reload nrmm jasm ssi skinselectimpact xxmm xx mod manager zzz mod manager peaky gimm gmm wzmm emmm fairy's secret folder flairx wuwa mod manager hestia presets";

// Labels show in the user's language, and the search still finds them by their English names: shown() keeps each
// label's English (english() has it right after t()), and the commands carry it in their keywords.
const EN = new Map<string, string>();
const shown = (label: string) => { EN.set(label, english(label)); return label; };
const en = (label: string) => EN.get(label) ?? label;

/** A panel in Settings: its id (a route section), the page it's on, and its name and words for the search. `more`:
 *  it sits under the page's "Advanced settings". */
export interface SectionInfo { id: string; page: string; label: string; icon: IconName; keywords: string; more?: boolean }

/** The group of pages only tinkerers need, last in the list and closed until opened (Paged.tsx `fold`). */
export const ADVANCED = t("Advanced");

/** Settings' pages in order, each in its group in the list (Paged.tsx). A page holds the panels that belong together.
 *  The groups follow the usual desktop order: the app in general first, then what it manages (games and mods), then
 *  the services and add-ons it connects to, then feedback and the version, and last the Advanced group: pages only
 *  tinkerers need, closed until opened. A page's name is a word or two, its tip lists everything on it, and its
 *  keywords keep older names ("Account", "Creators") so they still find it. */
export const PAGES: PageInfo[] = [
  { id: "general", label: shown(t("General")), icon: "settings", group: t("General"), tip: t("Language, the opening screen, desktop shortcuts, and hardware acceleration"),
    keywords: "general language startup shortcuts app preferences basics" },
  { id: "appearance", label: shown(t("Appearance")), icon: "palette", group: t("General"), tip: t("Themes, colours, layout, text size, and animations"),
    keywords: "look theme looks style visual visuals display interface ui design personalize personalise customize customise" },
  { id: "hotkeys", label: shown(t("Hotkeys")), icon: "keyboard", group: t("General"), tip: t("Every key: the in-game menu's keys, the app's shortcuts, and profile hotkeys"),
    keywords: "in-game profile hotkeys controls shortcuts keyboard keys controller gamepad keybinds keybindings bindings binds" },
  { id: "fun", label: shown(t("Fun")), icon: "sparkle", group: t("General"), tip: t("Chill mode, the pull button, seasonal touches, and your year in mods"),
    keywords: "fun extras easter eggs toys" },
  { id: "games", label: shown(t("Games")), icon: "controller", group: t("Games and mods"), tip: t("Game folders, one-game mode, and XXMI Launcher"),
    keywords: "games and mod loaders game list paths locations" },
  { id: "mods", label: shown(t("Mods")), icon: "mods", group: t("Games and mods"), tip: t("Mods from other managers, sharing, Mods folders, update checks, and the trash") },
  { id: "ingame", label: shown(t("In game")), icon: "gamepad", group: t("Games and mods"), tip: t("The skin menu over the game, the key list, and reloading mods while you play"),
    keywords: "in-game menu overlay switch skins while you play skin key list reload tools utilities" },
  { id: "filters", label: shown(t("ReShade")), icon: "palette", group: t("Games and mods"), tip: t("Filters over the picture and sharper upscaling, for each game"),
    keywords: "reshade optiscaler filters shaders graphics look colours upscaling dlss fsr xess" },
  { id: "downloads", label: shown(t("Downloads")), icon: "downloads", group: t("Games and mods"), tip: t("Archives, slow downloads, and which parts of an archive install"),
    keywords: "downloads and installing installs installer installation" },
  { id: "disk", label: shown(t("Storage")), icon: "box", group: t("Games and mods"), tip: t("Disk space, the biggest mods, mods installed twice, caches, and backups"),
    keywords: "disk space storage size cleanup clean duplicates big biggest usage used backups thumbnails cache originals extension data window cache clear free space" },
  { id: "gamebanana", label: shown(t("GameBanana")), icon: "web", group: t("Online"), tip: t("Your GameBanana account, mods for adults, 1-click installs, creators, and Browse"),
    keywords: "gamebanana account creators gb banana website site" },
  { id: "sharing", label: shown(t("Sharing")), icon: "share", group: t("Online"), tip: t("Send your mods and profiles to a friend as one .gmod file, or import one"),
    keywords: "share sharing send give mods to a friend friends export import pack packs gachamod file files library profiles backup copy another pc" },
  { id: "ai", label: shown(t("AI helper")), icon: "ai", group: t("Online"), tip: t("Which chatbot helps, what it may do, and whether the buttons show"),
    keywords: "ai chatbot assistant helper bot" },
  { id: "extensions", label: shown(t("Extensions")), icon: "puzzle", group: t("Online"), tip: t("Themes and extensions other people made, extension lists, and making your own"),
    keywords: "extensions plugins addons add-ons" },
  { id: "feedback", label: shown(t("Feedback and privacy")), icon: "help", group: t("App"), tip: t("Send feedback, crash reports, online lookups, and log files"),
    keywords: "feedback privacy and logs report reports bug telemetry crash online lookups offline network internet requests" },
  { id: "about", label: shown(t("About and updates")), icon: "info", group: t("App"), tip: t("Version, updates, backing up settings, repair, and reset"),
    keywords: "about and updates version info information" },
  { id: "launch", label: shown(t("Launch")), icon: "play", group: t("Advanced"), tip: t("How each game starts, window mode, and running as administrator"),
    keywords: "launch options start starting run play command line" },
  { id: "makers", label: shown(t("For mod makers")), icon: "code", group: t("Advanced"), tip: t("3DMigoto's files, log and shader cache, the switches for making mods, and looking up a hash"),
    keywords: "mod makers modding developer dev tools utilities 3dmigoto shaders hashes" },
];

/** The panels on those pages, in order. `more`: it sits under the page's "Advanced settings" (Paged.tsx More), which
 *  holds what only tinkerers look for. Settings.tsx draws them in the same places; settingsSearch.test.ts checks. */
export const SECTIONS: SectionInfo[] = [
  { id: "general", page: "general", label: shown(t("Language and startup")), icon: "web", keywords: "language translation chinese spanish portuguese russian english opening screen intro splash hints first start languages locale startup boot welcome" },
  { id: "background", page: "general", label: shown(t("Running in the background")), icon: "power", keywords: "background tray system notification area close quit exit keep running hidden resources memory minimise minimize icon taskbar button closing the window run in stay open" },
  { id: "desktop-shortcuts", page: "general", label: shown(t("Desktop shortcuts")), icon: "link", keywords: "desktop shortcut shortcuts icon quickstart quick start play launch lnk recreate make again add remove game create after playing" },
  { id: "graphics", page: "general", label: shown(t("Hardware acceleration and rendering log")), icon: "sliders", keywords: "gpu graphics card black screen window blank flicker drawing rendering performance hardware acceleration hw accel lag laggy slow stutter webview webview2", more: true },
  { id: "appearance", page: "appearance", label: shown(t("Theme and colours")), icon: "palette", keywords: "theme look dark light colours colors accent scheme game themes style mode night" },
  { id: "layout", page: "appearance", label: shown(t("Layout, text size, and animations")), icon: "layout", keywords: "mods layout cards list panes density compact spacing sidebar buttons font size zoom scale motion animation smooth scrolling background animations text view" },
  { id: "themes", page: "appearance", label: shown(t("Custom themes")), icon: "wand", keywords: "my themes import export json make own theme create custom colours colors editor css", more: true },
  { id: "menu-keys", page: "hotkeys", label: shown(t("In-game menu keys")), icon: "swap", keywords: "skin menu key keys f7 rebind controller gamepad in game overlay medal obs clash bindings keybinds" },
  { id: "shortcuts", page: "hotkeys", label: shown(t("App shortcuts")), icon: "keyboard", keywords: "keyboard shortcuts keys hotkeys ctrl k z undo redo zoom f2 f6 f10 reload delete controller gamepad xbox buttons developer console tilde keybinds keybindings bindings keymap cheat sheet list" },
  { id: "hotkeys", page: "hotkeys", label: shown(t("In-game profile hotkeys")), icon: "keyboard", keywords: "profile switch keys shortcut in game hotkeys next previous keybinds bindings profiles", more: true },
  { id: "keylist-key", page: "hotkeys", label: shown(t("Key list key")), icon: "keyboard", keywords: "key list f8 toggle keys mods showing in game overlay hotkey mod rebind", more: true },
  { id: "fun", page: "fun", label: shown(t("Fun extras")), icon: "sparkle", keywords: "fun extras chill lower case lowercase pull wish warp gacha random seasonal winter snow valentine halloween lunar new year stats wrapped mod of the day easter eggs" },
  { id: "games", page: "games", label: shown(t("Games and their folders")), icon: "controller", keywords: "game folders paths add show hide detect one mode path install location directory exe mod loader" },
  { id: "xxmi", page: "games", label: shown(t("XXMI Launcher")), icon: "package", keywords: "xxmi launcher importer gimi srmi zzmi wwmi himi efmi version folder mod loader 3dmigoto update install", more: true },
  { id: "others", page: "mods", label: shown(t("Mods from other managers")), icon: "swap", keywords: `${MOVE_KEYWORDS} another bring in transfer 3dmigoto loader by hand` },
  { id: "mods", page: "mods", label: shown(t("Turning mods on")), icon: "mods", keywords: "new mods enable one skin shuffle turning on activate auto rules per character keep another skin already on outfits" },
  { id: "mod-folders", page: "mods", label: shown(t("Mods folders")), icon: "folder", keywords: "mods folder path location directory where live detect find change pick set mod move relocate" },
  { id: "automatic", page: "mods", label: shown(t("Mod update checks")), icon: "update", keywords: "auto automatic background checks turn off disable mod updates outdated new versions update checker" },
  { id: "storage", page: "mods", label: shown(t("Trash and removed mods")), icon: "archive", keywords: "trash disk space removed files storage recycle bin deleted retention restore put back" },
  { id: "mods-reload", page: "mods", label: shown(t("Reloading the game")), icon: "refresh", keywords: "reload f10 refresh after each every change when you go back switch back alt tab auto automatically per game front focus", more: true },
  { id: "ingame", page: "ingame", label: shown(t("Switch skins in game")), icon: "swap", keywords: "in game overlay switch mods skins without reload f10 toggle menu key keys f7 rebind shortcut live skin while you play over the drawn by exclusive fullscreen controller gamepad close after picking picked right away auto save medal obs steam recorder keep ask again characters" },
  { id: "keylist", page: "ingame", label: shown(t("Key list in game")), icon: "keyboard", keywords: "mod keys toggles hotkeys help f8 in game overlay cheat sheet key list where it shows menu mods position corner", more: true },
  { id: "reload", page: "ingame", label: shown(t("Reloading mods in game")), icon: "refresh", keywords: "reload f10 refresh key shortcut hotkey after each every change when you go back switch back alt tab auto automatically load changes apply front focus", more: true },
  { id: "reshade", page: "filters", label: shown(t("ReShade")), icon: "palette", keywords: "reshade filters shaders effects preset look colours vibrance sharpen hdr bloom picture graphics home key sweetfx" },
  { id: "optiscaler", page: "filters", label: shown(t("OptiScaler")), icon: "expand", keywords: "optiscaler upscaling upscaler dlss fsr xess frame generation fps performance sharper insert key" },
  { id: "installing", page: "downloads", label: shown(t("Downloads and installing")), icon: "downloads", keywords: "download archive zip 7z rar keep delete slow server install parts variants new mods installs installer extract unzip unpack" },
  { id: "new-mods", page: "downloads", label: shown(t("New mods' keys")), icon: "key", keywords: "new mods installs toggles keys on screen share keys", more: true },
  { id: "disk", page: "disk", label: shown(t("Disk space")), icon: "box", keywords: "disk space storage size cleanup clean free up drive full trash downloads archives backups shader cache by game by character category thumbnails pictures cache originals original files extension data icons profile pictures in-game menu pictures clear" },
  { id: "disk-big", page: "disk", label: shown(t("Biggest mods")), icon: "sort", keywords: "big biggest largest heavy mods size sort off unused" },
  { id: "disk-dupes", page: "disk", label: shown(t("Mods installed twice")), icon: "layers", keywords: "duplicates duplicate copies twice same mod clean" },
  { id: "disk-clean", page: "disk", label: shown(t("Mods cleanup")), icon: "trash", keywords: "mods cleanup clean up unused old not used never turned on older versions broken missing files copies duplicates trash free space clear unused mods after days" },
  { id: "disk-cache", page: "disk", label: shown(t("Picture and window caches")), icon: "image", keywords: "cache caches thumbnails thumbs pictures previews old delete trim webview webview2 window cache limit size mb disk space automatic cleanup", more: true },
  { id: "disk-backups", page: "disk", label: shown(t("Backups")), icon: "history", keywords: "backups backup undo restore copies originals before fix rebind database settings reset old clear recycle bin", more: true },
  { id: "account", page: "gamebanana", label: shown(t("GameBanana account")), icon: "user", keywords: "login log in sign gamebanana gb account signin signup register out logout connect" },
  { id: "adult", page: "gamebanana", label: shown(t("Mods for adults")), icon: "eye", keywords: "nsfw 18+ adult lewd blur hide show censor explicit mature r18 spicy sfw safe" },
  { id: "browse", page: "gamebanana", label: shown(t("Browse")), icon: "browse", keywords: "browse banner carousel slides mod of the day trending top featured picks header hero" },
  { id: "adult-ratings", page: "gamebanana", label: shown(t("Mods for adults by rating")), icon: "eye", keywords: "content ratings rating gamebanana skimpy attire lewd sexual themes nudity fetish gore violence alcohol tobacco drugs flashing lights epilepsy crude profane pending custom fine tune each", more: true },
  { id: "integrations", page: "gamebanana", label: shown(t("1-click installs and .gmod files")), icon: "link", keywords: "gachamod links protocol url .gmod file association default app 1-click one click install", more: true },
  { id: "creators", page: "gamebanana", label: shown(t("Creators")), icon: "user", keywords: "authors modders followed favourite favorite blocked prioritized whitelist blacklist artists follow favourites favorites block priority", more: true },
  { id: "packs", page: "sharing", label: shown(t(".gmod files")), icon: "package", keywords: "share and import export send friend backup gachamod pack file links library profiles" },
  { id: "ai", page: "ai", label: shown(t("AI helper")), icon: "ai", keywords: "ai chatbot chatgpt claude gemini copilot grok gpt llm assistant" },
  { id: "extensions", page: "extensions", label: shown(t("Extensions")), icon: "puzzle", keywords: "extensions plugins addons add-ons themes repo marketplace store community download share" },
  { id: "feedback", page: "feedback", label: shown(t("Feedback")), icon: "help", keywords: "feedback bug report problem suggestion idea contact developer message suggest feature request" },
  { id: "privacy", page: "feedback", label: shown(t("Usage counts and crash reports")), icon: "eye", keywords: "telemetry usage analytics counts crash reports privacy anonymous data tracking opt out collection stats statistics what gets sent my mods files never sent" },
  ...(CAN_TEST ? [
  { id: "tester", page: "feedback", label: shown(t("Testing the in-game menu")), icon: "check", keywords: "tester testing test experimental beta menu the game draws inside exclusive fullscreen check game report send results what worked wuthering waves endfield", more: true },
  ] satisfies SectionInfo[] : []),
  { id: "lookups", page: "feedback", label: shown(t("Online lookups")), icon: "web", keywords: "online lookups offline network internet requests contact sites apple app store itunes wiki fandom portraits pictures icons images character list github extension lists mod of the day supporters privacy turn off disable block", more: true },
  { id: "logs", page: "feedback", label: shown(t("Log files")), icon: "file", keywords: "logs log file gachamod.log rendering errors debug folder location", more: true },
  { id: "about", page: "about", label: shown(t("About gachamod")), icon: "info", keywords: "version data folder licences licenses credits ko-fi kofi tip donate support supporters members monthly info information author" },
  { id: "updates", page: "about", label: shown(t("gachamod updates")), icon: "update", keywords: "update check now new version upgrade automatic release notes what's changelog patch auto autoupdate updater" },
  { id: "transfer", page: "about", label: shown(t("Back up or move your settings")), icon: "export", keywords: "export import backup restore settings file new pc migrate save copy sync another computer", more: true },
  { id: "repair", page: "about", label: shown(t("Repair, reset, or uninstall")), icon: "tool", keywords: "repair uninstall setup reinstall reset start over factory defaults fix broken app", more: true },
  { id: "launch", page: "launch", label: shown(t("Launch options")), icon: "play", keywords: "launch start epic heroic store arguments args window mode borderless fullscreen priority commands before after exe xxmi fps limit hdr graphics reshade close when the game starts unlocker unlock 120 steam restart restarting closes steam launch options localconfig keep fps cap limit warn warning kick frame rate framerate refresh lod bias fov mesh wounded effect dynamic character resolution quality client resource textures ray tracing illegal tool detected d3d11 dll cpu windowed full screen command line path force raise high precision ultra camera distance gachamod" },
  { id: "runner", page: "launch", label: shown(t("Wine and Proton")), icon: "play", keywords: "wine proton umu runner prefix start command linux steam deck compatibility launch" },
  { id: "game-start", page: "launch", label: shown(t("Run as administrator")), icon: "shield", keywords: "admin administrator elevated uac keys run as elevation privileges permissions rights" },
  { id: "dev", page: "makers", label: shown(t("Files and logs")), icon: "bug", keywords: "shader cache clear frame dumps frameanalysis log d3dx ini d3dx_user wipe reload loader folder shaderfixes 3dmigoto saved options" },
  { id: "migoto", page: "makers", label: shown(t("Mod maker switches")), icon: "code", keywords: "hunting mode dump shaders hide warnings log level calls debug logging enforce rendering 3dmigoto d3dx mod makers numpad shader hashes frame analysis" },
  { id: "hash", page: "makers", label: shown(t("Find a hash")), icon: "search", keywords: "hash lookup search which mod uses texture buffer ib vb" },
];

/** The panel and rows of the testing tools, gone while those are hidden (lib/testing.ts). */
const TESTING = CAN_TEST ? ["tester", "set-tester", "set-gamecheck", "set-console"] : [];
/** A panel or row that isn't there now: a game that loads its mods itself has no key list and nothing to reload. */
export const emptyNow = (id: string | undefined): boolean =>
  ((id === "keylist" || id === "reload") && loadsItself(currentGame())) || (CAN_TEST && !!id && TESTING.includes(id) && !testingOn());

/** The names of the panels under a page's "Advanced settings", and of the copies of other pages' panels drawn there
 *  too (`also`), for the row's tip. */
export const morePanels = (page: string, ...also: string[]): string[] => [
  ...SECTIONS.filter((s) => s.page === page && s.more && runsHere(s.id) && !emptyNow(s.id)).map((s) => s.label),
  ...also.flatMap((id) => SECTIONS.filter((s) => s.id === id && runsHere(id) && !emptyNow(id)).map((s) => s.label)),
];

/** Single settings: [row id (a route section), the section it sits in, title, keywords, icon]. */
export const SETTINGS: Array<[string, string, string, string, IconName]> = [
  ["set-admin", "game-start", shown(t("Run as administrator")), "admin administrator elevated uac f10 keys hotkeys zenless zzz always restart run as elevation privileges permissions rights prompt", "shield"],
  ["set-only-game", "games", shown(t("One-game mode")), "one game only single focus just exclusive hide other games main mode show declutter", "focus"],
  ["set-community", "games", shown(t("Community games")), "pgr punishing gray raven p5x persona gf2 girls frontline identity v stella sora taimanin 3dmigoto loader other games unsupported more extra add a game loaders", "controller"],
  ["set-links", "integrations", shown(t("1-click installs from GameBanana")), "gachamod links protocol url one click install handler default app 1-click oneclick button mod manager browser website", "link"],
  ["set-files", "integrations", shown(t("Open .gmod files")), "gachamod file pack association double click open with default app type extension", "link"],
  ["set-lang", "general", shown(t("Language")), "language translate translation english chinese spanish portuguese russian 语言 中文 简体 idioma español português língua язык русский locale localization localisation languages", "web"],
  ["set-scheme", "appearance", shown(t("Light or dark")), "dark mode light night theme scheme system colours colors darkmode lightmode black white auto follow windows appearance", "moon"],
  ["set-accent", "appearance", shown(t("Accent")), "accent colour color highlight tint main primary selection theme", "palette"],
  ["set-format", "layout", shown(t("Mods layout")), "layout format view panes three character list compact cards rows look like jasm imm integrated mod manager skinselectimpact ssi arg xxmm xx other switch from mode grid", "layout"],
  ["set-layout", "layout", shown(t("Spacing")), "layout density compact comfortable spacing sidebar left right nav style buttons padding gaps cozy tight roomy navigation position icons labels", "layout"],
  ["set-text-size", "layout", shown(t("Text size")), "font size text bigger smaller letters scale large small readability", "sliders"],
  ["set-zoom", "layout", shown(t("Zoom")), "zoom scale ui size bigger smaller magnify whole window ctrl plus minus 100% interface display scaling dpi", "search"],
  ["set-motion", "layout", shown(t("Interface animations")), "animations motion animation reduce reduced effects transitions page turns popovers fade slide instant fades sliding speed snappy accessibility", "sparkle"],
  ["set-motion-scroll", "layout", shown(t("Smooth scrolling")), "smooth scroll scrolling mouse wheel glide jump motion animation speed inertia momentum", "sparkle"],
  ["set-motion-bg", "layout", shown(t("Theme background motion")), "background moving animated backdrop drifting scrolling stars ambient effects zenless new eridu motion animation seasonal live wallpaper parallax particles", "sparkle"],
  ["set-intro-tint", "general", shown(t("Use the theme's colours")), "opening screen colours colors tint recolour recolor palette another theme's", "palette"],
  ["set-intro", "general", shown(t("Opening screen")), "intro splash startup start opening animation loading screen tips tip of the day launch launching boot booting welcome logo video cutscene skip replay match new eridu teyvat astral express solaris talos theme themed colours colors tint recolour recolor palette", "play"],
  ["set-background", "background", shown(t("Keep running in the background")), "background tray system notification area minimize close quit exit keep running hidden resources memory startup icon minimise button closing the window stay open after playing game closes stays quits", "power"],
  ["set-quickstart-opens", "desktop-shortcuts", shown(t("Open gachamod with quickstart")), "quickstart quick start shortcut hidden quiet background window show open only the game launch desktop", "link"],
  ["set-gpu", "graphics", shown(t("Hardware acceleration")), "gpu graphics card hardware acceleration black screen window blank flicker drawing rendering performance hw accel webview webview2 lag stutter slow", "sliders"],
  ["set-shuffle", "mods", shown(t("Shuffle outfits")), "random randomize randomise outfits skins surprise each launch play daily randomizer outfit skin mix", "dice"],
  ["set-chill", "fun", shown(t("Chill mode")), "lower case lowercase chill relaxed text casual no capitals caps small letters aesthetic", "sparkle"],
  ["set-pull", "fun", shown(t("Pull button")), "pull wish warp signal search convene headhunt gacha random mod pity 5 star roll lucky surprise me dice button", "gem"],
  ["set-seasonal", "fun", shown(t("Seasonal touches")), "snow christmas winter valentine hearts halloween spooky lunar new year chinese spring festival lantern holiday season holidays festive decorations events pumpkin title bar logo", "snow"],
  ["set-year", "fun", shown(t("Your year in mods")), "year stats wrapped recap summary hours played most mods in review annual statistics playtime time", "calendar"],
  ["set-playtime", "fun", shown(t("Count play time")), "play time playtime hours played count counting track tracking stop turn off reset clear erase delete game running how long privacy", "calendar"],
  ["set-enable-new", "mods", shown(t("Turn on new mods")), "auto enable activate new mods after install download turn on automatically off by default", "power"],
  ["set-nsfw", "adult", shown(t("Mods marked for adults")), "hide blur show nsfw 18+ adult lewd censor explicit mature r18 spicy content filter safe mode sfw", "eye"],
  ["set-gb-adult", "adult", shown(t("Match my GameBanana settings")), "nsfw adult gamebanana account content ratings sync match same as site follow website", "eye"],
  ...RATINGS.map((r): [string, string, string, string, IconName] => [`set-rating-${r.key}`, "adult-ratings", shown(r.label), `content rating ${r.about.toLowerCase()} hide blur show`, "eye"]),
  ["set-translate", "browse", shown(t("Translate mod pages")), "translate translation foreign chinese japanese korean russian description comments original", "web"],
  ["set-browse-banner", "browse", shown(t("Banner at the top of Browse")), "banner carousel slides mod of the day motd trending top featured picks hide show turn off header hero", "browse"],
  ["set-pergame", "mods", shown(t("Another skin already on")), "one skin per character single outfit only at a time auto turn off others keep both swap replace conflict same two skins outfits", "characters"],
  ["set-pergame-reload", "mods-reload", shown(t("Reload automatically")), "automatically f10 reload refresh in game auto press hot mods switch back return alt tab", "refresh"],
  ["set-load-installs", "reload", shown(t("Load installed mods right away")), "always load install download while the game runs f10 reload automatic refresh new mod show in game", "refresh"],
  ["set-reload-after", "mods-reload", shown(t("Reload mods after each change")), "reload the game f10 refresh focus front bring game forward steal focus jumps alt tab after every each change toggle instant at once automatic", "refresh"],
  ["set-app-updates", "updates", shown(t("Update gachamod automatically")), "app update check new version upgrade auto install automatic tell notify only off autoupdate updater silent background download on close updates updating", "update"],
  ["set-app-check", "updates", shown(t("Check for updates")), "gachamod app update check now new version upgrade latest", "update"],
  ["set-mod-updates", "automatic", shown(t("Check mods for updates")), "mod updates outdated gamebanana auto check checker new versions updated notify", "update"],
  ["set-archives", "installing", shown(t("Delete downloaded archives")), "zip 7z rar archive keep downloads cleanup disk space remove auto delete after install save", "trash"],
  ["set-all-parts", "installing", shown(t("Install every mod in an archive")), "archive several mods variants parts pick which ask window all install every option skip picker multiple", "layers"],
  ["set-onscreen", "new-mods", shown(t("Toggles only while on screen, for new mods")), "toggles hotkeys keybinds key conflict off screen character visible active share keys only", "key"],
  ["set-lookups-pictures", "lookups", shown(t("Sharp icons and portraits")), "online lookup app store itunes apple wiki fandom character portraits pictures images game icons sharp blurry offline network internet turn off", "web"],
  ["set-lookups-extensions", "lookups", shown(t("Check extension lists when Extensions opens")), "online lookup extension lists repo github index fetch automatic offline network internet turn off themes", "web"],
  ["set-lookups-gamedata", "lookups", shown(t("Game data")), "online lookup game data new games github gamebanana page mod loader petit planet offline network internet turn off", "web"],
  ["set-lookups-motd", "lookups", shown(t("Mod of the day")), "online lookup motd daily pick featured mod github feed list banner hand picked picks animal developer favourites favorites offline network internet turn off", "star"],
  ["set-lookups-supporters", "lookups", shown(t("Supporters list")), "online lookup supporters members monthly ko-fi kofi names github offline network internet turn off", "web"],
  ["set-ext-auto", "extensions", shown(t("Check extension lists when Extensions opens")), "extension lists repo github index fetch automatic online lookup offline network internet turn off", "puzzle"],
  ["set-ext-sources", "extensions", shown(t("Extension lists")), "repo repository index source marketplace url add another list", "puzzle"],
  ["set-ext-make", "extensions", shown(t("Make your own")), "make an extension develop create build plugin addon package link folder share submit upload", "code"],
  ["set-trash-days", "storage", shown(t("Keep removed mods' files")), "trash recycle bin deleted removed days storage disk space archive purge how long keep auto delete empty retention put back restore after while", "trash"],
  ["set-trash-unsourced", "storage", shown(t("Emptying Trash: mods that aren't on GameBanana")), "recycle bin delete for good permanently local own ask remember choice trash empty", "trash"],
  ["set-cache-trim", "disk-cache", shown(t("Delete old pictures at start")), "thumbnails thumbs cache pictures previews old delete clean up automatic trim prune disk space gachamod files", "trash"],
  ["set-unused", "disk-clean", shown(t("Clear unused mods after")), "unused mods clear after days automatic cleanup auto delete old mods not used never turned on trash 30 60 90 180 disk space", "trash"],
  ["set-window-cache", "disk-cache", shown(t("Window cache limit")), "webview webview2 browser cache size limit cap max disk space storage saving save space smaller pictures images code cache ebwebview mb", "box"],
  ["set-gb-signin", "account", shown(t("Sign in to GameBanana")), "login log in account follow like subscribe session signin sign out logout connect link", "user"],
  ["set-gb-card", "account", shown(t("Sign-in in the sidebar")), "hide show sign in login card sidebar account gamebanana optional", "user"],
  ["set-gb-remote", "account", shown(t("Install mods sent from GameBanana")), "remote install pair enroll phone send queue 1-click one click download gamebanana another device", "downloads"],
  ["set-creator-styles", "creators", shown(t("Name styles from GameBanana")), "creator name colour color font glow upic hovatar hover avatar cubeatar cooltip signature sig subject shaper style profile look", "palette"],
  ["set-uberstyles", "creators", shown(t("Uberstyles on creator pages")), "uberstyle uber ubers creator page profile theme css background colours colors style look", "palette"],
  ["set-support-links", "creators", shown(t("Creator support links")), "patreon kofi ko-fi boosty fanbox paypal donate donation tip support creator page mod page money pay subscribe buy me a coffee wishlist", "support"],
  ["set-creators-sub", "creators", shown(t("Followed creators")), "following subscribed subscriptions authors follow followed creators list", "feed"],
  ["set-creators-fav", "creators", shown(t("Favourite creators")), "favorite favourites starred authors fav fave", "star"],
  ["set-creators-prio", "creators", shown(t("Prioritized creators")), "priority whitelist first top authors", "crown"],
  ["set-creators-blocked", "creators", shown(t("Blocked creators")), "block blacklist mute hide authors ban banned ignore", "block"],
  ["set-creators-unfollowed", "creators", shown(t("Creators you stopped following")), "unfollow unfollowed unsubscribe stopped following follow again past former authors list recent", "feed"],
  ["set-feedback", "feedback", shown(t("Send feedback")), "feedback bug report problem suggestion idea contact developer message send a suggest feature request", "help"],
  ...(CAN_TEST ? [
  ["set-tester", "tester", shown(t("Tester options")), "tester testing experimental beta menu the game draws inside exclusive fullscreen switch skins live wuthering waves endfield", "check"],
  ["set-gamecheck", "tester", shown(t("Test the in-game menu")), "test testing tester check this game report send results what worked works switching skins menu wuthering waves endfield", "check"],
  ["set-console", "logs", shown(t("Developer console")), "console developer dev debug backquote tilde ~ ` key commands log output terminal command line devtools tools", "code"],
  ] satisfies Array<[string, string, string, string, IconName]> : []),
  ["set-usage", "privacy", shown(t("Usage counts")), "telemetry analytics usage statistics tracking privacy anonymous opt out data collection stats", "eye"],
  ["set-install-id", "privacy", shown(t("Install id")), "install id identifier random anonymous reset new regenerate linked tracking privacy distinct", "eye"],
  ["set-crashes", "privacy", shown(t("Crash reports")), "crash report error bug automatic send privacy logs reports", "bug"],
  ["set-logs", "logs", shown(t("Logs")), "log logs file gachamod.log errors debug folder open location", "file"],
  ["set-render-log", "logs", shown(t("Rendering log")), "rendering log black screen window blank flicker gpu graphics card driver nvidia frames debug", "file"],
  ["set-ai-show", "ai", shown(t("Show AI buttons")), "turn ai on or off hide disable chatbot buttons show everything features remove no", "ai"],
  ["set-xxmi-uninstall", "xxmi", shown(t("Uninstall XXMI Launcher")), "uninstall remove delete xxmi launcher mod loader importer gimi srmi zzmi wwmi himi efmi recycle bin", "trash"],
  ["set-first", "about", shown(t("First start")), "onboarding welcome setup set up new wizard begin again first page games", "sparkle"],
  ["set-supporters", "about", shown(t("Supporters")), "supporters members monthly ko-fi kofi join tier subscribe thanks names credits", "support"],
  ["set-licences", "about", shown(t("Licences")), "licences licenses license licence open source third party notices copyright mit gpl apache mpl fonts icons libraries packages crates credits legal made with", "file"],
  ["set-hash-credits", "about", shown(t("Genshin mod fixes")), "credits hashes silentnightsound gustav fix all character mods ko-fi kofi genshin gi endfield ef permission", "wand"],
  ["set-reset", "repair", shown(t("Reset gachamod")), "reset start over factory defaults clear wipe fresh delete settings data restore default", "undo"],
  ["set-ai-chatbot", "ai", shown(t("Your chatbot")), "chatgpt claude gemini copilot grok chatbot pick change which provider model", "ai"],
  ["set-ai-usecli", "ai", shown(t("Ask the chatbot on this PC")), "cli claude code codex antigravity gemini terminal answer here in app website instead risk terms anthropic plan", "ai"],
  ["set-ai-model", "ai", shown(t("Model and thinking")), "model opus sonnet haiku fable pro flash lite terra luna sol gpt codex thinking effort reasoning level slow fast smarter tokens", "ai"],
  ["set-ai-key", "ai", shown(t("API keys")), "gemini claude anthropic openai chatgpt api key google ai studio console free billing credit answer here in app paste remove", "ai"],
  ["set-ai-adult", "ai", shown(t("Hide adult mods from the chatbot")), "nsfw adult explicit names prompt refuse refused chatbot hide", "ai"],
  ["set-ai-jobs", "ai", shown(t("Ask it now")), "ai chatbot make a theme tidy mod names set characters mod ideas jobs", "ai"],
  ["set-ai-commands", "ai", shown(t("Let your chatbot manage your mods")), "cli command line claude code codex agent instructions prompt copy automate control gachamod install mods for me by itself", "ai"],
  ["set-cli-path", "ai", shown(t("gachamod-cli in every terminal")), "cli command line console cmd powershell terminal path environment variable script headless without window", "code"],
  ["set-cli-terminal", "ai", shown(t("Open a terminal as administrator")), "admin administrator elevated terminal console cmd chatbot claude code codex cli command line access denied", "code"],
  ["set-extensions", "extensions", shown(t("Extensions and themes")), "extensions plugins addons themes browse manage installed", "puzzle"],
  ["set-hotkeys-on", "hotkeys", shown(t("Switch profiles with hotkeys")), "profile hotkeys keys in game switch on off switching", "keyboard"],
  ["set-hotkeys-profiles", "hotkeys", shown(t("Profile keys")), "profile hotkey own key each profile manage profiles editor", "profiles"],
  ["set-hotkeys-menu", "menu-keys", shown(t("Skin menu keys")), "menu key keys f7 open skin rebind change shortcut in game overlay move up down show back close controller buttons binding keybind", "keyboard"],
  ["set-hotkeys-keylist", "keylist-key", shown(t("Key list key")), "key list f8 toggle keys mods showing in game overlay hotkey mod", "keyboard"],
  ["set-reshade", "reshade", shown(t("Filters over the picture")), "reshade filters shaders effects colours picture graphics on off", "palette"],
  ["set-reshade-preset", "reshade", shown(t("Preset")), "reshade preset look ini add import file", "palette"],
  ["set-reshade-effects", "reshade", shown(t("Effects")), "reshade effects shaders sweetfx prod80 qUINT packs download", "palette"],
  ["set-optiscaler", "optiscaler", shown(t("Use another upscaler")), "optiscaler dlss fsr xess upscaling frame generation fps", "expand"],
  ["set-switcher", "ingame", shown(t("Switch skins while the game runs")), "silverium silver palace anomaly neverness nte live switch mods running game without restart runtime asi", "swap"],
  ["set-reload-key", "shortcuts", shown(t("Reload mods in game")), "reload f10 shortcut key bind rebind hotkey refresh game front focus load changes apply", "refresh"],
];

/** A part of Mods' Problems tab: its id (the route's section there), name, a line saying what's in it, and words. */
export interface ProblemList { id: ProblemsSection; label: string; icon: IconName; tip: string; keywords: string }

/** The parts of Mods' Problems tab, which the search at the top of Settings finds too. A hit there opens the part in
 *  Mods (library/problemsPlace.ts) rather than drawing it in Settings. */
export const PROBLEM_LISTS: ProblemList[] = [
  { id: "problems", label: shown(t("Problems")), icon: "warn", tip: t("What stops a mod from showing right in game"),
    keywords: "problems issues broken mods mod not showing wrong missing files no ini errors health check ignored" },
  { id: "fixes", label: shown(t("Broken by a game update")), icon: "wand", tip: t("The mods a game update broke, and the fixes for them"),
    keywords: "fix fixes fix all try all broken mods hash game update patch repair outdated need their author cant can't after new version" },
  { id: "conflicts", label: shown(t("Conflicts")), icon: "conflict", tip: t("Mods that are on and change the same parts of a model"),
    keywords: "conflict conflicts conflicting overlap same parts model clash two mods" },
  { id: "key-clashes", label: shown(t("Key clashes")), icon: "keyboard", tip: t("Mods that are on and use the same keys"),
    keywords: "key clash clashes conflict conflicting same key toggles hotkeys keybinds" },
  { id: "history", label: shown(t("History of fixes")), icon: "history", tip: t("Every fix that was made or tried, with Undo"),
    keywords: "history fixes made tried attempted undo redo fix doesn't work wrong report put files back earlier" },
  { id: "fixers", label: shown(t("Fixers")), icon: "tools", tip: t("The fixers, where the fixes come from, and what happens after a game update"),
    keywords: "fixer fixers run by hand silentnightsound gustav petrascyll moonholder new fixers downloaded muted mute warn warning badge turn off mods need their author limit toggles on screen" },
];

async function importPack() {
  try {
    const files = await dialogs.pickFiles({ title: t("Open a .gachamod file"), extensions: PACK_EXTS });
    if (files?.[0]) emitApp({ type: "open-pack", path: files[0] });
  } catch (e) { toast(errorText(e), true); }
}

/** The page a panel or a setting row is on, to open it when the panel or row isn't shown (AI turned off, an empty list). */
export const sectionOf = (id: string): string | undefined => {
  const section = SETTINGS.find((s) => s[0] === id)?.[1] ?? id;
  return SECTIONS.find((s) => s.id === section)?.page;
};

/** "Settings › Mods › Trash and removed mods" for a panel or a setting in it (the panel is left out when
 *  it has the page's name). */
export function settingsWhere(panel: string): string {
  const sec = SECTIONS.find((s) => s.id === panel);
  const page = PAGES.find((p) => p.id === sec?.page);
  if (!sec || !page) return t("Settings");
  return sec.label === page.label ? t("Settings › {page}", { page: page.label }) : t("Settings › {page} › {panel}", { page: page.label, panel: sec.label });
}

// an Undo toast's link to a setting row (lib/where.ts settingPlace) is named by the row's panel and page
nameSettingRows((row) => settingsWhere(SETTINGS.find((s) => s[0] === row)?.[1] ?? row));

registerCommands("settings", () => {
  const g = currentGame();
  // the menu test is offered only to testers, and only in a game whose in-game menu isn't confirmed
  const menuTest = CAN_TEST && menuTestShown(g?.id);
  const list: Command[] = SECTIONS.filter((s) => runsHere(s.id) && !emptyNow(s.id)).map((s) => {
    const page = PAGES.find((p) => p.id === s.page);
    return {
      id: `settings:${s.id}`, title: s.label, section: "Settings", icon: s.icon, keywords: `settings ${s.keywords}`,
      where: page && page.label !== s.label ? t("Settings › {page}", { page: page.label }) : t("Settings"),
      run: () => go({ view: "settings", section: s.id }),
    };
  });
  for (const [section, panel, title, keywords, icon] of SETTINGS) {
    if (section.startsWith("set-ai-") && section !== "set-ai-show" && !aiShown("useful")) continue;
    if (CAN_TEST && section === "set-gamecheck" && !menuTest) continue;
    if (section === "set-switcher" && !loadsItself(g)) continue;
    if (!runsHere(section) || !runsHere(panel) || emptyNow(panel) || emptyNow(section)) continue;
    // the id stays English: recent picks are remembered by it
    list.push({ id: `settings:${section}:${en(title)}`, title, section: "Settings", icon, keywords: `setting ${keywords}`, where: settingsWhere(panel),
      run: () => go({ view: "settings", section }) });
  }
  list.push(
    { id: "page:extensions", title: shown(t("Extensions")), section: "Pages", icon: "puzzle", keywords: "extensions plugins addons add-ons themes get more download marketplace store",
      run: () => go({ view: "extensions" }) },
    { id: "page:themes-online", title: shown(t("Get more themes")), section: "Actions", icon: "palette", keywords: "themes download community share look skins", where: t("Extensions › Themes"),
      run: () => go({ view: "extensions", section: "themes" }) },
    { id: "act:make-extension", title: shown(t("Make an extension")), section: "Actions", icon: "wand", where: t("Extensions"), keywords: "ai chatbot extension plugin addon mod menu page button feature write code create build chatgpt claude",
      run: () => askAi({ kind: "extension" }) },
  );
  list.push({ id: "act:feedback", title: shown(t("Send feedback")), section: "Actions", icon: "help", where: t("Settings › {page}", { page: PAGES.find((p) => p.id === "feedback")!.label }), keywords: "feedback bug report problem suggestion idea contact developer", run: () => openFeedback() });
  if (CAN_TEST && menuTest) {
    list.push({ id: "act:gamecheck", title: shown(t("Test the in-game menu")), section: "Actions", icon: "check", where: settingsWhere("tester"),
      keywords: "test testing tester check this game report send results what worked switching skins menu", run: openGameCheck });
  }
  list.push({ id: "act:xxmi", title: shown(t("Open XXMI Launcher")), section: "Actions", icon: "external", keywords: "xxmi launcher open start run", run: openXxmi });

  if (g) {
    // the Problems tab itself is one of the shell's pages; these are the parts of it
    for (const p of PROBLEM_LISTS) {
      if (p.id === "problems") continue;
      list.push({ id: `problems:${p.id}`, title: p.label, section: "Pages", icon: p.icon, keywords: p.keywords, where: t("Mods › Problems"), run: () => openProblems(p.id) });
    }
    const packs = settingsWhere("packs");
    list.push({ id: "act:import-pack", title: shown(t("Import a .gmod")), section: "Actions", icon: "import", where: packs,
      keywords: "import open gachamod pack file shared friend add mods profiles", run: () => void importPack() });
    list.push({ id: "act:paste-code", title: shown(t("Paste share code")), section: "Actions", icon: "paste", where: packs,
      keywords: "sharecode share code paste clipboard import friend add mods profiles", run: () => void pasteShareCode() });
    if (g.modCount > 0) {
      list.push({ id: "act:copy-code", title: shown(t("Copy share code")), section: "Actions", icon: "link", where: packs,
        keywords: "sharecode share code copy clipboard export send friend library mods profiles", run: () => void copyShareCode({ game: g.id, scope: "game" }) });
    }
    if (g.modCount > 0) {
      list.push({ id: "act:share", title: t("Share {game} library", { game: gameShort(g) }), section: "Actions", icon: "share", hint: ".gmod", where: packs,
        keywords: "export share send friend backup gachamod pack links library mods profiles", run: () => emitApp({ type: "export-pack", game: g.id, scope: "game" }) });
    }
    if (allGames().filter((x) => x.modsDir && x.modCount > 0).length > 1) {
      list.push({ id: "act:share-all", title: shown(t("Share every game")), section: "Actions", icon: "share", hint: ".gmod", where: packs,
        keywords: "export share send friend backup gachamod pack links all games library", run: () => emitApp({ type: "export-pack", game: g.id, scope: "all" }) });
    }
  }
  if (aiShown("useful")) {
    list.push({ id: "ai:theme", title: shown(t("Make a theme with your chatbot")), section: "Actions", icon: "ai", keywords: "ai chatbot theme generate custom colours chatgpt claude",
      run: () => askAi({ kind: "theme", game: g?.id }) });
    if (g) {
      list.push(
        { id: "ai:tidy", title: shown(t("Tidy mod names with your chatbot")), section: "Actions", icon: "ai", keywords: "ai chatbot rename clean names bulk mass chatgpt claude",
          run: () => askAi({ kind: "mods", game: g.id, detail: "clean" }) },
        { id: "ai:chars", title: shown(t("Set mod characters with your chatbot")), section: "Actions", icon: "ai", keywords: "ai chatbot character assign sort bulk",
          run: () => askAi({ kind: "mods", game: g.id, detail: "characters" }) },
      );
    }
  }
  if (g && aiShown("extra")) {
    list.push({ id: "ai:ideas", title: shown(t("Ask your chatbot for mod ideas")), section: "Actions", icon: "ai", keywords: "ai chatbot recommend suggest ideas what to download",
      run: () => { void ideasTask(g.id).then(askAi); } });
  }
  // the English name matches too, whatever language the app is in
  return list.map((c) => (en(c.title) === c.title ? c : { ...c, keywords: `${c.keywords ?? ""} ${en(c.title)}` }));
});
