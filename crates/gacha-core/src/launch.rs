//! Starting a game and knowing when it runs. Owner: SYSTEM area (docs/spec.md, "Launching").
//!
//! With XXMI managing the importer, a launch goes through XXMI (xxmi::launch) and the launch settings are XXMI's own
//! config fields, so the two apps never disagree. Without XXMI, gachamod starts the game's exe itself with the saved
//! arguments (mods then need another injector; the UI says so).
//!
//! gachamod keeps its own copy of the form in the setting "<game>.launch" (JSON). Fields XXMI owns are read from and
//! written to XXMI's config whenever the game goes through XXMI.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::games::{self, GameDef};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub mod loaded;
pub mod press;
pub mod stop;

/// Launch settings for one game, as Settings > Launch edits them.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchConfig {
    /// "xxmi" or "direct".
    pub via: String,
    /// Command-line arguments for the game ("-popupwindow -screen-width 1920").
    pub args: String,
    /// "LOW", "BELOW_NORMAL", "NORMAL", "ABOVE_NORMAL", "HIGH", "REALTIME".
    pub process_priority: String,
    /// "WINDOWED", "BORDERLESS", "FULLSCREEN" where XXMI supports it, else empty.
    pub window_mode: String,
    pub pre_launch: Hook,
    pub post_load: Hook,
    /// A different exe to start (direct launches only). When it is the game itself, it counts as the game running
    /// (`note_other_exes`).
    pub custom_exe: Option<String>,
    /// Game-specific XXMI switches it offers (unlock_fps, disable_wounded_fx, force_max_lod_bias ...), by key.
    pub extras: BTreeMap<String, Value>,
    pub migoto: MigotoConfig,
    /// How XXMI loads DLLs into the game. None outside XXMI, and a form without it leaves XXMI's values alone.
    pub dll: Option<DllConfig>,
    /// Close gachamod's window after the game starts.
    pub close_on_launch: bool,
    /// Fields that can't be changed from gachamod right now, with the reason to show beside them
    /// ("preLaunch", "migoto.callsLogging" ...). Read only: set_config ignores it.
    pub locked: BTreeMap<String, String>,
    /// XXMI Launcher can start this game (it manages the importer and was found).
    pub xxmi_available: bool,
    /// What can start this Epic copy: "epic", "heroic". Empty for every other copy. Read only; the pick is the setting
    /// `<game>.epicVia`.
    pub epic_ways: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Hook { pub enabled: bool, pub command: String, pub wait: bool }

/// 3DMigoto switches for mod makers.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MigotoConfig {
    /// Hunting mode (numpad keys cycle shaders and buffers).
    pub hunting: bool,
    pub dump_shaders: bool,
    pub mute_warnings: bool,
    /// "DISABLED", "WARNING", "INFO", "DEBUG" (XXMI's log_level), or empty outside XXMI.
    pub log_level: String,
    pub calls_logging: bool,
    pub debug_logging: bool,
    /// XXMI only: it rewrites the importer's [Rendering] keys in d3dx.ini on each start. The right values differ per
    /// game (texture_hash is 1 for WWMI, 0 for the rest), so outside XXMI this is never read or written.
    pub enforce_rendering: bool,
}

/// XXMI's own settings for loading DLLs into the game, as its Advanced settings show them. XXMI signs Unsafe Mode and
/// the library list so other programs can't set them, so gachamod never turns Unsafe Mode on or edits the list: it
/// only turns Unsafe Mode off (`unsafe_off`) and switches the list on or off.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DllConfig {
    /// XXMI's xxmi_dll_inject_mode: "HOOK", "DIRECT" or "SKIP" (XXMI leaves its d3d11.dll out).
    pub inject_mode: String,
    /// XXMI's Inject Libraries: also load the DLLs in `libraries`.
    pub inject_libraries: bool,
    /// The DLLs Inject Libraries loads, one per line. Read only.
    pub libraries: String,
    /// XXMI's Unsafe Mode: it loads 3DMigoto DLLs that aren't its own. Read only in the form.
    pub unsafe_mode: bool,
}

const INJECT_MODES: &[&str] = &["HOOK", "DIRECT", "SKIP"];
const XXMI_SIGNS_UNSAFE: &str = "Only XXMI Launcher can turn this on";

/// XXMI importer keys shown as game extras when the importer's config has them. GIMI and HIMI still carry
/// `disable_dcr` but XXMI no longer reads it: `configure_game` is what turns dynamic character resolution off.
pub const EXTRA_KEYS: &[&str] = &[
    "configure_game", "unlock_fps", "unlock_fps_value", "enable_hdr", "disable_wounded_fx", "force_max_lod_bias", "resource_tier",
    "mesh_lod_distance_lod_base_fov",
];

/// Importers where XXMI acts on `configure_game` (the others have the key but ignore it).
const CONFIGURES_GAME: &[&str] = &["GIMI", "WWMI", "ZZMI"];

/// Genshin Impact's FPS limit stays at or under this. Since version 7, a higher one gets the player disconnected with
/// "Illegal tool detected" (10612-4001) or "Abnormal activity detected" (10310-4001).
pub const GI_FPS_CAP: u64 = 120;

/// Setting: "0" once the player turned the cap on Genshin Impact's FPS limit off (Settings, Launch options).
pub const GI_FPS_CAP_SETTING: &str = "gi.fpsCap";

/// Setting: "0" once the player told Play to leave Steam and XXMI Launcher alone (Settings, Launch options). Play then
/// neither switches XXMI's Game Launch to Steam nor closes and starts Steam for the game's launch options.
pub const STEAM_PREP_SETTING: &str = "launch.steamRestart";

/// A setting that is on unless the player saved "0".
fn setting_on(db: &Db, key: &str) -> bool { db.setting(key).ok().flatten().as_deref() != Some("0") }

/// For gi, an `unlock_fps_value` above GI_FPS_CAP becomes GI_FPS_CAP. True when it changed.
pub fn cap_fps(game: &str, extras: &mut BTreeMap<String, Value>) -> bool {
    if game != "gi" { return false; }
    match extras.get_mut("unlock_fps_value") {
        Some(v) if v.as_f64().is_some_and(|f| f > GI_FPS_CAP as f64) => { *v = json!(GI_FPS_CAP); true }
        _ => false,
    }
}

/// Setting: "0" once the player heard where the guide for the kick is, or had turned the warning older versions showed off.
const KICK_TOLD: &str = "gi.kickWarn";

/// Whether Genshin Impact through XXMI may close with "Illegal tool detected", over XXMI's own d3d11.dll. gachamod only reads the DLLs
/// here. The fix is a community guide the player follows by hand (docs/spec.md, "Launching"); nothing in gachamod swaps, repacks or
/// patches a DLL.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct KickCheck {
    pub warn: bool,
    /// GIMI's d3d11.dll isn't XXMI's own, so a fix looks done.
    pub fixed: bool,
}

fn sha_of(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    std::fs::read(path).ok().map(|b| hex::encode(Sha256::digest(b)))
}

/// GIMI's d3d11.dll and XXMI's own copy of it, as SHA-256 (None when a file can't be read).
fn gi_dlls(db: &Db) -> (Option<String>, Option<String>) {
    let ours = games::importer_dir(db, "gi").ok().and_then(|d| sha_of(&d.join("d3d11.dll")));
    let root = db.setting("xxmi.root").ok().flatten();
    let stock = crate::xxmi::find_root(root.as_deref())
        .and_then(|r| sha_of(&r.join("Resources").join("Packages").join("XXMI").join("d3d11.dll")));
    (ours, stock)
}

/// `dll`: GIMI's d3d11.dll, `stock`: XXMI's own. Another one than XXMI's own: a fix looks done.
pub fn kick_from(dll: Option<&str>, stock: Option<&str>) -> KickCheck {
    let fixed = matches!((dll, stock), (Some(d), Some(s)) if d != s);
    KickCheck { warn: !fixed, fixed }
}

/// For Genshin Impact: what the Launch page shows, and `warn` only for a start with mods through XXMI.
pub fn kick_check(db: &Db, game: &str, vanilla: bool) -> Result<KickCheck> {
    if game != "gi" { return Ok(KickCheck::default()); }
    let (dll, stock) = gi_dlls(db);
    let mut k = kick_from(dll.as_deref(), stock.as_deref());
    let cfg = config(db, game)?;
    if vanilla || !cfg.xxmi_available || cfg.via != "xxmi" { k.warn = false; }
    Ok(k)
}

const XXMI_SIGNED: &str = "Only XXMI Launcher can set this";
const XXMI_MISSING: &str = "Your XXMI Launcher version doesn't have this option";
const XXMI_UNOPENED: &str = "Open XXMI Launcher once first";

fn own_key(game: &str) -> String { format!("{game}.launch") }

/// Read the launch form: gachamod's saved copy, with XXMI's own values on top when the game goes through XXMI.
pub fn config(db: &Db, game: &str) -> Result<LaunchConfig> {
    let g = games::require_def(game)?;
    let own: LaunchConfig = db.setting_json(&own_key(game))?.unwrap_or_default();
    let paths = games::paths(db, game)?;
    let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
    let xxmi_cfg = if g.xxmi && paths.via_xxmi { crate::xxmi::importer_config(root.as_deref(), g.importer).ok() } else { None };
    let mut c = merge_config(own, xxmi_cfg.as_ref(), close_on_launch(db, game));
    // an XXMI that gachamod installed and nobody opened yet has these options, its settings just don't list them
    if crate::xxmi::never_opened(root.as_deref()).unwrap_or(false) {
        for why in c.locked.values_mut().filter(|w| *w == XXMI_MISSING) { *why = XXMI_UNOPENED.into(); }
    }
    if !CONFIGURES_GAME.contains(&g.importer) { c.extras.remove("configure_game"); }
    // what the game will get: a launch lowers a higher one first (unless the player turned the cap off)
    if setting_on(db, GI_FPS_CAP_SETTING) { cap_fps(game, &mut c.extras); }
    if !c.xxmi_available {
        let text = games::importer_dir(db, game).ok().and_then(|d| std::fs::read_to_string(d.join("d3dx.ini")).ok());
        match text {
            Some(t) => c.migoto = migoto_from_d3dx(&t),
            None => { c.locked.insert("migoto".into(), "No d3dx.ini found for this game yet. Set the loader folder in Settings".into()); }
        }
    }
    c.epic_ways = paths.game_dir.as_deref().map(|d| epic_starts(g, Path::new(d)).into_iter().map(|(w, _, _)| w.to_string()).collect()).unwrap_or_default();
    Ok(c)
}

