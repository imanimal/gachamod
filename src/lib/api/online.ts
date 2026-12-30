// The download queue and local installs. Owner: ONLINE area. Rust: commands/online.rs, runner.rs, install.rs.
// Browsing GameBanana itself is in lib/gamebanana.ts (the API allows CORS, so the UI calls it directly).
import { call, listen } from "../tauri";
import { EVENTS, type GameId, type Goes, type ModEntry, type ModSource, type ModStates } from "./types";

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
  /** The player wants files once more that are in Mods already. */
  again?: boolean;
  /** Passwords the page gives for its archives. */
  passwords?: string[];
  /** What the mod's notes say once it is in: the tool page it came from, whose number is no mod's. */
  notes?: string | null;
  /** A library the backend fetched because the mod `neededBy` calls it: its namespace. */
  library?: string | null; neededBy?: string | null;
}

export interface Candidate { key: string; label: string; iniCount: number; size: number; preview: string | null; nsfw?: boolean; /** the installed mod's GameBanana page */ page?: number | null;
  /** the ones with the same number are versions of the same thing, so only one of them can show; the author's main one first */ group?: number }

export interface InstallOutcome { installed: ModEntry[]; needsChoice: Candidate[] | null; notes: string[]; /** separate mods from one file, each installed on its own */ bundle?: boolean;
  /** the game's ShaderFixes folder, when the file had shader fixes that went there */ shaderFixes?: string | null;
  /** the mod whose files the download replaced (a texture from the same mod page), when it only had those */ replacedIn?: ModEntry | null;
  /** nothing in it is a mod for the game's loader: what it is */ elsewhere?: string | null; next?: NextStep | null;
  /** the choice is which installed mod the files go into */ home?: boolean; /** the backup that takes them out again */ undo?: string | null }

/** What gachamod can do about a download that didn't go in, or needs something more: get the mod its files belong to, open the page
 *  of something else, pick the game's folder, show the settings for ReShade or Mods, Problems. "gameFolder" is from an older
 *  gachamod: installing it again puts the files there. */
export type NextStep = { do: "gameFolder" | "pickGame" | "reShade" | "problems" } | { do: "getMod"; id: number; name: string } | { do: "otherGame"; game: GameId } | { do: "open"; url: string; name: string };

/** A mod that somebody put into the game's folder by hand. */
export interface ByHand { name: string; path: string; goes: Goes }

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
  /** For a file the player picked: the mod's main one, which goes in first when this one goes over it. */
  main?: AltFile | null;
  /** The player put this file in the place of the one the mod in `meta.replaces` has. Else it is an update of it. */
  swap?: boolean;
}

/** Another file of the same GameBanana mod (QueueRequest.alternates). `added` is in seconds. */
export interface AltFile { fileId: number; url: string; fileName: string; size: number; md5?: string | null; added?: number | null;
  /** What a file that goes over the mod is called when it stands beside it. */ name?: string }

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
  /** No new mod went in: its files went into one that is here, or are in Mods already (`here`). What was said about that. */
  note?: string | null; here?: boolean;
  next?: NextStep | null;
  /** Unpacked files kept while a choice is pending. */
  staging?: string | null;
  /** Candidate keys picked for a NeedsChoice item. */
  choose?: string[];
  /** What an install is doing right now. */
  progress?: InstallProgress | null;
  /** Files passed over because they had no mod in them ("enhanced_xingqiu_blend.7z"). */
  skipped?: string[];
  /** A waiting row waits for this site, which doesn't answer. It goes on by itself once it does. */
  offline?: string | null;
  /** A waiting row that the player stopped for now, with this much of it here. */
  paused?: { received: number; total: number | null } | null;
} & ItemState;

/** An install's current step ("Unpacking Lucia-Velvet v1.0.zip"), how far along it is (`done` of `total`, 0 total
 *  when unknown), and for a bundle, the mods found in it with how many are in place so far. */
export interface InstallProgress { step: string; done: number; total: number; mods: string[]; placed: number }
/** How far one running item is, between snapshots (runner.rs, events::QUEUE_PROGRESS): bytes for a download, the
 *  step for an install. */
export interface QueueProgress { id: number; received?: number; total?: number | null; progress?: InstallProgress }
export interface QueueSummary { running: number; /** without the paused ones */ waiting: number; paused?: number; needsChoice: number; done: number; failed: number }
export interface QueueSnapshot { items: QueueItem[]; summary: QueueSummary }

