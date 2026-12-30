//! Profiles: one on/off list of a game's mods each (plus each mod's saved variable values), with a name, icon,
//! colour, banner and description. Owner: LIBRARY area (docs/spec.md, "Profiles").
//!
//! The profile in use is the game's state. Turning a mod on or off anywhere writes its row (`on_change`), and changing
//! its rows turns mods on or off. Another profile's rows change only that list: no files move until you switch to it.
//! Switching saves the outgoing profile's states and variable values (ini::user_vars), renames folders to match the
//! incoming one (library::apply_states, no one-skin rule) and writes its values back (ini::set_user_vars). A running
//! game writes its own over that file, so there it switches the values itself with the skins (live/options.rs); what
//! it can't, comes with one reload. Should the game close before that, they are written then (`pending_key`,
//! library::game_closed) or by the next scan. Until then d3dx_user.ini has another profile's, so switching away again
//! keeps the ones this profile had.
//!
//! A mod with no row in a profile is off in it (it was installed while another profile was in use). Removed mods keep
//! their rows, so a restore from the trash comes back on in the same profiles. Deleting the profile in use switches to
//! the next one first, so the game never runs on a list that isn't the one in use.
//!
//! Versions: before a change to which mods a profile has on (or to its saved values), the rows it had are kept in
//! `profile_versions`, the last 20 per profile. One or two mods turned on or off within ten minutes of the last such
//! change join it, so a run of clicks is one version. `restore_version` puts one back, keeping what it replaces as
//! another version; on the active profile that turns mods on and off and writes the values, like a switch.
//!
//! Deleted: a profile the user deletes (`delete_kept`) stays in `profile_trash` as a snapshot for `TRASH_DAYS`, its
//! versions too, so it can be restored after a restart (`deleted`, `restore_deleted`). `delete` keeps nothing: it takes
//! back what an import or an Undo made.

use crate::db::{now, Db};
use crate::error::{Error, Result};
use crate::ini::{self, VarValue};
use crate::model::{ModChange, ModEntry, Profile, ProfilePatch};
use crate::{games, launch, library};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

mod values;
pub(crate) use values::note_press;
pub(crate) use values::look as values_saved;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game TEXT NOT NULL,
    name TEXT NOT NULL,
    icon TEXT,
    color TEXT,
    banner TEXT,
    description TEXT,
    active INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (game, name)
);
CREATE TABLE IF NOT EXISTS profile_mods (
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    mod_id TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (profile_id, mod_id)
);
CREATE TABLE IF NOT EXISTS profile_vars (
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    mod_id TEXT NOT NULL,
    ini TEXT NOT NULL,
    var TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (profile_id, mod_id, ini, var)
);
CREATE TABLE IF NOT EXISTS profile_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id INTEGER NOT NULL,
    at INTEGER NOT NULL,
    why TEXT NOT NULL,
    mods TEXT NOT NULL,
    vars TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS profile_versions_by_profile ON profile_versions (profile_id, id);
CREATE TABLE IF NOT EXISTS profile_trash (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game TEXT NOT NULL,
    profile_id INTEGER NOT NULL,
    deleted_at INTEGER NOT NULL,
    data TEXT NOT NULL
);
";
pub fn migrate(db: &Db) -> Result<()> {
    // in-game hotkey per profile, like "Ctrl+Alt+1" (hotkeys.rs)
    if !db.has_column("profiles", "hotkey")? { db.conn.execute("ALTER TABLE profiles ADD COLUMN hotkey TEXT", [])?; }
    // place in the game's list after the user reordered it; NULL keeps creation order, after the placed ones
    if !db.has_column("profiles", "sort")? { db.conn.execute("ALTER TABLE profiles ADD COLUMN sort INTEGER", [])?; }
    // left out of the sidebar, Home and the menu over the game while it isn't in use
    if !db.has_column("profiles", "hidden")? { db.conn.execute("ALTER TABLE profiles ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0", [])?; }
    clear_old(db)?;
    // a deleted profile keeps its versions as long as it can be restored, and for the session, for Undo
    db.conn.execute("DELETE FROM profile_versions WHERE profile_id NOT IN (SELECT id FROM profiles) AND profile_id NOT IN (SELECT profile_id FROM profile_trash)", [])?;
    Ok(())
}

/// How a game's profiles are listed: the user's order first, then the rest (and new ones) by creation.
const ORDER: &str = "sort IS NULL, sort, created_at, id";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchReport {
    pub profile: Profile,
    pub change: ModChange,
    /// The running game loads its mods once for this switch, which takes about this many seconds.
    #[serde(default)]
    pub loads_secs: Option<u32>,
}

/// The setting that remembers a profile whose values still need writing (the game was running at the switch).
fn pending_key(game: &str) -> String { format!("{game}.profileVarsPending") }

const COLS: &str = "id, game, name, icon, color, banner, description, active, created_at, updated_at, hotkey, hidden";

fn read_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: r.get(0)?, game: r.get(1)?, name: r.get(2)?, icon: r.get(3)?, color: r.get(4)?, banner: r.get(5)?, description: r.get(6)?,
        active: r.get::<_, i64>(7)? != 0, mod_count: 0, created_at: r.get(8)?, updated_at: r.get(9)?, hotkey: r.get(10)?,
        hidden: r.get::<_, i64>(11)? != 0,
    })
}

fn with_count(db: &Db, mut p: Profile) -> Result<Profile> {
    p.mod_count = db.conn.query_row(
        "SELECT COUNT(*) FROM profile_mods pm JOIN mods m ON m.id = pm.mod_id WHERE pm.profile_id = ?1 AND pm.enabled = 1 AND m.game = ?2",
        params![p.id, p.game], |r| r.get::<_, i64>(0))?.max(0) as u32;
    Ok(p)
}

pub fn get(db: &Db, id: i64) -> Result<Profile> {
    let p = db.conn.query_row(&format!("SELECT {COLS} FROM profiles WHERE id = ?1"), [id], read_row).optional()?
        .ok_or_else(|| Error::Invalid("That profile isn't there anymore".into()))?;
    with_count(db, p)
}

pub(crate) fn active_id(db: &Db, game: &str) -> Result<Option<i64>> {
    Ok(db.conn.query_row("SELECT id FROM profiles WHERE game = ?1 AND active = 1 ORDER BY id LIMIT 1", [game], |r| r.get(0)).optional()?)
}

/// `name`, or "name (2)", "name (3)" ... when another profile of the game has it (any case).
fn free_name(db: &Db, game: &str, name: &str, except: Option<i64>) -> Result<String> {
    let base = name.trim();
    let base = if base.is_empty() { "Profile" } else { base };
    let taken = |n: &str| -> Result<bool> {
        Ok(db.conn.query_row("SELECT id FROM profiles WHERE game = ?1 AND lower(name) = lower(?2)", params![game, n], |r| r.get::<_, i64>(0))
            .optional()?.is_some_and(|id| Some(id) != except))
    };
    let mut cand = base.to_string();
    let mut n = 2;
    while taken(&cand)? { cand = format!("{base} ({n})"); n += 1; }
    Ok(cand)
}

/// None when the name was taken by now: the menus are read on a connection of their own at the start, and that makes profiles too.
fn insert(db: &Db, game: &str, name: &str, active: bool) -> Result<Option<i64>> {
    let t = now();
    let n = db.conn.execute("INSERT INTO profiles (game, name, active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4) ON CONFLICT DO NOTHING", params![game, name, active as i64, t])?;
    Ok((n > 0).then(|| db.conn.last_insert_rowid()))
}

/// A new profile under this name, or the next free one like it.
fn insert_free(db: &Db, game: &str, name: &str) -> Result<i64> {
    loop { if let Some(id) = insert(db, game, &free_name(db, game, name, None)?, false)? { return Ok(id); } }
}

/// Save every mod's state and the values of the mods that are on (and those kept for mods that are off) into a
/// profile: a new one, or one the player saves what is on into.
fn store_state(db: &Db, id: i64, game: &str) -> Result<()> { store(db, id, game, true) }

/// What the profile in use keeps when the player leaves it: the values as they are now. Which mods it has on is not
/// read from the library here: each change the player made is in its rows already (`on_change`). What the library shows
/// can be something else, a pick that never reached the game or a folder that couldn't be renamed, and saving that is
/// how mods of one profile got into another.
fn store_values(db: &Db, id: i64, game: &str) -> Result<()> { store(db, id, game, false) }