/// The mod maker switches as a plain d3dx.ini has them.
pub fn migoto_from_d3dx(text: &str) -> MigotoConfig {
    let on = |sec: &str, key: &str| ini_get(text, sec, key).is_some_and(|v| v.trim() != "0" && !v.trim().is_empty());
    MigotoConfig {
        hunting: on("Hunting", "hunting"),
        dump_shaders: ini_get(text, "Hunting", "marking_actions").is_some_and(|v| v.contains("hlsl")),
        mute_warnings: ini_get(text, "Logging", "show_warnings").is_some_and(|v| v.trim() == "0"),
        log_level: String::new(),
        calls_logging: on("Logging", "calls"),
        debug_logging: on("Logging", "debug"),
        enforce_rendering: false,
    }
}

/// The value of `key` in `[section]` (case-insensitive), ignoring commented lines.
pub fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut in_sec = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') { in_sec = t.trim_start_matches('[').trim_end_matches(']').trim().eq_ignore_ascii_case(section); continue; }
        if !in_sec || t.starts_with(';') { continue; }
        if let Some((k, v)) = t.split_once('=') { if k.trim().eq_ignore_ascii_case(key) { return Some(v.trim().to_string()); } }
    }
    None
}

/// The player set this game to start without XXMI Launcher.
pub(crate) fn starts_direct(db: &Db, game: &str) -> bool { db.setting_json::<LaunchConfig>(&own_key(game)).ok().flatten().is_some_and(|c| c.via == "direct") }

fn close_on_launch(db: &Db, game: &str) -> bool { db.setting(&format!("{game}.closeOnLaunch")).ok().flatten().as_deref() == Some("1") }

/// Build the form from gachamod's copy and, when there is one, XXMI's `Importers.<code>` block.
pub fn merge_config(own: LaunchConfig, xxmi: Option<&Value>, close: bool) -> LaunchConfig {
    let mut c = own;
    c.close_on_launch = close;
    c.locked.clear();
    c.xxmi_available = xxmi.is_some();
    let Some(x) = xxmi else {
        c.via = "direct".into();
        c.locked.insert("via".into(), "XXMI Launcher doesn't manage this game here".into());
        c.locked.insert("processPriority".into(), "Only XXMI Launcher can set this".into());
        c.locked.insert("windowMode".into(), "Only XXMI Launcher can set this".into());
        c.locked.insert("postLoad".into(), "Only XXMI Launcher can run this".into());
        c.locked.insert("migoto.logLevel".into(), "Use calls and debug logging instead".into());
        c.extras.clear();
        c.dll = None;
        return c;
    };
    if c.via != "direct" { c.via = "xxmi".into(); }
    let imp = &x["Importer"];
    let mig = &x["Migoto"];
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let b = |v: &Value| v.as_bool().unwrap_or(false);
    c.args = s(&imp["launch_options"]);
    c.process_priority = s(&imp["process_priority"]);
    c.window_mode = s(&imp["window_mode"]);
    c.pre_launch = Hook { enabled: b(&imp["run_pre_launch_enabled"]), command: s(&imp["run_pre_launch"]), wait: b(&imp["run_pre_launch_wait"]) };
    c.post_load = Hook { enabled: b(&imp["run_post_load_enabled"]), command: s(&imp["run_post_load"]), wait: b(&imp["run_post_load_wait"]) };
    c.custom_exe = None;
    c.locked.insert("preLaunch".into(), XXMI_SIGNED.into());
    c.locked.insert("postLoad".into(), XXMI_SIGNED.into());
    c.locked.insert("customExe".into(), "Set a custom launch in XXMI Launcher".into());
    c.extras = EXTRA_KEYS.iter().filter_map(|k| imp.get(*k).map(|v| (k.to_string(), v.clone()))).collect();
    c.migoto = MigotoConfig {
        hunting: b(&mig["enable_hunting"]),
        dump_shaders: b(&mig["dump_shaders"]),
        mute_warnings: b(&mig["mute_warnings"]),
        log_level: s(&mig["log_level"]),
        calls_logging: b(&mig["calls_logging"]),
        debug_logging: b(&mig["debug_logging"]),
        enforce_rendering: b(&mig["enforce_rendering"]),
    };
    for (field, key) in MIGOTO_KEYS {
        if mig.get(key).is_none() { c.locked.insert(format!("migoto.{field}"), XXMI_MISSING.into()); }
    }
    let dll = DllConfig {
        inject_mode: s(&imp["xxmi_dll_inject_mode"]),
        inject_libraries: b(&imp["extra_libraries_enabled"]),
        libraries: s(&imp["extra_libraries"]),
        unsafe_mode: b(&mig["unsafe_mode"]),
    };
    if imp.get("xxmi_dll_inject_mode").is_none() { c.locked.insert("dll.injectMode".into(), XXMI_MISSING.into()); }
    if imp.get("extra_libraries_enabled").is_none() { c.locked.insert("dll.injectLibraries".into(), XXMI_MISSING.into()); }
    if mig.get("unsafe_mode").is_none() { c.locked.insert("dll.unsafeMode".into(), XXMI_MISSING.into()); }
    else if !dll.unsafe_mode { c.locked.insert("dll.unsafeMode".into(), XXMI_SIGNS_UNSAFE.into()); }
    c.dll = Some(dll);
    c
}

/// (form field, XXMI Migoto key)
const MIGOTO_KEYS: &[(&str, &str)] = &[
    ("hunting", "enable_hunting"), ("dumpShaders", "dump_shaders"), ("muteWarnings", "mute_warnings"), ("logLevel", "log_level"),
    ("callsLogging", "calls_logging"), ("debugLogging", "debug_logging"), ("enforceRendering", "enforce_rendering"),
];

/// The XXMI changes `cfg` asks for compared with XXMI's current block. Empty when nothing XXMI owns changed.
pub fn xxmi_patch(cfg: &LaunchConfig, current: &Value) -> Value {
    let mut imp = serde_json::Map::new();
    let mut mig = serde_json::Map::new();
    let cur_i = &current["Importer"];
    let cur_m = &current["Migoto"];
    fn set(m: &mut serde_json::Map<String, Value>, cur: &Value, key: &str, v: Value) {
        if cur.get(key) != Some(&v) { m.insert(key.into(), v); }
    }
    set(&mut imp, cur_i, "launch_options", json!(cfg.args));
    if !cfg.process_priority.is_empty() { set(&mut imp, cur_i, "process_priority", json!(cfg.process_priority)); }
    if !cfg.window_mode.is_empty() { set(&mut imp, cur_i, "window_mode", json!(cfg.window_mode)); }
    for (k, v) in &cfg.extras {
        // only the ones the form shows: the importer has others that start programs ("run_pre_launch")
        if !EXTRA_KEYS.contains(&k.as_str()) { continue; }
        // only keys this importer has, with the same kind of value
        if let Some(old) = cur_i.get(k) {
            let same_kind = std::mem::discriminant(old) == std::mem::discriminant(v);
            if same_kind { set(&mut imp, cur_i, k, v.clone()); }
        }
    }
    let m = &cfg.migoto;
    let wanted: [(&str, Value); 7] = [
        ("enable_hunting", json!(m.hunting)), ("dump_shaders", json!(m.dump_shaders)), ("mute_warnings", json!(m.mute_warnings)),
        ("log_level", json!(m.log_level)), ("calls_logging", json!(m.calls_logging)), ("debug_logging", json!(m.debug_logging)),
        ("enforce_rendering", json!(m.enforce_rendering)),
    ];
    for (k, v) in wanted {
        if cur_m.get(k).is_none() || (k == "log_level" && m.log_level.is_empty()) { continue; }
        set(&mut mig, cur_m, k, v);
    }
    // never unsafe_mode or extra_libraries: XXMI signs those (unsafe_off turns Unsafe Mode off)
    if let Some(d) = &cfg.dll {
        if cur_i.get("xxmi_dll_inject_mode").is_some() && INJECT_MODES.contains(&d.inject_mode.as_str()) {
            set(&mut imp, cur_i, "xxmi_dll_inject_mode", json!(d.inject_mode));
        }
        if cur_i.get("extra_libraries_enabled").is_some() { set(&mut imp, cur_i, "extra_libraries_enabled", json!(d.inject_libraries)); }
    }
    let mut out = serde_json::Map::new();
    if !imp.is_empty() { out.insert("Importer".into(), Value::Object(imp)); }
    if !mig.is_empty() { out.insert("Migoto".into(), Value::Object(mig)); }
    Value::Object(out)
}

/// Save the form. XXMI's fields go to XXMI's config (only what changed; XXMI must be closed for that), everything
/// else to gachamod's own setting. Returns the form as it now reads.
pub fn set_config(db: &Db, game: &str, cfg: &LaunchConfig) -> Result<LaunchConfig> {
    let g = games::require_def(game)?;
    let mut capped = cfg.clone();
    if setting_on(db, GI_FPS_CAP_SETTING) { cap_fps(game, &mut capped.extras); }
    let cfg = &capped;
    let paths = games::paths(db, game)?;
    let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
    if g.xxmi && paths.via_xxmi {
        if let Ok(current) = crate::xxmi::importer_config(root.as_deref(), g.importer) {
            let patch = xxmi_patch(cfg, &current);
            if patch.as_object().is_some_and(|o| !o.is_empty()) {
                crate::xxmi::set_importer_config(root.as_deref(), g.importer, &patch)?;
            }
        }
    } else if let Ok(importer) = games::importer_dir(db, game) {
        apply_migoto_to_d3dx(&importer, &cfg.migoto)?;
    }
    let mut own = cfg.clone();
    own.locked.clear();
    db.set_setting_json(&own_key(game), &own)?;
    db.set_setting(&format!("{game}.closeOnLaunch"), if cfg.close_on_launch { "1" } else { "0" })?;
    note_other_exes(db);
    config(db, game)
}

/// The exe Play starts from the game folder ("Different exe"), or None for the ones gachamod knows (games::save_paths,
/// when the player picks the game by its exe).
pub(crate) fn set_custom_exe(db: &Db, game: &str, exe: Option<String>) -> Result<()> {
    let mut own: LaunchConfig = db.setting_json(&own_key(game))?.unwrap_or_default();
    own.custom_exe = exe;
    db.set_setting_json(&own_key(game), &own)?;
    note_other_exes(db);
    Ok(())
}

