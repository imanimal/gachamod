// Every card: its words (docs/brand/brand.md has them; change them there first), its colours and which piece of which
// capture it shows. cards.js draws them, render.mjs takes their pictures.
import { LOOKS, DEFAULT_LOOK } from "./games.js";

/** The words of each kind of card: the title in one row or, where the panel is on the right, two, and the line. */
const WORDS = {
  en: {
    install: ["Installing mods", "GameBanana is in the app. Press Install and the mod's on."],
    swap: ["Changing\nskins", "F7 opens a menu over the game. Pick a skin and your character's wearing it."],
    toggles: ["Toggles", "Set a mod up once,\nand everything's still\nlike that next time\nyou play."],
    fix: ["After\na patch", "Patches break mods. gachamod shows you which ones, and fixes the ones that can be fixed."],
    move: ["Switching managers", "From JASM, XXMM, IMM and 28 more, in one click."],
    profiles: ["Profiles", "Save what you've got on, and switch between setups with a hotkey."],
    keys: ["Keys", "F8 lists every key of every mod you've got on. You can change them there, too."],
    // each game's own count (docs/managers.md); XXMM doesn't do Endfield, and two managers do HI3
    "gi-move": ["Switching managers", "From JASM, XXMM, IMM and 15 more, in one click."],
    "hsr-move": ["Switching managers", "From JASM, XXMM, IMM and 13 more, in one click."],
    "zzz-move": ["Switching managers", "From JASM, XXMM, IMM and 19 more, in one click."],
    "ww-move": ["Switching managers", "From JASM, XXMM, IMM and 12 more, in one click."],
    "ef-move": ["Switching managers", "From JASM, IMM, Hestia and 6 more, in one click."],
    "hi3-move": ["Switching managers", "From FlairX and Nahida Desktop, in one click."],
    "sp-move": ["Switching managers", "From Aurora, Silverium and Silver Palace Mod Manager, in one click."],
    "nte-move": ["Switching managers", "From Aurora, in one click."],
    // the menu is off there until it's turned on
    "sp-swap": ["Changing\nskins", "F7 opens a menu over the game. Pick a skin and your character's wearing it. Turn it on in Settings first."],
    storage: ["Storage", "See what takes up disk space, and clear out what you don't need."],
    downloads: ["Slow downloads", "A download that stays slow moves to another GameBanana server and carries on."],
    foryou: ["Mods for you", "Picked from the characters you have mods for and the creators you follow."],
    reshade: ["ReShade", "Filters over the picture. You paste one line into XXMI Launcher, once."],
    // the .pak games take ReShade and OptiScaler straight into their folder
    "sp-reshade": ["ReShade, OptiScaler", "Filters over the picture and another upscaler, both set up from the app."],
    "nte-reshade": ["ReShade, OptiScaler", "Filters over the picture and another upscaler, both set up from the app."],
    "sp-themes": ["Themes", "The app looks like Silver Palace's own menus, in dark or light."],
    "nte-themes": ["Themes", "The app looks like NTE's own menus, in dark or light."],
  },
  "zh-CN": {
    install: ["Mod 一键安装", "在软件里直接逛 GameBanana，点一下“安装”，Mod 就启用了。"],
    swap: ["游戏里\n直接换皮肤", "按 F7，选一款皮肤，\n当场就换好。"],
    toggles: ["切换项\n不用重设", "Mod 调好一次，\n下次玩还是你调好的样子。"],
    fix: ["修好失效\n的 Mod", "游戏更新弄坏了哪些 Mod，\n它会找出来，\n能修的直接修好。"],
    move: ["旧 Mod 一键搬过来", "支持 JASM、XXMM、IMM 等 28 款管理器，点一下就行。"],
    "gi-move": ["旧 Mod 一键搬过来", "支持 JASM、XXMM、IMM 等 18 款管理器，点一下就行。"],
    "zzz-move": ["旧 Mod 一键搬过来", "支持 JASM、XXMM、IMM 等 22 款管理器，点一下就行。"],
    "ww-move": ["旧 Mod 一键搬过来", "支持 JASM、XXMM、IMM 等 15 款管理器，点一下就行。"],
    "ef-move": ["旧 Mod 一键搬过来", "支持 JASM、IMM、Hestia 等 9 款管理器，点一下就行。"],
    profiles: ["整套 Mod 一键切换", "把 Mod 存成配置，按一个快捷键全部换掉。"],
    keys: ["所有按键\n一张表", "按 F8 查看已启用 Mod 的\n全部按键，哪个都能改。"],
  },
};

