//! Mods cleanup, for Settings › Storage: mods the person may want gone, each with why (not turned on for a while, a
//! second copy, an older version of a mod installed again, broken), and "Clear unused mods after", which sends mods
//! that weren't turned on for that many days to the app's trash by itself. Owner: SYSTEM area (docs/spec.md, "Storage").
//!
//! When a mod was last on is kept in `mod_last_on`. `note_on` writes it for every mod a library change leaves on, and
//! `note_loaded` for every mod that is on when Storage measures or the daily run starts. A mod with no record counts
//! as used when gachamod started keeping track, or when the setting was first turned on if that's later, or when it
//! was installed if that's later still, so turning the setting on clears nothing that day.
//!
//! The daily run (`auto_run`) runs at most once a day, at start, off the window's thread. It never takes a favourite, a
//! mod that is on in any profile, or a mod that is on. The first time it finds mods to move it moves none and returns
//! them, so the page can show the list and ask (`Unused::allowed`). It also asks instead of moving while "Keep removed
//! mods' files" is 0 days, since the trash would delete the files at once.

use super::{duplicates, sidecar_variant, Stop};
use crate::db::{now, Db};
use crate::error::Result;
use crate::library;
use crate::model::{ModChange, ModEntry};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS mod_last_on (game TEXT NOT NULL, mod_id TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (game, mod_id));";

/// "Clear unused mods after", as JSON: `Unused`.
pub const SETTING: &str = "storage.unused";
/// The choices the setting offers, in days. Anything else reads as Never.
pub const DAYS: [i64; 4] = [30, 60, 90, 180];
const DAY: i64 = 86_400;

/// "Clear unused mods after" and what goes with it. Mirrors `UnusedSetting` in src/lib/api/storage.ts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Unused {
    /// 0 for Never (the default), else one of `DAYS`.
    pub days: i64,
    /// When the setting was first turned on. Mods with no record count as used then.
    pub since: Option<i64>,
    /// The person saw the first list and said yes, so the daily run moves mods without asking.
    pub allowed: bool,
    /// The last daily run.
    pub last_run: Option<i64>,
    /// When gachamod started keeping track of when mods are on.
    pub tracked: Option<i64>,
}

/// Why a mod is offered. Mirrors `CleanupReason`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    /// "unused" (not turned on for `days` days), "copy" (the same mod as `other`, which stays), "older" (`other` is a
    /// newer version of it) or "broken" (`detail` says what is missing).
    pub kind: String,
    pub days: Option<i64>,
    /// The mod it is a copy or an older version of.
    pub other: Option<String>,
    pub other_name: Option<String>,
    pub detail: Option<String>,
}

/// A mod the cleanup offers. Mirrors `CleanupCandidate`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub game: String,
    pub id: String,
    pub name: String,
    pub character: Option<String>,
    /// The folder is on.
    pub enabled: bool,
    pub bytes: u64,
    pub path: String,
    pub installed_at: i64,
    /// The last time it was seen on, when known.
    pub last_on: Option<i64>,
    pub preview: Option<String>,
    pub thumb: Option<String>,
    pub nsfw: bool,
    pub favorite: bool,
    pub reasons: Vec<Reason>,
}

/// One game's part of a daily run. Mirrors `CleanupMoved`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Moved { pub game: String, pub change: ModChange }

/// What the daily run did. Mirrors `CleanupAuto`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoRun {
    /// The setting's days; 0 when it is Never or the run already happened today.
    pub days: i64,
    /// Nothing moved: the page shows `candidates` and asks (the first time, or while removed mods' files aren't kept).
    pub ask: bool,
    /// The trash keeps files ("trash.days" above 0).
    pub keeps_files: bool,
    pub candidates: Vec<Candidate>,
    pub moved: Vec<Moved>,
}

// ── the setting ──

pub fn unused(db: &Db) -> Unused {
    let mut u: Unused = db.setting_json(SETTING).ok().flatten().unwrap_or_default();
    if !DAYS.contains(&u.days) { u.days = 0; }
    u
}