/// Turn XXMI's Unsafe Mode off for this game (its own command, so a form read before the player turned it on in XXMI
/// can't turn it off again). Turning it on needs XXMI Launcher, which signs it. Returns the form as it now reads.
pub fn unsafe_off(db: &Db, game: &str) -> Result<LaunchConfig> {
    let g = games::require_def(game)?;
    if !(g.xxmi && games::paths(db, game)?.via_xxmi) {
        return Err(Error::Invalid("XXMI Launcher doesn't manage this game here".into()));
    }
    let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
    crate::xxmi::set_importer_config(root.as_deref(), g.importer, &json!({ "Migoto": { "unsafe_mode": false } }))?;
    config(db, game)
}

/// For loaders outside XXMI: write the mod maker switches straight into d3dx.ini (backup first).
fn apply_migoto_to_d3dx(importer: &Path, m: &MigotoConfig) -> Result<()> {
    let ini = importer.join("d3dx.ini");
    let Ok(text) = std::fs::read_to_string(&ini) else { return Ok(()) };
    let prev = migoto_from_d3dx(&text);
    let mut out = text.clone();
    // only the switches the user changed, so a value written by hand stays as it was
    for (changed, sec, key, val) in [
        (m.hunting != prev.hunting, "Hunting", "hunting", if m.hunting { "2" } else { "0" }),
        (m.dump_shaders != prev.dump_shaders, "Hunting", "marking_actions", if m.dump_shaders { "clipboard hlsl asm regex" } else { "clipboard" }),
        (m.mute_warnings != prev.mute_warnings, "Logging", "show_warnings", if m.mute_warnings { "0" } else { "1" }),
        (m.calls_logging != prev.calls_logging, "Logging", "calls", if m.calls_logging { "1" } else { "0" }),
        (m.debug_logging != prev.debug_logging, "Logging", "debug", if m.debug_logging { "1" } else { "0" }),
    ] {
        if changed { out = ini_set(&out, sec, key, val); }
    }
    if out != text {
        crate::xxmi::backup_once(&ini)?;
        crate::xxmi::write_atomic(&ini, out.as_bytes())?;
    }
    Ok(())
}

/// Set `key = value` in `[section]` of an ini text, keeping every other line. Only changes an existing key, or adds it
/// at the end of an existing section; a missing section is left alone (3DMigoto's d3dx.ini always has them).
pub fn ini_set(text: &str, section: &str, key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split(nl).collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 1);
    let mut in_sec = false;
    let mut done = false;
    let mut last_in_sec: Option<usize> = None;
    for line in &lines {
        // a BOM before the first header still makes it a header
        let t = line.trim().trim_start_matches('\u{feff}');
        if t.starts_with('[') {
            in_sec = t.trim_start_matches('[').trim_end_matches(']').trim().eq_ignore_ascii_case(section);
        } else if in_sec && !done && !t.starts_with(';') {
            if let Some((k, _)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    let indent = &line[..line.len() - line.trim_start().len()];
                    out.push(format!("{indent}{} = {value}", k.trim()));
                    done = true;
                    continue;
                }
            }
        }
        out.push(line.to_string());
        if in_sec && !t.is_empty() { last_in_sec = Some(out.len() - 1); }
    }
    if !done {
        if let Some(i) = last_in_sec { out.insert(i + 1, format!("{key} = {value}")); }
    }
    out.join(nl)
}

/// What a launch will do, worked out from the database (so the caller can drop its lock before starting anything:
/// an admin prompt can keep the start waiting).
#[derive(Debug, Clone)]
pub enum Plan {
    /// `to_steam`: switch XXMI's Game Launch to Steam first (steam_only). `steam`: the Steam app id when XXMI starts
    /// this copy through Steam, so Steam gets ready first. `restart`: Steam may close and start again for the game's
    /// launch options. `held`: this copy needs both of those but the player turned them off, so XXMI starts it as it
    /// is. `cap`: Genshin Impact's FPS limit comes down to GI_FPS_CAP first when it is higher.
    Xxmi { root: Option<String>, importer: &'static str, game: &'static str, to_steam: bool, steam: Option<u32>, restart: bool, held: bool, cap: bool },
    /// `steam`: the Steam app id when `exe` is steam.exe starting it.
    Direct { exe: PathBuf, args: String, dir: PathBuf, pre_launch: Option<(Hook, PathBuf)>, loader: Option<(PathBuf, PathBuf)>, steam: Option<u32> },
}

/// What `start` changed on the way, for the note.
#[derive(Debug, Clone, Copy, Default)]
pub struct Started {
    /// Steam closed and started again to take the game's launch options.
    pub steam_restarted: bool,
    /// Genshin Impact's FPS limit in XXMI before it came down to GI_FPS_CAP.
    pub fps_was: Option<f64>,
}

/// Games whose Steam copy refuses to start unless Steam starts it (it asks to be launched from Steam).
const STEAM_ONLY: &[&str] = &["zzz", "nte"];

/// The game's Steam app id when this copy is a Steam copy that only starts from Steam.
fn steam_only(g: &GameDef, game_dir: &Path) -> Option<u32> {
    g.steam_app.filter(|_| STEAM_ONLY.contains(&g.id) && games::in_steam_library(game_dir))
}

pub fn plan(db: &Db, game: &str, vanilla: bool) -> Result<Plan> {
    crate::sandbox::refuse(crate::sandbox::NO_PLAY)?;
    let g = games::require_def(game)?;
    note_other_exes(db);
    if running(game) { return Err(Error::Conflict(format!("{} is already running. Close it, then press Play", g.name))); }
    let cfg = config(db, game)?;
    let paths = games::paths(db, game)?;
    if !vanilla && cfg.xxmi_available && cfg.via == "xxmi" {
        let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
        // Windows only: on Linux XXMI starts the game inside its prefix, and Steam keeps no notes gachamod can read
        let app = paths.game_dir.as_deref().and_then(|d| steam_only(g, Path::new(d))).filter(|_| cfg!(windows));
        // the player can leave Steam and XXMI Launcher alone: then a start never rewrites XXMI's config or restarts Steam
        let restart = setting_on(db, STEAM_PREP_SETTING);
        let needs_steam = app.is_some() && crate::xxmi::starts_exe(root.as_deref(), g.importer);
        let to_steam = restart && needs_steam;
        let through_steam = || crate::xxmi::importer_setting(root.as_deref(), g.importer, "game_launch").as_deref() == Some("STEAM");
        let steam = app.filter(|_| to_steam || through_steam());
        let cap = setting_on(db, GI_FPS_CAP_SETTING);
        return Ok(Plan::Xxmi { root, importer: g.importer, game: g.id, to_steam, steam, restart, held: !restart && needs_steam, cap });
    }
    let game_dir = paths.game_dir.map(PathBuf::from)
        .ok_or_else(|| Error::NotSetUp(format!("{}'s game folder isn't set. Pick it in Settings", g.name)))?;
    // the folders and exes go behind the toast's expand (Error::detailed), so the message itself stays one short line
    if !game_dir.exists() {
        return Err(Error::detailed(Error::NotSetUp(format!("Can't find {}'s game folder. If it's on a drive that isn't plugged in, plug it in, or pick the game folder again in Settings", g.name)), game_dir.display()));
    }
    let exe = match cfg.custom_exe.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(c) => {
            let p = PathBuf::from(c.trim());
            let p = if p.is_absolute() { p } else { game_dir.join(p) };
            if !p.is_file() { return Err(Error::detailed(Error::Invalid("The Different exe in Launch options isn't there anymore".into()), p.display())); }
            p
        }
        None => game_exe(g, &game_dir).ok_or_else(|| Error::detailed(Error::NotSetUp(format!(
            "Couldn't find {} in the game folder. Pick the game folder again in Settings", g.exe_names.first().copied().unwrap_or("the game's exe"))),
            game_dir.display()))?,
    };
    let pre_launch = (cfg.pre_launch.enabled && !cfg.pre_launch.command.trim().is_empty() && !cfg.locked.contains_key("preLaunch"))
        .then(|| (cfg.pre_launch.clone(), game_dir.clone()));
    // a community 3DMigoto loader waits for the game, so it starts first
    let loader = if !vanilla && !g.xxmi && !g.paks() {
        games::importer_dir(db, game).ok().and_then(|i| find_loader(&i).map(|l| (l, i)))
    } else { None };
    // Endfield outside Steam only starts under its GRYPHLINK launcher (XXMI starts the launcher's Games.exe as its
    // parent), so gachamod opens the launcher and the player presses Start there
    let custom = cfg.custom_exe.as_deref().is_some_and(|s| !s.trim().is_empty());
    let steam = exe.to_string_lossy().to_lowercase().contains("steamapps");
    let (exe, args) = match (game == "ef" && !custom && !steam).then(|| games::gryphlink_launcher(&game_dir)).flatten() {
        Some(l) => (l, String::new()),
        None => match (g.paks() && !custom).then(|| own_launcher(g, &game_dir, vanilla || crate::paks::switches(db, game), db.setting(&format!("{game}.epicVia")).ok().flatten().as_deref())).flatten() {
            Some((l, args)) => (l, args),
            // the launcher of Neverness to Everness starts the game by itself when asked to
            None if game == "nte" && !custom => (exe, format!("/autoplay {}", cfg.args.trim()).trim_end().to_string()),
            None => (exe, cfg.args.trim().to_string()),
        },
    };
    // a Steam copy that only starts from Steam: Steam starts it, with the same arguments
    let (exe, args, steam) = match (!custom && !is_aurora(&exe)).then(|| steam_only(g, &game_dir)).flatten().zip(games::steam_exe()) {
        Some((app, steam_exe)) => (steam_exe, format!("-silent -applaunch {app} {args}").trim_end().to_string(), Some(app)),
        None => (exe, args, None),
    };
    let dir = work_dir(g, &exe).unwrap_or(game_dir);
    Ok(Plan::Direct { exe, args, dir, pre_launch, loader, steam })
}

/// XXMI Launcher would start this game, and neither gachamod nor XXMI knows a folder with it: XXMI only opens a window
/// asking where it is, and no game ever comes. Not for a game XXMI starts another way (Steam finds its own copy).
pub fn game_missing(db: &Db, game: &str, vanilla: bool) -> Result<bool> {
    let g = games::require_def(game)?;
    let cfg = config(db, game)?;
    if !cfg!(windows) || vanilla || !cfg.xxmi_available || cfg.via != "xxmi" { return Ok(false); }
    let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
    if !crate::xxmi::starts_exe(root.as_deref(), g.importer) { return Ok(false); }
    let theirs = crate::xxmi::importer_setting(root.as_deref(), g.importer, "game_folder");
    Ok(has_no_game(g, [games::paths(db, game)?.game_dir, theirs]))
}