/// A mod whose values can't be read right now keeps the ones the profile had, and so does every mod of a profile whose
/// values still wait to be written: d3dx_user.ini has those of the profile before it. `states`: on and off too;
/// otherwise only a mod the profile has no row for gets one.
fn store(db: &Db, id: i64, game: &str, states: bool) -> Result<()> {
    let mods = library::list(db, game)?;
    if !states && active_id(db, game)? == Some(id) { note_difference(db, id, game, &mods)?; }
    let waits = db.setting(&pending_key(game))?.as_deref() == Some(id.to_string().as_str());
    let mut own = if waits { values::with_news(db, id, game)? } else { HashMap::new() };
    // d3dx_user.ini and the kept values are read once for every mod
    let importer = games::importer_dir(db, game).ok();
    let lines = importer.as_deref().and_then(|imp| ini::read_user_vars(imp).ok()).unwrap_or_default();
    let mut kept = kept_by_mod(db, game).unwrap_or_default();
    // what the running game keeps for each profile is read from there (`live::options::read`): the file's plain values are those of
    // whichever profile the game had when it saved
    let by_game = crate::live::options::kept_in_game(db, game);
    let before = profile_vars(db, id)?;
    let tx = db.conn.unchecked_transaction()?;
    for m in crate::progress::each(&mods) {
        let known = if states { "DO UPDATE SET enabled = excluded.enabled" } else { "DO NOTHING" };
        tx.execute(&format!("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3) ON CONFLICT(profile_id, mod_id) {known}"), params![id, m.id, m.enabled as i64])?;
        let left = kept.remove(&m.id).unwrap_or_default();
        let mut vals = match own.remove(&m.id) {
            // options set in gachamod since, which wait too
            Some(v) => values::with(v, left),
            None => saved_vars_of(m, importer.as_deref(), &lines, left),
        };
        for v in vals.iter_mut().filter(|v| by_game.contains(&(m.id.clone(), v.ini.to_lowercase(), v.var.to_lowercase()))) {
            if let Some(b) = before.get(&m.id).and_then(|l| l.iter().find(|b| values::same_var(b, v))) { v.value = b.value.clone(); }
        }
        // (most of a library never changes between two switches)
        let same = before.get(&m.id).is_some_and(|b| b.len() == vals.len() && vals.iter().all(|v| b.iter().any(|b| b.ini == v.ini && b.var == v.var && b.value == v.value)));
        if vals.is_empty() || same { continue; }
        tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1 AND mod_id = ?2", params![id, m.id])?;
        for v in vals {
            tx.execute("INSERT OR REPLACE INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, m.id, v.ini, v.var, v.value])?;
        }
    }
    tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    Ok(())
}

/// A line in the log when the library doesn't show what the profile in use lists. The list stands.
fn note_difference(db: &Db, id: i64, game: &str, mods: &[crate::model::ModEntry]) -> Result<()> {
    let listed = rows(db, id)?.mods.into_iter().map(|m| (m.mod_id, m.enabled)).collect::<HashMap<_, _>>();
    let names = |on: bool| mods.iter().filter(|m| m.enabled == on && listed.get(&m.id) == Some(&!on) && !(on && crate::live::stays_for(db, game, m, |o| listed.get(o) == Some(&true)))).map(|m| m.name.as_str()).collect::<Vec<_>>();
    let (on, off) = (names(true), names(false));
    if !on.is_empty() || !off.is_empty() {
        crate::logs::warn(format!("{game}: profile {id} keeps its list, the library shows something else: on {}, off {}", ini::oxford(&on, 12), ini::oxford(&off, 12)));
    }
    Ok(())
}

/// Every mod's kept values (library's `mod_vars`), by mod id.
fn kept_by_mod(db: &Db, game: &str) -> Result<HashMap<String, Vec<VarValue>>> {
    let mut st = db.conn.prepare("SELECT mod_id, ini, var, value FROM mod_vars WHERE game = ?1 ORDER BY mod_id, ini, var")?;
    let rows = st.query_map([game], |r| Ok((r.get::<_, String>(0)?, VarValue { ini: r.get(1)?, var: r.get(2)?, value: r.get(3)? })))?;
    let mut out: HashMap<String, Vec<VarValue>> = HashMap::new();
    for r in rows { let (m, v) = r?; out.entry(m).or_default().push(v); }
    Ok(out)
}

/// `library::saved_vars` from values read once: the file's values when the mod is on, with kept ones winning (unless
/// the player set them again since), or just the kept ones when it is off.
fn saved_vars_of(m: &crate::model::ModEntry, importer: Option<&std::path::Path>, lines: &ini::UserVarLines, kept: Vec<VarValue>) -> Vec<VarValue> {
    if !m.loaded() { return kept; }
    let kept = match importer {
        Some(imp) if !kept.is_empty() => ini::without_newer(imp, &m.rel_path, std::path::Path::new(&m.path), kept),
        _ => kept,
    };
    let mut out = importer.map(|imp| ini::user_vars_in(lines, imp, &m.rel_path)).unwrap_or_default();
    for k in kept {
        match out.iter_mut().find(|v| v.ini.eq_ignore_ascii_case(&k.ini) && v.var.eq_ignore_ascii_case(&k.var)) {
            Some(v) => v.value = k.value,
            None => out.push(k),
        }
    }
    out
}

/// The game's profiles. Creates "Default" (active, holding what is on now) when the game has none.
pub fn list(db: &Db, game: &str) -> Result<Vec<Profile>> {
    let none = db.conn.query_row("SELECT COUNT(*) FROM profiles WHERE game = ?1", [game], |r| r.get::<_, i64>(0))? == 0;
    if none {
        if let Some(id) = insert(db, game, "Default", true)? { crate::progress::aside(0.0, 0.0, || store_state(db, id, game))?; }
    } else if active_id(db, game)?.is_none() {
        // never leave a game without an active profile
        db.conn.execute("UPDATE profiles SET active = 1 WHERE id = (SELECT MIN(id) FROM profiles WHERE game = ?1)", [game])?;
    }
    let ps = {
        let mut st = db.conn.prepare(&format!("SELECT {COLS} FROM profiles WHERE game = ?1 ORDER BY {ORDER}"))?;
        let v = st.query_map([game], read_row)?.collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    ps.into_iter().map(|p| with_count(db, p)).collect()
}

/// The ids of a game's profiles in list order.
fn ordered_ids(db: &Db, game: &str) -> Result<Vec<i64>> {
    let mut st = db.conn.prepare(&format!("SELECT id FROM profiles WHERE game = ?1 ORDER BY {ORDER}"))?;
    let v = st.query_map([game], |r| r.get(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

/// Put a game's profiles in the order of `ids`. Its profiles missing from `ids` follow in their current order;
/// ids of other games and unknown ids are skipped. Returns the list.
pub fn reorder(db: &Db, game: &str, ids: &[i64]) -> Result<Vec<Profile>> {
    games::require_def(game)?;
    list(db, game)?;
    let current = ordered_ids(db, game)?;
    let mut order: Vec<i64> = Vec::with_capacity(current.len());
    for id in ids.iter().chain(&current) {
        if current.contains(id) && !order.contains(id) { order.push(*id); }
    }
    let tx = db.conn.unchecked_transaction()?;
    for (i, id) in order.iter().enumerate() {
        tx.execute("UPDATE profiles SET sort = ?1 WHERE id = ?2", params![i as i64, id])?;
    }
    tx.commit()?;
    list(db, game)
}

/// A new profile. `copy_from`: another profile's id to copy, or None to start from what is on now.
pub fn create(db: &Db, game: &str, name: &str, copy_from: Option<i64>) -> Result<Profile> {
    games::require_def(game)?;
    // make sure the game has its Default first, so the new one is never the only one
    list(db, game)?;
    let id = insert_free(db, game, name)?;
    match copy_from {
        Some(src) => {
            let s = get(db, src)?;
            let tx = db.conn.unchecked_transaction()?;
            tx.execute("UPDATE profiles SET icon = ?1, color = ?2, banner = ?3, description = ?4, updated_at = ?5 WHERE id = ?6",
                params![s.icon, s.color, s.banner, s.description, s.updated_at, id])?;
            tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) SELECT ?1, mod_id, enabled FROM profile_mods WHERE profile_id = ?2", params![id, src])?;
            tx.execute("INSERT INTO profile_vars (profile_id, mod_id, ini, var, value) SELECT ?1, mod_id, ini, var, value FROM profile_vars WHERE profile_id = ?2", params![id, src])?;
            tx.commit()?;
        }
        None => store_state(db, id, game)?,
    }
    get(db, id)
}

/// A new profile with the mods in `states` on or off (by id) and every other mod of the game as it is now. For
/// loadouts brought over from another manager (IMM's presets).
pub fn create_with(db: &Db, game: &str, name: &str, states: &HashMap<String, bool>) -> Result<Profile> {
    games::require_def(game)?;
    list(db, game)?;
    let mods = library::list(db, game)?;
    let id = insert_free(db, game, name)?;
    let tx = db.conn.unchecked_transaction()?;
    for m in &mods {
        let on = states.get(&m.id).copied().unwrap_or(m.enabled);
        tx.execute("INSERT OR REPLACE INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)", params![id, m.id, on as i64])?;
    }
    tx.commit()?;
    // its options are the ones set now
    store_values(db, id, game)?;
    get(db, id)
}

pub fn update(db: &Db, id: i64, patch: &ProfilePatch) -> Result<Profile> {
    let p = get(db, id)?;
    // a bad combo fails before anything is saved
    if let Some(h) = patch.hotkey.as_deref().map(str::trim).filter(|h| !h.is_empty()) { crate::hotkeys::normalize(h)?; }
    let text =|s: &Option<String>, old: &Option<String>| match s {
        Some(v) => { let t = v.trim(); (!t.is_empty()).then(|| t.to_string()) }
        None => old.clone(),
    };
    let name = match &patch.name {
        Some(n) if !n.trim().is_empty() => free_name(db, &p.game, n, Some(id))?,
        _ => p.name.clone(),
    };
    db.conn.execute("UPDATE profiles SET name = ?1, icon = ?2, color = ?3, banner = ?4, description = ?5 WHERE id = ?6", params![
        name, text(&patch.icon, &p.icon), text(&patch.color, &p.color), text(&patch.banner, &p.banner), text(&patch.description, &p.description), id,
    ])?;
    if let Some(h) = &patch.hotkey { crate::hotkeys::set_for_profile(db, id, Some(h))?; }
    if let Some(h) = patch.hidden { db.conn.execute("UPDATE profiles SET hidden = ?1 WHERE id = ?2", params![h as i64, id])?; }
    get(db, id)
}

/// Delete a profile for good. Deleting the one in use switches to the next one first (its mods turn on and off), and
/// the report says what changed; another profile's delete moves no files. The last profile of a game can't be deleted.
pub fn delete(db: &Db, id: i64) -> Result<Option<SwitchReport>> { remove(db, id, false) }

/// `delete`, but the profile can be restored for `TRASH_DAYS`.
pub fn delete_kept(db: &Db, id: i64) -> Result<Option<SwitchReport>> { remove(db, id, true) }

fn remove(db: &Db, id: i64, keep: bool) -> Result<Option<SwitchReport>> {
    let p = get(db, id)?;
    let all = list(db, &p.game)?;
    if all.len() <= 1 { return Err(Error::Conflict("This is the only profile. Make another one first, then delete this one".into())); }
    let switched = if p.active {
        let at = all.iter().position(|x| x.id == id).unwrap_or(0);
        // the next one down, else the one above; a hidden one only when there's no other
        let near: Vec<&Profile> = all[at + 1..].iter().chain(all[..at].iter().rev()).collect();
        match near.iter().find(|x| !x.hidden).or(near.first()) { Some(n) => Some(activate(db, n.id)?), None => None }
    } else { None };
    // read after the switch, which saved its values
    let kept = if keep { Some(serde_json::to_string(&snapshot(db, id)?)?) } else { None };
    let tx = db.conn.unchecked_transaction()?;
    if let Some(data) = kept {
        tx.execute("DELETE FROM profile_trash WHERE profile_id = ?1", [id])?;
        tx.execute("INSERT INTO profile_trash (game, profile_id, deleted_at, data) VALUES (?1, ?2, ?3, ?4)", params![p.game, id, now(), data])?;
    }
    tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profile_mods WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profiles WHERE id = ?1", [id])?;
    tx.commit()?;
    db.clear_setting(&without_key(id))?;
    if db.setting(&pending_key(&p.game))?.as_deref() == Some(id.to_string().as_str()) { db.clear_setting(&pending_key(&p.game))?; }
    Ok(switched)
}

/// A profile's option values by mod, for the running game (live/options.rs).
pub(crate) fn options(db: &Db, id: i64) -> HashMap<String, Vec<VarValue>> { profile_vars(db, id).unwrap_or_default() }
pub(crate) fn set_option(db: &Db, id: i64, mod_id: &str, v: &VarValue) { let _ = values::put(db, id, mod_id, std::slice::from_ref(v)); }
/// The game loaded the values that waited for the profile in use.
pub(crate) fn options_arrived(db: &Db, game: &str) { let _ = db.clear_setting(&pending_key(game)); }

fn profile_vars(db: &Db, id: i64) -> Result<HashMap<String, Vec<VarValue>>> {
    let mut st = db.conn.prepare("SELECT mod_id, ini, var, value FROM profile_vars WHERE profile_id = ?1 ORDER BY mod_id, ini, var")?;
    let rows = st.query_map([id], |r| Ok((r.get::<_, String>(0)?, VarValue { ini: r.get(1)?, var: r.get(2)?, value: r.get(3)? })))?;
    let mut out: HashMap<String, Vec<VarValue>> = HashMap::new();
    for r in rows { let (m, v) = r?; out.entry(m).or_default().push(v); }
    Ok(out)
}

/// Write a profile's values: into d3dx_user.ini for mods that are on, into the library's kept values for mods that
/// are off (they come back when the mod is turned on). Call only while the game is closed.
fn write_vars(db: &Db, id: i64, game: &str) -> Result<()> {
    let vars = profile_vars(db, id)?;
    if vars.is_empty() { return Ok(()); }
    let importer = games::importer_dir(db, game).ok();
    // the values of mods that are on go into d3dx_user.ini in one write
    let mut on: Vec<(String, Vec<VarValue>)> = Vec::new();
    for (mod_id, vals) in crate::progress::each(vars) {
        let Ok(m) = library::get(db, game, &mod_id) else { continue };
        if m.loaded() {
            on.push((m.rel_path, vals));
        } else {
            let _ = library::stash_vars(db, game, &mod_id, &vals);
        }
    }
    if let Some(imp) = &importer {
        let batch: Vec<(&str, &[VarValue])> = on.iter().map(|(rel, vals)| (rel.as_str(), vals.as_slice())).collect();
        ini::set_user_vars_many(imp, &batch)?;
    }
    Ok(())
}

pub fn activate(db: &Db, id: i64) -> Result<SwitchReport> {
    let p = get(db, id)?;
    let game = p.game.clone();
    let running = launch::running(&game);
    // a fix or an install from before waits for the player's own reload, and isn't this switch's to bring in
    let waited = crate::devtools::changes_wait(&game);

    // the outgoing profile keeps its list and the values as they are now. A pick made in the game's own menu that
    // wasn't seen yet is still its
    let was = active_id(db, &game)?;
    let out = was.filter(|&o| o != id);
    // (also the same one switched to again: what was toggled in it since stays)
    if let Some(was) = was {
        crate::live::catch_up(db, &game);
        values::look(db, &game);
        let before = rows(db, was)?;
        crate::progress::aside(0.0, 0.05, || store_values(db, was, &game))?;
        if out.is_some() {
            keep_version(db, was, "switch", &before)?;
            values::first_time(db, &game, was, id)?;
        }
    }
    let mark = |id: i64| db.conn.execute("UPDATE profiles SET active = (id = ?1) WHERE game = ?2", params![id, game]);
    mark(id)?;
    let change = match apply_mods(db, id, &game) {
        Ok(c) => c,
        Err(e) => {
            // no mod changed, so the profile before is still the one in use: with this one marked, the next switch
            // would save the other's mods into it
            if let Some(out) = out {
                mark(out)?;
                crate::live::profile_switched(db, &game);
            }
            return Err(e);
        }
    };
    let change = apply_vars(db, id, &game, running, out, change)?;
    if running { values::switched(db, &game, was, id)?; } else { values::done(db, &game); }
    // INGAME: the menu the game draws marks the profile in use on its Profiles page
    crate::progress::aside(1.0, 1.0, || crate::live::profile_switched(db, &game));
    let mut change = change;
    // mods that don't switch in game, or whose gates the game hasn't loaded: it would keep showing them as they were
    if running && crate::devtools::changes_wait(&game) {
        let late = crate::live::needs_reload(db, &game, &change.changed);
        if !waited || !late.is_empty() {
            crate::devtools::owe_reload(&game);
            if !crate::devtools::keys_blocked(&game) { change.notes.push(reload_reason(&late)); }
        }
    }
    Ok(SwitchReport { profile: get(db, id)?, change, loads_secs: None })
}

/// Why the running game reloads after a switch that is live for everything else.
fn reload_reason(names: &[String]) -> String {
    match names {
        [] => "The game reloads once to take in mods that changed while it ran".into(),
        [one] => format!("The game reloads once for {one}, which can't switch while you play"),
        [one, rest @ ..] => format!("The game reloads once for {one} and {} more that can't switch while you play", rest.len()),
    }
}

/// Turn the game's mods on and off to match profile `id`'s rows and write its values (or leave them waiting while
/// the game runs). A mod with no row is off.
fn apply_rows(db: &Db, id: i64, game: &str, running: bool) -> Result<ModChange> {
    let change = apply_mods(db, id, game)?;
    apply_vars(db, id, game, running, Some(id), change)
}

// ── libraries (RabbitFX, ORFix) in a profile ──

/// The libraries the player turned off in this profile while mods in it use them. Any other library that they or live mods use
/// stays on through a switch (`live::stays_for`).
fn without(db: &Db, id: i64) -> Vec<String> { db.setting_json(&without_key(id)).ok().flatten().unwrap_or_default() }
fn without_key(id: i64) -> String { format!("profile.{id}.withoutLibraries") }

/// The player turned these mods on or off in a profile. A library turned off while a mod that is on there uses it is
/// their choice; one that went off along with everything else isn't.
pub(crate) fn note_choice(db: &Db, id: i64, ids: &[String], on: bool) -> Result<()> {
    let p = get(db, id)?;
    let mods = library::list(db, &p.game)?;
    let on_there: std::collections::HashSet<String> = if p.active { mods.iter().filter(|m| m.enabled).map(|m| m.id.clone()).collect() } else { members(db, id)?.into_iter().collect() };
    let before = without(db, id);
    let mut list = before.clone();
    for m in mods.iter().filter(|m| ids.contains(&m.id)) {
        let Some(names) = crate::live::library_names(m) else { continue };
        list.retain(|x| *x != m.id);
        if !on && mods.iter().any(|o| on_there.contains(&o.id) && crate::live::uses(o, &names)) { list.push(m.id.clone()); }
    }
    if list == before { return Ok(()); }
    if list.is_empty() { db.clear_setting(&without_key(id)) } else { db.set_setting(&without_key(id), &serde_json::to_string(&list)?) }
}

/// `note_choice` for the profile in use.
pub(crate) fn note_choice_now(db: &Db, game: &str, ids: &[String], on: bool) {
    if let Ok(Some(id)) = active_id(db, game) { let _ = note_choice(db, id, ids, on); }
}

/// A library that stays on in a profile whatever its list says, and how many mods use it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StaysOn { pub mod_id: String, pub name: String, pub used_by: u32 }

/// The libraries that stay on in this profile because its mods use them, or ones that switch in game, for its page.
pub fn stays_on(shared: &crate::db::Shared, id: i64) -> Result<Vec<StaysOn>> {
    let (mods, live, off, on) = {
        let db = shared.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
        let p = get(&db, id)?;
        (library::list(&db, &p.game)?, crate::live::groups_by_mod(&db, &p.game), without(&db, id), members(&db, id)?.into_iter().collect::<std::collections::HashSet<String>>())
    };
    // the inis are read without the database
    let mut out = Vec::new();
    for m in mods.iter().filter(|m| m.ini_count > 0 && !off.contains(&m.id)) {
        let Some(names) = crate::live::library_names(m) else { continue };
        let used_by = mods.iter().filter(|o| o.id != m.id && (live.contains_key(&o.id) || on.contains(&o.id)) && crate::live::uses(o, &names)).count() as u32;
        if used_by > 0 { out.push(StaysOn { mod_id: m.id.clone(), name: m.name.clone(), used_by }); }
    }
    Ok(out)
}

// A profile's list is being put into the library on this thread: the library follows the list, never the other way
// round (a mod that couldn't go on stays on in the list).
thread_local! { static APPLYING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub(crate) fn applying() -> bool { APPLYING.with(|a| a.get()) }

struct Applying;
impl Applying { fn start() -> Self { APPLYING.with(|a| a.set(true)); Applying } }
impl Drop for Applying { fn drop(&mut self) { APPLYING.with(|a| a.set(false)); } }

/// The mods' part of `apply_rows`. An error means no mod changed (one that couldn't among others that did is a note).
fn apply_mods(db: &Db, id: i64, game: &str) -> Result<ModChange> {
    let _applying = Applying::start();
    let rows: HashMap<String, bool> = {
        let mut st = db.conn.prepare("SELECT mod_id, enabled FROM profile_mods WHERE profile_id = ?1")?;
        let v = st.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0)))?.collect::<std::result::Result<HashMap<_, _>, _>>()?;
        v
    };
    let mut offs = Vec::new();
    let mut ons = Vec::new();
    for m in library::list(db, game)? {
        if library::is_imm_rel(&m.rel_path) { continue; }
        let want = rows.get(&m.id).copied().unwrap_or(false);
        if want == m.enabled { continue; }
        if want { ons.push((m.id, true)); } else if without(db, id).contains(&m.id) || !crate::live::stays_for(db, game, &m, |o| rows.get(o) == Some(&true)) { offs.push((m.id, false)); }
    }
    offs.extend(ons);
    // the renames are the long part; the values after them are quick
    if offs.is_empty() { Ok(ModChange::default()) } else { crate::progress::part(0.05, 0.9, || library::apply_states(db, game, &offs)) }
}

/// The values' part of `apply_rows`, after the mods switched (`change`). `from`: another profile that was in use, or this one when it got
/// other values than it had (an older version put back).
fn apply_vars(db: &Db, id: i64, game: &str, running: bool, from: Option<i64>, mut change: ModChange) -> Result<ModChange> {
    let has_vars = db.conn.query_row("SELECT 1 FROM profile_vars WHERE profile_id = ?1 LIMIT 1", [id], |_| Ok(())).optional()?.is_some();
    // options set in gachamod for the profile before are saved in it (`store`), and never reach this one
    if has_vars && running {
        for (mod_id, vals) in profile_vars(db, id)? {
            if library::get(db, game, &mod_id).is_ok_and(|m| m.loaded()) { library::drop_kept(db, game, &mod_id)?; } else { let _ = library::stash_vars(db, game, &mod_id, &vals); }
        }
    }
    // the running game switches them itself, or takes what it can't with one reload
    let late = if has_vars && running { crate::live::options::missing(db, game, id, from) } else { Vec::new() };
    let waits = has_vars && !(running && late.is_empty() && crate::live::options::all_by_the_game(db, game));
    if !late.is_empty() {
        if crate::live::options::renew(db, game, late) {
            if !crate::devtools::changes_wait(game) { crate::devtools::mark_toggled(game); }
            crate::devtools::owe_reload(game);
        } else { change.notes.push("This profile's mod options come the next time the game starts, since switching in game is off".into()); }
    }
    // they wait until they are written, so a write that fails is tried again (`flush_pending`)
    if waits { db.set_setting(&pending_key(game), &id.to_string())?; } else { db.clear_setting(&pending_key(game))?; }
    if has_vars && !running {
        // the mods already switched, so a failed write is a note on the switch, not an error
        match crate::progress::aside(0.9, 1.0, || write_vars(db, id, game)) {
            Ok(()) => db.clear_setting(&pending_key(game))?,
            Err(e) => change.notes.push(format!("Couldn't write this profile's mod options: {e}")),
        }
    }
    if !running { crate::live::options::renew(db, game, Vec::new()); }
    Ok(change)
}

/// Save what is on now and the current variable values into a profile.
pub fn capture(db: &Db, id: i64) -> Result<Profile> {
    let p = get(db, id)?;
    let before = rows(db, id)?;
    store_state(db, id, &p.game)?;
    keep_version(db, id, "capture", &before)?;
    get(db, id)
}

/// Keep the active profile in step with a library change. Called by library after every change.
pub fn on_change(db: &Db, game: &str, change: &ModChange) -> Result<()> {
    if applying() { return Ok(()); }
    let Some(id) = active_id(db, game)? else { return Ok(()) };
    if change.changed.is_empty() { return Ok(()); }
    let before = rows(db, id)?;
    let listed: HashMap<&str, bool> = before.mods.iter().map(|m| (m.mod_id.as_str(), m.enabled)).collect();
    values::list_changed(db, game, change.changed.iter().filter(|m| listed.get(m.id.as_str()).copied().unwrap_or(false) != m.enabled).map(|m| &m.id));
    let tx = db.conn.unchecked_transaction()?;
    for m in &change.changed {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m.id, m.enabled as i64])?;
    }
    tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    keep_version(db, id, "live", &before)
}