/** The rows of a cover's title, under the name. */
const NAMES = {
  gi: { en: "Genshin\nImpact", "zh-CN": "原神" },
  hsr: { en: "Honkai:\nStar Rail" },
  zzz: { en: "Zenless\nZone Zero", "zh-CN": "绝区零" },
  ww: { en: "Wuthering\nWaves", "zh-CN": "鸣潮" },
  ef: { en: "Arknights:\nEndfield", "zh-CN": "终末地" },
  hi3: { en: "Honkai\nImpact 3rd" },
  pgr: { en: "Punishing:\nGray Raven" },
  p5x: { en: "Persona 5:\nThe Phantom X" },
  gf2: { en: "Girls'\nFrontline 2" },
  idv: { en: "Identity V" },
  ss: { en: "Stella\nSora" },
  sp: { en: "Silver\nPalace" },
  nte: { en: "Neverness\nto Everness" },
};

/** The community games have no look on the website: a dark ground, the app's colour for the game and a quiet third. */
const COMMUNITY = {
  pgr: { shader: ["#140c0e", "#c9342f", "#5b6675"], lid: "#f0554e" },
  p5x: { shader: ["#120a0b", "#d4101f", "#3a3d44"], lid: "#ff3b45" },
  gf2: { shader: ["#0f1212", "#c98a2b", "#3f6a63"], lid: "#f0a33a" },
  idv: { shader: ["#12100e", "#8f7c4c", "#4a3f52"], lid: "#cdb985" },
  ss: { shader: ["#0c1220", "#4c8fe0", "#8fc7b0"], lid: "#7fb7ff" },
};
export const lookOf = (game) => LOOKS.find((l) => l.id === game) ?? COMMUNITY[game] ?? DEFAULT_LOOK;

/** The cards of each game, in the gallery's order. Fixes: only the games whose fix data is current. The skin menu and
 *  the key list need switching in game, which is on by default in every XXMI game. In Silver Palace the menu is a
 *  setting, and its card says so. Silver Palace and NTE read .pak mods: no toggles, no keys, no fixes. The covers people see
 *  are covers.mjs's. */
export const KINDS = {
  gi: ["cover", "install", "swap", "toggles", "move", "profiles", "keys", "storage", "downloads", "foryou", "reshade"],
  zzz: ["cover", "install", "swap", "toggles", "fix", "move", "profiles", "keys", "storage", "downloads", "foryou", "reshade"],
  hsr: ["cover", "install", "toggles", "move", "profiles", "storage", "downloads", "foryou", "reshade"],
  ww: ["cover", "install", "toggles", "fix", "move", "profiles", "storage", "downloads", "foryou", "reshade"],
  ef: ["cover", "install", "toggles", "move", "profiles", "storage", "downloads", "foryou", "reshade"],
  hi3: ["cover", "install", "toggles", "move", "profiles", "storage", "downloads", "foryou", "reshade"],
  pgr: ["cover", "install", "profiles"], p5x: ["cover", "install", "profiles"], gf2: ["cover", "install", "profiles"],
  idv: ["cover", "install", "profiles"], ss: ["cover", "install", "profiles"],
  sp: ["cover", "install", "swap", "move", "profiles", "themes", "storage", "downloads", "foryou", "reshade"], nte: ["cover", "install", "move", "profiles", "themes", "storage", "downloads", "foryou", "reshade"],
};
const IN = { en: Object.keys(KINDS), "zh-CN": ["gi", "zzz", "ww", "ef"] };

/** The piece of the app on each kind of card. Two layouts: the panel on the right, or `wide`, along the bottom under a
 *  title in one row. `at`: a part of the capture (its `boxes` in captures/index.json) and how far left and above it the
 *  piece starts, in page pixels. `scale`: how much it's enlarged; without one the part fills the box's width. `box`:
 *  [left, top, width, height] on the card; past an edge it runs off it. `pieces`: several, back to front. */