fn has_no_game(g: &GameDef, dirs: [Option<String>; 2]) -> bool {
    !dirs.iter().flatten().any(|d| games::find_game_dir_deep(g, Path::new(d)).is_some())
}

/// What a start says then.
pub fn missing_error(game: &str) -> Error {
    Error::NotSetUp(format!("Can't find {} on this PC. If it's installed, pick the game folder", games::def(game).map_or(game, |g| g.name)))
}

/// The folder a direct start runs `exe` in: the exe's own folder, except for an Epic copy of Star Rail or Zenless Zone
/// Zero. HoYoPlay for Epic puts `launcher_epic.exe` three folders above the game's exe (or says "epic" in the
/// config.ini beside it), and the game's sign-in fails unless it starts in that folder, as XXMI starts it
/// (docs/research.md).
pub fn work_dir(g: &GameDef, exe: &Path) -> Option<PathBuf> {
    let here = exe.parent()?;
    let own_exe = exe.file_name().is_some_and(|n| g.exe_names.iter().any(|e| n.to_string_lossy().eq_ignore_ascii_case(e)));
    let top = here.parent().and_then(Path::parent);
    let epic = top.is_some_and(|t| t.join("launcher_epic.exe").is_file())
        || std::fs::read_to_string(here.join("config.ini")).is_ok_and(|t| t.to_lowercase().contains("epic"));
    match top {
        Some(t) if own_exe && epic && matches!(g.id, "hsr" | "zzz") => Some(t.to_path_buf()),
        _ => Some(here.to_path_buf()),
    }
}

/// Go through with a plan. None when the player cancelled it on the way: it's asked before everything that starts something.
pub fn start(plan: Plan, mine: &stop::Start) -> Result<Option<Started>> {
    crate::sandbox::refuse(crate::sandbox::NO_PLAY)?;
    let mut started = Started::default();
    let owed = owed(&mine.game, &plan);
    if mine.given_up() { return Ok(None); }
    match plan {
        Plan::Xxmi { root, importer, game, to_steam, steam, restart, cap, .. } => {
            let root = root.as_deref();
            if let Some(file) = crate::xxmi_setup::lost_file(root, importer) {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                return Err(Error::detailed(Error::NotSetUp(format!("{}'s mod loader is missing {name}. An antivirus may have taken it", games::require_def(game)?.name)), file.display()));
            }
            if game == "gi" && cap { started.fps_was = cap_xxmi_fps(root, importer); }
            if to_steam {
                crate::xxmi::launch_through_steam(root, importer).map_err(|e| match e { Error::Conflict(_) => Error::Conflict("XXMI Launcher is open. Close it, then press Play again".into()), e => e })?;
            }
            let Some(app) = steam else {
                if mine.given_up() { return Ok(None); }
                crate::xxmi::launch(root, importer)?;
                mine.handed(owed);
                return Ok((!mine.given_up()).then_some(started));
            };
            // XXMI sends its -applaunch once, right after restarting Steam when the launch options differ: settle both
            // first, so it finds the options in place and a signed-in Steam
            // with options None Steam only starts when it isn't running: it never closes or gets its config written
            let options = if restart { crate::xxmi::steam_launch_options(root, importer, app) } else { None };
            started.steam_restarted = crate::steam::get_ready(app, options.as_deref(), &|| mine.given_up());
            if mine.given_up() { return Ok(None); }
            crate::xxmi::launch(root, importer)?;
            crate::steam::watch_restart(app, game, mine.clone());
        }
        Plan::Direct { exe, args, dir, pre_launch, loader, steam } => {
            if let Some((hook, at)) = pre_launch { run_hook(&hook, &at)?; }
            if mine.given_up() { return Ok(None); }
            if let Some((l, at)) = loader {
                // one left open from the last run still waits for the game: a second copy would only get in its way
                let name = l.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if !processes().iter().any(|p| name_matches(&p.name, &name)) { shell_start(&l, "", &at)?; }
            }
            // a Steam that is still starting drops the -applaunch
            if let Some(app) = steam.filter(|_| cfg!(windows)) { crate::steam::get_ready(app, None, &|| mine.given_up()); }
            if mine.given_up() { return Ok(None); }
            shell_start(&exe, &args, &dir)?;
        }
    }
    mine.handed(owed);
    Ok((!mine.given_up()).then_some(started))
}

/// What may still bring the game up when this start is cancelled after it went out. Nothing where the player presses Start in a launcher: a
/// game that comes from there is meant.
fn owed(game: &str, plan: &Plan) -> stop::Owed {
    let secs = |s, by| stop::Owed { within: std::time::Duration::from_secs(s), by };
    match plan {
        // its own wait for a Steam copy is 90 s, and it closes when it's through
        Plan::Xxmi { .. } => secs(120, Some(crate::xxmi::EXE_NAME)),
        Plan::Direct { exe, .. } if is_aurora(exe) || (opens_launcher(game, plan) && !presses_launcher(game, plan)) => stop::Owed::default(),
        Plan::Direct { .. } => secs(30, None),
    }
}

/// Lower XXMI's FPS unlock for Genshin Impact to GI_FPS_CAP when it is on and set higher. The old value when it changed.
fn cap_xxmi_fps(root: Option<&str>, importer: &str) -> Option<f64> {
    let cur = crate::xxmi::importer_config(root, importer).ok()?;
    let imp = &cur["Importer"];
    let old = imp["unlock_fps_value"].as_f64().filter(|v| *v > GI_FPS_CAP as f64)?;
    if imp["unlock_fps"].as_bool() != Some(true) { return None; }
    match crate::xxmi::set_importer_config(root, importer, &json!({ "Importer": { "unlock_fps_value": GI_FPS_CAP } })) {
        Ok(()) => {
            crate::logs::info(format!("Lowered Genshin Impact's FPS limit in XXMI Launcher from {old} to {GI_FPS_CAP}"));
            Some(old)
        }
        Err(e) => {
            crate::logs::warn(format!("Couldn't lower Genshin Impact's FPS limit of {old} in XXMI Launcher: {e}"));
            None
        }
    }
}

/// The plan opens the game's own launcher instead of the game (Endfield outside Steam).
/// Epic's name for Silver Palace.
const SP_EPIC: &str = "2a4ea9858dfc4c838604d7539c0f468a";

/// What starts Silver Palace, with its arguments: Epic for an Epic copy, else the game's own launcher, which signs the
/// player in and updates the game. It is in the folder around the game's, or where Windows says it was installed.
/// `plain`: Aurora Launcher isn't needed, for a start without mods or with a switcher of gachamod's in the game.
fn own_launcher(g: &GameDef, game_dir: &Path, plain: bool, epic_via: Option<&str>) -> Option<(PathBuf, String)> {
    if g.id == "nte" {
        // Aurora Launcher puts itself into the game only for a start of its own
        if !plain && nte_loader(game_dir) == Some(crate::paks::Loader::Aurora) { if let Some(a) = aurora_exe() { return Some((a, String::new())); } }
        return pick_epic(epic_starts(g, game_dir), epic_via);
    }
    if epic_copy(g, game_dir) { return pick_epic(epic_starts(g, game_dir), epic_via); }
    let near = game_dir.parent().map(Path::to_path_buf);
    near.into_iter().chain(games::uninstall_folders("Silver Palace", "SilverPalaceLauncher"))
        .map(|d| d.join("Launcher.exe")).find(|p| p.is_file()).map(|l| (l, String::new()))
}

