// What gachamod is waiting on right now. Every backend call and GameBanana request is noted here with what it does
// and what can hold it up, so a wait is never a blank spinner: the title bar names anything that takes longer than a
// moment (shell/Activity.tsx) and the kit's Waiting says why it may be stuck once it runs long. Owner: SHELL area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { clickWork, isCalledOff, type Work } from "./clickWait";
import { t } from "./i18n";
import { CAN_TEST } from "./testing";

export interface Task {
  id: number;
  /** What it does, as a short sentence: "Reading the Mods folder". */
  what: string;
  /** What can hold it up, shown once it runs long. */
  hold: string;
  started: number;
  /** The backend command it waits on, whose progress (lib/progress.ts) fills its row. */
  cmd?: string;
}

/** A wait shorter than this never shows in the title bar. */
export const SLOW_MS = 1200;
/** Past this, a wait says what could be holding it. */
export const STUCK_MS = 10_000;

const tasks = new Map<number, Task>();
let list: Task[] = [];
let n = 0;
const subs = new Set<() => void>();
let queued = false;
// after the current task, since a call can start while a component renders and React can't update another then
const changed = () => {
  if (queued) return;
  queued = true;
  queueMicrotask(() => { queued = false; list = [...tasks.values()].sort((a, b) => a.started - b.started); subs.forEach((f) => f()); });
};

/** Note a wait for as long as `p` runs. It shows on whatever was pressed for it too (lib/clickWait.ts): give this to
 *  any work that takes a while and isn't a backend call or a web request, which are noted by themselves. */
export function track<T>(p: Promise<T>, what: string, hold: string, cmd?: string): Promise<T> {
  const id = ++n;
  tasks.set(id, { id, what, hold, started: Date.now(), cmd });
  changed();
  return tied(p, { what, hold, cmd }, () => { tasks.delete(id); changed(); });
}

/** `p` as the work of the press it started in, if one did, without a line in the title bar. */
export function tied<T>(p: Promise<T>, work: Work, over?: () => void): Promise<T> {
  const end = clickWork(work);
  return p.then((v) => { over?.(); end(true); return v; }, (e: unknown) => { over?.(); end(isCalledOff(e) ? undefined : false, e); throw e; });
}

/** `p` runs already, started from somewhere else: a press that asks for it too waits for it like for its own. */
export function joins<T>(p: Promise<T>, work: Work = {}): Promise<T> { tied(p, work).catch(() => {}); return p; }

/** Note a backend call for as long as it runs. */
export function trackCall<T>(cmd: string, p: Promise<T>, args?: Record<string, unknown>): Promise<T> {
  const d = describeCall(cmd, args);
  return d ? track(p, d[0], d[1], cmd) : NOBODY_WAITS.has(cmd) ? p : tied(p, { cmd });
}

/** Everything running now, oldest first. Re-renders each second while anything runs, so elapsed times stay current. */
export function useActivity(): Task[] {
  const now = useSyncExternalStore((f) => { subs.add(f); return () => subs.delete(f); }, () => list);
  useTick(now.length > 0);
  return now;
}

/** Seconds since `since`, updated each second while `on`. */
export function useElapsed(since: number, on = true): number {
  useTick(on);
  return Math.floor((Date.now() - since) / 1000);
}

function useTick(on: boolean) {
  const [, set] = useState(0);
  useEffect(() => {
    if (!on) return;
    // a hidden window (minimized, in the tray) has nothing to count on screen
    const timer = window.setInterval(() => { if (!document.hidden) set((x) => x + 1); }, 1000);
    return () => window.clearInterval(timer);
  }, [on]);
}

/** Past this, with several waits that all stand still, something in gachamod itself is stuck. */
export const DEAD_MS = 60_000;
/** gachamod's own work stands still: several of its commands wait at once, for over a minute. What waits for a person, a game, a
 *  download or an answer from the internet says so in `hold`, and doesn't count. */
export const standsStill = (list: readonly Task[], now: number) => list.filter((x) => x.cmd && x.hold === LONG && now - x.started >= DEAD_MS).length >= 3;

export function seconds(s: number): string {
  return s < 60 ? t("{s}s", { s }) : t("{m}m {s}s", { m: Math.floor(s / 60), s: String(s % 60).padStart(2, "0") });
}

// ── what each backend command does, and what can hold it ──