/// Write the values a switch left waiting while the game ran, when it closes and on each scan with it closed. They
/// keep waiting when the write fails (another program has d3dx_user.ini open).
pub fn flush_pending(db: &Db, game: &str) -> Result<()> {
    if launch::running(game) { return Ok(()); }
    let Some(v) = db.setting(&pending_key(game))? else {
        values::closed(db, game);
        if let Some(others) = crate::live::options::left_with_others(db, game) {
            if let Some(id) = active_id(db, game)?.filter(|_| others) { write_vars(db, id, game)?; }
            crate::live::options::renew(db, game, Vec::new());
        }
        return Ok(());
    };
    if let Some(id) = v.parse::<i64>().ok().filter(|&id| get(db, id).is_ok_and(|p| p.active)) {
        values::settle(db, id, game)?;
        write_vars(db, id, game)?;
        crate::live::options::renew(db, game, Vec::new());
    }
    db.clear_setting(&pending_key(game))?;
    values::done(db, game);
    Ok(())
}

/// Whether the profile in use has this mod on, also one that isn't in the library yet.
pub(crate) fn wants(db: &Db, game: &str, mod_id: &str) -> Result<bool> {
    Ok(db.conn.query_row("SELECT 1 FROM profile_mods pm JOIN profiles p ON p.id = pm.profile_id WHERE p.game = ?1 AND p.active = 1 AND pm.mod_id = ?2 AND pm.enabled = 1",
        params![game, mod_id], |_| Ok(())).optional()?.is_some())
}

