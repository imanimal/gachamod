// The download queue and local installs. Owner: ONLINE area. Rust: commands/online.rs, runner.rs, install.rs.
// Browsing GameBanana itself is in lib/gamebanana.ts (the API allows CORS, so the UI calls it directly).
import { call, listen } from "../tauri";
import { EVENTS, type GameId, type ModEntry, type ModSource, type ModStates } from "./types";

export interface InstallMeta {
  name?: string | null;
  character?: string | null;
  category?: string | null;
  source?: ModSource | null;
  version?: string | null;
  nsfw?: boolean;
  previewUrl?: string | null;
  /** Update in place: the library id this replaces. */
  replaces?: string | null;
  /** Mods the page says this one needs (`required`), then the ones its text links to. */
  needs?: Array<{ id: number; name: string; required: boolean }>;
  /** The page has another file that can be the mod itself (more than an ini or two). */
  others?: boolean;
  /** What the page says, as plain text, cut to a few thousand letters: a mod you have that is named there is the one a fix is
   *  for. */
  says?: string;
  /** The page says to put the files into another mod's folder. */
  intoOther?: boolean;
  /** Passwords the page gives for its archives. */
  passwords?: string[];
}

export interface Candidate { key: string; label: string; iniCount: number; size: number; preview: string | null; nsfw?: boolean; /** the installed mod's GameBanana page */ page?: number | null }

export interface InstallOutcome { installed: ModEntry[]; needsChoice: Candidate[] | null; notes: string[]; /** separate mods from one file, each installed on its own */ bundle?: boolean;
  /** the game's ShaderFixes folder, when the file had shader fixes that went there */ shaderFixes?: string | null;
  /** the mod whose files the download replaced (a texture from the same mod page), when it only had those */ replacedIn?: ModEntry | null;
  /** nothing in it is a mod for the game's loader: what it is */ elsewhere?: string | null; next?: NextStep | null;
  /** the choice is which installed mod the files go into */ home?: boolean; /** the backup that takes them out again */ undo?: string | null }

/** What gachamod can do with a download that isn't a mod for the loader: put it in the game's own folder, or open the
 *  page of the mod its files belong to. */
export type NextStep = { do: "gameFolder" } | { do: "getMod"; id: number; name: string };

/** An installed mod that is a fix for another one: its inis draw with files only that mod has. */
export interface LooseFix { modId: string; name: string; into: string; intoName: string }

export interface QueueRequest {
  game: GameId; gbModId: number; fileId: number; url: string; fileName: string; size: number; md5?: string | null;
  meta: InstallMeta; thumb?: string | null;
  /** An archive or folder on this PC to install instead of downloading (folders are copied). */
  localPath?: string | null;
  /** The mod's other files, best first, tried in turn when this one has no mod in it. Only for a file gachamod
   *  picked itself (lib/gamebanana.ts bestFile). */
  alternates?: AltFile[];
  /** Files of the same mod that go over this one once it is in (a new .ini for the game's last update). */
  then?: AltFile[];
}

/** Another file of the same GameBanana mod (QueueRequest.alternates). `added` is in seconds. */
export interface AltFile { fileId: number; url: string; fileName: string; size: number; md5?: string | null; added?: number | null }

export type ItemState =
  | { state: "waiting" }
  | { state: "downloading"; received: number; total: number | null }
  | { state: "installing" }
  | { state: "needsChoice"; candidates: Candidate[]; /** looks of the same files, so all of them is no answer */ looks?: boolean;
      /** the mods the files can go into, the likeliest first, and "home:own" for a mod of its own */ home?: boolean }
  | { state: "done"; modIds: string[] }
  | { state: "failed"; message: string }
  | { state: "cancelled" };

export type QueueItem = {
  id: number; req: QueueRequest; addedAt: number; finishedAt: number | null;
  /** The downloaded archive once complete (an item that has it is waiting to install). */
  archive?: string | null;
  /** Nothing in it was a mod for the game's loader, so nothing went in Mods: what it is. */
  elsewhere?: string | null;
  next?: NextStep | null;
  /** Unpacked files kept while a choice is pending. */
  staging?: string | null;
  /** Candidate keys picked for a NeedsChoice item. */
  choose?: string[];
  /** What an install is doing right now. */
  progress?: InstallProgress | null;
  /** Files passed over because they had no mod in them ("enhanced_xingqiu_blend.7z"). */
  skipped?: string[];
} & ItemState;

/** An install's current step ("Unpacking Lucia-Velvet v1.0.zip"), how far along it is (`done` of `total`, 0 total
 *  when unknown), and for a bundle, the mods found in it with how many are in place so far. */
export interface InstallProgress { step: string; done: number; total: number; mods: string[]; placed: number }
/** How far one running item is, between snapshots (runner.rs, events::QUEUE_PROGRESS): bytes for a download, the
 *  step for an install. */
export interface QueueProgress { id: number; received?: number; total?: number | null; progress?: InstallProgress }
export interface QueueSummary { running: number; waiting: number; needsChoice: number; done: number; failed: number }
export interface QueueSnapshot { items: QueueItem[]; summary: QueueSummary }

// Changes don't return the queue: the new snapshot comes as the queue event.
export const queue = {
  get: () => call<QueueSnapshot>("queue_get"),
  /** Returns the new row, or the one already queued for the same file. */
  add: (req: QueueRequest) => call<QueueItem>("queue_add", { req }),
  cancel: (id: number) => call<void>("queue_cancel", { id }),
  retry: (id: number) => call<void>("queue_retry", { id }),
  /** Retry the failed or cancelled rows among `ids` in one go. */
  retryMany: (ids: number[]) => call<void>("queue_retry_many", { ids }),
  remove: (id: number) => call<void>("queue_remove", { id }),
  /** Remove many rows in one go. Rows being installed right now stay and are counted in `skipped`. */
  removeMany: (ids: number[]) => call<{ skipped: number }>("queue_remove_many", { ids }),
  choose: (id: number, keys: string[]) => call<void>("queue_choose", { id, keys }),
  /** Put a download's files in the game's own folder. Returns the line that says so and the backup, for Undo. */
  put: (id: number) => call<[string, string]>("queue_put", { id }),
  onChange: (cb: (s: QueueSnapshot) => void) => listen<QueueSnapshot>(EVENTS.queue, cb),
  /** The running items that moved since the last snapshot or progress event. */
  onProgress: (cb: (p: QueueProgress[]) => void) => listen<QueueProgress[]>(EVENTS.queueProgress, cb),
  /** `home`: they are the mods the files can go into. */
  onVariantsNeeded: (cb: (p: { id: number; game: GameId; name: string; candidates: Candidate[]; home?: boolean }) => void) =>
    listen<{ id: number; game: GameId; name: string; candidates: Candidate[]; home?: boolean }>(EVENTS.variantsNeeded, cb),
};

export const installs = {
  /** Each path becomes a queue item without a download step; results arrive through queue events. */
  local: (game: GameId, paths: string[], choose: string[] = []) => call<InstallOutcome>("install_local", { game, paths, choose }),
  /** Fixes installed as mods of their own, with the mod each belongs in. */
  looseFixes: (game: GameId) => call<LooseFix[]>("fixes_loose", { game }),
  /** Put one into its mod and its own folder in the trash. Undo: the backup `undo`, the folder from the trash, then `was`. */
  moveFixIn: (game: GameId, id: string, into: string) => call<{ undo: string | null; was: ModStates; notes: string[] }>("fix_move_in", { game, id, into }),
};
