//! What was done to a game's mods to fix them, for History in Mods > Problems: every fix gachamod or a fixer made, and
//! every fixer run that changed nothing. The backups (backups.rs) know most of it, so this only writes down what they
//! don't keep: a run without a change, and what a backup was about once it is gone. Owner: FIXES area.

use crate::backups::{self, Backup};
use crate::db::{now, Db, Shared};
use crate::error::{Error, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS fix_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT, game TEXT NOT NULL, mod_id TEXT NOT NULL, name TEXT NOT NULL, at INTEGER NOT NULL,
  what TEXT NOT NULL, tool TEXT NOT NULL DEFAULT '', files INTEGER NOT NULL DEFAULT 0, backup TEXT UNIQUE,
  undone INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS fix_log_game ON fix_log (game, at);";

/// Changes to the table since it was first in a release.
pub(crate) fn migrate(db: &Db) -> Result<()> {
    if !db.has_column("fix_log", "fix")? { db.conn.execute_batch("ALTER TABLE fix_log ADD COLUMN fix TEXT")?; }
    Ok(())
}

/// Entries kept per game; older ones without a backup go.
const KEEP: i64 = 3000;
/// Hashes of one kind a report carries.
const HASHES: usize = 200;

/// One fix. Mirrors `FixMade` in src/lib/api/modtools.ts.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    pub id: i64,
    pub mod_id: String,
    /// The mod's name when it was noted.
    pub name: String,
    pub at: i64,
    /// What was done, in the backup's words ("Fixed Maid for the game update (3 hashes)").
    pub what: String,
    /// The fixer that ran; empty for gachamod's own fixes.
    pub tool: String,
    /// Files it changed or added.
    pub files: u32,
    /// Restoring it (`backups::restore`) undoes the fix. None: nothing was changed.
    pub backup: Option<String>,
    /// The backup isn't there any more.
    pub gone: bool,
    /// The mod's files are as they were before it.
    pub undone: bool,
    /// The mod's files moved since, so the backup doesn't fit them.
    pub moved: bool,
    /// Restoring this one makes an undone fix again.
    pub redo: Option<String>,
    /// The files it touched: undoing it takes later fixes of the same files along.
    pub touched: Vec<String>,
    /// Which fix it was, as players' answers name it (votes.rs). None for one from before gachamod wrote that down.
    pub fix: Option<String>,
    /// What the player said: it works, or it doesn't.
    pub vote: Option<bool>,
    /// How the fix went for other players, when enough of them said so.
    pub votes: Option<crate::votes::Votes>,
}

#[track_caller]
fn lock(shared: &Shared) -> Result<crate::db::Guard<'_>> {
    shared.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()))
}

/// The mod a fix is of: a split's copies are kept under "<id>-split".
fn mod_of(b: &Backup) -> &str { b.mod_id.strip_suffix("-split").unwrap_or(&b.mod_id) }

/// The fixer in "Ran <fixer> on <mod>".
fn tool_in(label: &str, name: &str) -> String {
    let Some(rest) = label.strip_prefix("Ran ") else { return String::new() };
    rest.strip_suffix(&format!(" on {name}")).or_else(|| rest.split_once(" on ").map(|(tool, _)| tool)).unwrap_or(rest).to_string()
}

fn name_of(dir: &str) -> String {
    let folder = Path::new(dir).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    crate::library::display_folder(&folder).to_string()
}

