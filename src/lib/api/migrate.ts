// Moving from other mod managers: their mods kept outside Mods, presets and details. Owner: MODTOOLS area.
// Rust: commands/migrate.rs over migrate.rs (docs/spec.md, "Moving from other managers").
import { call } from "../tauri";
import type { GameId, ModState, SidecarBack } from "./types";
import type { QueueRequest } from "./online";

/** Another manager found for a game. */
export interface OtherManager {
  /** "jasm", "xxmm", "peaky" ... (pass it back to `migrate.import`). */
  id: string;
  name: string;
  /** Its settings file or folder. */
  place: string;
  /** Its own folder of mods outside Mods. */
  library: string | null;
  /** Its mods gachamod already sees in Mods. */
  inside: number;
  /** Its mods outside Mods that gachamod can't see. */
  outside: number;
  /** Disk space a copy of those takes. */
  outsideBytes: number;
  presets: number;
  /** Its mods in Mods it knows more about than gachamod (a name, whose it is, its page). Only counted when it has
   *  nothing else to bring in. */
  details: number;
  /** What it is set to that gachamod has a place for, and the player hasn't set here (lib/bringSettings.ts has the words). */
  settings?: TakenSetting[];
  /** Arguments it starts the game with. They come along only with `MigrateOptions.args`. */
  args?: string | null;
  /** What the player has in there that gachamod has no place for ("commands", "pinned"). */
  left?: string[];
  /** No manager: a loader's folder, or a Mods folder without one, that somebody filled by hand. `name` is the end of its path. */
  folder?: boolean;
  /** Open right now: import refuses until it closes. */
  running: boolean;
  notes: string[];
}

/** `key`: kept by the window under this name in localStorage. */
export interface TakenSetting { what: string; value: string; count: number; key?: string }

/** "copy" keeps the other manager working; "move" empties its folder and replaces its links with the real folders. */
export type MigrateMode = "copy" | "move";
/** `args`: the player ticked its launch arguments. `lang`: the language on screen. */
export interface MigrateOptions { mode: MigrateMode; picked?: string | null; args?: boolean; lang?: string }
/** What an import changed in gachamod's settings. `window`: for this window to keep, [key, value]. */
export interface SettingsBack { keys: unknown[]; window: Array<[string, string]>; files: Array<[string, string]>; xxmiArgs: string | null }

export interface Placed { id: string; others?: string[]; names?: string[]; at: string; from: string; moved: boolean; link: string | null; lay?: string[] }
export interface MigrateUndo { game: GameId; manager: string; placed: Placed[]; profiles: number[]; sidecars: SidecarBack[]; turnedOff: ModState[]; valued?: string[]; shared?: [string, string][]; pictures?: string[]; same?: string[]; settings?: SettingsBack }
export interface MigrateResult {
  manager: string; added: string[]; profiles: string[]; notes: string[]; undo: MigrateUndo;
  /** Mods the presets name that aren't on this PC but are on GameBanana. Already in their profiles; nothing is
   *  queued until `migrate.download` gets them. */
  downloads: QueueRequest[];
  /** The settings that came along. */
  settings?: TakenSetting[];
}

export const migrate = {
  /** `picked`: a folder or file the user chose (SkinSelectImpact's folder, Fairy's Secret Folder's backup). */
  detect: (game: GameId, picked?: string | null) => call<OtherManager[]>("migrate_detect", { game, picked: picked ?? null }),
  import: (game: GameId, manager: string, options: MigrateOptions) => call<MigrateResult>("migrate_import", { game, manager, options }),
  /** Takes an import back; returns notes about anything left where it is. */
  undo: (undo: MigrateUndo) => call<string[]>("migrate_undo", { undo }),
  /** Queues an import's `downloads`. `notes` name the mods GameBanana no longer has. */
  download: (downloads: QueueRequest[]) => call<{ queued: number; notes: string[] }>("migrate_download", { downloads }),
};
