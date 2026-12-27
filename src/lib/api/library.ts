// Library, characters and profiles. Owner: LIBRARY area. Rust: commands/library.rs, commands/profiles.rs.
import { call, callRaw, listen } from "../tauri";
import { EVENTS, type Character, type ForeignImport, type ForeignInfo, type GameId, type ModChange, type ModEntry, type ModSource, type ModStates, type OwnedImport, type Profile, type ProfilePatch, type ProfileVersion, type SidecarBack, type Split, type SplitsDone } from "./types";

export interface MetaPatch {
  name?: string;
  /** Of its .pak sets that are versions of the same thing, the one for the game: its path in the mod without an ending. */
  pick?: string;
  character?: string;
  tags?: string[];
  notes?: string;
  favorite?: boolean;
  nsfw?: boolean;
  version?: string;
  /** Make it a sub-mod of this mod (an id), or "" to make it a mod of its own again. */
  parent?: string;
  /** The official outfit it is for (an id from lib/outfits.ts), "default" for the usual look, or "" to let gachamod
   *  find it again. */
  outfit?: string;
  /** Leave it out of fixes that run on many mods at once or by themselves. */
  noAutoFix?: boolean;
}

/** A folder inside a mod with its own inis. `folder` is where it is in the mod now (with DISABLED when off). */
export interface ModPart { folder: string; name: string; enabled: boolean; iniCount: number; sizeBytes: number }

export interface CharacterRef { name: string; gbCategoryId?: number | null; icon?: string | null }

export interface TrashEntry {
  id: number;
  game: GameId;
  modId: string;
  name: string;
  originalRel: string;
  size: number;
  reason: "removed" | "replaced" | string;
  removedAt: number;
}

/** `loadsSecs`: the switch reloads the game, which takes about this long. */
export interface SwitchReport { profile: Profile; change: ModChange; loadsSecs?: number | null }

/** A removed mod. Its files stay in the trash for a while (setting "trash.days", default 0: deleted after 10 minutes); after that only its
 *  details stay: name, character, tags, notes, saved options, profiles it was in and the GameBanana link, so
 *  installing it again from GameBanana brings all of that back. */
export interface ArchiveEntry {
  /** "t<trash id>" while the files are in the trash, "a<archive id>" once only the details are kept. */
  key: string;
  trashId: number | null;
  archiveId: number | null;
  game: GameId;
  /** The mod's library id. A reinstall gets the same id back, so its profiles and saved options still fit. */
  modId: string;
  name: string;
  character: string | null;
  source: ModSource | null;
  /** A picture kept for the archive (a local file or a URL), or null. */
  preview: string | null;
  nsfw: boolean;
  tags: string[];
  favorite: boolean;
  sizeBytes: number;
  removedAt: number;
  /** When the files leave the trash (unix seconds); null once only the details are kept. */
  filesUntil: number | null;
  /** The folder holding the files while they are in the trash; null once only the details are kept. */
  path: string | null;
  /** "removed" or "replaced" (an update kept the old copy). */
  reason: string;
  /** Saved option values are kept for it. */
  hasOptions: boolean;
}

/** Everything about a profile, to put it back after a delete (Undo). */
export interface ProfileSnapshot { profile: Profile; mods: Array<{ modId: string; enabled: boolean }>; vars: Array<{ modId: string; ini: string; var: string; value: string }>; sort?: number | null }

/** "`modId` looks like an add-on for `parentId`": inside its folder, its name plus an add-on word, or a few of its
 *  parts (hashes). */
export interface ParentSuggestion { modId: string; parentId: string; reason: "folder" | "name" | "hashes" }