/// Change the days (0 for Never) and, with `allowed`, whether the daily run may move mods without asking. The first
/// time it is turned on is kept, so mods with no record count as used from then.
pub fn set_unused(db: &Db, days: i64, allowed: Option<bool>) -> Result<Unused> {
    let mut u = unused(db);
    u.days = if DAYS.contains(&days) { days } else { 0 };
    if u.days > 0 && u.since.is_none() { u.since = Some(now()); }
    if let Some(a) = allowed { u.allowed = a; }
    db.set_setting_json(SETTING, &u)?;
    Ok(u)
}

/// Mods with no record count as used at this time: when tracking started, or the setting was first turned on.
fn baseline(u: &Unused, at: i64) -> i64 { u.tracked.unwrap_or(at).max(u.since.unwrap_or(0)) }

// ── when mods were on ──

fn start_tracking(db: &Db) -> Result<()> {
    db.conn.execute_batch(SCHEMA)?;
    let mut u: Unused = db.setting_json(SETTING).ok().flatten().unwrap_or_default();
    if u.tracked.is_none() {
        u.tracked = Some(now());
        db.set_setting_json(SETTING, &u)?;
    }
    Ok(())
}

fn note(db: &Db, game: &str, ids: &[&str]) -> Result<()> {
    if ids.is_empty() { return Ok(()); }
    start_tracking(db)?;
    let at = now();
    let tx = db.conn.unchecked_transaction()?;
    for id in ids {
        tx.execute("INSERT INTO mod_last_on (game, mod_id, at) VALUES (?1, ?2, ?3) ON CONFLICT(game, mod_id) DO UPDATE SET at = excluded.at",
            params![game, id, at])?;
    }
    tx.commit()?;
    Ok(())
}

/// A library change: the mods it leaves on were on now. Called from library::finish.
pub fn note_on(db: &Db, game: &str, change: &ModChange) {
    let ids: Vec<&str> = change.changed.iter().filter(|e| e.loaded()).map(|e| e.id.as_str()).collect();
    let _ = note(db, game, &ids);
}

/// Every mod of the list that is on now was on now.
pub fn note_loaded(db: &Db, game: &str, mods: &[ModEntry]) {
    let ids: Vec<&str> = mods.iter().filter(|e| e.loaded()).map(|e| e.id.as_str()).collect();
    let _ = note(db, game, &ids);
}

