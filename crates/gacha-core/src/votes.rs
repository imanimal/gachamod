//! What players say about fixes: for how many each one worked, and this player's own answers.
//!
//! The counts are in `curated/votes.json`, made once a day from the answers (scripts/fix-votes.mjs) and read with the other files from
//! GitHub (patches.rs): `{ "<fix>": { "yes": 41, "no": 4 } }`. A fix has one name, in that file, in the history (fixlog.rs) and in an answer:
//!
//! | name | fix |
//! |---|---|
//! | `zzz/3.0/belle` | gachamod's own for what 3.0 changed on Belle; `zzz/1.1-3.0/belle` when the mod was from before 1.1 |
//! | `zzz/fixer/vonks-zzz-mod-fixer@812` | a fixer, by its source in the fix data, and which file of it |
//! | `zzz/file/orfix` | a repair of the mod's files, by its kind (ini.rs `ProblemFix`) |
//! | any of them and `#531212` | the same on that one GameBanana mod |
//!
//! The player's answers are kept here and go out with the usage counts' timer (telemetry.rs `flush`). Owner: FIXES area.

use crate::db::{now, Db, Shared};
use crate::error::{Error, Result};
use crate::fixlog::{self, Made};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

pub(crate) const MAX_BYTES: usize = 1024 * 1024;
const BUNDLED: &str = include_str!("../../../curated/votes.json");
const SAVED: &str = "patches.votes";
/// Fewer answers than this say nothing about a fix, so nothing is said.
const ENOUGH: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Count { yes: u32, no: u32 }

/// How a fix went for the players who said so. Mirrors `FixVotes` in src/lib/api/modtools.ts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Votes {
    pub yes: u32,
    pub no: u32,
    /// All of them had it on this very mod.
    pub own: bool,
    /// It didn't work for more than half of them: it's never made by itself, nor by Fix all.
    pub fails: bool,
}

type Counts = BTreeMap<String, Count>;
static NOW: RwLock<Option<Arc<Counts>>> = RwLock::new(None);

fn parse(text: &str) -> Result<Counts> {
    if text.len() > MAX_BYTES { return crate::patches::bad("votes.json", "it is too big"); }
    let mut all: Counts = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let named = |k: &str| k.len() <= 200 && k.contains('/') && k.chars().all(|c| c.is_alphanumeric() || "/.-_@#".contains(c));
    if !all.keys().all(|k| named(k)) { return crate::patches::bad("votes.json", "a fix"); }
    all.retain(|_, c| u64::from(c.yes) + u64::from(c.no) >= ENOUGH);
    Ok(all)
}

fn put(counts: Option<Counts>) { if let Ok(mut now) = NOW.write() { *now = counts.map(Arc::new); } }

/// The copy read last, or the one this version came with.
fn counts() -> Arc<Counts> {
    if let Some(c) = NOW.read().ok().and_then(|c| c.clone()) { return c; }
    put(Some(parse(BUNDLED).unwrap_or_default()));
    NOW.read().ok().and_then(|c| c.clone()).unwrap_or_default()
}

pub fn load(db: &Db) { put(db.setting(SAVED).ok().flatten().and_then(|t| parse(&t).ok())); }

/// Keep a copy from GitHub. True when it says something new.
pub fn save(db: &Db, text: &str) -> Result<bool> {
    let new = parse(text)?;
    if db.setting(SAVED)?.as_deref() == Some(text) { return Ok(false); }
    db.set_setting(SAVED, text)?;
    let news = *counts() != new;
    put(Some(new));
    Ok(news)
}

/// What players say about a fix, on this GameBanana mod when enough of them had it there.
pub fn about(fix: &str, page: Option<u64>) -> Option<Votes> {
    let all = counts();
    let of = |name: &str, own: bool| all.get(name).map(|c| Votes { yes: c.yes, no: c.no, own, fails: c.no > c.yes });
    page.and_then(|p| of(&format!("{fix}#{p}"), true)).or_else(|| of(fix, false))
}

/// The same for a fixer before it's downloaded: its newest file anybody said something about.
pub(crate) fn about_fixer(fixer: &str, page: Option<u64>) -> Option<Votes> {
    let from = format!("{fixer}@");
    let file = counts().range(from.clone()..).map(|(k, _)| k).take_while(|k| k.starts_with(&from)).filter_map(|k| k[from.len()..].parse::<u64>().ok()).max()?;
    about(&format!("{from}{file}"), page)
}

/// The number of the mod's page on GameBanana.
pub(crate) fn page_of(source: Option<&crate::model::ModSource>) -> Option<u64> { source.filter(|s| s.site == "gamebanana" && s.mod_id > 0).map(|s| s.mod_id) }

// ── this player's answers ──

/// `vote`: 1 works, 0 doesn't, none: taken back or never given. `sent`: the last one that went out. `page` and `file`: the mod on GameBanana
/// and the date of its file when the answer was given. `closed`: the question in the mod's details was put away.
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS fix_votes (
  entry INTEGER PRIMARY KEY, game TEXT NOT NULL, fix TEXT, page INTEGER, file INTEGER, vote INTEGER, sent INTEGER, at INTEGER NOT NULL, closed INTEGER NOT NULL DEFAULT 0
);";
/// The random id the answers carry, so a changed one replaces the first. It's no other event's id, and only made for an answer.
pub(crate) const ID: &str = "votes.id";
/// Shorter runs of a game (a crash at the start, a launcher closing) show nobody a mod.
const PLAYED_SECS: i64 = 120;

