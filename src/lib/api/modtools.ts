// Mod internals (keys, variables, conflicts, problems), .gmod packs and IMM. Owner: MODTOOLS area.
// Rust: commands/modtools.rs over ini.rs, pack.rs, imm.rs.
import { call, listen } from "../tauri";
import type { Backup } from "./common";
import { EVENTS, type GameId, type ModSource } from "./types";

export interface VarValue { ini: string; var: string; value: string }
export interface KeyVar { var: string; values: string[] }
export interface KeyBinding {
  ini: string; section: string; key: string; label: string; back: string | null;
  kind: "cycle" | "toggle" | "hold" | "activate" | string; vars: KeyVar[]; condition: string | null;
  /** Every key line as written, and their readable forms ("Ctrl+Alt+J", "Pad A"). */
  keys: string[]; labels: string[];
}
export interface VarInfo { ini: string; var: string; persist: boolean; default: string | null; current: string | null; values: string[]; label: string;
  /** "switch" when the only values are 0 and 1. */
  kind: "switch" | "list" | string;
  /** Names for some values: a merged mod's swap value -> the variant it shows ("2" -> "Raiden Kimono"). */
  names?: Record<string, string>;
}
export interface Problem {
  kind: "missing_file" | "bad_ini" | "no_ini" | "no_key" | "missing_section" | "overlap" | "global_trigger"
    | "duplicate_library" | "missing_library" | "missing_orfix" | "old_copy"
    | "undeclared" | "open_if" | "second_section" | "bad_key" | "old_loader"
    | "cut_off" | "other_game" | "too_new" | "versions" | "old_scripts" | "harmful" | string;
  detail: string; ini: string | null;
  /** "bad": part of the mod won't show or shows wrong. "warn": may not work, or only in a corner case (a boss, another
   *  skin). "info": harmless, or gachamod couldn't check it. */
  severity: "bad" | "warn" | "info" | string;
  /** A change gachamod can make that fixes it (modtools.fix). */
  fix: ProblemFix | null;
  /** "missing_file": the names of the missing files ("Body.dds"). */
  files?: string[];
  /** How this kind of fix went for other players. */
  votes?: FixVotes | null;
}
/** For how many players a fix worked (gacha-core votes.rs). Only there once 10 of them said so. `own`: all of them had it on this very mod.
 *  `fails`: it didn't work for most of them, so it's never made by itself nor by Fix all. */
export interface FixVotes { yes: number; no: number; own: boolean; fails: boolean }
/** "point": in `ini`, the `filename = <from>` lines change to `<to>`, the same file found elsewhere in the mod.
 *  "keep": `ini` stays on and the other `inis` are renamed DISABLED_<name>. Set `ini` to the one to keep.
 *  "off": `ini` is renamed DISABLED_<name> (a copy of a library the loader already loads).
 *  "orfix": the missing ORFix call (`run = CommandList\global\ORFix\ORFix`, or `\NNFix` for a part with no normal map)
 *  is added after the texture bindings of each part in `inis`, the mod's .ini files that need it.
 *  "copies": `inis`, old copies of inis that load beside them, are renamed DISABLED_<name>.
 *  "declare": the variables `ini` asks about get declared. "endif": the `if`s it leaves open get closed. "rename": its
 *  second sections of one name get names of their own (all three: ini/refused.rs).
 *  "key": the section `inis[0]` of `ini` gets the key `to` for `from`, which the loader can't read. No `to`: the player presses one.
 *  "loader": open XXMI Launcher, which updates `to` (WWMI, EFMI) when it starts.
 *  "on": turn on the mod `modId`, a library the mod uses that is installed but off; `to` is the library's name.
 *  "find": get `to`, a library the mod uses that isn't installed (queue.getLibrary).
 *  "page": open the mod's page (an add-on's ini installed without the mod it goes into; the page says which).
 *  "version": pick one of `inis`, .pak sets of the mod that are versions of the same thing. `ini` is the one for the game now.
 *  "allow": the question about the loader programs need (library/CodeAsk.tsx). "mine": the player knows this program. "first": this mod's file goes
 *  into the game, not another's of the same name.
 *  "on", "find", "page", "loader", "version", "allow", "mine" and "first" aren't made by modtools.fix: the app does them itself (problems.ts). */