export const library = {
  scan: (game: GameId) => call<ModEntry[]>("library_scan", { game }),
  list: (game: GameId) => call<ModEntry[]>("library_list", { game }),
  get: (game: GameId, id: string) => call<ModEntry>("mod_get", { game, id }),
  /** Folders inside the mod with their own inis (an archive's several mods installed as one). Empty when there's
   *  nothing to switch. */
  parts: (game: GameId, id: string) => call<ModPart[]>("mod_parts", { game, id }),
  /** Turn one part on or off by its current folder name. Returns the mod with its new counts. */
  setPart: (game: GameId, id: string, folder: string, on: boolean) => call<ModEntry>("mod_set_part", { game, id, folder, on }),
  /** Make several mods the parts of one mod. The first one that is on keeps its id and details. */
  merge: (game: GameId, ids: string[]) => call<ModChange>("mods_merge", { game, ids }),
  /** Mods another manager kept as one that are several mods here ("body", "face"), without the ones already answered. */
  splits: (game: GameId) => call<Split[]>("mods_splits", { game }),
  /** Make each of these folders one mod. `undo` goes to `takeApart` as it is. */
  putTogether: (game: GameId, folders: string[]) => call<SplitsDone>("mods_put_together", { game, folders }),
  takeApart: (game: GameId, undo: SplitsDone["undo"]) => call<ModChange>("mods_take_apart", { game, undo }),
  /** Never offer these folders again. */
  leaveSplits: (game: GameId, folders: string[]) => call<void>("mods_leave_splits", { game, folders }),
  /** `turnOffOthers`: the user's answer about the character's other mods that are on (true turns them off, false
   *  keeps them on). Left out, the "<game>.oneSkin" setting decides. Sub-mods go with their parent either way. */
  setEnabled: (game: GameId, ids: string[], on: boolean, turnOffOthers?: boolean) =>
    call<ModChange>("mods_set_enabled", { game, ids, on, turnOffOthers: turnOffOthers ?? null }),
  /** Undo and Redo: these mods go back to exactly what they were (`ModChange.states`), in-game switching included, and
   *  no other mod changes. Screens use `flips` (screens/library/data.ts). */
  putStates: (game: GameId, states: ModStates) => call<ModChange>("mods_set_enabled", { game, ids: [], on: false, turnOffOthers: null, states }),
  /** Of `others`, the mods that change the same parts as any of `ids` (a hash both override). */
  overlapping: (game: GameId, ids: string[], others: string[]) => call<string[]>("mods_overlapping", { game, ids, others }),
  /** The mods of `ids` that can be on together: of the ones that change the same parts, the first named. */
  together: (game: GameId, ids: string[]) => call<string[]>("mods_together", { game, ids }),
  /** For each of `ids` that is off while another skin of its character is on, that one's id. */
  offFor: (game: GameId, ids: string[]) => call<Record<string, string>>("mods_off_for", { game, ids }),
  /** Mods that look like an add-on for another installed mod (library/nesting.rs), best parent each, without the
   *  pairs the player dismissed. */
  suggestParents: (game: GameId) => call<ParentSuggestion[]>("mods_suggest_parents", { game }),
  /** Never suggest `parentId` for `modId` again, anywhere. */
  dismissParent: (game: GameId, modId: string, parentId: string) => call<void>("mods_dismiss_parent", { game, modId, parentId }),
  updateMeta: (game: GameId, id: string, patch: MetaPatch) => call<ModEntry>("mod_update_meta", { game, id, patch }),
  remove: (game: GameId, ids: string[]) => call<ModChange>("mods_remove", { game, ids }),
  trash: (game: GameId) => call<TrashEntry[]>("trash_list", { game }),
  trashRestore: (id: number) => call<ModChange>("trash_restore", { id }),
  trashPurge: (id: number | null) => call<number>("trash_purge", { id }),
  /** Set or take away (null) the GameBanana pages of mods, and get the ones that changed. `itself`: nobody picked them, so a mod that
   *  has a page or had one taken away stays as it is (lib/findPage.ts). */
  setPages: (game: GameId, links: Array<{ id: string; source: ModSource | null }>, itself = false) => call<ModEntry[]>("mods_set_pages", { game, links, itself }),
  markUpdates: (game: GameId, ids: string[]) => call<void>("mods_mark_updates", { game, ids }),
  /** Copy an image file into the mod's folder as preview.<ext>. Older preview files are kept under another name. */
  setPreview: (game: GameId, id: string, path: string) => call<ModEntry>("mod_set_preview", { game, id, path }),
  /** The same from image bytes (a paste, or a drop in the browser). `ext` is png, jpg, webp or gif. */
  setPreviewData: (game: GameId, id: string, data: Uint8Array, ext: string) =>
    callRaw<ModEntry>("mod_set_preview_data", data, { game, id, ext }),
  /** The user's own preview as bytes (empty when there's none), kept for Undo before it's replaced or reset. */
  customPreview: (game: GameId, id: string) => call<ArrayBuffer>("mod_custom_preview", { game, id }),
  /** Remove the user's own preview and put the kept files back. */
  clearPreview: (game: GameId, id: string) => call<ModEntry>("mod_clear_preview", { game, id }),
  /** Download an https picture (GameBanana's first image) and save it as the mod's preview.<ext>; preview files
   *  already there are kept as preview-original.<ext>. Not a custom preview: one the user picked stays in front. */
  fetchPreview: (game: GameId, id: string, url: string) => call<ModEntry>("mod_fetch_preview", { game, id, url }),
  /** Removed mods of one game (or every game with null), newest first: trash entries (files kept "trash.days" days,
   *  default 0) and archived ones (details only). Installing the same GameBanana mod again restores either. */
  archive: (game: GameId | null) => call<ArchiveEntry[]>("archive_list", { game }),
  /** Forget archived mods for good (their details, saved options and profile places). Keys from ArchiveEntry. With
   *  `recycle`, the files of mods with no GameBanana link go to the Recycle Bin instead of being deleted. */
  archiveForget: (keys: string[], recycle = false) => call<number>("archive_forget", { keys, recycle }),
  onChanged: (cb: (p: { game: GameId }) => void) => listen<{ game: GameId }>(EVENTS.libraryChanged, cb),
  /** Card thumbnails made in the background since the list was read, as [preview, thumbnail] path pairs. */
  onThumbs: (cb: (made: [string, string][]) => void) => listen<[string, string][]>(EVENTS.thumbsMade, cb),
};

