// What the window asks about before it does it, for the command line: the same things need an option that says the risk out
// loud. `riskOf` is what `call` goes by: it knows every command of the backend, and refuses one that isn't in a list here, so
// a new command can't get around the question (risks.test.ts goes over all of them). Owner: SYSTEM area.
import { testingOn } from "../lib/testing";
import { No } from "./answer";

export const TRUST = "i-trust-this-program";
export const YES = "yes";

export interface Risk { flag: typeof TRUST | typeof YES; text: string }

/** Throws when the option that says yes to this risk wasn't typed. */
export function need(given: (flag: string) => boolean, r: Risk, data: unknown = null) {
  if (!given(r.flag)) throw new No(`${r.text}${r.text.includes("\n") ? "\n" : " "}Nothing was changed. If that's fine with the person who plays, add --${r.flag}`, "ask", data);
}

// ── every command of the backend, in the list that says what it does ──

const set = (words: string) => new Set(words.trim().split(/\s+/));

/** Only reads. What gachamod writes down for itself on the way (a picture's copy, a mod's id) counts as reading. */
const READS = set(`
  admin_state ai_chatbots_installed ai_clis ai_keys ai_mod_files app_data_dir app_info app_update_check app_update_status archive_list
  backup_entries backup_list characters_list code_settings code_state conflicts_scan dev_log_tail dev_reload_waiting dev_status direct_files
  extensions_list extensions_look extensions_made extensions_needs extensions_peek extensions_repos extensions_themes
  fixers_list fixers_question fixes_facts fixes_health fixes_history fixes_info fixes_loose fixes_question foreign_detect game_check_menu game_check_saved game_check_setup game_icon game_kick_check
  games_list gb_account gb_content_settings gb_following gb_mod_me gb_remote_queue gb_remote_state gb_subscribed_mods graphics_packs graphics_status
  hash_lookup imm_detect integrations_get keylist_get keylist_starts keylist_values keys_clashes keys_list keys_numpad keys_on_screen_mods keys_outline
  launch_config_get library_list library_scan lint_scan live_info log_tail migrate_detect mod_custom_preview mod_get mod_inspect mod_mesh mod_parts
  mods_off_for mods_overlapping mods_splits mods_together mods_suggest_parents nrmm_detect otherkeys_ask otherkeys_clashes otherkeys_copies otherkeys_kept owned_export owned_list placed_by_hand
  pack_folders pack_goes_off pack_inspect pack_plan patches_characters profile_members profile_snapshot profile_stays_on profile_versions profiles_deleted profiles_list queue_get
  report_state reports_dir reports_list sandbox_info sandbox_list sandbox_managers settings_get settings_import_preview setup_available shortcuts_state
  storage_cleanup_list storage_measure switcher_shown switcher_status tests_get translate_file trash_list xxmi_status`);

/** Changes what one click in the window changes without a question: a second call, a backup, the trash or the answer itself
 *  takes it back, or there's nothing to lose. */
const CLICKS = set(`
  ai_cancel app_show backup_restore code_prefer code_set code_settings_set conflict_drop conflict_ignore conflict_ignore_groups dev_reload dev_unwipe_user_config
  fix_move_in fixers_download fixers_github fixers_stop_waiting fixes_apply fixes_question_close foreign_import
  game_cancel game_close game_set_shown game_stop games_detect graphics_pack graphics_preset graphics_set hotkeys_sync integration_set
  keylist_choose keylist_choose_many keylist_set keys_numpad_move keys_on_screen keys_on_screen_all keys_put_back keys_rebind keys_rebind_many keys_set_off
  launch_unsafe_off library_get lint_fix live_add live_menu_set live_pick live_remove live_set_all merged_split
  mod_clear_preview mod_fetch_preview mod_set_part mod_set_preview mod_set_var mod_update_meta mods_dismiss_parent mods_leave_splits mods_merge mods_put_together mods_set_enabled mods_set_pages
  open_url otherkeys_keep otherkeys_move owned_fetch owned_import owned_import_file owned_set pack_code_make pack_code_open pack_copy pack_stop pak_loader_set patches_refresh placed_add
  profile_activate profile_create profile_restore_deleted profile_restore_version profile_set_mods profile_update profiles_reorder
  queue_cancel queue_choose queue_from_last_time queue_pause queue_resume queue_retry queue_retry_many report_save reveal_path shortcuts_create shortcuts_create_game storage_cancel switcher_set tests_set translate_get trash_restore`);