/// A fixer ran on a mod and changed nothing.
pub fn note_nothing(db: &Db, game: &str, mod_id: &str, name: &str, tool: &str, fix: Option<&str>) -> Result<()> {
    db.conn.execute("INSERT INTO fix_log (game, mod_id, name, at, what, tool, fix) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![game, mod_id, name, now(), format!("Ran {tool} on {name}"), tool, fix])?;
    Ok(())
}

/// Write down the fixes among these backups, with whether each is undone.
fn note(db: &Db, list: &[(Backup, bool)], names: &HashMap<String, String>) -> Result<()> {
    let mut st = db.conn.prepare("INSERT INTO fix_log (game, mod_id, name, at, what, tool, files, backup, undone, fix) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(backup) DO UPDATE SET undone = excluded.undone WHERE undone <> excluded.undone")?;
    for (b, undone) in list {
        let name = names.get(mod_of(b)).cloned().unwrap_or_else(|| name_of(&b.mod_dir));
        st.execute(params![b.game, mod_of(b), name, b.at, b.label, tool_in(&b.label, &name), (b.files.len() + b.created.len()) as u32, b.id, undone, b.name])?;
    }
    Ok(())
}

/// These backups are about to be removed: what they were stays in the history.
pub(crate) fn keep(db: &Db, going: &[Backup]) {
    let list: Vec<(Backup, bool)> = going.iter().filter(|b| b.fix).map(|b| {
        let dir = crate::library::mod_path(db, &b.game, &b.mod_id).ok().filter(|p| p.is_dir()).unwrap_or_else(|| PathBuf::from(&b.mod_dir));
        (b.clone(), backups::state_in(&backups::folder(db, ""), b, &dir).1)
    }).collect();
    let names = list.iter().filter_map(|(b, _)| Some((mod_of(b).to_string(), crate::library::get(db, &b.game, mod_of(b)).ok()?.name))).collect();
    if let Err(e) = note(db, &list, &names) { crate::logs::warn(format!("couldn't note what the backups were: {e}")); }
}

/// Every fix made or tried on the game's mods, newest first.
pub fn history(shared: &Shared, game: &str) -> Result<Vec<Made>> { history_of(shared, game, None) }

/// The same for one mod.
pub(crate) fn history_of(shared: &Shared, game: &str, only: Option<&str>) -> Result<Vec<Made>> {
    // the database is held for the lists only, not while the mods' files are compared with their copies
    let (all, mods, pages, root) = {
        let db = lock(shared)?;
        let all = backups::list(&db, Some(game), only)?;
        let list = crate::library::list(&db, game).unwrap_or_default();
        let pages: HashMap<String, u64> = list.iter().filter_map(|m| Some((m.id.clone(), crate::votes::page_of(m.source.as_ref())?))).collect();
        let mods: HashMap<String, (String, String)> = list.into_iter().map(|m| (m.id, (m.name, m.path))).collect();
        (all, mods, pages, backups::folder(&db, ""))
    };
    let fixes: Vec<&Backup> = all.iter().filter(|b| b.fix).collect();
    let mut states: HashMap<&str, (bool, bool)> = HashMap::new();
    for b in crate::progress::each(&fixes) {
        let dir = mods.get(&b.mod_id).map(|(_, path)| PathBuf::from(path)).filter(|p| p.is_dir()).unwrap_or_else(|| PathBuf::from(&b.mod_dir));
        let (moved, undone) = backups::state_in(&root, b, &dir);
        states.insert(&b.id, (moved, undone || made_again(&all, b)));
    }
    let names: HashMap<String, String> = mods.into_iter().map(|(id, (name, _))| (id, name)).collect();
    let noted: Vec<(Backup, bool)> = fixes.iter().map(|b| ((*b).clone(), states[b.id.as_str()].1)).collect();
    let rows: Vec<Made> = {
        let db = lock(shared)?;
        note(&db, &noted, &names)?;
        let mut st = db.conn.prepare("SELECT id, mod_id, name, fix_log.at, what, tool, files, backup, undone, fix_log.fix, vote FROM fix_log LEFT JOIN fix_votes ON entry = id
            WHERE fix_log.game = ?1 AND (?2 IS NULL OR mod_id = ?2) ORDER BY fix_log.at DESC, id DESC")?;
        let rows: Vec<Made> = st.query_map(params![game, only], |r| Ok(Made {
            id: r.get(0)?, mod_id: r.get(1)?, name: r.get(2)?, at: r.get(3)?, what: r.get(4)?, tool: r.get(5)?, files: r.get(6)?, backup: r.get(7)?, undone: r.get(8)?, fix: r.get(9)?, vote: r.get(10)?,
            ..Default::default()
        }))?.collect::<std::result::Result<_, _>>()?;
        if only.is_none() && rows.len() as i64 > KEEP {
            db.conn.execute("DELETE FROM fix_log WHERE game = ?1 AND at < ?2 AND (backup IS NULL OR undone = 1)", params![game, rows[KEEP as usize].at])?;
        }
        rows
    };
    let by_id: HashMap<&str, &Backup> = fixes.iter().map(|b| (b.id.as_str(), *b)).collect();
    Ok(rows.into_iter().map(|mut m| {
        m.votes = m.fix.as_deref().and_then(|f| crate::votes::about(f, pages.get(&m.mod_id).copied()));
        let Some(id) = m.backup.clone() else { return m };
        let Some(b) = by_id.get(id.as_str()) else { m.gone = true; return m };
        (m.moved, m.undone) = states[id.as_str()];
        m.touched = b.files.iter().chain(&b.created).cloned().collect();
        if m.undone && !made_again(&all, b) { m.redo = redo_of(&all, b).map(|r| r.id.clone()); }
        m
    }).collect())
}

/// The copy taken when a fix was undone (`backups::restore`), the newest one.
fn redo_of<'a>(all: &'a [Backup], b: &Backup) -> Option<&'a Backup> {
    let label = format!("Before undoing: {}", b.label);
    all.iter().find(|r| r.label == label && r.mod_id == b.mod_id && r.at >= b.at)
}

