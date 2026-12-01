//! Profiles: named loadouts per game (which mods are on, plus each mod's saved variable values), with a name,
//! icon, colour, banner and description. Owner: LIBRARY area (docs/spec.md, "Profiles").
//!
//! The active profile follows the library live: toggling a mod updates the active profile's row (`on_change`).
//! Switching profile captures the outgoing profile's variable values from d3dx_user.ini (ini::user_vars), renames
//! folders to match the incoming one (library::set_enabled without the one-skin rule) and writes its values back
//! (ini::set_user_vars). Variable writes need the game closed; switching while it runs still renames folders and
//! reports `vars_pending`, and the values are written by the next scan after the game closes.
//!
//! A mod with no row in a profile keeps its current state on a switch when it was installed after the profile was
//! last updated (it is new to that profile); otherwise it is turned off. Removed mods keep their rows, so a restore
//! from the trash comes back in the same profiles.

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
";
pub fn migrate(db: &Db) -> Result<()> {
    // in-game hotkey per profile, like "Ctrl+Alt+1" (hotkeys.rs)
    if !db.has_column("profiles", "hotkey")? { db.conn.execute("ALTER TABLE profiles ADD COLUMN hotkey TEXT", [])?; }
    // place in the game's list after the user reordered it; NULL keeps creation order, after the placed ones
    if !db.has_column("profiles", "sort")? { db.conn.execute("ALTER TABLE profiles ADD COLUMN sort INTEGER", [])?; }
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
    let tx = db.conn.unchecked_transaction()?;
    for m in &mods {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m.id, m.enabled as i64])?;
        let vals = library::saved_vars(db, game, &m.id).unwrap_or_default();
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

/// Delete a profile. Deleting the active one makes the next one active without changing any mods; the last
/// profile of a game can't be deleted.
pub fn delete(db: &Db, id: i64) -> Result<()> {
    let p = get(db, id)?;
    let ids = ordered_ids(db, &p.game)?;
    if ids.len() <= 1 { return Err(Error::Conflict("This is the only profile. Make another one first, then delete this one".into())); }
    let tx = db.conn.unchecked_transaction()?;
    if p.active {
        let at = ids.iter().position(|&x| x == id).unwrap_or(0);
        let next = ids.get(at + 1).or_else(|| at.checked_sub(1).and_then(|i| ids.get(i))).copied();
        if let Some(n) = next { tx.execute("UPDATE profiles SET active = 1 WHERE id = ?1", [n])?; }
    }
    tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profile_mods WHERE profile_id = ?1", [id])?;
    tx.execute("DELETE FROM profiles WHERE id = ?1", [id])?;
    tx.commit()?;
    if db.setting(&pending_key(&p.game))?.as_deref() == Some(id.to_string().as_str()) { db.clear_setting(&pending_key(&p.game))?; }
    Ok(())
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
    for (mod_id, vals) in vars {
        let Ok(m) = library::get(db, game, &mod_id) else { continue };
        if m.loaded() {
            if let Some(imp) = &importer { let _ = ini::set_user_vars(imp, &m.rel_path, &vals); }
        } else {
            let _ = library::stash_vars(db, game, &mod_id, &vals);
        }
    }
    Ok(())
}

pub fn activate(db: &Db, id: i64) -> Result<SwitchReport> {
    let p = get(db, id)?;
    let game = p.game.clone();
    let running = launch::running(&game);

    // the outgoing profile keeps what is on now and the values as they are now
    if let Some(out) = active_id(db, &game)?.filter(|&o| o != id) { store_state(db, out, &game)?; }
    db.conn.execute("UPDATE profiles SET active = (id = ?1) WHERE game = ?2", params![id, game])?;

    let rows: HashMap<String, bool> = {
        let mut st = db.conn.prepare("SELECT mod_id, enabled FROM profile_mods WHERE profile_id = ?1")?;
        let v = st.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0)))?.collect::<std::result::Result<HashMap<_, _>, _>>()?;
        v
    };
    let mut offs = Vec::new();
    let mut ons = Vec::new();
    for m in library::list(db, &game)? {
        if library::is_imm_rel(&m.rel_path) { continue; }
        let want = rows.get(&m.id).copied().unwrap_or(m.installed_at > p.updated_at && m.enabled);
        if want != m.enabled { if want { ons.push((m.id, true)); } else { offs.push((m.id, false)); } }
    }
    offs.extend(ons);
    let change = if offs.is_empty() { ModChange::default() } else { library::apply_states(db, &game, &offs)? };

    let has_vars = db.conn.query_row("SELECT 1 FROM profile_vars WHERE profile_id = ?1 LIMIT 1", [id], |_| Ok(())).optional()?.is_some();
    let vars_pending = has_vars && running;
    if vars_pending {
        db.set_setting(&pending_key(&game), &id.to_string())?;
    } else {
        db.clear_setting(&pending_key(&game))?;
        write_vars(db, id, &game)?;
    }
    Ok(SwitchReport { profile: get(db, id)?, change, vars_pending })
}

/// Save what is on now and the current variable values into a profile.
pub fn capture(db: &Db, id: i64) -> Result<Profile> {
    let p = get(db, id)?;
    store_state(db, id, &p.game)?;
    get(db, id)
}

/// Keep the active profile in step with a library change. Called by library after every change.
pub fn on_change(db: &Db, game: &str, change: &ModChange) -> Result<()> {
    let Some(id) = active_id(db, game)? else { return Ok(()) };
    if change.changed.is_empty() { return Ok(()); }
    let tx = db.conn.unchecked_transaction()?;
    for m in &change.changed {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                    ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m.id, m.enabled as i64])?;
    }
    tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
    tx.commit()?;
    Ok(())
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
    let sort = db.conn.query_row("SELECT sort FROM profiles WHERE id = ?1", [id], |r| r.get(0))?;
    Ok(ProfileSnapshot { profile, mods, vars, sort })
}

/// Put a profile back from a snapshot: the same id when it is free, its name (numbered when another profile took it),
/// look, hotkey, place in the list, mods with their on/off flags and saved values. A profile that was active is marked active again
/// without changing any files (deleting it didn't change them either). Returns the profile.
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
    if s.active { tx.execute("UPDATE profiles SET active = (id = ?1) WHERE game = ?2", params![id, s.game])?; }
    tx.commit()?;
    if let Some(h) = s.hotkey.as_deref().filter(|h| !h.trim().is_empty()) { let _ = crate::hotkeys::set_for_profile(db, id, Some(h)); }
    get(db, id)
}

/// Put mods in a profile turned on, or (with `on` false) keep them listed but off, without switching to it. For the
/// active profile this is a normal toggle (files renamed, one skin per character); for another profile only its rows
/// change. Ids that aren't mods of the profile's game are skipped.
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
        let tx = db.conn.unchecked_transaction()?;
        for m in &ids {
            tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, ?3)
                        ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = excluded.enabled", params![id, m, on as i64])?;
        }
        tx.execute("UPDATE profiles SET updated_at = ?1 WHERE id = ?2", params![now(), id])?;
        tx.commit()?;
    }
    Ok(SwitchReport { profile: get(db, id)?, change, vars_pending: false })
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
}
