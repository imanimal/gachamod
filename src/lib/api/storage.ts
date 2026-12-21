// Settings › Storage: where disk space goes and the cleanups it offers (src-tauri commands/storage.rs, gacha-core
// storage.rs). Owner: SYSTEM area.
import { call, listen } from "../tauri";
import type { GameId, ModChange } from "./types";

/** Something on disk. Keys and categories are listed in gacha-core storage.rs (`Item`, `category_of`). The page adds one
 *  of its own, "browser-cache" (what the window keeps in its saved page data, lib/cacheKeys.ts). */
export interface StorageItem {
  key: string;
  /** "on", "off", "trash", "downloads", "backups", "loader", "others" or "app". */
  category: StorageCategory;
  bytes: number;
  /** Mods for mods, entries for the trash and backups, files for the rest. */
  count: number;
  path: string | null;
  /** The other manager's name, for "others". */
  name: string | null;
}

export type StorageCategory = "on" | "off" | "trash" | "downloads" | "backups" | "loader" | "others" | "app";

export interface StorageGame { game: GameId; bytes: number; items: StorageItem[] }

export interface StorageMod {
  id: string;
  game: GameId;
  name: string;
  character: string | null;
  enabled: boolean;
  bytes: number;
  files: number;
  path: string;
  installedAt: number;
  /** The mod's picture, a local path or a URL (ModEntry.preview). `thumb` is its small copy when there is one. */
  preview: string | null;
  thumb: string | null;
  nsfw: boolean;
}

export interface StorageCharacter { game: GameId; name: string | null; bytes: number; mods: number; enabled: number }

export interface StorageDuplicate {
  game: GameId;
  /** "same": the same files. "download": the same GameBanana file installed twice, with files that differ now. */
  kind: "same" | "download";
  keep: string;
  remove: string[];
  bytes: number;
}

export interface StorageReport {
  total: number;
  games: StorageGame[];
  app: StorageItem[];
  mods: StorageMod[];
  characters: StorageCharacter[];
  duplicates: StorageDuplicate[];
  trashDays: number;
  trashOverdue: number;
  keepArchives: boolean;
  /** Every folder was measured. False for the quick pass or a measure paused before the end (the page measures again). */
  complete: boolean;
  measuredAt: number;
}

/** What a measure is reading now. */
export interface StorageStep {
  step: "mods" | "data" | "loader" | "copies" | "others" | "xxmi";
  game: GameId | null;
  /** Steps done before this one, of `total`. */
  done: number;
  total: number;
}

/** "Clear unused mods after" (gacha-core storage/cleanup.rs `Unused`). */
export interface UnusedSetting {
  /** 0 for Never, else 30, 60, 90 or 180. */
  days: number;
  /** When it was first turned on: mods with no record count as used from then. */
  since: number | null;
  /** The person said yes to the first list, so the daily run moves mods without asking. */
  allowed: boolean;
  lastRun: number | null;
  /** When gachamod started keeping track of when mods are on. */
  tracked: number | null;
}

/** Why the cleanup offers a mod. "unused": not turned on for `days` days. "copy": the same mod as `other`, which stays
 *  (`detail` "same" or "download"). "older": `other` is a newer version. "broken": `detail` says what's missing. */
export interface CleanupReason { kind: "unused" | "copy" | "older" | "broken"; days: number | null; other: string | null; otherName: string | null; detail: string | null }

export interface CleanupCandidate {
  game: GameId;
  id: string;
  name: string;
  character: string | null;
  enabled: boolean;
  bytes: number;
  path: string;
  installedAt: number;
  /** The last time it was seen on, when known. */
  lastOn: number | null;
  preview: string | null;
  thumb: string | null;
  nsfw: boolean;
  favorite: boolean;
  reasons: CleanupReason[];
}

/** What the daily run did. `ask`: nothing moved, the page shows `candidates` and asks. */
export interface CleanupAuto { days: number; ask: boolean; keepsFiles: boolean; candidates: CleanupCandidate[]; moved: Array<{ game: GameId; change: ModChange }> }

/** What `storage.clear` deletes (gacha-core storage.rs `clear`). "webview" is deleted at the next start. */
export type StorageClearKind = "thumbs" | "cache" | "staging" | "icons" | "log" | "originals" | "originals-gone"
  | "extension-data" | "extension-data-gone" | "media-unused" | "logs-old" | "setup" | "nrmm-trash" | "webview"
  /** The window's cache over its limit, trimmed at the next start (0 when it fits). */
  | "webview-trim";

export const storage = {
  /** `full` false reads the library only (instant); true measures every folder and compares copies. */
  measure: (full: boolean) => call<StorageReport>("storage_measure", { full }),
  /** Stop a full measure; it comes back with what it has. */
  cancel: () => call<void>("storage_cancel"),
  /** Copies go to the app's trash, kept at least 10 minutes so Undo works. */
  removeCopies: (game: GameId, ids: string[]) => call<ModChange>("storage_remove_copies", { game, ids }),
  /** Kept archives of one game (or every game with null) go to the Recycle Bin. Returns the bytes moved. */
  recycleArchives: (game: GameId | null) => call<number>("storage_recycle_archives", { game }),
  /** Delete something gachamod can make again, or a copy with no use. Returns the bytes freed (for "webview", the bytes the
   *  next start frees). `game` scopes "log", "originals" and "originals-gone"; null means every game. */
  clear: (kind: StorageClearKind, game: GameId | null) => call<number>("storage_clear", { kind, game }),
  onProgress: (cb: (s: StorageStep) => void) => listen<StorageStep>("storage-progress", cb),
  /** "Clear unused mods after": read it, or set the days (0 for Never) and whether the daily run may move mods without asking. */
  unused: (days?: number, allowed?: boolean) => call<UnusedSetting>("storage_unused", { days: days ?? null, allowed: allowed ?? null }),
  /** Mods cleanup's list, biggest first. `days` 0 leaves out mods that weren't turned on for a while. */
  cleanupList: (days: number, game: GameId | null) => call<CleanupCandidate[]>("storage_cleanup_list", { days, game }),
  /** The daily run of "Clear unused mods after". Does nothing when it's Never or it already ran today. */
  cleanupAuto: () => call<CleanupAuto>("storage_cleanup_auto"),
};