/// It was undone, and then the same fix was made anew: the files are as both left them, but only the newer one stands.
/// `all` is newest first.
fn made_again(all: &[Backup], b: &Backup) -> bool {
    let label = format!("Before undoing: {}", b.label);
    let newer = &all[..all.iter().position(|x| x.id == b.id).unwrap_or(0)];
    let Some(undone) = newer.iter().rposition(|r| r.label == label && r.mod_id == b.mod_id) else { return false };
    newer[..undone].iter().any(|n| n.fix && n.label == b.label && n.mod_id == b.mod_id)
}

/// The live `hash =` values of the inis among `files` in a folder.
fn hashes_in(dir: &Path, files: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for rel in files.iter().filter(|f| f.to_ascii_lowercase().ends_with(".ini")) {
        let Some(raw) = backups::inside(dir, rel).ok().and_then(|p| std::fs::read(p).ok()) else { continue };
        for line in &crate::keys::Doc::from_bytes(&raw).lines {
            let Some((k, v)) = crate::keys::kv(line) else { continue };
            let v = v.trim().trim_start_matches("0x").to_ascii_lowercase();
            if k == "hash" && v.len() == 8 && v.chars().all(|c| c.is_ascii_hexdigit()) { out.insert(v); }
        }
    }
    out
}