fn lock(shared: &Shared) -> Result<crate::db::Guard<'_>> { shared.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into())) }

/// The player says a fix in the history works, or doesn't, or takes that back (None).
pub fn vote(db: &Db, game: &str, entry: i64, works: Option<bool>) -> Result<()> {
    let of: Option<(String, Option<String>)> = db.conn.query_row("SELECT mod_id, fix FROM fix_log WHERE id = ?1 AND game = ?2", params![entry, game], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let Some((mod_id, fix)) = of else { return Err(Error::Invalid("That fix isn't in the history any more".into())) };
    let source = crate::library::get(db, game, &mod_id).ok().and_then(|m| m.source);
    let (page, file) = (page_of(source.as_ref()), source.and_then(|s| s.remote_updated));
    // what it was about stays as it went out, so the new answer lands on the old one
    db.conn.execute("INSERT INTO fix_votes (entry, game, fix, page, file, vote, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        ON CONFLICT(entry) DO UPDATE SET vote = excluded.vote, at = excluded.at, fix = iif(sent IS NULL, excluded.fix, fix), page = iif(sent IS NULL, excluded.page, page), file = iif(sent IS NULL, excluded.file, file)",
        params![entry, game, fix, page.map(|p| p as i64), file, works, now()])?;
    Ok(())
}

/// The question about a fix was put away: it isn't asked again.
pub fn close_question(db: &Db, game: &str, entry: i64) -> Result<()> {
    db.conn.execute("INSERT INTO fix_votes (entry, game, at, closed) VALUES (?1, ?2, ?3, 1) ON CONFLICT(entry) DO UPDATE SET closed = 1", params![entry, game, now()])?;
    Ok(())
}

/// When the game was last started and then closed, and when it was started if it still runs.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Played { from: i64, open: i64 }
fn played_key(game: &str) -> String { format!("votes.played.{game}") }

/// A game started or closed (the game-state watcher).
pub fn on_game_state(db: &Db, game: &str, running: bool) { game_state_at(db, game, running, now()); }
fn game_state_at(db: &Db, game: &str, running: bool, at: i64) {
    let mut p: Played = db.setting_json(&played_key(game)).ok().flatten().unwrap_or_default();
    if running { p.open = at; }
    else { if p.open > 0 && at - p.open >= PLAYED_SECS { p.from = p.open; } p.open = 0; }
    let _ = db.set_setting_json(&played_key(game), &p);
}

/// The fix a mod's details ask about: its last one, once the game ran and closed since, with the mod on. Asked until it's answered or put away.
pub fn question(shared: &Shared, game: &str, mod_id: &str) -> Result<Option<Made>> {
    let (from, m) = { let db = lock(shared)?; (db.setting_json::<Played>(&played_key(game))?.unwrap_or_default().from, crate::library::get(&db, game, mod_id)?) };
    if from == 0 || !m.enabled { return Ok(None); }
    let Some(last) = fixlog::history_of(shared, game, Some(mod_id))?.into_iter().find(|f| f.backup.is_some() && !f.undone) else { return Ok(None) };
    let closed: bool = lock(shared)?.conn.query_row("SELECT closed FROM fix_votes WHERE entry = ?1", [last.id], |r| r.get(0)).optional()?.unwrap_or(false);
    let fits = last.fix.is_some() && last.vote.is_none() && !last.moved && (m.installed_at..=from).contains(&last.at);
    Ok((fits && !closed).then_some(last))
}

/// An answer that hasn't gone out yet, as it is now.
pub(crate) struct Unsent { entry: i64, vote: Option<bool>, pub event: Value }

/// The answers given, changed or taken back since the last send. Only what the table in docs/telemetry.md lists goes: no names, no paths.
pub(crate) fn unsent(db: &Db) -> Result<Vec<Unsent>> {
    type Row = (i64, String, String, Option<i64>, Option<i64>, Option<bool>, i64);
    let mut st = db.conn.prepare("SELECT entry, game, fix, page, file, vote, at FROM fix_votes WHERE vote IS NOT sent AND fix IS NOT NULL ORDER BY at, entry LIMIT 500")?;
    let rows: Vec<Row> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.collect::<std::result::Result<_, _>>()?;
    if rows.is_empty() { return Ok(vec![]); }
    let id = match db.setting(ID)? { Some(id) => id, None => { let id = crate::telemetry::random_id(); db.set_setting(ID, &id)?; id } };
    Ok(rows.into_iter().map(|(entry, game, fix, page, file, vote, at)| {
        let works = match vote { Some(true) => "yes", Some(false) => "no", None => "taken back" };
        let props = json!({ "voter": id, "game": game, "fix": fix, "mod": page, "mod_file": file, "works": works });
        let mut body = crate::telemetry::hand_sent(db, "fix vote", props.as_object().cloned().unwrap_or_default());
        let mut event = body["batch"][0].take();
        event["timestamp"] = chrono::DateTime::from_timestamp(at, 0).unwrap_or_default().to_rfc3339().into();
        Unsent { entry, vote, event }
    }).collect())
}

/// These went out. One changed meanwhile goes again.
pub(crate) fn mark_sent(db: &Db, list: &[Unsent]) -> Result<()> {
    for v in list { db.conn.execute("UPDATE fix_votes SET sent = ?2 WHERE entry = ?1", params![v.entry, v.vote])?; }
    Ok(())
}

#[cfg(test)]
pub(crate) fn forget() { put(None); }

#[cfg(test)]
mod tests;