export const characters = {
  list: (game: GameId) => call<Character[]>("characters_list", { game }),
  sync: (game: GameId, list: CharacterRef[]) => call<void>("characters_sync", { game, list }),
};

/** Characters the player has, per game. */
export const owned = {
  list: (game: GameId) => call<string[]>("owned_list", { game }),
  /** Returns the names that changed, so Undo can flip just those. */
  set: (game: GameId, names: string[], owned: boolean) => call<string[]>("owned_set", { game, names, owned }),
  /** An export's text (GOOD, SROD, ZOD, Enka, scanner files, any JSON) or a pasted list of names. */
  import: (game: GameId, text: string) => call<OwnedImport>("owned_import", { game, text }),
  importFile: (game: GameId, path: string) => call<OwnedImport>("owned_import_file", { game, path }),
  /** gachamod's own JSON for the list, which `import` reads back. */
  export: (game: GameId) => call<string>("owned_export", { game }),
  /** Returns how many characters the file lists. */
  exportFile: (game: GameId, path: string) => call<number>("owned_export_file", { game, path }),
  /** Reads the player's public Enka.Network profile by UID (gi, hsr, zzz): the characters on their showcase. */
  fetch: (game: GameId, uid: string) => call<OwnedImport>("owned_fetch", { game, uid }),
};

/** What other mod managers (JASM, XXMM, FlairX, EMMM, Fairy's Secret Folder ...) saved next to the mods. */
export const otherManagers = {
  /** Reads only. */
  detect: (game: GameId) => call<ForeignInfo>("foreign_detect", { game }),
  /** Adds their names, characters, links and pictures to mods that lack them, then rescans. */
  import: (game: GameId) => call<ForeignImport>("foreign_import", { game }),
  undo: (game: GameId, items: SidecarBack[]) => call<void>("foreign_undo", { game, items }),
};