export interface ProblemFix {
  kind: "point" | "keep" | "off" | "orfix" | "copies" | "declare" | "endif" | "rename" | "key" | "loader" | "on" | "find" | "page" | "version" | string; ini: string | null; from: string | null; to: string | null; inis: string[];
  modId?: string | null;
}
/** `parts`: the shared parts by their section names ("ZhuYuan.Body.IB (6619364f)"), at most 40. */
/** In a mod's details, `hashes` are the ones it shares with this mod (a group lists them once instead). */
export interface ConflictRef { modId: string; name: string; shared: number; parts?: string[]; hashes?: string[] }
export interface ModInspect {
  modId: string; inis: string[]; keys: KeyBinding[]; vars: VarInfo[]; hashCount: number;
  conflicts: ConflictRef[]; problems: Problem[]; readmes: Array<[string, string]>;
  /** Set when the mod is several mods merged into one by GIMI's merge script. */
  merged?: MergedInfo | null;
}
/** One mod inside a merged mod: the swap value that shows it, its name (its folder) and its ini as it is now. */
export interface MergedVariant { value: string; name: string; ini: string | null }
export interface MergedInfo {
  /** The merged ini ("merged.ini") and the variable its key cycles ("swapvar"). */
  ini: string; var: string; variants: MergedVariant[];
  /** Files a split copies into a variant's folder because the merge kept one copy for several variants. */
  copyFiles: number; copyBytes: number;
  /** Why it can't be split, when it can't. */
  blocked: string | null;
}
export interface SplitResult {
  /** Restoring it (backups.restore) puts the merged mod back; rescan the library after. */
  backup: Backup;
  /** The new mods' names in swap order, and the one left on (null when the merged mod was off). */
  mods: string[]; on: string | null;
  copiedFiles: number; copiedBytes: number;
  /** What went wrong after the split itself worked ("the list didn't refresh"). */
  notes: string[];
}
export interface ConflictGroup { mods: ConflictRef[]; hashes: string[]; character: string | null; ignored?: boolean }
/** `votes`: how these fixes went for other players, by kind. `modtools.lint` gives each problem its own. */
export interface ModProblems { modId: string; name: string; enabled: boolean; source: ModSource | null; problems: Problem[]; votes?: Record<string, FixVotes> }
export interface HashHit { modId: string; name: string; ini: string; section: string; enabled: boolean }

/** What goes in a .gmod file: "links" (GameBanana links and settings only, a few KB), "unlinked" (links, plus the
 *  files of mods that have no link) or "files" (every mod's files, for a full copy). */
export type PackFiles = "links" | "unlinked" | "files";
/** A .gmod file, or the mods' files for anybody: one .zip, or a folder. */
export type PackShape = "gmod" | "zip" | "folder";
/** "mods" (a selection), "profile" (one profile and its mods), "game" (a game's mods and profiles), "all" (every game). */
export type PackScope = "mods" | "profile" | "game" | "all";
export interface ExportRequest {
  game: GameId; modIds: string[]; profileId: number | null; scope: PackScope; files: PackFiles | "zip" | "folder";
  /** The manager a .zip or folder is for (`FolderPlan.managers`). Empty: any of them, or none. */
  to?: string;
  /** Picked options and key edits. */
  includeVars: boolean; title: string | null; dest: string;
  only?: PackOnly;
  /** Leave the profiles out (scopes "game" and "all"). */
  skipProfiles?: boolean;
  /** Leave out the player's own notes, tags and favourite marks. */
  skipNotes?: boolean;
  /** Mods to leave out, by id. */
  leave?: string[];
}
/** A mod to choose from in the share window. `gbModId`: null when it has no link. */
export interface PlanMod {
  id: string; game: GameId; name: string; character: string | null; size: number; enabled: boolean; nsfw: boolean;
  preview: string | null; gbModId: number | null;
}
/** Which mods go in: all of them (""), only those turned on, or only those turned off. A profile file keeps all its own. */
export type PackOnly = "" | "on" | "off";
export interface ExportPlan {
  title: string; games: GameId[]; mods: number; linked: number; unlinked: number; unlinkedSize: number; totalSize: number;
  profiles: number; suggested: PackFiles;
  /** Mods on and off, and profiles, before `only` and `skipProfiles` leave any out. */
  allOn: number; allOff: number; allProfiles: number;
  /** Mods with a note, tags or a favourite mark of the player's. */
  noted: number;
  /** The mods to choose from: those `only` lets through, also the ones `leave` takes out. */
  list: PlanMod[];
  /** Names of mods without a link (up to 30). */
  unlinkedNames: string[];
  /** One "Name by Author: https://gamebanana.com/mods/1" line per linked mod. */
  links: string;
}
/** A character folder of a .zip or folder. `sure`: the manager calls it that; false: the name is gachamod's, since the manager's list
 *  has nobody like it. `folder` is from the top, "" when the mods lie there themselves. `mods`: the names of the mod folders. */