const saysYes = (words: string, text: (cmd: string) => string, flag: Risk["flag"] = YES) => [...set(words)].map((cmd) => [cmd, { flag, text: text(cmd) }] as const);
/** Needs a yes each time. */
const ASKS = new Map<string, Risk>([
  // deletes something, or takes it away in a way Undo doesn't bring back
  ...saysYes(`mods_remove trash_purge archive_forget profile_delete app_reset xxmi_uninstall storage_remove_copies storage_recycle_archives
    storage_clear storage_cleanup_auto backup_recycle dev_wipe_user_config dev_clear_shader_cache dev_clear_frame_dumps fixers_remove extensions_remove
    settings_import ai_key_remove game_disconnect sandbox_close queue_remove queue_remove_many report_reset_id shortcuts_remove shortcuts_remove_game`, (cmd) => `${cmd} deletes or takes away something.`),
  // the record the window keeps for Undo names files and folders: written by hand, it could name any
  ...saysYes("migrate_undo pack_undo foreign_undo mods_take_apart settings_import_undo profile_restore", (cmd) => `${cmd} deletes, moves, and writes over what you name in it. gachamod-cli undo takes back the last change safely.`),
  ...saysYes("profile_capture", () => "This puts the mods that are on now in place of the ones in the profile."),
  // moves another manager's mods, which nothing takes back
  ...saysYes("imm_takeover nrmm_takeover", () => "This moves the other manager's mods into Mods, and Undo can't move them back."),
  // writes a file where it's told to
  ...saysYes("settings_export owned_export_file pack_export extensions_pack_folder extensions_pack_theme", () => "This writes a file in the place you named, over the one that's there."),
  ...saysYes("pack_import", () => "This installs what somebody put in the file, and can replace mods and switch profiles. pack_inspect shows what's in it."),
  ...saysYes("otherkeys_change", () => "This changes another program's settings."),
  // goes out in the player's name
  ...saysYes("feedback_send game_check_send gb_follow gb_like gb_subscribe gb_thank gb_sign_in gb_sign_out gb_switch gb_forget_account gb_remote_pair gb_remote_enroll gb_remote_unpair ai_key_set", (cmd) => `${cmd} goes out in the player's name.`),
  ...saysYes("fixes_vote", () => "This tells other players whether a fix works, which only somebody who saw it in the game knows."),
  // starts something of gachamod's own, or closes it
  ...saysYes("app_relaunch app_restart_admin app_update_install setup_open sandbox_open sandbox_start ai_cli_sign_in", (cmd) => `${cmd} opens a program or closes gachamod.`),
  ...saysYes("admin_set_always", () => "This changes whether gachamod runs as administrator."),
  // lets a program or code somebody else made run, now or at the next start of a game
  ...saysYes(`ai_run extensions_install extensions_install_file extensions_link_folder extensions_make extensions_open_app extensions_restore
    code_mine fixers_allow fixers_run fixers_run_all open_path xxmi_install xxmi_open`, () => "This lets a program or code run that gachamod didn't make.", TRUST),
  ...saysYes("game_set_paths games_adopt", () => "Play starts the game and the mod loader from the folders you name here.", TRUST),
]);
/** Asks only when it's turned on: `on: false` is fine. Only what the backend itself calls `on` counts. */
const ASKS_ON = new Map<string, Risk>([
  ...saysYes("extensions_allow extensions_set_enabled", () => "This lets a program or code run that gachamod didn't make.", TRUST),
]);
/** Asks for some of what it can be told. */
const ASKS_FOR: Record<string, (a: Record<string, unknown>) => Risk | null> = {
  settings_set: (a) => { settable(a.key); return null; },
  migrate_import: (a) => ((a.options as { mode?: unknown } | undefined)?.mode === "copy" ? null : { flag: YES, text: "This empties the other manager's folder." }),
  storage_unused: (a) => {
    const said = (x: unknown) => x !== undefined && x !== null;
    if (!said(a.days) || (a.days === 0 && (!said(a.allowed) || a.allowed === false))) return null;
    return { flag: YES, text: "gachamod then removes mods by itself that you didn't turn on for that long." };
  },
  // a start through a program of somebody's choosing, as a settings file from somebody else could bring
  launch_config_set: (a) => {
    const c = (a.config ?? {}) as { preLaunch?: { command?: unknown }; postLoad?: { command?: unknown }; customExe?: unknown; dll?: { injectLibraries?: unknown } | null };
    return c.preLaunch?.command || c.postLoad?.command || c.customExe || c.dll?.injectLibraries ? { flag: TRUST, text: "These settings can run a program of their own when the game starts, or load one into it." } : null;
  },
};

/** The window's own business, which means nothing or does harm from outside. */
const OWN = /^(cli_\w+|overlay_\w+|drag_\w+|first_screen_\w+|render_\w+|startup_opened|start_done|app_close|app_tray_words|app_update_done|setup_games|save_look|hotkeys_pause|telemetry_events|log_write|report_ui_error|shortcuts_follow|characters_sync|keylist_names|mod_set_preview_data|extensions_(page_ready|fetch|read_file|list_dir|storage_get|storage_set|set_mods|options|set_options|profiles|use_profile|save_profile|queue))$/;
/** Has checks of the window's in front of it, which the command line's own word has too. */
const INSTEAD: Record<string, string> = {
  game_launch: "play", install_local: "install", queue_add: "install", migrate_download: "import bring --download-missing", mods_mark_updates: "updates check", report_set: "settings set usage-counts, or crash-reports",
};