/// Mod ids a profile turns on (for exports).
pub fn members(db: &Db, id: i64) -> Result<Vec<String>> {
    let p = get(db, id)?;
    let mut st = db.conn.prepare(
        "SELECT pm.mod_id FROM profile_mods pm JOIN mods m ON m.id = pm.mod_id WHERE pm.profile_id = ?1 AND pm.enabled = 1 AND m.game = ?2 ORDER BY m.rel_path")?;
    let v = st.query_map(params![id, p.game], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

/// One mod's place in a profile, for snapshots.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotMod { pub mod_id: String, pub enabled: bool }

/// One saved option value of a mod in a profile, for snapshots.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotVar { pub mod_id: String, pub ini: String, pub var: String, pub value: String }

/// Everything about a profile, to put it back after a delete or an edit (undo). Mirrors `ProfileSnapshot` in
/// src/lib/api/library.ts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfileSnapshot {
    pub profile: Profile,
    pub mods: Vec<SnapshotMod>,
    pub vars: Vec<SnapshotVar>,
    /// Its place in the game's list (None: never reordered).
    #[serde(default)]
    pub sort: Option<i64>,
}

/// A profile with all its rows, including those of removed mods (they come back with a reinstall).
pub fn snapshot(db: &Db, id: i64) -> Result<ProfileSnapshot> {
    let profile = get(db, id)?;
    let Rows { mods, vars } = rows(db, id)?;
    let sort = db.conn.query_row("SELECT sort FROM profiles WHERE id = ?1", [id], |r| r.get(0))?;
    Ok(ProfileSnapshot { profile, mods, vars, sort })
}

/// Put a profile back from a snapshot: the same id when it is free, its name (numbered when another profile took it),
/// look, hotkey, place in the list, mods with their on/off flags and saved values. It comes back as a profile not in
/// use, even when it was: switching to it (`activate`) puts its mods back, as Undo of deleting it does. Returns it.
pub fn restore(db: &Db, snap: &ProfileSnapshot) -> Result<Profile> {
    let s = &snap.profile;
    games::require_def(&s.game)?;
    let name = free_name(db, &s.game, &s.name, None)?;
    let id_free = s.id > 0 && db.conn.query_row("SELECT 1 FROM profiles WHERE id = ?1", [s.id], |_| Ok(())).optional()?.is_none();
    let t = now();
    let (created, updated) = (if s.created_at > 0 { s.created_at } else { t }, if s.updated_at > 0 { s.updated_at } else { t });
    let tx = db.conn.unchecked_transaction()?;
    if id_free {
        tx.execute("INSERT INTO profiles (id, game, name, icon, color, banner, description, active, created_at, updated_at, sort, hidden) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?10, ?11)",
            params![s.id, s.game, name, s.icon, s.color, s.banner, s.description, created, updated, snap.sort, s.hidden as i64])?;
    } else {
        tx.execute("INSERT INTO profiles (game, name, icon, color, banner, description, active, created_at, updated_at, sort, hidden) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8, ?9, ?10)",
            params![s.game, name, s.icon, s.color, s.banner, s.description, created, updated, snap.sort, s.hidden as i64])?;
    }
    let id = tx.last_insert_rowid();
    // rows a deleted profile left behind under a reused id are not this one's
    tx.execute("DELETE FROM profile_mods WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1", [id])?;
    for m in crate::progress::each(&snap.mods) {
        tx.execute("INSERT OR REPLACE INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)", params![id, m.mod_id, m.enabled as i64])?;
    }
    for v in &snap.vars {
        tx.execute("INSERT OR REPLACE INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, v.mod_id, v.ini, v.var, v.value])?;
    }
    tx.commit()?;
    if let Some(h) = s.hotkey.as_deref().filter(|h| !h.trim().is_empty()) { let _ = crate::hotkeys::set_for_profile(db, id, Some(h)); }
    get(db, id)
}

// ── deleted profiles ──

/// How many days a deleted profile can be restored.
pub const TRASH_DAYS: i64 = 30;

/// A deleted profile that can still be restored. Mirrors `DeletedProfile` in src/lib/api/library.ts.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedProfile {
    /// For `restore_deleted`; not the profile's own id.
    pub id: i64,
    /// As it was. Its mod count is of the mods still installed.
    pub profile: Profile,
    pub deleted_at: i64,
    /// Days until it's gone for good, the one under way included.
    pub days_left: i64,
}

fn clear_old(db: &Db) -> Result<()> {
    db.conn.execute("DELETE FROM profile_trash WHERE deleted_at <= ?1", [now() - TRASH_DAYS * 86400])?;
    Ok(())
}

/// A game's deleted profiles, the last one deleted first. One that's back (Undo, or an import taken back) isn't in it.
pub fn deleted(db: &Db, game: &str) -> Result<Vec<DeletedProfile>> {
    clear_old(db)?;
    let here = {
        let mut st = db.conn.prepare("SELECT id FROM mods WHERE game = ?1")?;
        let v = st.query_map([game], |r| r.get::<_, String>(0))?.collect::<std::result::Result<std::collections::HashSet<_>, _>>()?;
        v
    };
    let mut st = db.conn.prepare("SELECT id, deleted_at, data FROM profile_trash
        WHERE game = ?1 AND profile_id NOT IN (SELECT id FROM profiles) ORDER BY deleted_at DESC, id DESC")?;
    let kept = st.query_map([game], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(kept.into_iter().filter_map(|(id, deleted_at, data)| {
        let snap: ProfileSnapshot = serde_json::from_str(&data).ok()?;
        let mod_count = snap.mods.iter().filter(|m| m.enabled && here.contains(&m.mod_id)).count() as u32;
        let left = deleted_at + TRASH_DAYS * 86400 - now();
        Some(DeletedProfile { id, profile: Profile { mod_count, ..snap.profile }, deleted_at, days_left: ((left + 86399) / 86400).clamp(1, TRASH_DAYS) })
    }).collect())
}

/// Put a deleted profile back, not in use, with its mods, options and versions. A hotkey another profile got since
/// stays with that one.
pub fn restore_deleted(db: &Db, id: i64) -> Result<Profile> {
    let data: String = db.conn.query_row("SELECT data FROM profile_trash WHERE id = ?1 AND profile_id NOT IN (SELECT id FROM profiles)", [id], |r| r.get(0)).optional()?
        .ok_or_else(|| Error::Invalid("That profile isn't there anymore".into()))?;
    let mut snap: ProfileSnapshot = serde_json::from_str(&data)?;
    if snap.profile.hotkey.as_deref().is_some_and(|h| !hotkey_free(db, &snap.profile.game, h)) { snap.profile.hotkey = None; }
    let back = restore(db, &snap)?;
    db.conn.execute("DELETE FROM profile_trash WHERE id = ?1", [id])?;
    Ok(back)
}

// ── profiles from a .gmod file (pack.rs) ──

/// The game's one profile when nothing was ever done with it: no mods, no look, no hotkey, the name it was made with. A
/// PC gachamod is new on has it.
pub(crate) fn untouched(db: &Db, game: &str) -> Result<Option<i64>> {
    let mut st = db.conn.prepare("SELECT id FROM profiles WHERE game = ?1")?;
    let ids = st.query_map([game], |r| r.get::<_, i64>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
    let &[id] = ids.as_slice() else { return Ok(None) };
    let p = get(db, id)?;
    let bare = p.name == "Default" && p.icon.is_none() && p.color.is_none() && p.banner.is_none() && p.description.is_none() && p.hotkey.is_none();
    Ok((bare && !rows(db, id)?.mods.iter().any(|m| m.enabled)).then_some(id))
}

/// The `untouched` profile goes once one of `made` is in use, and the one that wanted its name gets it.
pub(crate) fn give_way(db: &Db, old: i64, made: &[i64]) -> Result<()> {
    let was = get(db, old)?;
    if was.active || made.is_empty() { return Ok(()); }
    delete(db, old)?;
    let numbered = format!("{} (2)", was.name);
    for &id in made {
        if get(db, id)?.name.eq_ignore_ascii_case(&numbered) { update(db, id, &ProfilePatch { name: Some(was.name.clone()), ..Default::default() })?; }
    }
    Ok(())
}

/// A profile of this name ("Story", or "Story (2)" when the name was taken) that turns on exactly the mods `mods` does.
pub(crate) fn same_as(db: &Db, game: &str, name: &str, mods: &[SnapshotMod], but: Option<i64>) -> Result<Option<i64>> {
    let on = |mods: &[SnapshotMod]| mods.iter().filter(|m| m.enabled).map(|m| m.mod_id.clone()).collect::<std::collections::HashSet<_>>();
    let (name, want) = (name.trim().to_lowercase(), on(mods));
    let mut st = db.conn.prepare("SELECT id, name FROM profiles WHERE game = ?1 ORDER BY id")?;
    let all = st.query_map([game], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<std::result::Result<Vec<_>, _>>()?;
    for (id, n) in all {
        let n = n.to_lowercase();
        let numbered = n.strip_prefix(&name).and_then(|r| r.strip_prefix(" (")).and_then(|r| r.strip_suffix(')')).is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit()));
        if Some(id) != but && (n == name || numbered) && on(&rows(db, id)?.mods) == want { return Ok(Some(id)); }
    }
    Ok(None)
}

/// Of `others`, mods that are on in a profile, the ones that go off when `going` come on in it: the same character and
/// the same parts, unless the player keeps both on (library.rs has the rule for the mods in use). The second list may go
/// too: a mod without a `path` hasn't come yet, and nobody knows what it changes.
pub(crate) fn go_off(db: &Db, game: &str, going: &[ModEntry], others: &[ModEntry]) -> Result<(Vec<String>, Vec<String>)> {
    if db.setting(&format!("{game}.oneSkin"))?.as_deref() == Some("0") { return Ok(Default::default()); }
    let ignored = ini::ignored_pairs(db, game);
    let live = crate::live::groups_by_mod(db, game);
    let (mut sure, mut maybe) = (Vec::new(), Vec::new());
    for o in others.iter().filter(|o| o.parent.is_none() || !live.contains_key(&o.id)) {
        let Some(who) = o.character.as_deref() else { continue };
        // a sub-mod turns nothing off
        let near: Vec<&ModEntry> = going.iter().filter(|g| g.parent.is_none() && g.character.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(who))
            && g.root() != o.root() && !ignored.contains(&ini::pair_key(&g.id, &o.id))).collect();
        if near.iter().any(|g| !g.path.is_empty() && library::share_parts(g, o)) { sure.push(o.id.clone()); }
        else if near.iter().any(|g| g.path.is_empty()) { maybe.push(o.id.clone()); }
    }
    Ok((sure, maybe))
}

/// Put mods in the profile the player picked for them: on or off as `mods` says, with these options. The profile's other
/// mods stay as they are, but for the ones `go_off` finds. In the profile in use the mods that are here turn on; one that
/// still downloads only gets its row (`arrived` does the rest, with `came`, the one that has just landed). Returns the ids
/// that went off, and notes.
pub(crate) fn put_in(db: &Db, id: i64, mods: &[SnapshotMod], vars: &[SnapshotVar], came: Option<&str>) -> Result<(Vec<String>, Vec<String>)> {
    let p = get(db, id)?;
    let all = library::list(db, &p.game)?;
    let here: HashMap<&str, &ModEntry> = all.iter().map(|m| (m.id.as_str(), m)).collect();
    let before = rows(db, id)?;
    let was_on = before.on();
    let mut list = mods.to_vec();
    // a sub-mod shows only with its parent
    for q in mods.iter().filter(|m| m.enabled).filter_map(|m| here.get(m.mod_id.as_str())?.parent.as_deref()) {
        if here.contains_key(q) && !was_on.contains(q) && !list.iter().any(|m| m.mod_id == q) { list.push(SnapshotMod { mod_id: q.to_string(), enabled: true }); }
    }
    let named: std::collections::HashSet<&str> = list.iter().map(|m| m.mod_id.as_str()).collect();
    let on: Vec<ModEntry> = list.iter().filter(|m| m.enabled).filter_map(|m| here.get(m.mod_id.as_str())).map(|m| (*m).clone()).collect();
    let mut off = Vec::new();
    // nothing goes off for mods that were all on in it before
    if !p.active && on.iter().any(|m| !was_on.contains(m.id.as_str()) || came == Some(m.id.as_str())) {
        let others: Vec<ModEntry> = all.iter().filter(|m| was_on.contains(m.id.as_str()) && !named.contains(m.id.as_str())).cloned().collect();
        off = go_off(db, &p.game, &on, &others)?.0;
    }
    let tx = db.conn.unchecked_transaction()?;
    let row = |mod_id: &str, on: bool| tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
        ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, mod_id, on as i64]);
    // what is here in the profile in use gets its row as it turns on
    for m in list.iter().filter(|m| !p.active || !here.contains_key(m.mod_id.as_str())) { row(&m.mod_id, m.enabled)?; }
    for m in &off { row(m, false)?; }
    for v in vars {
        tx.execute("INSERT OR REPLACE INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)", params![id, v.mod_id, v.ini, v.var, v.value])?;
    }
    tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    keep_version(db, id, "edit", &before)?;
    let ids: Vec<String> = on.iter().map(|m| m.id.clone()).collect();
    let mut notes = Vec::new();
    if p.active && on.iter().any(|m| !m.enabled) {
        let c = library::set_enabled_with(db, &p.game, &ids, true, None)?;
        off = c.changed.iter().filter(|m| !m.enabled && !named.contains(m.id.as_str()) && here.get(m.id.as_str()).is_some_and(|w| w.enabled)).map(|m| m.id.clone()).collect();
        notes = c.notes.into_iter().filter(|n| n.starts_with("Couldn't")).collect();
    }
    note_choice(db, id, &ids, true)?;
    Ok((off, notes))
}

