//! Profiles: one on/off list of a game's mods each (plus each mod's saved variable values), with a name, icon,
//! colour, banner and description. Owner: LIBRARY area (docs/spec.md, "Profiles").
//!
//! The profile in use is the game's state. Turning a mod on or off anywhere writes its row (`on_change`), and changing
//! its rows turns mods on or off. Another profile's rows change only that list: no files move until you switch to it.
//! Switching saves the outgoing profile's states and variable values (ini::user_vars), renames folders to match the
//! incoming one (library::apply_states, no one-skin rule) and writes its values back (ini::set_user_vars). Variable
//! writes need the game closed; switching while it runs still renames folders and reports `vars_pending`, and the
//! values are written by the next scan after the game closes.
//!
//! A mod with no row in a profile is off in it (it was installed while another profile was in use). Removed mods keep
//! their rows, so a restore from the trash comes back on in the same profiles. Deleting the profile in use switches to
//! the next one first, so the game never runs on a list that isn't the one in use.
//!
//! Versions: before a change to which mods a profile has on (or to its saved values), the rows it had are kept in
//! `profile_versions`, the last 20 per profile. One or two mods turned on or off within ten minutes of the last such
//! change join it, so a run of clicks is one version. `restore_version` puts one back, keeping what it replaces as
//! another version; on the active profile that turns mods on and off and writes the values, like a switch.

use crate::db::{now, Db};
use crate::error::{Error, Result};
use crate::ini::{self, VarValue};
use crate::model::{ModChange, Profile, ProfilePatch};
use crate::{games, launch, library};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
";
pub fn migrate(db: &Db) -> Result<()> {
    // in-game hotkey per profile, like "Ctrl+Alt+1" (hotkeys.rs)
    if !db.has_column("profiles", "hotkey")? { db.conn.execute("ALTER TABLE profiles ADD COLUMN hotkey TEXT", [])?; }
    // place in the game's list after the user reordered it; NULL keeps creation order, after the placed ones
    if !db.has_column("profiles", "sort")? { db.conn.execute("ALTER TABLE profiles ADD COLUMN sort INTEGER", [])?; }
    // a deleted profile keeps its versions for the session, so Undo of the delete gets them back; not past a restart
    db.conn.execute("DELETE FROM profile_versions WHERE profile_id NOT IN (SELECT id FROM profiles)", [])?;
    Ok(())
}

/// How a game's profiles are listed: the user's order first, then the rest (and new ones) by creation.
const ORDER: &str = "sort IS NULL, sort, created_at, id";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchReport {
    pub profile: Profile,
    pub change: ModChange,
    /// Variable values were not written because the game is running; they are written when it closes.
    pub vars_pending: bool,
}

/// The setting that remembers a profile whose values still need writing (the game was running at the switch).
fn pending_key(game: &str) -> String { format!("{game}.profileVarsPending") }

const COLS: &str = "id, game, name, icon, color, banner, description, active, created_at, updated_at, hotkey";

fn read_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: r.get(0)?, game: r.get(1)?, name: r.get(2)?, icon: r.get(3)?, color: r.get(4)?, banner: r.get(5)?, description: r.get(6)?,
        active: r.get::<_, i64>(7)? != 0, mod_count: 0, created_at: r.get(8)?, updated_at: r.get(9)?, hotkey: r.get(10)?,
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

