// Shared shapes that cross from Rust (crates/gacha-core/src/model.rs and friends). camelCase, as serde sends them.
// Change a shape only together with its Rust twin (docs/spec.md, "Shared contract").
import { tb } from "../i18n";

/** `brief` and `detail` come when `message` has a raw part (an OS error, a path): a toast shows `brief` and keeps
 *  `detail` behind its expand (ui/toast.tsx), while `message` stays whole for the log. */
export interface ApiError { kind: string; message: string; brief?: string; detail?: string }
/** An error's message as the backend wrote it, in English. For code that goes by the words. */
export const errorEnglish = (e: unknown): string =>
  typeof e === "object" && e && "message" in e ? String((e as ApiError).message) : String(e);
/** An error's message in the user's language, for showing. */
export const errorText = (e: unknown): string => tb(errorEnglish(e));
export const errorKind = (e: unknown): string =>
  typeof e === "object" && e && "kind" in e ? String((e as ApiError).kind) : "unknown";

export type GameId = string;

export interface GameState {
  id: GameId;
  name: string;
  short: string;
  /** "GIMI", "SRMI", "ZZMI", "WWMI", "HIMI", "EFMI", or "3DMigoto" for community loaders. */
  importer: string;
  /** XXMI Launcher supports this game's importer. */
  xxmi: boolean;
  gamebananaId: number;
  /** GameBanana category whose children are the characters. */
  gbCharacterCategory: number | null;
  accent: string;
  theme: string;
  installed: boolean;
  gameDir: string | null;
  importerDir: string | null;
  modsDir: string | null;
  /** `modsDir` is saved but isn't on disk: moved, deleted, or on a drive that isn't plugged in. */
  modsMissing?: boolean;
  viaXxmi: boolean;
  importerVersion: string | null;
  importerLatest: string | null;
  /** Play installs `importerLatest` first. */
  importerUpdates?: boolean;
  shown: boolean;
  running: boolean;
  /** Its process is there, shows no window and does nothing. */
  hung?: boolean;
  /** While it runs: what it has of its mods and of the skin menu. lib/running.ts reads it. */
  now?: GameNow | null;
  modCount: number;
  enabledCount: number;
  /** The key that reloads mods in the game (d3dx.ini reload_config), like "F10". Empty for a game that has none. */
  reloadKey: string;
  /** Where to get the community mod loader, from the remote game data (curated/games.json). */
  loaderUrl?: string | null;
  /** The mod loader seen in the game's folder, for a game with .pak mods that needs one (gacha-core paks.rs). */
  loaderSeen?: string | null;
  /** gachamod set that loader up (gacha-core paks/sigcheck.rs). */
  loaderOwn?: boolean;
}

/** gacha-core model.rs GameNow. `without`: it runs without its mod loader ("outside": it wasn't started here, "loader": it was, "old": the
 *  loader doesn't know this version of the game). `menu`: the key that opens the skin menu in it, `menuKnown`: the player has used that menu
 *  before, `menuBlocked`: the key can't open it. `admin`: it runs as administrator and gachamod doesn't. */
export interface GameNow { without: "outside" | "loader" | "old" | null; modsIn: boolean; menu: string | null; menuKnown: boolean; menuBlocked: boolean; admin: boolean }

export interface ModSource {
  site: "gamebanana" | string;
  modId: number;
  fileId: number | null;
  url: string;
  submitter: string | null;
  fileName: string | null;
  remoteUpdated: number | null;
}

export interface ModEntry {
  id: string;
  game: GameId;
  name: string;
  folder: string;
  relPath: string;
  path: string;
  /** On as the player sees it. A live skin that isn't the one showing is off (see `standby`). */
  enabled: boolean;
  /** A live skin that isn't the one showing: its folder stays on so turning it on switches in game at once. */
  standby?: boolean;
  character: string | null;
  group: string | null;
  source: ModSource | null;
  version: string | null;
  installedAt: number;
  sizeBytes: number;
  fileCount: number;
  iniCount: number;
  preview: string | null;
  /** A small copy of a local `preview` for cards and lists, or null when the full one should show. The drawer and
   *  the lightbox use `preview`. */
  thumb?: string | null;
  tags: string[];
  notes: string | null;
  favorite: boolean;
  nsfw: boolean;
  hasKeys: boolean;
  conflicts: number;
  updateAvailable: boolean;
  /** The preview is one the user picked (library.setPreview). Missing on rows from before it existed. */
  customPreview?: boolean;
  /** Folders inside it with their own inis, each switched on or off in its details (library.parts). */
  parts?: number;
  /** The mod this one is a sub-mod of: an add-on that goes with it. It never counts as clashing with it, turns off
   *  with it, and turning it on turns the parent on too. */
  parent?: string | null;
  /** The official outfit the mod needs equipped in game (an id from crates/gacha-core/data/characters/outfits.json,
   *  see lib/outfits.ts), null for the character's usual look or when unsure. */
  outfit?: string | null;
  /** The user picked `outfit` (or the usual look) from the mod's menu. */
  outfitSet?: boolean;
  /** Left out of fixes that run on many mods at once or by themselves (Fix all, game update fixes, fixer tools). A
   *  fix started on this one mod still runs. */
  noAutoFix?: boolean;
  /** The player took its GameBanana page away: none is found for it by itself (lib/findPage.ts). */
  noPage?: boolean;
  /** It brings a program or script that runs in the game (gacha-core paks/code.rs). */
  code?: boolean;
  /** And no .pak set beside it. */
  codeOnly?: boolean;
  /** Its files go somewhere else than Mods while it is on (gacha-core placed.rs). */
  goes?: Goes;
  /** A library other mods call into (RabbitFX, KatMatcapFX), by its name. It has no character and clashes with nothing. */
  library?: string;
}