/** A deleted profile that can still be restored. Rust: profiles::DeletedProfile. */
export interface DeletedProfile {
  /** For `restoreDeleted`; not the profile's own id. */
  id: number;
  /** As it was. Its mod count is of the mods still installed. */
  profile: Profile;
  deletedAt: number;
  daysLeft: number;
}

export const profiles = {
  list: (game: GameId) => call<Profile[]>("profiles_list", { game }),
  create: (game: GameId, name: string, copyFrom: number | null) => call<Profile>("profile_create", { game, name, copyFrom }),
  update: (id: number, patch: ProfilePatch) => call<Profile>("profile_update", { id, patch }),
  /** Deleting the profile in use switches to the next one first: the report says what changed then, else null.
   *  `keep`: it goes to `deleted`, for 30 days. */
  remove: (id: number, keep = false) => call<SwitchReport | null>("profile_delete", { id, keep }),
  /** Deleted profiles that can still be restored, the last one deleted first. */
  deleted: (game: GameId) => call<DeletedProfile[]>("profiles_deleted", { game }),
  /** Put a deleted one back, not in use. Its hotkey is gone when another profile has it by now. */
  restoreDeleted: (id: number) => call<Profile>("profile_restore_deleted", { id }),
  /** Put a game's profiles in this order (ids left out follow in their old order). Returns the new list. */
  reorder: (game: GameId, ids: number[]) => call<Profile[]>("profiles_reorder", { game, ids }),
  activate: (id: number) => call<SwitchReport>("profile_activate", { id }),
  capture: (id: number) => call<Profile>("profile_capture", { id }),
  /** Library ids of the mods that are on in a profile (a mod it has no row for is off). */
  members: (id: number) => call<string[]>("profile_members", { id }),
  /** Libraries (RabbitFX) that stay on in a profile because mods that switch in game use them. */
  staysOn: (id: number) => call<Array<{ modId: string; name: string; usedBy: number }>>("profile_stays_on", { id }),
  /** Everything about a profile (before deleting it, for Undo). */
  snapshot: (id: number) => call<ProfileSnapshot>("profile_snapshot", { id }),
  /** Put a deleted profile back from a snapshot: the same id when it is free, a numbered name when another profile
   *  took it. It comes back not in use, even when it was; `activate` puts its mods back. No files change. */
  restore: (snapshot: ProfileSnapshot) => call<Profile>("profile_restore", { snapshot }),
  /** Turn mods on or off in a profile without switching to it. On the profile in use this is a normal toggle (files
   *  renamed, one skin per character) and `change` says what moved; on another profile only its list changes and
   *  `change` is empty. */
  setMods: (profileId: number, modIds: string[], enabled: boolean) => call<SwitchReport>("profile_set_mods", { profileId, modIds, enabled }),
  /** Earlier versions (the last 20), newest first, each with what changed after it. */
  versions: (id: number) => call<ProfileVersion[]>("profile_versions", { id }),
  /** Put an earlier version back. What it replaces is kept as another version. On the profile in use the mods turn on
   *  and off like a switch. */
  restoreVersion: (versionId: number) => call<SwitchReport>("profile_restore_version", { versionId }),
};

/** A hotkey Windows wouldn't give the app because another app holds it. */
export interface HotkeyTaken { combo: string; reason: string }

/** In-game hotkeys that switch profiles. Settings: "hotkeys.enabled" ("0" is off), "hotkeys.next", "hotkeys.prev". */
export const hotkeys = {
  /** Register every hotkey again after a change. Returns the ones another app holds. */
  sync: () => call<HotkeyTaken[]>("hotkeys_sync"),
  /** Let go of every hotkey while a field listens for a new one, then take them again (same answer as `sync`). */
  pause: (on: boolean) => call<HotkeyTaken[]>("hotkeys_pause", { on }),
};