export interface FolderRow { character: string | null; folder: string; sure: boolean; mods: string[] }
/** `why`: "goes" (its files belong somewhere else than Mods) or "code" (a program, which this manager doesn't show). */
export interface FolderPlan { managers: { id: string; name: string }[]; rows: FolderRow[]; mods: number; size: number; left: { name: string; why: string }[] }
export interface ExportResult { path: string; size: number; mods: number; links: number; inside: number; profiles: number }
export interface PackPreviewMod {
  index: number; game: GameId; name: string; character: string | null; relPath: string; /** 0 for a download. */ size: number; enabled: boolean;
  existing: string | null; preview: string | null;
  /** "inside": its files are in the file; "download": from GameBanana; "missing": only its name is. */
  how: "inside" | "download" | "missing";
  gbModId: number | null; /** The file of that page it was. */ fileId: number | null; url: string | null;
}
export interface PreviewProfile { game: GameId; name: string; icon: string | null; color: string | null; description: string | null; active: boolean; mods: number }
export interface PreviewGame { game: GameId; name: string; ready: boolean; note: string | null; mods: number; profiles: number }
export interface PackPreview {
  path: string; manifestOk: boolean; format: number; game: GameId; kind: PackScope | string; title: string; createdAt: number;
  mods: PackPreviewMod[]; profile: PreviewProfile | null; profiles: PreviewProfile[]; games: PreviewGame[];
  /** Bytes of mod files inside. How much the linked mods are to download, GameBanana knows (`downloadSizes`). */
  totalSize: number;
}
/** Where a file's mods go: "file" (its own profiles, made new), "new" (a new one called `name`), "profile" (`id`, one that
 *  is here) or "none" (no profile: turned off). */
export interface PackInto { kind: "file" | "new" | "profile" | "none"; id: number | null; name: string }
/** `switch`: and switch to that profile (of the file's: the one in use when it was made). Without it nothing that is on
 *  here changes, unless `into` is the profile in use. */
export interface ImportOptions { only: number[]; onExisting: "skip" | "replace" | "keep_both"; into: PackInto; switch: boolean }
/** Mods of the picked profile an import turns off, by name. `upTo`: some only if a mod that has to download first changes
 *  the same parts. */
export interface GoesOff { mods: string[]; upTo: boolean }
/** What `packs.undo` needs to take an import back, one per game. Passed on as it came. */
export interface PackUndo { game: GameId; mods: string[]; replaced: string[]; made: number[] }
export interface ImportResult {
  added: string[]; replaced: string[]; skipped: number;
  /** The profile switched to, and every profile made. */
  profileId: number | null; profiles: number[];
  /** Mods put in the download queue, and names of mods the file only names. */
  queued: number; missing: string[];
  notes: string[];
  /** The player stopped it: the mods in `added` and `replaced` are in, whole. */
  stopped: boolean;
  /** New mods that were on where they came from. They came in off. */
  on: string[];
  /** The profile the mods went into, when it isn't in use: the picked one, or the file's that was in use there. */
  offer: number | null;
  /** Mods of the picked profile that went off in it, by name. */
  turnedOff: string[];
  undo: PackUndo[];
}