/** "files": over files in the game's folder. "sounds": into its sound packages. "settings": lines in its settings files. "eff":
 *  Endfield Framework's folder for mods. "reshade": gachamod's ReShade presets. */
export type Goes = "files" | "sounds" | "settings" | "eff" | "reshade";

export interface ModChange {
  changed: ModEntry[];
  removed: string[];
  notes: string[];
  /** Other mods whose Conflict count moved. Missing when the backend didn't count them again. */
  recounted?: { id: string; conflicts: number }[];
  /** Missing when no mod was turned on or off. */
  states?: StateChange;
}

/** The mods a change touched as they were before and after it, for its Undo and Redo: `library.putStates` takes either
 *  back as it came (gacha-core library/states.rs). */
export interface StateChange { was: ModStates; now: ModStates }
export interface ModStates { mods: ModState[]; liveAll?: boolean }
export interface ModState { id: string; name: string; on: boolean; standby?: boolean; offWithParent?: boolean; live?: [number, number] }

export interface Character {
  name: string;
  gbCategoryId: number | null;
  icon: string | null;
  modCount: number;
  enabledCount: number;
}

/** What an owned-characters import did (owned.rs). */
export interface OwnedImport {
  /** The game the characters went to. A file that clearly belongs to one game (a GOOD export) goes there. */
  game: GameId;
  /** What the file was read as, like "GOOD", "Enka.Network profile" or "list of names". */
  format: string;
  /** Newly marked as owned. Undo clears these. */
  added: string[];
  /** Found but already marked. */
  already: number;
  /** Names that matched no character. */
  unknown: string[];
}

/** Other mod managers' details found in a Mods folder (managers.rs): JASM, XXMM, FlairX, EMMM and others. */
export interface ForeignInfo {
  managers: Array<{ manager: string; mods: number }>;
  /** Mods whose details an import would add to (name, character, link, picture). */
  fillable: number;
}

/** A mod's details before an import changed them. Only for passing back to Undo. */
export interface SidecarBack { rel: string; sidecar: unknown }

export interface ForeignImport { changed: number; managers: string[]; undo: SidecarBack[]; notes: string[] }

/** A mod another manager kept as one that is several mods here (library/splits.rs), and what it becomes. */
export interface Split {
  /** The folder they share, from Mods: what `putTogether` and `leaveSplits` take. */
  folder: string; name: string; character: string | null; preview: string | null; page: number | null; nsfw: boolean;
  /** `now`: it's on. `on`: it will be on with the mod. A second look of the same thing isn't, nor one that was off by hand. */
  parts: Array<{ id: string; name: string; now: boolean; on: boolean }>;
  /** Icon packs in the folder, which stay mods of their own. */
  apart: string[];
}
/** `mods`: the ids of the mods it made. `undo` is only for passing back. */
export interface SplitsDone { mods: string[]; notes: string[]; undo: unknown[] }

export interface Profile {
  id: number;
  game: GameId;
  name: string;
  /** "icon:<name>" (a line icon), "img:<path>" or "char:<Character name>". Older versions stored an emoji, which
   *  profileIconValue() in screens/profiles/ProfileIcon.tsx reads as a line icon. */
  icon: string | null;
  color: string | null;
  banner: string | null;
  description: string | null;
  active: boolean;
  modCount: number;
  createdAt: number;
  updatedAt: number;
  /** In-game hotkey that switches to this profile, like "Ctrl+Alt+1". */
  hotkey: string | null;
  /** The user hid it: only the Profiles page lists it while it isn't in use (`shownProfiles`). */
  hidden: boolean;
}

/** An earlier version of a profile: which mods it had on before a change. Rust: profiles::ProfileVersion. */
export interface ProfileVersion {
  id: number;
  profileId: number;
  /** When the change that replaced it was made (unix seconds). */
  at: number;
  /** What replaced it: one or two mods turned on or off ("toggle"), more ("mods"), option values saved when switching
   *  away ("switch"), the mods on now saved into it ("capture"), or an earlier version put back ("restore"). */
  why: "toggle" | "mods" | "switch" | "capture" | "restore";
  /** Installed mods on in it. */
  mods: number;
  /** Installed mods that went in after it, and that came out, by name. */
  added: string[];
  removed: string[];
  /** Saved option values changed after it. */
  options: boolean;
}

/** `hotkey: ""` clears it. */
export interface ProfilePatch { name?: string; icon?: string; color?: string; banner?: string; description?: string; hotkey?: string; hidden?: boolean }

/** Event names (model.rs, events). */
export const EVENTS = {
  libraryChanged: "library-changed",
  appLog: "app-log",
  queue: "queue",
  queueProgress: "queue-progress",
  variantsNeeded: "variants-needed",
  gameState: "game-state",
  gameHung: "game-hung",
  gameNow: "game-now",
  gameLauncher: "game-launcher",
  translateProgress: "translate-progress",
  switcherProgress: "switcher-progress",
  gameSwitching: "game-switching",
  graphicsProgress: "graphics-progress",
  pakLoaderProgress: "pak-loader-progress",
  codeMods: "code-mods",
  reloadWaiting: "reload-waiting",
  modsReload: "mods-reload",
  thumbsMade: "thumbs-made",
  workProgress: "work-progress",
  deepLink: "deep-link",
  openFile: "open-file",
  toast: "toast",
  packProgress: "pack-progress",
  gbAccount: "gb-account",
  go: "app-go",
} as const;