/// Epic's store signs the player in to its copies, which have its library beside the game's or the launcher's own programs.
fn epic_copy(g: &GameDef, game_dir: &Path) -> bool {
    const LIB: &str = "EOSSDK-Win64-Shipping.dll";
    match g.id {
        "nte" => std::fs::read_dir(game_dir).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("NTE") && e.path().join(LIB).is_file())),
        "sp" => game_dir.join("SilverPalace").join("Binaries").join("Win64").join(LIB).is_file(),
        _ => false,
    }
}
/// The ways to start an Epic copy on this PC, as (name, program, link): Epic's own launcher, and Heroic for a copy on its list.
fn epic_starts(g: &GameDef, game_dir: &Path) -> Vec<(&'static str, PathBuf, String)> {
    if !epic_copy(g, game_dir) { return Vec::new(); }
    let app = games::epic_app(game_dir).or_else(|| (g.id == "sp").then(|| SP_EPIC.to_string()));
    let epic = epic_exe().zip(app).map(|(e, app)| ("epic", e, format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true")));
    let heroic = games::heroic_app(game_dir).and_then(|app| Some(("heroic", heroic_exe()?, format!("heroic://launch?appName={app}&runner=legendary"))));
    epic.into_iter().chain(heroic).collect()
}
/// The player's pick when this PC still has it. Without one: Heroic when that is what installed this copy, else Epic.
fn pick_epic(mut ways: Vec<(&'static str, PathBuf, String)>, via: Option<&str>) -> Option<(PathBuf, String)> {
    let at = ways.iter().position(|(w, _, _)| Some(*w) == via).or_else(|| ways.iter().position(|(w, _, _)| *w == "heroic")).unwrap_or(0);
    (at < ways.len()).then(|| ways.swap_remove(at)).map(|(_, exe, link)| (exe, link))
}

fn nte_loader(game_dir: &Path) -> Option<crate::paks::Loader> { crate::paks::loader(&games::def("nte")?.project_in(game_dir)?) }

/// Aurora Launcher, where its installer put it.
fn aurora_exe() -> Option<PathBuf> {
    games::uninstall_folders("Aurora Launcher", "aurora").into_iter().map(|d| d.join("Aurora.exe")).find(|p| p.is_file())
}
fn is_aurora(exe: &Path) -> bool { exe.file_name().is_some_and(|f| f.eq_ignore_ascii_case("Aurora.exe")) }

fn epic_exe() -> Option<PathBuf> { opener("com.epicgames.launcher") }
/// Heroic Games Launcher. On Linux it may be a package, a Flatpak, or an AppImage, and the system knows which one takes its links.
fn heroic_exe() -> Option<PathBuf> {
    if cfg!(windows) { opener("heroic") } else { Some(PathBuf::from("/usr/bin/xdg-open")).filter(|p| p.is_file()) }
}
/// The program Windows opens links of this kind with.
fn opener(scheme: &str) -> Option<PathBuf> {
    let line = crate::registry::open(crate::registry::Hive::Classes, &format!(r"{scheme}\shell\open\command"))?.text("")?;
    // "C:\...\EpicGamesLauncher.exe" %1
    let exe = line.trim().strip_prefix('"').and_then(|l| l.split('"').next()).unwrap_or(line.trim());
    Some(PathBuf::from(exe)).filter(|p| p.is_file())
}

/// This start goes through the game's own launcher, and gachamod can press the button there (press.rs): the launcher runs as
/// administrator, so gachamod has to as well.
pub fn presses_launcher(game: &str, plan: &Plan) -> bool {
    game == "sp" && cfg!(windows) && crate::devtools::self_elevated()
        && matches!(plan, Plan::Direct { exe, .. } if exe.file_name().is_some_and(|f| ["Launcher.exe", "EpicGamesLauncher.exe", "Heroic.exe"].iter().any(|n| f.eq_ignore_ascii_case(n))))
}

fn opens_launcher(game: &str, plan: &Plan) -> bool {
    matches!(game, "ef" | "sp") && matches!(plan, Plan::Direct { exe, .. } if exe.file_name().is_some_and(|f| f.eq_ignore_ascii_case("Launcher.exe")))
}

/// What to tell the player as the game starts: a community game whose loader gachamod couldn't find starts alone,
/// so its mods only show if the player started the loader; a start without mods while that loader still runs gets
/// mods anyway; Endfield outside Steam opens its launcher instead of the game. From `started`: XXMI now starts a Steam
/// copy through Steam, Steam restarted for the launch options, Genshin Impact's FPS limit came down.
pub fn plan_note(db: &Db, game: &str, plan: &Plan, vanilla: bool, started: Started) -> Option<String> {
    let g = games::def(game)?;
    if opens_launcher(game, plan) {
        if presses_launcher(game, plan) { return None; }
        if g.paks() { return Some(format!("Opened {}'s launcher. Press Start there. When gachamod runs as administrator, it does that for you", g.name)); }
        return Some(format!("Opened the GRYPHLINK launcher. Press Start there to play {}", g.name));
    }
    if let Some(old) = started.fps_was {
        return Some(format!("{}'s FPS limit was {old}, now {GI_FPS_CAP}. Above {GI_FPS_CAP} the game disconnects you with \"Illegal tool detected\"", g.name));
    }
    if let Plan::Xxmi { to_steam, held, .. } = plan {
        if *held {
            return Some(format!("{} only starts from Steam, so XXMI Launcher may not start it. Turn on Restart Steam when Play needs it in Launch options", g.name));
        }
        let switched = format!("XXMI Launcher now starts {} through Steam, since the Steam copy only starts from there", g.name);
        match (*to_steam, started.steam_restarted) {
            (true, true) => return Some(format!("{switched}. Steam restarted first to set the game's launch options")),
            (true, false) => return Some(switched),
            (false, true) => return Some(format!("Steam restarted first to set {}'s launch options", g.name)),
            (false, false) => {}
        }
    }
    if game == "nte" {
        let Plan::Direct { exe, .. } = plan else { return None };
        if is_aurora(exe) { return Some(format!("Opened Aurora Launcher, which loads the mods. Start {} there", g.name)); }
        let known = g.exe_names.iter().any(|e| exe.file_name().is_some_and(|f| f.eq_ignore_ascii_case(e))) || !matches!(plan, Plan::Direct { steam: None, .. });
        let on = !vanilla && known && !crate::paks::switches(db, game) && crate::library::list(db, game).is_ok_and(|l| l.iter().any(|m| m.loaded()));
        if !on { return None; }
        return match games::game_dir(db, game).ok().and_then(|d| nte_loader(&d)) {
            Some(crate::paks::Loader::InGame(_)) => None,
            Some(crate::paks::Loader::Aurora) => Some(format!("Your mods only show when {} is started from Aurora Launcher, and gachamod can't find that on this PC", g.name)),
            None => Some(format!("{} only loads mods with a mod loader, and there is none in the game's folder. gachamod can set one up in Settings, Games", g.name)),
        };
    }
    if g.paks() { return None; }
    if vanilla && !g.xxmi {
        let loader = games::importer_dir(db, game).ok().and_then(|i| find_loader(&i))?;
        let name = loader.file_name()?.to_string_lossy().to_string();
        let open = processes().iter().any(|p| name_matches(&p.name, &name));
        return open.then(|| format!("{name} is still running, so it can load mods into {}. Close it to play without mods", g.name));
    }
    if vanilla || g.xxmi || !matches!(plan, Plan::Direct { loader: None, .. }) { return None; }
    let dir = games::importer_dir(db, game).ok().map_or_else(|| "(no loader folder set)".to_string(), |d| d.display().to_string());
    crate::logs::info(format!("Started {} without a mod loader: no loader exe in {dir}", g.name));
    Some(format!("Started {} without a mod loader. If mods don't show, start your loader first or set the loader folder in Settings", g.name))
}

/// The first of the game's exe names that exists in its folder.
pub fn game_exe(g: &GameDef, dir: &Path) -> Option<PathBuf> {
    g.exe_names.iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

/// "3DMigoto Loader.exe", or another "*loader*.exe", or a "*launcher*.exe" (Identity V's "Doll Game Mod Launcher") in
/// a community loader's folder.
fn find_loader(importer: &Path) -> Option<PathBuf> {
    let exact = importer.join("3DMigoto Loader.exe");
    if exact.is_file() { return Some(exact); }
    let exes: Vec<(PathBuf, String)> = std::fs::read_dir(importer).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.is_file())
        .filter_map(|p| { let n = p.file_name()?.to_string_lossy().to_lowercase(); n.ends_with(".exe").then_some((p, n)) })
        .collect();
    ["loader", "launcher"].iter().find_map(|word| exes.iter().find(|(_, n)| n.contains(word)).map(|(p, _)| p.clone()))
}

fn run_hook(h: &Hook, dir: &Path) -> Result<()> {
    let mut cmd = std::process::Command::new("cmd");
    cmd.arg("/C").arg(h.command.trim()).current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| Error::detailed(Error::Invalid("The pre-launch command in Launch options didn't start".into()), e))?;
    if h.wait { let _ = child.wait(); }
    Ok(())
}

/// Open a web link, file or folder with its default program. ShellExecuteW takes the target as one string and no
/// shell reads it, so `&`, `|` or `%` in a link or folder name stay part of it (`cmd /C start` would run them).
pub fn shell_open(target: &str) -> Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (op, f) = (w("open"), w(target));
        // SAFETY: both pointers are NUL-terminated UTF-16 buffers that live until the call returns.
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as isize;
        if r > 32 { return Ok(()); }
        Err(Error::detailed(Error::Invalid("Windows couldn't open that".into()), format!("{target} (Windows error {r})")))
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open").arg(target).spawn()?;
        Ok(())
    }
}

/// Start an exe the way Explorer does, so one that needs admin shows the usual prompt instead of failing.
pub fn shell_start(file: &Path, params: &str, dir: &Path) -> Result<()> {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !file.is_file() { return Err(Error::detailed(Error::NotSetUp(format!("{name} isn't there anymore. An antivirus may have taken it")), file.display())); }
    #[cfg(windows)]
    {
        // in a job that ends everything in it when gachamod closes, Explorer starts it so the game outlives gachamod
        if in_closing_job() && start_from_explorer(file, params, dir).is_ok() { return Ok(()); }
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (op, f, p, d) = (w("open"), w(&file.to_string_lossy()), w(params), w(&dir.to_string_lossy()));
        // SAFETY: every pointer is a NUL-terminated UTF-16 buffer that lives until the call returns.
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), f.as_ptr(), p.as_ptr(), d.as_ptr(), SW_SHOWNORMAL) } as isize;
        if r > 32 { return Ok(()); }
        let at = format!("{} (Windows error {r})", file.display());
        return Err(Error::detailed(match r {
            2 | 3 => Error::NotSetUp(format!("Windows couldn't find {name}. An antivirus may have taken it")),
            5 => Error::Invalid(format!("Windows didn't start {name}. If an admin prompt came up, allow it and try again")),
            8 => Error::Invalid("Windows is out of memory. Close some programs, then try again".into()),
            _ => Error::Invalid(format!("Windows couldn't start {name}. Try again, or restart the PC")),
        }, at));
    }
    #[cfg(not(windows))]
    {
        let args: Vec<String> = params.split_whitespace().map(String::from).collect();
        // a Windows program runs in its Wine or Proton prefix (wine.rs)
        if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { return crate::wine::start(file, &args, dir, None); }
        std::process::Command::new(file).args(&args).current_dir(dir).spawn()?;
        Ok(())
    }
}

/// gachamod runs in a Windows job that ends every process in it when the job closes. `cargo run` (so `npm run app`)
/// puts the app in one, and a rebuild restarts the app, which would close a game it started too.
#[cfg(windows)]
fn in_closing_job() -> bool {
    static IN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IN.get_or_init(|| {
        use windows_sys::Win32::System::JobObjects::{
            IsProcessInJob, JobObjectExtendedLimitInformation, QueryInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: plain Win32 calls; a null job handle means the job this process is in, and `info` is sized for it.
        unsafe {
            let mut in_job = 0;
            if IsProcessInJob(GetCurrentProcess(), std::ptr::null_mut(), &mut in_job) == 0 || in_job == 0 { return false; }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            let read = QueryInformationJobObject(std::ptr::null_mut(), JobObjectExtendedLimitInformation,
                (&mut info as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), std::mem::size_of_val(&info) as u32, std::ptr::null_mut());
            if read == 0 { return true; }
            let flags = info.BasicLimitInformation.LimitFlags;
            flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE != 0 && flags & JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK == 0
        }
    })
}

/// Have Explorer start `file` the way a double click does, so it runs as Explorer's child, outside gachamod's job.
#[cfg(windows)]
fn start_from_explorer(file: &Path, params: &str, dir: &Path) -> windows::core::Result<()> {
    use windows::core::{Interface, BSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch, IServiceProvider, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows, ShellWindows, SID_STopLevelBrowser, SVGIO_BACKGROUND,
        SWC_DESKTOP, SWFO_NEEDDISPATCH,
    };
    let (file, params, dir) = (file.to_string_lossy().into_owned(), params.to_string(), dir.to_string_lossy().into_owned());
    // a thread of its own, so its COM apartment never meets the thread pool's
    let job = std::thread::spawn(move || {
        // SAFETY: COM calls on this thread only; every interface is dropped inside `run`, before CoUninitialize.
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let run = || -> windows::core::Result<()> {
                let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
                let mut hwnd = 0i32;
                // CSIDL_DESKTOP (0): the desktop window, which every Explorer session has
                let desktop = windows.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
                let browser: IShellBrowser = desktop.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
                let view: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
                let shell: IShellDispatch2 = view.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
                shell.ShellExecute(&BSTR::from(file.as_str()), &VARIANT::from(params.as_str()), &VARIANT::from(dir.as_str()), &VARIANT::from("open"), &VARIANT::from(1i32))
            };
            let r = run();
            if init.is_ok() { CoUninitialize(); }
            r
        }
    });
    job.join().unwrap_or_else(|_| Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL)))
}