/** Nobody knows what holds it up, so nothing is said. */
export const LONG = "";
/** What holds a kind of work up, only where that is known. */
export const HOLD = {
  disk: LONG,
  db: LONG,
  gb: t("GameBanana is slow to answer. This stops by itself after 30 seconds."),
  github: t("GitHub is slow to answer. This stops by itself after 30 seconds."),
  web: t("The answer is slow to come. This stops by itself after 30 seconds."),
  detect: LONG,
  xxmi: t("An XXMI Launcher window may be waiting for an answer. Check the taskbar."),
  game: t("A launcher window may be waiting for an answer, like a login or an update. Check the taskbar."),
  archive: t("Big files take a while."),
  dialog: t("A window is waiting for you. Look behind gachamod or on another screen."),
} as const;

type Desc = [what: string, hold: string];
const EXACT: Record<string, Desc> = {
  games_detect: [t("Looking for games and XXMI Launcher"), HOLD.detect],
  games_list: [t("Reading your games"), HOLD.db],
  report_reset_id: [t("Resetting the install id"), HOLD.db],
  dev_reload: [t("Bringing the game to the front to reload mods"), t("A game that is still starting or loading can be slow to come to the front.")],
  dev_reload_waiting: [t("Checking which games wait for a reload"), HOLD.db],
  dev_wipe_user_config: [t("Resetting saved mod options"), HOLD.disk],
  dev_unwipe_user_config: [t("Putting back saved mod options"), HOLD.disk],
  game: [t("Reading this game's setup"), HOLD.db],
  game_launch: [t("Starting the game"), t("Steam games wait up to 90 seconds for Steam to sign in, and Steam may restart once. A launcher window may also be waiting for an answer. Check the taskbar.")],
  game_stop: [t("Closing the game"), t("A game can take a few seconds to close, or ask you something first.")],
  game_close: [t("Closing the game"), t("A game can take a few seconds to close, or ask you something first.")],
  game_cancel: [t("Cancelling the start"), HOLD.game],
  game_kick_check: [t("Checking Genshin Impact's d3d11.dll"), HOLD.disk],
  launch_unsafe_off: [t("Turning off Unsafe Mode in XXMI's settings"), HOLD.disk],
  game_set_paths: [t("Saving the game's folders"), HOLD.disk],
  xxmi_status: [t("Reading XXMI Launcher's settings"), HOLD.xxmi],
  xxmi_open: [t("Opening XXMI Launcher"), HOLD.xxmi],
  xxmi_install: [t("Installing XXMI Launcher and the mod loaders"), t("This downloads about 65 MB from GitHub.")],
  imm_detect: [t("Looking for Integrated Mod Manager"), HOLD.disk],
  imm_takeover: [t("Moving mods out of Integrated Mod Manager"), HOLD.disk],
  migrate_detect: [t("Looking for other mod managers"), HOLD.disk],
  migrate_download: [t("Looking up the presets' mods on GameBanana"), HOLD.gb],
  migrate_import: [t("Bringing in mods from the other manager"), HOLD.disk],
  migrate_undo: [t("Putting the other manager's mods back"), HOLD.disk],
  nrmm_detect: [t("Looking for No Reload Mod Manager"), HOLD.disk],
  nrmm_takeover: [t("Moving mods out of No Reload Mod Manager"), HOLD.disk],
  merged_split: [t("Splitting the merged mod"), HOLD.disk],
  library_scan: [t("Reading the Mods folder"), HOLD.disk],
  library_list: [t("Reading your mods"), HOLD.db],
  conflicts_scan: [t("Looking for mods that clash"), HOLD.disk],
  lint_scan: [t("Checking mod files for problems"), HOLD.disk],
  install_local: [t("Installing from a file"), HOLD.archive],
  drag_fetch: [t("Downloading the mod's file to drag it out"), HOLD.gb],
  pack_import: [t("Unpacking a .gmod file"), HOLD.archive],
  pack_export: [t("Packing mods"), HOLD.archive],
  pack_inspect: [t("Reading a .gmod file"), HOLD.archive],
  pack_plan: [t("Working out what goes in the pack"), HOLD.disk],
  pack_folders: [t("Working out what goes in the pack"), HOLD.disk],
  pack_code_make: [t("Making a share code"), HOLD.disk],
  pack_code_open: [t("Reading the share code"), HOLD.disk],
  mods_merge: [t("Merging mods"), HOLD.disk],
  mods_put_together: [t("Putting mods back together"), HOLD.disk],
  mods_take_apart: [t("Taking the mods apart again"), HOLD.disk],
  mods_remove: [t("Moving mods to the trash"), HOLD.disk],
  mods_overlapping: [t("Checking which mods change the same parts"), HOLD.disk],
  mods_together: [t("Checking which mods change the same parts"), HOLD.disk],
  mods_suggest_parents: [t("Looking for mods that go with another mod"), HOLD.disk],
  mods_dismiss_parent: [t("Saving that you said no"), HOLD.db],
  mod_mesh: [t("Reading the model"), HOLD.disk],
  mod_fetch_preview: [t("Downloading a preview"), HOLD.gb],
  hash_lookup: [t("Matching mods with GameBanana"), HOLD.gb],
  owned_fetch: [t("Reading your characters online"), HOLD.web],
  direct_files: [t("Looking for the files behind the link"), HOLD.web],
  characters_sync: [t("Saving the character list"), HOLD.db],
  app_update_check: [t("Checking for a gachamod update"), HOLD.github],
  app_update_install: [t("Downloading the gachamod update"), HOLD.github],
  app_update_status: [t("Reading the update status"), HOLD.db],
  app_update_done: [t("Reading the update status"), HOLD.db],
  extensions_repos: [t("Reading extension lists"), HOLD.github],
  extensions_fetch: [t("Reading an extension list"), HOLD.github],
  extensions_install: [t("Installing an extension"), HOLD.github],
  library_get: [t("Looking for the library on GameBanana"), HOLD.github],
  fixers_download: [t("Downloading a fix tool"), HOLD.github],
  fixers_github: [t("Downloading a fix tool from GitHub"), HOLD.github],
  fixers_remove: [t("Deleting a fix tool"), HOLD.disk],
  fixers_run_all: [t("Watching what the fixer changes"), t("Run the fixer in the window it opened. gachamod carries on once the fixer stops changing files, or when you choose Stop waiting.")],
  fixers_run: [t("Running the fixer on the mod"), t("If the fixer opened a window, close it to carry on. A fixer waiting for a key press stops after 2 minutes.")],
  game_disconnect: [t("Disconnecting the game"), LONG],
  xxmi_uninstall: [t("Uninstalling the mod loaders"), LONG],
  app_reset: [t("Getting ready to start over"), HOLD.disk],
  app_relaunch: [t("Restarting gachamod"), HOLD.disk],
  setup_games: [t("Reading what setup left"), HOLD.disk],
  fixes_apply: [t("Updating mods for the new game version"), HOLD.disk],
  fixes_history: [t("Reading which fixes were made"), HOLD.disk],
  settings_set: [t("Saving the setting"), HOLD.db],
  settings_import: [t("Bringing in settings"), HOLD.disk],
  settings_import_preview: [t("Reading the settings file"), HOLD.disk],
  settings_import_undo: [t("Putting your settings back"), HOLD.disk],
  settings_export: [t("Saving your settings to a file"), HOLD.disk],
  trash_purge: [t("Emptying the trash"), HOLD.disk],
  archive_forget: [t("Deleting removed mods"), LONG],
  storage_measure: [t("Measuring disk space"), t("A big library takes a while. The rest of gachamod works meanwhile.")],
  storage_cancel: [t("Pausing the measure"), HOLD.disk],
  storage_unused: [t("Saving the unused mods setting"), HOLD.db],
  storage_cleanup_list: [t("Looking for mods to clean up"), t("A big library takes a while. The rest of gachamod works meanwhile.")],
  storage_cleanup_auto: [t("Checking for unused mods"), HOLD.db],
  storage_remove_copies: [t("Moving copies to the trash"), HOLD.disk],
  storage_recycle_archives: [t("Moving archives to the Recycle Bin"), LONG],
  storage_clear: [t("Clearing saved copies"), LONG],
  backup_entries: [t("Reading backups"), HOLD.disk],
  backup_list: [t("Reading backups"), HOLD.disk],
  backup_recycle: [t("Moving backups to the Recycle Bin"), LONG],
  profile_activate: [t("Switching profile"), HOLD.disk],
  overlay_profile: [t("Switching profile"), HOLD.disk],
  profile_versions: [t("Reading earlier versions of the profile"), HOLD.db],
  profile_restore_version: [t("Restoring an earlier version of the profile"), HOLD.disk],
  ai_chatbots_installed: [t("Looking for AI apps"), HOLD.disk],
  ai_clis: [t("Looking for Claude Code, Codex, Antigravity CLI, and Gemini CLI"), HOLD.disk],
  ai_keys: [t("Reading the saved API keys"), HOLD.disk],
  ai_key_set: [t("Checking the key with the provider"), HOLD.web],
  ai_key_remove: [t("Removing the API key"), HOLD.disk],
  ai_mod_files: [t("Reading the mods' files for the chatbot"), HOLD.disk],
  ai_run: [t("Waiting on the chatbot's answer"), t("Long answers, like a whole theme, take a minute or two. gachamod stops waiting after 10 minutes, or press Stop in the AI helper.")],
  ai_cancel: [t("Stopping the chatbot"), HOLD.disk],
  ai_cli_sign_in: [t("Opening the sign-in window"), HOLD.disk],
  feedback_send: [t("Sending your feedback"), HOLD.web],
  report_save: [t("Saving the report"), HOLD.disk],
  ...(CAN_TEST ? {
    sandbox_start: [t("Making the sandbox and starting gachamod in it"), t("Copying a big Mods folder takes a while.")],
    sandbox_open: [t("Starting gachamod in the sandbox"), HOLD.disk],
    sandbox_close: [t("Closing the sandbox"), HOLD.db],
    tests_set: [t("Saving the checklist"), HOLD.disk],
    game_check_send: [t("Sending the check's results"), HOLD.web],
  } satisfies Record<string, Desc> : {}),
  admin_set_always: [t("Changing how gachamod starts"), HOLD.disk],
  app_restart_admin: [t("Waiting for Windows to allow administrator"), HOLD.dialog],
  graphics_set: [t("Setting up the filters"), HOLD.disk],
  graphics_pack: [t("Loading the effects"), HOLD.disk],
  switcher_shown: [t("The game is loading the change"), t("Each mod takes the game longer the first time after it starts, big ones most")],
  switcher_set: [t("Setting up skin switching"), HOLD.disk],
  pak_loader_set: [t("Setting up the mod loader"), HOLD.disk],
  code_set: [t("Setting up the mod loader"), HOLD.disk],
  code_mine: [t("Putting it into the game"), HOLD.disk],
  code_prefer: [t("Putting it into the game"), HOLD.disk],
  code_settings: [t("Reading the mod's settings"), HOLD.disk],
  code_settings_set: [t("Saving the mod's settings"), HOLD.disk],
  shortcuts_create: [t("Making the shortcut"), HOLD.disk],
  shortcuts_remove: [t("Taking the shortcut off the desktop"), HOLD.disk],
  shortcuts_create_game: [t("Making the shortcut"), HOLD.disk],
  shortcuts_remove_game: [t("Taking the shortcut off the desktop"), HOLD.disk],
  shortcuts_follow: [t("Changing the quickstart icon"), HOLD.disk],
  open_path: [t("Opening the file or folder"), HOLD.disk],
  reveal_path: [t("Opening the file's folder"), HOLD.disk],
  open_url: [t("Opening your browser"), t("Your browser starting can take a moment.")],
  app_close: [t("Closing gachamod"), HOLD.db],
  hotkeys_sync: [t("Setting up the hotkeys"), HOLD.db],
  hotkeys_pause: [t("Setting up the hotkeys"), HOLD.db],
  games_adopt: [t("Looking for your games"), HOLD.disk],
  game_set_shown: [t("Saving which games show"), HOLD.db],
  game_icon: [t("Reading the game's icon"), HOLD.disk],
  patches_refresh: [t("Looking for new fixes"), HOLD.github],
  patches_characters: [t("Reading the new characters"), HOLD.db],
  conflict_ignore: [t("Saving which conflicts to ignore"), HOLD.db],
  conflict_ignore_groups: [t("Saving which conflicts to ignore"), HOLD.db],
  conflict_drop: [t("Taking the shared parts out of a mod"), HOLD.disk],
  log_tail: [t("Reading the log"), HOLD.disk],
  shortcuts_state: [t("Reading which shortcuts are on the desktop"), HOLD.disk],
  extensions_list: [t("Reading your extensions"), HOLD.disk],
  extensions_themes: [t("Reading your extensions"), HOLD.disk],
  extensions_install_file: [t("Installing an extension"), HOLD.disk],
  extensions_link_folder: [t("Installing an extension"), HOLD.disk],
  extensions_remove: [t("Removing the extension"), HOLD.disk],
  extensions_restore: [t("Putting the extension back"), HOLD.disk],
  extensions_pack_folder: [t("Packing the extension"), HOLD.disk],
  extensions_pack_theme: [t("Packing the extension"), HOLD.disk],
  foreign_import: [t("Bringing in what another manager saved"), HOLD.disk],
  foreign_undo: [t("Undoing the import"), HOLD.disk],
  keys_rebind: [t("Changing a mod's key"), HOLD.disk],
  keys_rebind_many: [t("Changing a mod's key"), HOLD.disk],
  keys_set_off: [t("Changing a mod's key"), HOLD.disk],
  keys_put_back: [t("Putting back a mod's keys"), HOLD.disk],
  keys_on_screen: [t("Changing when mods' toggles work"), HOLD.disk],
  keys_on_screen_all: [t("Changing when mods' toggles work"), HOLD.disk],
  launch_config_set: [t("Saving launch options"), HOLD.xxmi],
  live_add: [t("Adding to live skins"), HOLD.disk],
  live_remove: [t("Taking out of live skins"), HOLD.disk],
  live_set_all: [t("Setting up live skins"), HOLD.disk],
  live_pick: [t("Switching the skin in game"), HOLD.db],
  live_menu_set: [t("Saving the in-game menu's settings"), HOLD.db],
  overlay_pick: [t("Switching the skin in game"), HOLD.db],
  overlay_toggle: [t("Changing a toggle in game"), HOLD.db],
  overlay_open_app: [t("Opening gachamod"), HOLD.db],
  mod_inspect: [t("Reading the mod's files"), HOLD.disk],
  mod_parts: [t("Reading the mod's parts"), HOLD.disk],
  mod_set_part: [t("Toggling part of the mod"), HOLD.disk],
  mod_set_var: [t("Changing the mod's options"), HOLD.disk],
  mod_set_preview: [t("Changing the mod's picture"), HOLD.disk],
  mod_set_preview_data: [t("Changing the mod's picture"), HOLD.disk],
  mod_custom_preview: [t("Changing the mod's picture"), HOLD.disk],
  mod_clear_preview: [t("Changing the mod's picture"), HOLD.disk],
  mod_update_meta: [t("Saving the mod's details"), HOLD.db],
  mods_set_enabled: [t("Toggling mods"), HOLD.disk],
  mods_mark_updates: [t("Saving which mods have an update"), HOLD.db],
  mods_set_pages: [t("Saving the mod's details"), HOLD.db],
  integration_set: [t("Changing app links"), HOLD.db],
  owned_set: [t("Saving your characters"), HOLD.db],
  owned_import: [t("Bringing in your characters"), HOLD.db],
  owned_import_file: [t("Bringing in your characters"), HOLD.disk],
  owned_export: [t("Saving your characters to a file"), HOLD.disk],
  owned_export_file: [t("Saving your characters to a file"), HOLD.disk],
  profiles_list: [t("Reading your profiles"), HOLD.db],
  profile_create: [t("Saving the profile"), HOLD.db],
  profile_update: [t("Saving the profile"), HOLD.db],
  profile_capture: [t("Saving the profile"), HOLD.db],
  profile_restore: [t("Saving the profile"), HOLD.db],
  profiles_deleted: [t("Reading your profiles"), HOLD.db],
  profile_restore_deleted: [t("Restoring the profile"), HOLD.db],
  profile_set_mods: [t("Saving the profile"), HOLD.disk],
  profiles_reorder: [t("Saving the profile"), HOLD.db],
  profile_delete: [t("Deleting the profile"), HOLD.disk],
  report_set: [t("Saving what gachamod sends"), HOLD.db],
  trash_restore: [t("Putting back removed mods"), HOLD.disk],
  setup_available: [t("Looking for gachamod setup"), HOLD.disk],
  setup_open: [t("Opening gachamod setup"), HOLD.disk],
};
/** By prefix, for everything not named above. */
const PREFIX: Array<[string, Desc]> = [
  ["settings_", [t("Reading settings"), HOLD.db]],
  ["gb_sign_in", [t("Looking for a GameBanana sign-in in your browser"), HOLD.gb]],
  ["gb_like", [t("Sending your like to GameBanana"), HOLD.gb]],
  ["gb_subscribe", [t("Subscribing on GameBanana"), HOLD.gb]],
  ["gb_subscribed_mods", [t("Reading your GameBanana subscriptions"), HOLD.gb]],
  ["gb_thank", [t("Sending your thanks to GameBanana"), HOLD.gb]],
  ["gb_remote_enroll", [t("Pairing with GameBanana"), HOLD.gb]],
  ["gb_", [t("Waiting on GameBanana"), HOLD.gb]],
  ["queue_", [t("Updating the download list"), HOLD.db]],

  ["extensions_", [t("Working on extensions"), HOLD.disk]],
  ["owned_", [t("Reading your characters"), HOLD.db]],
  ["characters", [t("Reading the character list"), HOLD.db]],
  ["profile", [t("Working on profiles"), HOLD.disk]],
  ["keys_", [t("Reading mod keys"), HOLD.disk]],
  ["keylist_set", [t("Saving the key list settings"), HOLD.disk]],
  ["keylist_choose", [t("Saving which mods the key list shows"), HOLD.db]],
  ["keylist_choose_many", [t("Saving which mods the key list shows"), HOLD.db]],
  ["keylist_", [t("Reading mod keys"), HOLD.disk]],
  ["otherkeys_move", [t("Changing gachamod's key"), HOLD.disk]],
  ["otherkeys_change", [t("Changing the other app's key"), LONG]],
  ["otherkeys_keep", [t("Saving which key stays"), HOLD.db]],
  ["otherkeys_", [t("Reading other apps' keys"), HOLD.disk]],
  ["live_", [t("Talking to the running game"), HOLD.disk]],
  ["overlay_", [t("Updating the in-game menu"), HOLD.disk]],
  ["mod_", [t("Working on a mod"), HOLD.disk]],
  ["mods", [t("Working on mods"), HOLD.disk]],
  ["library_", [t("Working on your mods"), HOLD.disk]],
  ["trash_", [t("Reading the trash"), HOLD.disk]],
  ["backup_", [t("Restoring files"), HOLD.disk]],
  ["archive_", [t("Reading downloaded archives"), HOLD.disk]],
  ["foreign_", [t("Reading another mod manager's files"), HOLD.disk]],
  ["fixes_", [t("Checking mods against the game version"), HOLD.disk]],
  ["fixers_", [t("Reading fix tools"), HOLD.disk]],
  ["lint_", [t("Fixing mod files"), HOLD.disk]],
  ["dev_", [t("Running a developer tool"), HOLD.disk]],
  ["launch_", [t("Reading launch options"), HOLD.xxmi]],
  ["integration", [t("Reading app links"), HOLD.db]],
  ["report_", [t("Reading what gachamod sends"), HOLD.db]],
  ["reports_", [t("Reading reports"), HOLD.disk]],
  ...(CAN_TEST ? [["sandbox_", [t("Reading sandboxes"), HOLD.disk]], ["tests_", [t("Reading the checklist"), HOLD.disk]], ["game_check_", [t("Reading the game's setup"), HOLD.disk]]] satisfies Array<[string, Desc]> : []),
  ["render_", [t("Reading the rendering log"), HOLD.disk]],
  ["admin_", [t("Checking how gachamod runs"), HOLD.disk]],
];

