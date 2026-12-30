//! Switching a character's skins in game without a reload (docs/ingame.md 7.1 and 7.2).
//!
//! A live group is one character's mods. All of them stay loaded, and each mod's draw sections only run while the
//! group's number in `Mods\gachamod live\live.ini` equals that mod's slot, so changing the number swaps the skin at
//! once. While the game runs the app sets the number with keys nothing else uses: it holds Clear, holds some of F13
//! to F22 as the bits of a number, and taps F23 (that number is the group) and then F24 (show that slot). Keys only,
//! because a game that hides the cursor snaps it back to the middle every frame. With the game closed the app writes
//! the saved value.
//!
//! The ini edits are fenced (`; gachamod:begin` ... `; gachamod:end`, `; gachamod:was` before a changed key condition,
//! `; gachamod:added` before an added line) so taking a mod out again removes exactly what was added. Files are read
//! byte for byte (each byte one char), so text in any encoding comes back unchanged.
//!
//! With "every character" on, a mod with no character and a sub-mod are live too, each in a group of its own
//! (`GroupRec::solo`, no menu page); a sub-mod's gate also needs its parent's slot, so it goes with its parent. So
//! turning any live mod off is a key send, never a reload. What the running game loaded (`note_loaded`) says when a
//! pick can't show or hide without one (gates written after its start, a folder turned on since): the app then asks for
//! one reload. `loads.ini` beside live.ini counts the game's loads, which tells the app a reload happened. With
//! "<game>.livePreload" at "soon" only the skins the player may switch to soon stay loaded.
//!
//! The player picks a skin in one of two menus (the game's setting "<game>.liveMenu"): gachamod's own window over
//! the game ("window", src-tauri overlay.rs), or a plainer menu the game draws itself ("game", menu.rs), which is
//! also what opens when the game holds the screen in exclusive fullscreen. Owner: INGAME area.

mod flow;
pub mod hands;
mod menu;
pub(crate) mod options;
pub mod presses;
pub(crate) mod who;

/// A list the app's threads share. Tests run side by side, so there each thread keeps its own.
macro_rules! shared_list {
    ($name:ident, $t:ty) => {
        fn $name<R>(f: impl FnOnce(&mut Vec<$t>) -> R) -> R {
            #[cfg(not(test))]
            {
                static L: std::sync::Mutex<Vec<$t>> = std::sync::Mutex::new(Vec::new());
                f(&mut L.lock().unwrap_or_else(|e| e.into_inner()))
            }
            #[cfg(test)]
            {
                thread_local! { static L: std::cell::RefCell<Vec<$t>> = const { std::cell::RefCell::new(Vec::new()) }; }
                L.with(|l| f(&mut l.borrow_mut()))
            }
        }
    };
}
pub(crate) use shared_list;

use crate::backups;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::keys::{ModBackup, ModSkip};
use crate::model::{ModChange, ModEntry};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Games where the menu the game draws has been checked with the real game.
pub const CHECKED: &[&str] = &["zzz", "gi"];

/// Games that draw the way the checked ones do: miHoYo's Unity engine, loaded by an XXMI importer of GIMI's line in
/// hook mode. The drawn menu is open there too.
pub const SIMILAR: &[&str] = &["hsr", "hi3"];

/// The menu the game draws needs no tester options in this game. In the others it is a tester option (`TESTER`);
/// switching in game itself and the window over the game work in every game.
pub fn drawn_menu_open(game: &str) -> bool { CHECKED.contains(&game) || SIMILAR.contains(&game) }

/// Tester options are on: "1" only once the player turned them on and confirmed the risks the app showed. The older
/// "ui.tester" switch was set without that question and isn't read any more.
pub const TESTER: &str = "ui.testerOk";
/// "0" while the testing tools are hidden (src/lib/testing.ts).
const TESTING: &str = "ui.testing";
/// The testing tools are only in a build from source, whatever an older version saved.
const CAN_TEST: bool = cfg!(any(debug_assertions, test));
pub(crate) fn tester(db: &Db, can_test: bool) -> bool {
    let is = |key: &str, v: &str| db.setting(key).ok().flatten().as_deref() == Some(v);
    can_test && is(TESTER, "1") && !is(TESTING, "0")
}

/// Whether the menu the game draws can be used in this game: one it is open in, or tester options are on.
pub fn allowed(db: &Db, game: &str) -> bool {
    drawn_menu_open(game) || tester(db, CAN_TEST)
}

fn drawn_menu_allowed(db: &Db, game: &str) -> Result<()> {
    if allowed(db, game) { return Ok(()); }
    let name = crate::games::def(game).map_or("this game", |g| g.name);
    Err(Error::Invalid(if CAN_TEST { format!("The menu the game draws is a tester option in {name}. Turn on Tester options in Settings, Feedback and privacy to try it") }
        else { format!("The menu the game draws doesn't work in {name}. Use the menu over the game") }))
}

/// The folder under Mods that holds live.ini. The library scan skips it.
pub const DIR: &str = "gachamod live";
const BEGIN: &str = "; gachamod:begin";
const END: &str = "; gachamod:end";
const WAS: &str = "; gachamod:was ";
const ADDED: &str = "; gachamod:added";
/// A command list with the lines of a section whose `if`s the loader reads in a way of its own (`flow`), so that a gate
/// around the section doesn't change what they mean.
const LIST: &str = "CommandListGachamod_";
/// Ten keys carry a number, so groups and slots stay under 1024.
const BITS: u32 = 10;
const MAX_GROUPS: u32 = 600;
const MAX_SLOTS: u32 = 600;

fn gate(group: u32, slot: u32) -> String { format!("$\\gachamod\\live\\g{group} == {slot}") }
/// A key gate `key_gate` made, for any group and slot (also the older form without the `open` check).
pub(crate) fn is_gate(clause: &str) -> bool {
    let c = clause.strip_suffix(" && $\\gachamod\\live\\open == 0").unwrap_or(clause);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    c.strip_prefix("$\\gachamod\\live\\g").and_then(|r| r.split_once(" == ")).is_some_and(|(g, s)| digits(g) && digits(s))
}
/// A skin's keys also rest while the game's own menu is open, so its arrow keys don't flip the mod's options.
fn key_gate(group: u32, slot: u32) -> String { format!("{} && $\\gachamod\\live\\open == 0", gate(group, slot)) }
/// The line a gated section runs when it draws, which tells the menu the character is on screen.
const SEEN: &str = "run = CommandList\\gachamod\\live\\Seen";
/// The two lines of a section whose hash nobody knows (`who::Count::Maybe`): which of the mod's it is, then the list that
/// waits for a second one in the same frame.
const NEAR_AT: &str = "$\\gachamod\\live\\near = ";
const NEAR: &str = "run = CommandList\\gachamod\\live\\Near";
pub(crate) fn var_name(group: u32) -> String { format!("gachamod\\live\\g{group}") }
/// Who the game saved as on screen (`$o<group>` and `$last`, kept by `menu::constants` and `CommandListOnScreen`):
/// the groups among `groups` whose character is on screen, the one that came on screen last first and the others in
/// the order of `groups`; and the group that came on screen last, on screen now or not.
fn on_screen(importer: &Path, groups: &[u32]) -> (Vec<u32>, Option<u32>) {
    // one read of d3dx_user.ini for every group
    let saved = saved_values(importer);
    let mut on: Vec<u32> = groups.iter().copied().filter(|n| saved.get(&format!("o{n}")).is_some_and(|v| *v >= 0.5)).collect();
    let last = saved.get("last").filter(|v| **v >= 0.5).map(|v| v.round() as u32).filter(|n| groups.contains(n));
    if let Some(i) = last.and_then(|l| on.iter().position(|n| *n == l)) { let l = on.remove(i); on.insert(0, l); }
    (on, last)
}

fn saved_values(importer: &Path) -> HashMap<String, f64> {
    crate::ini::user_values(importer, "gachamod\\live\\").into_iter().filter_map(|(k, v)| Some((k, v.parse::<f64>().ok()?))).collect()
}

/// The characters on screen that have no page in the menu (no mod, or none that switches in game), by the numbers the
/// game saved (`menu::watch_sections`).
fn others_on_screen(importer: &Path, game: &str, store: &Store) -> Vec<String> {
    let saved = saved_values(importer);
    let numbers: Vec<u32> = (1..=menu::OTHERS).filter_map(|i| saved.get(&format!("w{i}"))).map(|v| v.round().max(0.0) as u32).filter(|n| *n > 0).collect();
    who::table(game).looks.iter().filter(|l| numbers.contains(&l.n) && page_of(store, &l.name).is_none()).map(|l| l.name.clone()).collect()
}

// ── what the app remembers (setting "live.<game>") ──

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Store {
    groups: Vec<GroupRec>,
    /// Mods the player took out by hand. "Every character" (the setting "<game>.liveAll") leaves these alone.
    #[serde(default)]
    out: Vec<String>,
    /// Groups whose pick the running game didn't get (gachamod's keys couldn't reach it). live.ini asks for them once,
    /// at the game's next load (F10), under the number `ask`; the game keeps the last number it took in `$asked`.
    /// Until it has, what the game saves for these groups is older than the app's pick and isn't read back.
    #[serde(default)]
    waiting: Vec<u32>,
    #[serde(default)]
    ask: u32,
    /// Characters seen on screen or switched lately, newest first (`soon`).
    #[serde(default)]
    recent: Vec<String>,
    /// The profile in use as live.ini says it, for the check on the drawn menu's Profiles page (`sync_profile_mark`).
    #[serde(default)]
    prof: i64,
    /// The last count of picks on the drawn Profiles page the app acted on (`$pn`, `profile_from_game`).
    #[serde(default)]
    prof_asked: u32,
    /// By group, the count of picks made in the drawn menu that the app has seen (`PICKED`).
    #[serde(default)]
    picked: HashMap<u32, u32>,
    /// When the last profile switch was made with the game running (ms), until the game saved once after it. That save
    /// still has picks made before the switch, which belong to no profile any more.
    #[serde(default)]
    switched: u64,
    /// The stamp of gachamod's own option values in live.ini, and those the game takes with it (`options`).
    #[serde(default)]
    ostamp: u32,
    #[serde(default)]
    once: Vec<options::Once>,
}

/// The saved value that counts a character's picks in the menu the game draws, before the group's number. What the game
/// has for a character is the player's pick only when this moved; otherwise it is what gachamod sent before, and the
/// newer pick didn't arrive.
const PICKED: &str = "gachamod\\live\\pick";

/// The saved value that says which request in live.ini the game took last.
const ASKED: &str = "gachamod\\live\\asked";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct GroupRec {
    n: u32,
    character: String,
    /// The slot showing (0: none of them, the game's own look).
    active: u32,
    /// Slots are never reused while the group lives, so a mod's number never changes under it.
    next: u32,
    slots: Vec<SlotRec>,
    /// One mod on its own: a mod with no character, a sub-mod (which also shows only while its parent does), or a
    /// character's mod that is on next to the skin showing (`own`: another form, a hair next to an outfit). Its one
    /// slot is its on and off, so turning it off is live too. It has no page in the menus and never counts as one of a
    /// character's skins. `character` holds the mod's name.
    #[serde(default)]
    solo: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SlotRec { slot: u32, mod_id: String }

fn key(game: &str) -> String { format!("live.{game}") }
fn load(db: &Db, game: &str) -> Store { db.setting_json::<Store>(&key(game)).ok().flatten().unwrap_or_default() }
fn save(db: &Db, game: &str, s: &Store) -> Result<()> { db.set_setting_json(&key(game), s) }

// ── what the UI gets ──

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveMod {
    pub mod_id: String, pub slot: u32, pub name: String, pub enabled: bool, pub preview: Option<String>,
    /// The small copy of `preview` for tiles (ModEntry.thumb).
    #[serde(default)]
    pub thumb: Option<String>,
    /// The running game hasn't read this mod as it is now (`not_loaded`): picking it needs a reload. False while the game
    /// is closed, and when gachamod doesn't know what it read.
    #[serde(default)]
    pub needs_reload: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveGroup {
    pub group: u32, pub character: String, pub active: u32, pub mods: Vec<LiveMod>,
    /// The app's pick couldn't be keyed in, so the game shows it at its next reload.
    pub waiting: bool,
    /// The app's pick is on its way: keys for it are pressed, or held until the game hears them again.
    #[serde(default)]
    pub coming: bool,
}

/// A character with two or more mods that aren't all live yet.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveReady { pub character: String, pub mods: Vec<LiveMod> }

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveInfo {
    pub groups: Vec<LiveGroup>, pub ready: Vec<LiveReady>, pub running: bool, pub menu: MenuSettings,
    /// The panel's one switch: every mod that has a character switches in game, and new ones join by themselves
    /// ("<game>.liveAll"). On by default (`on_start`).
    pub all: bool,
    /// The game runs as administrator and gachamod doesn't, so gachamod's keys never reach it: the game's own menu
    /// is the one that opens, and the player presses F10 after a change.
    pub blocked: bool,
    /// The menu the game draws can be used here: a game it is open in, or tester options are on (`allowed`).
    pub allowed: bool,
    /// The drawn menu needs no tester options here (`drawn_menu_open`). Elsewhere it is marked as a tester option,
    /// also once they are on.
    pub checked: bool,
    /// The groups whose character the game last saved as on screen (`$o<group>` in d3dx_user.ini): the one that came
    /// on screen last first, then the others in the order of `groups`. Empty while the game isn't running: values
    /// left from its last run say nothing.
    pub on_screen: Vec<u32>,
    /// Characters on screen that have no group: they have no mod, or none that switches in game.
    #[serde(default)]
    pub others: Vec<String>,
    /// The group whose character came on screen last (`$last`), on screen now or not. None while the game isn't
    /// running.
    pub last_seen: Option<u32>,
    /// `on_screen` is what the game shows now: it saves its values every few seconds at most (`SURE_SECS`). False
    /// while it saves once a minute, as the loaders ship: then `on_screen` can be a minute old.
    #[serde(default)]
    pub on_screen_sure: bool,
    /// When the game saved `on_screen` (Unix ms), for the times it isn't sure: the menu says from when it is.
    #[serde(default)]
    pub on_screen_at: Option<i64>,
    /// Mods that are off here while the running game still draws them, until it reloads (`still_drawn`).
    #[serde(default)]
    pub still_on: Vec<String>,
    /// Mods that are on here and that the running game doesn't have as they are now (`not_loaded`).
    #[serde(default)]
    pub not_yet: Vec<String>,
}

/// How the skin menu opens while playing. `style`: "window" (gachamod's menu over the game; the game draws its own
/// when it is in exclusive fullscreen) or "game" (always the one the game draws). `key` is written like a
/// hotkey ("F7", "Ctrl+Alt+M"). `pad`: a controller works the menu too. `binds`: the keys of everything else the menu
/// does (`MENU_BINDS`), each thing with its 3DMigoto bindings; a thing left out of a change keeps its keys.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuSettings {
    pub style: String, pub key: String, pub pad: bool,
    #[serde(default)] pub binds: BTreeMap<String, Vec<String>>,
}


impl Default for MenuSettings {
    fn default() -> Self { MenuSettings { style: "window".into(), key: MENU_KEY.into(), pad: true, binds: default_binds() } }
}

impl MenuSettings {
    /// The keys of one thing the menu does, a controller's left out when `pad` is off.
    pub fn binds_of(&self, action: &str) -> Vec<String> {
        self.binds.get(action).into_iter().flatten().filter(|b| self.pad || !is_pad(b)).cloned().collect()
    }
}

/// What a key can do in the skin menu: its name, its keys until the player picks others (3DMigoto bindings, a
/// keyboard key then a controller's button) and what it does, for messages. "open" holds only a controller's
/// buttons: the keyboard key that opens the menu is `MenuSettings::key`, which the app itself listens for.
pub const MENU_BINDS: &[(&str, &[&str], &str)] = &[
    ("open", &["XB_LEFT_THUMB XB_RIGHT_THUMB"], "opens the menu"),
    ("up", &["VK_UP", "XB_DPAD_UP"], "moves up"),
    ("down", &["VK_DOWN", "XB_DPAD_DOWN"], "moves down"),
    // Enter works too but the hints name the first key: games open their chat on Enter
    ("show", &["VK_RIGHT", "XB_DPAD_RIGHT", "VK_RETURN", "XB_A"], "shows the row"),
    ("back", &["VK_LEFT", "XB_DPAD_LEFT"], "goes back to the characters"),
    ("close", &["XB_B"], "closes the menu"),
    ("keys", &["XB_Y"], "shows the key list"),
];
/// Keys one thing can have.
const MAX_BINDS: usize = 4;

fn default_binds() -> BTreeMap<String, Vec<String>> {
    MENU_BINDS.iter().map(|(a, keys, _)| (a.to_string(), keys.iter().map(|k| k.to_string()).collect())).collect()
}

fn is_pad(binding: &str) -> bool { binding.split_whitespace().any(|t| t.to_ascii_uppercase().starts_with("XB")) }

/// The menu's keys after a change, checked: each written one way, no key doing two things, at most four for one.
/// A thing `new` leaves out keeps what it had. `key` is the keyboard key that opens the menu.
fn checked_binds(new: &BTreeMap<String, Vec<String>>, was: &BTreeMap<String, Vec<String>>, key: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let menu_key = crate::keys::clean_binding(&crate::hotkeys::migoto_form(key)).unwrap_or_default();
    let mut seen: Vec<(String, &str)> = vec![(menu_key, "opens the menu")];
    let mut out = BTreeMap::new();
    for (action, _, what) in MENU_BINDS {
        let mut clean: Vec<String> = Vec::new();
        for b in new.get(*action).or_else(|| was.get(*action)).into_iter().flatten() {
            let b = crate::keys::clean_binding(b)?;
            if clean.contains(&b) { continue; }
            let label = crate::ini::binding_label(&b);
            if *action == "open" && !is_pad(&b) {
                return Err(Error::Invalid(format!("{label} is a keyboard key. Set it as the key that opens the menu. This row takes a controller's buttons")));
            }
            if let Some((_, does)) = seen.iter().find(|(k, _)| *k == b) { return Err(Error::Invalid(format!("{label} already {does}. Pick another key"))); }
            clean.push(b);
        }
        if clean.len() > MAX_BINDS { return Err(Error::Invalid(format!("Each action can have up to {MAX_BINDS} keys. Remove one first"))); }
        seen.extend(clean.iter().map(|b| (b.clone(), *what)));
        out.insert(action.to_string(), clean);
    }
    Ok(out)
}

/// The keys the drawn menu's hints name: each thing's first keyboard key, or its first key of any kind.
fn hint_keys(set: &MenuSettings) -> menu::HintKeys {
    let cap = |action: &str| {
        let b = set.binds_of(action);
        b.iter().find(|k| !is_pad(k)).or(b.first()).map(|k| menu::cap_name(k)).unwrap_or_default()
    };
    // a controller's: the button on its face when there is one, since the D-pad's right is what moves in other menus
    let button = |action: &str| {
        let b: Vec<String> = set.binds_of(action).into_iter().filter(|k| is_pad(k)).map(|k| k.to_ascii_uppercase()).collect();
        b.iter().find(|k| ["XB_A", "XB_B", "XB_X", "XB_Y"].contains(&k.as_str())).or(b.first()).cloned().unwrap_or_default()
    };
    let pad = menu::HintKeys { up: button("up"), down: button("down"), show: button("show"), back: button("back"), close: button("close"), pad: None };
    let any = [&pad.up, &pad.down, &pad.show, &pad.back, &pad.close].iter().any(|b| !b.is_empty());
    menu::HintKeys { up: cap("up"), down: cap("down"), show: cap("show"), back: cap("back"), close: set.key.clone(), pad: any.then(|| Box::new(pad)) }
}

/// F6 and F12 are the loaders' own keys, F10 reloads.
pub const MENU_KEY: &str = "F7";
const ESC: &str = "VK_ESCAPE";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveChange {
    pub changed: Vec<String>,
    pub skipped: Vec<ModSkip>,
    pub backups: Vec<ModBackup>,
    /// Mods turned on (they must be loaded to switch) or off (taken out while not showing).
    pub turned_on: Vec<String>,
    pub turned_off: Vec<String>,
    /// Mods that were on and are on standby now: another one that was on changes the same parts, and a character's page
    /// shows one skin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaced: Vec<Replaced>,
    /// For its Undo and Redo (library/states.rs `put_back`).
    #[serde(default, skip_serializing_if = "crate::model::StateChange::is_empty")]
    pub states: crate::model::StateChange,
}

/// `name` went on standby, `by` shows instead.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Replaced { pub name: String, pub by: String }

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    /// The running game doesn't have the mod as it is now (it was off, or came or changed after the game's last load):
    /// the pick shows after the next reload.
    pub reload: bool,
    /// The game is running: the caller sends the pick with `flush_sends`.
    pub send: bool,
    /// From `flush_sends`: the pick waits for F10 in the game (said once per run).
    pub note: Option<String>,
}

// ── reading and changing the inis ──

/// Bytes to text one char per byte (Latin-1), so writing back gives the same bytes for any encoding.
fn to_text(b: &[u8]) -> String { b.iter().map(|&c| c as char).collect() }
fn to_bytes(s: &str) -> Vec<u8> { s.chars().map(|c| c as u32 as u8).collect() }

fn header(line: &str) -> Option<String> {
    let t = line.trim();
    let rest = t.strip_prefix('[')?;
    // the loader takes one that lost its bracket too
    Some(rest[..rest.find(']').unwrap_or(rest.len())].trim().to_ascii_lowercase())
}

fn line_key(line: &str) -> Option<String> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') { return None; }
    t.split_once('=').map(|(k, _)| k.trim().to_ascii_lowercase())
}

/// Sections whose commands draw: these run only while their mod is the group's pick.
fn draws(section: &str) -> bool {
    section.starts_with("textureoverride") || section.starts_with("shaderoverride") || section == "present"
        || (section.starts_with("shaderregex") && !section.contains('.'))
        || ["clearrendertargetview", "cleardepthstencilview", "clearunorderedaccessviewuint", "clearunorderedaccessviewfloat"].iter().any(|p| section.starts_with(p))
}

/// Lines that describe what a section matches rather than run: they stay above the gate.
fn setting(section: &str, key: &str) -> bool {
    if section.starts_with("textureoverride") {
        return key.starts_with("match_") || ["hash", "format", "width", "height", "width_multiply", "height_multiply", "iteration", "filter_index",
            "expand_region_copy", "deny_cpu_read", "stereomode", RAISE, "override_byte_stride"].contains(&key);
    }
    if section.starts_with("shaderoverride") {
        return ["hash", "allow_duplicate_hash", "depth_filter", "partner", "model", "disable_scissor", "filter_index", "iteration"].contains(&key);
    }
    if section.starts_with("shaderregex") { return ["shader_model", "temps", "filter_index"].contains(&key); }
    false
}

fn ending(line: &str) -> &'static str { if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" } }

/// A line without its ending.
fn bare(line: &str) -> &str { line.trim_end_matches(['\r', '\n']) }

/// A mod with more vertices than the game's own model raises the size of the game's buffer with this key. The
/// loader reads it when it first meets the buffer, not when a skin is picked, so it is never gated, and every skin
/// of a character asks for the largest size any of them needs (`raises`).
const RAISE: &str = "override_vertex_count";

fn value(line: &str) -> &str { line.split_once('=').map_or("", |(_, v)| v.trim()) }

/// The largest vertex count each buffer hash is raised to, over these inis as their authors wrote them.
fn raises<'a>(texts: impl Iterator<Item = &'a str>) -> HashMap<String, u32> {
    let mut out: HashMap<String, u32> = HashMap::new();
    for text in texts {
        let text = unwrap(text);
        let (mut on, mut hash, mut count): (bool, Option<String>, Option<u32>) = (false, None, None);
        let mut close = |on: bool, hash: Option<String>, count: Option<u32>| {
            if let (true, Some(h), Some(c)) = (on, hash, count) { let e = out.entry(h).or_insert(0); *e = (*e).max(c); }
        };
        for l in text.lines() {
            if let Some(name) = header(l) {
                close(on, hash.take(), count.take());
                on = name.starts_with("textureoverride");
                continue;
            }
            match line_key(l).as_deref() {
                Some("hash") => hash = Some(value(l).to_ascii_lowercase()),
                Some(RAISE) => count = value(l).parse().ok(),
                _ => {}
            }
        }
        close(on, hash, count);
    }
    out
}

/// Two gated texts that differ only in the lines that tell who is on screen (`Tells::lines`): the mod switches the same.
fn same_but_tells(a: &str, b: &str) -> bool {
    let rest = |t: &str| t.lines().map(str::trim).filter(|l| ![SEEN, NEAR_AT, NEAR].iter().any(|s| l.starts_with(s))).map(String::from).collect::<Vec<_>>();
    rest(a) == rest(b)
}

/// A file's bytes without the gates (`unwrap`), whatever its encoding. Key changes stay: those are keys.rs's. (For the
/// layers a fix puts over a mod's files.)
#[allow(dead_code)]
pub(crate) fn without_gates(bytes: &[u8]) -> Vec<u8> { to_bytes(&unwrap(&to_text(bytes))) }

/// Take out everything `wrap` added, exactly.
pub fn unwrap(text: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut drop = vec![false; lines.len()];
    let mut replace: HashMap<usize, String> = HashMap::new();
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if t == BEGIN {
            drop[i] = true;
            let mut j = i + 1;
            while lines.get(j).is_some_and(|n| [SEEN, NEAR_AT, NEAR].iter().any(|s| n.trim().starts_with(s))) { drop[j] = true; j += 1; }
            if lines.get(j).is_some_and(|n| n.trim().starts_with("if $\\gachamod\\live\\")) { drop[j] = true; }
        } else if t == END {
            drop[i] = true;
            if i > 0 && lines[i - 1].trim().eq_ignore_ascii_case("endif") { drop[i - 1] = true; }
        } else if t == ADDED {
            drop[i] = true;
            if i + 1 < lines.len() { drop[i + 1] = true; }
        } else if let Some(orig) = bare(l).trim_start().strip_prefix(WAS.trim_end()) {
            // the author's line with its own spaces at both ends
            let orig = orig.strip_prefix(' ').unwrap_or(orig);
            drop[i] = true;
            if orig != "-" && line_key(orig).as_deref() != Some("condition") {
                if i + 1 < lines.len() { replace.insert(i + 1, format!("{orig}{}", ending(lines[i + 1]))); }
                continue;
            }
            // a key's condition, maybe below "only while on screen"'s marker, maybe with its gate on top of ours
            let Some(j) = (i + 1..lines.len()).take_while(|&j| header(lines[j]).is_none())
                .find(|&j| !lines[j].trim_start().starts_with(';'))
                .filter(|&j| line_key(lines[j]).as_deref() == Some("condition")) else { continue };
            let now = value(lines[j]);
            let as_left = if orig == "-" { is_gate(now) } else { now.strip_prefix(&format!("({}) && ", value(orig))).is_some_and(is_gate) };
            if as_left {
                if orig == "-" { drop[j] = true; } else { replace.insert(j, format!("{orig}{}", ending(lines[j]))); }
                continue;
            }
            match crate::keys::peel_gate(now, &is_gate) {
                Some((None, _)) => drop[j] = true,
                Some((Some(left), _)) => { replace.insert(j, condition_line(lines[j], &left)); }
                None => {}
            }
        }
    }
    repair_conditions(&lines, &mut drop, &mut replace);
    let mut out = String::with_capacity(text.len());
    for (i, l) in lines.iter().enumerate() {
        if drop[i] && !replace.contains_key(&i) { continue; }
        match replace.get(&i) { Some(r) => out.push_str(r), None => out.push_str(l) }
    }
    out
}

/// `line` (a condition, with its ending) with the value `value`.
fn condition_line(line: &str, value: &str) -> String {
    let pad = &line[..line.len() - line.trim_start().len()];
    format!("{pad}condition = {value}{}", ending(line))
}

/// Older versions took their gate out of the line right below their marker, which was "only while on screen"'s
/// marker when that came second. A key could end up with the author's condition and below it the old gated one, or
/// with an old group's gate kept as if the author wrote it and the on-screen marker gone. Once `unwrap` has taken out
/// this gate, no other menu gate belongs on a key: those go, a leftover line goes, and an on-screen gate that lost
/// its marker gets it back, so turning that off still works.
fn repair_conditions(lines: &[&str], drop: &mut [bool], replace: &mut HashMap<usize, String>) {
    use crate::keys::{is_on_screen_gate, on_screen_condition, peel_gate, ON_SCREEN_TAG};
    let now = |j: usize, replace: &HashMap<usize, String>| replace.get(&j).cloned().unwrap_or_else(|| lines[j].to_string());
    // every menu gate taken out; None when nothing is left
    let no_menu = |v: &str| {
        let mut c = Some(v.trim().to_string());
        while let Some(x) = c.clone() {
            match peel_gate(&x, &is_gate) { Some((left, _)) => c = left, None => break }
        }
        c
    };
    let mut i = 0;
    while i < lines.len() {
        if !header(lines[i]).is_some_and(|h| h.starts_with("key")) { i += 1; continue; }
        let end = (i + 1..lines.len()).find(|&j| header(lines[j]).is_some()).unwrap_or(lines.len());
        let live = |j: usize, drop: &[bool], replace: &HashMap<usize, String>| !drop[j] || replace.contains_key(&j);
        let conds: Vec<usize> = (i + 1..end).filter(|&j| live(j, drop, replace) && line_key(&now(j, replace)).as_deref() == Some("condition")).collect();
        let Some((&first, rest)) = conds.split_first() else { i = end; continue };
        // a later condition with gachamod's gates is a leftover; the author's own second line stays
        let mut carried: Option<String> = None;
        for &j in rest {
            let v = value(&now(j, replace)).to_string();
            let left = no_menu(&v);
            let ours = left.as_deref().and_then(|c| peel_gate(c, &is_on_screen_gate));
            if ours.is_none() && left.as_deref() == Some(v.as_str()) { continue; }
            if let Some((_, g)) = ours { carried = Some(g); }
            replace.remove(&j);
            drop[j] = true;
        }
        let line = now(first, replace);
        let v = value(&line).to_string();
        let left = no_menu(&v);
        let in_it = left.as_deref().and_then(|c| peel_gate(c, &is_on_screen_gate));
        let marked = (i + 1..end).any(|j| live(j, drop, replace) && now(j, replace).contains(ON_SCREEN_TAG));
        let gate = in_it.as_ref().map(|(_, g)| g.clone()).or(carried);
        match gate.filter(|_| !marked) {
            None => if left.as_deref() != Some(v.as_str()) {
                match left {
                    Some(c) => { replace.insert(first, condition_line(&line, &c)); }
                    None => { replace.remove(&first); drop[first] = true; }
                }
            },
            Some(g) => {
                // the author's part, with the on-screen gate put back on it the way that feature does
                let author = match in_it { Some((a, _)) => a, None => left };
                let raw = author.map(|a| condition_line(&line, &a).trim_end_matches(['\r', '\n']).to_string());
                let (mark, gated) = on_screen_condition(raw.as_deref(), &g);
                let nl = match ending(&line) { "" => "\r\n", e => e };
                replace.insert(first, format!("{mark}{nl}{gated}{}", ending(&line)));
            }
        }
        i = end;
    }
}