// ── processes ──

/// One running process.
#[derive(Debug, Clone)]
pub struct Proc { pub pid: u32, pub name: String }

/// Every running process (one Toolhelp snapshot, a few milliseconds; on Linux one pass over /proc). A sandbox copy
/// (sandbox.rs) sees only stand-ins inside its own folder ("stand-in-ZenlessZoneZero.exe" counts as the game): the real
/// games and apps running on the PC aren't its own, so it never reloads or covers them, and the real copy, which goes by
/// name, never takes a stand-in for the game.
pub fn processes() -> Vec<Proc> {
    #[cfg(test)]
    if let Some(p) = TEST_PROCS.with(|t| t.borrow().clone()) { return p; }
    if !crate::sandbox::on() { return every_process(); }
    every_process().into_iter().filter_map(|p| {
        let name = p.name.strip_prefix("stand-in-")?.to_string();
        program_of(p.pid).is_some_and(|at| crate::sandbox::allows(&at)).then_some(Proc { pid: p.pid, name })
    }).collect()
}

/// When a process started. None when Windows doesn't say.
#[cfg(windows)]
pub fn started(pid: u32) -> Option<std::time::SystemTime> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let none = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut made, mut end, mut kernel, mut user) = (none(), none(), none(), none());
    // SAFETY: the handle is checked before use and closed; the four times are live locals.
    let got = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return None; }
        let got = GetProcessTimes(h, &mut made, &mut end, &mut kernel, &mut user) != 0;
        CloseHandle(h);
        got
    };
    // in 100 ns since 1601
    const TO_1970: u64 = 116_444_736_000_000_000;
    let at = ((made.dwHighDateTime as u64) << 32 | made.dwLowDateTime as u64).checked_sub(TO_1970)?;
    got.then(|| std::time::UNIX_EPOCH + std::time::Duration::from_nanos(at * 100))
}
#[cfg(not(windows))]
pub fn started(_pid: u32) -> Option<std::time::SystemTime> { None }

fn every_process() -> Vec<Proc> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
        let mut out = Vec::with_capacity(256);
        // SAFETY: plain Win32 calls; the entry is zeroed with its size set as the API requires, and the handle is closed.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() { return out; }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push(Proc { pid: e.th32ProcessID, name: String::from_utf16_lossy(&e.szExeFile[..len]) });
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        out
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
        let mut out = Vec::with_capacity(256);
        for e in dir.flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
            let cmdline = std::fs::read(e.path().join("cmdline")).unwrap_or_default();
            let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
            let name = proc_name(&cmdline, &comm);
            if !name.is_empty() { out.push(Proc { pid, name }); }
        }
        out
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { Vec::new() }
}

/// A process's name from its /proc files: the file name of the program in `cmdline`, else `comm`. A game under
/// Wine or Proton has its Windows path there ("Z:\games\Genshin Impact game\GenshinImpact.exe"), so the name is
/// the exe's, as on Windows. `comm` alone won't do: Linux cuts it to 15 characters ("GenshinImpact.e").
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
fn proc_name(cmdline: &[u8], comm: &str) -> String {
    let first = cmdline.split(|&b| b == 0).next().unwrap_or_default();
    let first = String::from_utf8_lossy(first);
    let name = first.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    if name.is_empty() { comm.trim().to_string() } else { name.to_string() }
}

/// Exe names match without regard to case ("genshinimpact.EXE" is "GenshinImpact.exe").
pub fn name_matches(process: &str, wanted: &str) -> bool { process.eq_ignore_ascii_case(wanted) }

// The program of each game whose exe has a name gachamod doesn't know, by game id.
crate::live::shared_list!(other_exes, (&'static str, PathBuf));

/// Note the games whose Different exe is the game itself, so its process counts as the game running. The questions
/// below have no database at hand, so this is called at the start and when a game's folders or launch options change.
/// The exe is this PC's own: a shared settings file never brings one (settings_file.rs `clean_launch`).
pub fn note_other_exes(db: &Db) {
    let found: Vec<(&'static str, PathBuf)> = games::GAMES.iter().filter_map(|g| Some((g.id, other_exe(db, g)?))).collect();
    other_exes(|l| *l = found);
}

/// A game's Different exe when it is the game itself: it has its Unity data beside it ("ZZZ CN_Data"), or it sits in
/// the game folder, the game's own exe isn't in or below there, and it isn't called a launcher. Any other starts the
/// game (Steam, HoYoPlay, an FPS unlocker) and can be open without it. The game that one starts is found by its own name.
fn other_exe(db: &Db, g: &GameDef) -> Option<PathBuf> {
    let own: LaunchConfig = db.setting_json(&own_key(g.id)).ok()??;
    own.custom_exe.filter(|e| !e.trim().is_empty())?;
    // none when XXMI Launcher starts the game (merge_config)
    let exe = config(db, g.id).ok()?.custom_exe?;
    let dir = PathBuf::from(games::paths(db, g.id).ok()?.game_dir?);
    let exe = dir.join(exe.trim());
    let name = exe.file_stem()?.to_string_lossy().into_owned();
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let the_game = exe.with_file_name(format!("{name}_Data")).is_dir()
        || (real(&exe).starts_with(real(&dir)) && !name.to_lowercase().contains("launcher") && games::find_game_dir_deep(g, &dir).is_none());
    the_game.then_some(exe)
}

/// A process of this very program. Its name decides when Windows doesn't say where it runs from.
fn runs_program(p: &Proc, exe: &Path) -> bool {
    exe.file_name().is_some_and(|n| name_matches(&p.name, &n.to_string_lossy()))
        && match (program_of(p.pid).and_then(|at| std::fs::canonicalize(at).ok()), std::fs::canonicalize(exe)) {
            (Some(at), Ok(exe)) => at == exe,
            _ => true,
        }
}

/// Where a process's program is.
#[cfg(windows)]
pub(crate) fn program_of(pid: u32) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: the handle is checked before use and closed; the buffer is a live local of the length passed.
    let got = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return None; }
        let got = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
        got
    };
    got.then(|| std::ffi::OsString::from_wide(&buf[..len as usize]).into())
}

/// Under Wine a process only tells its path inside the prefix.
#[cfg(not(windows))]
pub(crate) fn program_of(_pid: u32) -> Option<PathBuf> { None }

/// Where a game that runs in a snapshot was started from: its programs' files.
pub fn running_from(procs: &[Proc], game: &str) -> Vec<PathBuf> {
    game_pids(procs, game).into_iter().filter_map(program_of).collect()
}

/// The ids of the game's processes in a snapshot.
pub fn game_pids(procs: &[Proc], game: &str) -> Vec<u32> {
    let Some(g) = games::def(game) else { return vec![] };
    let other = other_exes(|l| l.iter().find(|(id, _)| *id == g.id).map(|(_, exe)| exe.clone()));
    procs.iter()
        .filter(|p| g.process_names.iter().any(|n| name_matches(&p.name, n)) || other.as_deref().is_some_and(|exe| runs_program(p, exe)))
        .map(|p| p.pid).collect()
}

/// The games running in a snapshot.
pub fn running_in(procs: &[Proc]) -> Vec<&'static str> {
    games::GAMES.iter().filter(|g| !game_pids(procs, g.id).is_empty()).map(|g| g.id).collect()
}

/// Every game running now, from one snapshot.
pub fn running_games() -> Vec<&'static str> { running_in(&processes()) }

/// True while one of the game's processes runs.
/// In unit tests this is only what the test says, so a game open on the PC running the tests can't change their results.
pub fn running(game: &str) -> bool {
    #[cfg(test)]
    if TEST_PROCS.with(|t| t.borrow().is_none()) { return TEST_RUNNING.with(|r| r.get()); }
    !game_pids(&processes(), game).is_empty()
}

// Tests never look at the real processes: a game counts as running when a test on this thread says so, or lists its
// process.
thread_local! {
    pub(crate) static TEST_RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static TEST_PROCS: std::cell::RefCell<Option<Vec<Proc>>> = const { std::cell::RefCell::new(None) };
}