export interface ImmGame { game: GameId; config: string; mods: number; enabled: number; withSource: number }
/** `running`: IMM is open now, so the move would refuse until it closes. */
export interface ImmInfo { found: boolean; dir: string | null; games: ImmGame[]; running: boolean }
/** No Reload Mod Manager's layout in one game's Mods folder. `showing`: mods its picks show now. */
export interface NrmmGame { game: GameId; groups: number; mods: number; showing: number }
/** `running`: NRMM is open now, so the move would refuse until it closes. */
export interface NrmmInfo { found: boolean; settings: string | null; games: NrmmGame[]; running: boolean }

/** One vertex buffer of a mod's model: little-endian f32 arrays in base64. */
export interface MeshBuffer { name: string; count: number; positions: string; normals: string | null; uvs: string | null }
/** One draw: u32 indices (base64) into a buffer, with its colour texture (an index into ModMesh.textures). */
export interface MeshPart { name: string; buffer: number; indices: string; texture: number | null }
/** What a mod draws with its toggles as they are now (gacha-core mesh.rs). Only the mod's own parts. */
export interface ModMesh {
  buffers: MeshBuffer[];
  parts: MeshPart[];
  /** Image data URLs. */
  textures: string[];
  /** "z" when the model stands along z (ZZZ). */
  up: "y" | "z";
  triangles: number;
  /** What couldn't be shown, in words. */
  notes: string[];
}

export const modtools = {
  inspect: (game: GameId, id: string) => call<ModInspect>("mod_inspect", { game, id }),
  /** The mod's model for the 3D view. Fails with a plain reason when it only changes textures or effects. */
  mesh: (game: GameId, id: string) => call<ModMesh>("mod_mesh", { game, id }),
  setVar: (game: GameId, id: string, value: VarValue) => call<void>("mod_set_var", { game, id, value }),
  conflicts: (game: GameId) => call<ConflictGroup[]>("conflicts_scan", { game }),
  /** Ignore the conflict between these mods (or stop). Nothing in the mods changes. */
  ignoreConflict: (game: GameId, ids: string[], on: boolean) => call<void>("conflict_ignore", { game, ids, on }),
  /** ignoreConflict for several conflicts at once: each group's mods are paired with each other only. */
  ignoreConflicts: (game: GameId, groups: string[][], on: boolean) => call<void>("conflict_ignore_groups", { game, groups, on }),
  /** Take the shared parts out of one mod. The backup undoes it (backups.restore). */
  dropShared: (game: GameId, id: string, hashes: string[]) => call<Backup>("conflict_drop", { game, id, hashes }),
  lint: async (game: GameId) => (await call<ModProblems[]>("lint_scan", { game })).map(({ votes, ...m }) => (votes ? { ...m, problems: m.problems.map((p) => (p.fix && votes[p.fix.kind] ? { ...p, votes: votes[p.fix.kind] } : p)) } : m)),
  /** Make a fix lint offered. The backup undoes it (backups.restore). */
  fix: (game: GameId, id: string, fix: ProblemFix) => call<Backup>("lint_fix", { game, id, fix }),
  hashLookup: (game: GameId, hash: string) => call<HashHit[]>("hash_lookup", { game, hash }),
  /** Split a merged mod into separate mods (the library is rescanned). The backup undoes it. */
  splitMerged: (game: GameId, id: string) => call<SplitResult>("merged_split", { game, id }),
};

// ── mod fixes after a game update (crates/gacha-core/src/fixes.rs) ──