/// The loader makes one section of all with this name (in small letters), whatever file they are in.
fn shared(section: &str) -> bool { !["textureoverride", "shaderoverride", "shaderregex"].iter().any(|p| section.starts_with(p)) }

/// The name of a section's list (`LIST`). `nth`: how many of that name came before in this file. Files of one namespace can
/// each have a [Present], so there what is in it is part of the name.
fn list_name(head: &str, body: &[&str], nth: usize) -> String {
    let name = head.trim().trim_start_matches('[').split(']').next().unwrap_or_default().trim();
    let inside = body.iter().filter(|_| shared(&name.to_ascii_lowercase())).flat_map(|l| bare(l).bytes());
    let sum = name.to_ascii_lowercase().bytes().chain([b'0' + nth as u8 % 10]).chain(inside)
        .fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    format!("{LIST}{sum:08x}_{}", name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>())
}

/// The header of such a list, or the line that runs it. What reads the author's sections passes over both: the lines
/// below belong to the section above.
pub(crate) fn is_list(line: &str) -> bool {
    let t = line.trim_start();
    t.strip_prefix('[').or_else(|| t.strip_prefix("run = ")).is_some_and(|r| r.starts_with(LIST))
}

/// An ini's text as its author's sections say it: with a section's lines in a list of ours (`LIST`), taken back out.
fn authors(text: &str) -> std::borrow::Cow<'_, str> { if text.contains(LIST) { unwrap(text).into() } else { text.into() } }

/// Gate one ini's draw sections and keys on `group == slot`. Earlier edits are taken out first, so wrapping again
/// with another slot is safe. None when the ini has nothing to gate.
pub fn wrap(text: &str, group: u32, slot: u32) -> std::result::Result<Option<String>, String> {
    wrap_with(text, group, slot, &HashMap::new(), !has_mesh(&authors(text)))
}

/// Where a mod's sections are gated: its group and slot, and for a sub-mod in a group of its own whose parent switches
/// in game, the parent's group and slot too, so it draws only while its parent shows. `seen`: the group its draws tell
/// the menu is on screen. A group of its own has no page in the menu: a character's mod there speaks for the
/// character's page, when there is one, and the others say nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gating { group: u32, slot: u32, parent: Option<(u32, u32)>, seen: Option<u32> }

impl Gating {
    fn of(store: &Store, g: &GroupRec, slot: u32, m: &ModEntry) -> Gating {
        let parent = if g.solo { m.parent.as_deref().and_then(|p| slot_of(store, p)) } else { None };
        let seen = if !g.solo { Some(g.n) } else if solo_kind(m) { None } else { m.character.as_deref().and_then(|c| page_of(store, c)) };
        Gating { group: g.n, slot, parent, seen }
    }
    /// The condition draws run under.
    fn draw(&self) -> String {
        match self.parent {
            Some((pg, ps)) => format!("{} && {}", gate(self.group, self.slot), gate(pg, ps)),
            None => gate(self.group, self.slot),
        }
    }
}

pub(crate) fn forget_who() { who::forget(); }

/// The characters whose models gachamod knows, by GameBanana's names.
pub(crate) fn known_characters(game: &str) -> Vec<String> { who::table(game).looks.iter().map(|l| l.name.clone()).collect() }

/// The group with a character's page in the menus.
fn page_of(store: &Store, character: &str) -> Option<u32> {
    let who = crate::aliases::norm(character);
    store.groups.iter().find(|g| !g.solo && crate::aliases::norm(&g.character) == who).map(|g| g.n)
}

/// The group and slot a mod has.
fn slot_of(store: &Store, id: &str) -> Option<(u32, u32)> {
    store.groups.iter().find_map(|g| g.slots.iter().find(|s| s.mod_id == id).map(|s| (g.n, s.slot)))
}

/// A TextureOverride that draws the character's model: it binds or draws a buffer, or matches part of an index
/// buffer. These tell that the character is on screen. One that only swaps a texture doesn't: a texture can also
/// show in the game's menus or on other characters (the same rule as `keys::draw_sections`).
fn mesh(section: &str, body: &[&str]) -> bool {
    section.starts_with("textureoverride") && body.iter().filter_map(|l| line_key(l)).any(|k| {
        ["ib", "drawindexed", "draw", "drawindexedinstanced", "drawinstanced", "handling", "match_first_index", "match_index_count"].contains(&k.as_str())
            || k.strip_prefix("vb").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    })
}

/// Any TextureOverride in the ini draws the character's model (`mesh`).
fn has_mesh(text: &str) -> bool {
    let (mut name, mut body): (Option<String>, Vec<&str>) = (None, Vec::new());
    for l in text.lines() {
        if let Some(h) = header(l) {
            if name.as_deref().is_some_and(|n| mesh(n, &body)) { return true; }
            (name, body) = (Some(h), Vec::new());
        } else {
            body.push(l);
        }
    }
    name.as_deref().is_some_and(|n| mesh(n, &body))
}

/// `wrap`, with the vertex count each buffer hash has to be raised to for the whole group (`raises`). `seen_all`:
/// every gated TextureOverride tells the menu the character is on screen, for a mod with no section that draws a
/// model (a recolour); otherwise only the ones that draw one do.
fn wrap_with(text: &str, group: u32, slot: u32, raise: &HashMap<String, u32>, seen_all: bool) -> std::result::Result<Option<String>, String> {
    wrap_gated(text, Gating { group, slot, parent: None, seen: Some(group) }, raise, &Tells { all: seen_all, by: None }, None)
}

/// Which of a mod's sections tell the menu that its character is on screen. `all`: also ones that only change a texture
/// (`has_mesh`). `by`: what each hash says, None: nothing is known about them, and every one tells.
struct Tells { all: bool, by: Option<HashMap<String, Tell>> }
/// `Near(k)`: only together with another of the mod's hashes, and this is the `k`th.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tell { Yes, Near(u32) }

impl Tells {
    /// By what is known about the hashes of a mod of `character` (live/who.rs). One hash that is theirs alone is enough,
    /// and then the unknown ones don't matter. With only unknown ones two have to be drawn in the same frame.
    fn of<'a>(game: &str, character: &str, texts: impl Iterator<Item = &'a str> + Clone) -> Tells {
        let all = !texts.clone().any(has_mesh);
        let known = who::table(game);
        let (mut sure, mut maybe): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for hash in texts.flat_map(|t| override_hashes(t, all)) {
            let list = match known.count(character, &hash) { who::Count::Sure => &mut sure, who::Count::Maybe => &mut maybe, who::Count::No => continue };
            if !list.contains(&hash) { list.push(hash); }
        }
        let by = if !sure.is_empty() { sure.into_iter().map(|h| (h, Tell::Yes)).collect() }
            else if maybe.len() == 1 { maybe.into_iter().map(|h| (h, Tell::Yes)).collect() }
            else { maybe.into_iter().zip(1..).map(|(h, k)| (h, Tell::Near(k))).collect() };
        Tells { all, by: Some(by) }
    }

    /// The lines for a section with this name and body, before its gate.
    fn lines(&self, page: u32, name: &str, body: &[&str], nl: &str) -> String {
        if !name.starts_with("textureoverride") || !(self.all || mesh(name, body)) { return String::new(); }
        let tell = match &self.by {
            None => Some(Tell::Yes),
            Some(by) => body.iter().find(|l| line_key(l).as_deref() == Some("hash")).and_then(|l| by.get(&value(l).to_ascii_lowercase())).copied(),
        };
        match tell {
            Some(Tell::Yes) => format!("{SEEN}{page}{nl}"),
            Some(Tell::Near(k)) => format!("{NEAR_AT}{k}{nl}{NEAR}{page}{nl}"),
            None => String::new(),
        }
    }
}

/// The hashes of an ini's TextureOverrides that draw a model (`all`: of every one), in the file's order.
fn override_hashes(text: &str, all: bool) -> Vec<String> {
    let mut out = Vec::new();
    let (mut name, mut body): (String, Vec<&str>) = (String::new(), Vec::new());
    let mut close = |name: &str, body: &[&str]| {
        if !name.starts_with("textureoverride") || !(all || mesh(name, body)) { return; }
        if let Some(l) = body.iter().find(|l| line_key(l).as_deref() == Some("hash")) { out.push(value(l).to_ascii_lowercase()); }
    };
    for l in text.lines() {
        match header(l) {
            Some(h) => { close(&name, &body); (name, body) = (h, Vec::new()); }
            None => body.push(l),
        }
    }
    close(&name, &body);
    out
}

/// `wrap_with` for any `Gating`. `known`: the variables the ini can ask about, None: they all count as declared.
fn wrap_gated(text: &str, gating: Gating, raise: &HashMap<String, u32>, tells: &Tells, known: Option<&flow::Known>) -> std::result::Result<Option<String>, String> {
    let (group, slot) = (gating.group, gating.slot);
    let text = unwrap(text);
    let nl = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
    let g = gating.draw();
    let kg = key_gate(group, slot);
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    // (header index or None for the lines before the first header, body range)
    let mut sections: Vec<(Option<usize>, usize, usize)> = Vec::new();
    let mut start = 0;
    let mut head: Option<usize> = None;
    for (i, l) in lines.iter().enumerate() {
        if header(l).is_some() {
            sections.push((head, start, i));
            head = Some(i);
            start = i + 1;
        }
    }
    sections.push((head, start, lines.len()));

    let with_nl = |l: &str| if ending(l).is_empty() { format!("{l}{nl}") } else { l.to_string() };
    let mut out = String::with_capacity(text.len() + 256);
    let mut gated = 0;
    for (n, &(h, a, b)) in sections.iter().enumerate() {
        let name = h.and_then(|i| header(lines[i])).unwrap_or_default();
        if let Some(i) = h { out.push_str(&with_nl(lines[i])); }
        let body = &lines[a..b];
        if h.is_some() && draws(&name) {
            let cmds: Vec<usize> = (0..body.len()).filter(|&j| line_key(body[j]).is_some_and(|k| !setting(&name, &k))
                || body[j].trim().to_ascii_lowercase().starts_with("if ") || body[j].trim().eq_ignore_ascii_case("endif")
                || body[j].trim().eq_ignore_ascii_case("else")).collect();
            let of_name = |s: &&(Option<usize>, usize, usize)| s.0.and_then(|i| header(lines[i])).as_deref() == Some(&name);
            let (stray, list) = match flow::of(body, known) {
                flow::Flow::Even => (HashSet::new(), None),
                // an endif that closes no if is an author's slip the loader skips; inside the gate it would close the
                // gate early, so it becomes a comment (taken back out by `unwrap`)
                flow::Flow::Extra(e) => (e, None),
                flow::Flow::Odd { open } => {
                    let head = lines[h.unwrap_or(0)];
                    // the loader reads every [Present] as one section, so an endif in another one could end this if
                    if open && shared(&name) && sections.iter().filter(of_name).any(|&(_, x, y)| x != a && flow::of(&lines[x..y], known) != flow::Flow::Even) {
                        return Err(format!("the [{}] section has an if without an endif", head.trim().trim_matches(['[', ']'])));
                    }
                    (HashSet::new(), Some(list_name(head, body, sections[..n].iter().filter(of_name).count())))
                }
            };
            // what the loader reads as a setting of the section, wherever it stands: it can't go into a list
            let set = |k: &str| setting(&name, k) || list.is_some() && name.starts_with("textureoverride") && k == "uav_byte_stride";
            let line = |j: usize| if stray.contains(&j) {
                format!("{WAS}{}{nl}; this endif closes no if, so the loader skips it{}", bare(body[j]), if ending(body[j]).is_empty() { nl } else { ending(body[j]) })
            } else { body[j].to_string() };
            let keys: HashSet<String> = body.iter().filter_map(|l| line_key(l)).collect();
            // settings stay above the gate
            let most = body.iter().find(|l| line_key(l).as_deref() == Some("hash")).and_then(|l| raise.get(&value(l).to_ascii_lowercase())).copied();
            for l in body.iter().filter(|l| line_key(l).is_some_and(|k| set(&k))) {
                // another skin of the character needs a bigger buffer than this one asks for
                match most.filter(|m| line_key(l).as_deref() == Some(RAISE) && value(l).parse::<u32>().is_ok_and(|own| own < *m)) {
                    Some(m) => out.push_str(&format!("{WAS}{}{nl}{RAISE} = {m}{nl}", bare(l))),
                    None => out.push_str(&with_nl(l)),
                }
            }
            // several skins match the same hash: these quiet the loader's duplicate warnings
            if name.starts_with("textureoverride") && !keys.iter().any(|k| k.starts_with("match_")) {
                out.push_str(&format!("{ADDED}{nl}match_priority = 0{nl}"));
            }
            if name.starts_with("shaderoverride") && !keys.contains("allow_duplicate_hash") {
                out.push_str(&format!("{ADDED}{nl}allow_duplicate_hash = true{nl}"));
            }
            let last = cmds.last().copied();
            let rest: Vec<usize> = (0..body.len()).filter(|&j| !line_key(body[j]).is_some_and(|k| set(&k))).collect();
            match last {
                Some(last) => {
                    gated += 1;
                    out.push_str(&format!("{BEGIN}{nl}"));
                    if let Some(page) = gating.seen { out.push_str(&tells.lines(page, &name, body, nl)); }
                    out.push_str(&format!("if {g}{nl}"));
                    if let Some(list) = &list {
                        out.push_str(&format!("{ADDED}{nl}run = {list}{nl}endif{nl}{END}{nl}{ADDED}{nl}[{list}]{nl}"));
                        for &j in &rest { out.push_str(body[j]); }
                        continue;
                    }
                    for &j in rest.iter().filter(|&&j| j <= last) { out.push_str(&with_nl(&line(j))); }
                    out.push_str(&format!("endif{nl}{END}{nl}"));
                    for &j in rest.iter().filter(|&&j| j > last) { out.push_str(&line(j)); }
                }
                None => for &j in &rest { out.push_str(&line(j)); },
            }
            continue;
        }
        if h.is_some() && name.starts_with("key") {
            gated += 1;
            match body.iter().position(|l| line_key(l).as_deref() == Some("condition")) {
                Some(c) => {
                    for (j, l) in body.iter().enumerate() {
                        if j == c {
                            let old = bare(l);
                            let value = old.split_once('=').map(|(_, v)| v.trim()).unwrap_or_default();
                            out.push_str(&format!("{WAS}{}{nl}condition = ({value}) && {kg}{}", old, if ending(l).is_empty() { nl } else { ending(l) }));
                        } else { out.push_str(l); }
                    }
                }
                None => {
                    out.push_str(&format!("{WAS}-{nl}condition = {kg}{nl}"));
                    for l in body { out.push_str(l); }
                }
            }
            continue;
        }
        for l in body { out.push_str(l); }
    }
    Ok((gated > 0).then_some(out))
}

/// Reasons a mod can't be switched live, before touching anything.
fn refuse(m: &ModEntry, inis: &[(PathBuf, String, String)]) -> Option<String> {
    if m.rel_path.to_ascii_lowercase().contains("_managed_") || inis.iter().any(|(_, _, t)| t.contains("modmanageragl")) {
        return Some("No Reload Mod Manager manages it. Move your mods out of it first (Settings, Mods)".into());
    }
    m.library.clone().or_else(|| inis.iter().find_map(|(_, _, t)| library_namespace(t))).map(|_| "It's a library other mods use, so it has to stay on".into())
}

/// The namespaces (in small letters) an ini declares.
fn namespaces(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines().filter(|l| line_key(l).as_deref() == Some("namespace")).map(|l| value(l).to_ascii_lowercase()).filter(|v| !v.is_empty())
}

/// The namespace (in small letters) of an ini that is a library for other mods, whoever uses it.
fn library_namespace(text: &str) -> Option<String> {
    const CORES: [&str; 6] = ["gimi", "srmi", "wwmi", "zzmi", "efmi", "himi"];
    namespaces(text).find(|v| crate::ini::known_library(v) || CORES.iter().any(|c| v == c || v.starts_with(&format!("{c}\\"))))
}

/// A library that mods which are on in a profile use (`on`), or ones that switch in game: their folders are on in every profile. It
/// stays on with them whatever the profile's list says: turning it off would break them, and going off and on again cost a reload at
/// every switch between a profile from before it came and one from after.
pub(crate) fn stays_for(db: &Db, game: &str, m: &ModEntry, on: impl Fn(&str) -> bool) -> bool {
    let Some(names) = library_names(m) else { return false };
    let live = groups_by_mod(db, game);
    let Ok(mods) = crate::library::list(db, game) else { return false };
    mods.iter().any(|o| o.id != m.id && (live.contains_key(&o.id) || on(&o.id)) && uses(o, &names))
}

fn ini_texts(m: &ModEntry) -> impl Iterator<Item = String> {
    crate::ini::mod_inis(Path::new(&m.path)).into_iter().filter_map(|(abs, _)| std::fs::read(abs).ok()).map(|b| to_text(&b))
}

/// What other mods' lines call this library ("\rabbitfx\"), None for a mod that isn't one. A mod for a character never
/// is, so its inis aren't read.
pub(crate) fn library_names(m: &ModEntry) -> Option<Vec<String>> {
    if m.character.is_some() { return None; }
    let names: Vec<String> = ini_texts(m).flat_map(|t| if m.library.is_some() { namespaces(&t).collect() } else { library_namespace(&t).into_iter().collect::<Vec<_>>() }).map(|n| format!("\\{n}\\")).collect();
    (!names.is_empty()).then_some(names)
}

/// A mod's inis call one of these names.
pub(crate) fn uses(m: &ModEntry, names: &[String]) -> bool {
    ini_texts(m).any(|t| { let t = t.to_ascii_lowercase(); names.iter().any(|n| t.contains(n)) })
}

/// Of the mods a profile switch changed, the ones the running game shows right only after a reload, by name: mods that
/// can't switch in game, and skins that came on or got their gates after it loaded.
pub(crate) fn needs_reload(db: &Db, game: &str, changed: &[ModEntry]) -> Vec<String> {
    let live = groups_by_mod(db, game);
    let mut out: Vec<String> = Vec::new();
    for m in changed.iter().filter(|m| m.ini_count > 0) {
        let waits = if live.contains_key(&m.id) { if m.enabled { !shows_in_game(game, &m.id) } else { !hides_in_game(game, &m.id) } } else { true };
        if waits && !out.contains(&m.name) { out.push(m.name.clone()); }
    }
    out
}

struct Edit { abs: PathBuf, rel: String, bytes: Vec<u8> }

/// The buffer sizes a set of mods (one character's skins) needs between them.
fn group_raises<'a>(mods: impl Iterator<Item = &'a ModEntry>) -> HashMap<String, u32> {
    let texts: Vec<String> = mods.flat_map(|m| crate::ini::mod_inis(Path::new(&m.path))).filter_map(|(abs, _)| std::fs::read(abs).ok()).map(|b| to_text(&b)).collect();
    raises(texts.iter().map(String::as_str))
}

/// The new text of each of a mod's inis, gated as `gating` says. `loader`: the loader's own variables (`ini::loader_vars`).
fn plan(game: &str, m: &ModEntry, gating: Gating, raise: &HashMap<String, u32>, loader: &HashSet<String>) -> std::result::Result<Vec<Edit>, String> {
    let dir = Path::new(&m.path);
    let mut inis = Vec::new();
    for (abs, rel) in crate::ini::mod_inis(dir) {
        let bytes = std::fs::read(&abs).map_err(|e| format!("couldn't read {rel}: {e}"))?;
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            return Err(format!("{rel} is saved as UTF-16, which gachamod doesn't edit"));
        }
        inis.push((abs, rel, to_text(&bytes)));
    }
    if let Some(r) = refuse(m, &inis) { return Err(r); }
    // a mod with an ini of textures beside its model: the textures don't say the character is on screen
    let own: Vec<std::borrow::Cow<str>> = inis.iter().map(|(_, _, t)| authors(t)).collect();
    let tells = Tells::of(game, m.character.as_deref().unwrap_or_default(), own.iter().map(|t| &**t));
    let known = flow::known(own.iter().map(|t| &**t), loader);
    drop(own);
    let mut out = Vec::new();
    let mut any = false;
    for ((abs, rel, text), known) in inis.into_iter().zip(&known) {
        let new = wrap_gated(&text, gating, raise, &tells, Some(known)).map_err(|e| format!("in {rel}, {e}"))?;
        if let Some(new) = new {
            any |= new.contains(BEGIN);
            // already gated this way: nothing to write
            if new != text { out.push(Edit { abs, rel, bytes: to_bytes(&new) }); }
        }
    }
    if !any { return Err("it doesn't replace anything gachamod can switch".into()); }
    Ok(out)
}

/// Write a mod's edits after a backup. An error when one couldn't be saved: the files written before it get their
/// old bytes back, each written whole, and the backup goes once nothing is changed. It stays when a file couldn't be
/// put back, since it holds that file's copy.
fn write_edits(db: &Db, game: &str, m: &ModEntry, edits: &[Edit], why: &str) -> std::result::Result<Option<ModBackup>, String> {
    if edits.is_empty() { return Ok(None); }
    let rels: Vec<String> = edits.iter().map(|e| e.rel.clone()).collect();
    let backup = backups::take(db, game, &m.id, Path::new(&m.path), &rels, why).map_err(|e| e.to_string())?;
    let mut done: Vec<(&Path, Vec<u8>)> = Vec::new();
    for e in edits {
        let saved = std::fs::read(&e.abs).map_err(Error::from)
            .and_then(|old| crate::xxmi::write_atomic(&e.abs, &e.bytes).map(|()| old));
        match saved {
            Ok(old) => done.push((e.abs.as_path(), old)),
            Err(err) => {
                let back = done.iter().rev().filter(|(abs, old)| crate::xxmi::write_atomic(abs, old).is_err()).count() == 0;
                if back { let _ = backups::keep_only(db, backup, &[], &[]); }
                return Err(format!("couldn't save the ini: {err}"));
            }
        }
    }
    Ok(Some(ModBackup { mod_id: m.id.clone(), name: m.name.clone(), backup }))
}

/// Take the gates out of a mod's inis, also of a part that was turned off since: on again, a gate nothing opens any more
/// would keep it from showing. Returns the files changed.
///
/// A gate has a section's settings above it, so where the author wrote one of them further down the lines come back in
/// another order. `copies` has the author's own file then, made before the mod first switched in game: when its lines are
/// the ones that are left, its bytes go back.
fn unplan(m: &ModEntry, copies: &Copies) -> Vec<Edit> {
    let mut out = Vec::new();
    for (abs, rel) in crate::ini::mod_inis_off_too(Path::new(&m.path)) {
        let Ok(bytes) = std::fs::read(&abs) else { continue };
        let text = to_text(&bytes);
        if !text.contains("; gachamod:") { continue; }
        let new = unwrap(&text);
        if new == text { continue; }
        let bytes = copies.with_lines_of(&m.id, &rel, &new).unwrap_or_else(|| to_bytes(&new));
        out.push(Edit { abs, rel, bytes });
    }
    out
}

/// An ini without the lines that let its mod switch in game, None when it has none. A mod goes to another PC like this
/// (pack.rs): the number its draws would wait for is set only here, so there it would never show.
pub(crate) fn plain(ini: &[u8]) -> Option<Vec<u8>> {
    let text = to_text(ini);
    if !text.contains("; gachamod:") { return None; }
    let new = unwrap(&text);
    (new != text).then(|| to_bytes(&new))
}

/// The copies gachamod made of some mods' files, the newest first: by mod, each copy's folder and the files in it.
struct Copies(HashMap<String, Vec<(PathBuf, Vec<String>)>>);

impl Copies {
    fn of<'a>(db: &Db, game: &str, mods: impl Iterator<Item = &'a str>) -> Copies {
        let mut by: HashMap<String, Vec<(PathBuf, Vec<String>)>> = mods.map(|m| (m.to_string(), Vec::new())).collect();
        // (they aren't what the job that asks is counting)
        for b in crate::progress::aside(0.0, 0.0, || backups::list(db, Some(game), None)).unwrap_or_default() {
            if let Some(l) = by.get_mut(&b.mod_id) { l.push((backups::folder(db, &b.id), b.files)); }
        }
        Copies(by)
    }

    /// A copy of the file with exactly these lines, in the order it has them.
    fn with_lines_of(&self, mod_id: &str, rel: &str, text: &str) -> Option<Vec<u8>> {
        // (an older version dropped the spaces around a line it had to keep in a comment)
        let sorted = |t: &str| { let mut v: Vec<String> = t.lines().map(|l| l.trim().to_string()).collect(); v.sort_unstable(); v };
        let want = sorted(text);
        self.0.get(mod_id)?.iter().filter(|(_, files)| files.iter().any(|f| f == rel)).find_map(|(dir, _)| {
            let bytes = std::fs::read(dir.join(rel)).ok()?;
            let t = to_text(&bytes);
            (!t.contains("; gachamod:") && sorted(&t) == want).then_some(bytes)
        })
    }
}

// ── live.ini ──

/// Whether gachamod's key presses and hotkeys work with this game. They don't when the game runs as administrator
/// (seen the last time it ran, kept in "<game>.elevated") and gachamod doesn't.
fn reaches(db: &Db, game: &str) -> bool {
    crate::devtools::self_elevated() || db.setting(&format!("{game}.elevated")).ok().flatten().as_deref() != Some("1")
}

/// The game started: remember whether it runs as administrator, and write live.ini again when that changes who holds
/// the menu key (it also depends on whether gachamod runs as administrator, which can differ from the last run).
pub fn note_elevation(db: &Db, game: &str) {
    let pids = crate::launch::game_pids(&crate::launch::processes(), game);
    if pids.is_empty() { return; }
    let now = if pids.iter().any(|p| crate::devtools::elevated(*p)) { "1" } else { "0" };
    let key = format!("{game}.elevated");
    if db.setting(&key).ok().flatten().as_deref() != Some(now) { let _ = db.set_setting(&key, now); }
    // what the game has is what the file said when it started, so it is read before anything is written to it here
    let config = config_loaded(db, game, pids.iter().filter_map(|p| crate::launch::started(*p)).min());
    menu_sync(db, game);
    write_counter(db, game);
    note_loaded_as(db, game, config);
}

/// Who draws the menus' pictures. After an update every one is drawn again, over ten seconds of work, so at a start one
/// background thread does it (src-tauri lib.rs) and a scan or toggle meanwhile, which has the database locked, leaves
/// them to it.
enum Drawer { Anyone, Later, Only(std::thread::ThreadId) }
static DRAWER: std::sync::Mutex<Drawer> = std::sync::Mutex::new(Drawer::Anyone);
fn set_drawer(d: Drawer) { *DRAWER.lock().unwrap_or_else(|e| e.into_inner()) = d; }
/// Nobody draws until `draw_here` or `draw_anywhere`.
pub fn draw_later() { set_drawer(Drawer::Later) }
/// Only this thread draws.
pub fn draw_here() { set_drawer(Drawer::Only(std::thread::current().id())) }
pub fn draw_anywhere() { set_drawer(Drawer::Anyone) }
fn draws_here() -> bool {
    match &*DRAWER.lock().unwrap_or_else(|e| e.into_inner()) {
        Drawer::Anyone => true,
        Drawer::Later => false,
        Drawer::Only(t) => *t == std::thread::current().id(),
    }
}

/// gachamod started: switching in game is on in every game that can unless the player turned it off, and live.ini of
/// every game says who holds the menu key for this run (gachamod may run with other rights than last time), before a
/// game loads it. Every game gets its load counter.
pub fn on_start(db: &Db) {
    for g in crate::games::GAMES.iter().map(|g| g.id).filter(|g| can_switch(g).is_ok() && crate::games::mods_dir(db, g).is_ok()) {
        // (until 2026-12-24 it was off by default outside the checked games: an "off" there is the player's own)
        if !CHECKED.contains(&g) && db.setting(&format!("{g}.liveAll")).ok().flatten().is_some() { continue; }
        if let Err(e) = start_on(db, g) { crate::logs::warn(format!("Couldn't turn on switching skins in game for {g}: {e}")); }
    }
    for g in crate::games::GAMES {
        menu_sync(db, g.id);
        write_counter(db, g.id);
    }
}

// ── what the running game has loaded ──