/** What a link to another site leads to (gacha-core direct.rs): its archives, none when the site needs a visit. `size` in bytes and
 *  `added` in unix seconds, null where the site doesn't say. The queue takes one as `{ fileId: 0, url, fileName: name, size: size ?? 0 }`,
 *  with the mod's GameBanana page in `gbModId` and `meta.source` when there is one. */
export interface DirectFiles { site: string; page: string; files: Array<{ name: string; url: string; size: number | null; added: number | null }> }
export const directFiles = (url: string) => call<DirectFiles>("direct_files", { url });

// Changes don't return the queue: the new snapshot comes as the queue event.
export const queue = {
  get: () => call<QueueSnapshot>("queue_get"),
  /** Returns the new row, or the one already queued for the same file. */
  add: (req: QueueRequest) => call<QueueItem>("queue_add", { req }),
  /** Find and queue the library `name` that a mod calls and that isn't here. False when no file on GameBanana is it. */
  getLibrary: (game: GameId, id: string, name: string) => call<boolean>("library_get", { game, id, name }),
  cancel: (id: number) => call<void>("queue_cancel", { id }),
  /** Stop these downloads for now. What is here of them stays, also over a restart. */
  pause: (ids: number[]) => call<void>("queue_pause", { ids }),
  /** Paused downloads go on from where they stopped. */
  resume: (ids: number[]) => call<void>("queue_resume", { ids }),
  /** Try a failed or cancelled row again. One that waits for a site that doesn't answer asks it now, and fails when it still
   *  doesn't. */
  retry: (id: number) => call<void>("queue_retry", { id }),
  /** How many downloads the last run of gachamod left, told once. */
  fromLastTime: () => call<number>("queue_from_last_time"),
  /** Retry the failed or cancelled rows among `ids` in one go. */
  retryMany: (ids: number[]) => call<void>("queue_retry_many", { ids }),
  remove: (id: number) => call<void>("queue_remove", { id }),
  /** Remove many rows in one go. Rows being installed right now stay and are counted in `skipped`. */
  removeMany: (ids: number[]) => call<{ skipped: number }>("queue_remove_many", { ids }),
  choose: (id: number, keys: string[]) => call<void>("queue_choose", { id, keys }),
  onChange: (cb: (s: QueueSnapshot) => void) => listen<QueueSnapshot>(EVENTS.queue, cb),
  /** The running items that moved since the last snapshot or progress event. */
  onProgress: (cb: (p: QueueProgress[]) => void) => listen<QueueProgress[]>(EVENTS.queueProgress, cb),
  /** `home`: they are the mods the files can go into. */
  onVariantsNeeded: (cb: (p: { id: number; game: GameId; name: string; candidates: Candidate[]; home?: boolean }) => void) =>
    listen<{ id: number; game: GameId; name: string; candidates: Candidate[]; home?: boolean }>(EVENTS.variantsNeeded, cb),
};

export const installs = {
  /** Each path becomes a queue item without a download step; results arrive through queue events. */
  local: (game: GameId, paths: string[], choose: string[] = [], again = false) => call<InstallOutcome>("install_local", { game, paths, choose, again }),
  /** Mods that somebody put into the game's folder by hand, for the places gachamod puts mods too. */
  byHand: (game: GameId) => call<ByHand[]>("placed_by_hand", { game }),
  /** Bring one of them into the library, on. */
  takeIn: (game: GameId, path: string) => call<ModEntry>("placed_add", { game, path }),
  /** Fixes installed as mods of their own, with the mod each belongs in. */
  looseFixes: (game: GameId) => call<LooseFix[]>("fixes_loose", { game }),
  /** Put one into its mod and its own folder in the trash. Undo: the backup `undo`, the folder from the trash, then `was`. */
  moveFixIn: (game: GameId, id: string, into: string) => call<{ undo: string | null; was: ModStates; notes: string[] }>("fix_move_in", { game, id, into }),
};

/** The language files for translating mod pages (gacha-core translate.rs), as Mozilla names languages ("zh-Hans", "en"). */
export const translateFiles = {
  /** Load what isn't here yet. */
  get: (from: string, to: string) => call<Array<{ kind: "model" | "lex" | "vocab" | "srcvocab" | "trgvocab"; alpha: boolean }>>("translate_get", { from, to }),
  file: (from: string, to: string, kind: string) => call<ArrayBuffer>("translate_file", { from, to, kind }),
  onProgress: (cb: (p: { from: string; to: string; part: number }) => void) => listen<{ from: string; to: string; part: number }>(EVENTS.translateProgress, cb),
};