/** A community fixer the bundled data comes from, or one gachamod links to. */
export interface FixSource {
  id: string; name: string; author: string; url: string; license: string; checked: string; used: string;
  /** How its hash pairs were checked; empty when nobody checked them. */
  reviewed: string;
  /** When a run of this fixer was checked on a real broken mod; empty when never. */
  tested: string;
  /** Where its author takes support; empty when unknown. */
  support?: string;
}
export interface ToolLink {
  name: string; url: string;
  /** Who made it, and the page where they take support. Empty when the fix data doesn't say. */
  by?: string; support?: string;
}
/** What a game update did to one installed mod. */
export interface ModHealthRow {
  modId: string; name: string; enabled: boolean;
  /** "broken": hashes gachamod can swap; "partly": the same, but so few that the mod mostly shows right; "unfixable": needs more than a swap (`tool` is the fixer gachamod runs, if one is known); "fixed": gachamod fixed it. */
  status: "broken" | "partly" | "unfixable" | "fixed";
  reasons: string[];
  since: string | null;
  tool: ToolLink | null;
  /** Hash lines a fix changes. */
  swaps: number;
  /** Hashes gachamod changed by mistake, which a fix puts back first. */
  wrong?: number;
  /** The game changed the model itself, so no fixer can repair the mod: it needs an update from its author. */
  needsAuthor: boolean;
  /** The last fixer run on it that left it broken. */
  tried: FixTried | null;
  /** The fix it gets was checked (reviewed hash data, or a fixer tested on a real mod). False: a possible fix. */
  reviewed: boolean;
  /** The fix goes in by itself (tools/autoFix.ts, and at an install in gacha-core fixes.rs `at_install`). */
  auto?: boolean;
  /** Whose hash tables the fix goes by, or went by for a fixed mod: those named beside it (screens/tools/FixCredits.tsx). */
  credits?: ToolLink[];
  /** The player said this fix doesn't work on this mod (lib/failedFixes.ts, never from the backend). */
  failed?: boolean;
  /** How the fix went for other players. */
  votes?: FixVotes | null;
}
/** A fixer run that didn't fix a mod. `changed` is how many files it changed (0: it found nothing it knows). */
export interface FixTried { tool: string; at: number; changed: number }
/** `credits`: the sources that are named beside every fix by their table. */
export interface FixInfo { game: string; currentVersion: string; pairs: number; sources: FixSource[]; fixer: ToolLink | null; credits?: ToolLink[] }
export interface FixAll { changed: ModBackup[]; skipped: ModSkip[] }
/** A fix made or tried on a mod (gacha-core fixlog.rs), for History in Mods > Problems. */
export interface FixMade {
  id: number; modId: string;
  /** The mod's name when it was noted. */
  name: string;
  at: number;
  /** The backup's words ("Fixed Maid for the game update (3 hashes)"). */
  what: string;
  /** The fixer that ran; empty for gachamod's own fixes. */
  tool: string;
  files: number;
  /** Restoring it undoes the fix. Null: nothing was changed. */
  backup: string | null;
  /** The backup isn't there any more. */
  gone: boolean;
  undone: boolean;
  /** The mod's files moved since, so the backup doesn't fit them. */
  moved: boolean;
  /** Restoring this one makes an undone fix again. */
  redo: string | null;
  /** The files it touched. */
  touched: string[];
  /** Which fix it was, as the players' answers name it. Null for one from before gachamod wrote that down. */
  fix?: string | null;
  /** What the player said: it works, or it doesn't. */
  vote?: boolean | null;
  /** How it went for other players. */
  votes?: FixVotes | null;
}

export const fixes = {
  info: (game: GameId) => call<FixInfo>("fixes_info", { game }),
  health: (game: GameId) => call<ModHealthRow[]>("fixes_health", { game }),
  /** Each changed mod's backup undoes it (backups.restore). */
  apply: (game: GameId, ids: string[]) => call<FixAll>("fixes_apply", { game, ids }),
  /** Every fix made or tried on the game's mods, newest first. */
  history: (game: GameId) => call<FixMade[]>("fixes_history", { game }),
  /** Whether a fix in the history works, as the player saw it in the game. Null takes the answer back. */
  vote: (game: GameId, id: number, works: boolean | null) => call<void>("fixes_vote", { game, id, works }),
  /** The mod's last fix, once the game ran and closed since it was made: its details then ask how it went, until it's answered or put away. */
  question: (game: GameId, modId: string) => call<FixMade | null>("fixes_question", { game, id: modId }),
  closeQuestion: (game: GameId, id: number) => call<void>("fixes_question_close", { game, id }),
  /** What a report about a fix that doesn't work says about it (report.feedback with `fix`). */
  facts: (game: GameId, id: number) => call<Record<string, unknown>>("fixes_facts", { game, id }),
};