/// The file beside live.ini that counts the game's loads of mods: at its start and at each reload `$n` goes up by
/// one, and the game saves it in d3dx_user.ini (at its next save, within `settings_auto_save_interval` seconds: one
/// with gachamod's `loader_settings`, 60 as the loaders ship). That is how the app knows a reload happened.
const COUNTER: &str = "loads.ini";
const COUNTER_INI: &str = "; gachamod counts the game's loads of mods here, to know when a change was loaded. Your changes here are replaced.\r\n\
namespace = gachamod\\loads\r\n\r\n[Constants]\r\nglobal persist $n = 0\r\nglobal $fresh = 1\r\n\r\n[Present]\r\nif $fresh == 1\r\n  $fresh = 0\r\n  $n = $n + 1\r\nendif\r\n";

/// Put the load counter in the game's Mods folder (once; the game reads it at its next load).
fn write_counter(db: &Db, game: &str) {
    let Ok(mods) = crate::games::mods_dir(db, game) else { return };
    if !mods.is_dir() { return; }
    let file = mods.join(DIR).join(COUNTER);
    if std::fs::read(&file).ok().as_deref() == Some(COUNTER_INI.as_bytes()) { return; }
    let wrote = std::fs::create_dir_all(mods.join(DIR)).map_err(Error::from).and_then(|()| crate::xxmi::write_atomic(&file, COUNTER_INI.as_bytes()));
    if let Err(e) = wrote { crate::logs::warn(format!("{game}: couldn't write the load counter: {e}")); }
}

/// How many times the game loaded mods, as it last saved. None when the counter isn't in its Mods folder (the app
/// can't tell when it reloads).
pub fn loads(db: &Db, game: &str) -> Option<u32> {
    if !crate::games::mods_dir(db, game).ok()?.join(DIR).join(COUNTER).is_file() { return None; }
    let imp = crate::games::importer_dir(db, game).ok()?;
    let n = crate::ini::user_values(&imp, "gachamod\\loads\\").into_iter().find(|(k, _)| k == "n").and_then(|(_, v)| v.parse::<f64>().ok());
    Some(n.map_or(0, |v| v.max(0.0) as u32))
}

/// What a running game loaded at its start or its last reload (`note_loaded`): the mods whose folders were on, and
/// of those the ones whose gates were written since (`stale`: it draws them as they were, ungated or gated the old way).
/// `config`: what d3dx.ini said then. `hears`: the game answered a question pressed from the menu window, or didn't
/// (`ask_from_menu`); None before the first.
/// `at`: when that load was (ms). `list_seen`: the game saved the number of its lists since, so what it saves is news.
#[derive(Debug, Clone, Default)]
struct InGame { game: String, loaded: HashSet<String>, stale: HashSet<String>, config: Config, hears: Option<bool>, missed: u32, at: u64, list_seen: bool }

/// What matters of a game's d3dx.ini. `every`: how often it saves its values (`save_interval`), None when that isn't
/// known. `quiet`: it takes keys from the menu window (`title_set`).
/// `lists`: the profiles live.ini had then, with what each shows (`menu::listed_profiles`). `options`: those it switches with them.
#[derive(Debug, Clone, Default)]
struct Config { importer: PathBuf, every: Option<u32>, quiet: bool, lists: menu::Lists, options: options::Loaded }

impl PartialEq for Config {
    /// The same way to reach the game.
    fn eq(&self, o: &Config) -> bool { self.importer == o.importer && self.every == o.every && self.quiet == o.quiet }
}

/// d3dx.ini as it is now.
fn config_now(db: &Db, game: &str) -> Config {
    let (lists, options) = crate::games::mods_dir(db, game).ok().and_then(|m| std::fs::read_to_string(m.join(DIR).join("live.ini")).ok())
        .map(|t| (menu::listed_profiles(&t), options::listed(&t))).unwrap_or_default();
    crate::games::importer_dir(db, game).map_or_else(|_| Config::default(), |imp| Config { every: save_interval(&imp), quiet: title_set(&imp), importer: imp, lists, options })
}

/// d3dx.ini as a game that started at `started` read it. A file written after that says nothing about the running game.
fn config_loaded(db: &Db, game: &str, started: Option<std::time::SystemTime>) -> Config {
    let mut now = config_now(db, game);
    let Some(started) = started else { return now };
    let since = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|w| w > started);
    if since(now.importer.join("d3dx.ini")) { (now.every, now.quiet) = (None, false); }
    if crate::games::mods_dir(db, game).is_ok_and(|m| since(m.join(DIR).join("live.ini"))) {
        // live.ini is written at every pick: which lists the game has, it says itself, once it saved in this run
        let said = saved_ms(&now.importer).filter(|at| *at > ms(started)).and_then(|_| list_saved(&now.importer));
        now.options = if said.is_some() { options::said(&now.importer) } else { Default::default() };
        now.lists = said.and_then(|n| kept_list(db, game, n)).unwrap_or_default();
    }
    now
}

fn lists_key(game: &str) -> String { format!("live.{game}.lists") }
/// This many lists are remembered, besides the ones the game may still have.
const KEEP_LISTS: usize = 8;

fn kept_lists(db: &Db, game: &str) -> Vec<menu::Lists> { db.setting_json(&lists_key(game)).ok().flatten().unwrap_or_default() }
/// The lists with this number. None for one gachamod doesn't have any more: then the game's lists are unknown.
fn kept_list(db: &Db, game: &str, number: u32) -> Option<menu::Lists> { kept_lists(db, game).into_iter().find(|l| l.number == number && number != 0) }

/// The number of the lists the game had when it saved last.
fn list_saved(importer: &Path) -> Option<u32> { crate::ini::user_value(importer, menu::LIST)?.parse::<f64>().ok().map(|v| v.round() as u32).filter(|n| *n > 0) }

/// live.ini's lists get their number: the one they had before when they are the same as then, else a new one that none of
/// the remembered has. A drawn one, not a count: after a reinstall the game may still have a number saved from before, and
/// that must not name other lists.
fn number_lists(db: &Db, game: &str, text: String) -> String {
    let of = menu::listed_profiles(&text).of;
    if of.is_empty() { return text; }
    let mut kept = kept_lists(db, game);
    let list = match kept.iter().position(|l| l.of == of) {
        Some(i) => kept.remove(i),
        None => loop {
            let number = u32::from_str_radix(&crate::library::new_id().replace('-', "")[..6], 16).unwrap_or(1).max(1);
            let new = menu::Lists { number, of: of.clone() };
            if kept.iter().all(|l| l.number != number && l.group() != new.group()) { break new; }
        },
    };
    let number = list.number;
    kept.insert(0, list);
    let in_use = [crate::games::importer_dir(db, game).ok().and_then(|i| list_saved(&i)), in_game_now(|l| l.iter().find(|s| s.game == game).map(|s| s.config.lists.number))];
    let mut i = 0;
    kept.retain(|l| { i += 1; i <= KEEP_LISTS || in_use.contains(&Some(l.number)) });
    let _ = db.set_setting_json(&lists_key(game), &kept);
    menu::numbered(&text, number)
}

/// The game saved: the lists it says it has are the ones it has, also after a reload gachamod didn't see. After one it did
/// see the first saves can still have the number from before.
fn note_list(db: &Db, game: &str) {
    let Some(imp) = crate::games::importer_dir(db, game).ok() else { return };
    let (Some(number), Some(at)) = (list_saved(&imp), saved_ms(&imp)) else { return };
    let other = in_game_now(|l| {
        let s = l.iter_mut().find(|s| s.game == game)?;
        if s.config.lists.number == number { s.list_seen = true; return None; }
        // it had time to save the number of the load that was seen. Lists nobody knew: anything it says is news
        let late = at > s.at + 1000 * (s.config.every.unwrap_or(60) as u64 + 10);
        (s.list_seen || late || s.config.lists.of.is_empty()).then_some(())
    });
    if other.is_none() { return; }
    let lists = kept_list(db, game, number).unwrap_or_default();
    in_game_now(|l| if let Some(s) = l.iter_mut().find(|s| s.game == game) { (s.config.lists, s.list_seen) = (lists, true); });
}

// A game the app didn't see start has no entry, and every mod counts as loaded as it is.
shared_list!(in_game_now, InGame);

/// The game reloaded: what is on now is what it has, d3dx.ini included.
pub fn note_loaded(db: &Db, game: &str) { note_loaded_as(db, game, config_now(db, game)); }

fn note_loaded_as(db: &Db, game: &str, config: Config) {
    // what a game without a reload key has is in `paks.rs` (`SwitcherStatus::out`)
    if crate::games::def(game).is_some_and(|g| g.paks()) { return; }
    let loaded: HashSet<String> = crate::library::list(db, game).unwrap_or_default().into_iter().filter(|m| m.loaded()).map(|m| m.id).collect();
    // a load forgets the app's last question (`$till`), so its answer says nothing any more
    asked_at(|l| l.retain(|(g, ..)| g != game));
    in_game_now(|l| {
        // the same settings as before: what is known about its hearing stays
        let hears = l.iter().find(|s| s.game == game && s.config == config).and_then(|s| s.hears);
        l.retain(|s| s.game != game);
        l.push(InGame { game: game.to_string(), loaded, stale: HashSet::new(), config, hears, missed: 0, at: ms(std::time::SystemTime::now()), list_seen: false });
    });
}

/// Seconds between the loader's saves of a changed value, as d3dx.ini has it now. None when it never saves by itself.
fn save_interval(importer: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(importer.join("d3dx.ini")).ok()?;
    // the loader's own default where the line is missing
    crate::gamecheck::d3dx_value(&text, "settings_auto_save_interval").map_or(Some(60), |v| v.parse::<u32>().ok())
}

/// Who is on screen counts as known when the game saves at least this often. A value older than that is history: the
/// player may have swapped characters since.
const SURE_SECS: u32 = 5;

/// The running game saves often enough to tell who is on screen now. A change of the interval counts from the game's
/// next load.
fn saves_in_time(game: &str, importer: &Path) -> bool {
    in_game_now(|l| l.iter().find(|s| s.game == game).map(|s| s.config.every)).unwrap_or_else(|| save_interval(importer)).is_some_and(|s| s <= SURE_SECS)
}

/// Of these mods, the ones the running game doesn't have as they are now: they came, their folder came on or their gates
/// were written after its last load. None of them while it is closed, or when gachamod doesn't know what it loaded.
fn not_loaded<'a>(game: &str, ids: impl Iterator<Item = &'a str>) -> HashSet<String> {
    if !crate::launch::running(game) { return HashSet::new(); }
    in_game_now(|l| l.iter().find(|s| s.game == game).map_or_else(HashSet::new, |s| ids.filter(|id| !s.loaded.contains(*id) || s.stale.contains(*id)).map(String::from).collect()))
}

/// A pick of this mod shows in the running game now. False for one it doesn't have (`not_loaded`): that shows after the
/// game reloads.
fn shows_in_game(game: &str, id: &str) -> bool { not_loaded(game, std::iter::once(id)).is_empty() }

/// Mods that are off here but that the running game still draws: it loaded them, and nothing in what it loaded can hide
/// them (a plain mod, or one whose gates were written after). They go at its next load.
fn still_drawn(game: &str, live: &HashSet<&str>, mods: &[ModEntry]) -> Vec<String> {
    if !crate::launch::running(game) { return Vec::new(); }
    in_game_now(|l| l.iter().find(|s| s.game == game).map_or_else(Vec::new, |s| mods.iter()
        .filter(|m| !m.enabled && m.ini_count > 0 && s.loaded.contains(&m.id) && (!live.contains(m.id.as_str()) || s.stale.contains(&m.id)))
        .map(|m| m.id.clone()).collect()))
}

/// `hash` is known as a part of this character's model (`library::bodies`: not a body, then).
pub(crate) fn knows_part(game: &str, character: &str, hash: &str) -> bool { who::table(game).owns(character, hash) }

/// `hash` is a part of a character's body: while the game draws it, that character is there (`keys::draw_sections`).
pub(crate) fn watches(game: &str, hash: &str) -> bool { who::table(game).watches(hash) }

/// The game draws `hash` without any one character too.
pub(crate) fn says_nothing(game: &str, hash: &str) -> bool { who::table(game).says_nothing(hash) }

/// The mods that are on or off here and weren't when the running game last loaded, or whose gates were written since, by
/// name; and whether one that it loaded is gone. None when gachamod doesn't know what it loaded.
pub(crate) fn waits_for_load(db: &Db, game: &str) -> Option<(Vec<String>, bool)> {
    let mods = crate::library::list(db, game).ok()?;
    in_game_now(|l| {
        let s = l.iter().find(|s| s.game == game)?;
        let names = mods.iter().filter(|m| m.ini_count > 0 && (m.loaded() != s.loaded.contains(&m.id) || m.loaded() && s.stale.contains(&m.id))).map(|m| m.name.clone()).collect();
        Some((names, s.loaded.iter().any(|id| !mods.iter().any(|m| m.id == *id))))
    })
}

/// `still_drawn` for the key lists: a mod the game still draws counts as showing there.
pub(crate) fn still_on(db: &Db, game: &str, mods: &[ModEntry]) -> HashSet<String> {
    let groups = groups_by_mod(db, game);
    still_drawn(game, &groups.keys().map(String::as_str).collect(), mods).into_iter().collect()
}

/// Picking none of this mod's group hides it in the running game now. False for a mod the game loaded before its
/// gates were written: it draws it regardless until the game reloads. A mod the game never loaded hides as it is.
fn hides_in_game(game: &str, id: &str) -> bool {
    !crate::launch::running(game) || in_game_now(|l| l.iter().find(|s| s.game == game).is_none_or(|s| !s.stale.contains(id)))
}

/// The running game doesn't have these mods as they are now (their gates were just written).
fn not_in_game(game: &str, ids: &[String]) {
    if ids.is_empty() || !crate::launch::running(game) { return; }
    in_game_now(|l| if let Some(s) = l.iter_mut().find(|s| s.game == game) {
        for id in ids { if s.loaded.contains(id) { s.stale.insert(id.clone()); } }
    });
}

/// Once per game, the first time this version starts: switching in game goes on, also where it was off. It is on by
/// default, and the one release that took live characters apart (0.1.1-beta.3) turned it off without asking. After
/// this only the player's switch turns it off.
fn start_on(db: &Db, game: &str) -> Result<()> {
    let done = format!("{game}.liveAllSet");
    if db.setting(&done)?.is_some() { return Ok(()); }
    if !all_on(db, game) {
        let c = set_all(db, game, true)?;
        if !c.changed.is_empty() { crate::logs::info(format!("{game}: {} mods switch in game again", c.changed.len())); }
        for r in &c.replaced { crate::logs::info(format!("{game}: {} is on standby, {} changes the same parts", r.name, r.by)); }
    }
    db.set_setting(&done, "1")?;
    Ok(())
}

/// Before a scan of a game that was set up after gachamod started: its mods switch in game from the first one on, as in the others.
pub fn on_by_default(db: &Db, game: &str) {
    let [done, all] = ["liveAllSet", "liveAll"].map(|k| format!("{game}.{k}"));
    if can_switch(game).is_err() || [&done, &all].iter().any(|k| db.setting(k).ok().flatten().is_some()) { return; }
    for k in [all, done] { let _ = db.set_setting(&k, "1"); }
}

/// The groups in the order the menu lists them: by character name. Groups of one mod (`solo`) have no page.
fn by_name(store: &Store) -> Vec<&GroupRec> {
    let mut v: Vec<&GroupRec> = store.groups.iter().filter(|g| !g.solo).collect();
    v.sort_by(|a, b| a.character.to_lowercase().cmp(&b.character.to_lowercase()).then(a.n.cmp(&b.n)));
    v
}

/// `key_list`: the key list the game draws, when it is on and a live skin has keys to show. `profiles`: the drawn
/// menu's Profiles page (`drawn_profiles`), there with two or more.
fn live_ini(store: &Store, set: &MenuSettings, lay: &menu::Layout, reach: bool, key_list: Option<&menu::KeyListIni>, profiles: &[menu::IniProfile], looks: &[who::Look], opts: &options::Plan) -> String {
    let nl = "\r\n";
    let watch: Vec<menu::Watch> = looks.iter().filter(|l| !l.hashes.is_empty())
        .map(|l| menu::Watch { page: page_of(store, &l.name), n: l.n, name: &l.name, hashes: &l.hashes, counts: &l.counts }).collect();
    let on = set.style != "off";
    let key_list = key_list.filter(|k| on && !k.sheets.is_empty());
    let pages: Vec<menu::IniPage> = by_name(store).into_iter().map(|g| menu::IniPage { n: g.n, slots: g.slots.iter().map(|s| s.slot).collect() }).collect();
    let mut s = String::new();
    s.push_str(&format!("; gachamod writes this file to switch skins in game without a reload. Your changes here are replaced.{nl}"));
    s.push_str(&format!("namespace = gachamod\\live{nl}{nl}[Constants]{nl}"));
    for g in &store.groups { s.push_str(&format!("global persist $g{} = {}{nl}", g.n, g.active)); }
    s.push_str(&format!("global persist $asked = 0{nl}"));
    for i in 0..BITS { s.push_str(&format!("global $c{i} = 0{nl}")); }
    s.push_str(&format!("global $cv = 0{nl}"));
    let constants = menu::constants(&pages, on, key_list.is_some(), profiles);
    s.push_str(&if on && set.style != "game" { menu::closed_at_load(&constants) } else { constants });
    s.push_str(&menu::watch_constants(&watch));
    s.push_str(&opts.constants(!(on && menu::has_profiles(profiles))));
    s.push_str(&format!("{nl}; how the app talks to the game: while it holds Clear, the keys F13 to F22 it holds are the bits of a number,{nl}"));
    s.push_str(&format!("; a tap of F23 keeps that number as the group, and a tap of F24 shows that slot of the group{nl}"));
    for i in 0..BITS {
        s.push_str(&format!("[KeyGachamodBit{i}]{nl}key = VK_CLEAR VK_F{}{nl}type = hold{nl}$c{i} = 1{nl}{nl}", 13 + i));
    }
    // a message that was cut short (the player clicked elsewhere) leaves no group behind for the next one
    s.push_str(&format!("[KeyGachamodHold]{nl}key = VK_CLEAR{nl}type = hold{nl}$chold = 1{nl}{nl}"));
    let sum: Vec<String> = (0..BITS).map(|i| if i == 0 { "$c0".to_string() } else { format!("$c{i} * {}", 1u32 << i) }).collect();
    s.push_str(&format!("[CommandListGachamodNumber]{nl}$cv = {}{nl}{nl}", sum.join(" + ")));
    s.push_str(&format!("[KeyGachamodGroup]{nl}key = VK_CLEAR VK_F23{nl}run = CommandListGachamodGroup{nl}{nl}"));
    s.push_str(&format!("[CommandListGachamodGroup]{nl}run = CommandListGachamodNumber{nl}$cg = $cv{nl}{nl}"));
    s.push_str(&format!("[KeyGachamodPick]{nl}key = VK_CLEAR VK_F24{nl}run = CommandListGachamodPick{nl}{nl}"));
    s.push_str(&format!("[CommandListGachamodPick]{nl}run = CommandListGachamodNumber{nl}"));
    for g in &store.groups {
        s.push_str(&format!("if $cg == {}{nl}  $g{} = $cv{nl}endif{nl}", g.n, g.n));
    }

    s.push_str(&format!("; with no group, {} asks who is on screen for the next {} seconds{nl}", menu::TELL, menu::TELL_SECS));
    s.push_str(&format!("if $cg == 0 && $cv == {}{nl}  $told = $told + 1{nl}  $till = time + {}{nl}endif{nl}", menu::TELL, menu::TELL_SECS));
    let drawn = on && menu::has_profiles(profiles);
    if drawn || opts.swaps() {
        s.push_str(&format!("; group {} marks the profile in use{nl}", menu::PROFILE_MARK));
        s.push_str(&format!("if $cg == {}{nl}  $prof = $cv{nl}endif{nl}", menu::PROFILE_MARK));
    }
    if drawn { s.push_str(&menu::whole_profile(menu::PROFILE_ALL)); }

    s.push_str(&format!("$cg = 0{nl}"));
    // the game binds the key itself when it always draws the menu, and when the app's own key can't work with this
    // game: otherwise the app holds the key and decides
    let direct = set.style == "game" || !reach;
    let keys = on.then(|| {
        let mut open = Vec::new();
        if direct {
            open.push(crate::hotkeys::migoto_form(&set.key));
            open.extend(set.binds_of("open"));
        }
        // whatever opened the menu, Esc and its own key close it
        let mut close = set.binds_of("close");
        if !set.binds.values().flatten().any(|b| b.eq_ignore_ascii_case(ESC)) { close.push(ESC.into()); }
        if !direct { close.push(crate::hotkeys::migoto_form(&set.key)); }
        menu::Keys { open, up: set.binds_of("up"), down: set.binds_of("down"), show: set.binds_of("show"), back: set.binds_of("back"), close, hints: hint_keys(set) }
    });
    let mut menu = menu::sections(&pages, lay, keys.as_ref(), key_list, profiles);
    menu.push_str(&menu::watch_sections(&watch));
    s.push_str(&opts.section());
    let every_frame = |menu: &mut String, list: &str| {
        let run = format!("run = {list}{nl}");
        match menu.find(&format!("[Present]{nl}")) {
            Some(at) => menu.insert_str(at + "[Present]".len() + nl.len(), &run),
            None => menu.push_str(&format!("{nl}[Present]{nl}{run}")),
        }
    };
    every_frame(&mut menu, "CommandListGachamodOptions");
    let waiting: Vec<&GroupRec> = store.groups.iter().filter(|g| store.waiting.contains(&g.n)).collect();
    if !waiting.is_empty() {
        // a saved value wins over the defaults above at a load, so picks the app couldn't key in are asked for here:
        // taken once, on the first frame after the load, and never again for the same number
        s.push_str(&format!("{nl}; picks gachamod couldn't key in while the game ran, taken at the next load{nl}"));
        s.push_str(&format!("[CommandListGachamodAsked]{nl}if $asked != {}{nl}", store.ask));
        for g in waiting { s.push_str(&format!("  $g{} = {}{nl}", g.n, g.active)); }
        s.push_str(&format!("  $asked = {}{nl}endif{nl}", store.ask));
        every_frame(&mut menu, "CommandListGachamodAsked");
    }
    s.push_str(&menu);
    s
}

#[cfg(windows)]
fn screen_height() -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CYSCREEN};
    // SAFETY: a plain query.
    (unsafe { GetSystemMetrics(SM_CYSCREEN) }).max(0) as u32
}
#[cfg(not(windows))]
fn screen_height() -> u32 { 1080 }

/// Write live.ini and the menu's pictures. True when live.ini changed (the game has to reload to see it). A picture
/// drawn again (a new thumbnail, a renamed mod) doesn't count: it is only a look, and goes in with the next reload
/// rather than asking for one of its own.
fn write_live_ini(db: &Db, game: &str, store: &Store) -> Result<bool> {
    let dir = crate::games::mods_dir(db, game)?.join(DIR);
    let file = dir.join("live.ini");
    if store.groups.is_empty() {
        draw::forget(&dir);
        menu::clear(&dir);
        let had = std::fs::remove_file(&file).is_ok();
        let _ = std::fs::remove_dir(&dir);
        return Ok(had);
    }
    std::fs::create_dir_all(&dir)?;
    let mut set = menu_settings(db, game);
    // where the drawn menu is a tester option and they are off, only the window over the game opens; with no
    // character live (only mods of their own) there is no menu to draw
    if !allowed(db, game) || by_name(store).is_empty() { set.style = "off".into(); }
    let mut lay = menu::Layout::for_game(screen_height(), game);
    lay.words = menu::Words::saved(db);
    lay.ps = db.setting("menu.pad")?.as_deref() == Some("ps");
    let reach = reaches(db, game);
    let sheets = if set.style == "off" { Vec::new() } else { key_sheets(db, game, store) };
    let key_list = (!sheets.is_empty()).then(|| {
        let ks = crate::keylist::settings(db, game);
        let kl = menu::KeyLayout::of(&lay);
        menu::KeyListIni {
            sheets: sheets.iter().map(|s| menu::IniSheet { n: s.n, slot: s.slot, h: kl.sheet_h(s.rows.len()) }).collect(),
            // the game binds the key when it always draws the list, or when the app's own key can't reach it
            key: (ks.style == "game" || !reach).then(|| crate::hotkeys::migoto_form(&ks.key)),
            menu: set.binds_of("keys"),
        }
    });
    let lines = profile_lines(db, game);
    let opts = options::plan(db, game, store, &lines);
    let profiles = if set.style == "off" { Vec::new() } else { lines };
    let drawn = drawn_profiles(db, store, &profiles);
    opts.write(&dir)?;
    let text = number_lists(db, game, live_ini(store, &set, &lay, reach, key_list.as_ref(), &drawn, &who::table(game).looks, &opts));
    let mut changed = false;
    let old = std::fs::read(&file).ok();
    if old.as_deref() != Some(text.as_bytes()) {
        crate::xxmi::write_atomic(&file, text.as_bytes())?;
        // the picks' defaults only count when the game has none saved (a new group asks for its pick), so a change
        // to them alone (a pick read back from the game) needs no reload; nor does what follows the profiles
        let drawn = set.style == "game" || !reach;
        let rest = |t: &str| options::steady(&menu::steady(t, drawn)).lines().filter(|l| !l.starts_with("global persist $g")).collect::<Vec<_>>().join("\n");
        changed = old.is_none_or(|o| rest(&String::from_utf8_lossy(&o)) != rest(&text));
    }
    if set.style == "off" {
        draw::forget(&dir);
        menu::clear(&dir);
        return Ok(changed);
    }
    if !draws_here() { return Ok(changed); }
    let key = crate::keylist::settings(db, game).key;
    let mods = crate::library::list(db, game).unwrap_or_default();
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let pages: Vec<menu::Page> = by_name(store).into_iter().map(|g| menu::Page {
        n: g.n, character: g.character.clone(),
        rows: g.slots.iter().map(|s| {
            let m = by_id.get(s.mod_id.as_str());
            menu::Row { name: m.map_or_else(|| lay.words.gone.clone(), |m| m.name.clone()), preview: m.and_then(|m| m.thumb.clone().or(m.preview.clone())) }
        }).collect(),
    }).collect();
    let rows: Vec<menu::ProfileRow> = profiles.iter()
        .map(|p| menu::ProfileRow { name: p.name.clone(), picture: profile_picture(p.icon.as_deref(), &pages), color: p.color.clone() }).collect();
    draw::soon(draw::Job { dir, sheets, key, pages, profiles: rows, lay, hints: hint_keys(&set) });
    Ok(changed)
}

/// The menu's pictures are drawn on a thread of their own, after live.ini is written and with the database free: after
/// an update every one is made again, which took 10 s with a big library, and all that time every page waited for the
/// database. A game's newest job takes the place of one that hasn't started. The watcher doesn't reload a game
/// meanwhile (`busy`), so it never loads half of them. A picture that can't be drawn is only missing: nothing fails.
pub(crate) mod draw {
    use super::menu;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    pub struct Job {
        pub dir: PathBuf, pub sheets: Vec<menu::Sheet>, pub key: String, pub pages: Vec<menu::Page>, pub profiles: Vec<menu::ProfileRow>,
        pub lay: menu::Layout, pub hints: menu::HintKeys,
    }

    impl Job {
        fn run(self) {
            let _ = menu::write_key_assets(&self.dir, &self.sheets, &self.lay, &self.key);
            let _ = menu::write_assets(&self.dir, &self.pages, &self.profiles, &self.lay, &self.hints);
        }
    }

    /// What waits, and whether the thread is there and drawing.
    static WAITING: Mutex<(Vec<Job>, bool)> = Mutex::new((Vec::new(), false));

    pub fn soon(job: Job) {
        // tests look at the files right after
        if cfg!(test) { job.run(); return; }
        let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        w.0.retain(|j| j.dir != job.dir);
        w.0.push(job);
        if w.1 { return; }
        w.1 = std::thread::Builder::new().name("gachamod-menus".into()).spawn(all).is_ok();
    }

    fn all() {
        // the player's game and the app's own pages go first
        crate::previews::lower_priority();
        loop {
            let next = {
                let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
                if w.0.is_empty() { w.1 = false; return; }
                w.0.remove(0)
            };
            // one bad picture must not end the drawing for good
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| next.run()));
        }
    }

    /// The game has no drawn menu any more.
    pub fn forget(dir: &Path) { WAITING.lock().unwrap_or_else(|e| e.into_inner()).0.retain(|j| j.dir != dir); }

    /// Pictures are being drawn, or wait for it.
    pub fn busy() -> bool { let w = WAITING.lock().unwrap_or_else(|e| e.into_inner()); w.1 || !w.0.is_empty() }
}

/// The menu's pictures aren't all there yet: a game that loads now would show old ones.
pub fn drawing() -> bool { draw::busy() }

// ── the drawn menu's Profiles page ──

/// A profile as the drawn Profiles page needs it.
struct ProfileLine { id: i64, name: String, icon: Option<String>, color: Option<String>, active: bool }

/// The game's profiles in the order the app lists them (profiles.rs `list`), read without making a "Default" one.
fn profile_lines(db: &Db, game: &str) -> Vec<ProfileLine> {
    let Ok(mut st) = db.conn.prepare("SELECT id, name, icon, color, active FROM profiles WHERE game = ?1 ORDER BY sort IS NULL, sort, created_at, id") else { return Vec::new() };
    let out = st.query_map([game], |r| Ok(ProfileLine { id: r.get(0)?, name: r.get(1)?, icon: r.get(2)?, color: r.get(3)?, active: r.get::<_, i64>(4)? != 0 }))
        .map(|rows| rows.flatten().collect()).unwrap_or_default();
    out
}

/// The profile in use (0 while the game has none), read without making one.
fn profile_in_use(db: &Db, game: &str) -> i64 {
    db.conn.query_row("SELECT id FROM profiles WHERE game = ?1 AND active = 1 ORDER BY id LIMIT 1", [game], |r| r.get(0)).unwrap_or(0)
}

