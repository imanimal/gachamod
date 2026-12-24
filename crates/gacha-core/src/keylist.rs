//! The key list: each mod's toggle keys, shown while playing (docs/ingame.md, "The key list"). It shows in two
//! places: the Keys tab of gachamod's menu over the game (Overlay.tsx), where a click on a key rebinds it, and a panel
//! the game draws in its top right corner for the character on screen (live/menu.rs), which also works in exclusive
//! fullscreen. Both ride on the in-game menu, so the game needs characters that switch in game (live.rs). Some mods
//! show their own key help in game (a picture or panel behind a key of their own); they are listed like the rest, and
//! the player can leave them out, all of them or one by one.
//!
//! Settings, per game: `<game>.keyList` ("0" turns it off), `<game>.keyListStyle` ("window" or "game"),
//! `<game>.keyListKey` (a hotkey, F8 by default), `<game>.keyListOwnHelp` ("0": leave out mods with their own help),
//! the player's pick per mod in `keyList.pick.<game>` (mod id -> shown or not), and the names mods' GameBanana
//! descriptions give their keys in `keyList.names.<game>` (`set_names`), which the drawn list shows. Owner: INGAME area.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::keys::{self, KeyEntry, KeyLine};
use crate::model::ModEntry;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// F6 and F12 are the loaders' own keys, F7 opens the skin menu, F10 reloads.
pub const KEY: &str = "F8";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyRow {
    /// Readable ("F6", "Ctrl+H", "Pad LB+Pad A"), keys turned off left out.
    pub keys: Vec<String>,
    /// What it changes ("Jacket").
    pub what: String,
    /// "cycle", "toggle", "hold" or "activate".
    pub kind: String,
    /// Values a cycle steps through (2 for an on/off switch), 0 for hold and activate.
    pub options: u32,
    /// It only works while the character is on screen.
    pub on_screen: bool,
    /// Where the keys are, for a rebind (`keys::rebind`): the ini inside the mod folder, its section, and the key
    /// lines that are on.
    pub ini: String,
    pub section: String,
    pub lines: Vec<KeyLine>,
    /// gachamod can press its key for the player (`press`): it has one on the keyboard, and doesn't need it held.
    #[serde(default)]
    pub can: bool,
    /// The same for a key that steps back.
    #[serde(default)]
    pub can_back: bool,
    /// The keys gachamod presses for it, as Windows counts them (a browser's `keyCode`): the menu's page drops them while
    /// they are pressed for the game, and only them.
    #[serde(default)]
    pub codes: Vec<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModKeyList {
    pub mod_id: String,
    pub name: String,
    pub character: Option<String>,
    pub preview: Option<String>,
    /// The small copy of `preview` for lists (ModEntry.thumb).
    #[serde(default)]
    pub thumb: Option<String>,
    pub live: bool,
    /// On, or the live skin its character shows now.
    pub showing: bool,
    /// Its folder is on, so the game has it: showing, or a live skin on standby. The others are only listed in the
    /// menu over the game, under All mods.
    #[serde(default)]
    pub loaded: bool,
    /// The mod shows its own key help in game.
    pub own_help: bool,
    /// The key that shows it, when one was found.
    pub help_key: Option<String>,
    /// The player's own pick (None: automatic).
    pub choice: Option<bool>,
    /// It shows in the key lists.
    pub listed: bool,
    pub rows: Vec<KeyRow>,
    /// The mod's GameBanana id, whose description names its keys (the Keys tab shows those names).
    #[serde(default)]
    pub gb_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyListSettings { pub on: bool, pub style: String, pub key: String, pub own: bool }

impl Default for KeyListSettings {
    fn default() -> Self { KeyListSettings { on: true, style: "window".into(), key: KEY.into(), own: true } }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyList { pub settings: KeyListSettings, pub available: bool, pub mods: Vec<ModKeyList> }

// ── settings ──

fn picks_key(game: &str) -> String { format!("keyList.pick.{game}") }
fn picks(db: &Db, game: &str) -> HashMap<String, bool> { db.setting_json(&picks_key(game)).ok().flatten().unwrap_or_default() }

pub fn settings(db: &Db, game: &str) -> KeyListSettings {
    let get = |k: &str| db.setting(&format!("{game}.{k}")).ok().flatten();
    KeyListSettings {
        on: get("keyList").as_deref() != Some("0"),
        style: if get("keyListStyle").as_deref() == Some("game") { "game" } else { "window" }.into(),
        key: get("keyListKey").and_then(|k| crate::hotkeys::normalize_menu(&k).ok()).unwrap_or_else(|| KEY.into()),
        own: get("keyListOwnHelp").as_deref() != Some("0"),
    }
}

/// Change the settings, then write live.ini again (the game reloads once for a drawn list).
pub fn set(db: &Db, game: &str, s: &KeyListSettings) -> Result<KeyListSettings> {
    if !["window", "game"].contains(&s.style.as_str()) { return Err(Error::Invalid("Pick Over the game or Inside the game".into())); }
    let key = crate::hotkeys::normalize_menu(&s.key)?;
    // a key list that's off holds no key, so it can't clash
    if s.on {
        if key == crate::live::menu_settings(db, game).key { return Err(Error::Invalid(format!("{key} already opens the skin menu. Pick another key"))); }
        if crate::hotkeys::combos(db).unwrap_or_default().contains(&key) { return Err(Error::Invalid(format!("{key} already switches a profile. Pick another key"))); }
    }
    db.set_setting(&format!("{game}.keyList"), if s.on { "1" } else { "0" })?;
    db.set_setting(&format!("{game}.keyListStyle"), &s.style)?;
    db.set_setting(&format!("{game}.keyListKey"), &key)?;
    db.set_setting(&format!("{game}.keyListOwnHelp"), if s.own { "1" } else { "0" })?;
    crate::live::menu_sync(db, game);
    Ok(settings(db, game))
}

/// Show (Some(true)) or leave out (Some(false)) one mod, or go back to automatic (None).
pub fn choose(db: &Db, game: &str, mod_id: &str, listed: Option<bool>) -> Result<ModKeyList> {
    let m = crate::library::get(db, game, mod_id)?;
    let mut all = picks(db, game);
    match listed { Some(v) => { all.insert(mod_id.to_string(), v); } None => { all.remove(mod_id); } }
    db.set_setting_json(&picks_key(game), &all)?;
    crate::live::menu_sync(db, game);
    let live = crate::live::groups_by_mod(db, game);
    of_mod(&m, live.contains_key(&m.id), &all, settings(db, game).own).ok_or_else(|| Error::Invalid(format!("{} has no keys", m.name)))
}

/// Several picks at once (mod id, then as in `choose`), with one rewrite of live.ini instead of one per mod.
pub fn choose_many(db: &Db, game: &str, picks_in: &[(String, Option<bool>)]) -> Result<()> {
    let mut all = picks(db, game);
    for (id, listed) in picks_in {
        match listed { Some(v) => { all.insert(id.clone(), *v); } None => { all.remove(id); } }
    }
    db.set_setting_json(&picks_key(game), &all)?;
    crate::live::menu_sync(db, game);
    Ok(())
}

/// A mod's keys changed (a rebind, a key turned off, an undo): the pictures of the key list the game draws follow.
pub fn keys_changed(db: &Db, game: &str) {
    if settings(db, game).on { crate::live::menu_sync(db, game); }
}

// ── the names the descriptions give the keys ──

/// Mod id -> the name its GameBanana description gives each key row, by `name_at`.
type Names = HashMap<String, HashMap<String, String>>;

fn names_key(game: &str) -> String { format!("keyList.names.{game}") }
fn names_of(db: &Db, game: &str) -> Names { db.setting_json(&names_key(game)).ok().flatten().unwrap_or_default() }
/// Where a row's name is kept: its ini and its section ("Maid/mod.ini|KeySwap3").
fn name_at(r: &KeyRow) -> String { format!("{}|{}", r.ini, r.section) }
/// The longest name kept, in characters: the drawn sheet cuts it at its column anyway.
const NAME_MAX: usize = 80;

/// The names mods' GameBanana descriptions give their keys ("Toggle jacket"), found by the app's window
/// (src/screens/ingame/keyDesc.ts, which reads the descriptions) and kept here, so the key list the game draws says
/// what the app and the menu over the game say. `names`: mod id -> row (`name_at`) -> name; a mod with an empty map
/// loses its names. True when anything changed: the drawn list's pictures are made again then (live.ini stays as it
/// is, so nothing asks for a reload).
pub fn set_names(db: &Db, game: &str, names: &Names) -> Result<bool> {
    let mut all = names_of(db, game);
    let mut changed = false;
    for (mod_id, rows) in names {
        let clean: HashMap<String, String> = rows.iter().filter_map(|(at, name)| {
            let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
            (!at.trim().is_empty() && !name.is_empty()).then(|| (at.trim().to_string(), name.chars().take(NAME_MAX).collect()))
        }).collect();
        if all.get(mod_id).map_or(clean.is_empty(), |had| *had == clean) { continue; }
        if clean.is_empty() { all.remove(mod_id); } else { all.insert(mod_id.clone(), clean); }
        changed = true;
    }
    if !changed { return Ok(false); }
    db.set_setting_json(&names_key(game), &all)?;
    if settings(db, game).on { crate::live::menu_sync(db, game); }
    Ok(true)
}

/// A mod's rows with the names its description gives them, where one was kept.
fn named(rows: Vec<KeyRow>, names: Option<&HashMap<String, String>>) -> Vec<KeyRow> {
    let Some(names) = names else { return rows };
    rows.into_iter().map(|mut r| { if let Some(n) = names.get(&name_at(&r)) { r.what = n.clone(); } r }).collect()
}

// ── reading a mod ──

/// The rows of a mod's keys, the sections with every key off left out, and the keys that only work the mod's own
/// menu (`menu_helper`).
pub(crate) fn rows(entries: &[KeyEntry]) -> Vec<KeyRow> {
    let menus = menu_vars(entries);
    entries.iter().filter(|e| !e.off && !menu_helper(e, &menus)).filter_map(|e| {
        let lines: Vec<KeyLine> = e.lines.iter().filter(|l| !l.off && !l.label.is_empty()).cloned().collect();
        let mut keys: Vec<String> = Vec::new();
        for l in &lines {
            if !keys.contains(&l.label) { keys.push(l.label.clone()); }
        }
        if keys.is_empty() { return None; }
        let options = match e.kind.as_str() {
            "cycle" => e.vars.iter().map(|v| v.values.len() as u32).max().unwrap_or(0),
            "toggle" => 2,
            _ => 0,
        };
        let can = e.kind != "hold" && key_to_press(e, false).is_some();
        let can_back = e.kind == "cycle" && key_to_press(e, true).is_some();
        Some(KeyRow { keys, what: e.name.clone(), kind: e.kind.clone(), options, on_screen: e.on_screen, ini: e.ini.clone(), section: e.section.clone(), lines, can, can_back, codes: codes_of(e) })
    }).collect()
}

// ── changing a toggle for the player ──

/// The keyboard key of a section to press, with the keys to hold: its first that is on, for a step on or a step back.
/// A controller's button and the mouse can't be pressed for the player.
fn key_to_press(e: &KeyEntry, back: bool) -> Option<(u32, Vec<u32>)> {
    let field = if back { "back" } else { "key" };
    e.lines.iter().filter(|l| !l.off && !l.pad && l.field == field).find_map(|l| keys::press_of(&l.value)).map(|(code, held, _)| (code, held))
}

/// Every key `press` may use for a section, on or back, with what is held. A browser doesn't tell the left Ctrl, Alt or
/// Shift from the right one.
fn codes_of(e: &KeyEntry) -> Vec<u32> {
    let mut out: Vec<u32> = [false, true].iter().filter_map(|back| key_to_press(e, *back)).flat_map(|(code, held)| std::iter::once(code).chain(held))
        .map(|c| match c { 0xA0 | 0xA1 => 0x10, 0xA2 | 0xA3 => 0x11, 0xA4 | 0xA5 => 0x12, c => c }).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// What came of a press. `took`: the game got it. `why`: the reason when it didn't, for the player.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pressed { pub took: bool, pub why: Option<String> }

/// The most presses one change can take: a cycle with more looks than this has none in the wild.
const MAX_PRESSES: u32 = 64;

/// Change a mod's toggle in the running game: press the section's own key `times` times, so everything it does in the
/// mod happens as if the player had pressed it, and the game saves it the same. Keys reach the game from the menu over
/// it (live::hands), or with the game in front for a moment.
pub fn press(db: &crate::db::Shared, game: &str, mod_id: &str, ini: &str, section: &str, back: bool, times: u32) -> Result<Pressed> {
    let m = { let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?; crate::library::get(&d, game, mod_id)? };
    let no = |why: String| Ok(Pressed { took: false, why: Some(why) });
    if !crate::launch::running(game) { return no("The game isn't running".into()); }
    if !m.enabled { return no(format!("Turn on {} first", m.name)); }
    let k = keys::keys_in(&m.id, Path::new(&m.path));
    let Some(e) = k.keys.iter().find(|e| e.ini == ini && e.section == section) else { return Err(Error::Gone("That key isn't in the mod any more".into())) };
    let Some((code, held)) = key_to_press(e, back) else { return no("That toggle has no key on the keyboard. Give it one first".into()) };
    // a player who went to another window meanwhile doesn't get the game pulled over it
    let went = crate::live::press_key(game, code, &held, times.clamp(1, MAX_PRESSES) as usize, crate::live::player_is_here(game))?;
    // whose it is when the player switches profiles before the game saved it
    if went == crate::live::hands::Went::All { crate::profiles::note_press(game, mod_id); }
    Ok(Pressed { took: went == crate::live::hands::Went::All, why: None })
}

/// Which look each toggle of these mods shows, by mod and row (`name_at`), as the game last saved it: the option whose
/// values are all the saved ones. A toggle the game doesn't save, or one on values no option has, is left out.
pub fn values(db: &Db, game: &str, ids: &[String]) -> Result<HashMap<String, HashMap<String, u32>>> {
    let imp = crate::games::importer_dir(db, game)?;
    let lines = crate::ini::read_user_vars(&imp)?;
    let mut out = HashMap::new();
    for id in ids {
        let Ok(m) = crate::library::get(db, game, id) else { continue };
        let dir = Path::new(&m.path);
        let k = keys::keys_in(&m.id, dir);
        let mut saved: HashMap<(String, String), String> = crate::ini::user_vars_in(&lines, &imp, &m.rel_path).into_iter()
            .map(|v| ((v.ini.to_lowercase(), v.var.to_lowercase()), v.value)).collect();
        // an ini with a name of its own saves under that name
        for rel in &k.inis {
            let Some(ns) = crate::ini::read_text(&dir.join(rel), crate::ini::FULL_MAX).ok().and_then(|t| own_name(&t)) else { continue };
            for (var, value) in crate::ini::user_values(&imp, &format!("{ns}\\")) { if !var.contains('\\') { saved.insert((rel.to_lowercase(), var.to_lowercase()), value); } }
        }
        let rows: HashMap<String, u32> = k.keys.iter().filter_map(|e| {
            let at = look_of(e, |var| saved.get(&(e.ini.to_lowercase(), var.to_lowercase())).and_then(|v| v.parse().ok()))?;
            Some((format!("{}|{}", e.ini, e.section), at))
        }).collect();
        if !rows.is_empty() { out.insert(id.clone(), rows); }
    }
    Ok(out)
}

/// Which look each toggle of these mods starts on, by mod and row (`name_at`): what the mod's own [Constants] say, before
/// any key is pressed. A toggle on values no option has is left out.
pub fn starts(db: &Db, game: &str, ids: &[String]) -> Result<HashMap<String, HashMap<String, u32>>> {
    let mut out = HashMap::new();
    for id in ids {
        let Ok(m) = crate::library::get(db, game, id) else { continue };
        let dir = Path::new(&m.path);
        let k = keys::keys_in(&m.id, dir);
        let first: HashMap<&str, HashMap<String, String>> = k.inis.iter().map(|rel| {
            (rel.as_str(), crate::ini::read_text(&dir.join(rel), crate::ini::FULL_MAX).map(|t| crate::ini::starting_values(&t)).unwrap_or_default())
        }).collect();
        let rows: HashMap<String, u32> = k.keys.iter().filter_map(|e| {
            let at = look_of(e, |var| first.get(e.ini.as_str())?.get(&var.to_lowercase())?.parse().ok())?;
            Some((format!("{}|{}", e.ini, e.section), at))
        }).collect();
        if !rows.is_empty() { out.insert(id.clone(), rows); }
    }
    Ok(out)
}

/// The `namespace =` line above an ini's first section, in small letters.
fn own_name(text: &str) -> Option<String> {
    text.lines().map(str::trim).take_while(|l| !l.starts_with('[')).filter(|l| !l.starts_with(';'))
        .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case("namespace")).map(|(_, v)| v.trim().to_lowercase())).filter(|v| !v.is_empty())
}

/// The place among a section's looks that the values say: for a cycle the option they all match, for an on/off key
/// whether its value is there. None when one of them isn't known or no option fits.
fn look_of(e: &KeyEntry, value: impl Fn(&str) -> Option<f64>) -> Option<u32> {
    let vars: Vec<(&crate::ini::KeyVar, f64)> = told_vars(e).filter(|v| !v.values.is_empty()).map(|v| value(&v.var).map(|x| (v, x))).collect::<Option<_>>()?;
    let options = vars.iter().map(|(v, _)| v.values.len()).max()?;
    // a shorter list keeps its last value, as the loader does
    let fits = |i: usize| vars.iter().all(|(v, now)| v.values[i.min(v.values.len() - 1)].parse::<f64>().is_ok_and(|x| (x - now).abs() < 1e-3));
    match e.kind.as_str() {
        "toggle" => Some(fits(0) as u32),
        "cycle" if options > 1 => (0..options).find(|i| fits(*i)).map(|i| i as u32),
        _ => None,
    }
}

/// Words that name a help picture or panel. Long ones count anywhere in a name, short ones only as a whole word.
const HELP_ANY: &[&str] = &["help", "info", "guide", "hint", "tutorial", "instruction", "keybind", "hotkey", "cheat", "legend", "tooltip", "controls", "readme"];
const HELP_WORD: &[&str] = &["ui", "hud", "menu", "keys", "tips", "panel", "manual"];

/// Split "KeyToggleHelp" or "show_info2" into lowercase words.
fn words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if !c.is_alphabetic() {
            if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
        prev_lower = c.is_lowercase();
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

pub(crate) fn names_help(s: &str) -> bool {
    let lower = s.to_lowercase();
    // "creditinfo" is the credits picture, not key help
    if lower.contains("credit") { return false; }
    if HELP_ANY.iter().any(|w| lower.contains(w)) { return true; }
    words(s).iter().any(|w| HELP_WORD.contains(&w.as_str()))
}

fn section_name(e: &KeyEntry) -> &str { e.section.get(..3).filter(|p| p.eq_ignore_ascii_case("key")).map_or(&e.section, |_| &e.section[3..]) }

/// The variables a key section sets, without the ones that say nothing about what it does.
fn told_vars(e: &KeyEntry) -> impl Iterator<Item = &crate::ini::KeyVar> { e.vars.iter().filter(|v| !keys::noise_var(&v.var)) }

/// The section shows the mod's own help or menu: its name says so ("[KeyHelp]"), or every variable it sets does.
fn shows_help(e: &KeyEntry) -> bool {
    names_help(section_name(e)) || (told_vars(e).next().is_some() && told_vars(e).all(|v| names_help(&v.var)))
}

/// Words a mod's own menu calls its state by: what the mouse does over it, where it stands, which row the keys are on.
const MOUSE_WORD: &[&str] = &["mouse", "click", "clicked", "clicking", "drag", "dragged", "dragging", "hover", "hovered", "hovering", "cursor", "navigate", "navigating", "scroll", "scrolling"];
const PLACE_WORD: &[&str] = &["x", "y", "pos", "position", "scale", "size", "zoom", "width", "height"];
const PICTURE_WORD: &[&str] = &["img", "image", "pic", "picture", "menu", "help", "info", "ui", "hud", "panel", "window", "guide", "gui", "overlay"];

/// A name that is a menu's inner state: "mouse_clicked", "is_dragging", "img_x", "menuScale".
fn menu_state(name: &str) -> bool {
    let w = words(name);
    let any = |list: &[&str]| w.iter().any(|x| list.contains(&x.as_str()));
    any(MOUSE_WORD) || (any(PLACE_WORD) && any(PICTURE_WORD))
}

/// The variables that say the mod's own menu is open: what the keys that show it set.
fn menu_vars(entries: &[KeyEntry]) -> Vec<String> {
    entries.iter().filter(|e| shows_help(e)).flat_map(|e| told_vars(e).map(|v| v.var.to_lowercase()))
        .filter(|v| names_help(v) && !menu_state(v)).collect()
}

/// The condition asks for the variable to be on: `$menu == 1`, `$menu`, and not `$menu == 0` or `!$menu`.
fn needs(condition: &str, var: &str) -> bool {
    let c = condition.to_lowercase();
    let name = format!("${var}");
    c.match_indices(&name).any(|(i, _)| {
        let after = &c[i + name.len()..];
        if after.chars().next().is_some_and(|x| x.is_alphanumeric() || x == '_') { return false; }
        let after: String = after.chars().filter(|x| !x.is_whitespace()).take(3).collect();
        !c[..i].trim_end().ends_with('!') && !["==0", "!=1", "<1", "<=0"].iter().any(|off| after.starts_with(off))
    })
}

/// A key that only works the mod's own menu while that is open (a click on it, dragging its picture, moving through
/// its rows, putting it back in its place). Not something the mod offers to change, so no key list shows it.
pub(crate) fn menu_helper(e: &KeyEntry, menus: &[String]) -> bool {
    let last = |l: &KeyLine| l.value.split_whitespace().last().unwrap_or_default().to_ascii_uppercase();
    // a left click is never a toggle of its own
    if !e.lines.is_empty() && e.lines.iter().all(|l| ["VK_LBUTTON", "LBUTTON"].contains(&last(l).as_str())) { return true; }
    let told: Vec<_> = told_vars(e).collect();
    if told.is_empty() { if menu_state(section_name(e)) { return true; } } else if told.iter().all(|v| menu_state(&v.var)) { return true; }
    let inside = e.condition.as_deref().is_some_and(|c| menus.iter().any(|m| needs(c, m)));
    // a toggle of the mod that only works while its menu is open stays one
    let changes = matches!(e.kind.as_str(), "cycle" | "toggle")
        && told.iter().any(|v| !menu_state(&v.var) && !names_help(&v.var) && (e.kind == "toggle" || v.values.len() > 1));
    inside && !changes
}

/// Whether the mod shows its own key help, and the key that shows it. A key section counts when its name names a
/// help panel ("[KeyHelp]") or every variable it sets does ("$showinfo"); a section that changes a part of the mod
/// and also clears a help or credits variable is a toggle like any other. A picture with such a name
/// ("ToggleGuide.dds") in a mod with keys counts too.
pub(crate) fn own_help(dir: &Path, inis: &[String], entries: &[KeyEntry]) -> (bool, Option<String>) {
    let label = |e: &KeyEntry| e.lines.iter().find(|l| !l.off && !l.pad).or_else(|| e.lines.iter().find(|l| !l.off)).map(|l| l.label.clone());
    if let Some(e) = entries.iter().filter(|e| !e.off).find(|e| shows_help(e)) {
        return (true, label(e));
    }
    if entries.iter().all(|e| e.off) { return (false, None); }
    for rel in inis {
        let Ok(text) = crate::ini::read_text(&dir.join(rel), crate::ini::FULL_MAX) else { continue };
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with(';') { continue; }
            let Some((k, v)) = t.split_once('=') else { continue };
            if !k.trim().eq_ignore_ascii_case("filename") { continue; }
            let file = v.trim().trim_matches('"').replace('\\', "/");
            let name = file.rsplit('/').next().unwrap_or(&file).to_lowercase();
            let picture = [".dds", ".png", ".jpg", ".jpeg"].iter().any(|x| name.ends_with(x));
            let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
            if picture && names_help(stem) { return (true, None); }
        }
    }
    (false, None)
}

/// What a mod's inis say for the key list: its rows, and its own help (`own_help`).
type Said = (Vec<KeyRow>, bool, Option<String>);
/// By mod folder, with the size and time of each ini it was read from. live.ini is written again at every pick and every
/// profile switch, and reading the inis of every live mod took most of both (0.9 s of the owner's).
static SAID: std::sync::Mutex<Option<HashMap<std::path::PathBuf, (Vec<(String, u64, std::time::SystemTime)>, Said)>>> = std::sync::Mutex::new(None);

fn said(id: &str, dir: &Path) -> Said {
    let now: Vec<(String, u64, std::time::SystemTime)> = crate::ini::mod_inis(dir).into_iter().filter_map(|(abs, rel)| {
        let m = std::fs::metadata(abs).ok()?;
        Some((rel, m.len(), m.modified().ok()?))
    }).collect();
    if let Some(s) = SAID.lock().ok().and_then(|l| l.as_ref()?.get(dir).filter(|(then, _)| *then == now).map(|(_, s)| s.clone())) { return s; }
    let k = keys::keys_in(id, dir);
    let (help, key) = own_help(dir, &k.inis, &k.keys);
    let s: Said = (rows(&k.keys), help, key);
    if let Ok(mut l) = SAID.lock() {
        let l = l.get_or_insert_default();
        // folders that were renamed or are gone
        if l.len() > 4000 { l.retain(|d, _| d.is_dir()); }
        l.insert(dir.to_path_buf(), (now, s.clone()));
    }
    s
}

fn of_mod(m: &ModEntry, live: bool, picks: &HashMap<String, bool>, own: bool) -> Option<ModKeyList> {
    let dir = Path::new(&m.path);
    if !dir.is_dir() { return None; }
    let (rows, own_help, help_key) = said(&m.id, dir);
    if rows.is_empty() { return None; }
    let choice = picks.get(&m.id).copied();
    Some(ModKeyList {
        mod_id: m.id.clone(), name: m.name.clone(), character: m.character.clone(), preview: m.preview.clone(), thumb: m.thumb.clone(),
        live, showing: m.enabled, loaded: m.loaded(), own_help, help_key, choice, listed: choice.unwrap_or(own || !own_help), rows,
        gb_id: m.source.as_ref().filter(|s| s.site == "gamebanana" && s.mod_id > 0).map(|s| s.mod_id),
    })
}

/// Every mod of the game that has keys, the ones that are off too (`loaded`): showing ones first, then by character
/// and name.
pub fn list(db: &Db, game: &str) -> Result<KeyList> {
    let set = settings(db, game);
    let live = crate::live::groups_by_mod(db, game);
    let picks = picks(db, game);
    let mods = crate::library::list(db, game)?;
    let with_keys: Vec<&ModEntry> = mods.iter().filter(|m| m.has_keys).collect();
    let mut out: Vec<ModKeyList> = crate::ini::spread_counted(&with_keys, |m| of_mod(m, live.contains_key(&m.id), &picks, set.own)).into_iter().flatten().collect();
    let still = crate::live::still_on(db, game, &mods);
    for m in out.iter_mut().filter(|m| still.contains(&m.mod_id)) { (m.showing, m.loaded) = (true, true); }
    let low = |s: &Option<String>| s.as_deref().map_or_else(|| "\u{10ffff}".to_string(), str::to_lowercase);
    out.sort_by(|a, b| b.showing.cmp(&a.showing).then(low(&a.character).cmp(&low(&b.character))).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(KeyList { settings: set, available: !live.is_empty(), mods: out })
}

/// The listed mods among `ids` with their rows, for the panel the game draws (live skins only: the game knows which
/// character is on screen from them). Each row says what the mod's description calls it, when the app found that
/// (`set_names`). Empty when the key list is off.
pub(crate) fn listed_rows(db: &Db, game: &str, ids: &[&str]) -> HashMap<String, (String, Vec<KeyRow>)> {
    let set = settings(db, game);
    if !set.on { return HashMap::new(); }
    let picks = picks(db, game);
    let names = names_of(db, game);
    let mods = crate::library::list(db, game).unwrap_or_default();
    mods.iter().filter(|m| m.has_keys && ids.contains(&m.id.as_str()))
        .filter_map(|m| of_mod(m, true, &picks, set.own))
        .filter(|k| k.listed)
        .map(|k| { let rows = named(k.rows, names.get(&k.mod_id)); (k.mod_id, (k.name, rows)) })
        .collect()
}

/// The games whose key list key the app holds (the list shows in gachamod's window), with that key.
pub fn window_keys(db: &Db) -> Vec<(String, String)> {
    crate::live::menu_keys_all(db).into_iter().filter_map(|(g, reach)| {
        let s = settings(db, &g);
        (s.on && s.style == "window" && reach).then_some((g, s.key))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(section: &str, var: &str, kind: &str, values: &[&str], key: &str) -> KeyEntry {
        KeyEntry {
            ini: "a.ini".into(), section: section.into(), kind: kind.into(), name: section.trim_start_matches("Key").into(),
            vars: vec![crate::ini::KeyVar { var: var.into(), values: values.iter().map(|s| s.to_string()).collect() }],
            lines: vec![KeyLine { field: "key".into(), value: key.into(), label: key.into(), ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn a_changed_ini_is_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let put = |key: &str| {
            std::thread::sleep(std::time::Duration::from_millis(15));
            std::fs::write(dir.path().join("mod.ini"), format!("[Constants]\nglobal persist $hat = 0\n[KeyHat]\nkey = {key}\ntype = cycle\n$hat = 0,1\n")).unwrap();
        };
        let shown = || said("m", dir.path()).0.iter().map(|r| r.keys.join(" ")).collect::<Vec<_>>();
        put("VK_F6");
        let first = shown();
        assert_eq!((first.len(), shown()), (1, first.clone()));
        // the same length, another key
        put("VK_F8");
        assert_ne!(shown(), first);
        std::fs::remove_file(dir.path().join("mod.ini")).unwrap();
        assert!(shown().is_empty());
    }

    #[test]
    fn help_names() {
        assert!(names_help("Help"));
        assert!(names_help("showinfo"));
        assert!(names_help("ToggleUI"));
        assert!(names_help("show_keys"));
        assert!(!names_help("Suit"));
        assert!(!names_help("Jacket"));
        assert!(!names_help("swapvar"));
        assert!(!names_help("Building"));
        assert!(!names_help("creditinfo"));
    }

    #[test]
    fn own_help_from_a_key_or_a_picture() {
        let dir = std::env::temp_dir().join(format!("gachamod-keylist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let jacket = entry("KeyJacket", "jacket", "cycle", &["0", "1", "2"], "F6");
        let help = entry("KeyHelp", "swapvar", "toggle", &["0", "1"], "H");
        assert_eq!(own_help(&dir, &[], &[jacket.clone(), help]), (true, Some("H".into())));
        std::fs::write(dir.join("a.ini"), "[ResourceGuide]\nfilename = Textures/ToggleGuide.dds\n").unwrap();
        assert_eq!(own_help(&dir, &["a.ini".into()], std::slice::from_ref(&jacket)), (true, None));
        std::fs::write(dir.join("a.ini"), "[ResourceBody]\nfilename = Body.dds\n[ResourceOff]\nfilename = HatToggleOff.dds\n[ResourceCredit]\nfilename = CreditInfo.png\n").unwrap();
        assert_eq!(own_help(&dir, &["a.ini".into()], std::slice::from_ref(&jacket)), (false, None));
        let _ = std::fs::remove_dir_all(&dir);
        // the template many mods use: every toggle also clears the credits picture
        let mut swap = entry("KeySwap", "swapvar", "cycle", &["0", "1"], "VK_DOWN");
        swap.vars.push(crate::ini::KeyVar { var: "creditinfo".into(), values: vec!["0".into()] });
        assert_eq!(own_help(&dir, &[], std::slice::from_ref(&swap)), (false, None));
        // a toggle that also closes the mod's help is still a toggle
        let mut both = jacket.clone();
        both.vars.push(crate::ini::KeyVar { var: "showhelp".into(), values: vec!["0".into()] });
        assert_eq!(own_help(&dir, &[], &[both]), (false, None));
    }

    #[test]
    fn the_drawn_list_takes_the_names_the_description_gives() {
        let db = Db::memory().unwrap();
        let rows = |m: &str| -> Names { HashMap::from([(m.to_string(), HashMap::from([("Maid/mod.ini|KeySwap3".to_string(), "  Toggle   jacket ".to_string())]))]) };
        assert!(set_names(&db, "zzz", &rows("a")).unwrap());
        assert!(!set_names(&db, "zzz", &rows("a")).unwrap(), "the same names change nothing");
        let kept = names_of(&db, "zzz");
        assert_eq!(kept["a"]["Maid/mod.ini|KeySwap3"], "Toggle jacket", "spaces folded");
        // the row in that ini and section takes it; the same section in another ini of the mod keeps the ini's name
        let mut swap = rows_of_section("Maid/mod.ini");
        swap.extend(rows_of_section("Bunny/mod.ini"));
        let out = named(swap, kept.get("a"));
        assert_eq!((out[0].what.as_str(), out[1].what.as_str()), ("Toggle jacket", "Swap 3"));
        // a long name is cut, an empty one isn't kept, and an empty map takes a mod's names away
        let long: Names = HashMap::from([("a".to_string(), HashMap::from([("x|KeyA".to_string(), "n".repeat(200)), ("x|KeyB".to_string(), " ".to_string())]))]);
        assert!(set_names(&db, "zzz", &long).unwrap());
        assert_eq!(names_of(&db, "zzz")["a"].len(), 1);
        assert_eq!(names_of(&db, "zzz")["a"]["x|KeyA"].chars().count(), NAME_MAX);
        assert!(set_names(&db, "zzz", &HashMap::from([("a".to_string(), HashMap::new())])).unwrap());
        assert!(!names_of(&db, "zzz").contains_key("a"));
        assert!(!set_names(&db, "zzz", &HashMap::from([("b".to_string(), HashMap::new())])).unwrap(), "nothing to take away");
    }

    fn rows_of_section(ini: &str) -> Vec<KeyRow> {
        vec![KeyRow { keys: vec!["F6".into()], what: "Swap 3".into(), kind: "cycle".into(), options: 2, ini: ini.into(), section: "KeySwap3".into(), ..Default::default() }]
    }

    /// A mod whose help picture can be dragged, and one with a menu of its own, built like real ones.
    #[test]
    fn the_keys_of_a_mods_own_menu_are_no_toggles() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("picture.ini"), "[Constants]\nglobal $active\nglobal $help\nglobal persist $img_x = 0\nglobal persist $img_y = 0\nglobal $mouse_clicked = 0\n\
[KeyHelp]\ncondition = $active == 1\nkey = H\ntype = cycle\n$help = 0,1\n\
[KeyResetPosition]\ncondition = $help == 1 && $active == 1\nkey = J\ntype = cycle\n$img_x = 0\n$img_y = 0\n\
[KeyMouseDrag]\ncondition = $help == 1 && $active == 1\nkey = VK_LBUTTON\ntype = hold\n$mouse_clicked = 1\n").unwrap();
        std::fs::write(dir.path().join("menu.ini"), "[Constants]\nglobal $menu\nglobal persist $coat = 0\nglobal $page = 0\n\
[KeyMenu]\ncondition = $active0 == 1\nkey = no_modifiers /\ntype = cycle\n$menu = 0,1\n\
[KeyMenu.ResetPosition]\ncondition = $menu == 1\nkey = no_modifiers .\nrun = CommandListReset\n\
[KeyHold]\ncondition = $menu == 1 && $hovering == 0\nkey = no_ctrl no_shift VK_LBUTTON\ntype = hold\n$hold = 1\n\
[KeyMenu.Navigate.FORWARD]\ncondition = $menu == 1 && !$navigating\nkey = no_ctrl VK_DOWN\ntype = hold\nrun = CommandListNavigate\n\
[KeyCoatInMenu]\ncondition = $menu == 1\nkey = 1\ntype = cycle\n$coat = 0,1,2\n\
[KeyCoat]\ncondition = $menu == 0\nkey = K\ntype = cycle\n$coat = 0,1,2\n\
[KeyGlow]\nkey = L\ntype = hold\n$glow = 1\n").unwrap();
        let k = keys::keys_in("m", dir.path());
        assert_eq!(k.keys.len(), 10, "the key editor still has them all");
        let mut left: Vec<String> = rows(&k.keys).into_iter().map(|r| r.section).collect();
        left.sort();
        assert_eq!(left, ["KeyCoat", "KeyCoatInMenu", "KeyGlow", "KeyHelp", "KeyMenu"]);
        // the part of a model called size or height is no menu
        let size = entry("KeySize", "bust_size", "cycle", &["0", "1", "2"], "F6");
        assert_eq!(rows(&[size]).len(), 1);
    }

    #[test]
    fn the_look_a_toggle_shows_comes_from_what_the_game_saved() {
        let mut coat = entry("KeyCoat", "coat", "cycle", &["0", "1", "2"], "ctrl VK_UP");
        let at = |e: &KeyEntry, vars: &[(&str, f64)]| look_of(e, |v| vars.iter().find(|(n, _)| *n == v).map(|(_, x)| *x));
        assert_eq!(at(&coat, &[("coat", 2.0)]), Some(2));
        assert_eq!(at(&coat, &[("coat", 7.0)]), None, "no option has it");
        assert_eq!(at(&coat, &[]), None, "the game doesn't save it");
        // two values change together: only an option that fits both counts, and the credits picture says nothing
        coat.vars.push(crate::ini::KeyVar { var: "hat".into(), values: vec!["1".into(), "0".into()] });
        coat.vars.push(crate::ini::KeyVar { var: "creditinfo".into(), values: vec!["0".into()] });
        assert_eq!(at(&coat, &[("coat", 1.0), ("hat", 0.0)]), Some(1));
        assert_eq!(at(&coat, &[("coat", 2.0), ("hat", 0.0)]), Some(2), "the shorter list keeps its last value");
        assert_eq!(at(&coat, &[("coat", 1.0), ("hat", 1.0)]), None);
        let glow = entry("KeyGlow", "glow", "toggle", &["1"], "G");
        assert_eq!((at(&glow, &[("glow", 1.0)]), at(&glow, &[("glow", 0.0)])), (Some(1), Some(0)));
        assert_eq!(at(&entry("KeyPose", "pose", "hold", &["1"], "P"), &[("pose", 1.0)]), None);
        assert_eq!(own_name("; x\nNameSpace = My\\Mod\n[Constants]\n").as_deref(), Some("my\\mod"));
        assert_eq!(own_name("[Constants]\nnamespace = no\n"), None);
    }

    #[test]
    fn a_toggle_starts_where_the_mod_says() {
        let first = crate::ini::starting_values("; $coat = 9\n[Constants]\nglobal persist $Coat = 2\nglobal $hat\npersist global $glow = 1\n[KeyCoat]\n$coat = 0,1,2\n");
        let at = |e: &KeyEntry| look_of(e, |v| first.get(v)?.parse().ok());
        assert_eq!(at(&entry("KeyCoat", "coat", "cycle", &["0", "1", "2"], "F1")), Some(2));
        assert_eq!(at(&entry("KeyHat", "hat", "cycle", &["1", "0"], "F2")), Some(1), "without a value it is 0, wherever that stands");
        assert_eq!(at(&entry("KeyGlow", "glow", "toggle", &["1"], "F3")), Some(1));
        assert_eq!(at(&entry("KeyBag", "bag", "cycle", &["0", "1"], "F4")), None, "the mod doesn't declare it");
    }

    #[test]
    fn only_a_keyboard_key_can_be_pressed_for_the_player() {
        let mut coat = entry("KeyCoat", "coat", "cycle", &["0", "1", "2"], "ctrl no_alt VK_UP");
        let r = |e: &KeyEntry| { let r = rows(std::slice::from_ref(e)).remove(0); (r.can, r.can_back) };
        assert_eq!(r(&coat), (true, false));
        assert_eq!(key_to_press(&coat, false), Some((0x26, vec![0x11])));
        coat.lines.push(KeyLine { field: "back".into(), value: "VK_DOWN".into(), label: "Down".into(), ..Default::default() });
        assert_eq!(r(&coat), (true, true));
        // a controller's button alone, or a key that works while it is held
        coat.lines = vec![KeyLine { field: "key".into(), value: "XB_A".into(), label: "Pad A".into(), pad: true, ..Default::default() }];
        assert_eq!(r(&coat), (false, false));
        assert_eq!(r(&entry("KeyPose", "pose", "hold", &["1"], "P")), (false, false));
    }

    #[test]
    fn rows_skip_keys_that_are_off() {
        let mut off = entry("KeyHat", "hat", "toggle", &["0", "1"], "J");
        off.off = true;
        let r = rows(&[entry("KeyJacket", "jacket", "cycle", &["0", "1", "2"], "F6"), off]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].options, 3);
        assert_eq!(r[0].keys, vec!["F6".to_string()]);
        // what a rebind needs to find the line
        assert_eq!((r[0].ini.as_str(), r[0].section.as_str(), r[0].lines.len()), ("a.ini", "KeyJacket", 1));
        assert_eq!((r[0].lines[0].field.as_str(), r[0].lines[0].index), ("key", 0));
    }
}