/** A fixer file downloaded from GameBanana or GitHub into the app's fixers folder (crates/gacha-core/src/fixers.rs). */
export interface FixerFile {
  toolId: number; fileId: number; tool: string; file: string;
  /** The folder it is in. */
  dir: string;
  /** The one program in it (an .exe, else a .bat or .py), or the folder. */
  main: string;
  at: number;
  /** The fix data's link, for a fixer from GitHub. */
  source?: string;
  /** It opens a window of its own and works through the whole Mods folder there, so it runs once for every mod that
   *  needs it (fixers.runAll). */
  window?: boolean;
  /** Bytes it takes on disk. */
  size?: number;
}
/** What to ask the player before a fixer runs. */
export interface FixerQuestion {
  /** Stands for the fixer's files as they are now, and goes back with the yes (fixers.allow). */
  print: string;
  /** The player said yes to this fixer before, and it's another version now or a file in it changed. */
  changed: boolean;
  /** gachamod runs as administrator, so the fixer would too. */
  admin: boolean;
  /** How this version of it went for other players. */
  votes?: FixVotes | null;
}
export interface FixerRequest { toolId: number; fileId: number; tool: string; file: string; url: string; md5?: string | null; source?: string }
/** What running a fixer on one mod did. Restoring `backup` undoes it; null when it changed nothing. */
export interface FixerRun {
  modId: string; name: string; backup: Backup | null;
  /** Files changed, added or removed. */
  changed: number;
  /** Still running at the time limit, so it was stopped. */
  stopped: boolean;
  output: string;
  /** Not one of the mods asked about: a fixer with a window of its own went through the whole Mods folder and
   *  changed this one too. `backup` undoes it. */
  other?: boolean;
  /** Excluded from automatic fixes, so gachamod put back the files the fixer changed. No backup. */
  putBack?: boolean;
  /** Files the fixer changed that gachamod had no copy of (another mod's files other than its inis). */
  unsaved?: number;
}

export const fixers = {
  list: (game: GameId) => call<FixerFile[]>("fixers_list", { game }),
  /** Delete a downloaded fixer and its folder. It is downloaded again when a mod needs it. */
  remove: (game: GameId, fileId: number) => call<void>("fixers_remove", { game, fileId }),
  /** Only GameBanana links. */
  download: (game: GameId, req: FixerRequest) => call<FixerFile>("fixers_download", { game, req }),
  /** A fixer from GitHub: the newest release's Windows program, or one script file. */
  github: (game: GameId, source: string, tool: string) => call<FixerFile>("fixers_github", { game, source, tool }),
  /** What to ask before this fixer runs, or null when the player already said yes to it as it is now. */
  question: (game: GameId, fileId: number) => call<FixerQuestion | null>("fixers_question", { game, fileId }),
  /** Save the player's yes, for the files `question` saw. Without one, run and runAll fail with kind "ask_first". */
  allow: (game: GameId, fileId: number, print: string) => call<void>("fixers_allow", { game, fileId, print }),
  /** Run a downloaded fixer on one mod from inside its folder, with a backup first. */
  run: (game: GameId, fileId: number, modId: string) => call<FixerRun>("fixers_run", { game, fileId, modId }),
  /** Run a fixer that has its own window once for several mods. Each mod gets its own result and backup, and so does
   *  any other mod the window changed. Mods excluded from automatic fixes are left out (and put back if the window
   *  changed them), except `byHand`: the one mod the player started the fix on. */
  runAll: (game: GameId, fileId: number, modIds: string[], byHand?: string) =>
    call<FixerRun[]>("fixers_run_all", { game, fileId, modIds, byHand: byHand ?? null }),
  /** Stop watching a fixer's window: runAll returns with what it changed so far. */
  stopWaiting: () => call<void>("fixers_stop_waiting"),
};

// ── keys: rebinding, turning keys off, "only while on screen" and clashes (crates/gacha-core/src/keys.rs) ──