const PIECE = {
  cover: { shot: "card-cover", at: ["page", 0, 0], scale: 1.85, box: [876, 84, 1406, 1200] },
  install: { wide: true, shot: "card-install", at: ["grid", 12, 12], box: [88, 376, 1424, 700] },
  swap: { shot: "card-swap", at: ["second", 9, 9], scale: 2.2, box: [756, 72, 785, 1000] },
  toggles: { shot: "card-toggles", at: ["drawer", 0, 0], scale: 2.12, box: [572, 72, 986, 1000] },
  fix: { shot: "card-fix", at: ["list", 14, 10], scale: 1.92, box: [640, 72, 918, 1000] },
  move: { wide: true, shot: "card-move", at: ["rows", 14, 6], box: [88, 376, 1424, 700] },
  profiles: { wide: true, shot: "card-profiles", at: ["grid", 9, 9], box: [88, 376, 1424, 700] },
  keys: { shot: "card-keys", at: ["who", 14, 14], scale: 2.25, box: [740, 72, 1000, 1000] },
  storage: { wide: true, pieces: [
    { shot: "card-storage", at: ["head", 14, 12], box: [88, 376, 1424, 158] },
    { shot: "card-storage", at: ["rows", 14, 2], box: [88, 558, 1424, 500] },
  ] },
  downloads: { wide: true, shot: "card-downloads", at: ["view", 0, -132], box: [88, 376, 1424, 700] },
  foryou: { wide: true, shot: "card-foryou", at: ["grid", 12, 12], box: [88, 376, 1424, 700] },
  reshade: { wide: true, shot: "card-reshade", at: ["panel", 0, 0], box: [88, 376, 1424, 700] },
  themes: { pieces: [
    { shot: "card-look-light", at: ["page", 0, 0], scale: 1.5, box: [860, 72, 1000, 700] },
    { shot: "card-look", at: ["page", 0, 0], scale: 1.5, box: [680, 316, 1000, 1000] },
  ] },
};
/** Where one card's piece differs from its kind's: by game, or by game and language. */
const OWN = {
  // both panels, one under the other
  "sp-reshade": { pieces: [{ shot: "card-reshade", at: ["panel", 0, 0], box: [88, 376, 1424, 212] }, { shot: "card-reshade", at: ["opti", 0, 0], box: [88, 604, 1424, 380] }] },
  "nte-reshade": { pieces: [{ shot: "card-reshade", at: ["panel", 0, 0], box: [88, 376, 1424, 212] }, { shot: "card-reshade", at: ["opti", 0, 0], box: [88, 604, 1424, 380] }] },
  // two managers: a panel that ends under them
  "hi3-move": { box: [88, 424, 1424, 356] },
  // its rows sit lower
  "zzz-toggles": { scale: 2.085, box: [588, 72, 970, 1000] },
  // the list beside the skins comes along: a character has two at most
  "sp-swap": { shot: "card-menu", at: ["page", 0, -47], scale: 1.9, box: [656, 72, 1000, 1000] },
  // one manager and the game's folder: a panel that ends under them
  "nte-move": { box: [88, 424, 1424, 262] },
  "sp-move": { box: [88, 376, 1424, 440] },
  // GameBanana has two mods for it
  "ss-install": { scale: 2.3, box: [88, 376, 950, 700] },
};

export function card(id, lang = "en") {
  const [game, , kind] = id.split(/-(\d+)-/);
  const n = KINDS[game].indexOf(kind), look = lookOf(game), all = WORDS[lang];
  const [title, line] = kind === "cover" ? [NAMES[game][lang] ?? NAMES[game].en, null] : all[`${game}-${kind}`] ?? all[kind];
  const p = { ...PIECE[kind], ...OWN[`${game}-${kind}`], ...OWN[`${game}-${kind}-${lang}`] };
  return { id, game, kind, title, line, wide: p.wide, colors: look.shader, lid: look.lid, seed: 3.7 + n * 1.31 + Object.keys(KINDS).indexOf(game) * .57,
    size: [1600, 900], pieces: (p.pieces ?? [p]).map((x) => ({ ...x, shot: `${game}-${x.shot}` })) };
}

// a kind without words in a language has no card there
export const cards = (lang = "en") => IN[lang].flatMap((game) => KINDS[game].flatMap((kind, i) => (kind === "cover" || WORDS[lang][`${game}-${kind}`] || WORDS[lang][kind] ? [card(`${game}-${i + 1}-${kind}`, lang)] : [])));

/** The pictures outside the galleries, for gachamod itself: link previews, GitHub, the README, Ko-fi. The name with what
 *  it is, the headline, and Home in three games' themes, back to front. `words`: [left, top, size against the 1600 card]. */
const banner = (id, file, size, words, windows) => ({ id, file, size, words, kind: "banner", title: "Pick a skin.\nPress Play.", label: "The mod manager\nfor gacha games", line: null, seed: 5.2,
  colors: [DEFAULT_LOOK.shader[2], DEFAULT_LOOK.shader[0], DEFAULT_LOOK.shader[1]], lid: DEFAULT_LOOK.lid, grain: 0.012,
  pieces: ["ef", "gi", "zzz"].map((game, i) => ({ shot: `${game}-card-cover`, at: ["page", 0, 0], scale: windows.scale, radius: windows.radius,
    box: [windows.left + (2 - i) * windows.step[0], windows.top + (2 - i) * windows.step[1], 760 * windows.scale, 640 * windows.scale] })) });
export const banners = [
  banner("og", "site/public/og.png", [1200, 630], [64, 176, .75], { left: 676, top: 206, step: [80, -68], scale: 1.4, radius: 20 }),
  banner("github-social", "docs/brand/out/github-social.png", [1280, 640], [72, 172, .8], { left: 728, top: 210, step: [84, -68], scale: 1.45, radius: 20 }),
  banner("readme-banner", "docs/brand/readme-banner.png", [1600, 600], [88, 134, .92], { left: 830, top: 196, step: [100, -62], scale: 1.6, radius: 24 }),
  banner("kofi-cover", "docs/brand/out/kofi-cover.png", [1200, 400], [64, 80, .66], { left: 610, top: 140, step: [84, -48], scale: 1.4, radius: 18 }),
];

export const find = (id, lang) => banners.find((b) => b.id === id) ?? card(id, lang);