/// The mods a profile has on.
fn profile_on(db: &Db, id: i64) -> HashSet<String> {
    let Ok(mut st) = db.conn.prepare("SELECT mod_id FROM profile_mods WHERE profile_id = ?1 AND enabled = 1") else { return HashSet::new() };
    let out = st.query_map([id], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default();
    out
}

/// The Profiles page as live.ini has it: each profile with what it shows of every live group. The one in use shows what
/// the app shows now; another shows the skin of the group it has on (the last one, when it has more) or none. Empty
/// with fewer than two profiles: there is no page then.
fn drawn_profiles(db: &Db, store: &Store, lines: &[ProfileLine]) -> Vec<menu::IniProfile> {
    if lines.len() < 2 { return Vec::new(); }
    lines.iter().map(|p| {
        let on = if p.active { HashSet::new() } else { profile_on(db, p.id) };
        let picks = store.groups.iter().map(|g| {
            let slot = if p.active { g.active } else { g.slots.iter().rev().find(|s| on.contains(&s.mod_id)).map_or(0, |s| s.slot) };
            (g.n, slot)
        }).collect();
        menu::IniProfile { id: p.id, active: p.active, picks }
    }).collect()
}

/// The picture the drawn Profiles page shows for a profile: its own (a file on this PC; one on another PC is never
/// read, as that makes Windows sign in to it), or for a character's icon one of that character's skins.
fn profile_picture(icon: Option<&str>, pages: &[menu::Page]) -> Option<String> {
    let icon = icon?.trim();
    if let Some(path) = icon.strip_prefix("img:") {
        let b = path.as_bytes();
        let slash = |c: u8| c == b'\\' || c == b'/';
        // \\?\C:\ is a long local path, \\host\share and \\?\UNC\host are another PC
        let local_long = b.len() > 5 && matches!(b[2], b'?' | b'.') && slash(b[3]) && b[4].is_ascii_alphabetic() && b[5] == b':';
        let network = b.len() > 1 && slash(b[0]) && slash(b[1]) && !local_long;
        return (!network && Path::new(path).is_file()).then(|| path.to_string());
    }
    let name = icon.strip_prefix("char:")?;
    pages.iter().find(|p| p.character.eq_ignore_ascii_case(name.trim())).and_then(|p| p.rows.iter().find_map(|r| r.preview.clone()))
}

/// The saved value the drawn Profiles page counts its picks in (`$pn`; the profile picked last is `$pp`).
const PROFILE_COUNT: &str = "gachamod\\live\\pn";

/// A profile switch (profiles.rs `activate`, from any of the app's ways to switch): the drawn Profiles page marks it.
pub(crate) fn profile_switched(db: &Db, game: &str) {
    let mut store = load(db, game);
    if store.groups.is_empty() { return; }
    let running = crate::launch::running(game);
    store.switched = if running { ms(std::time::SystemTime::now()) } else { 0 };
    let _ = save(db, game, &store);
    sync_profile_mark(db, game, &mut store, running);
}

/// The profile in use changed in the app (its Profiles page, a hotkey, a deleted profile): the drawn Profiles page
/// marks the new one. live.ini has it for the game's next load, and a running game gets it by keys
/// (`menu::PROFILE_MARK`) where the page can show.
fn sync_profile_mark(db: &Db, game: &str, store: &mut Store, running: bool) {
    let now = profile_in_use(db, game);
    // in the middle of a switch its skins are still to come, and the end of it does this (`profile_switched`)
    if now == store.prof || crate::profiles::applying() { return; }
    store.prof = now;
    // saved first: live.ini's pictures read the library, which comes back here
    if save(db, game, store).is_err() { return; }
    let _ = write_live_ini(db, game, store);
    // (also where the game draws no menu: it switches the options by it)
    if running && !store.groups.is_empty() { queue_mark(game, now); }
}

/// The running game marks this profile on its Profiles page (a number under 1024 is all the keys can carry).
fn queue_mark(game: &str, profile: i64) {
    if profile > 0 && profile < 1 << BITS { queue_send(game, menu::PROFILE_MARK, profile as u32); }
}

/// A profile picked on the drawn Profiles page: the game counts the picks in `$pn` and keeps the profile in `$pp`,
/// both saved. A count the app hasn't acted on switches to that profile once, the way the app's Profiles page does.
/// The game already shows that profile's live skins (live.ini set them with the pick), so of the taps the switch
/// queues only those for skins it shows wrong stay. When the app can't switch, the game gets back the mark and the
/// skins of the profile still in use. True when it switched.
fn profile_from_game(db: &Db, game: &str, store: &Store) -> bool {
    let Ok(imp) = crate::games::importer_dir(db, game) else { return false };
    let saved: HashMap<String, f64> = crate::ini::user_values(&imp, "gachamod\\live\\").into_iter()
        .filter_map(|(k, v)| Some((k, v.parse::<f64>().ok()?))).collect();
    let count = saved.get("pn").map_or(0, |v| v.max(0.0).round() as u32);
    if count == store.prof_asked { return false; }
    let mut s = load(db, game);
    s.prof_asked = count;
    if save(db, game, &s).is_err() || count == 0 { return false; }
    let Some(id) = saved.get("pp").map(|v| v.round() as i64) else { return false };
    if !crate::profiles::get(db, id).is_ok_and(|p| p.game == game && !p.active) { return false; }
    // what the game shows now: that profile's skins as live.ini had them, and any pick made since
    let shown: HashMap<u32, u32> = store.groups.iter().filter_map(|g| saved.get(&format!("g{}", g.n)).map(|v| (g.n, v.max(0.0).round() as u32))).collect();
    // the save holds that profile's skins: read back before the switch, they'd go into the profile being left
    note_sent(game);
    if let Err(e) = crate::progress::aside(0.0, 0.0, || crate::profiles::activate(db, id)) {
        crate::logs::warn(format!("{game}: couldn't switch to the profile picked in the menu the game draws: {e}"));
        // until these are keyed in, `load_synced` doesn't read the other profile's skins back into this one
        queue_mark(game, profile_in_use(db, game));
        for g in &load(db, game).groups {
            if shown.get(&g.n).is_some_and(|s| *s != g.active) { queue_send(game, g.n, g.active); }
        }
        return false;
    }
    crate::logs::info(format!("{game}: switched to profile {id} from the menu the game draws"));
    let now = load(db, game);
    sends(|q| q.retain(|(g, n, slot)| g != game || (*n != menu::PROFILE_MARK && shown.get(n) != Some(slot))));
    for g in &now.groups {
        let queued = sends(|q| q.iter().any(|(gm, n, _)| gm == game && *n == g.n));
        if !queued && shown.get(&g.n).is_some_and(|s| *s != g.active) { queue_send(game, g.n, g.active); }
    }
    true
}

/// The key list's sheets: each live skin the key list shows, with its keys, in the menu's order.
fn key_sheets(db: &Db, game: &str, store: &Store) -> Vec<menu::Sheet> {
    let ids: Vec<&str> = store.groups.iter().flat_map(|g| g.slots.iter().map(|s| s.mod_id.as_str())).collect();
    let mut listed = crate::keylist::listed_rows(db, game, &ids);
    if listed.is_empty() { return Vec::new(); }
    let mut out = Vec::new();
    for g in by_name(store) {
        for s in &g.slots {
            if let Some((name, rows)) = listed.remove(&s.mod_id) { out.push(menu::Sheet { n: g.n, slot: s.slot, name, rows }); }
        }
    }
    out
}

pub fn menu_settings(db: &Db, game: &str) -> MenuSettings {
    let get = |k: &str| db.setting(&format!("{game}.{k}")).ok().flatten();
    // "off" was a third choice once; the panel's one switch turns the menu off now, with everything else. "game" kept
    // after tester options went off reads as the window over the game, so the key still opens a menu
    let drawn = get("liveMenu").as_deref() == Some("game") && allowed(db, game);
    let style = if drawn { "game" } else { "window" };
    let key = get("liveMenuKey").and_then(|k| crate::hotkeys::normalize_menu(&k).ok()).unwrap_or_else(|| MENU_KEY.into());
    // only the things whose keys the player changed are saved; the rest have the keys a menu starts with
    let saved: BTreeMap<String, Vec<String>> = get("liveMenuBinds").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    let binds = MENU_BINDS.iter().map(|(a, keys, _)| (a.to_string(), match saved.get(*a) {
        Some(own) => own.iter().filter_map(|b| crate::keys::clean_binding(b).ok()).collect(),
        None => keys.iter().map(|k| k.to_string()).collect(),
    })).collect();
    MenuSettings { style: style.into(), key, pad: get("liveMenuPad").as_deref() != Some("0"), binds }
}

/// Change how the menu opens. The game reloads once to pick it up.
pub fn set_menu(db: &Db, game: &str, set: &MenuSettings) -> Result<MenuSettings> {
    if !["window", "game"].contains(&set.style.as_str()) { return Err(Error::Invalid("Pick Over the game or Inside the game".into())); }
    if set.style == "game" && menu_settings(db, game).style != "game" { drawn_menu_allowed(db, game)?; }
    let key = crate::hotkeys::normalize_menu(&set.key)?;
    if crate::hotkeys::combos(db).unwrap_or_default().contains(&key) { return Err(Error::Invalid(format!("{key} already switches a profile. Pick another key"))); }
    let keys = crate::keylist::settings(db, game);
    if keys.on && keys.key == key { return Err(Error::Invalid(format!("{key} already shows the key list. Pick another key"))); }
    let binds = checked_binds(&set.binds, &menu_settings(db, game).binds, &key)?;
    let starts = default_binds();
    let own: BTreeMap<&String, &Vec<String>> = binds.iter().filter(|(a, keys)| starts.get(*a) != Some(*keys)).collect();
    if own.is_empty() { db.clear_setting(&format!("{game}.liveMenuBinds"))?; } else {
        db.set_setting(&format!("{game}.liveMenuBinds"), &serde_json::to_string(&own).unwrap_or_default())?;
    }
    db.set_setting(&format!("{game}.liveMenu"), &set.style)?;
    db.set_setting(&format!("{game}.liveMenuKey"), &key)?;
    db.set_setting(&format!("{game}.liveMenuPad"), if set.pad { "1" } else { "0" })?;

    menu_sync(db, game);
    Ok(menu_settings(db, game))
}

/// Bring live.ini and the menu's pictures up to date (after a scan: a mod was renamed, got another preview, or the
/// app was updated). The game reloads when something changed.
pub(crate) fn menu_sync(db: &Db, game: &str) {
    loader_settings(db, game);
    let store = load_synced(db, game);
    if store.groups.is_empty() { return; }
    if write_live_ini(db, game, &store).unwrap_or(false) { crate::devtools::mark_behind(game); }
}

/// What gachamod needs from the loader while a game has live characters, in d3dx.ini's [System] (a copy of the file is
/// kept first, `d3dx.ini.gachamod.bak`). The game reads it at its next load, and what was there goes back when the
/// last live character leaves:
/// - `settings_auto_save_interval` = 1: the loaders save changed values once a minute, so a skin picked in the game's
///   menu, a toggle and who is on screen would reach the app a minute late. The loader writes only when a value
///   changed, and gachamod's own change only when the app asks (`menu::TELL`), so playing costs no more saves than before.
/// - `additional_foreground_window` = the menu window's title while it presses keys (`hands`): the game takes them
///   without coming to the front. Only for a loader that knows it, and never over a title someone else put there.
pub(crate) fn loader_settings(db: &Db, game: &str) {
    let Ok(imp) = crate::games::importer_dir(db, game) else { return };
    let path = imp.join("d3dx.ini");
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let live = !load(db, game).groups.is_empty();
    let value = |key: &str| crate::gamecheck::d3dx_value(&text, key).map(|v| v.trim().to_string());
    let mut out = text.clone();

    // an older loader without the setting is left alone
    const EVERY: &str = "settings_auto_save_interval";
    const FAST: &str = "1";
    let was_key = format!("{game}.saveIntervalWas");
    if let Some(now) = value(EVERY) {
        let was = db.setting(&was_key).ok().flatten();
        if live && now != FAST {
            if was.as_deref() != Some(now.as_str()) { let _ = db.set_setting(&was_key, &now); }
            out = crate::launch::ini_set(&out, "System", EVERY, FAST);
        } else if let (false, Some(w), true) = (live, was, now == FAST) {
            let _ = db.clear_setting(&was_key);
            out = crate::launch::ini_set(&out, "System", EVERY, &w);
        }
    }

    match value(hands::SETTING).filter(|v| !v.is_empty()) {
        None if live && takes_our_title(&imp) => out = crate::launch::ini_set(&out, "System", hands::SETTING, hands::TITLE_KEYS),
        Some(v) if !live && v == hands::TITLE_KEYS => out = without_line(&out, hands::SETTING),
        _ => {}
    }

    if out == text { return; }
    // no copy, no write: d3dx.ini stays as it is
    let wrote = crate::xxmi::backup_once(&path).and_then(|()| crate::xxmi::write_atomic(&path, out.as_bytes()));
    if let Err(e) = wrote { crate::logs::warn(format!("{game}: couldn't change d3dx.ini for the menu: {e}")); }
}

/// The text without the live `key = ...` line.
fn without_line(text: &str, key: &str) -> String {
    text.split_inclusive('\n').filter(|l| line_key(l).as_deref() != Some(key)).collect()
}

/// The game's loader knows `additional_foreground_window`: its name is in the DLL, as XXMI's have it since 2025. The
/// DLL is read once and again when it changes.
fn takes_our_title(importer: &Path) -> bool {
    type Seen = (PathBuf, u64, Option<std::time::SystemTime>, bool);
    static KNOWN: std::sync::Mutex<Vec<Seen>> = std::sync::Mutex::new(Vec::new());
    let dll = importer.join("d3d11.dll");
    let Ok(m) = std::fs::metadata(&dll) else { return false };
    let (len, at) = (m.len(), m.modified().ok());
    if let Some(k) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|k| k.0 == dll && k.1 == len && k.2 == at) { return k.3; }
    let name: Vec<u8> = hands::SETTING.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let knows = std::fs::read(&dll).is_ok_and(|b| b.windows(name.len()).any(|w| w == name));
    let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|k| k.0 != dll);
    all.push((dll, len, at, knows));
    knows
}

/// The loader takes gachamod's keys from its menu window, as d3dx.ini is now.
fn title_set(importer: &Path) -> bool {
    takes_our_title(importer) && std::fs::read_to_string(importer.join("d3dx.ini")).ok()
        .and_then(|t| crate::gamecheck::d3dx_value(&t, hands::SETTING)).is_some_and(|v| v.trim() == hands::TITLE_KEYS)
}

/// The games whose menu the app opens (style "window") with the key each one uses, for the app's hotkeys.
pub fn menu_keys(db: &Db) -> Vec<(String, MenuSettings)> {
    crate::games::GAMES.iter().filter(|g| has_menu(db, g.id))
        .map(|g| (g.id.to_string(), menu_settings(db, g.id))).filter(|(g, s)| s.style == "window" && reaches(db, g)).collect()
}

/// The game has something for the menu to show.
pub(crate) fn has_menu(db: &Db, game: &str) -> bool {
    // Silver Palace and Neverness have no live characters: the menu turns their mods on and off, which shows at once with a
    // switcher in the game (`paks::switches`), else at its next start
    if crate::games::def(game).is_some_and(|g| g.paks()) { db.conn.query_row("SELECT 1 FROM mods WHERE game = ?1 LIMIT 1", [game], |_| Ok(())).is_ok() } else { !by_name(&load(db, game)).is_empty() }
}

/// The player has been in the menu the game draws: it saves that it's open, or the page it was left on.
pub(crate) fn drawn_menu_used(db: &Db, game: &str) -> bool {
    crate::games::importer_dir(db, game).is_ok_and(|i| crate::ini::user_values(&i, "gachamod\\live\\").iter().any(|(k, v)| (k == "open" || k == "pg") && v.trim() != "0"))
}

/// Every game with live characters, and whether gachamod's keys reach it (the key list's keys hang on this).
pub fn menu_keys_all(db: &Db) -> Vec<(String, bool)> {
    crate::games::GAMES.iter().filter(|g| !by_name(&load(db, g.id)).is_empty()).map(|g| (g.id.to_string(), reaches(db, g.id))).collect()
}

/// With the game closed, the saved value is what it loads next time (it wins over live.ini's default).
fn save_active(db: &Db, game: &str, g: &GroupRec) {
    if crate::launch::running(game) { return; }
    if let Ok(imp) = crate::games::importer_dir(db, game) { let _ = crate::ini::set_user_value(&imp, &var_name(g.n), &g.active.to_string()); }
}

// ── the API ──

/// The game has characters that switch in game (the watcher then follows what the game saves).
pub fn has_groups(db: &Db, game: &str) -> bool { !load(db, game).groups.is_empty() }

/// The game saved its values (`devtools::watch` saw d3dx_user.ini change while it runs): switch to a profile picked on
/// its own menu's Profiles page, then read back picks made in that menu, and picks that waited for a reload and got
/// there. True when the app's windows have something to show.
pub fn follow_game(db: &Db, game: &str) -> bool {
    crate::profiles::values_saved(db, game);
    note_list(db, game);
    let before = load(db, game);
    if before.groups.is_empty() { return false; }
    let switched = profile_from_game(db, game, &before);
    let after = load_synced(db, game);
    // a skin picked in the game's menu whose folder is off: it goes on, and shows after the reload
    let opened = open_folders(db, game);
    switched || opened || after.waiting != before.waiting
        || after.groups.iter().any(|g| before.groups.iter().any(|b| b.n == g.n && b.active != g.active))
}

/// Mod id -> live group, for the library (live mods of one group don't conflict and stay on together).
pub fn groups_by_mod(db: &Db, game: &str) -> HashMap<String, u32> {
    load(db, game).groups.iter().flat_map(|g| g.slots.iter().map(move |s| (s.mod_id.clone(), g.n))).collect()
}

/// Mod id -> its group and its slot there, for Undo and Redo (library/states.rs).
pub(crate) fn places(db: &Db, game: &str) -> HashMap<String, (u32, u32)> {
    load(db, game).groups.into_iter().flat_map(|g| g.slots.into_iter().map(move |s| (s.mod_id, (g.n, s.slot)))).collect()
}

/// Undo and Redo: these mods switch in game again, in the places they had when those are free.
pub(crate) fn put_in(db: &Db, game: &str, places: &HashMap<String, (u32, u32)>) -> Result<LiveChange> {
    let mut ids: Vec<&String> = places.keys().collect();
    ids.sort_by_key(|id| places[*id]);
    // a character's mod that had another group than the character's page stood beside it
    let store = load(db, game);
    let mods = crate::library::list(db, game)?;
    let page = |id: &str| mods.iter().find(|m| m.id == id).and_then(|m| m.character.as_deref()).and_then(|c| page_of(&store, c));
    let own = places.iter().filter(|(id, p)| page(id).is_some_and(|n| n != p.0)).map(|(id, _)| id.clone()).collect();
    add_some(db, game, &ids.into_iter().cloned().collect::<Vec<_>>(), false, places, &own)
}

/// Undo and Redo: these mods stop switching in game. They all stay on; library/states.rs turns off the ones that were.
pub(crate) fn take_out(db: &Db, game: &str, ids: &[String]) -> Result<LiveChange> { remove_with(db, game, ids, true) }

/// Undo and Redo: live skins that don't show, with their folders on (standby) or off.
pub(crate) fn load_folders(db: &Db, game: &str, targets: &[(String, bool)]) -> Result<()> {
    crate::library::apply_folders(db, game, targets)?;
    let store = load(db, game);
    sync_rows(db, game, &store, &store.groups.iter().map(|g| g.n).collect());
    Ok(())
}

// Picks the game didn't have in a later save, with how often each was sent again for that (game, group, slot, times).
shared_list!(resent, (String, u32, u32, u32));
/// After this many times it waits for the game's next load (`defer`), and the menu says so under the character.
const AGAIN: u32 = 2;

/// The groups with each one's pick. gachamod's pick stands until the player picks in the menu the game draws, which the
/// game counts (`PICKED`): that one is taken over, and belongs to the profile in use like any other. A game that has
/// something else without that count moving didn't hear the last pick, so it is sent again (while the game is closed:
/// written where it loads it). Taking such a value over put skins of the profile before into the one in use.
///
/// Every look notes the counts, also where nothing is taken over: a pick from before gachamod's own (one on its way, or
/// a profile switch the game hasn't saved after yet) is older and never counts later. So a pick made in the drawn menu
/// in the seconds gachamod's is on its way loses against it.
fn load_synced(db: &Db, game: &str) -> Store {
    let mut store = load(db, game);
    if store.groups.is_empty() { return store; }
    let Ok(imp) = crate::games::importer_dir(db, game) else { return store };
    let running = crate::launch::running(game);
    // asked before anything here writes to d3dx_user.ini: that would make the file newer than the app's last pick
    let fresh = saved_since_sent(game, &imp);
    // one read of d3dx_user.ini for every group; a name written twice keeps its first line, as the game reads it
    let mut saved: HashMap<String, String> = HashMap::new();
    for (k, v) in crate::ini::user_values(&imp, "gachamod\\live\\") { saved.entry(format!("gachamod\\live\\{k}")).or_insert(v); }
    let number = |saved: &HashMap<String, String>, name: &str| saved.get(name).and_then(|v| v.parse::<f64>().ok());
    // the drawn menu reopens after a reload (live.ini keeps `$open`), not at the game's next start
    if !running && number(&saved, "gachamod\\live\\open").is_some_and(|x| x >= 0.5) {
        let _ = crate::ini::set_user_value(&imp, "gachamod\\live\\open", "0");
    }
    let mut moved = false;
    if !store.waiting.is_empty() {
        if number(&saved, ASKED).is_some_and(|v| v as u32 == store.ask) {
            // the game took them at a load, and what it saved since is news (read below)
            store.waiting.clear();
            moved = true;
        } else if !running {
            // the game closed before it took them: they are what it loads next time
            for g in store.groups.iter().filter(|g| store.waiting.contains(&g.n)) {
                let (name, value) = (var_name(g.n), g.active.to_string());
                if crate::ini::set_user_value(&imp, &name, &value).is_ok() { saved.insert(name, value); }
            }
            store.waiting.clear();
            moved = true;
        }
        if moved { let _ = crate::progress::aside(0.0, 0.0, || write_live_ini(db, game, &store)); }
    }
    // The game saves its values 5 to 15 seconds after a key changed one. What it saved before the app's last pick is
    // older than what the app knows. A group still waiting for the game to take the app's pick, or with a pick on its
    // way, keeps the app's.
    let mut keep = store.waiting.clone();
    keep.extend(sends(|q| q.iter().filter(|(g, ..)| g == game).map(|s| s.1).collect::<Vec<_>>()));
    // keys just pressed: until the game's answer is in, a save may still have the old value (`watch_arrival`)
    keep.extend(arriving(|l| l.iter().filter(|(g, ..)| g == game).map(|a| a.1).collect::<Vec<_>>()));
    let count = |name: &str| number(&saved, name).map_or(0, |v| v.max(0.0).round() as u32);
    let (mut read_back, mut again, mut give_up) = (HashSet::new(), Vec::new(), Vec::new());
    // a profile picked on the game's own Profiles page shows there already, and `profile_from_game` hasn't switched yet
    // (it reads the count of that page itself, before this does)
    let switching = running && count(PROFILE_COUNT) != store.prof_asked || crate::profiles::applying();
    // the game's first save after a profile switch. One that closed without it (a crash) starts from the app's picks
    let settles = store.switched != 0;
    if settles && !crate::profiles::applying() && (!running || saved_ms(&imp).is_some_and(|at| at > store.switched)) { store.switched = 0; moved = true; }
    let Store { groups, picked, .. } = &mut store;
    for g in groups.iter_mut() {
        let was = number(&saved, &var_name(g.n)).map(|v| v.max(0.0).round() as u32);
        let (now, seen) = (count(&format!("{PICKED}{}", g.n)), picked.get(&g.n).copied().unwrap_or(0));
        if now != seen { picked.insert(g.n, now); moved = true; }
        // what the game has is older than the app's pick, and the next save says more
        if switching || keep.contains(&g.n) || running && !fresh { continue; }
        if was == Some(g.active) { resent(|l| l.retain(|(gm, n, ..)| gm != game || *n != g.n)); continue; }
        match was {
            Some(v) if fresh && !settles && now > seen && (v == 0 || g.slots.iter().any(|s| s.slot == v)) => { g.active = v; moved = true; read_back.insert(g.n); }
            // the game loads it next time
            _ if !running => { let _ = crate::ini::set_user_value(&imp, &var_name(g.n), &g.active.to_string()); }
            Some(_) => {
                let times = resent(|l| match l.iter_mut().find(|(gm, n, slot, _)| gm == game && *n == g.n && *slot == g.active) {
                    Some(e) => { e.3 += 1; e.3 }
                    None => { l.retain(|(gm, n, ..)| gm != game || *n != g.n); l.push((game.to_string(), g.n, g.active, 1)); 1 }
                });
                if times > AGAIN { give_up.push(g.n); } else { again.push((g.n, g.active)); }
            }
            // no value: it shows what live.ini starts it with
            None => {}
        }
    }
    // with the game closed its Profiles page can't be picking: what it counted is old news (`profile_from_game`)
    if !running {
        let count = count(PROFILE_COUNT);
        if count != store.prof_asked { store.prof_asked = count; moved = true; }
    }
    if moved { let _ = save(db, game, &store); }
    // the library's rows show what the game picked, and the profile in use has it from then on
    if !read_back.is_empty() {
        let rows = sync_rows(db, game, &store, &read_back);
        note_game_picks(game, &read_back);
        if let Err(e) = crate::profiles::on_change(db, game, &ModChange { changed: rows, ..Default::default() }) { crate::logs::warn(format!("{game}: a pick made in the game's menu isn't in the profile: {e}")); }
    }
    if !again.is_empty() {
        crate::logs::info(format!("{game}: the game still has older skins for {} characters, sending them again", again.len()));
        for (n, slot) in again { queue_send(game, n, slot); }
    }
    sync_profile_mark(db, game, &mut store, running);
    // it waits for the next load from here on, so this comes back here once
    if !give_up.is_empty() {
        resent(|l| l.retain(|(gm, n, ..)| gm != game || !give_up.contains(n)));
        if defer(db, game, &give_up).is_ok() { return load(db, game); }
    }
    store
}

/// Before a profile is left: the picks made in the game's own menu since the last look are in it.
pub(crate) fn catch_up(db: &Db, game: &str) { load_synced(db, game); }

/// The game closed: take the picks made in its own menu, and save the app's last ones for it.
pub(crate) fn game_closed(db: &Db, game: &str) { load_synced(db, game); }

// When the app last keyed a pick into each game.
shared_list!(sent, (String, std::time::SystemTime));

fn note_sent(game: &str) {
    sent(|s| {
        s.retain(|(g, _)| g != game);
        s.push((game.to_string(), std::time::SystemTime::now()));
    });
}