/// True while a process with this exe name runs (case-insensitive, e.g. "XXMI Launcher.exe"). One cheap process
/// snapshot; other areas use it to check for XXMI Launcher and IMM.
pub fn process_running(exe: &str) -> bool { !cfg!(test) && processes().iter().any(|p| name_matches(&p.name, exe)) }

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, name: &str) -> Proc { Proc { pid, name: name.into() } }

    #[test]
    fn only_zzz_steam_copies_start_from_steam() {
        let zzz = games::def("zzz").unwrap();
        let steam = Path::new(r"D:\SteamLibrary\steamapps\common\ZenlessZoneZero\ZenlessZoneZero Game");
        assert_eq!(steam_only(zzz, steam), Some(4162040));
        assert_eq!(steam_only(zzz, Path::new(r"C:\Program Files\HoYoPlay\games\ZenlessZoneZero Game")), None);
        assert_eq!(steam_only(games::def("ww").unwrap(), Path::new(r"D:\SteamLibrary\steamapps\common\Wuthering Waves")), None);
    }

    #[test]
    fn an_epic_copy_starts_the_way_the_player_picked() {
        let way = |w: &'static str| (w, PathBuf::from(format!("{w}.exe")), format!("{w}://x"));
        let exe = |ways: Vec<_>, via: Option<&str>| pick_epic(ways, via).map(|(e, _)| e.to_string_lossy().into_owned());
        assert_eq!(exe(vec![way("epic"), way("heroic")], Some("epic")).as_deref(), Some("epic.exe"));
        assert_eq!(exe(vec![way("epic"), way("heroic")], None).as_deref(), Some("heroic.exe"), "Heroic lists only what it installed");
        assert_eq!(exe(vec![way("epic")], Some("heroic")).as_deref(), Some("epic.exe"), "a pick that's gone");
        assert_eq!(exe(vec![], Some("epic")), None);
        let d = std::env::temp_dir().join(format!("gachamod-epic-copy-{}", std::process::id()));
        let win = d.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win).unwrap();
        let sp = games::def("sp").unwrap();
        assert!(!epic_copy(sp, &d) && epic_starts(sp, &d).is_empty());
        std::fs::write(win.join("EOSSDK-Win64-Shipping.dll"), b"").unwrap();
        assert!(epic_copy(sp, &d) && !epic_copy(games::def("hsr").unwrap(), &d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_epic_star_rail_or_zzz_starts_three_folders_up() {
        let base = std::env::temp_dir().join(format!("gachamod-launch-epic-{}-{}", std::process::id(), crate::db::now()));
        let hsr_dir = base.join("StarRail").join("games").join("Star Rail Games");
        std::fs::create_dir_all(&hsr_dir).unwrap();
        let hsr_exe = hsr_dir.join("StarRail.exe");
        std::fs::write(&hsr_exe, b"").unwrap();
        let hsr = games::def("hsr").unwrap();
        // a HoYoPlay copy starts in its own folder
        assert_eq!(work_dir(hsr, &hsr_exe), Some(hsr_dir.clone()));
        std::fs::write(base.join("StarRail").join("launcher_epic.exe"), b"").unwrap();
        assert_eq!(work_dir(hsr, &hsr_exe), Some(base.join("StarRail")));
        // steam.exe or a launcher in the same spot is not the game
        assert_eq!(work_dir(hsr, &hsr_dir.join("Launcher.exe")), Some(hsr_dir.clone()));
        // Zenless Zone Zero's Epic copy can say so in its config.ini instead
        let zzz_dir = base.join("ZZZ").join("games").join("ZenlessZoneZero Game");
        std::fs::create_dir_all(&zzz_dir).unwrap();
        std::fs::write(zzz_dir.join("config.ini"), "[General]\nchannel=1\ncps=hyp_epic\n").unwrap();
        assert_eq!(work_dir(games::def("zzz").unwrap(), &zzz_dir.join("ZenlessZoneZero.exe")), Some(base.join("ZZZ")));
        // Genshin Impact's Epic copy needs nothing special
        let gi_dir = base.join("StarRail").join("games").join("Genshin Impact Game");
        std::fs::create_dir_all(&gi_dir).unwrap();
        assert_eq!(work_dir(games::def("gi").unwrap(), &gi_dir.join("GenshinImpact.exe")), Some(gi_dir.clone()));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_community_loader_is_found_by_its_usual_names() {
        let base = std::env::temp_dir().join(format!("gachamod-launch-loader-{}-{}", std::process::id(), crate::db::now()));
        let pgr = base.join("PGR");
        let idv = base.join("IDV");
        let none = base.join("none");
        for d in [&pgr, &idv, &none] { std::fs::create_dir_all(d).unwrap(); }
        // the usual 3DMigoto name wins over another loader next to it
        for n in ["3DMigoto Loader.exe", "Other Loader.exe", "d3dx.ini"] { std::fs::write(pgr.join(n), b"").unwrap(); }
        assert_eq!(find_loader(&pgr), Some(pgr.join("3DMigoto Loader.exe")));
        // Identity V's mod pack ships a launcher, not a loader
        for n in ["Doll Game Mod Launcher.exe", "readme.txt"] { std::fs::write(idv.join(n), b"").unwrap(); }
        assert_eq!(find_loader(&idv), Some(idv.join("Doll Game Mod Launcher.exe")));
        // a folder with no loader starts nothing, and a "loader.txt" is not one
        std::fs::write(none.join("loader.txt"), b"").unwrap();
        assert_eq!(find_loader(&none), None);
        assert_eq!(find_loader(&base.join("missing")), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn matches_process_names_any_case() {
        let procs = vec![p(1, "explorer.exe"), p(20, "zenlesszonezero.EXE"), p(30, "Client-Win64-Shipping.exe"), p(31, "Wuthering Waves.exe")];
        assert_eq!(running_in(&procs), vec!["zzz", "ww"]);
        assert_eq!(game_pids(&procs, "zzz"), vec![20]);
        assert_eq!(game_pids(&procs, "ww"), vec![30]);
        assert!(game_pids(&procs, "gi").is_empty());
        assert!(name_matches("XXMI LAUNCHER.exe", "XXMI Launcher.exe"));
        assert!(!name_matches("XXMI Launcher2.exe", "XXMI Launcher.exe"));
    }

    /// A copy whose exe has another name ("PGR CN.exe"), picked by it, and what else can be in Different exe: a program
    /// that only starts the game can be open all day (Steam), and that isn't the game running.
    #[test]
    fn a_different_exe_that_is_the_game_counts_as_running() {
        let db = Db::memory().unwrap();
        let base = std::env::temp_dir().join(format!("gachamod-other-exe-{}-{}", std::process::id(), crate::library::new_id()));
        let file = |rel: &str| { let p = base.join(rel); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, b"MZ").unwrap(); p };
        let pick = |game: &str, at: &Path| games::save_paths(&db, game, &games::GamePaths { game_dir: Some(at.to_string_lossy().into()), via_xxmi: game == "zzz", ..Default::default() }).unwrap();
        // ids no process has
        let procs: Vec<Proc> = ["pgr cn.EXE", "start.exe", "steam.exe", "PGR Launcher.exe", "PGR Test.exe", "ZZZ CN.exe"].into_iter().enumerate().map(|(i, n)| p(u32::MAX - i as u32, n)).collect();
        let runs = || running_in(&procs);
        assert!(runs().is_empty());
        pick("pgr", &file("PGR CN/PGR CN.exe"));
        assert_eq!((runs(), game_pids(&procs, "pgr")), (vec!["pgr"], vec![u32::MAX]));
        // gachamod starts again while the game is open
        other_exes(|l| l.clear());
        note_other_exes(&db);
        assert_eq!(runs(), ["pgr"]);
        // everything asks one of these two
        TEST_PROCS.with(|t| *t.borrow_mut() = Some(procs.clone()));
        assert!(running("pgr") && !running("gi") && running_games() == ["pgr"]);
        assert_eq!(plan(&db, "pgr", false).unwrap_err().to_string(), "Punishing: Gray Raven is already running. Close it, then press Play");
        TEST_PROCS.with(|t| *t.borrow_mut() = None);

        // the game's own exe is in the game folder: that one runs then, whatever starts it
        pick("pgr", file("PGR/PGR.exe").parent().unwrap());
        assert!(runs().is_empty(), "the exe gachamod knows was picked");
        let set = |exe: &Path| { set_config(&db, "pgr", &LaunchConfig { custom_exe: Some(exe.to_string_lossy().into()), ..Default::default() }).unwrap(); };
        for starter in ["PGR/start.exe", "Steam/steam.exe"] { set(&file(starter)); assert!(runs().is_empty(), "{starter}"); }
        // a launcher picked as the game's exe, with the game below its folder or an exe gachamod doesn't know
        file("Kuro/games/Punishing Gray Raven/PGR.exe");
        for starter in ["Kuro/start.exe", "PGR CN/PGR Launcher.exe"] { pick("pgr", &file(starter)); assert!(runs().is_empty(), "{starter}"); }
        // another copy of it, with its own data beside it
        set(&file("Beta/PGR Test.exe"));
        assert!(runs().is_empty());
        std::fs::create_dir_all(base.join("Beta/PGR Test_Data")).unwrap();
        set(&base.join("Beta/PGR Test.exe"));
        assert_eq!(runs(), ["pgr"]);
        set_config(&db, "pgr", &LaunchConfig::default()).unwrap();
        assert!(runs().is_empty());

        // XXMI Launcher starts this game and never reads the exe saved here
        let xxmi = base.join("XXMI");
        std::fs::create_dir_all(&xxmi).unwrap();
        crate::xxmi_setup::write_config(&xxmi, &[crate::xxmi_setup::Target { code: "ZZMI".into(), game_dir: None }]).unwrap();
        db.set_setting("xxmi.root", &xxmi.to_string_lossy()).unwrap();
        set_custom_exe(&db, "zzz", Some(file("ZZZ CN/ZZZ CN.exe").to_string_lossy().into())).unwrap();
        pick("zzz", Path::new(""));
        assert!(runs().is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A real process, by its name and by where it runs from: another program of the same name isn't the game.
    #[cfg(windows)]
    #[test]
    fn a_process_of_the_different_exe_is_told_by_its_path() {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        let db = Db::memory().unwrap();
        let base = std::env::temp_dir().join(format!("gachamod-other-exe-real-{}-{}", std::process::id(), crate::library::new_id()));
        // a small Windows program that waits for its input to end
        let sort = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("sort.exe");
        let copies = ["PGR CN", "Other"].map(|d| { std::fs::create_dir_all(base.join(d)).unwrap(); let to = base.join(d).join("PGR CN.exe"); std::fs::copy(&sort, &to).unwrap(); to });
        // no console window of their own
        let mut open = copies.clone().map(|exe| Command::new(exe).creation_flags(0x0800_0000).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
        let ids = [open[0].id(), open[1].id()];
        let procs = processes();
        assert!(ids.iter().all(|id| procs.iter().any(|p| p.pid == *id)));
        games::save_paths(&db, "pgr", &games::GamePaths { game_dir: Some(copies[0].to_string_lossy().into()), ..Default::default() }).unwrap();
        let found = game_pids(&procs, "pgr");
        for c in &mut open { drop(c.stdin.take()); let _ = c.wait(); }
        assert_eq!(found, ids[..1]);
        assert!(game_pids(&processes(), "pgr").is_empty(), "closed");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn snapshot_is_quick_and_sees_itself() {
        let t = std::time::Instant::now();
        let procs = processes();
        if cfg!(any(windows, target_os = "linux")) {
            // generous: other test threads and a busy PC share this time (a snapshot alone takes a few ms)
            assert!(t.elapsed().as_millis() < 1500, "took {:?}", t.elapsed());
            let me = std::process::id();
            assert!(procs.iter().any(|p| p.pid == me));
        }
    }

    #[test]
    fn names_a_linux_process_by_its_program_file() {
        assert_eq!(proc_name(b"/usr/bin/steam\0-silent\0", "steam\n"), "steam");
        assert_eq!(proc_name(br"Z:\games\Genshin Impact game\GenshinImpact.exe", "GenshinImpact.e\n"), "GenshinImpact.exe");
        assert_eq!(proc_name(b"C:\\users\\steamuser\\AppData\\Roaming\\XXMI Launcher\\Resources\\Bin\\XXMI Launcher.exe\0--nogui\0", "XXMI Launcher.e\n"), "XXMI Launcher.exe");
        // a kernel thread has no command line
        assert_eq!(proc_name(b"", "kworker/0:1\n"), "kworker/0:1");
        let procs = vec![p(7, &proc_name(br"Z:\g\ZenlessZoneZero.exe", "ZenlessZoneZero\n"))];
        assert_eq!(running_in(&procs), vec!["zzz"]);
    }

    #[test]
    fn a_game_no_folder_has_is_missing() {
        let g = games::def("gi").unwrap();
        let t = std::env::temp_dir().join(format!("gachamod-missing-{}", std::process::id()));
        let (with, without) = (t.join("Genshin Impact").join("Genshin Impact game"), t.join("empty"));
        std::fs::create_dir_all(&with).unwrap();
        std::fs::create_dir_all(&without).unwrap();
        std::fs::write(with.join("GenshinImpact.exe"), "x").unwrap();
        let at = |p: &Path| Some(p.to_string_lossy().into_owned());
        assert!(has_no_game(g, [None, None]));
        // a folder XXMI still remembers, gone or without the game in it
        assert!(has_no_game(g, [None, at(&t.join("gone"))]));
        assert!(has_no_game(g, [at(&without), None]));
        assert!(!has_no_game(g, [at(&with), None]));
        assert!(!has_no_game(g, [None, at(&with)]));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn reads_xxmi_fields_and_locks_what_it_cannot_change() {
        let x = json!({
            "Importer": { "launch_options": "-SkipSplash", "process_priority": "NORMAL", "window_mode": "BORDERLESS",
                "run_pre_launch_enabled": false, "run_pre_launch": "", "run_pre_launch_wait": true,
                "unlock_fps": false, "disable_wounded_fx": true, "resource_tier": "HD", "launch_count": 6 },
            "Migoto": { "enforce_rendering": true, "enable_hunting": false, "dump_shaders": false, "mute_warnings": true, "log_level": "DISABLED" }
        });
        let c = merge_config(LaunchConfig::default(), Some(&x), true);
        assert_eq!(c.via, "xxmi");
        assert_eq!(c.args, "-SkipSplash");
        assert!(c.close_on_launch && c.xxmi_available);
        assert_eq!(c.extras.len(), 3);
        assert_eq!(c.extras["resource_tier"], json!("HD"));
        assert!(c.locked.contains_key("migoto.callsLogging"));
        assert!(c.locked.contains_key("preLaunch"));
        assert!(!c.locked.contains_key("migoto.hunting"));

        // only what changed goes back, and only keys XXMI has
        let mut want = c.clone();
        want.extras.insert("unlock_fps".into(), json!(true));
        want.extras.insert("made_up".into(), json!(1));
        // XXMI's own, but not one of the form's: it would start a program
        want.extras.insert("run_pre_launch".into(), json!("calc.exe"));
        want.extras.insert("run_pre_launch_enabled".into(), json!(true));
        want.migoto.hunting = true;
        want.migoto.calls_logging = true;
        let patch = xxmi_patch(&want, &x);
        assert_eq!(patch, json!({ "Importer": { "unlock_fps": true }, "Migoto": { "enable_hunting": true } }));
        assert_eq!(xxmi_patch(&c, &x), json!({}));

        let direct = merge_config(LaunchConfig { via: "xxmi".into(), ..Default::default() }, None, false);
        assert_eq!(direct.via, "direct");
        assert!(direct.extras.is_empty());
    }

    /// gachamod installed XXMI and nobody opened it yet: its settings don't list the options, and none of them is
    /// missing. One that saved its settings without them is too old.
    #[test]
    fn an_xxmi_that_never_opened_only_has_to_be_opened() {
        let (dir, db) = (tempfile::tempdir().unwrap(), Db::memory().unwrap());
        let locked = |root: &Path| {
            db.set_setting("xxmi.root", &root.to_string_lossy()).unwrap();
            games::save_paths(&db, "zzz", &games::GamePaths { importer_dir: Some(root.join("ZZMI").to_string_lossy().into_owned()), via_xxmi: true, ..Default::default() }).unwrap();
            let c = config(&db, "zzz").unwrap();
            let said = |why: &str| c.locked.values().filter(|w| *w == why).count();
            (said(XXMI_UNOPENED), said(XXMI_MISSING))
        };
        let new = dir.path().join("new");
        std::fs::create_dir_all(&new).unwrap();
        crate::xxmi_setup::write_config(&new, &[crate::xxmi_setup::Target { code: "ZZMI".into(), game_dir: None }]).unwrap();
        assert_eq!(locked(&new), (10, 0));
        let old = dir.path().join("old");
        std::fs::create_dir_all(&old).unwrap();
        let cfg = json!({ "Launcher": {}, "Packages": { "packages": {} }, "Importers": { "ZZMI": { "Importer": { "importer_folder": "ZZMI/" } } } });
        std::fs::write(old.join(crate::xxmi::CONFIG_FILE), cfg.to_string()).unwrap();
        assert_eq!(locked(&old), (0, 10));
    }

    #[test]
    fn mirrors_xxmi_dll_settings_but_never_the_signed_ones() {
        let x = json!({
            "Importer": { "launch_options": "", "xxmi_dll_inject_mode": "SKIP", "extra_libraries_enabled": true,
                "extra_libraries": "GIMI\\d3d11.dll", "extra_libraries_signature": "sig" },
            "Migoto": { "unsafe_mode": true, "unsafe_mode_signature": "sig" }
        });
        let c = merge_config(LaunchConfig::default(), Some(&x), false);
        let d = c.dll.clone().unwrap();
        assert_eq!(d, DllConfig { inject_mode: "SKIP".into(), inject_libraries: true, libraries: "GIMI\\d3d11.dll".into(), unsafe_mode: true });
        assert!(!c.locked.contains_key("dll.unsafeMode"), "on: it can be turned off");
        assert_eq!(xxmi_patch(&c, &x), json!({}));

        let mut want = c.clone();
        want.dll = Some(DllConfig { inject_mode: "DIRECT".into(), inject_libraries: false, libraries: "evil.dll".into(), unsafe_mode: false });
        assert_eq!(xxmi_patch(&want, &x), json!({ "Importer": { "xxmi_dll_inject_mode": "DIRECT", "extra_libraries_enabled": false } }));
        want.dll.as_mut().unwrap().inject_mode = "MADE_UP".into();
        assert_eq!(xxmi_patch(&want, &x), json!({ "Importer": { "extra_libraries_enabled": false } }));
        // a form without the section leaves XXMI's values alone
        want.dll = None;
        assert_eq!(xxmi_patch(&want, &x), json!({}));

        // off: only XXMI Launcher can turn it on
        let off = json!({ "Importer": {}, "Migoto": { "unsafe_mode": false } });
        let c = merge_config(LaunchConfig::default(), Some(&off), false);
        assert_eq!(c.locked["dll.unsafeMode"], XXMI_SIGNS_UNSAFE);
        assert_eq!(c.locked["dll.injectMode"], XXMI_MISSING);
        assert!(merge_config(LaunchConfig::default(), None, false).dll.is_none());
    }

    #[test]
    fn caps_genshin_fps_at_120() {
        let mut ex: BTreeMap<String, Value> = [("unlock_fps".to_string(), json!(true)), ("unlock_fps_value".to_string(), json!(500))].into();
        assert!(cap_fps("gi", &mut ex));
        assert_eq!(ex["unlock_fps_value"], json!(120));
        assert_eq!(ex["unlock_fps"], json!(true));
        assert!(!cap_fps("gi", &mut ex), "120 stays");
        let mut low: BTreeMap<String, Value> = [("unlock_fps_value".to_string(), json!(90))].into();
        assert!(!cap_fps("gi", &mut low));
        assert_eq!(low["unlock_fps_value"], json!(90));
        let mut ww: BTreeMap<String, Value> = [("unlock_fps_value".to_string(), json!(500))].into();
        assert!(!cap_fps("ww", &mut ww), "only Genshin Impact");
        assert_eq!(ww["unlock_fps_value"], json!(500));

        // what set_config sends to XXMI: never more than 120
        let x = json!({ "Importer": { "launch_options": "", "unlock_fps": true, "unlock_fps_value": 500 }, "Migoto": {} });
        let mut c = merge_config(LaunchConfig::default(), Some(&x), false);
        cap_fps("gi", &mut c.extras);
        assert_eq!(xxmi_patch(&c, &x), json!({ "Importer": { "unlock_fps_value": 120 } }));
    }

    #[test]
    fn knows_when_the_genshin_kick_may_come() {
        let (warn, fixed) = (KickCheck { warn: true, fixed: false }, KickCheck { warn: false, fixed: true });
        assert_eq!(kick_from(Some("a"), Some("a")), warn);
        assert_eq!(kick_from(None, None), warn, "can't read either");
        assert_eq!(kick_from(Some("b"), Some("a")), fixed);
    }

    #[test]
    fn sets_ini_keys_in_place() {
        let text = "; top\r\n[Logging]\r\ncalls = 0\r\n; note\r\ndebug=0\r\n\r\n[Hunting]\r\nhunting = 0\r\n";
        let a = ini_set(text, "logging", "Calls", "1");
        assert_eq!(a, "; top\r\n[Logging]\r\ncalls = 1\r\n; note\r\ndebug=0\r\n\r\n[Hunting]\r\nhunting = 0\r\n");
        let b = ini_set(&a, "Hunting", "marking_actions", "clipboard");
        assert!(b.contains("hunting = 0\r\nmarking_actions = clipboard\r\n"));
        assert_eq!(ini_set(&b, "Nope", "x", "1"), b);
        assert_eq!(ini_get(&b, "LOGGING", "debug").as_deref(), Some("0"));
        let m = migoto_from_d3dx(&b);
        assert!(m.calls_logging && !m.debug_logging && !m.hunting);
        // texture_hash differs per game, so a plain d3dx.ini never reports enforce_rendering
        assert!(!migoto_from_d3dx("[Rendering]\ntexture_hash = 1\n").enforce_rendering);
        // a BOM before the first header, and the line's indent, stay
        assert_eq!(ini_set("\u{feff}[System]\n  interval = 0\n", "System", "interval", "5"), "\u{feff}[System]\n  interval = 5\n");
    }

    #[test]
    fn d3dx_ini_is_copied_once_before_the_first_change() {
        let dir = std::env::temp_dir().join(format!("gm-launch-d3dx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ini = dir.join("d3dx.ini");
        let original = "[Hunting]\r\nhunting = 0\r\n[Logging]\r\ncalls = 0\r\n";
        std::fs::write(&ini, original).unwrap();
        let on = MigotoConfig { hunting: true, ..migoto_from_d3dx(original) };
        apply_migoto_to_d3dx(&dir, &on).unwrap();
        apply_migoto_to_d3dx(&dir, &MigotoConfig { calls_logging: true, ..on.clone() }).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("d3dx.ini.gachamod.bak")).unwrap(), original, "the copy is from before the first change");
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[Hunting]\r\nhunting = 2\r\n[Logging]\r\ncalls = 1\r\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