/** Commands that run in the background where nobody waits on them (usage counts, log lines): they show nowhere. */
const NOBODY_WAITS = new Set(["telemetry_events", "log_write", "report_ui_error", "render_events", "game_check_saved", "game_check_menu", "save_look", "first_screen_next", "first_screen_save", "keylist_names", "keylist_values", "keylist_starts", "profile_stays_on",
  // a toggle in the menu over the game shows the new look at once, and more clicks on it count (screens/ingame/toggles.ts)
  "overlay_toggle", "overlay_clicked"]);
/** Commands that wait on the person (a drag out of the window) or read something along the way, and so never count as
 *  slow in the title bar. What was pressed for them still shows it. */
const WAITS_ON_PERSON = new Set(["gb_content_settings", "gb_mod_me", "gb_subscribed_mods", "gb_remote_queue", "drag_out", "demo_dialog"]);

/** What a backend command does and what can hold it. `args`: what it was called with, where the words depend on it. */
export function describeCall(cmd: string, args?: Record<string, unknown>): Desc | null {
  if (WAITS_ON_PERSON.has(cmd) || NOBODY_WAITS.has(cmd)) return null;
  if (cmd === "mods_set_enabled" && (args?.ids as unknown[] | undefined)?.length === 1) return [t("Toggling mod"), HOLD.disk];
  const hit = EXACT[cmd] ?? PREFIX.find(([p]) => cmd.startsWith(p))?.[1];
  return hit ?? [t("Working"), LONG];
}