/// Which profiles have a mod on that the player put in `picked` and that has finished downloading: that one, and the one in
/// use (a copy of it). None when `picked` is deleted by now, or the mod was turned off in it. Asked before the mod goes in
/// the library: it lands off, which the profile in use notes down.
pub(crate) fn waiting_for(db: &Db, game: &str, picked: i64, mod_id: &str) -> Result<Vec<i64>> {
    let mut ids = vec![picked];
    ids.extend(active_id(db, game)?.filter(|&a| a != picked));
    let mut out = Vec::new();
    for id in ids { if rows(db, id)?.on().contains(mod_id) { out.push(id); } }
    Ok(out)
}

/// That mod is in the library: on in these profiles as `put_in` does it. `beside`: mods of the same character that came
/// with it and stay on next to it.
pub(crate) fn arrived(db: &Db, profiles: &[i64], mod_id: &str, beside: &[String]) -> Result<()> {
    for &id in profiles {
        let now = rows(db, id)?;
        let on = now.on();
        let mods: Vec<SnapshotMod> = std::iter::once(mod_id).chain(beside.iter().map(String::as_str).filter(|b| on.contains(b))).map(|m| SnapshotMod { mod_id: m.to_string(), enabled: true }).collect();
        put_in(db, id, &mods, &[], Some(mod_id))?;
    }
    Ok(())
}

/// The picked profile as it was before an import, for its Undo: `gone` (the import's mods) leave it, and what the import
/// turned off is on again. Mods that came since stay as they are.
pub(crate) fn back_to(db: &Db, was: &ProfileSnapshot, gone: &[String]) -> Result<()> {
    let id = was.profile.id;
    let Ok(p) = get(db, id) else { return Ok(()) };
    let before = rows(db, id)?;
    let tx = db.conn.unchecked_transaction()?;
    for m in gone {
        tx.execute("DELETE FROM profile_mods WHERE profile_id = ?1 AND mod_id = ?2", params![id, m])?;
        tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1 AND mod_id = ?2", params![id, m])?;
    }
    for m in &was.mods {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m.mod_id, m.enabled as i64])?;
    }
    tx.commit()?;
    keep_version(db, id, "edit", &before)?;
    if p.active { apply_mods(db, id, &p.game)?; }
    Ok(())
}

/// A mod's saved options in the game's profiles, written before it was here, follow its inis to where they are now.
pub(crate) fn rename_inis(db: &Db, game: &str, mod_id: &str, at: impl Fn(&str) -> Option<String>) -> Result<()> {
    let mut st = db.conn.prepare("SELECT DISTINCT v.ini FROM profile_vars v JOIN profiles p ON p.id = v.profile_id WHERE p.game = ?1 AND v.mod_id = ?2")?;
    let all = st.query_map(params![game, mod_id], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
    for ini in all {
        let Some(to) = at(&ini).filter(|t| *t != ini) else { continue };
        db.conn.execute("UPDATE OR REPLACE profile_vars SET ini = ?1 WHERE mod_id = ?2 AND ini = ?3 AND profile_id IN (SELECT id FROM profiles WHERE game = ?4)", params![to, mod_id, ini, game])?;
    }
    Ok(())
}

/// Mods became the parts of the first of them (library/parts.rs `merge`), `parts` with each one's id and its folder in there.
/// A profile that had one of them on has the whole on, and what it saved of their options comes along.
pub(crate) fn combined(db: &Db, game: &str, parts: &[(String, String)]) -> Result<()> {
    let Some((lead, _)) = parts.first() else { return Ok(()) };
    let tx = db.conn.unchecked_transaction()?;
    for (id, folder) in parts {
        tx.execute("UPDATE OR REPLACE profile_vars SET mod_id = ?1, ini = ?2 || '/' || ini WHERE mod_id = ?3 AND profile_id IN (SELECT id FROM profiles WHERE game = ?4)",
            params![lead, folder, id, game])?;
        if id == lead { continue; }
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) SELECT profile_id, ?1, enabled FROM profile_mods WHERE mod_id = ?2 AND profile_id IN (SELECT id FROM profiles WHERE game = ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = MAX(enabled, excluded.enabled)", params![lead, id, game])?;
        tx.execute("DELETE FROM profile_mods WHERE mod_id = ?1 AND profile_id IN (SELECT id FROM profiles WHERE game = ?2)", params![id, game])?;
    }
    tx.commit()?;
    Ok(())
}

/// No profile of the game has this hotkey.
pub(crate) fn hotkey_free(db: &Db, game: &str, combo: &str) -> bool {
    db.conn.query_row("SELECT 1 FROM profiles WHERE game = ?1 AND hotkey = ?2 LIMIT 1", params![game, combo], |_| Ok(())).optional().is_ok_and(|x| x.is_none())
}

/// Turn mods on or off in a profile without switching to it. For the profile in use their files are renamed, for
/// another one only its rows change. No other mod changes either way: the window asks about a character's other mods
/// first, and an Undo or Redo can come once the profile is in use. Ids that aren't mods of the profile's game are
/// skipped.
pub fn set_mods(db: &Db, id: i64, mod_ids: &[String], on: bool) -> Result<SwitchReport> {
    let p = get(db, id)?;
    let known: std::collections::HashSet<String> = library::list(db, &p.game)?.into_iter().map(|m| m.id).collect();
    let ids: Vec<String> = mod_ids.iter().filter(|m| known.contains(*m)).cloned().collect();
    if ids.is_empty() && !mod_ids.is_empty() {
        return Err(Error::Invalid("Those mods aren't in the library anymore. Rescan to refresh the list".into()));
    }
    let mut change = ModChange::default();
    if p.active {
        change = library::apply_states(db, &p.game, &ids.iter().map(|m| (m.clone(), on)).collect::<Vec<_>>())?;
    } else {
        let before = rows(db, id)?;
        let tx = db.conn.unchecked_transaction()?;
        for m in &ids {
            tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                        ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m, on as i64])?;
        }
        tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
        tx.commit()?;
        keep_version(db, id, "edit", &before)?;
        crate::live::options::refresh(db, &p.game);
    }
    note_choice(db, id, &ids, on)?;
    Ok(SwitchReport { profile: get(db, id)?, change, loads_secs: None })
}

// ── versions ──

/// Earlier versions kept per profile.
pub const KEEP_VERSIONS: i64 = 20;
/// One or two mods changed this soon after the last such change join its version (seconds).
const JOIN_SECS: i64 = 600;

/// A profile's rows, to compare and keep.
#[derive(Debug, Clone, Default, PartialEq)]
struct Rows { mods: Vec<SnapshotMod>, vars: Vec<SnapshotVar> }

impl Rows {
    fn on(&self) -> std::collections::BTreeSet<&str> { self.mods.iter().filter(|m| m.enabled).map(|m| m.mod_id.as_str()).collect() }
}