fn active_id(db: &Db, game: &str) -> Result<Option<i64>> {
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

fn insert(db: &Db, game: &str, name: &str, active: bool) -> Result<i64> {
    let t = now();
    db.conn.execute("INSERT INTO profiles (game, name, active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)", params![game, name, active as i64, t])?;
    Ok(db.conn.last_insert_rowid())
}

/// Save every mod's state and the values of the mods that are on (and those kept for mods that are off) into a
/// profile. A mod whose values can't be read right now keeps the ones the profile had.
fn store_state(db: &Db, id: i64, game: &str) -> Result<()> {
    let mods = library::list(db, game)?;
    // d3dx_user.ini and the kept values are read once for every mod
    let importer = games::importer_dir(db, game).ok();
    let lines = importer.as_deref().and_then(|imp| ini::read_user_vars(imp).ok()).unwrap_or_default();
    let mut kept = kept_by_mod(db, game).unwrap_or_default();
    let tx = db.conn.unchecked_transaction()?;
    for m in &mods {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m.id, m.enabled as i64])?;
        let vals = saved_vars_of(m, importer.as_deref(), &lines, kept.remove(&m.id).unwrap_or_default());
        if vals.is_empty() { continue; }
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

/// Every mod's kept values (library's `mod_vars`), by mod id.
fn kept_by_mod(db: &Db, game: &str) -> Result<HashMap<String, Vec<VarValue>>> {
    let mut st = db.conn.prepare("SELECT mod_id, ini, var, value FROM mod_vars WHERE game = ?1 ORDER BY mod_id, ini, var")?;
    let rows = st.query_map([game], |r| Ok((r.get::<_, String>(0)?, VarValue { ini: r.get(1)?, var: r.get(2)?, value: r.get(3)? })))?;
    let mut out: HashMap<String, Vec<VarValue>> = HashMap::new();
    for r in rows { let (m, v) = r?; out.entry(m).or_default().push(v); }
    Ok(out)
}

/// `library::saved_vars` from values read once: the file's values when the mod is on, with kept ones winning, or
/// just the kept ones when it is off.
fn saved_vars_of(m: &crate::model::ModEntry, importer: Option<&std::path::Path>, lines: &ini::UserVarLines, kept: Vec<VarValue>) -> Vec<VarValue> {
    if !m.loaded() { return kept; }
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
        let id = insert(db, game, "Default", true)?;
        store_state(db, id, game)?;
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
    let name = free_name(db, game, name, None)?;
    let id = insert(db, game, &name, false)?;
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
    let name = free_name(db, game, name, None)?;
    let mods = library::list(db, game)?;
    let id = insert(db, game, &name, false)?;
    let tx = db.conn.unchecked_transaction()?;
    for m in &mods {
        let on = states.get(&m.id).copied().unwrap_or(m.enabled);
        tx.execute("INSERT OR REPLACE INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)", params![id, m.id, on as i64])?;
    }
    tx.commit()?;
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
    get(db, id)
}

/// Delete a profile. Deleting the one in use switches to the next one first (its mods turn on and off), and the
/// report says what changed; another profile's delete moves no files. The last profile of a game can't be deleted.
pub fn delete(db: &Db, id: i64) -> Result<Option<SwitchReport>> {
    let p = get(db, id)?;
    let ids = ordered_ids(db, &p.game)?;
    if ids.len() <= 1 { return Err(Error::Conflict("This is the only profile. Make another one first, then delete this one".into())); }
    let switched = if p.active {
        let at = ids.iter().position(|&x| x == id).unwrap_or(0);
        let next = ids.get(at + 1).or_else(|| at.checked_sub(1).and_then(|i| ids.get(i))).copied();
        match next { Some(n) => Some(activate(db, n)?), None => None }
    } else { None };
    let tx = db.conn.unchecked_transaction()?;
    tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profile_mods WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profiles WHERE id = ?1", [id])?;
    tx.commit()?;
    if db.setting(&pending_key(&p.game))?.as_deref() == Some(id.to_string().as_str()) { db.clear_setting(&pending_key(&p.game))?; }
    Ok(switched)
}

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
    let total = vars.len();
    // the values of mods that are on go into d3dx_user.ini in one write
    let mut on: Vec<(String, Vec<VarValue>)> = Vec::new();
    for (n, (mod_id, vals)) in vars.into_iter().enumerate() {
        crate::progress::step(n, total);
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

    // the outgoing profile keeps what is on now and the values as they are now
    if let Some(out) = active_id(db, &game)?.filter(|&o| o != id) {
        let before = rows(db, out)?;
        store_state(db, out, &game)?;
        keep_version(db, out, "switch", &before)?;
    }
    db.conn.execute("UPDATE profiles SET active = (id = ?1) WHERE game = ?2", params![id, game])?;
    let (change, vars_pending) = apply_rows(db, id, &game, running)?;
    Ok(SwitchReport { profile: get(db, id)?, change, vars_pending })
}

/// Turn the game's mods on and off to match profile `id`'s rows and write its values (or leave them waiting while
/// the game runs). A mod with no row is off.
fn apply_rows(db: &Db, id: i64, game: &str, running: bool) -> Result<(ModChange, bool)> {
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
        if want != m.enabled { if want { ons.push((m.id, true)); } else { offs.push((m.id, false)); } }
    }
    offs.extend(ons);
    // the renames are the long part; the values after them are quick
    let mut change = if offs.is_empty() { ModChange::default() } else { crate::progress::part(0.0, 0.9, || library::apply_states(db, game, &offs))? };

    let has_vars = db.conn.query_row("SELECT 1 FROM profile_vars WHERE profile_id = ?1 LIMIT 1", [id], |_| Ok(())).optional()?.is_some();
    let vars_pending = has_vars && running;
    if vars_pending {
        db.set_setting(&pending_key(game), &id.to_string())?;
    } else {
        db.clear_setting(&pending_key(game))?;
        // the mods already switched, so a failed write is a note on the switch, not an error
        if let Err(e) = write_vars(db, id, game) { change.notes.push(format!("Couldn't write this profile's mod options: {e}")); }
    }
    Ok((change, vars_pending))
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
    let Some(id) = active_id(db, game)? else { return Ok(()) };
    if change.changed.is_empty() { return Ok(()); }
    let before = rows(db, id)?;
    let tx = db.conn.unchecked_transaction()?;
    for m in &change.changed {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m.id, m.enabled as i64])?;
    }
    tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    keep_version(db, id, "live", &before)
}