/// What a report about a fix that doesn't work says about it (telemetry.rs): the fix, the mod's page and the hashes. No
/// folder, no name of the PC and not the name the player gave the mod.
pub fn facts(db: &Db, game: &str, id: i64) -> Result<Value> {
    let row: Option<(String, String, i64, String, String, u32, Option<String>)> = db.conn.query_row(
        "SELECT mod_id, name, at, what, tool, files, backup FROM fix_log WHERE id = ?1 AND game = ?2", params![id, game],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))).optional()?;
    let Some((mod_id, name, at, what, tool, files, backup)) = row else { return Err(Error::Invalid("That fix isn't in the history any more".into())) };
    let m = crate::library::get(db, game, &mod_id).ok();
    let source = m.as_ref().and_then(|m| m.source.as_ref()).filter(|s| s.site == "gamebanana" && s.mod_id > 0);
    let dir = m.as_ref().map(|m| PathBuf::from(&m.path)).filter(|p| p.is_dir());
    let all = if backup.is_some() { backups::list(db, Some(game), Some(&mod_id))? } else { vec![] };
    let b = backup.and_then(|id| all.iter().find(|b| b.id == id));
    let (mut was, mut now, mut has) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    if let Some(b) = b {
        let touched: Vec<String> = b.files.iter().chain(&b.created).cloned().collect();
        was = hashes_in(&backups::folder(db, &b.id), &b.files);
        // an undone fix is in the copy taken when it was undone
        now = match redo_of(&all, b).filter(|_| b.undone) {
            Some(r) => hashes_in(&backups::folder(db, &r.id), &touched),
            None => dir.as_deref().map(|d| hashes_in(d, &touched)).unwrap_or_default(),
        };
        let both: BTreeSet<String> = was.intersection(&now).cloned().collect();
        was.retain(|h| !both.contains(h));
        now.retain(|h| !both.contains(h));
    }
    if was.is_empty() && now.is_empty() { has = dir.as_deref().map(|d| crate::ini::quick_facts(d).hashes.into_iter().collect()).unwrap_or_default(); }
    let some = |s: BTreeSet<String>| -> Vec<String> { s.into_iter().take(HASHES).collect() };
    let mut what = what;
    for n in [Some(name.as_str()), m.as_ref().map(|m| m.name.as_str())].into_iter().flatten().filter(|n| !n.is_empty()) { what = what.replace(n, "the mod"); }
    Ok(json!({
        "fix": crate::logs::scrub(&what), "tool": tool, "at": at, "files": files, "gameVersion": crate::fixes::info(game).current_version,
        "modPage": source.map(|s| s.mod_id), "modFile": source.and_then(|s| s.file_id),
        "hashesBefore": some(was), "hashesAfter": some(now), "hashes": some(has),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A library with one mod from GameBanana, "Maid", and the folder it is in.
    fn library() -> (tempfile::TempDir, Shared, String, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let mods = d.path().join("Mods");
        let dir = mods.join("Maid");
        std::fs::create_dir_all(&dir).unwrap();
        let source = crate::model::ModSource { site: "gamebanana".into(), mod_id: 531_212, file_id: Some(77), url: "https://gamebanana.com/mods/531212".into(), submitter: None, file_name: None, remote_updated: None };
        crate::library::write_sidecar(&dir, &crate::model::Sidecar { id: crate::library::new_id(), source: Some(source), ..Default::default() }).unwrap();
        std::fs::write(dir.join("mod.ini"), "[TextureOverrideBody]\nhash = 11111111\nib = ResourceBody\n[TextureOverrideHair]\nhash = 33333333\n").unwrap();
        let db = Db::open(&d.path().join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared: Shared = Arc::new(Mutex::new(db));
        let id = crate::library::scan(&shared, "zzz").unwrap()[0].id.clone();
        (d, shared, id, dir)
    }

    fn fix(shared: &Shared, id: &str, dir: &Path) -> Backup {
        let b = backups::take_fix(&shared.lock().unwrap(), "zzz", id, dir, &["mod.ini".into()], "Fixed Maid for the game update (1 hash)").unwrap();
        let text = std::fs::read_to_string(dir.join("mod.ini")).unwrap().replace("11111111", "22222222");
        std::fs::write(dir.join("mod.ini"), text).unwrap();
        b
    }

    #[test]
    fn a_fix_shows_with_its_state_and_stays_once_its_backup_is_gone() {
        let (_d, shared, id, dir) = library();
        assert!(history(&shared, "zzz").unwrap().is_empty());
        let b = fix(&shared, &id, &dir);
        // a key change is no fix
        backups::take(&shared.lock().unwrap(), "zzz", &id, &dir, &["mod.ini".into()], "Rebound F6 to F7").unwrap();
        let h = history(&shared, "zzz").unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].name.as_str(), h[0].files, h[0].tool.as_str(), h[0].backup.as_deref()), ("Maid", 1, "", Some(b.id.as_str())));
        assert!(!h[0].undone && !h[0].gone && !h[0].moved && h[0].redo.is_none());
        assert_eq!(h[0].touched, vec!["mod.ini"]);

        let before = backups::restore(&shared.lock().unwrap(), &b.id).unwrap();
        let h = history(&shared, "zzz").unwrap();
        assert!(h[0].undone);
        assert_eq!(h[0].redo.as_deref(), Some(before.id.as_str()));
        backups::restore(&shared.lock().unwrap(), &before.id).unwrap();
        assert!(!history(&shared, "zzz").unwrap()[0].undone);

        // the backup goes to the Recycle Bin: the entry says so instead of offering Undo
        backups::recycle(&shared.lock().unwrap(), &[b.id.clone()]).unwrap();
        let h = history(&shared, "zzz").unwrap();
        assert_eq!((h.len(), h[0].gone, h[0].undone, h[0].what.as_str()), (1, true, false, "Fixed Maid for the game update (1 hash)"));
    }

    #[test]
    fn a_fix_undone_and_made_anew_stands_once() {
        let (_d, shared, id, dir) = library();
        let first = fix(&shared, &id, &dir);
        // backups are told apart by the millisecond
        let later = || std::thread::sleep(std::time::Duration::from_millis(5));
        later();
        backups::restore(&shared.lock().unwrap(), &first.id).unwrap();
        later();
        let second = fix(&shared, &id, &dir);
        let of = |h: &[Made], b: &Backup| h.iter().find(|m| m.backup.as_deref() == Some(b.id.as_str())).cloned().unwrap();
        let h = history(&shared, "zzz").unwrap();
        let (old, new) = (of(&h, &first), of(&h, &second));
        assert_eq!((old.undone, old.redo.is_none(), new.undone), (true, true, false));
        // undoing the new one leaves the old one as it was, and only the new one can be made again
        later();
        backups::restore(&shared.lock().unwrap(), &second.id).unwrap();
        let h = history(&shared, "zzz").unwrap();
        let (old, new) = (of(&h, &first), of(&h, &second));
        assert_eq!((old.undone, old.redo.is_none(), new.undone, new.redo.is_some()), (true, true, true, true));
    }

    #[test]
    fn a_backup_nobody_listed_is_written_down_before_it_goes() {
        let (_d, shared, id, dir) = library();
        let b = fix(&shared, &id, &dir);
        backups::restore(&shared.lock().unwrap(), &b.id).unwrap();
        backups::recycle(&shared.lock().unwrap(), &[b.id]).unwrap();
        let h = history(&shared, "zzz").unwrap();
        assert_eq!((h.len(), h[0].gone, h[0].undone), (1, true, true));
    }

    #[test]
    fn a_run_that_changed_nothing_is_kept_too() {
        let (_d, shared, id, dir) = library();
        note_nothing(&shared.lock().unwrap(), "zzz", &id, "Maid", "ZZZ Mod Fixer", None).unwrap();
        note_nothing(&shared.lock().unwrap(), "zzz", &id, "Maid", "ZZZ Mod Fixer", None).unwrap();
        fix(&shared, &id, &dir);
        let h = history(&shared, "zzz").unwrap();
        assert_eq!(h.len(), 3);
        assert_eq!(h.iter().filter(|m| m.backup.is_none() && !m.gone && m.tool == "ZZZ Mod Fixer").count(), 2);
        assert!(history(&shared, "gi").unwrap().is_empty());
    }

    #[test]
    fn the_fixer_is_read_from_the_label() {
        assert_eq!(tool_in("Ran ZZZ Mod Fixer on Ellen", "Ellen"), "ZZZ Mod Fixer");
        assert_eq!(tool_in("Ran Fix on All on Ellen on ice", "Ellen on ice"), "Fix on All");
        assert_eq!(tool_in("Fixed Ellen for the game update", "Ellen"), "");
    }

    #[test]
    fn a_report_has_the_page_and_the_hashes_and_no_folder() {
        let (d, shared, id, dir) = library();
        let b = fix(&shared, &id, &dir);
        let made = history(&shared, "zzz").unwrap()[0].id;
        let f = facts(&shared.lock().unwrap(), "zzz", made).unwrap();
        assert_eq!((f["modPage"].as_u64(), f["modFile"].as_u64()), (Some(531_212), Some(77)));
        assert_eq!((&f["hashesBefore"], &f["hashesAfter"]), (&json!(["11111111"]), &json!(["22222222"])));
        assert_eq!(f["fix"], json!("Fixed the mod for the game update (1 hash)"));
        let text = f.to_string();
        assert!(!text.contains("Maid") && !text.contains("Mods") && !text.contains(&d.path().file_name().unwrap().to_string_lossy().into_owned()), "{text}");
        // undone first: the hashes the fix had put in are still told
        backups::restore(&shared.lock().unwrap(), &b.id).unwrap();
        assert_eq!(facts(&shared.lock().unwrap(), "zzz", made).unwrap()["hashesAfter"], json!(["22222222"]));
        assert!(facts(&shared.lock().unwrap(), "gi", made).is_err());
    }
}