/** One `key =` or `back =` line of a key section. */
export interface KeyLine {
  /** "key", or "back" (steps a cycle backwards). */
  field: "key" | "back" | string;
  /** Its place among the section's lines of the same field. */
  index: number;
  /** As written ("ctrl VK_F6") and readable ("Ctrl+F6"). */
  value: string; label: string;
  /** The author's line when gachamod changed it. */
  original: string | null; originalLabel: string | null;
  off: boolean;
  /** A controller binding. */
  pad: boolean;
}
export interface KeyEntry {
  ini: string; section: string; kind: "cycle" | "toggle" | "hold" | "activate" | string;
  /** What it changes ("Jacket"). */
  name: string; vars: KeyVar[];
  /** The author's condition, without gachamod's part. */
  condition: string | null;
  lines: KeyLine[];
  /** All its lines are off. */
  off: boolean;
  /** It only works while the character is on screen. */
  onScreen: boolean;
}
/** "own": the mod does it itself; "on": gachamod did it; "partial": some files only; "off": keys work any time and
 *  the fix can be made; "cant": nothing found that draws the character; "global": no character (UI mods); "none". */
export type OnScreenState = "own" | "on" | "partial" | "off" | "cant" | "global" | "none";
export interface ModKeys {
  modId: string; inis: string[]; keys: KeyEntry[]; onScreen: OnScreenState | string; onScreenNote: string | null;
  /** gachamod changed or turned off some of the author's keys. */
  changed: boolean;
  /** With "own": the author forgot some keys, and those can be made to wait as well. */
  left?: boolean;
}
export interface KeyTarget { ini: string; section: string; field: string; index: number }
export interface DrawRef { ini: string; section: string }
/** The keys after an edit, the backup that undoes it (null when nothing changed) and a note when needed. */
export interface KeyEdit { keys: ModKeys; backup: Backup | null; note: string | null }
export interface ModBackup { modId: string; name: string; backup: Backup }
export interface ModSkip { modId: string; name: string; reason: string }
export interface OnScreenAll { changed: ModBackup[]; skipped: ModSkip[]; already: number }
/** A mod that has gachamod's on-screen check. `partial`: only some of its files. */
export interface OnScreenMod { modId: string; name: string; character: string | null; enabled: boolean; partial: boolean }
export interface ClashKey {
  modId: string; name: string; character: string | null; ini: string; section: string; field: string; index: number;
  value: string; label: string; what: string; onScreen: boolean;
  /** The automatic "only while on screen" fix can be made for this line. */
  fixable: boolean;
  /** This one has to take another key to end the clash. The others keep theirs. */
  moves: boolean;
  /** The free key for it, as a binding, and how it reads; null when no key is free. */
  to: string | null; toLabel: string | null;
}
/** `keys`: only the lines at fault, which work at any time or share the key with another mod of the same character. `others`: mods that
 *  use the key too and wait until they're on screen, so nothing is wrong with them. `fix`: what ends it. "check": they are never on
 *  screen together, so waiting until they are is enough. "key": they can be, or one can't wait, so one needs another key. */
export interface KeyClash { label: string; keys: ClashKey[]; others: Array<{ modId: string; name: string }>; fix: "check" | "key" }
/** A line and the key it gets. */
export interface KeyMove { target: KeyTarget; binding: string }
export interface SectionOutline { section: string; lines: string[] }
export interface IniOutline { ini: string; namespace: string | null; keys: string[]; sections: SectionOutline[] }

/** A key line on the number pad and the key proposed for it; `to` is null when no key is free. */
export interface NumpadMove { ini: string; section: string; field: string; index: number; label: string; to: string | null }