fn ms(t: std::time::SystemTime) -> u64 { t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// When d3dx_user.ini was written last.
fn saved_ms(importer: &Path) -> Option<u64> { std::fs::metadata(importer.join("d3dx_user.ini")).and_then(|m| m.modified()).ok().map(ms) }

fn saved_since_sent(game: &str, importer: &Path) -> bool {
    let Some(at) = sent(|s| s.iter().find(|(g, _)| g == game).map(|(_, t)| *t)) else { return true };
    std::fs::metadata(importer.join("d3dx_user.ini")).and_then(|m| m.modified()).is_ok_and(|saved| saved > at)
}

// Who each game last said was on screen (`on_screen_moved`).
shared_list!(on_screen_was, (String, Vec<u32>, Option<u32>));

/// The game saved its values and who is on screen changed since the last look, or it answered a question about it
/// (`ask_who_is_on`). The menu over the game reads it again then.
pub fn on_screen_moved(db: &Db, game: &str) -> bool {
    let store = load(db, game);
    let groups: Vec<u32> = store.groups.iter().filter(|g| !g.solo).map(|g| g.n).collect();
    if groups.is_empty() { return false; }
    let Ok(imp) = crate::games::importer_dir(db, game) else { return false };
    let (mut now, answered) = (on_screen(&imp, &groups).0, told(&imp));
    // the ones without a page, by numbers no group has
    const NO_PAGE: u32 = 1 << 24;
    let names = others_on_screen(&imp, game, &store);
    now.extend(who::table(game).looks.iter().filter(|l| names.contains(&l.name)).map(|l| NO_PAGE + l.n));
    let (moved, news) = on_screen_was(|l| match l.iter_mut().find(|(g, ..)| g == game) {
        Some((_, was, count)) => {
            let out = (*was != now, *was != now || *count != answered);
            (*was, *count) = (now.clone(), answered);
            out
        }
        None => { l.push((game.to_string(), now.clone(), answered)); (true, true) }
    });
    if moved { note_recent(db, game, &now); }
    news
}

// When the app last asked a game who is on screen: the count of questions the game had saved then (`$told`), and when.
shared_list!(asked_at, (String, u32, std::time::Instant));

/// Ask the running game who is on screen (`menu::TELL`): for the next seconds it saves the answer as it changes. The
/// menu over the game asks as it opens and again while it shows (src-tauri overlay.rs). Nothing is asked when the keys
/// would need the game in front (`takes_keys_from_menu`): the answer then is the one the game saves once a minute.
/// True once the game answered.
pub fn ask_who_is_on(game: &str) -> bool { may_hear(game).is_some() && ask_from_menu(game, false) }

/// The app's last question still holds: the game tells who is on screen as it changes.
pub fn question_holds(game: &str) -> bool { asked_at(|l| l.iter().any(|(g, _, at)| g == game && at.elapsed().as_secs() < menu::TELL_SECS as u64)) }

/// The running game's loader may take keys from the menu window, which is in front, and saves often enough to answer:
/// where it saves. d3dx.ini said so when the game loaded it; whether it is true only the game's answer tells (`hears`).
fn may_hear(game: &str) -> Option<PathBuf> {
    if !hands::menu_in_front() { return None; }
    let imp = in_game_now(|l| l.iter().find(|s| s.game == game && s.config.quiet && s.config.every.is_some_and(|e| e <= SURE_SECS)).map(|s| s.config.importer.clone()))?;
    crate::launch::running(game).then_some(imp)
}

/// The game answered the last question pressed from the menu window. None: it wasn't asked yet.
fn heard(game: &str) -> Option<bool> { in_game_now(|l| l.iter().find(|s| s.game == game).and_then(|s| s.hears)) }

/// Ask the game from the menu window (`menu::TELL`) and wait for its answer, the count of questions it saves. Keys that
/// were pressed are no proof that anyone heard them: a d3dx.ini the game read before gachamod wrote to it, or one another
/// program put back, looks the same from here. `once`: an answer someone else waited for meanwhile is enough.
fn ask_from_menu(game: &str, once: bool) -> bool {
    static ASKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _asking = ASKING.lock().unwrap_or_else(|e| e.into_inner());
    if let (true, Some(h)) = (once, heard(game)) { return h; }
    let Some(imp) = may_hear(game) else { return false };
    let before = told(&imp).unwrap_or(0);
    let went = {
        let _one = TAPPING.lock().unwrap_or_else(|e| e.into_inner());
        press_now(game, &number_steps(0, menu::TELL), &|| false)
    };
    // the player clicked elsewhere: that says nothing about the game
    if went != hands::Went::All { return false; }
    asked_at(|l| match l.iter_mut().find(|(g, ..)| g == game) {
        // the question before this one was answered already: the answer still holds, so the count to beat stays
        Some(e) => { if e.2.elapsed().as_secs() >= menu::TELL_SECS as u64 { e.1 = before; } e.2 = std::time::Instant::now(); }
        None => l.push((game.to_string(), before, std::time::Instant::now())),
    });
    let answered = within(ANSWER, || told(&imp).is_some_and(|n| n > before));
    in_game_now(|l| if let Some(s) = l.iter_mut().find(|s| s.game == game) {
        // one that has answered before may just be busy (a reload, a loading screen): only a second miss in a row counts
        s.missed = if answered { 0 } else { s.missed + 1 };
        if answered || s.hears != Some(true) || s.missed > 1 {
            if !answered && s.hears != Some(false) { crate::logs::warn(format!("{game} doesn't hear keys from the menu, so it comes to the front for them")); }
            s.hears = Some(answered);
        }
    });
    answered
}

/// How long the game may take to save an answer: the loader saves at most once a second, and a slow frame or two.
const ANSWER: std::time::Duration = std::time::Duration::from_millis(1700);

/// `done` becomes true in this time.
fn within(time: std::time::Duration, done: impl Fn() -> bool) -> bool {
    let until = std::time::Instant::now() + time;
    loop {
        if done() { return true; }
        if std::time::Instant::now() >= until { return false; }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}

/// The game's saved count of the app's questions. None: it runs a live.ini from before it counted them.
fn told(importer: &Path) -> Option<u32> {
    crate::ini::user_values(importer, "gachamod\\live\\").into_iter().find(|(k, _)| k == "told").and_then(|(_, v)| v.parse::<f64>().ok()).map(|v| v.max(0.0) as u32)
}

/// What the game saved about who is on screen is what it shows now: it answered the app's last question, and still
/// tells every change. A live.ini from before the questions saves every change by itself, so there it depends on how
/// often the game saves (`saves_in_time`).
fn answer_is_fresh(game: &str, importer: &Path) -> bool {
    match told(importer) {
        Some(n) => asked_at(|l| l.iter().find(|(g, ..)| g == game).is_some_and(|(_, before, at)| n > *before && at.elapsed().as_secs() < menu::TELL_SECS as u64)),
        None => saves_in_time(game, importer),
    }
}

/// How many characters `Store::recent` keeps.
const RECENT: usize = 8;

/// These groups' characters were on screen or switched just now: they go first on the recent list.
fn note_recent(db: &Db, game: &str, groups: &[u32]) {
    let mut store = load(db, game);
    let names: Vec<String> = groups.iter().rev().filter_map(|n| store.groups.iter().find(|g| g.n == *n && !g.solo)).map(|g| g.character.clone()).collect();
    if names.is_empty() { return; }
    let before = store.recent.clone();
    for c in names {
        store.recent.retain(|r| !r.eq_ignore_ascii_case(&c));
        store.recent.insert(0, c);
    }
    store.recent.truncate(RECENT);
    if store.recent != before { let _ = save(db, game, &store); }
}

/// Mark live skins as on (the one showing) or on standby (off, but the folder stays on to switch in at once). A mod
/// that left its group goes back to plain on.
pub(crate) fn overlay(db: &Db, game: &str, entries: &mut [ModEntry]) {
    let store = load_synced(db, game);
    let shown: HashMap<&str, bool> = store.groups.iter()
        .flat_map(|g| g.slots.iter().map(move |s| (s.mod_id.as_str(), s.slot == g.active))).collect();
    for e in entries.iter_mut() {
        let loaded = e.loaded();
        let on = shown.get(e.id.as_str()).copied().unwrap_or(true);
        (e.enabled, e.standby) = (loaded && on, loaded && !on);
    }
}

/// Bring the library rows of these groups' mods in line with the picks. Returns the rows that changed.
fn sync_rows(db: &Db, game: &str, store: &Store, groups: &HashSet<u32>) -> Vec<ModEntry> {
    let mut out = Vec::new();
    for g in store.groups.iter().filter(|g| groups.contains(&g.n)) {
        for s in &g.slots {
            let Ok(mut e) = crate::library::get(db, game, &s.mod_id) else { continue };
            let before = (e.enabled, e.standby);
            let (loaded, on) = (e.loaded(), s.slot == g.active);
            (e.enabled, e.standby) = (loaded && on, loaded && !on);
            if (e.enabled, e.standby) != before && crate::library::put_row(db, &e).is_ok() { out.push(e); }
        }
    }
    out
}

fn live_mod(m: Option<&ModEntry>, id: &str, slot: u32) -> LiveMod {
    LiveMod {
        mod_id: id.to_string(), slot,
        name: m.map(|m| m.name.clone()).unwrap_or_else(|| "A mod that's gone".into()),
        enabled: m.is_some_and(|m| m.loaded()), preview: m.and_then(|m| m.preview.clone()), thumb: m.and_then(|m| m.thumb.clone()),
        needs_reload: false,
    }
}

pub fn info(db: &Db, game: &str) -> Result<LiveInfo> {
    let store = load_synced(db, game);
    let mods = crate::library::list(db, game)?;
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let running = crate::launch::running(game);
    let live: HashSet<&str> = store.groups.iter().flat_map(|g| g.slots.iter().map(|s| s.mod_id.as_str())).collect();
    let missing = not_loaded(game, live.iter().copied());
    let groups = store.groups.iter().filter(|g| !g.solo).map(|g| LiveGroup {
        group: g.n, character: g.character.clone(), active: g.active,
        mods: g.slots.iter().map(|s| LiveMod { needs_reload: missing.contains(&s.mod_id), ..live_mod(by_id.get(s.mod_id.as_str()).copied(), &s.mod_id, s.slot) }).collect(),
        // picks held for the player's return to the game aren't stuck: they go in by keys then
        waiting: running && store.waiting.contains(&g.n) && !queued(game, g.n),
        coming: running && queued(game, g.n),
    }).collect();
    let mut by_char: HashMap<String, (String, Vec<&ModEntry>)> = HashMap::new();
    for m in &mods {
        let Some(c) = m.character.as_deref().filter(|c| !c.trim().is_empty()) else { continue };
        if m.ini_count == 0 { continue; }
        by_char.entry(c.to_lowercase()).or_insert_with(|| (c.to_string(), Vec::new())).1.push(m);
    }
    let mut ready: Vec<LiveReady> = by_char.into_values()
        .filter(|(_, l)| l.len() >= 2 && l.iter().any(|m| !live.contains(m.id.as_str())))
        .map(|(c, l)| LiveReady { character: c, mods: l.into_iter().filter(|m| !live.contains(m.id.as_str())).map(|m| live_mod(Some(m), &m.id, 0)).collect() })
        .collect();
    ready.sort_by(|a, b| a.character.to_lowercase().cmp(&b.character.to_lowercase()));
    // the menu over the game asks the game as it opens (`ask_who_is_on`) and reads this again when the answer is saved
    // (`on_screen_moved`)
    let ((on_screen, last_seen), on_screen_sure) = match crate::games::importer_dir(db, game) {
        Ok(imp) if running => (on_screen(&imp, &store.groups.iter().filter(|g| !g.solo).map(|g| g.n).collect::<Vec<_>>()), answer_is_fresh(game, &imp)),
        _ => ((Vec::new(), None), false),
    };
    let on_screen_at = (!on_screen.is_empty()).then(|| {
        let saved = std::fs::metadata(crate::games::importer_dir(db, game).ok()?.join("d3dx_user.ini")).ok()?.modified().ok()?;
        Some(saved.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64)
    }).flatten();
    let others = if running { crate::games::importer_dir(db, game).map(|imp| others_on_screen(&imp, game, &store)).unwrap_or_default() } else { Vec::new() };
    // a game with a switcher of its own says who is on screen (paks.rs)
    let (others, on_screen_sure) = match crate::paks::plays(game).filter(|_| running) { Some(who) => (who, true), None => (others, on_screen_sure) };
    let still_on = still_drawn(game, &live, &mods);
    let not_yet = not_loaded(game, mods.iter().filter(|m| m.enabled && m.ini_count > 0).map(|m| m.id.as_str())).into_iter().collect();
    Ok(LiveInfo {
        still_on, not_yet, groups, ready, running, menu: menu_settings(db, game), blocked: !reaches(db, game), all: all_on(db, game) || crate::paks::switches(db, game), allowed: allowed(db, game),
        checked: drawn_menu_open(game), on_screen, others, last_seen, on_screen_sure, on_screen_at,
    })
}

/// Make mods live: each joins its character's group (made when missing), or a group of its own when it has no
/// character or is a sub-mod (`GroupRec::solo`). A character's mods that are off get turned on, since a mod has to be
/// loaded to switch in (with "<game>.livePreload" at "soon" only the ones the player can switch to soon, `soon`; a
/// mod of its own only then too); the one that was on stays the one showing. Takes a reload to start working.
pub fn add(db: &Db, game: &str, ids: &[String]) -> Result<LiveChange> { can_switch(game)?; noted(db, game, || add_some(db, game, ids, true, &HashMap::new(), &HashSet::new())) }

/// Switching in the running game works through the loader's inis, which a game with `.pak` mods doesn't have.
fn can_switch(game: &str) -> Result<()> {
    match crate::games::def(game).filter(|g| g.paks()) {
        Some(g) => Err(Error::Invalid(format!("{} only reads mods when it starts, so they can't switch while it runs", g.name))),
        None => Ok(()),
    }
}

/// The change with how every mod was before and after it, for its Undo and Redo.
fn noted(db: &Db, game: &str, change: impl FnOnce() -> Result<LiveChange>) -> Result<LiveChange> {
    let (mut out, states) = crate::library::noted(db, game, change)?;
    out.states = states;
    // the first live character needs the loader's settings before the game starts the next time, the last one takes them out
    loader_settings(db, game);
    Ok(out)
}

/// A mod on its own in game: no character, or a sub-mod (it goes with its parent, never as one of the skins).
fn solo_kind(m: &ModEntry) -> bool { m.parent.is_some() || m.character.as_deref().is_none_or(|c| c.trim().is_empty()) }

/// A mod for another form, or for an official outfit of a character who has mods for the usual look too: each look keeps the
/// mod that is on for it. With mods for the outfit alone they are the character's page.
fn own_look(mods: &[ModEntry], m: &ModEntry) -> bool {
    crate::library::another_form(m) && (!crate::library::for_outfit(m) || {
        let who = m.character.as_deref().map(crate::aliases::norm);
        mods.iter().any(|o| o.id != m.id && !solo_kind(o) && o.character.as_deref().map(crate::aliases::norm) == who && crate::library::a_skin(o))
    })
}

/// `strict`: nothing could be added and something was refused is an error (the player asked for these mods). Not
/// strict is for "every character", where mods that can't be gated are just left as they are. `places`: the group and
/// slot a mod had before, which it gets again when they're free (`put_in`). `own`: a character's mods that get a group
/// of their own, next to the skins its page switches (`stand_beside`).
fn add_some(db: &Db, game: &str, ids: &[String], strict: bool, places: &HashMap<String, (u32, u32)>, own: &HashSet<String>) -> Result<LiveChange> {
    let mods = crate::library::list(db, game)?;
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut store = load_synced(db, game);
    let (all, soon_ids, loader) = (preload_all(db, game), soon(db, game, &store, &mods), crate::ini::loader_vars(db, game));
    let mut out = LiveChange::default();
    let (mut touched, mut made): (HashSet<u32>, Vec<u32>) = (HashSet::new(), Vec::new());
    let lists = profile_lists(db, game);
    // writing each mod's gates fills most of the bar, the menu's pictures and turning folders on the rest
    crate::progress::part(0.0, 0.7, || for id in crate::progress::each(ids) {
        let Some(m) = by_id.get(id.as_str()).copied() else { continue };
        let skip = |reason: String| ModSkip { mod_id: m.id.clone(), name: m.name.clone(), reason };
        if store.groups.iter().any(|g| g.slots.iter().any(|s| s.mod_id == m.id)) { continue; }
        // One page shows one skin. A mod that is on next to it and changes other parts (another form of the character, a
        // face beside a body) stays on, in a group of its own; one that changes the same parts goes on standby, since the
        // game could only show one of the two.
        let who = m.character.as_deref().map(crate::aliases::norm);
        let shown: Vec<&ModEntry> = if !m.enabled || solo_kind(m) { Vec::new() } else {
            store.groups.iter().filter_map(|g| g.slots.iter().find(|s| s.slot == g.active)).filter_map(|s| by_id.get(s.mod_id.as_str()).copied())
                .filter(|s| !solo_kind(s) && s.character.as_deref().map(crate::aliases::norm) == who).collect()
        };
        let clash = shown.iter().find(|s| crate::library::share_parts(s, m));
        let beside = !shown.is_empty() && clash.is_none();
        if let (Some(s), false) = (clash, own.contains(&m.id)) { out.replaced.push(Replaced { name: m.name.clone(), by: s.name.clone() }); }
        // another form has a body of its own, so its skins never take the place of the character's. Nor does one that is off
        // now and that a profile has on together with a mod of the page
        let solo = solo_kind(m) || beside || own.contains(&m.id) || own_look(&mods, m) || !m.enabled && with_the_page(&store, &lists, m);
        let ch = m.character.as_deref().filter(|c| !c.trim().is_empty()).unwrap_or(&m.name);
        let found = if solo { None } else { store.groups.iter().position(|g| !g.solo && g.character.eq_ignore_ascii_case(ch)) };
        let gi = match found {
            Some(i) => i,
            None => {
                let free = |n: &u32| !store.groups.iter().any(|g| g.n == *n);
                let n = places.get(&m.id).map(|p| p.0).filter(|n| (1..=MAX_GROUPS).contains(n) && free(n)).or_else(|| (1..=MAX_GROUPS).find(free));
                let Some(n) = n else { out.skipped.push(skip("too many mods switch in game already".into())); continue };
                let character = if solo { m.name.clone() } else { ch.to_string() };
                store.groups.push(GroupRec { n, character, active: 0, next: 1, slots: Vec::new(), solo });
                made.push(n);
                store.groups.len() - 1
            }
        };
        let n = store.groups[gi].n;
        let had = places.get(&m.id).map(|p| p.1).filter(|s| *s > 0 && !store.groups[gi].slots.iter().any(|x| x.slot == *s));
        let slot = had.unwrap_or(store.groups[gi].next.max(1));
        if slot > MAX_SLOTS { out.skipped.push(skip(format!("{ch} has too many mods that switch in game already"))); continue; }
        let raise = group_raises(store.groups[gi].slots.iter().filter_map(|s| by_id.get(s.mod_id.as_str()).copied()).chain(std::iter::once(m)));
        let gating = Gating::of(&store, &store.groups[gi], slot, m);
        let written = plan(game, m, gating, &raise, &loader).and_then(|edits| write_edits(db, game, m, &edits, &format!("Before switching {} in game", m.name)));
        let backup = match written {
            Ok(b) => b,
            Err(reason) => {
                out.skipped.push(skip(reason));
                if store.groups[gi].slots.is_empty() { store.groups.remove(gi); }
                continue;
            }
        };
        let g = &mut store.groups[gi];
        g.next = g.next.max(slot + 1);
        g.slots.push(SlotRec { slot, mod_id: m.id.clone() });
        g.slots.sort_by_key(|s| s.slot);
        if m.loaded() && g.active == 0 { g.active = slot; }
        touched.insert(n);
        if !m.loaded() && ((all && !solo_kind(m)) || soon_ids.contains(&m.id)) { out.turned_on.push(m.id.clone()); }
        out.changed.push(m.id.clone());
        out.backups.extend(backup);
        store.out.retain(|o| o != &m.id);
    });
    // the running game has the ones it had loaded without their gates: switching them needs its next reload
    not_in_game(game, &out.backups.iter().map(|b| b.mod_id.clone()).collect::<Vec<_>>());
    if out.changed.is_empty() {
        if strict { if let Some(s) = out.skipped.first() { return Err(Error::Invalid(format!("{} can't be switched in game: {}", s.name, s.reason))); } }
        return Ok(out);
    }
    if crate::launch::running(game) {
        // the running game may still have a pick saved under a reused group number, which would win over live.ini's
        // default at the reload: the new group's pick is asked for like one the keys couldn't bring in
        made.retain(|n| store.groups.iter().any(|g| g.n == *n) && !store.waiting.contains(n));
        if !made.is_empty() { store.waiting.extend(made); store.ask += 1; }
    }
    save(db, game, &store)?;
    crate::progress::aside(0.7, 0.8, || write_live_ini(db, game, &store))?;
    for g in store.groups.iter().filter(|g| touched.contains(&g.n)) { save_active(db, game, g); }
    if !out.turned_on.is_empty() {
        let on: Vec<(String, bool)> = out.turned_on.iter().map(|i| (i.clone(), true)).collect();
        crate::progress::aside(0.8, 0.9, || crate::library::apply_folders(db, game, &on))?;
    }
    // the profile in use keeps what shows: a skin that joined on standby is off there, or the next switch back would
    // turn it on
    let joined = sync_rows(db, game, &store, &touched);
    let _ = crate::profiles::on_change(db, game, &ModChange { changed: joined, ..Default::default() });
    // a skin that joined may need a bigger buffer than the ones already there asked for
    crate::progress::aside(0.9, 1.0, || regate(db, game));
    crate::devtools::mark_changed(game);
    Ok(out)
}

/// The setting "<game>.livePreload": "soon" keeps loaded only the mods the player can switch to soon (`soon`), so a
/// reload reads fewer mods; the others of a character load when picked, after one reload the
/// app asks for. Anything else (the default): every mod of a live character stays loaded.
pub const PRELOAD: &str = "livePreload";

fn preload_all(db: &Db, game: &str) -> bool { db.setting(&format!("{game}.{PRELOAD}")).ok().flatten().as_deref() != Some("soon") }

/// The mods the player can switch to soon: the ones on now and their sub-mods, favourites, every profile's mods, and
/// every mod of the characters on screen or seen or switched lately (`Store::recent`).
fn soon(db: &Db, game: &str, store: &Store, mods: &[ModEntry]) -> HashSet<String> {
    let mut ids: HashSet<String> = mods.iter().filter(|m| m.enabled || m.favorite).map(|m| m.id.clone()).collect();
    // the profile in use lists what is on now, standby skins too: the others are where the player switches to
    for p in crate::profiles::list(db, game).unwrap_or_default().into_iter().filter(|p| !p.active) { ids.extend(crate::profiles::members(db, p.id).unwrap_or_default()); }
    let mut chars: HashSet<String> = store.recent.iter().map(|c| c.to_lowercase()).collect();
    if crate::launch::running(game) {
        if let Ok(imp) = crate::games::importer_dir(db, game) {
            let groups: Vec<u32> = store.groups.iter().filter(|g| !g.solo).map(|g| g.n).collect();
            let (on, last) = on_screen(&imp, &groups);
            for n in on.into_iter().chain(last) {
                if let Some(g) = store.groups.iter().find(|g| g.n == n) { chars.insert(g.character.to_lowercase()); }
            }
        }
    }
    for m in mods {
        if m.parent.is_none() && m.character.as_deref().is_some_and(|c| chars.contains(&c.to_lowercase())) { ids.insert(m.id.clone()); }
    }
    let parents = ids.clone();
    ids.extend(mods.iter().filter(|m| m.parent.as_ref().is_some_and(|p| parents.contains(p))).map(|m| m.id.clone()));
    ids
}

/// With "<game>.livePreload" at "soon" and the game closed: the live mods the player can switch to soon are loaded and
/// the others on standby are not, so its next start reads only those. Nothing moves while it runs (it would need a
/// reload to matter). True when a folder changed.
fn trim_preloads(db: &Db, game: &str) -> bool {
    if preload_all(db, game) || crate::launch::running(game) { return false; }
    let store = load(db, game);
    if store.groups.is_empty() { return false; }
    let Ok(mods) = crate::library::list(db, game) else { return false };
    let keep = soon(db, game, &store, &mods);
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut targets: Vec<(String, bool)> = Vec::new();
    for g in &store.groups {
        for s in g.slots.iter().filter(|s| s.slot != g.active) {
            let Some(m) = by_id.get(s.mod_id.as_str()) else { continue };
            let want = keep.contains(&m.id);
            if m.standby && !want { targets.push((m.id.clone(), false)); }
            if !m.loaded() && want && !stuck(|l| l.contains(&m.id)) { targets.push((m.id.clone(), true)); }
        }
    }
    if targets.is_empty() { return false; }
    let changed = crate::library::apply_folders(db, game, &targets).is_ok_and(|c| !c.changed.is_empty());
    let all: HashSet<u32> = store.groups.iter().map(|g| g.n).collect();
    sync_rows(db, game, &store, &all);
    changed
}

/// "<game>.liveAll" is "1": every mod with a character switches in game, and new ones join after a scan.
pub fn all_on(db: &Db, game: &str) -> bool { db.setting(&format!("{game}.liveAll")).ok().flatten().as_deref() == Some("1") }

/// The mods "every character" would add: they have an ini, aren't live yet and weren't taken out by hand. A
/// character's skins come first, then the mods of their own (`solo_kind`), so a sub-mod finds its parent's slot. A
/// mod folder inside another mod's folder is left out: the outer mod's gates already reach its inis.
fn candidates(db: &Db, game: &str, store: &Store) -> Vec<String> {
    let live: HashSet<&str> = store.groups.iter().flat_map(|g| g.slots.iter().map(|s| s.mod_id.as_str())).collect();
    let mods = crate::library::list(db, game).unwrap_or_default();
    let nested = |m: &ModEntry| {
        let own = format!("{}/", m.rel_path.to_lowercase());
        mods.iter().any(|o| o.id != m.id && {
            let other = o.rel_path.to_lowercase();
            other.starts_with(&own) || own.starts_with(&format!("{other}/"))
        })
    };
    let (mut skins, mut own): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for m in mods.iter().filter(|m| m.ini_count > 0 && !live.contains(m.id.as_str()) && !store.out.contains(&m.id)) {
        if !solo_kind(m) { skins.push(m.id.clone()); } else if !nested(m) { own.push(m.id.clone()); }
    }
    skins.extend(own);
    skins
}

/// Turn switching skins in game on or off for the whole game: the panel's one switch. On makes every mod with a
/// character live now (also the ones taken out by hand before). Off takes every character out, and each keeps the
/// skin it shows.
pub fn set_all(db: &Db, game: &str, on: bool) -> Result<LiveChange> { can_switch(game)?; noted(db, game, || all_or_none(db, game, on)) }

fn all_or_none(db: &Db, game: &str, on: bool) -> Result<LiveChange> {
    db.set_setting(&format!("{game}.liveAll"), if on { "1" } else { "0" })?;
    if !on {
        let ids: Vec<String> = load_synced(db, game).groups.iter().flat_map(|g| g.slots.iter().map(|s| s.mod_id.clone())).collect();
        return if ids.is_empty() { Ok(LiveChange::default()) } else { remove_with(db, game, &ids, false) };
    }
    let mut store = load_synced(db, game);
    if !store.out.is_empty() {
        store.out.clear();
        save(db, game, &store)?;
    }
    // everyone joins here, so nothing is left for `bring_back_beside`: what leaves later was taken out by hand
    db.set_setting(&format!("{game}.besideLive"), "1")?;
    add_some(db, game, &candidates(db, game, &store), false, &HashMap::new(), &HashSet::new())
}

/// After a scan: with "every character" on, new mods that have a character join their group. True when any did.
pub(crate) fn auto_add(db: &Db, game: &str) -> bool {
    if !all_on(db, game) || can_switch(game).is_err() { return false; }
    let back = bring_back_beside(db, game);
    let ids = candidates(db, game, &load(db, game));
    let joined = !ids.is_empty() && add_some(db, game, &ids, false, &HashMap::new(), &HashSet::new()).is_ok_and(|c| !c.changed.is_empty());
    back || joined
}

/// Until 2026-12-22 a mod that went on next to its character's skin left live switching for good, so a profile switch
/// turned it off in the app while the game kept drawing it. Once per game those join again: one that changes the same
/// parts as the skins of its character's page goes there, the others get a group of their own.
fn bring_back_beside(db: &Db, game: &str) -> bool {
    let done = format!("{game}.besideLive");
    if db.setting(&done).ok().flatten().is_some() { return false; }
    let store = load(db, game);
    let mods = crate::library::list(db, game).unwrap_or_default();
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let (mut ids, mut own) = (Vec::new(), HashSet::new());
    for m in store.out.iter().filter_map(|id| by_id.get(id.as_str()).copied()).filter(|m| m.ini_count > 0) {
        let page = m.character.as_deref().and_then(|c| page_of(&store, c)).and_then(|n| store.groups.iter().find(|g| g.n == n));
        // one that is on stays on next to the skin its page shows
        let shows = page.is_some_and(|g| g.active != 0);
        let same = page.is_some_and(|g| g.slots.iter().filter_map(|s| by_id.get(s.mod_id.as_str())).any(|s| crate::library::share_parts(m, s)));
        if page.is_some() && (!same || m.enabled && shows) { own.insert(m.id.clone()); }
        ids.push(m.id.clone());
    }
    let joined = !ids.is_empty() && add_some(db, game, &ids, false, &HashMap::new(), &own).is_ok_and(|c| !c.changed.is_empty());
    let _ = db.set_setting(&done, "1");
    joined
}

/// What each profile has on.
fn profile_lists(db: &Db, game: &str) -> Vec<HashSet<String>> {
    crate::profiles::list(db, game).unwrap_or_default().iter().map(|p| crate::profiles::members(db, p.id).unwrap_or_default().into_iter().collect()).collect()
}

/// A profile has this mod on together with one of its character's page, which shows only one of its mods at a time.
fn with_the_page(store: &Store, lists: &[HashSet<String>], m: &ModEntry) -> bool {
    let page = m.character.as_deref().and_then(|c| store.groups.iter().find(|g| !g.solo && g.character.eq_ignore_ascii_case(c)));
    page.is_some_and(|g| lists.iter().any(|p| p.contains(&m.id) && g.slots.iter().any(|s| s.mod_id != m.id && p.contains(&s.mod_id))))
}

/// A character's skins belong on their page, one shown at a time, and mods for another form or an official outfit beside it
/// (`own_look`). Until 2026-12-22 a skin whose parts were not mostly the same as those of the one showing (it had weapons)
/// got a group of its own: it goes to its page while it is off. From then to 2026-12-27 mods for official outfits were on the
/// page, where picking one took off the usual look's: they go to a group of their own. What is on and off stays as it is, and a skin stays beside the page when a profile has it on together with a mod of
/// the page, which shows only one of its mods (the player put one on over the other, or a part goes with it). Only with the
/// game closed, since gates change. True when a mod moved.
fn regroup(db: &Db, game: &str) -> bool {
    if !all_on(db, game) || crate::launch::running(game) { return false; }
    let mut store = load_synced(db, game);
    let mods = crate::library::list(db, game).unwrap_or_default();
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let lists = profile_lists(db, game);
    // (the mod, its group now, whether it goes to the page, whether it shows)
    let mut moves: Vec<(&ModEntry, u32, bool, bool)> = Vec::new();
    for g in &store.groups {
        for s in &g.slots {
            let Some(m) = by_id.get(s.mod_id.as_str()).copied().filter(|m| !solo_kind(m)) else { continue };
            let shows = s.slot == g.active;
            if g.solo && !shows && crate::library::a_skin(m) && !with_the_page(&store, &lists, m) { moves.push((m, g.n, true, false)); }
            if !g.solo && own_look(&mods, m) { moves.push((m, g.n, false, shows)); }
        }
    }
    let mut touched = HashSet::new();
    for (m, from, to_page, shows) in moves {
        let ch = m.character.clone().unwrap_or_default();
        let free = (1..=MAX_GROUPS).find(|n| !store.groups.iter().any(|g| g.n == *n));
        let page = store.groups.iter().position(|g| to_page && !g.solo && g.character.eq_ignore_ascii_case(&ch));
        let at = match (page, free) {
            (Some(i), _) => i,
            (None, Some(n)) => {
                store.groups.push(GroupRec { n, character: if to_page { ch } else { m.name.clone() }, active: 0, next: 1, slots: Vec::new(), solo: !to_page });
                store.groups.len() - 1
            }
            (None, None) => break,
        };
        let slot = store.groups[at].next.max(1);
        if slot > MAX_SLOTS { continue; }
        let to = &mut store.groups[at];
        (to.next, to.active) = (slot + 1, if shows { slot } else { to.active });
        to.slots.push(SlotRec { slot, mod_id: m.id.clone() });
        touched.insert(to.n);
        let was = store.groups.iter_mut().find(|g| g.n == from).expect("it was just read");
        was.slots.retain(|s| s.mod_id != m.id);
        if shows { was.active = 0; }
        touched.insert(from);
    }
    if touched.is_empty() { return false; }
    store.groups.retain(|g| !g.slots.is_empty());
    if save(db, game, &store).is_err() { return false; }
    let _ = write_live_ini(db, game, &store);
    for g in store.groups.iter().filter(|g| touched.contains(&g.n)) { save_active(db, game, g); }
    regate(db, game);
    true
}

/// After mods came in (a scan, a download, a pack): with "every character" on the new ones join, skins whose inis lost
/// their gate get it back, and live.ini and the drawn menu list what is there now. True when a mod changed.
pub(crate) fn settle(db: &Db, game: &str) -> bool {
    let joined = regroup(db, game) | auto_add(db, game);
    let regated = regate(db, game);
    // after the gates: a skin that couldn't be gated has left its group by now, and stays off
    let opened = open_folders(db, game);
    let trimmed = trim_preloads(db, game);
    menu_sync(db, game);
    joined || regated || opened || trimmed
}

// Groups whose pick was just read back from the game (made in its own menu), until `open_folders` looks at them.
shared_list!(game_picks, (String, u32));

/// Note groups whose pick was read back: once each, however often they're read before `open_folders` takes them.
fn note_game_picks(game: &str, groups: &HashSet<u32>) {
    game_picks(|l| for n in groups { if !l.iter().any(|(g, m)| g == game && m == n) { l.push((game.to_string(), *n)); } });
}
// Live skins whose folders couldn't be turned on (open in another program, read-only). They aren't tried again until
// the app starts again, so a scan doesn't wait on them each time. A click on the mod still tries, and says why.
shared_list!(stuck, String);

/// Live skins whose folders are off: another manager named them or a folder above them DISABLED_..., or an older
/// gachamod couldn't name them back. The ones on standby go on, since picked in the game's own menu they would show
/// nothing; their gates keep them from drawing until then. The one a group shows goes on only when the game itself
/// just picked it. Found off any other time, someone turned it off outside gachamod: with the game closed the group
/// shows none of its mods from then on, so nothing comes back that the player turned off. True when anything changed.
fn open_folders(db: &Db, game: &str) -> bool {
    let picked: HashSet<u32> = game_picks(|l| {
        let mine = l.iter().filter(|(g, _)| g == game).map(|(_, n)| *n).collect();
        l.retain(|(g, _)| g != game);
        mine
    });
    let mut store = load(db, game);
    let is_off = |id: &str| crate::library::get(db, game, id).is_ok_and(|m| !m.loaded() && Path::new(&m.path).is_dir());
    let running = crate::launch::running(game);
    let (mut on, mut cleared): (Vec<(String, bool)>, Vec<u32>) = (Vec::new(), Vec::new());
    // which mods on standby stay loaded (`add_some`'s rule), read only when one is found off
    let mut keep: Option<(bool, HashSet<String>)> = None;
    let snapshot = store.clone();
    let mut wanted = |id: &str| {
        let (all, ids) = keep.get_or_insert_with(|| (preload_all(db, game), soon(db, game, &snapshot, &crate::library::list(db, game).unwrap_or_default())));
        (*all && crate::library::get(db, game, id).is_ok_and(|m| !solo_kind(&m))) || ids.contains(id)
    };
    for g in &mut store.groups {
        let mut clear = false;
        for s in g.slots.iter().filter(|s| is_off(&s.mod_id)) {
            if s.slot == g.active && !picked.contains(&g.n) {
                // while the game runs it keeps its own pick, which draws nothing with the folder off
                clear = !running;
            } else if !stuck(|l| l.contains(&s.mod_id)) && (s.slot == g.active || wanted(&s.mod_id)) {
                on.push((s.mod_id.clone(), true));
            }
        }
        if clear { g.active = 0; cleared.push(g.n); }
    }
    if on.is_empty() && cleared.is_empty() { return false; }
    if !cleared.is_empty() {
        if save(db, game, &store).is_err() { return false; }
        let _ = write_live_ini(db, game, &store);
        for g in store.groups.iter().filter(|g| cleared.contains(&g.n)) { save_active(db, game, g); }
    }
    let mut opened = false;
    if !on.is_empty() {
        opened = crate::library::apply_folders(db, game, &on).is_ok_and(|c| !c.changed.is_empty());
        for (id, _) in &on { if is_off(id) { stuck(|l| l.push(id.clone())); } }
    }
    if !opened && cleared.is_empty() { return false; }
    let all: HashSet<u32> = store.groups.iter().map(|g| g.n).collect();
    sync_rows(db, game, &store, &all);
    // the active profile keeps what shows: a skin on standby is off there, whatever its folder says, and so is one the
    // player turned off outside gachamod
    let off_outside = store.groups.iter().filter(|g| cleared.contains(&g.n)).flat_map(|g| g.slots.iter().map(|s| s.mod_id.clone()));
    let rows: Vec<ModEntry> = on.iter().map(|(id, _)| id.clone()).chain(off_outside).filter_map(|id| crate::library::get(db, game, &id).ok()).collect();
    let _ = crate::profiles::on_change(db, game, &ModChange { changed: rows, ..Default::default() });
    crate::devtools::mark_changed(game);
    true
}

/// Stop switching mods live: their gates come out. The one showing stays on; the others are turned off, so the
/// character doesn't wear two skins at once.
pub fn remove(db: &Db, game: &str, ids: &[String]) -> Result<LiveChange> { noted(db, game, || remove_with(db, game, ids, false)) }

/// Mods of a character that go on next to the skin its page shows, instead of taking its place: each gets a group of
/// its own, where on and off are live too. The running game needs one reload for the new gates. Without "every
/// character" (nothing joins by itself there) they become plain mods, as `release` leaves them.
pub(crate) fn stand_beside(db: &Db, game: &str, ids: &[String]) -> Result<()> {
    remove_with(db, game, ids, true)?;
    if !all_on(db, game) { return Ok(()); }
    // one that can't be gated again stays a plain mod
    add_some(db, game, ids, false, &HashMap::new(), &ids.iter().cloned().collect())?;
    Ok(())
}

/// Shift on a live skin that isn't the one showing: it leaves its character's page and goes on next to the skin that
/// shows (`stand_beside`). The ids it took out, and a note for each.
pub(crate) fn release(db: &Db, game: &str, ids: &[String]) -> Result<(Vec<String>, Vec<String>)> {
    let store = load_synced(db, game);
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    for id in ids {
        let Some(g) = store.groups.iter().find(|g| g.slots.iter().any(|s| &s.mod_id == id)) else { continue };
        let slot = g.slots.iter().find(|s| &s.mod_id == id).map_or(0, |s| s.slot);
        if g.active == 0 || g.active == slot { continue; }
        let name_of = |id: &str| crate::library::get(db, game, id).map(|m| m.name).unwrap_or_else(|_| "the skin showing".into());
        let shown = g.slots.iter().find(|s| s.slot == g.active).map(|s| name_of(&s.mod_id)).unwrap_or_default();
        notes.push(if all_on(db, game) { format!("{} is on next to {shown}. The game shows it after it reloads mods once", name_of(id)) }
            else { format!("{} is on next to {shown}. It doesn't switch in game any more, so the game shows it after it reloads mods", name_of(id)) });
        out.push(id.clone());
    }
    if !out.is_empty() { stand_beside(db, game, &out)?; }
    Ok((out, notes))
}

/// `keep_on`: the mods stay on as plain mods (`release`), instead of going off unless they were the one showing.
fn remove_with(db: &Db, game: &str, ids: &[String], keep_on: bool) -> Result<LiveChange> {
    let mods = crate::library::list(db, game)?;
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut store = load_synced(db, game);
    let mut out = LiveChange::default();
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let copies = Copies::of(db, game, wanted.iter().copied());
    // taking the gates out fills most of the bar, the menu's pictures and turning the other skins off the rest
    let mut done = 0;
    // a mod whose gates couldn't come out stays in its group, so what's saved matches its files; the others still go
    let mut failed: Option<String> = None;
    crate::progress::part(0.0, 0.7, || { for g in &mut store.groups {
        let mut keep = Vec::new();
        for s in std::mem::take(&mut g.slots) {
            if !wanted.contains(s.mod_id.as_str()) { keep.push(s); continue; }
            crate::progress::count(done, wanted.len());
            done += 1;
            if let Some(m) = by_id.get(s.mod_id.as_str()).copied() {
                let edits = unplan(m, &copies);
                match write_edits(db, game, m, &edits, &format!("Before {} stopped switching in game", m.name)) {
                    Ok(b) => out.backups.extend(b),
                    Err(reason) => {
                        failed.get_or_insert(reason);
                        keep.push(s);
                        continue;
                    }
                }
                if !keep_on && m.loaded() && g.active != s.slot { out.turned_off.push(m.id.clone()); }
            }
            if g.active == s.slot { g.active = 0; }
            out.changed.push(s.mod_id.clone());
        }
        g.slots = keep;
    } crate::progress::count(wanted.len(), wanted.len()); });
    if out.changed.is_empty() { if let Some(reason) = failed { return Err(Error::Invalid(reason)); } }
    store.groups.retain(|g| !g.slots.is_empty());
    store.waiting.retain(|n| store.groups.iter().any(|g| g.n == *n));
    for id in &out.changed { if !store.out.contains(id) { store.out.push(id.clone()); } }
    save(db, game, &store)?;
    crate::progress::aside(0.7, 0.8, || write_live_ini(db, game, &store))?;
    if !out.turned_off.is_empty() {
        let off: Vec<(String, bool)> = out.turned_off.iter().map(|i| (i.clone(), false)).collect();
        crate::progress::aside(0.8, 0.9, || crate::library::apply_folders(db, game, &off))?;
    }
    // the one that showed is a plain mod again
    for id in &out.changed {
        let Ok(mut e) = crate::library::get(db, game, id) else { continue };
        if e.standby { (e.enabled, e.standby) = (true, false); let _ = crate::library::put_row(db, &e); }
    }
    not_in_game(game, &out.changed);
    // a sub-mod of one that left shows by itself now: its gate loses the parent's part
    if store.groups.iter().any(|g| g.solo) { crate::progress::aside(0.9, 1.0, || regate(db, game)); }
    crate::devtools::mark_changed(game);
    match failed {
        Some(reason) => Err(Error::Invalid(reason)),
        None => Ok(out),
    }
}

/// Turn live skins on or off from the library, a profile or a hotkey: on picks a skin (the last one of a character
/// wins), off picks none when it's the one showing. Folders stay on, so nothing reloads, unless a skin's folder was
/// off. While the game runs the picks wait for `flush_sends`. The rows that changed come back in `changed`.
pub(crate) fn switch(db: &Db, game: &str, targets: &[(String, bool)]) -> Result<ModChange> {
    let mut store = load_synced(db, game);
    let mut want: HashMap<u32, u32> = HashMap::new();
    let mut change = ModChange::default();
    let mut asked = HashSet::new();
    // a pick the running game can't show or hide yet (`shows_in_game`, `hides_in_game`): the steady line asks for
    // one reload
    let (mut shows_later, mut hides_later, mut picked) = (HashSet::new(), false, Vec::new());
    for (id, on) in targets {
        let Some(g) = store.groups.iter().find(|g| g.slots.iter().any(|s| &s.mod_id == id)) else { continue };
        let slot = g.slots.iter().find(|s| &s.mod_id == id).map_or(0, |s| s.slot);
        let now = want.get(&g.n).copied().unwrap_or(g.active);
        asked.insert(g.n);
        if *on { if !shows_in_game(game, id) { shows_later.insert(g.n); } } else if now == slot { hides_later |= !hides_in_game(game, id); }
        if *on && !g.solo { picked.push(g.n); }
        if *on { want.insert(g.n, slot); } else if now == slot { want.insert(g.n, 0); } else if targets.len() == 1 {
            // turning off a skin the game doesn't show: it showed another since (picked in its own menu)
            change.notes.push(not_showing(db, game, g, id));
        }
    }
    let running = crate::launch::running(game);
    // picks whose folder is off (renamed DISABLED... by another manager, or a folder above it was). They go on before
    // any pick is saved or sent, also when the group already shows it: a character whose skin can't come on keeps the
    // one it wears
    let is_off = |id: &str| crate::library::get(db, game, id).is_ok_and(|m| !m.loaded());
    let off: Vec<(u32, String)> = store.groups.iter()
        .filter_map(|g| { let slot = want.get(&g.n)?; g.slots.iter().find(|s| s.slot == *slot).map(|s| (g.n, s.mod_id.clone())) })
        .filter(|(_, id)| is_off(id)).collect();
    let mut folders = Vec::new();
    if !off.is_empty() {
        let on: Vec<(String, bool)> = off.iter().map(|(_, id)| (id.clone(), true)).collect();
        match crate::library::apply_folders(db, game, &on) {
            Ok(c) => { change.notes.extend(c.notes); folders = c.changed; }
            // the other characters still switch
            Err(e) if store.groups.iter().any(|g| want.get(&g.n).is_some_and(|s| *s != g.active) && !off.iter().any(|(n, _)| *n == g.n)) => change.notes.push(e.to_string()),
            Err(e) => return Err(e),
        }
        for (n, id) in &off {
            if is_off(id) { want.remove(n); shows_later.remove(n); } else if running { shows_later.insert(*n); }
        }
    }
    let mut touched = HashSet::new();
    for g in &mut store.groups {
        let Some(&slot) = want.get(&g.n) else { continue };
        if slot == g.active {
            // the game may show another one (picked in its own menu), so say it again
            if running { queue_send(game, g.n, slot); }
            continue;
        }
        g.active = slot;
        touched.insert(g.n);
    }
    if touched.is_empty() && folders.is_empty() {
        // the library's rows may be behind what the game picked: bring them in line
        change.changed = sync_rows(db, game, &store, &asked);
        return Ok(change);
    }
    if !touched.is_empty() {
        save(db, game, &store)?;
        write_live_ini(db, game, &store)?;
        for g in store.groups.iter().filter(|g| touched.contains(&g.n)) {
            if running { queue_send(game, g.n, g.active); } else { save_active(db, game, g); }
        }
    }
    if running && (!shows_later.is_empty() || hides_later) {
        change.notes.push(if shows_later.is_empty() { "It goes away after the game reloads" } else { "It shows after the game reloads" }.into());
        crate::devtools::mark_toggled(game);
    }
    // rows whose folders were renamed (new paths), then the picks over them
    change.changed = folders;
    for e in sync_rows(db, game, &store, &asked) {
        match change.changed.iter_mut().find(|c| c.id == e.id) { Some(c) => *c = e, None => change.changed.push(e) }
    }
    note_recent(db, game, &picked);
    Ok(change)
}

/// Mods about to go to the trash: a live one showing goes off by keys first, so the running game stops drawing it at
/// once (it keeps what it loaded until a reload, also once the folder is gone). Its place in its group stays for when
/// it comes back. The ones that went off, to show again when their folder can't go (`stays`).
pub(crate) fn before_remove(db: &Db, game: &str, ids: &[String]) -> Vec<String> {
    let live = groups_by_mod(db, game);
    let offs: Vec<(String, bool)> = ids.iter().filter(|id| live.contains_key(*id)).map(|id| (id.clone(), false)).collect();
    if offs.is_empty() { return Vec::new(); }
    let store = load_synced(db, game);
    let showing = ids.iter().filter(|id| store.groups.iter().any(|g| g.slots.iter().any(|s| s.mod_id == **id && s.slot == g.active))).cloned().collect();
    if let Err(e) = switch(db, game, &offs) { crate::logs::warn(format!("{game}: couldn't switch mods off before the trash: {e}")); }
    showing
}

/// A shared mod goes in turned on, under the id of a copy that was removed: the place that one kept in its group (`before_remove`) shows
/// nothing, and the new copy would be off with it. It joins its character like the first time.
pub(crate) fn forget_place(db: &Db, game: &str, id: &str) {
    let mut store = load_synced(db, game);
    let mut left = false;
    for g in &mut store.groups {
        let active = g.active;
        g.slots.retain(|s| { let go = s.mod_id == id && s.slot != active; left |= go; !go });
    }
    if !left { return; }
    store.groups.retain(|g| !g.slots.is_empty());
    store.waiting.retain(|n| store.groups.iter().any(|g| g.n == *n));
    if save(db, game, &store).is_ok() { let _ = write_live_ini(db, game, &store); }
}

/// Of the ones `before_remove` switched off, the ones that are still here after all.
pub(crate) fn stays(db: &Db, game: &str, ids: Vec<String>) {
    if ids.is_empty() { return; }
    let on: Vec<(String, bool)> = ids.into_iter().map(|id| (id, true)).collect();
    if let Err(e) = switch(db, game, &on) { crate::logs::warn(format!("{game}: couldn't show mods again that didn't go to the trash: {e}")); }
}

/// "Coca Cola isn't showing. Ellen Joe wears Bunny in the game".
fn not_showing(db: &Db, game: &str, g: &GroupRec, id: &str) -> String {
    let name_of = |id: &str| crate::library::get(db, game, id).map(|m| m.name).unwrap_or_else(|_| "That mod".into());
    match g.slots.iter().find(|s| s.slot == g.active) {
        Some(s) => format!("{} isn't showing. {} wears {} in the game", name_of(id), g.character, name_of(&s.mod_id)),
        None => format!("{} isn't showing. {} shows without a skin in the game", name_of(id), g.character),
    }
}

/// A mod of `character` that isn't live was turned on (library one-skin rule): the character's live group shows
/// none of its mods from then on, so the character doesn't wear two skins, unless `with` changes other parts than the
/// skin showing. The live skin rows that went off.
pub(crate) fn hide_group(db: &Db, game: &str, character: &str, with: &ModEntry) -> Vec<ModEntry> {
    let mut store = load_synced(db, game);
    // a mod standing beside the page shows in a group of its own, and is never the one to hide here
    let Some(g) = store.groups.iter_mut().find(|g| !g.solo && g.character.eq_ignore_ascii_case(character) && g.active != 0) else { return Vec::new() };
    // a mod that changes other parts (a hair recolour next to an outfit) leaves the skin showing
    let shown = g.slots.iter().find(|s| s.slot == g.active).and_then(|s| crate::library::get(db, game, &s.mod_id).ok());
    if shown.is_some_and(|s| !crate::library::share_parts(&s, with)) { return Vec::new(); }
    g.active = 0;
    let n = g.n;
    if save(db, game, &store).is_err() { return Vec::new(); }
    let _ = write_live_ini(db, game, &store);
    if let Some(g) = store.groups.iter().find(|g| g.n == n) {
        if crate::launch::running(game) { queue_send(game, n, 0); } else { save_active(db, game, g); }
    }
    sync_rows(db, game, &store, &HashSet::from([n]))
}

// The newest click on each character's skins in the menu over the game, by the number the menu gave it.
shared_list!(clicks, (String, u32, u64));

/// A click in the menu: a later one has a bigger number. The menu tells of one before it sends the pick, and a pick can get
/// here after a later one's.
pub fn clicked(game: &str, group: u32, turn: u64) {
    clicks(|l| match l.iter_mut().find(|c| c.0 == game && c.1 == group) { Some(c) => c.2 = c.2.max(turn), None => l.push((game.to_string(), group, turn)) });
}

/// No later click on this group is known: its pick still counts.
pub fn is_newest(game: &str, group: u32, turn: u64) -> bool { clicks(|l| !l.iter().any(|c| c.0 == game && c.1 == group && c.2 > turn)) }

/// No later click on anything is known.
pub fn is_last(turn: u64) -> bool { clicks(|l| !l.iter().any(|c| c.2 > turn)) }

/// Pick what a group shows (slot 0: none of its mods), the same as turning that skin on in the library. Saved for
/// the next start; while the game runs it waits for `flush_sends`.
pub fn pick(db: &Db, game: &str, group: u32, slot: u32) -> Result<Picked> {
    let store = load_synced(db, game);
    let Some(g) = store.groups.iter().find(|g| g.n == group) else { return Err(Error::Gone("That character doesn't switch in game any more".into())) };
    let target = if slot == 0 {
        match g.slots.iter().find(|s| s.slot == g.active) {
            Some(s) => (s.mod_id.clone(), false),
            None => {
                // none as far as the app knows; the game may show one picked in its own menu
                let running = crate::launch::running(game);
                if running { queue_send(game, group, 0); }
                return Ok(Picked { reload: false, send: running, note: None });
            }
        }
    } else {
        let Some(s) = g.slots.iter().find(|s| s.slot == slot) else { return Err(Error::Gone("That mod doesn't switch in game any more".into())) };
        (s.mod_id.clone(), true)
    };
    // one in the trash keeps its place, but there is nothing to show
    let Ok(m) = crate::library::get(db, game, &target.0) else { return Err(Error::Gone("That mod doesn't switch in game any more".into())) };
    let reload = if target.1 { !m.loaded() || !shows_in_game(game, &target.0) } else { !hides_in_game(game, &target.0) };
    if target.1 {
        let id = target.0.clone();
        crate::library::apply_states(db, game, &[target])?;
        // a mod in another group that changes the same thing goes, as when the skin is turned on in the library
        crate::library::one_skin_after_pick(db, game, &id)?;
    } else {
        // off, with the mods that belong to it
        crate::library::set_enabled_with(db, game, &[target.0], false, None)?;
    }
    Ok(Picked { reload, send: crate::launch::running(game), note: None })
}

/// Gate again every live skin whose inis lost it (an update put in new files, or someone edited them). A skin that
/// can't be gated any more leaves its group, and its folder goes off unless it was the one showing, so the
/// character never wears two skins. A mod that's gone (deleted, not in the trash) leaves too. True when anything changed.
pub(crate) fn regate(db: &Db, game: &str) -> bool {
    let mut store = load_synced(db, game);
    if store.groups.is_empty() { return false; }
    let Ok(mods) = crate::library::list(db, game) else { return false };
    let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let (mut wrote, mut offs, mut left, mut touched) = (false, Vec::new(), Vec::new(), HashSet::new());
    let (mut rewritten, mut vanished): (Vec<String>, Vec<(u32, String)>) = (Vec::new(), Vec::new());
    // a sub-mod's gate names its parent's slot: read before the groups change below
    let before = store.clone();
    let (all, mut done) = (store.groups.iter().map(|g| g.slots.len()).sum(), 0);
    let running = crate::launch::running(game);
    let loader = crate::ini::loader_vars(db, game);
    for g in &mut store.groups {
        let mut keep = Vec::new();
        let raise = group_raises(g.slots.iter().filter_map(|s| by_id.get(s.mod_id.as_str()).copied()));
        let (n, solo) = (g.n, g.solo);
        for s in std::mem::take(&mut g.slots) {
            crate::progress::step(done, all);
            done += 1;
            let Some(m) = by_id.get(s.mod_id.as_str()).copied() else {
                // a mod in the trash keeps its place (it comes back live); one that's gone for good leaves the list
                if crate::library::in_trash(db, &s.mod_id) { keep.push(s); } else {
                    if g.active == s.slot { g.active = 0; vanished.push((n, s.mod_id.clone())); }
                    touched.insert(n);
                }
                continue;
            };
            let gating = Gating::of(&before, &GroupRec { n, solo, ..GroupRec::default() }, s.slot, m);
            match plan(game, m, gating, &raise, &loader) {
                // it switches as it is, and only who it says is on screen would change: not while the game has it loaded
                Ok(edits) if running && !edits.is_empty() && edits.iter().all(|e| std::fs::read(&e.abs).is_ok_and(|old| same_but_tells(&to_text(&old), &to_text(&e.bytes)))) => keep.push(s),
                Ok(edits) => {
                    // a failed write is tried again at the next scan
                    if let Ok(Some(_)) = write_edits(db, game, m, &edits, &format!("Before switching {} in game again", m.name)) {
                        wrote = true;
                        rewritten.push(m.id.clone());
                    }
                    keep.push(s);
                }
                Err(_) => {
                    if g.active == s.slot { g.active = 0; } else if m.loaded() { offs.push((m.id.clone(), false)); }
                    left.push(m.id.clone());
                    touched.insert(g.n);
                }
            }
        }
        g.slots = keep;
    }
    if !wrote && touched.is_empty() { return false; }
    if !touched.is_empty() {
        store.groups.retain(|g| !g.slots.is_empty());
        store.waiting.retain(|n| store.groups.iter().any(|g| g.n == *n));
        let _ = save(db, game, &store);
        let _ = write_live_ini(db, game, &store);
        for g in store.groups.iter().filter(|g| touched.contains(&g.n)) { save_active(db, game, g); }
        if !offs.is_empty() { let _ = crate::library::apply_folders(db, game, &offs); }
        sync_rows(db, game, &store, &touched);
        // mods that left their group are plain mods again
        for id in &left {
            let Ok(mut e) = crate::library::get(db, game, id) else { continue };
            if e.standby { (e.enabled, e.standby) = (true, false); let _ = crate::library::put_row(db, &e); }
        }
    }
    // a mod showing whose folder went (deleted outside gachamod) may still draw from what the game loaded: its group
    // picks none now, by keys, so it goes away without a reload
    if crate::launch::running(game) { for (n, _) in &vanished { queue_send(game, *n, 0); } }
    not_in_game(game, &rewritten);
    crate::devtools::mark_behind(game);
    true
}

/// A mod back from the trash: a live skin is marked showing or on standby again; any other mod loses gates left in
/// its inis from when it was live, so it draws as before.
pub(crate) fn restored(db: &Db, game: &str, e: &mut ModEntry) {
    if groups_by_mod(db, game).contains_key(&e.id) { overlay(db, game, std::slice::from_mut(e)); return; }
    let edits = unplan(e, &Copies::of(db, game, std::iter::once(e.id.as_str())));
    let _ = write_edits(db, game, e, &edits, &format!("Before {} came back from the trash", e.name));
}

// ── sends to the running game ──

// Picks made while the game runs, waiting to be tapped in once the database is free (a tap takes a few hundred
// milliseconds). Only the latest pick of each group is kept. A pick stays here until its tap is done, so what the
// game saves meanwhile isn't read back over it.
shared_list!(sends, (String, u32, u32));

/// One tap at a time: the keys of two at once would mix into other numbers.
static TAPPING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn queue_send(game: &str, group: u32, slot: u32) {
    sends(|q| {
        q.retain(|(g, n, _)| !(g == game && *n == group));
        q.push((game.to_string(), group, slot));
    });
}

/// Tap in every pick made while the game ran, bringing the game to the front first: a pick in the menu over the game,
/// or with "Reload the game after each change" on. Call it after the database lock is released (it takes the lock
/// again after the taps). A pick that couldn't be tapped in waits in live.ini for the game's next load, and the
/// watcher presses F10 the next time the game is in front when it can (`defer`). Returns the one line that tells
/// the player to press F10 themselves, the first time that happens after gachamod starts. A skin the game hasn't read
/// yet (`not_loaded`) gets no keys at all: live.ini asks for it, and the change waits for a reload like any other.
pub fn flush_sends(db: &crate::db::Shared) -> Vec<String> { flush(db, None, true) }

/// After a change made in gachamod's window (`devtools::after_change`): picks for a game that is in front go in now,
/// and the others wait without taking the game's window (`held`) until the player goes back to the game, where the
/// watcher keys them in, or asks for a reload. live.ini asks for them at the game's next load too, so the player's own
/// press of the reload key brings them in as well.
pub fn hold_sends(db: &crate::db::Shared) -> Vec<String> { flush(db, None, false) }

/// Key in the picks held for one game that is in front, or takes keys from the menu over it. It never comes forward for
/// them: the player may have left since the caller looked.
pub(crate) fn send_held(db: &crate::db::Shared, game: &str) -> Vec<String> { flush(db, Some(game), false) }

/// A pick of this group waits to be keyed in, or is just being.
fn queued(game: &str, group: u32) -> bool { sends(|q| q.iter().any(|(g, n, _)| g == game && *n == group)) }

/// Picks for this game wait to be keyed in.
pub(crate) fn held(game: &str) -> bool { sends(|q| q.iter().any(|(g, ..)| g == game)) }

/// The games with picks waiting to be keyed in.
pub(crate) fn held_games() -> Vec<String> {
    sends(|q| q.iter().fold(Vec::new(), |mut v: Vec<String>, (g, ..)| { if !v.contains(g) { v.push(g.clone()); } v }))
}

/// `only`: one game's picks. `bring`: bring the game to the front for them; otherwise a game that isn't in front keeps
/// its picks for later.
fn flush(db: &crate::db::Shared, only: Option<&str>, bring: bool) -> Vec<String> {
    let queue = || {
        // a game that reads its mods hears no keys: what is picked meanwhile goes in right after (the watcher)
        let reading = crate::devtools::reloads::loading();
        sends(|q| q.iter().filter(|(g, ..)| only.is_none_or(|o| g == o) && !reading.contains(g)).cloned().collect::<Vec<(String, u32, u32)>>())
    };
    // asked before the keys are taken: the answer to the first question of a run takes a moment
    for game in queue().into_iter().map(|(g, ..)| g).collect::<HashSet<_>>() { takes_keys_from_menu(&game); }
    let _one = TAPPING.lock().unwrap_or_else(|e| e.into_inner());
    let q = queue();
    if q.is_empty() { return Vec::new(); }
    type ByGame = HashMap<String, Vec<u32>>;
    let (mut got, mut missed, mut kept): (ByGame, ByGame, ByGame) = (HashMap::new(), HashMap::new(), HashMap::new());
    // (the game, the group that shows a whole profile, the profile, the picks it stands for)
    let mut wholes: Vec<(String, u32, u32, Vec<(String, u32, u32)>)> = Vec::new();
    let mut finished = Vec::new();
    let mut arrivals: HashMap<String, Vec<(u32, u32)>> = HashMap::new();
    let games: HashSet<String> = q.iter().map(|(g, ..)| g.clone()).collect();
    let before: HashMap<String, HashMap<String, f64>> = games.iter().filter_map(|g| Some((g.clone(), saved_values(&saves_at(g)?)))).collect();
    // a profile the game has on its own list goes in as one message, and then only what that list has differently
    let mut q = q;
    for game in &games {
        let Some(now) = db.lock().ok().map(|d| load(&d, game).groups.iter().map(|g| (g.n, g.active)).collect::<Vec<_>>()) else { continue };
        let mine: Vec<(u32, u32)> = q.iter().filter(|(g, ..)| g == game).map(|e| (e.1, e.2)).collect();
        let Some(lists) = in_game_now(|l| l.iter().find(|s| s.game == *game).map(|s| s.config.lists.clone())) else { continue };
        let Some((profile, rest)) = as_profile(&mine, &now, &lists.of) else {
            // one it doesn't know, with many characters other than now: a reload shows them all at once, and brings the list
            let new = mine.iter().any(|(g, p)| *g == menu::PROFILE_MARK && !lists.of.contains_key(p));
            let groups: Vec<u32> = mine.iter().map(|p| p.0).filter(|g| *g != menu::PROFILE_MARK).collect();
            let by_load = db.lock().is_ok_and(|d| new && load_is_shorter(groups.len(), crate::devtools::reloads::takes(game)) && crate::devtools::auto_reload_on(&d, game)
                && (cfg!(test) || !crate::devtools::keys_blocked(game)) && crate::progress::aside(1.0, 1.0, || defer(&d, game, &groups)).is_ok());
            if by_load {
                crate::devtools::owe_reload(game);
                sends(|s| s.retain(|e| e.0 != *game || !mine.contains(&(e.1, e.2))));
                q.retain(|e| e.0 != *game);
            }
            continue;
        };
        // what the list would set wrong counts as picked too, so it isn't forgotten when this is cut short
        for (g, slot) in &rest { queue_send(game, *g, *slot); }
        q.retain(|(g, n, _)| g != game || !rest.iter().any(|r| r.0 == *n));
        let (whole, others): (Vec<_>, Vec<_>) = std::mem::take(&mut q).into_iter().partition(|(g, ..)| g == game);
        wholes.push((game.clone(), lists.group(), profile, whole));
        q = others.into_iter().chain(rest.into_iter().map(|(g, slot)| (game.clone(), g, slot))).collect();
    }
    // a skin the game hasn't read: no key shows it, the next load does
    let mut late: Vec<(String, u32, u32)> = Vec::new();
    for game in &games {
        let Some(store) = db.lock().ok().map(|d| load(&d, game)) else { continue };
        let missing = not_loaded(game, store.groups.iter().flat_map(|g| g.slots.iter().map(|s| s.mod_id.as_str())));
        let is_late = |n: u32, slot: u32| store.groups.iter().filter(|g| g.n == n).any(|g| g.slots.iter().any(|s| s.slot == slot && missing.contains(&s.mod_id)));
        late.extend(q.iter().filter(|e| e.0 == *game && is_late(e.1, e.2)).cloned());
    }
    q.retain(|e| !late.contains(e));
    for (game, group, _) in &late { kept.entry(game.clone()).or_default().push(*group); }
    finished.extend(late.iter().cloned());
    // who is on screen changes first
    let first: HashMap<&str, HashSet<u32>> = games.iter().filter_map(|g| Some((g.as_str(), db.lock().ok().map(|d| groups_on_screen(&d, g))?))).collect();
    q.sort_by_key(|(g, n, _)| !first.get(g.as_str()).is_some_and(|l| l.contains(n)));
    // the player is in the game or the menu over it: once they leave, nothing here pulls the game forward any more
    let mut here: HashMap<&str, bool> = games.iter().map(|g| (g.as_str(), player_is_here(g))).collect();
    let works = wholes.iter().map(|(g, n, p, l)| (g.as_str(), *n, *p, l.clone())).chain(q.iter().map(|e| (e.0.as_str(), e.1, e.2, vec![e.clone()]))).collect::<Vec<_>>();
    let mut cut: HashSet<&str> = HashSet::new();
    // one character after the other, for the bar of the switch
    for (i, (game, group, number, entries)) in works.iter().enumerate() {
        crate::progress::count(i, works.len());
        // a newer pick came in meanwhile (another profile, another skin): that one is the player's, and has its own turn
        let newer = |e: &(String, u32, u32)| !sends(|q| q.contains(e));
        let old = || if *group > MAX_GROUPS && *group != menu::PROFILE_MARK { entries.iter().any(|e| e.1 == menu::PROFILE_MARK && newer(e)) } else { entries.iter().all(newer) };
        if old() { continue; }
        let there = here[game];
        let went = if !crate::launch::running(game) { Err(Error::Invalid("not running".into())) }
            // the rest of a list that didn't go in whole would mix two profiles
            else if cut.contains(game) || (there && !player_is_here(game)) { Ok(hands::Went::Cut) }
            else { deliver(game, &number_steps(*group, *number), bring, &old) };
        // cut short for a newer pick, which its own flush sends
        if matches!(went, Ok(hands::Went::Cut)) && old() { continue; }
        let picks: Vec<(u32, u32)> = entries.iter().map(|e| (e.1, e.2)).filter(|(g, _)| *g != menu::PROFILE_MARK).collect();
        // the game isn't in front, or the player clicked elsewhere in the middle of it: it goes in the next time they
        // are back in the game, and nothing pulls the game to the front for it now
        if matches!(went, Ok(hands::Went::Cut)) {
            if !picks.is_empty() { kept.entry(game.to_string()).or_default().extend(picks.iter().map(|p| p.0)); }
            cut.insert(game);
            continue;
        }
        let tapped = went.is_ok();
        here.insert(game, true);
        // (the profile in use on the drawn Profiles page: a miss is put right by live.ini at the game's next load)
        finished.extend(entries.iter().cloned());
        if picks.is_empty() { continue; }
        // a save the game makes from now on has the pick in it
        if tapped { note_sent(game); arrivals.entry(game.to_string()).or_default().extend(picks.iter().copied()); }
        (if tapped { &mut got } else { &mut missed }).entry(game.to_string()).or_default().extend(picks.iter().map(|p| p.0));
    }
    crate::progress::count(works.len(), works.len());
    drop(works);
    let mut waits: HashMap<&str, u64> = arrivals.iter().filter_map(|(game, picks)| Some((game.as_str(), expect(game, picks)?))).collect();
    // these are done (a newer pick made meanwhile stays for its own flush), once the database says where they went
    let done = || sends(|s| s.retain(|e| !finished.contains(e)));
    let Ok(d) = db.lock() else { done(); return Vec::new() };
    // (live.ini written again counts nothing the player waits for)
    crate::progress::aside(1.0, 1.0, || {
        for (game, groups) in &got { delivered(&d, game, groups); }
        for (game, groups) in &kept { ask_at_load(&d, game, groups); }
    });
    for (game, ..) in &late { if !crate::devtools::changes_wait(game) { crate::devtools::mark_toggled(game); } }
    let mut notes = Vec::new();
    for (game, groups) in &missed {
        let failed = crate::progress::aside(1.0, 1.0, || defer(&d, game, groups)).err();
        if !crate::launch::running(game) { continue; }
        // a reload would load the old live.ini, so don't promise the skin changes
        if let Some(e) = failed { notes.push(format!("Couldn't save the skin pick: {e}")); continue; }
        if crate::launch::loaded::runs_bare(game) { continue; }
        // the first time in a run the longer line (with why), after that a short one each time
        match crate::devtools::f10_note(&d, game) {
            Some(n) => notes.push(n),
            None => notes.push(waiting_line(&d, game, groups)),
        }
    }
    done();
    drop(d);
    for (game, picks) in &arrivals {
        let Some(id) = waits.remove(game.as_str()) else { continue };
        if let Some(was) = before.get(game) { watch_arrival(db, game, picks.clone(), was, id); } else { arriving(|l| l.retain(|a| a.2 != id)); }
    }
    for g in &games { crate::devtools::tell_waiting(g); }
    notes
}

/// The groups whose character is on screen as the game last saved it: their pages, and the mods that stand beside them.
fn groups_on_screen(db: &Db, game: &str) -> HashSet<u32> {
    let store = load(db, game);
    let Ok(imp) = crate::games::importer_dir(db, game) else { return HashSet::new() };
    let pages: HashSet<u32> = on_screen(&imp, &store.groups.iter().filter(|g| !g.solo).map(|g| g.n).collect::<Vec<_>>()).0.into_iter().collect();
    store.groups.iter().filter(|g| pages.contains(&g.n) || g.solo && g.slots.first().and_then(|s| crate::library::get(db, game, &s.mod_id).ok())
        .and_then(|m| m.character).and_then(|c| page_of(&store, &c)).is_some_and(|p| pages.contains(&p))).map(|g| g.n).collect()
}

/// What one message to the game takes, measured in Zenless Zone Zero.
const MESSAGE: std::time::Duration = std::time::Duration::from_millis(550);

/// This many messages take clearly longer than a reload that takes `load`.
fn load_is_shorter(messages: usize, load: std::time::Duration) -> bool { MESSAGE * messages as u32 > load * 3 / 2 }

/// The picks of a profile switch as one message: the profile, and the groups its list in the running game (`lists`) has
/// other than they are now (`now`: every group and what it shows). None when there is no switch among the picks, the
/// game has no such list, or it would save less than two messages.
fn as_profile(picks: &[(u32, u32)], now: &[(u32, u32)], lists: &HashMap<u32, HashMap<u32, u32>>) -> Option<(u32, Vec<(u32, u32)>)> {
    let profile = picks.iter().find(|p| p.0 == menu::PROFILE_MARK)?.1;
    let list = lists.get(&profile)?;
    let rest: Vec<(u32, u32)> = now.iter().copied().filter(|(g, slot)| match list.get(g) {
        Some(has) => has != slot,
        // a group from after the game's load: only when it was picked
        None => picks.iter().any(|p| p.0 == *g),
    }).collect();
    (rest.len() + 3 <= picks.len()).then_some((profile, rest))
}

// Groups whose keys were pressed and whose answer isn't in yet, each with the number of the wait for it (a later one has a
// bigger number). What the game saves for them meanwhile isn't a pick of the player's: it may just not have heard.
shared_list!(arriving, (String, u32, u64));

/// Picks were pressed for a game that says whether it got them. The number of the wait for that (`watch_arrival`).
fn expect(game: &str, picks: &[(u32, u32)]) -> Option<u64> {
    if cfg!(test) || std::env::var_os("GACHAMOD_NO_RELOAD").is_some() || saves_at(game).is_none() { return None; }
    Some(wait_for(game, picks))
}

fn wait_for(game: &str, picks: &[(u32, u32)]) -> u64 {
    static WAITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = WAITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    arriving(|l| l.extend(picks.iter().map(|(g, _)| (game.to_string(), *g, id))));
    id
}

/// The wait `id` for this group is over whatever the game says: a newer pick of it was pressed, or is about to be.
fn overtaken(game: &str, group: u32, id: u64) -> bool { arriving(|l| l.iter().any(|a| a.0 == game && a.1 == group && a.2 > id)) || queued(game, group) }

/// Where a running game that saves within a moment does it. None for one that saves once a minute: nothing can be told
/// from its file in time.
fn saves_at(game: &str) -> Option<PathBuf> {
    in_game_now(|l| l.iter().find(|s| s.game == game && s.config.every.is_some_and(|e| e <= SURE_SECS)).map(|s| s.config.importer.clone()))
}

/// Picks whose keys were pressed, and whether the game took them: what it saved for a group is still what it was before
/// (`was`) once it had time to save. A value that is neither is the player's own pick in the game. A group without a
/// saved value shows what live.ini starts it with, and picking just that saves nothing, so it can't be told.
fn lost(saved: &HashMap<String, f64>, was: &HashMap<String, f64>, picks: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let at = |v: &HashMap<String, f64>, g: u32| v.get(&format!("g{g}")).map(|v| v.round() as i64);
    picks.iter().copied().filter(|(g, slot)| at(saved, *g).is_some_and(|now| now != *slot as i64 && at(was, *g) == Some(now))).collect()
}

/// Look a moment later whether the game has the picks that were pressed, off this thread. A game that stood still for a
/// moment (the first load of a big mod) misses keys: they go in again, the third time with the game in front, and if it
/// misses that too, live.ini asks for them at the next load and the menu says they wait. A player who went to another
/// window gets them when they are back in the game. A newer pick of the same group ends the wait for the older one.
fn watch_arrival(db: &crate::db::Shared, game: &str, picks: Vec<(u32, u32)>, was: &HashMap<String, f64>, id: u64) {
    /// Whatever ends the wait, the game's saves count again after it.
    struct Expected(u64);
    impl Drop for Expected { fn drop(&mut self) { arriving(|l| l.retain(|a| a.2 != self.0)); } }
    let expected = Expected(id);
    let Some(imp) = saves_at(game) else { return };
    let (db, game, was) = (db.clone(), game.to_string(), was.clone());
    let _ = std::thread::Builder::new().name("gachamod-arrives".into()).spawn(move || {
        let _expected = expected;
        // a load that began meanwhile hears nothing, and takes the picks or gets them after it (`load_synced`)
        let reads = || crate::devtools::reloads::loading().contains(&game);
        let arrives = |picks: &[(u32, u32)]| within(ANSWER, || reads() || lost(&saved_values(&imp), &was, picks).iter().all(|p| overtaken(&game, p.0, id)));
        // a newer pick of the same group has its own look
        let still = || -> Vec<(u32, u32)> {
            let Ok(d) = db.lock() else { return Vec::new() };
            let store = load(&d, &game);
            lost(&saved_values(&imp), &was, &picks).into_iter().filter(|(g, s)| store.groups.iter().any(|x| x.n == *g && x.active == *s) && !overtaken(&game, *g, id)).collect()
        };
        let groups = |l: &[(u32, u32)]| l.iter().map(|p| p.0).collect::<Vec<_>>();
        let mut left = picks.clone();
        for again in 1..=3 {
            if arrives(&left) { return; }
            left = still();
            if left.is_empty() || !crate::launch::running(&game) { return; }
            if again == 3 { break; }
            crate::logs::warn(format!("{game} missed {} pick(s), pressing them again", left.len()));
            // a whole profile it didn't take: its lists aren't the ones gachamod thinks, until it saves their number
            if left.len() > 3 { in_game_now(|l| if let Some(s) = l.iter_mut().find(|s| s.game == game) { s.config.lists = Default::default(); }); }
            if again == 2 { in_game_now(|l| if let Some(s) = l.iter_mut().find(|s| s.game == game) { s.hears = Some(false); }); }
            let _one = TAPPING.lock().unwrap_or_else(|e| e.into_inner());
            for (g, slot) in &left {
                let old = || overtaken(&game, *g, id);
                if old() { continue; }
                if !player_is_here(&game) || matches!(deliver(&game, &number_steps(*g, *slot), true, &old), Ok(hands::Went::Cut)) {
                    if old() { continue; }
                    for (g, slot) in &left { queue_send(&game, *g, *slot); }
                    if let Ok(d) = db.lock() { ask_at_load(&d, &game, &groups(&left)); }
                    crate::devtools::tell_waiting(&game);
                    return;
                }
            }
        }
        if let Ok(d) = db.lock() { let _ = defer(&d, &game, &groups(&left)); }
        crate::devtools::tell_waiting(&game);
    });
}

/// Held picks: live.ini asks for them at the game's next load, so the player's own press of the reload key takes them
/// too. Unlike `defer` the game's files don't count as changed: the picks go in by keys once it is in front.
fn ask_at_load(db: &Db, game: &str, groups: &[u32]) {
    let mut store = load(db, game);
    for n in groups {
        if store.groups.iter().any(|g| g.n == *n) && !store.waiting.contains(n) { store.waiting.push(*n); }
    }
    if store.waiting.is_empty() { return; }
    // a new number: a load since the last one may have taken an older pick of the same group
    store.ask += 1;
    if save(db, game, &store).is_ok() { let _ = write_live_ini(db, game, &store); }
}

/// "Ellen Joe's skin changes after the game reloads its mods. Press F10 in the game".
fn waiting_line(db: &Db, game: &str, groups: &[u32]) -> String {
    let store = load(db, game);
    let names: Vec<&str> = store.groups.iter().filter(|g| groups.contains(&g.n)).map(|g| g.character.as_str()).collect();
    let who = match names.as_slice() {
        [] => "The skin".to_string(),
        [one] => format!("{one}'s skin"),
        [first, rest @ ..] => format!("{first}'s skin and {} more", rest.len()),
    };
    let key = crate::devtools::key_name(game);
    let manual = crate::devtools::keys_blocked(game) || !crate::devtools::auto_reload_on(db, game);
    if manual { format!("{who} changes after the game reloads mods. Press {key} in the game") }
    else { format!("{who} changes when you go back to the game") }
}

/// Picks the game didn't get: live.ini asks for them at its next load. With the game closed they go into its saved
/// values instead (`load_synced`).
fn defer(db: &Db, game: &str, groups: &[u32]) -> Result<()> {
    let mut store = load(db, game);
    for n in groups {
        if store.groups.iter().any(|g| g.n == *n) && !store.waiting.contains(n) { store.waiting.push(*n); }
    }
    if store.waiting.is_empty() { return Ok(()); }
    store.ask += 1;
    save(db, game, &store)?;
    write_live_ini(db, game, &store)?;
    crate::devtools::mark_changed(game);
    load_synced(db, game);
    Ok(())
}

/// Picks the game got from the keys: they no longer wait for a load.
fn delivered(db: &Db, game: &str, groups: &[u32]) {
    let mut store = load(db, game);
    let before = store.waiting.len();
    store.waiting.retain(|n| !groups.contains(n));
    if store.waiting.len() == before || save(db, game, &store).is_err() { return; }
    let _ = write_live_ini(db, game, &store);
}

// Tests press no keys: a tap reaches the game when a test on this thread says so.
thread_local! { pub(crate) static TEST_TAPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }


/// Press one key for the running game, `times` times, with these held (a mod's toggle, the reload key), as `deliver`
/// does.
pub(crate) fn press_key(game: &str, code: u32, held: &[u32], times: usize, bring: bool) -> Result<hands::Went> {
    let held: Vec<u16> = held.iter().map(|h| *h as u16).collect();
    let steps: Vec<hands::Step> = (0..times).flat_map(|_| hands::key_press(code as u16, &held)).collect();
    takes_keys_from_menu(game);
    let _one = TAPPING.lock().unwrap_or_else(|e| e.into_inner());
    deliver(game, &steps, bring, &|| false)
}

/// The keys that say a group (0: none, a command) and a number to live.ini, while Clear is held. The loader looks at
/// the keys once a frame, so each step waits a few frames. These waits are the ones tried in Zenless Zone Zero
/// (docs/ingame.md): a pick takes a little under half a second.
fn number_steps(group: u32, number: u32) -> Vec<hands::Step> {
    use hands::Step;
    const CLEAR: u16 = 0x0C;
    const F13: u16 = 0x7C;
    const F23: u16 = 0x86;
    const F24: u16 = 0x87;
    let mut out = vec![Step { down: vec![CLEAR], up: vec![], ms: 40 }];
    let mut enter = |v: u32, done: u16| {
        let bits: Vec<u16> = (0..BITS as u16).filter(|i| v >> i & 1 == 1).map(|i| F13 + i).collect();
        out.push(Step { down: bits.clone(), up: vec![], ms: 70 });
        out.push(Step { down: vec![done], up: vec![], ms: 70 });
        out.push(Step { down: vec![], up: std::iter::once(done).chain(bits.into_iter().rev()).collect(), ms: 60 });
    };
    if group > 0 { enter(group, F23); }
    enter(number, F24);
    out.push(Step { down: vec![], up: vec![CLEAR], ms: 0 });
    out
}

/// Keys pressed while gachamod's menu is in front reach this running game: its loader was told the menu's title before
/// the game loaded (`loader_settings`), and the game answered. The first time in a run this waits for that answer.
pub fn takes_keys_from_menu(game: &str) -> bool {
    may_hear(game).is_some() && heard(game).unwrap_or_else(|| ask_from_menu(game, true))
}

/// A message (`number_steps`) nobody wants any more ends before its last tap, and the game never hears of it.
fn unheard<'a>(steps: &'a [hands::Step], stop: &'a dyn Fn() -> bool) -> impl Fn(usize) -> bool + 'a { move |i| i + 3 <= steps.len() && stop() }

/// Press keys into the window in front, the game's or the menu's, unless `stop` ends it first (`unheard`).
fn press_now(game: &str, steps: &[hands::Step], stop: &dyn Fn() -> bool) -> hands::Went {
    hands::watch_over();
    hands::press_unless(&hands::Windows { pids: crate::launch::game_pids(&crate::launch::processes(), game) }, steps, &unheard(steps, stop))
}

/// The player is still in the game or in the menu over it, not in another window.
pub fn player_is_here(game: &str) -> bool {
    // (tests look at no real window)
    if cfg!(test) { return TEST_TAPS.with(|t| t.get()); }
    use hands::Desk;
    hands::Windows { pids: crate::launch::game_pids(&crate::launch::processes(), game) }.front() != hands::Front::Other
}

/// Press keys for the running game: from the menu over it when the loader takes them there, else with the game in
/// front, which it is brought to when `bring`. The caller holds TAPPING and asked `takes_keys_from_menu` before that.
fn deliver(game: &str, steps: &[hands::Step], bring: bool, stop: &dyn Fn() -> bool) -> Result<hands::Went> {
    #[cfg(test)]
    if let Some(went) = reload_tests::stand_in(steps, stop) { return Ok(went); }
    if cfg!(test) {
        if !bring { return Ok(hands::Went::Cut); }
        return if TEST_TAPS.with(|t| t.get()) { Ok(hands::Went::All) } else { Err(Error::Invalid("out of reach".into())) };
    }
    if std::env::var_os("GACHAMOD_NO_RELOAD").is_some() { return Ok(hands::Went::All); }
    let hears = may_hear(game).is_some() && heard(game) == Some(true);
    if !hears && !crate::devtools::in_front(game) {
        if !bring { return Ok(hands::Went::Cut); }
        crate::devtools::focus_game(game)?;
    }
    if stop() { return Ok(hands::Went::Cut); }
    Ok(press_now(game, steps, stop))
}

#[cfg(test)]
mod real_tests;
#[cfg(test)]
mod option_tests;
#[cfg(test)]
mod reload_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "[Constants]\r\nglobal persist $swap = 0\r\n\r\n[KeySwap]\r\ncondition = $active == 1\r\nkey = VK_DOWN\r\ntype = cycle\r\n$swap = 0,1\r\n\r\n\
[KeyPlain]\r\nkey = VK_UP\r\n$swap = 1\r\n\r\n[TextureOverrideBody]\r\nhash = 1a2b3c4d\r\nmatch_first_index = 0\r\nib = ResourceBodyIB\r\n; colour\r\nps-t0 = ResourceBodyDiffuse\r\n\
if $swap == 1\r\n  drawindexed = auto\r\nendif\r\n\r\n[TextureOverrideHead]\r\nhash = 5e6f7a8b\r\nvb0 = ResourceHead\r\n\r\n[ResourceBodyIB]\r\nfilename = Body.ib\r\n";

    #[test]
    fn wrap_gates_and_unwrap_restores() {
        let w = wrap(INI, 7, 3).unwrap().unwrap();
        assert!(w.contains("[TextureOverrideBody]\r\nhash = 1a2b3c4d\r\nmatch_first_index = 0\r\n; gachamod:begin\r\nrun = CommandList\\gachamod\\live\\Seen7\r\nif $\\gachamod\\live\\g7 == 3\r\nib = ResourceBodyIB\r\n; colour\r\n"));
        assert!(w.contains("  drawindexed = auto\r\nendif\r\nendif\r\n; gachamod:end\r\n\r\n[TextureOverrideHead]"));
        // no match_ key: the duplicate-hash warning is quieted
        assert!(w.contains("[TextureOverrideHead]\r\nhash = 5e6f7a8b\r\n; gachamod:added\r\nmatch_priority = 0\r\n; gachamod:begin\r\n"));
        assert!(w.contains("; gachamod:was condition = $active == 1\r\ncondition = ($active == 1) && $\\gachamod\\live\\g7 == 3 && $\\gachamod\\live\\open == 0\r\n"));
        assert!(w.contains("[KeyPlain]\r\n; gachamod:was -\r\ncondition = $\\gachamod\\live\\g7 == 3 && $\\gachamod\\live\\open == 0\r\nkey = VK_UP"));
        // resources and constants untouched
        assert!(w.contains("[ResourceBodyIB]\r\nfilename = Body.ib\r\n"));
        assert!(w.starts_with("[Constants]\r\nglobal persist $swap = 0\r\n"));
        // the settings moved above the gate, so taking it out restores every line (order aside)
        let back = unwrap(&w);
        let mut a: Vec<&str> = INI.lines().collect();
        let mut b: Vec<&str> = back.lines().collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
        // wrapping again with the same slot changes nothing (a scan checks gates this way)
        assert_eq!(wrap(&w, 7, 3).unwrap().unwrap(), w);
        // wrapping twice (another slot) is the same as once
        let again = wrap(&w, 7, 5).unwrap().unwrap();
        assert_eq!(again, wrap(INI, 7, 5).unwrap().unwrap());
        assert!(!again.contains("g7 == 3"));
    }

    #[test]
    fn buffer_sizes_stay_out_of_the_gate_and_take_the_largest() {
        let small = "[TextureOverrideBodyVertexLimitRaise]\nhash = DE6784E3\noverride_vertex_count = 2910\noverride_byte_stride = 40\n\n[TextureOverrideBody]\nhash = 11\nib = R\n";
        let big = "[TextureOverrideRaise]\nhash = de6784e3\noverride_vertex_count = 9000\noverride_byte_stride = 40\n\n[TextureOverrideOther]\nhash = 22\noverride_vertex_count = 5\n";
        let need = raises([small, big].into_iter());
        assert_eq!((need["de6784e3"], need["22"]), (9000, 5));
        // nothing to gate in a section that only sizes a buffer: its lines stay as settings, the count goes up
        let w = wrap_with(small, 1, 2, &need, false).unwrap().unwrap();
        assert!(w.contains("[TextureOverrideBodyVertexLimitRaise]\nhash = DE6784E3\n; gachamod:was override_vertex_count = 2910\noverride_vertex_count = 9000\noverride_byte_stride = 40\n; gachamod:added\nmatch_priority = 0\n"), "{w}");
        assert!(!w[..w.find("[TextureOverrideBody]").unwrap()].contains("gachamod:begin"));
        assert_eq!(unwrap(&w), small);
        // the one that already asks for the most is left as written, and the sizes read the same from gated text
        let w = wrap_with(big, 1, 3, &need, true).unwrap();
        assert!(w.is_none_or(|w| !w.contains("gachamod:was")));
        assert_eq!(raises([wrap_with(small, 1, 2, &need, false).unwrap().unwrap().as_str()].into_iter())["de6784e3"], 2910);
    }

    #[test]
    fn only_the_model_says_the_character_is_on_screen() {
        // a texture swap can show in the game's menus or on someone else: with the model there, it tells nothing
        let both = "[TextureOverrideBody]\nhash = 11\nmatch_first_index = 0\nib = R\ndrawindexed = auto\n\n[TextureOverridePosition]\nhash = 22\nvb0 = P\n\n\
[TextureOverrideIcon]\nhash = 33\nthis = Icon\n";
        assert!(has_mesh(both));
        let w = wrap(both, 4, 1).unwrap().unwrap();
        assert_eq!(w.matches("run = CommandList\\gachamod\\live\\Seen4").count(), 2, "{w}");
        assert!(w.contains("[TextureOverrideIcon]\nhash = 33\n; gachamod:added\nmatch_priority = 0\n; gachamod:begin\nif $\\gachamod\\live\\g4 == 1\nthis = Icon\n"), "{w}");
        assert_eq!(unwrap(&w), both);
        // a recolour has nothing else, so its textures still do
        let colours = "[TextureOverrideBodyDiffuse]\nhash = 44\nthis = D\n";
        assert!(!has_mesh(colours));
        assert!(wrap(colours, 4, 1).unwrap().unwrap().contains("; gachamod:begin\nrun = CommandList\\gachamod\\live\\Seen4\nif "));
        // in a mod whose model is in another ini, the texture ini says nothing either
        assert!(wrap_with(colours, 4, 1, &HashMap::new(), false).unwrap().unwrap().matches("Seen4").count() == 0);
        // a gate written by an older version with the line on every texture loses it at the next wrap
        let old = wrap(colours, 4, 1).unwrap().unwrap();
        assert!(!wrap_with(&old, 4, 1, &HashMap::new(), false).unwrap().unwrap().contains("Seen4"));
    }

    #[test]
    fn a_square_or_someone_elses_part_never_says_who_is_there() {
        // built like a real mod of hers: her body, the flat square of a sign she carries, a piece of another agent
        let ini = |extra: &str| format!("[TextureOverrideBodyIB]\nhash = b3c6ea5a\nmatch_first_index = 0\nib = R\ndrawindexed = auto\n\n\
[TextureOverrideSignIB]\nhash = 0b9bd38f\nib = S\ndrawindexed = 6,0,0\n\n[TextureOverrideCollarIB]\nhash = d44a8015\nhandling = skip\n\n{extra}");
        let text = ini("");
        let g = Gating { group: 4, slot: 1, parent: None, seen: Some(4) };
        let of = |who: &str, t: &str| wrap_gated(t, g, &HashMap::new(), &Tells::of("zzz", who, [t].into_iter()), None).unwrap().unwrap();
        let w = of("Sunna", &text);
        assert_eq!(w.matches("Seen4").count(), 1, "{w}");
        assert!(w.contains("[TextureOverrideBodyIB]\nhash = b3c6ea5a\nmatch_first_index = 0\n; gachamod:begin\nrun = CommandList\\gachamod\\live\\Seen4\nif "), "{w}");
        assert!(w.contains("[TextureOverrideSignIB]\nhash = 0b9bd38f\n; gachamod:added\nmatch_priority = 0\n; gachamod:begin\nif "), "{w}");
        assert!(!w.contains("Near4") && unwrap(&w) == text);
        // hashes nobody knows (a new character): two different ones in a frame, never one alone
        let new = "[TextureOverrideHairIB]\nhash = 11111111\nib = R\n\n[TextureOverrideHairPosition]\nhash = 22222222\nvb0 = P\n\n[TextureOverrideHairIB2]\nhash = 11111111\nmatch_first_index = 90\nib = R\n\n\
[TextureOverrideSignIB]\nhash = 0b9bd38f\nib = S\n";
        let w = of("Someone New", new);
        assert!(!w.contains("Seen4") && w.matches("near = 1\nrun = CommandList\\gachamod\\live\\Near4\n").count() == 2 && w.matches("near = 2\n").count() == 1, "{w}");
        assert_eq!(unwrap(&w), new);
        assert_eq!(of("Someone New", &w), w, "a second pass changes nothing");
        // only one: better than nothing
        assert!(of("Someone New", "[TextureOverrideHairIB]\nhash = 11111111\nib = R\n").contains("Seen4"));
        // a gate from before, with the line on the square too, loses it at the next scan
        let old = wrap_with(&text, 4, 1, &HashMap::new(), false).unwrap().unwrap();
        assert_eq!((old.matches("Seen4").count(), of("Sunna", &old).matches("Seen4").count()), (3, 1));
    }

    #[test]
    fn every_character_is_watched_with_a_mod_or_without() {
        let s = Store { groups: vec![GroupRec { n: 24, character: "Sunna".into(), active: 0, next: 5, slots: vec![], solo: false },
            GroupRec { n: 52, character: "Ellen Joe".into(), active: 0, next: 5, slots: vec![], solo: true }], ..Default::default() };
        let looks = &who::table("zzz").looks;
        let t = live_ini(&s, &MenuSettings::default(), &menu::Layout::new(1080), true, None, &[], looks, &Default::default());
        // hers go to her page
        assert!(t.contains("hash = 904ecd0f\r\nmatch_priority = 0\r\nrun = CommandListSeen24\r\n"));
        // Ellen has a group of its own but no page: her number
        let ellen = looks.iter().find(|l| l.name == "Ellen Joe").unwrap().n;
        assert!(t.contains(&format!("match_priority = 0\r\n$t{ellen} = time\r\n")) && t.contains(&format!("  if time - $t{ellen} < 0.5\r\n    $yn = {ellen}\r\n    run = CommandListWhoAdd\r\n")));
        // Endfield's loader wants the number of indices beside the hash
        let ef = live_ini(&Store::default(), &MenuSettings::default(), &menu::Layout::new(1080), true, None, &[], &who::table("ef").looks, &Default::default());
        assert!(ef.contains("hash = ddc92b8b\r\nmatch_index_count = 54816\r\nmatch_priority = 0\r\n") && !t.contains("match_index_count"));
        // nothing that draws, and no name twice
        let who = &t[t.find("; every character's own model").unwrap()..];
        for word in ["handling", "ib =", "draw", "vb0", "ps-t"] { assert!(!who.lines().any(|l| l.starts_with(word)), "{word}"); }
        let mut names: Vec<&str> = t.lines().filter(|l| l.starts_with('[')).collect();
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all);

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("d3dx_user.ini"), format!("[Constants]\n$\\gachamod\\live\\w1 = {ellen}\n$\\gachamod\\live\\w2 = 0\n$\\gachamod\\live\\o24 = 0\n")).unwrap();
        assert_eq!(others_on_screen(dir.path(), "zzz", &s), vec!["Ellen Joe".to_string()]);
    }

    #[test]
    fn the_character_seen_last_comes_first() {
        let dir = std::env::temp_dir().join(format!("gachamod-on-screen-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save = |last: u32| std::fs::write(dir.join("d3dx_user.ini"), format!("[Constants]\n$\\gachamod\\live\\o2 = 1\n$\\gachamod\\live\\o5 = 0\n$\\gachamod\\live\\o7 = 1\n$\\gachamod\\live\\last = {last}\n")).unwrap();
        save(7);
        assert_eq!(on_screen(&dir, &[2, 5, 7]), (vec![7, 2], Some(7)));
        // seen last but gone again: named, and the ones on screen keep the groups' order
        save(5);
        assert_eq!(on_screen(&dir, &[2, 5, 7]), (vec![2, 7], Some(5)));
        // a group that isn't there any more, or nobody seen yet
        save(9);
        assert_eq!(on_screen(&dir, &[2, 5, 7]), (vec![2, 7], None));
        save(0);
        assert_eq!(on_screen(&dir, &[2, 5, 7]).1, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_endif_that_closes_no_if_is_skipped() {
        // seen in a published mod: the loader skips the stray endif, and so does the gate
        let slip = "[TextureOverrideHairA]\nhash = 5eb66b57\nib = R\nendif\nrun = CommandList\\ZZMI\\SetTextures\ndrawindexed = 28722, 0, 0\n";
        let w = wrap(slip, 8, 6).unwrap().unwrap();
        assert!(w.contains("if $\\gachamod\\live\\g8 == 6\nib = R\n; gachamod:was endif\n; this endif closes no if, so the loader skips it\nrun = CommandList\\ZZMI\\SetTextures\ndrawindexed = 28722, 0, 0\nendif\n; gachamod:end\n"), "{w}");
        assert_eq!(unwrap(&w), slip);
        // a real if inside stays as it is
        let fine = "[TextureOverrideX]\nhash = 1\nif $a == 1\nib = R\nendif\nendif\ndrawindexed = auto\n";
        let w = wrap(fine, 1, 1).unwrap().unwrap();
        assert!(w.contains("if $a == 1\nib = R\nendif\n; gachamod:was endif\n"), "{w}");
        assert_eq!(unwrap(&w), fine);
    }

    #[test]
    fn bytes_round_trip() {
        let b: Vec<u8> = vec![b'a', 0xE4, 0xBD, 0xA0, 0xB0, b'\r', b'\n'];
        assert_eq!(to_bytes(&to_text(&b)), b);
    }

    #[test]
    fn menu_keys_are_the_players_to_pick() {
        let db = Db::memory().unwrap();
        let start = menu_settings(&db, "zzz");
        assert_eq!(start.binds, default_binds());
        assert_eq!(start.binds_of("show"), ["VK_RIGHT", "XB_DPAD_RIGHT", "VK_RETURN", "XB_A"]);
        // W and S move, and nothing else changes: a thing left out keeps its keys
        let mut binds = BTreeMap::new();
        binds.insert("up".to_string(), vec!["w".to_string(), "XB_DPAD_UP".to_string()]);
        binds.insert("down".to_string(), vec!["no_modifiers S".to_string(), "ctrl alt vk_j".to_string()]);
        let set = set_menu(&db, "zzz", &MenuSettings { binds, ..start.clone() }).unwrap();
        assert_eq!(set.binds["up"], ["W", "XB_DPAD_UP"]);
        assert_eq!(set.binds["down"], ["S", "ctrl alt J"]);
        assert_eq!(set.binds["show"], start.binds["show"]);
        assert_eq!(menu_settings(&db, "zzz"), set);
        // the hints name the first keyboard key, and with the controller off its buttons are gone
        assert_eq!(hint_keys(&set), menu::HintKeys { up: "W".into(), down: "S".into(), show: "\u{2192}".into(), back: "\u{2190}".into(), close: "F7".into(),
            pad: Some(Box::new(menu::HintKeys { up: "XB_DPAD_UP".into(), down: String::new(), show: "XB_A".into(), back: "XB_DPAD_LEFT".into(), close: "XB_B".into(), pad: None })) });
        assert_eq!(hint_keys(&MenuSettings { pad: false, ..set.clone() }).pad, None);
        let no_pad = MenuSettings { pad: false, ..set.clone() };
        assert_eq!(no_pad.binds_of("up"), ["W"]);
        assert!(no_pad.binds_of("close").is_empty() && no_pad.binds_of("open").is_empty());
        let s = Store { groups: vec![GroupRec { n: 2, character: "Ellen".into(), active: 4, next: 5, slots: vec![], solo: false }], ..Default::default() };
        let t = live_ini(&s, &MenuSettings { style: "game".into(), ..set.clone() }, &menu::Layout::new(1080), true, None, &[], &[], &Default::default());
        assert!(t.contains("[KeyMenuUp]\r\ncondition = $open == 1\r\nkey = W\r\nkey = XB_DPAD_UP\r\nrun = CommandListMenuUp\r\n") && !t.contains("VK_UP"));
        // in the style the player picked for it the menu stays open across a reload, and Esc closes it
        assert!(t.contains("global persist $open = 0\r\n") && !t.contains("post $open") && t.contains("key = VK_ESCAPE\r\n"), "{t}");
        // with the menu over the game the drawn one is never kept open: one left open by an older version closes at
        // the next load, and Esc and the menu's own key close whatever is there
        let over = live_ini(&s, &set, &menu::Layout::new(1080), true, None, &[], &[], &Default::default());
        assert!(over.contains("global $open = 0\r\n") && !over.contains("persist $open") && over.contains("post $open = 0\r\n"), "{over}");
        let close: String = over.split("[KeyMenuClose").skip(1).collect();
        assert!(close.contains("key = VK_ESCAPE\r\n") && close.contains("key = no_modifiers VK_F7\r\n") && !over.contains("[KeyMenuOpen]"), "{over}");
        // Esc the player gave another job keeps it
        let mut esc = set.clone();
        esc.binds.insert("back".into(), vec![ESC.into()]);
        assert_eq!(live_ini(&s, &esc, &menu::Layout::new(1080), true, None, &[], &[], &Default::default()).matches("VK_ESCAPE").count(), 0, "one character has no list to go back to");
        // a key can do one thing, the menu key included, and F10 stays the game's
        let two = |action: &str, key: &str| {
            let mut b = BTreeMap::new();
            b.insert(action.to_string(), vec![key.to_string()]);
            set_menu(&db, "zzz", &MenuSettings { binds: b, ..set.clone() }).unwrap_err().to_string()
        };
        assert!(two("show", "W").contains("W already moves up"));
        assert!(two("back", "VK_F7").contains("F7 already opens the menu"));
        assert!(two("back", "VK_F10").contains("F10 reloads"));
        assert!(two("open", "VK_F9").contains("keyboard key"));
        // no key at all is allowed, and the keys a menu starts with take the saved ones away
        let mut none = BTreeMap::new();
        none.insert("close".to_string(), Vec::new());
        assert!(set_menu(&db, "zzz", &MenuSettings { binds: none, ..set.clone() }).unwrap().binds["close"].is_empty());
        assert_eq!(set_menu(&db, "zzz", &MenuSettings::default()).unwrap().binds, default_binds());
        assert!(db.setting("zzz.liveMenuBinds").unwrap().is_none());
    }

    #[test]
    fn live_ini_reads_the_keys() {
        let s = Store { groups: vec![GroupRec { n: 2, character: "Ellen".into(), active: 4, next: 5, slots: vec![], solo: false }], ..Default::default() };
        let t = live_ini(&s, &MenuSettings::default(), &menu::Layout::new(1080), true, None, &[], &[], &Default::default());
        // with the menu over the game nothing opens the drawn one: no key of its own, and no number the app sends
        assert!(!t.contains("[KeyMenuOpen]") && !t.contains("$cv == 1\r\n"));
        // the number 3 with no group asks who is on screen, and a message cut short leaves no group behind
        assert!(t.contains("if $cg == 0 && $cv == 3\r\n  $told = $told + 1\r\n  $till = time + 15\r\nendif\r\n$cg = 0\r\n"), "{t}");
        assert!(t.contains("[KeyGachamodHold]\r\nkey = VK_CLEAR\r\ntype = hold\r\n$chold = 1\r\n") && t.contains("if $chold == 0\r\n  $cg = 0\r\nendif\r\n"));
        let direct = live_ini(&s, &MenuSettings { style: "game".into(), key: "Ctrl+Alt+M".into(), pad: false, ..Default::default() }, &menu::Layout::new(1080), true, None, &[], &[], &Default::default());
        assert!(direct.contains("[KeyMenuOpen]\r\nkey = ctrl alt no_shift no_windows M\r\nrun = CommandListMenuToggle"));
        let off = live_ini(&s, &MenuSettings { style: "off".into(), ..Default::default() }, &menu::Layout::new(1080), true, None, &[], &[], &Default::default());
        // a game that runs as administrator while the app doesn't: the app's key can't work, so the game binds it
        let alone = live_ini(&s, &MenuSettings::default(), &menu::Layout::new(1080), false, None, &[], &[], &Default::default());
        assert!(alone.contains("[KeyMenuOpen]\r\nkey = no_modifiers VK_F7\r\nkey = XB_LEFT_THUMB XB_RIGHT_THUMB\r\nrun = CommandListMenuToggle"));
        assert!(off.contains("[CommandListSeen2]") && !off.contains("CommandListMenuToggle"));
        assert!(t.contains("namespace = gachamod\\live\r\n"));
        assert!(t.contains("global persist $g2 = 4\r\n"));
        // ten held keys are the bits of a number, F23 keeps it as the group, F24 shows that slot of it
        assert!(t.contains("[KeyGachamodBit0]\r\nkey = VK_CLEAR VK_F13\r\ntype = hold\r\n$c0 = 1\r\n") && t.contains("[KeyGachamodBit9]\r\nkey = VK_CLEAR VK_F22\r\n"));
        assert!(t.contains("[CommandListGachamodNumber]\r\n$cv = $c0 + $c1 * 2 + $c2 * 4 + ") && t.contains(" + $c9 * 512\r\n"));
        assert!(t.contains("[KeyGachamodGroup]\r\nkey = VK_CLEAR VK_F23\r\nrun = CommandListGachamodGroup\r\n"));
        assert!(t.contains("[CommandListGachamodPick]\r\nrun = CommandListGachamodNumber\r\nif $cg == 2\r\n  $g2 = $cv\r\nendif\r\n"));
        assert!(!t.contains("cursor_screen"));
    }

    #[test]
    fn live_ini_has_the_key_list_when_a_sheet_exists() {
        let s = Store { groups: vec![GroupRec { n: 2, character: "Ellen".into(), active: 4, next: 5, slots: vec![SlotRec { slot: 4, mod_id: "m".into() }], solo: false }], waiting: vec![2], ask: 3, ..Default::default() };
        let kl = menu::KeyListIni { sheets: vec![menu::IniSheet { n: 2, slot: 4, h: 150 }], key: None, menu: vec!["XB_Y".into()] };
        let t = live_ini(&s, &MenuSettings::default(), &menu::Layout::new(1080), true, Some(&kl), &[], &[], &Default::default());
        assert!(t.contains("global $keys = 0\r\n") && !t.contains("global persist $keys"));
        // the waiting picks are still asked for first in [Present]
        assert!(t.contains("[Present]\r\nrun = CommandListGachamodAsked\r\nrun = CommandListGachamodOptions\r\nif $keys == 1\r\n  run = CommandListKeysFrame\r\nendif\r\n"));
        // no sheet, or the menu off: none of it
        let none = menu::KeyListIni { sheets: vec![], key: None, menu: vec!["XB_Y".into()] };
        assert!(!live_ini(&s, &MenuSettings::default(), &menu::Layout::new(1080), true, Some(&none), &[], &[], &Default::default()).contains("Keys"));
        assert!(!live_ini(&s, &MenuSettings { style: "off".into(), ..Default::default() }, &menu::Layout::new(1080), true, Some(&kl), &[], &[], &Default::default()).contains("Keys"));
    }

    #[test]
    fn a_save_that_fails_puts_back_what_was_written() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("gachamod.sqlite")).unwrap();
        let m_dir = dir.path().join("Mods").join("Ellen");
        std::fs::create_dir_all(&m_dir).unwrap();
        let (a, b) = (b"[TextureOverrideA]\r\nhash = 1\r\n".to_vec(), b"[TextureOverrideB]\r\nhash = 2\r\n".to_vec());
        std::fs::write(m_dir.join("a.ini"), &a).unwrap();
        std::fs::write(m_dir.join("b.ini"), &b).unwrap();
        let m = ModEntry { id: "m1".into(), name: "Ellen".into(), path: m_dir.to_string_lossy().into_owned(), ..Default::default() };
        let edits = vec![
            Edit { abs: m_dir.join("a.ini"), rel: "a.ini".into(), bytes: b"gated a".to_vec() },
            Edit { abs: m_dir.join("b.ini"), rel: "b.ini".into(), bytes: b"gated b".to_vec() },
        ];
        // b.ini can't be written: a.ini gets its bytes back, and no backup is left for a change that didn't happen
        let rw = std::fs::metadata(m_dir.join("b.ini")).unwrap().permissions();
        let mut ro = rw.clone();
        ro.set_readonly(true);
        std::fs::set_permissions(m_dir.join("b.ini"), ro).unwrap();
        assert!(write_edits(&db, "zzz", &m, &edits, "test").is_err());
        assert_eq!(std::fs::read(m_dir.join("a.ini")).unwrap(), a);
        assert_eq!(std::fs::read(m_dir.join("b.ini")).unwrap(), b);
        let backups = dir.path().join("backups");
        assert!(std::fs::read_dir(&backups).map_or(true, |mut d| d.next().is_none()), "a backup was left");
        // writable again: both are saved, with one backup holding both originals
        std::fs::set_permissions(m_dir.join("b.ini"), rw).unwrap();
        let done = write_edits(&db, "zzz", &m, &edits, "test").unwrap().unwrap();
        assert_eq!(std::fs::read(m_dir.join("b.ini")).unwrap(), b"gated b");
        assert_eq!(done.backup.files, vec!["a.ini".to_string(), "b.ini".to_string()]);
        assert_eq!(std::fs::read(backups.join(&done.backup.id).join("a.ini")).unwrap(), a);
    }

    #[test]
    fn the_loaders_settings_keep_a_copy_and_go_back() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("gachamod.sqlite")).unwrap();
        let imp = dir.path().join("ZZMI");
        std::fs::create_dir_all(imp.join("Mods")).unwrap();
        db.conn.execute("INSERT INTO game_paths (game, importer_dir, mods_dir) VALUES ('zzz', ?1, ?2)",
            [imp.to_string_lossy().into_owned(), imp.join("Mods").to_string_lossy().into_owned()]).unwrap();
        let ini = || std::fs::read_to_string(imp.join("d3dx.ini")).unwrap();
        let original = "[Loader]\r\ntarget = ZenlessZoneZero.exe\r\n\r\n[System]\r\nsettings_auto_save_interval = 60\r\n\r\n[Hunting]\r\nhunting = 0\r\n";
        std::fs::write(imp.join("d3dx.ini"), original).unwrap();
        // the older setting that turned quick saves off isn't read any more
        db.set_setting("zzz.liveFastSave", "0").unwrap();
        let live = Store { groups: vec![GroupRec { n: 1, character: "Ellen".into(), active: 1, next: 2, slots: vec![SlotRec { slot: 1, mod_id: "m".into() }], solo: false }], ..Default::default() };
        save(&db, "zzz", &live).unwrap();
        // an older loader doesn't know the title: only the interval changes
        loader_settings(&db, "zzz");
        assert_eq!(ini(), original.replace("= 60", "= 1"));
        assert!(!title_set(&imp));
        assert_eq!(std::fs::read_to_string(imp.join("d3dx.ini.gachamod.bak")).unwrap(), original);
        // one that knows it gets the menu's title in [System], once
        let name: Vec<u8> = hands::SETTING.encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(imp.join("d3d11.dll"), [b"MZ".as_slice(), &name, &[0, 0]].concat()).unwrap();
        loader_settings(&db, "zzz");
        assert_eq!(ini(), original.replace("= 60\r\n", &format!("= 1\r\n{} = {}\r\n", hands::SETTING, hands::TITLE_KEYS)));
        assert!(title_set(&imp));
        let now = ini();
        loader_settings(&db, "zzz");
        assert_eq!(ini(), now);
        // the last character left: everything goes back, and the copy is still the one from before the first change
        save(&db, "zzz", &Store::default()).unwrap();
        loader_settings(&db, "zzz");
        assert_eq!(ini(), original);
        assert_eq!(std::fs::read_to_string(imp.join("d3dx.ini.gachamod.bak")).unwrap(), original);
        assert!(!imp.join("d3dx.ini.gachamod-tmp").exists());
        // a title another program put there stays
        let theirs = original.replace("[System]\r\n", &format!("[System]\r\n{} = Some Manager\r\n", hands::SETTING));
        std::fs::write(imp.join("d3dx.ini"), &theirs).unwrap();
        save(&db, "zzz", &live).unwrap();
        loader_settings(&db, "zzz");
        assert!(ini().contains("= Some Manager\r\n") && !title_set(&imp));
    }

    #[test]
    fn a_game_has_only_what_its_ini_said_when_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let imp = dir.path().join("ZZMI");
        std::fs::create_dir_all(&imp).unwrap();
        let db = Db::memory().unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { importer_dir: Some(imp.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let dll: Vec<u8> = hands::SETTING.encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(imp.join("d3d11.dll"), dll).unwrap();
        std::fs::write(imp.join("d3dx.ini"), format!("[System]\nsettings_auto_save_interval = 1\n{} = {}\n", hands::SETTING, hands::TITLE_KEYS)).unwrap();
        let written = std::fs::metadata(imp.join("d3dx.ini")).unwrap().modified().unwrap();
        let has = |started| { let c = config_loaded(&db, "zzz", started); (c.every, c.quiet) };
        assert_eq!(has(Some(written + std::time::Duration::from_secs(5))), (Some(1), true));
        assert_eq!(has(Some(written - std::time::Duration::from_secs(5))), (None, false), "gachamod wrote it while the game ran");
        // Windows doesn't say when it started: the game's answer decides
        assert_eq!(has(None), (Some(1), true));
    }

    #[test]
    fn a_profile_switch_is_one_message_and_what_the_games_list_has_differently() {
        let lists = HashMap::from([(7, HashMap::from([(1, 2), (2, 0), (3, 5), (4, 1), (5, 0)])), (9, HashMap::new())]);
        let mark = (menu::PROFILE_MARK, 7);
        let picks = [(1, 2), (2, 0), (3, 5), (4, 1), mark];
        // group 5 wasn't picked: it shows none already, in the list too
        assert_eq!(as_profile(&picks, &[(1, 2), (2, 0), (3, 5), (4, 1), (5, 0)], &lists), Some((7, vec![])));
        // the profile's skin of group 3 changed since the game loaded, and group 5 would be set wrong by the list
        assert_eq!(as_profile(&[(1, 2), (2, 0), (3, 6), (4, 1), (8, 3), mark], &[(1, 2), (2, 0), (3, 6), (4, 1), (5, 0), (8, 3)], &lists), Some((7, vec![(3, 6), (8, 3)])));
        // no gain, no list, no switch: one by one
        assert_eq!(as_profile(&[(1, 2), mark], &[(1, 2), (2, 0), (3, 5), (4, 1), (5, 0)], &lists), None);
        assert_eq!(as_profile(&[(1, 2), (2, 0), (3, 5), (4, 1), (menu::PROFILE_MARK, 8)], &[(1, 2)], &lists), None);
        assert_eq!(as_profile(&[(1, 2), (2, 0), (3, 5), (4, 1)], &[(1, 2)], &lists), None);
    }

    #[test]
    fn live_ini_lists_what_each_profile_shows_and_shows_one_whole() {
        let s = Store { groups: vec![GroupRec { n: 2, character: "Ellen".into(), active: 4, next: 5, slots: vec![SlotRec { slot: 4, mod_id: "m".into() }], solo: false }], ..Default::default() };
        let profiles = [menu::IniProfile { id: 3, active: true, picks: vec![(2, 4), (11, 0)] }, menu::IniProfile { id: 12, active: false, picks: vec![(2, 0), (11, 7)] }];
        let ini = |style: &str| live_ini(&s, &MenuSettings { style: style.into(), ..Default::default() }, &menu::Layout::new(1080), true, None, &profiles, &[], &Default::default());
        let t = ini("window");
        assert!(t.contains("if $cg == 1022\r\n  $pp = $cv\r\n  run = CommandListMenuProfilePicks\r\n  $prof = $cv\r\nendif\r\n"), "{t}");
        let of = HashMap::from([(3, HashMap::from([(2, 4), (11, 0)])), (12, HashMap::from([(2, 0), (11, 7)]))]);
        assert_eq!(menu::listed_profiles(&t), menu::Lists { number: 0, of: of.clone() });
        // without the drawn menu's lists, or in an older file, nothing is listed
        assert!(menu::listed_profiles(&ini("off")).of.is_empty());
        assert!(menu::listed_profiles(&t.replace("$cg == 1022", "$cg == 1021")).of.is_empty());
        // with a number the message goes by it, so lists of another number don't answer to it
        let (a, b) = (menu::numbered(&t, 4242), menu::numbered(&t, 4243));
        assert!(a.contains("global persist $list = 0\r\npost $list = 4242\r\n") && !a.contains("$cg == 1022"), "{a}");
        let (la, lb) = (menu::listed_profiles(&a), menu::listed_profiles(&b));
        assert_eq!((la.number, &la.of, &lb.of), (4242, &of, &of));
        assert!(a.contains(&format!("if $cg == {}\r\n  $pp = $cv\r\n", la.group())) && !a.contains(&format!("$cg == {}\r\n", lb.group())) && la.group() > MAX_GROUPS);
        // the numbers alone ask for no reload
        assert_eq!(menu::steady(&a, true), menu::steady(&b, true));
    }

    #[test]
    fn a_pick_counts_as_lost_only_while_the_game_keeps_the_old_one() {
        let v = |g: i32| HashMap::from([("g4".to_string(), g as f64), ("g5".to_string(), 0.0)]);
        // group 4 showed slot 1, slot 3 was pressed
        assert_eq!(lost(&v(1), &v(1), &[(4, 3)]), vec![(4, 3)]);
        assert!(lost(&v(3), &v(1), &[(4, 3)]).is_empty());
        // the player picked another in the game's own menu meanwhile
        assert!(lost(&v(2), &v(1), &[(4, 3)]).is_empty());
        // the one that shows was picked again: nothing to save, nothing lost
        assert!(lost(&v(3), &v(3), &[(4, 3)]).is_empty());
        // a group the game never saved a value for: it may show just what was picked
        assert!(lost(&v(1), &v(1), &[(9, 2)]).is_empty());
    }

    #[test]
    fn the_first_live_character_brings_the_loaders_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mods = dir.path().join("ZZMI").join("Mods");
        for n in ["Maid", "DISABLED Bunny"] {
            let d = mods.join("Ellen Joe").join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("mod.ini"), INI).unwrap();
        }
        let ini = dir.path().join("ZZMI").join("d3dx.ini");
        std::fs::write(&ini, "[System]\nsettings_auto_save_interval = 60\n").unwrap();
        let db = Db::memory().unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { importer_dir: Some(dir.path().join("ZZMI").to_string_lossy().into_owned()), mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let chars = [crate::library::CharacterRef { name: "Ellen Joe".into(), ..Default::default() }];
        crate::library::characters_sync(&db, "zzz", &chars).unwrap();
        let db: crate::db::Shared = std::sync::Arc::new(std::sync::Mutex::new(db));
        crate::library::scan(&db, "zzz").unwrap();
        let every = || crate::gamecheck::d3dx_value(&std::fs::read_to_string(&ini).unwrap(), "settings_auto_save_interval").unwrap();
        assert_eq!(every(), "60");
        set_all(&db.lock().unwrap(), "zzz", true).unwrap();
        assert_eq!(every(), "1", "before the game starts, not at the next start of gachamod");
        set_all(&db.lock().unwrap(), "zzz", false).unwrap();
        assert_eq!(every(), "60");
    }

    #[test]
    fn who_is_on_screen_is_sure_once_the_game_answered() {
        let dir = tempfile::tempdir().unwrap();
        let save = |told: &str| std::fs::write(dir.path().join("d3dx_user.ini"), format!("[Constants]\n{told}$\\gachamod\\live\\o2 = 1\n")).unwrap();
        // a live.ini from before the questions: as good as the loader saves
        save("");
        std::fs::write(dir.path().join("d3dx.ini"), "[System]\nsettings_auto_save_interval = 60\n").unwrap();
        assert!(!answer_is_fresh("zzz", dir.path()));
        std::fs::write(dir.path().join("d3dx.ini"), "[System]\nsettings_auto_save_interval = 1\n").unwrap();
        assert!(answer_is_fresh("zzz", dir.path()));
        // with the questions, only an answer to the app's own counts
        save("$\\gachamod\\live\\told = 4\n");
        assert!(!answer_is_fresh("zzz", dir.path()));
        asked_at(|l| l.push(("zzz".into(), 4, std::time::Instant::now())));
        assert!(!answer_is_fresh("zzz", dir.path()), "asked, not answered yet");
        save("$\\gachamod\\live\\told = 5\n");
        assert!(answer_is_fresh("zzz", dir.path()));
        asked_at(|l| l[0].2 = std::time::Instant::now() - std::time::Duration::from_secs(menu::TELL_SECS as u64 + 1));
        assert!(!answer_is_fresh("zzz", dir.path()), "nobody asked again: it stopped telling");
    }

    #[test]
    fn picks_read_back_are_noted_once() {
        let groups = HashSet::from([2, 5]);
        note_game_picks("zzz", &groups);
        note_game_picks("zzz", &groups);
        note_game_picks("gi", &HashSet::from([2]));
        assert_eq!(game_picks(|l| l.len()), 3);
    }
}