/// When each mod of a game was last on. Empty before anything was noted (or on a read-only copy without the table).
fn last_on(db: &Db, game: &str) -> HashMap<String, i64> {
    let Ok(mut st) = db.conn.prepare("SELECT mod_id, at FROM mod_last_on WHERE game = ?1") else { return HashMap::new() };
    st.query_map([game], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

/// Mods that are on in at least one profile.
fn in_profiles(db: &Db) -> HashSet<String> {
    let Ok(mut st) = db.conn.prepare("SELECT DISTINCT mod_id FROM profile_mods WHERE enabled = 1") else { return HashSet::new() };
    st.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

// ── finding them ──

fn candidate(m: &ModEntry, last: Option<i64>) -> Candidate {
    Candidate {
        game: m.game.clone(), id: m.id.clone(), name: m.name.clone(), character: m.character.clone(), enabled: m.loaded(),
        bytes: m.size_bytes, path: m.path.clone(), installed_at: m.installed_at, last_on: last, preview: m.preview.clone(),
        thumb: m.thumb.clone(), nsfw: m.nsfw, favorite: m.favorite, reasons: Vec::new(),
    }
}

/// Mods of `mods` not turned on for `days` days, with how many days. Favourites, mods on in a profile and mods that are
/// on never count.
fn unused_in(mods: &[ModEntry], last: &HashMap<String, i64>, members: &HashSet<String>, base: i64, days: i64, at: i64) -> Vec<(String, i64)> {
    mods.iter().filter(|m| !m.loaded() && !m.favorite && !members.contains(&m.id)).filter_map(|m| {
        let seen = last.get(&m.id).copied().unwrap_or(0).max(base).max(m.installed_at);
        let idle = (at - seen) / DAY;
        (idle >= days).then(|| (m.id.clone(), idle))
    }).collect()
}

/// Letters only, so "Maid_v1.2.zip" and "Maid v1.3.zip" read the same and "Maid hair.zip" doesn't.
fn file_stem(name: &str) -> String {
    let base = name.rsplit_once('.').map_or(name, |(b, _)| b);
    base.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect()
}

/// Mods with a newer version of the same GameBanana mod installed beside them: (older, newer). Only the same file under
/// a new name counts (another file of the same page is usually another part or look), for the same character and
/// variant, and only when the page was updated between the two installs. A sub-mod never counts and a parent of
/// sub-mods is never offered (it can still be the newer one), nor is an older copy that is on. Of two installs of the
/// newest update, the one on is the newer.
fn older_versions(mods: &[ModEntry], variant: &dyn Fn(&ModEntry) -> Option<String>) -> Vec<(String, String)> {
    let family: HashSet<&str> = mods.iter().filter_map(|m| m.parent.as_deref()).collect();
    let mut by: HashMap<(u64, Option<String>, String), Vec<&ModEntry>> = HashMap::new();
    for m in mods {
        if m.parent.is_some() { continue; }
        let Some(src) = &m.source else { continue };
        if src.file_id.is_none() || src.remote_updated.is_none() { continue; }
        let who = m.character.as_deref().unwrap_or("").trim().to_lowercase();
        by.entry((src.mod_id, variant(m), who)).or_default().push(m);
    }
    let mut out = Vec::new();
    for list in by.into_values().filter(|v| v.len() > 1) {
        let Some(newest) = list.iter().max_by_key(|m| (m.source.as_ref().and_then(|s| s.remote_updated), m.loaded(), m.installed_at)) else { continue };
        let (new_src, new_at) = (newest.source.as_ref().unwrap(), newest.source.as_ref().and_then(|s| s.remote_updated).unwrap_or(0));
        for m in &list {
            let src = m.source.as_ref().unwrap();
            if m.id == newest.id || m.loaded() || family.contains(m.id.as_str()) || src.file_id == new_src.file_id { continue; }
            if src.remote_updated.unwrap_or(0) >= new_at { continue; }
            let same_file = match (&src.file_name, &new_src.file_name) { (Some(a), Some(b)) => file_stem(a) == file_stem(b), _ => true };
            if same_file { out.push((m.id.clone(), newest.id.clone())); }
        }
    }
    out.sort();
    out
}

/// What makes a mod broken for the cleanup: no ini at all, or files its inis need that aren't there. None for a mod
/// that works.
fn broken_detail(problems: &[crate::ini::Problem]) -> Option<String> {
    let bad: Vec<&crate::ini::Problem> = problems.iter().filter(|p| matches!(p.kind.as_str(), "missing_file" | "no_ini" | "cut_off") && p.severity == "bad").collect();
    bad.first().map(|p| p.detail.clone())
}

/// Every mod the cleanup offers, biggest first: not turned on in `days` days, copies (the one on or the newest stays),
/// older versions and broken mods, each with all its reasons. `game` None reads every game. `broken` reads the mods'
/// inis, which takes a while on a big library, so a caller in a hurry leaves it out.
pub fn candidates(db: &Db, game: Option<&str>, days: i64, broken: bool) -> Result<Vec<Candidate>> {
    candidates_with(db, game, days, broken, &sidecar_variant, Stop::now(), now())
}

pub(super) fn candidates_with(db: &Db, game: Option<&str>, days: i64, broken: bool, variant: &dyn Fn(&ModEntry) -> Option<String>, stop: Stop, at: i64) -> Result<Vec<Candidate>> {
    let u = unused(db);
    let base = baseline(&u, at);
    let members = in_profiles(db);
    let mut out: Vec<Candidate> = Vec::new();
    let mut games = Vec::new();
    for g in crate::games::GAMES.iter().filter(|g| game.is_none_or(|x| x == g.id)) { games.push((g, library::list(db, g.id)?)); }
    let (all, mut before) = (games.iter().map(|g| g.1.len()).sum(), 0);
    for (g, mods) in &games {
        if mods.is_empty() { continue; }
        crate::progress::share(before, mods.len(), all, || {
            let last = last_on(db, g.id);
            let by_id: HashMap<&str, &ModEntry> = mods.iter().map(|m| (m.id.as_str(), m)).collect();
            let mut found: HashMap<String, Candidate> = HashMap::new();
            let mut add = |id: &str, r: Reason| {
                let Some(m) = by_id.get(id) else { return };
                found.entry(id.to_string()).or_insert_with(|| candidate(m, last.get(id).copied())).reasons.push(r);
            };
            let name_of = |id: &str| by_id.get(id).map(|m| m.name.clone());
            if days > 0 {
                for (id, idle) in unused_in(mods, &last, &members, base, days, at) {
                    add(&id, Reason { kind: "unused".into(), days: Some(idle), ..Default::default() });
                }
            }
            for d in crate::progress::aside(0.0, 0.4, || duplicates(g.id, mods, variant, stop)) {
                for id in &d.remove {
                    add(id, Reason { kind: "copy".into(), other: Some(d.keep.clone()), other_name: name_of(&d.keep), detail: Some(d.kind.clone()), ..Default::default() });
                }
            }
            for (old, new) in older_versions(mods, variant) {
                add(&old, Reason { kind: "older".into(), other_name: name_of(&new), other: Some(new), ..Default::default() });
            }
            if broken {
                for p in crate::progress::part(0.4, 1.0, || crate::ini::lint(db, g.id)).unwrap_or_default() {
                    if let Some(detail) = broken_detail(&p.problems) {
                        add(&p.mod_id, Reason { kind: "broken".into(), detail: Some(detail), ..Default::default() });
                    }
                }
            }
            out.extend(found.into_values());
        });
        before += mods.len();
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

// ── the daily run ──

/// At start: with "Clear unused mods after" on and no run in the last day, send the mods not turned on for that long to
/// the app's trash. The first time, or while the trash doesn't keep files, it moves nothing and returns them with
/// `ask`, so the page can show the list.
pub fn auto_run(db: &Db, data_dir: &std::path::Path) -> Result<AutoRun> { auto_run_at(db, data_dir, now()) }

pub(super) fn auto_run_at(db: &Db, data_dir: &std::path::Path, at: i64) -> Result<AutoRun> {
    let mut u = unused(db);
    if u.days <= 0 { return Ok(AutoRun::default()); }
    // a run a little under a day ago still counts as today's, so starting at the same time each day runs each day
    if u.last_run.is_some_and(|t| at - t < DAY - 3600) { return Ok(AutoRun::default()); }
    u.since.get_or_insert(at);
    u.last_run = Some(at);
    db.set_setting_json(SETTING, &u)?;
    let keeps_files = library::trash_days(db) > 0;
    let mut out = AutoRun { days: u.days, keeps_files, ..Default::default() };
    let base = baseline(&unused(db), at);
    let members = in_profiles(db);
    for g in crate::games::GAMES {
        let mods = library::list(db, g.id)?;
        if mods.is_empty() { continue; }
        note_loaded(db, g.id, &mods);
        let last = last_on(db, g.id);
        let idle = unused_in(&mods, &last, &members, base, u.days, at);
        for (id, days) in idle {
            let Some(m) = mods.iter().find(|m| m.id == id) else { continue };
            let mut c = candidate(m, last.get(&id).copied());
            c.reasons.push(Reason { kind: "unused".into(), days: Some(days), ..Default::default() });
            out.candidates.push(c);
        }
    }
    out.candidates.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    if out.candidates.is_empty() { return Ok(out); }
    if !u.allowed || !keeps_files { out.ask = true; return Ok(out); }
    let games: std::collections::BTreeSet<String> = out.candidates.iter().map(|c| c.game.clone()).collect();
    let mut before = 0;
    for game in games {
        let ids: Vec<String> = out.candidates.iter().filter(|c| c.game == game).map(|c| c.id.clone()).collect();
        let change = crate::progress::share(before, ids.len(), out.candidates.len(), || library::remove(db, data_dir, &game, &ids, "removed"))?;
        before += ids.len();
        out.moved.push(Moved { game, change });
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