fn rows(db: &Db, id: i64) -> Result<Rows> {
    let mods = {
        let mut st = db.conn.prepare("SELECT mod_id, enabled FROM profile_mods WHERE profile_id = ?1 ORDER BY mod_id")?;
        let v = st.query_map([id], |r| Ok(SnapshotMod { mod_id: r.get(0)?, enabled: r.get::<_, i64>(1)? != 0 }))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    let vars = {
        let mut st = db.conn.prepare("SELECT mod_id, ini, var, value FROM profile_vars WHERE profile_id = ?1 ORDER BY mod_id, ini, var")?;
        let v = st.query_map([id], |r| Ok(SnapshotVar { mod_id: r.get(0)?, ini: r.get(1)?, var: r.get(2)?, value: r.get(3)? }))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    Ok(Rows { mods, vars })
}

/// Keep `before` as an earlier version of profile `id` when the mods it has on or its saved values differ now.
/// `why` names what changed it: "live" (mods turned on or off while it's active), "edit" (its list changed from its
/// page), "switch", "capture" or "restore". A "live" or "edit" change of one or two mods is kept as "toggle", and
/// joins the newest version when that is a "toggle" from the last ten minutes; a bigger one is kept as "mods".
fn keep_version(db: &Db, id: i64, why: &str, before: &Rows) -> Result<()> {
    let after = rows(db, id)?;
    let moved = before.on().symmetric_difference(&after.on()).count();
    let same_vars = before.vars == after.vars;
    if moved == 0 && same_vars { return Ok(()); }
    let small = matches!(why, "live" | "edit") && same_vars && moved <= 2;
    let why = if small { "toggle" } else if matches!(why, "live" | "edit") { "mods" } else { why };
    if small {
        let last: Option<(String, i64)> = db.conn.query_row(
            "SELECT why, at FROM profile_versions WHERE profile_id = ?1 ORDER BY id DESC LIMIT 1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        if last.is_some_and(|(w, at)| w == "toggle" && now() - at < JOIN_SECS) { return Ok(()); }
    }
    let json = |e: serde_json::Error| Error::Db(format!("Couldn't save the profile's version: {e}"));
    db.conn.execute("INSERT INTO profile_versions (profile_id, at, why, mods, vars) VALUES (?1, ?2, ?3, ?4, ?5)", params![
        id, now(), why, serde_json::to_string(&before.mods).map_err(json)?, serde_json::to_string(&before.vars).map_err(json)?,
    ])?;
    db.conn.execute("DELETE FROM profile_versions WHERE profile_id = ?1 AND id NOT IN
                     (SELECT id FROM profile_versions WHERE profile_id = ?1 ORDER BY id DESC LIMIT ?2)", params![id, KEEP_VERSIONS])?;
    Ok(())
}

/// An earlier version of a profile, newest first in `versions`. Mirrors `ProfileVersion` in src/lib/api/types.ts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileVersion {
    pub id: i64,
    pub profile_id: i64,
    /// When the change that replaced it was made (unix seconds).
    pub at: i64,
    /// What replaced it: "toggle" (one or two mods), "mods" (more), "switch" (values saved when switching away),
    /// "capture" (the mods on now saved into it) or "restore" (an earlier version put back).
    pub why: String,
    /// Installed mods on in it.
    pub mods: u32,
    /// Installed mods that went in after it, and that came out, by name.
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// Saved option values changed after it.
    pub options: bool,
}

fn read_version(r: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, i64, i64, String, String, String)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
}
const VERSION_COLS: &str = "id, profile_id, at, why, mods, vars";

fn parse_rows(mods: &str, vars: &str) -> Result<Rows> {
    let bad = |e: serde_json::Error| Error::Db(format!("A saved version of the profile can't be read: {e}"));
    Ok(Rows { mods: serde_json::from_str(mods).map_err(bad)?, vars: serde_json::from_str(vars).map_err(bad)? })
}

/// A profile's earlier versions, newest first, each with what changed after it (up to the next one, or now).
pub fn versions(db: &Db, id: i64) -> Result<Vec<ProfileVersion>> {
    let p = get(db, id)?;
    let names: HashMap<String, String> = library::list(db, &p.game)?.into_iter().map(|m| (m.id, m.name)).collect();
    let kept = {
        let mut st = db.conn.prepare(&format!("SELECT {VERSION_COLS} FROM profile_versions WHERE profile_id = ?1 ORDER BY id DESC"))?;
        let v = st.query_map([id], read_version)?.collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    let mut newer = rows(db, id)?;
    let mut out = Vec::with_capacity(kept.len());
    for (vid, pid, at, why, mods, vars) in kept {
        let Ok(this) = parse_rows(&mods, &vars) else { continue };
        let (was, now_on) = (this.on(), newer.on());
        let named = |set: Vec<&&str>| -> Vec<String> {
            let mut v: Vec<String> = set.into_iter().filter_map(|m| names.get(*m).cloned()).collect();
            v.sort_by_key(|n| n.to_lowercase());
            v
        };
        out.push(ProfileVersion {
            id: vid, profile_id: pid, at, why,
            mods: was.iter().filter(|m| names.contains_key(**m)).count() as u32,
            added: named(now_on.difference(&was).collect()),
            removed: named(was.difference(&now_on).collect()),
            options: this.vars != newer.vars,
        });
        newer = this;
    }
    Ok(out)
}

/// Put an earlier version of a profile back: its mods on and off and its saved values. Mods it doesn't name (installed
/// since) keep their place. What it replaces is kept as another version, so this can be undone the same way. On the
/// active profile the mods turn on and off and the values are written (or wait for the game to close).
pub fn restore_version(db: &Db, version: i64) -> Result<SwitchReport> {
    let (_, id, _, _, mods, vars) = db.conn.query_row(&format!("SELECT {VERSION_COLS} FROM profile_versions WHERE id = ?1"), [version], read_version)
        .optional()?.ok_or_else(|| Error::Invalid("That version of the profile isn't kept anymore".into()))?;
    let p = get(db, id)?;
    let then = parse_rows(&mods, &vars)?;
    // the active profile's values as they are in the game now, so the version kept below can bring them back
    if p.active { crate::progress::aside(0.0, 0.05, || store_values(db, id, &p.game))?; }
    let before = rows(db, id)?;
    let tx = db.conn.unchecked_transaction()?;
    for m in &then.mods {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m.mod_id, m.enabled as i64])?;
        tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1 AND mod_id = ?2", params![id, m.mod_id])?;
    }
    for v in &then.vars {
        tx.execute("INSERT OR REPLACE INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, v.mod_id, v.ini, v.var, v.value])?;
    }
    tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    keep_version(db, id, "restore", &before)?;
    let change = if p.active {
        // every mod has a row from above, so the mods the version doesn't name keep their state
        let running = launch::running(&p.game);
        let done = apply_rows(db, id, &p.game, running)?;
        if running { values::put_back(db, &p.game, id)?; } else { values::done(db, &p.game); }
        done
    } else {
        crate::live::options::renew(db, &p.game, Vec::new());
        ModChange::default()
    };
    Ok(SwitchReport { profile: get(db, id)?, change, loads_secs: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ps: &[Profile]) -> Vec<i64> { ps.iter().map(|p| p.id).collect() }

    #[test]
    fn profiles_keep_the_users_order() {
        let db = Db::memory().unwrap();
        let game = games::GAMES[0].id;
        let a = list(&db, game).unwrap()[0].id;
        let b = create(&db, game, "B", None).unwrap().id;
        let c = create(&db, game, "C", None).unwrap().id;
        assert_eq!(ids(&list(&db, game).unwrap()), vec![a, b, c]);

        assert_eq!(ids(&reorder(&db, game, &[c, a, b]).unwrap()), vec![c, a, b]);
        assert_eq!(ids(&list(&db, game).unwrap()), vec![c, a, b]);

        // a new profile lands last
        let d = create(&db, game, "D", None).unwrap().id;
        assert_eq!(ids(&list(&db, game).unwrap()), vec![c, a, b, d]);

        // missing ids follow in their order; unknown ids and other games' ids are skipped
        let other = games::GAMES[1].id;
        let x = list(&db, other).unwrap()[0].id;
        assert_eq!(ids(&reorder(&db, game, &[d, 9999, x, b, d]).unwrap()), vec![d, b, c, a]);
        assert_eq!(ids(&list(&db, other).unwrap()), vec![x]);

        // undo of a delete puts the profile back in its place
        let snap = snapshot(&db, b).unwrap();
        assert_eq!(snap.sort, Some(1));
        delete(&db, b).unwrap();
        assert_eq!(ids(&list(&db, game).unwrap()), vec![d, c, a]);
        assert_eq!(restore(&db, &snap).unwrap().id, b);
        assert_eq!(ids(&list(&db, game).unwrap()), vec![d, b, c, a]);
    }

    #[test]
    fn a_deleted_profile_can_be_restored_after_a_restart_for_30_days() {
        let dir = std::env::temp_dir().join(format!("gachamod-test-profile-trash-{}-{}", std::process::id(), library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.sqlite");
        let game = "zzz";
        let mods = |db: &Db, id: i64| { let s = snapshot(db, id).unwrap(); (s.mods, s.vars, s.sort) };
        let (b, c, had) = {
            let db = Db::open(&file).unwrap();
            list(&db, game).unwrap();
            let b = create(&db, game, "B", None).unwrap().id;
            let c = create(&db, game, "C", None).unwrap().id;
            reorder(&db, game, &[b, c]).unwrap();
            update(&db, b, &ProfilePatch { hotkey: Some("Ctrl+Alt+1".into()), color: Some("#ff8800".into()), hidden: Some(true), ..Default::default() }).unwrap();
            db.conn.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, 'm1', 1), (?1, 'm2', 0)", [b]).unwrap();
            db.conn.execute("INSERT INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, 'm1', 'mod.ini', 'hat', '1')", [b]).unwrap();
            db.conn.execute("INSERT INTO profile_versions (profile_id, at, why, mods, vars) VALUES (?1, 1, 'mods', '[]', '[]'), (?2, 1, 'mods', '[]', '[]')", params![b, c]).unwrap();
            let had = mods(&db, b);
            assert!(delete_kept(&db, b).unwrap().is_none());
            // what an import or an Undo takes back isn't kept
            delete(&db, c).unwrap();
            assert_eq!(deleted(&db, game).unwrap().iter().map(|d| d.profile.id).collect::<Vec<_>>(), [b]);
            assert!(deleted(&db, "gi").unwrap().is_empty());
            (b, c, had)
        };

        let db = Db::open(&file).unwrap();
        let d = deleted(&db, game).unwrap();
        assert_eq!((d.len(), d[0].profile.name.as_str(), d[0].days_left), (1, "B", 30));
        let kept = |id: i64| db.conn.query_row("SELECT COUNT(*) FROM profile_versions WHERE profile_id = ?1", [id], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((kept(b), kept(c)), (1, 0));
        // another profile took its key and its name meanwhile: both stay there
        let other = create(&db, game, "B", None).unwrap().id;
        update(&db, other, &ProfilePatch { hotkey: Some("Ctrl+Alt+1".into()), ..Default::default() }).unwrap();
        let back = restore_deleted(&db, d[0].id).unwrap();
        assert_eq!((back.id, back.name.as_str(), back.active, back.hidden, back.hotkey, back.color.as_deref()), (b, "B (2)", false, true, None, Some("#ff8800")));
        assert_eq!(get(&db, other).unwrap().hotkey.as_deref(), Some("Ctrl+Alt+1"));
        assert_eq!(mods(&db, b), had);
        assert!(deleted(&db, game).unwrap().is_empty());
        assert!(restore_deleted(&db, d[0].id).is_err(), "only once");

        // Undo of the delete puts it back from its own snapshot: it's off the list, and can't come back twice
        let snap = snapshot(&db, b).unwrap();
        delete_kept(&db, b).unwrap();
        let again = deleted(&db, game).unwrap()[0].id;
        restore(&db, &snap).unwrap();
        assert!(deleted(&db, game).unwrap().is_empty() && restore_deleted(&db, again).is_err());

        // a day before the end it's there, at 30 days it's gone, at the next start too
        delete_kept(&db, b).unwrap();
        db.conn.execute("UPDATE profile_trash SET deleted_at = ?1", [now() - 29 * 86400 - 60]).unwrap();
        assert_eq!(deleted(&db, game).unwrap()[0].days_left, 1);
        db.conn.execute("UPDATE profile_trash SET deleted_at = ?1", [now() - 30 * 86400]).unwrap();
        drop(db);
        let db = Db::open(&file).unwrap();
        let left = |t: &str| db.conn.query_row(&format!("SELECT COUNT(*) FROM {t} WHERE profile_id = ?1"), [b], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((left("profile_trash"), left("profile_versions")), (0, 0));
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_the_one_in_use_goes_to_one_that_shows() {
        let db = Db::memory().unwrap();
        let game = "zzz";
        let a = list(&db, game).unwrap()[0].id;
        let b = create(&db, game, "B", None).unwrap().id;
        let c = create(&db, game, "C", None).unwrap().id;
        let hide = |id: i64, on: bool| update(&db, id, &ProfilePatch { hidden: Some(on), ..Default::default() }).unwrap().hidden;
        assert!(hide(b, true));
        // a change to something else leaves it hidden
        assert!(update(&db, b, &ProfilePatch { name: Some("Bee".into()), ..Default::default() }).unwrap().hidden);
        assert_eq!(delete_kept(&db, a).unwrap().unwrap().profile.id, c);
        // the only other one is hidden
        assert_eq!(delete_kept(&db, c).unwrap().unwrap().profile.id, b);
        assert!(!hide(b, false));
    }

    /// A temporary Mods folder for "zzz" with one mod per name, scanned. Removed when dropped.
    struct Tree { root: std::path::PathBuf, mods: std::path::PathBuf }
    impl Drop for Tree { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }
    fn tree(tag: &str, names: &[&str]) -> (Tree, crate::db::Shared, Vec<String>) {
        let root = std::env::temp_dir().join(format!("gachamod-test-profiles-{tag}-{}-{}", std::process::id(), library::new_id()));
        let mods = root.join("ZZMI").join("Mods");
        for n in names {
            let d = mods.join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("mod.ini"), "[TextureOverrideBody]\nhash = 0011aabb\n").unwrap();
        }
        let db = Db::memory().unwrap();
        games::save_paths(&db, "zzz", &games::GamePaths {
            importer_dir: Some(root.join("ZZMI").to_string_lossy().into_owned()),
            mods_dir: Some(mods.to_string_lossy().into_owned()),
            ..Default::default()
        }).unwrap();
        let shared = std::sync::Arc::new(std::sync::Mutex::new(db));
        let list = library::scan(&shared, "zzz").unwrap();
        let ids = names.iter().map(|n| list.iter().find(|m| m.name == *n).unwrap_or_else(|| panic!("no mod {n}")).id.clone()).collect();
        (Tree { root, mods }, shared, ids)
    }
    fn names(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn versions_are_kept_joined_capped_and_restored() {
        let (_t, db, m) = tree("versions", &["Alpha", "Beta", "Gamma", "Delta", "Echo"]);
        let d = db.lock().unwrap();
        list(&d, "zzz").unwrap();
        let two = create(&d, "zzz", "Two", None).unwrap().id;
        assert!(versions(&d, two).unwrap().is_empty());

        // one mod out: the version before it, with what changed since
        set_mods(&d, two, &m[0..1], false).unwrap();
        let v = versions(&d, two).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].why.as_str(), v[0].mods, v[0].removed.clone(), v[0].added.len(), v[0].options), ("toggle", 5, names(&["Alpha"]), 0, false));

        // another small change soon after joins it; a bigger one is a version of its own
        set_mods(&d, two, &m[1..2], false).unwrap();
        assert_eq!(versions(&d, two).unwrap()[0].removed, names(&["Alpha", "Beta"]));
        set_mods(&d, two, &m[2..5], false).unwrap();
        let v = versions(&d, two).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].why.as_str(), v[0].mods, v[0].removed.clone()), ("mods", 3, names(&["Delta", "Echo", "Gamma"])));
        assert_eq!((v[1].mods, v[1].removed.clone()), (5, names(&["Alpha", "Beta"])));
        assert!(members(&d, two).unwrap().is_empty());

        // putting the first one back keeps what it replaced, so that can be put back the same way
        let r = restore_version(&d, v[1].id).unwrap();
        assert!(r.change.changed.is_empty(), "another profile moves no files");
        assert_eq!(members(&d, two).unwrap().len(), 5);
        let v = versions(&d, two).unwrap();
        assert_eq!((v[0].why.as_str(), v[0].mods, v[0].added.len()), ("restore", 0, 5));
        restore_version(&d, v[0].id).unwrap();
        assert!(members(&d, two).unwrap().is_empty());

        // a small change after a while is a version of its own
        d.conn.execute("UPDATE profile_versions SET at = at - 3600", []).unwrap();
        set_mods(&d, two, &m[0..1], true).unwrap();
        set_mods(&d, two, &m[1..2], true).unwrap();
        d.conn.execute("UPDATE profile_versions SET at = at - 3600", []).unwrap();
        set_mods(&d, two, &m[2..3], true).unwrap();
        let v = versions(&d, two).unwrap();
        assert_eq!(v.iter().map(|x| x.why.as_str()).collect::<Vec<_>>(), vec!["toggle", "toggle", "restore", "restore", "mods", "toggle"]);
        assert_eq!(v[0].added, names(&["Gamma"]));
        assert_eq!(v[1].added, names(&["Alpha", "Beta"]));

        // deleting and putting the profile back keeps them
        let snap = snapshot(&d, two).unwrap();
        delete(&d, two).unwrap();
        assert_eq!(restore(&d, &snap).unwrap().id, two);
        assert_eq!(versions(&d, two).unwrap().len(), 6);

        // only the last 20 stay
        for i in 0..30 { set_mods(&d, two, &m[2..5], i % 2 == 0).unwrap(); }
        assert_eq!(versions(&d, two).unwrap().len(), KEEP_VERSIONS as usize);

        // a version that's gone says so
        assert!(restore_version(&d, -1).is_err());
    }

    #[test]
    fn a_mod_a_profile_has_no_row_for_is_off_in_it() {
        let (t, db, m) = tree("no-row", &["Alpha", "Beta"]);
        let home = { let d = db.lock().unwrap(); list(&d, "zzz").unwrap()[0].id };
        let other = { let d = db.lock().unwrap(); create(&d, "zzz", "Other", None).unwrap().id };
        // installed (on) while Home is in use: Home has it on, Other never had it
        let d = t.mods.join("Gamma");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("mod.ini"), "[TextureOverrideBody]
hash = 0011aabb
").unwrap();
        library::scan(&db, "zzz").unwrap();
        let d = db.lock().unwrap();
        let gamma = library::list(&d, "zzz").unwrap().into_iter().find(|x| x.name == "Gamma").unwrap().id;
        assert!(members(&d, home).unwrap().contains(&gamma));
        assert!(!members(&d, other).unwrap().contains(&gamma));

        activate(&d, other).unwrap();
        assert!(t.mods.join("DISABLED Gamma").is_dir(), "off in Other");
        assert!(t.mods.join("Alpha").is_dir() && t.mods.join("Beta").is_dir());
        activate(&d, home).unwrap();
        assert!(t.mods.join("Gamma").is_dir(), "back on in Home");
        assert_eq!(members(&d, home).unwrap().len(), m.len() + 1);
    }

    #[test]
    fn a_library_stays_on_where_a_mod_calls_it() {
        let (t, db, m) = tree("library", &["Alpha", "Beta"]);
        let put = |mod_: &str, text: &str| { std::fs::create_dir_all(t.mods.join(mod_)).unwrap(); std::fs::write(t.mods.join(mod_).join("mod.ini"), text).unwrap(); };
        put("Alpha", "[TextureOverrideBody]\nhash = 0011aabb\nib = ResourceBody\nrun = CommandList\\GlowFX\\Clear\n");
        let make = |name: &str, on: &str| { let d = db.lock().unwrap(); create_with(&d, "zzz", name, &m.iter().map(|x| (x.clone(), x == on)).collect()).unwrap().id };
        let (with, without) = (make("With", &m[0]), make("Without", &m[1]));
        // it came after both profiles were made, so neither lists it
        put("GlowFX", "namespace = GlowFX\n[CommandListClear]\nx = 0\n");
        let lib = library::scan(&db, "zzz").unwrap().into_iter().find(|x| x.library.is_some()).unwrap();
        assert_eq!((lib.name.as_str(), lib.library.as_deref()), ("GlowFX", Some("GlowFX")));
        activate(&db.lock().unwrap(), with).unwrap();
        assert!(t.mods.join("GlowFX").is_dir(), "Alpha is on here and calls it");
        assert_eq!(stays_on(&db, with).unwrap().iter().map(|s| (s.name.as_str(), s.used_by)).collect::<Vec<_>>(), [("GlowFX", 1)]);
        activate(&db.lock().unwrap(), without).unwrap();
        assert!(t.mods.join("DISABLED GlowFX").is_dir(), "nothing that is on calls it");
        assert!(stays_on(&db, without).unwrap().is_empty());
    }

    #[test]
    fn a_switch_that_fails_leaves_both_profiles_as_they_were() {
        let (t, db, m) = tree("switch-fails", &["Alpha", "Beta"]);
        let d = db.lock().unwrap();
        let home = list(&d, "zzz").unwrap()[0].id;
        let other = create(&d, "zzz", "Other", None).unwrap().id;
        set_mods(&d, other, &m[0..1], false).unwrap();
        // the drive with the Mods folder is out
        let away = t.root.join("away");
        std::fs::rename(&t.mods, &away).unwrap();
        assert!(activate(&d, other).is_err());
        assert!(get(&d, home).unwrap().active && !get(&d, other).unwrap().active, "Home's mods are still the ones on");
        std::fs::rename(&away, &t.mods).unwrap();
        // going back to Home doesn't save Home's mods into Other
        activate(&d, home).unwrap();
        assert_eq!(members(&d, other).unwrap(), m[1..2].to_vec());
        activate(&d, other).unwrap();
        assert!(t.mods.join("DISABLED Alpha").is_dir() && t.mods.join("Beta").is_dir());
    }

    #[test]
    fn values_that_wait_stay_with_their_profile() {
        let (t, db, _) = tree("values-wait", &["Alpha"]);
        let d = db.lock().unwrap();
        let user = t.root.join("ZZMI").join("d3dx_user.ini");
        let line = |v: u32| format!("$\\mods\\alpha\\mod.ini\\hat = {v}");
        let put = |v: u32| std::fs::write(&user, format!("[Constants]\n{}\n", line(v))).unwrap();
        let has = |v: u32| std::fs::read_to_string(&user).unwrap().contains(&line(v));
        put(1);
        let home = list(&d, "zzz").unwrap()[0].id;
        let other = create(&d, "zzz", "Other", None).unwrap().id;
        activate(&d, other).unwrap();
        put(2);
        activate(&d, home).unwrap();
        assert!(has(1), "Home has 1, Other 2");

        // there and back and there again while the game runs: d3dx_user.ini keeps Home's value the whole time
        crate::launch::TEST_RUNNING.with(|r| r.set(true));
        for id in [other, home, other] { activate(&d, id).unwrap(); }
        crate::launch::TEST_RUNNING.with(|r| r.set(false));
        // the file can't be written when the game closes: the values wait for the next try
        std::fs::remove_file(&user).unwrap();
        std::fs::create_dir(&user).unwrap();
        library::game_closed(&d, "zzz");
        std::fs::remove_dir(&user).unwrap();
        put(1);
        library::game_closed(&d, "zzz");
        assert!(has(2), "Other's own value");
        assert!(d.setting(&pending_key("zzz")).unwrap().is_none(), "nothing waits any more");
        activate(&d, home).unwrap();
        assert!(has(1), "Home's own value");
    }

    /// One toggle ("hat") on each of some mods, as the game saves it.
    fn hats(t: &Tree, l: &[(&str, u32)]) {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let lines: String = l.iter().map(|(m, v)| format!("$\\mods\\{}\\mod.ini\\hat = {v}\n", m.to_lowercase())).collect();
        std::fs::write(t.root.join("ZZMI").join("d3dx_user.ini"), format!("[Constants]\n{lines}")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    fn hat(d: &Db, profile: i64, mod_id: &str) -> Option<String> { profile_vars(d, profile).unwrap().get(mod_id).and_then(|v| v.iter().find(|v| v.var == "hat")).map(|v| v.value.clone()) }

    #[test]
    fn a_toggle_stays_in_the_profile_it_was_made_in() {
        let (t, db, m) = tree("values-late", &["Alpha", "Beta", "Gamma"]);
        let d = db.lock().unwrap();
        let (alpha, beta, gamma) = (&m[0], &m[1], &m[2]);
        // Home has all three on 1; Other has Alpha and Beta, on 5
        hats(&t, &[("Alpha", 1), ("Beta", 1), ("Gamma", 1)]);
        let home = list(&d, "zzz").unwrap()[0].id;
        let other = create(&d, "zzz", "Other", None).unwrap().id;
        activate(&d, other).unwrap();
        hats(&t, &[("Alpha", 5), ("Beta", 5), ("Gamma", 5)]);
        activate(&d, home).unwrap();
        d.conn.execute("UPDATE profile_mods SET enabled = 0 WHERE profile_id = ?1 AND mod_id = ?2", params![other, gamma]).unwrap();
        crate::launch::TEST_RUNNING.with(|r| r.set(true));

        // toggled in Home and not saved yet, then Other: Gamma is only in Home. Alpha and Beta are on in both, and also the
        // one gachamod pressed (Beta) could have been toggled again in Other
        note_press("zzz", beta);
        activate(&d, other).unwrap();
        hats(&t, &[("Alpha", 2), ("Beta", 2), ("Gamma", 2)]);
        values_saved(&d, "zzz");
        assert_eq!(hat(&d, home, gamma).as_deref(), Some("2"), "Home's");
        for a in [alpha, beta] { assert_eq!(hat(&d, home, a).as_deref(), Some("1"), "nobody can say whose that was"); }
        for a in [alpha, beta] { assert_eq!(hat(&d, other, a).as_deref(), Some("5"), "Other's still wait"); }

        // toggled in Other from here on: it wins over the value that waits, in Other only
        hats(&t, &[("Alpha", 3), ("Beta", 2), ("Gamma", 2)]);
        activate(&d, home).unwrap();
        assert_eq!((hat(&d, other, alpha).as_deref(), hat(&d, other, beta).as_deref()), (Some("3"), Some("5")));
        assert_eq!((hat(&d, home, alpha).as_deref(), hat(&d, home, beta).as_deref()), (Some("1"), Some("1")));

        // and when the game closes on it
        activate(&d, other).unwrap();
        hats(&t, &[("Alpha", 3), ("Beta", 2), ("Gamma", 2)]);
        values_saved(&d, "zzz");
        hats(&t, &[("Alpha", 3), ("Beta", 4), ("Gamma", 2)]);
        crate::launch::TEST_RUNNING.with(|r| r.set(false));
        library::game_closed(&d, "zzz");
        assert_eq!((hat(&d, other, alpha).as_deref(), hat(&d, other, beta).as_deref()), (Some("3"), Some("4")));
        let file = std::fs::read_to_string(t.root.join("ZZMI").join("d3dx_user.ini")).unwrap();
        assert!(file.contains("alpha\\mod.ini\\hat = 3") && file.contains("beta\\mod.ini\\hat = 4"), "{file}");
        activate(&d, home).unwrap();
        let file = std::fs::read_to_string(t.root.join("ZZMI").join("d3dx_user.ini")).unwrap();
        assert!(file.contains("alpha\\mod.ini\\hat = 1") && file.contains("beta\\mod.ini\\hat = 1") && file.contains("gamma\\mod.ini\\hat = 2"), "Home's own: {file}");
    }

    #[test]
    fn a_switch_is_forgotten_when_the_game_closes() {
        // Other has no values of its own; the game closes without a save, or with one that has a late toggle of Home's
        for late in [false, true] {
            let (t, db, m) = tree("values-stale", &["Alpha", "Beta"]);
            let d = db.lock().unwrap();
            hats(&t, &[("Alpha", 1), ("Beta", 1)]);
            let home = list(&d, "zzz").unwrap()[0].id;
            let other = create(&d, "zzz", "Other", None).unwrap().id;
            d.conn.execute("DELETE FROM profile_vars WHERE profile_id = ?1", [other]).unwrap();
            // both are on in Home only
            d.conn.execute("UPDATE profile_mods SET enabled = 0 WHERE profile_id = ?1", params![other]).unwrap();
            crate::launch::TEST_RUNNING.with(|r| r.set(true));
            note_press("zzz", &m[1]);
            activate(&d, other).unwrap();
            if late { hats(&t, &[("Alpha", 2), ("Beta", 2)]); }
            crate::launch::TEST_RUNNING.with(|r| r.set(false));
            library::game_closed(&d, "zzz");
            let home_has = if late { Some("2") } else { Some("1") };
            assert_eq!((hat(&d, home, &m[0]).as_deref(), hat(&d, home, &m[1]).as_deref()), (home_has, home_has), "its last save is looked at once");
            // days later, in another run, things are toggled in Other
            crate::launch::TEST_RUNNING.with(|r| r.set(true));
            hats(&t, &[("Alpha", 8), ("Beta", 9)]);
            values_saved(&d, "zzz");
            assert_eq!((hat(&d, home, &m[0]).as_deref(), hat(&d, home, &m[1]).as_deref()), (home_has, home_has), "late: {late}");
            crate::launch::TEST_RUNNING.with(|r| r.set(false));
        }
    }

    #[test]
    fn a_toggle_in_the_middle_of_two_switches_is_the_middle_ones() {
        let (t, db, m) = tree("values-abc", &["Alpha", "Beta", "Gamma", "Delta"]);
        let d = db.lock().unwrap();
        hats(&t, &[("Alpha", 1), ("Beta", 1), ("Gamma", 1), ("Delta", 1)]);
        let a = list(&d, "zzz").unwrap()[0].id;
        let (b, c) = (create(&d, "zzz", "B", None).unwrap().id, create(&d, "zzz", "C", None).unwrap().id);
        // C has none of them. Alpha is in A and B, Beta only in B, Gamma only in A, Delta in A and B
        let off = |p: i64, l: &[&String]| for id in l { d.conn.execute("UPDATE profile_mods SET enabled = 0 WHERE profile_id = ?1 AND mod_id = ?2", params![p, id]).unwrap(); };
        off(c, &[&m[0], &m[1], &m[2], &m[3]]);
        off(a, &[&m[1]]);
        off(b, &[&m[2]]);
        crate::launch::TEST_RUNNING.with(|r| r.set(true));
        activate(&d, b).unwrap();
        // in B: Alpha by the player's key, Beta too, and Delta from gachamod's menu
        std::thread::sleep(std::time::Duration::from_millis(5));
        note_press("zzz", &m[3]);
        std::thread::sleep(std::time::Duration::from_millis(5));
        activate(&d, c).unwrap();
        hats(&t, &[("Alpha", 2), ("Beta", 2), ("Gamma", 2), ("Delta", 2)]);
        values_saved(&d, "zzz");
        let of = |p: i64| m.iter().map(|id| hat(&d, p, id).unwrap_or_default()).collect::<Vec<_>>();
        assert_eq!(of(a), ["1", "1", "2", "1"], "Gamma is only A's, Alpha could be B's, Delta was pressed in B");
        assert_eq!(of(b), ["1", "2", "1", "2"]);
        assert_eq!(of(c), ["1", "1", "1", "1"]);
        crate::launch::TEST_RUNNING.with(|r| r.set(false));
    }

    #[test]
    fn an_option_set_in_gachamod_stays_in_its_profile() {
        let (t, db, m) = tree("values-kept", &["Alpha"]);
        let d = db.lock().unwrap();
        hats(&t, &[("Alpha", 1)]);
        let home = list(&d, "zzz").unwrap()[0].id;
        let other = create(&d, "zzz", "Other", None).unwrap().id;
        activate(&d, other).unwrap();
        hats(&t, &[("Alpha", 5)]);
        activate(&d, home).unwrap();
        crate::launch::TEST_RUNNING.with(|r| r.set(true));
        // Other's value waits, and the player sets another one in the drawer
        activate(&d, other).unwrap();
        library::stash_vars(&d, "zzz", &m[0], &[VarValue { ini: "mod.ini".into(), var: "hat".into(), value: "7".into() }]).unwrap();
        activate(&d, home).unwrap();
        assert_eq!((hat(&d, other, &m[0]).as_deref(), hat(&d, home, &m[0]).as_deref()), (Some("7"), Some("1")));
        crate::launch::TEST_RUNNING.with(|r| r.set(false));
        library::game_closed(&d, "zzz");
        let file = std::fs::read_to_string(t.root.join("ZZMI").join("d3dx_user.ini")).unwrap();
        assert!(file.contains("alpha\\mod.ini\\hat = 1"), "Home's, not what was set in Other: {file}");
    }

    /// An option nobody had touched yet, changed in one profile: the other goes back to what the mod starts with, also when it was
    /// brought over from another manager and has no values at all.
    #[test]
    fn an_option_a_profile_never_had_is_the_mods_own_there() {
        for running in [false, true] {
            let (t, db, m) = tree("values-never", &["Alpha"]);
            std::fs::write(t.mods.join("Alpha/mod.ini"), "[Constants]\nglobal persist $hat = 1\nglobal persist $coat = 3\n[TextureOverrideBody]\nhash = 0011aabb\n").unwrap();
            let d = db.lock().unwrap();
            let line = |mark: &str| std::fs::read_to_string(t.root.join("ZZMI").join("d3dx_user.ini")).unwrap().contains(mark);
            let home = list(&d, "zzz").unwrap()[0].id;
            let other = create(&d, "zzz", "Other", None).unwrap().id;
            activate(&d, other).unwrap();
            hats(&t, &[("Alpha", 0)]);
            crate::launch::TEST_RUNNING.with(|r| r.set(running));
            activate(&d, home).unwrap();
            crate::launch::TEST_RUNNING.with(|r| r.set(false));
            library::game_closed(&d, "zzz");
            assert_eq!((hat(&d, home, &m[0]).as_deref(), hat(&d, other, &m[0]).as_deref()), (Some("1"), Some("0")), "running: {running}");
            assert!(line("alpha\\mod.ini\\hat = 1"), "running: {running}");
            activate(&d, other).unwrap();
            assert!(line("alpha\\mod.ini\\hat = 0"), "Other's own, running: {running}");
            // a loadout from another manager starts with the options as they are now
            let brought = create_with(&d, "zzz", "Brought", &HashMap::new()).unwrap().id;
            activate(&d, brought).unwrap();
            assert!(line("alpha\\mod.ini\\hat = 0"), "Brought, running: {running}");
        }
    }

    /// The window and what reads the menus at the start have a connection each: both may find a game without profiles, or a name free.
    #[test]
    fn two_connections_never_make_the_same_profile() {
        let dir = std::env::temp_dir().join(format!("gachamod-test-profile-race-{}-{}", std::process::id(), library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        // the other one is always a moment faster, after this one looked
        db.conn.execute_batch("CREATE TEMP TRIGGER faster BEFORE INSERT ON main.profiles WHEN NEW.name NOT LIKE '%(2)'
            BEGIN INSERT INTO profiles (game, name, active, created_at, updated_at) VALUES (NEW.game, NEW.name, NEW.active, 1, 1); END").unwrap();
        let first = list(&db, "zzz").unwrap();
        assert_eq!(first.iter().map(|p| (p.name.as_str(), p.active)).collect::<Vec<_>>(), [("Default", true)]);
        assert_eq!(create(&db, "zzz", "From Hestia", None).unwrap().name, "From Hestia (2)");
        assert_eq!(create_with(&db, "zzz", "A preset", &HashMap::new()).unwrap().name, "A preset (2)");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restoring_the_active_profile_turns_mods_on_and_off() {
        let (t, db, m) = tree("versions-active", &["Alpha", "Beta", "Gamma", "Delta"]);
        let d = db.lock().unwrap();
        let home = list(&d, "zzz").unwrap()[0].id;
        set_mods(&d, home, &m[0..3], false).unwrap();
        assert!(t.mods.join("DISABLED Alpha").is_dir());
        let v = versions(&d, home).unwrap();
        assert_eq!((v[0].why.as_str(), v[0].mods, v[0].removed.clone()), ("mods", 4, names(&["Alpha", "Beta", "Gamma"])));

        let r = restore_version(&d, v[0].id).unwrap();
        assert_eq!(r.change.changed.len(), 3);
        assert!(t.mods.join("Alpha").is_dir() && t.mods.join("Gamma").is_dir());
        assert_eq!(members(&d, home).unwrap().len(), 4);
        // turning them back on through the library didn't add a version of its own
        let v = versions(&d, home).unwrap();
        assert_eq!(v.iter().map(|x| x.why.as_str()).collect::<Vec<_>>(), vec!["restore", "mods"]);
        assert_eq!(v[0].mods, 1);
    }
}