/// Write the values a switch left waiting while the game ran. The scan calls it when the game is closed.
pub fn flush_pending(db: &Db, game: &str) -> Result<()> {
    let Some(v) = db.setting(&pending_key(game))? else { return Ok(()) };
    if launch::running(game) { return Ok(()); }
    db.clear_setting(&pending_key(game))?;
    let Ok(id) = v.parse::<i64>() else { return Ok(()) };
    if get(db, id).is_ok_and(|p| p.active) { write_vars(db, id, game)?; }
    Ok(())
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
        tx.execute("INSERT INTO profiles (id, game, name, icon, color, banner, description, active, created_at, updated_at, sort) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?10)",
            params![s.id, s.game, name, s.icon, s.color, s.banner, s.description, created, updated, snap.sort])?;
    } else {
        tx.execute("INSERT INTO profiles (game, name, icon, color, banner, description, active, created_at, updated_at, sort) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8, ?9)",
            params![s.game, name, s.icon, s.color, s.banner, s.description, created, updated, snap.sort])?;
    }
    let id = tx.last_insert_rowid();
    // rows a deleted profile left behind under a reused id are not this one's
    tx.execute("DELETE FROM profile_mods WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1", [id])?;
    for m in &snap.mods {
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

/// Turn mods on or off in a profile without switching to it. For the profile in use this is a normal toggle (files
/// renamed, one skin per character); for another profile only its rows change. Ids that aren't mods of the profile's
/// game are skipped.
pub fn set_mods(db: &Db, id: i64, mod_ids: &[String], on: bool) -> Result<SwitchReport> {
    let p = get(db, id)?;
    let known: std::collections::HashSet<String> = library::list(db, &p.game)?.into_iter().map(|m| m.id).collect();
    let ids: Vec<String> = mod_ids.iter().filter(|m| known.contains(*m)).cloned().collect();
    if ids.is_empty() && !mod_ids.is_empty() {
        return Err(Error::Invalid("Those mods aren't in the library anymore. Rescan to refresh the list".into()));
    }
    let mut change = ModChange::default();
    if p.active {
        change = library::set_enabled(db, &p.game, &ids, on)?;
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
    }
    Ok(SwitchReport { profile: get(db, id)?, change, vars_pending: false })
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
    if p.active { store_state(db, id, &p.game)?; }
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
    let (change, vars_pending) = if p.active {
        // store_state gave every mod a row, so the mods the version doesn't name keep their state
        apply_rows(db, id, &p.game, launch::running(&p.game))?
    } else {
        (ModChange::default(), false)
    };
    Ok(SwitchReport { profile: get(db, id)?, change, vars_pending })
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