// ── settings_set ──

/** The settings `call settings_set` changes: how things look, and nothing a warning, a program, the player's files or what goes
 *  online hangs on. Only these, letter by letter. */
export const SETTABLE: ReadonlySet<string> = set(`browse.banner browse.translate browse.translateEnglish fun.chill fun.motd fun.pull fun.seasonal gb.creatorStyles gb.supportLinks gb.uberstyles
  overlay.background overlay.closeAfterPick overlay.keysScope overlay.togglesFolded overlay.togglesTall`);
/** What does the job for the others, by the end of the key, small letters. Only for the answer. */
const PROPER: Array<[RegExp, string]> = [
  [/(^|\.)reshade$/, "settings set reshade"], [/(^|\.)optiscaler$/, "settings set optiscaler"], [/^(sp\.silverium|nte\.anomaly)$/, "settings set skin-switching"], [/^nte\.loader$/, "settings set loader"],
  [/^trash\.days$/, "settings set trash-days"], [/^trash\.unsourced$/, "settings set unlinked-files"], [/^mods\.enablenew$/, "settings set new-mods-on"], [/^downloads\.allparts$/, "settings set all-parts"],
  [/^downloads\.keep$/, "settings set keep-archives"], [/^updates\.check$/, "settings set check-mod-updates"], [/^app\.updatecheck$/, "settings set gachamod-updates"], [/^ui\.nsfw/, "settings set adult-mods"],
  [/^mods\.shuffle$/, "settings set shuffle"], [/\.oneskin$/, "settings set one-skin"], [/\.autoreload$/, "settings set auto-reload"], [/^reload\.afterchange$/, "settings set reload-after-change"],
  [/^hotkeys\.enabled$/, "settings set profile-hotkeys"], [/^app\.background$/, "settings set background"], [/^quickstart\.open$/, "settings set quickstart-window"], [/^online\./, "settings set online-pictures, online-game-data, online-extensions, or online-supporters"],
  [/^telemetry\.usage$/, "settings set usage-counts"], [/^telemetry\.crashes$/, "settings set crash-reports"],
  [/^storage\.unused$/, "call storage_unused"], [/\.launch$/, "call launch_config_set"], [/^extensions\.state$/, "call extensions_set_enabled"],
];
function settable(key: unknown) {
  if (typeof key === "string" && SETTABLE.has(key)) return;
  const low = String(typeof key === "string" ? key : "").trim().toLowerCase(), proper = PROPER.find(([is]) => is.test(low))?.[1];
  throw new No(proper ? `call can't change that setting. Use gachamod-cli ${proper} for that` : `call can't change that setting. gachamod-cli settings lists the ones you can change from here. The rest are in gachamod's Settings`, "arguments", { takes: [...SETTABLE] });
}

// ── what `call` asks ──

/** The lists a command is in: exactly one, or nobody has looked at it yet and it doesn't run. */
export function judged(cmd: string): string[] | null {
  const l = [READS.has(cmd) && "reads", CLICKS.has(cmd) && "clicks", ASKS.has(cmd) && "asks", ASKS_ON.has(cmd) && "asks when on", Object.hasOwn(ASKS_FOR, cmd) && "asks for some", OWN.test(cmd) && "own", Object.hasOwn(INSTEAD, cmd) && "instead"].filter((x): x is string => !!x);
  return l.length ? l : null;
}
/** Every command named here, so a test can tell when one was renamed. */
export const named = (): string[] => [...READS, ...CLICKS, ...ASKS.keys(), ...ASKS_ON.keys(), ...Object.keys(ASKS_FOR), ...Object.keys(INSTEAD)];
/** The testing tools' commands: a player's gachamod has nothing to do with them (lib/testing.ts). */
const TESTING = /^(sandbox|tests|game_check)_/;
export const isOwn = (cmd: string) => OWN.test(cmd) || (TESTING.test(cmd) && !testingOn());

export function riskOf(cmd: string, a: Record<string, unknown>): Risk | null {
  if (isOwn(cmd)) throw new No(`${cmd} belongs to gachamod's own window`, "arguments");
  if (Object.hasOwn(INSTEAD, cmd)) throw new No(`Use gachamod-cli ${INSTEAD[cmd]} for that`, "arguments");
  if (Object.hasOwn(ASKS_FOR, cmd)) return ASKS_FOR[cmd]!(a);
  if (ASKS_ON.has(cmd)) return a.on === false ? null : ASKS_ON.get(cmd)!;
  if (ASKS.has(cmd)) return ASKS.get(cmd)!;
  if (READS.has(cmd) || CLICKS.has(cmd)) return null;
  throw new No(`call can't run ${cmd}. Do it in gachamod's window`, "arguments");
}
