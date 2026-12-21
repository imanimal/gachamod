// What gachamod is waiting on right now. Every backend call and GameBanana request is noted here with what it does
// and what can hold it up, so a wait is never a blank spinner: the title bar names anything that takes longer than a
// moment (shell/Activity.tsx) and the kit's Waiting says why it may be stuck once it runs long. Owner: SHELL area.
import { useEffect, useState, useSyncExternalStore } from "react";
import { t } from "./i18n";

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

/** Note a wait; the function it returns ends it. */
export function begin(what: string, hold: string, cmd?: string): () => void {
  const id = ++n;
  tasks.set(id, { id, what, hold, started: Date.now(), cmd });
  changed();
  return () => { if (tasks.delete(id)) changed(); };
}

/** Note a wait for as long as `p` runs. */
export function track<T>(p: Promise<T>, what: string, hold: string, cmd?: string): Promise<T> {
  const end = begin(what, hold, cmd);
  return p.finally(end);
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

export function seconds(s: number): string {
  return s < 60 ? t("{s}s", { s }) : t("{m}m {s}s", { m: Math.floor(s / 60), s: String(s % 60).padStart(2, "0") });
}

// ── what each backend command does, and what can hold it ──

export const HOLD = {
  disk: t("A sleeping drive, an antivirus scan, or OneDrive still syncing can hold this up."),
  db: t("Another task, like a mod scan or a big install, can hold this up."),
  gb: t("A slow connection, a VPN, or GameBanana being down can hold this up. It gives up after 30 seconds."),
  github: t("A slow connection or a VPN can hold this up. It gives up after 30 seconds."),
  web: t("A slow connection or a VPN can hold this up. It gives up after 30 seconds."),
  detect: t("A Steam library on a sleeping or unplugged drive can hold this up."),
  xxmi: t("An XXMI Launcher window may be waiting for an answer. Check the taskbar."),
  game: t("A launcher window may be waiting for an answer, like a login or an update. Check the taskbar."),
  archive: t("Big archives take a while, more so on a slow drive or with an antivirus scanning each file."),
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
  game_kick_check: [t("Checking Genshin Impact's d3d11.dll"), HOLD.disk],
  launch_unsafe_off: [t("Turning off Unsafe Mode in XXMI's settings"), HOLD.disk],
  game_kick_fix_done: [t("Saving that you did the fix"), HOLD.db],
  game_set_paths: [t("Saving the game's folders"), HOLD.disk],
  xxmi_status: [t("Reading XXMI Launcher's settings"), HOLD.xxmi],
  xxmi_open: [t("Opening XXMI Launcher"), HOLD.xxmi],
  xxmi_install: [t("Installing XXMI Launcher and the mod loaders"), t("This downloads about 65 MB from GitHub. A slow connection, a VPN, or an antivirus scan can hold it up.")],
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
  pack_import: [t("Unpacking a .gmod file"), HOLD.archive],
  pack_export: [t("Packing a .gmod file"), HOLD.archive],
  pack_inspect: [t("Reading a .gmod file"), HOLD.archive],
  pack_plan: [t("Working out what goes in the pack"), HOLD.disk],
  mods_merge: [t("Merging mods"), HOLD.disk],
  mods_remove: [t("Moving mods to the trash"), HOLD.disk],
  mods_overlapping: [t("Checking which mods change the same parts"), HOLD.disk],
  mods_suggest_parents: [t("Looking for mods that go with another mod"), HOLD.disk],
  mods_dismiss_parent: [t("Saving that you said no"), HOLD.db],
  mod_mesh: [t("Reading the model"), HOLD.disk],
  mod_fetch_preview: [t("Downloading a preview"), HOLD.gb],
  hash_lookup: [t("Matching mods with GameBanana"), HOLD.gb],
  owned_fetch: [t("Reading your characters online"), HOLD.web],
  characters_sync: [t("Saving the character list"), HOLD.db],
  app_update_check: [t("Checking for a gachamod update"), HOLD.github],
  app_update_install: [t("Downloading the gachamod update"), HOLD.github],
  app_update_status: [t("Reading the update status"), HOLD.db],
  app_update_done: [t("Reading the update status"), HOLD.db],
  extensions_repos: [t("Reading extension lists"), HOLD.github],
  extensions_fetch: [t("Reading an extension list"), HOLD.github],
  extensions_install: [t("Installing an extension"), HOLD.github],
  fixers_download: [t("Downloading a fix tool"), HOLD.github],
  fixers_github: [t("Downloading a fix tool from GitHub"), HOLD.github],
  fixers_remove: [t("Deleting a fix tool"), HOLD.disk],
  fixers_run_all: [t("Watching what the fixer changes"), t("Run the fixer in the window it opened. gachamod carries on once the fixer stops changing files, or when you choose Stop waiting.")],
  fixers_run: [t("Running the fixer on the mod"), t("If the fixer opened a window, close it to carry on. A fixer waiting for a key press stops after 2 minutes.")],
  xxmi_uninstall: [t("Uninstalling the mod loaders"), t("A running game or XXMI Launcher can hold this up.")],
  app_reset: [t("Getting ready to start over"), HOLD.disk],
  app_relaunch: [t("Restarting gachamod"), HOLD.disk],
  setup_games: [t("Reading what setup left"), HOLD.disk],
  fixes_apply: [t("Updating mods for the new game version"), HOLD.disk],
  settings_import: [t("Bringing in settings"), HOLD.disk],
  settings_export: [t("Saving your settings to a file"), HOLD.disk],
  trash_purge: [t("Emptying the trash"), HOLD.disk],
  archive_forget: [t("Deleting removed mods"), t("A program that has the files open can hold this up.")],
  storage_measure: [t("Measuring disk space"), t("A big library on a slow or sleeping drive takes a while. It runs in the background, so the rest of gachamod works meanwhile.")],
  storage_cancel: [t("Pausing the measure"), HOLD.disk],
  storage_unused: [t("Saving the unused mods setting"), HOLD.db],
  storage_cleanup_list: [t("Looking for mods to clean up"), t("Each mod's files are read to find copies and missing files, which takes a while on a big library.")],
  storage_cleanup_auto: [t("Checking for unused mods"), HOLD.db],
  storage_remove_copies: [t("Moving copies to the trash"), HOLD.disk],
  storage_recycle_archives: [t("Moving archives to the Recycle Bin"), t("A download or an antivirus scan using the files can hold this up.")],
  storage_clear: [t("Clearing saved copies"), t("A game or an antivirus scan using the files can hold this up.")],
  backup_entries: [t("Reading backups"), HOLD.disk],
  backup_list: [t("Reading backups"), HOLD.disk],
  backup_recycle: [t("Moving backups to the Recycle Bin"), t("An antivirus scan using the files can hold this up.")],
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
  ai_run: [t("Waiting on the chatbot's answer"), t("Long answers, like a whole theme, take a minute or two. It stops after 10 minutes, or press Stop in the AI helper.")],
  ai_cancel: [t("Stopping the chatbot"), HOLD.disk],
  ai_cli_sign_in: [t("Opening the sign-in window"), HOLD.disk],
  feedback_send: [t("Sending your feedback"), HOLD.web],
  admin_set_always: [t("Changing how gachamod starts"), HOLD.disk],
  app_restart_admin: [t("Waiting for Windows to allow administrator"), HOLD.dialog],
  shortcuts_create: [t("Making the shortcut"), HOLD.disk],
  shortcuts_remove: [t("Taking the shortcut off the desktop"), HOLD.disk],
  shortcuts_create_game: [t("Making the shortcut"), HOLD.disk],
  shortcuts_remove_game: [t("Taking the shortcut off the desktop"), HOLD.disk],
  shortcuts_follow: [t("Changing the quickstart icon"), HOLD.disk],
  game_check_send: [t("Sending the check's results"), HOLD.web],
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
  ["otherkeys_change", [t("Changing the other app's key"), t("The other app still closing or an antivirus scan can hold this up.")]],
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
  ["render_", [t("Reading the rendering log"), HOLD.disk]],
  ["admin_", [t("Checking how gachamod runs"), HOLD.disk]],
  ["game_check_", [t("Reading the game's setup"), HOLD.disk]],
];

/** Commands that wait on the person (a file dialog, a sign-in window), or run in the background where nobody waits on
 *  them (usage counts, log lines), and so never count as slow. */
const WAITS_ON_PERSON = new Set(["gb_content_settings", "gb_mod_me", "gb_subscribed_mods", "gb_remote_queue","telemetry_events", "log_write", "report_ui_error", "render_events", "game_check_saved", "game_check_menu", "save_look"]);

/** What a backend command does and what can hold it. */
export function describeCall(cmd: string): Desc | null {
  if (WAITS_ON_PERSON.has(cmd)) return null;
  const hit = EXACT[cmd] ?? PREFIX.find(([p]) => cmd.startsWith(p))?.[1];
  return hit ?? [t("Working"), t("It may be waiting for another task, like a mod scan, to finish.")];
}