export const modKeys = {
  list: (game: GameId, id: string) => call<ModKeys>("keys_list", { game, id }),
  /** `binding`: held modifiers then keys, like "ctrl VK_F6" or "XB_LEFT_SHOULDER XB_A". */
  rebind: (game: GameId, id: string, target: KeyTarget, binding: string) => call<KeyEdit>("keys_rebind", { game, id, target, binding }),
  /** Several lines of a mod at once, with one backup. */
  rebindMany: (game: GameId, id: string, moves: KeyMove[]) => call<KeyEdit>("keys_rebind_many", { game, id, moves }),
  numpad: (game: GameId, id: string) => call<NumpadMove[]>("keys_numpad", { game, id }),
  /** Move every number pad line that has a free key, with one backup. */
  numpadMove: (game: GameId, id: string) => call<KeyEdit>("keys_numpad_move", { game, id }),
  setOff: (game: GameId, id: string, ini: string, section: string, off: boolean) => call<KeyEdit>("keys_set_off", { game, id, ini, section, off }),
  /** Take every change gachamod made out of a mod (keys, toggles turned off, the on-screen check), using the copy of
   *  each ini kept from before the first change. */
  putBack: (game: GameId, id: string) => call<KeyEdit>("keys_put_back", { game, id }),
  /** `draw`: the sections that draw the character, when the automatic search can't tell (from the AI helper). */
  onScreen: (game: GameId, id: string, on: boolean, draw: DrawRef[] | null = null) => call<KeyEdit>("keys_on_screen", { game, id, on, draw }),
  onScreenAll: (game: GameId, on: boolean) => call<OnScreenAll>("keys_on_screen_all", { game, on }),
  onScreenMods: (game: GameId) => call<OnScreenMod[]>("keys_on_screen_mods", { game }),
  clashes: (game: GameId) => call<KeyClash[]>("keys_clashes", { game }),
  outline: (game: GameId, id: string) => call<IniOutline[]>("keys_outline", { game, id }),
};

/** Shared packs save as .gmod. Files from before the rename end in .gachamod and still open. */
export const PACK_EXT = "gmod";
export interface ShareCode { code: string; mods: number; unlinked: number; unlinkedNames: string[]; profiles: number }
export const PACK_EXTS = ["gmod", "gachamod"];
export const isPackFile = (path: string) => PACK_EXTS.some((x) => path.toLowerCase().endsWith(`.${x}`));

export const packs = {
  plan: (req: Omit<ExportRequest, "dest" | "files" | "title">) => call<ExportPlan>("pack_plan", { req: { ...req, files: "", dest: "", title: null } }),
  /** The folders a .zip or folder would have. */
  folders: (req: Omit<ExportRequest, "dest" | "files" | "title">) => call<FolderPlan>("pack_folders", { req: { ...req, files: "zip", dest: "", title: null } }),
  export: (req: ExportRequest) => call<ExportResult>("pack_export", { req }),
  inspect: (path: string) => call<PackPreview>("pack_inspect", { path }),
  import: (path: string, opts: ImportOptions) => call<ImportResult>("pack_import", { path, opts }),
  goesOff: (path: string, opts: ImportOptions) => call<GoesOff>("pack_goes_off", { path, opts }),
  /** Take an import back: its mods, downloads and profiles go, and what it replaced or turned off is back. */
  undo: (undo: PackUndo[]) => call<string[]>("pack_undo", { undo }),
  /** Stop the export or import running now. An export fails with kind "cancelled" and leaves no file, an import
   *  answers with what is in already. */
  stop: () => call<void>("pack_stop"),
  /** Put a .gmod file on the clipboard, as Ctrl+C in Explorer does (Windows). */
  copy: (path: string) => call<void>("pack_copy", { path }),
  onProgress: (cb: (p: { done: number; total: number }) => void) => listen<{ done: number; total: number }>(EVENTS.packProgress, cb),
  /** The share code of what `req` picks: links and settings as one line of text. `copy`: onto the clipboard too (Windows). */
  code: (req: Partial<Omit<ExportRequest, "dest" | "files">>, copy: boolean) => call<ShareCode>("pack_code_make", { req, copy }),
  /** The path of a .gmod file made from the code on the clipboard, or in `text`, for the import window. */
  openCode: (text: string | null) => call<string>("pack_code_open", { text }),
};

export const imm = {
  detect: () => call<ImmInfo>("imm_detect"),
  takeover: (game: GameId) => call<ImportResult>("imm_takeover", { game }),
};

export const nrmm = {
  detect: () => call<NrmmInfo>("nrmm_detect"),
  takeover: (game: GameId) => call<ImportResult>("nrmm_takeover", { game }),
};
