//! Mods cleanup tests on temporary Mods folders. Times are passed in, so "40 days later" needs no waiting.
use super::*;
use crate::games::{self, GamePaths};
use crate::model::ModSource;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn temp(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(&format!("gachamod-cleanup-{tag}-")).tempdir().unwrap()
}

/// A ZZZ library with one mod per folder (each with its own ini, so none are copies), scanned.
fn library_of(dir: &Path, folders: &[&str]) -> Db {
    let imp = dir.join("ZZMI");
    let mods = imp.join("Mods");
    for (n, f) in folders.iter().enumerate() {
        fs::create_dir_all(mods.join(f)).unwrap();
        fs::write(mods.join(f).join("mod.ini"), format!("[TextureOverrideBody]\nhash = {n:08x}\n")).unwrap();
    }
    let db = Db::memory().unwrap();
    games::save_paths(&db, "zzz", &GamePaths {
        importer_dir: Some(imp.to_string_lossy().into_owned()), mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default()
    }).unwrap();
    let shared: crate::db::Shared = Arc::new(Mutex::new(db));
    library::scan(&shared, "zzz").unwrap();
    Arc::try_unwrap(shared).ok().unwrap().into_inner().unwrap()
}

fn mod_of(db: &Db, folder: &str) -> ModEntry {
    library::list(db, "zzz").unwrap().into_iter().find(|m| PathBuf::from(&m.path).ends_with(folder)).unwrap_or_else(|| panic!("no mod in {folder}"))
}

/// Favourite one, put one in a profile, and mark one as turned on 20 days after `t0`.
fn keep_some(db: &Db, t0: i64) {
    let mut fav = mod_of(db, "DISABLED Fav");
    fav.favorite = true;
    library::put_row(db, &fav).unwrap();
    db.conn.execute("INSERT INTO profiles (game, name, active, created_at, updated_at) VALUES ('zzz', 'Other', 0, 1, 1)", []).unwrap();
    let pid = db.conn.last_insert_rowid();
    db.conn.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, 1)", params![pid, mod_of(db, "DISABLED Member").id]).unwrap();
    // a mod that is off in a profile isn't kept for it
    db.conn.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, 0)", params![pid, mod_of(db, "DISABLED Idle").id]).unwrap();
    start_tracking(db).unwrap();
    db.conn.execute("INSERT INTO mod_last_on (game, mod_id, at) VALUES ('zzz', ?1, ?2)", params![mod_of(db, "DISABLED Recent").id, t0 + 20 * DAY]).unwrap();
}

const FOLDERS: [&str; 5] = ["On", "DISABLED Idle", "DISABLED Fav", "DISABLED Member", "DISABLED Recent"];

fn kinds(c: &Candidate) -> Vec<&str> { let mut k: Vec<&str> = c.reasons.iter().map(|r| r.kind.as_str()).collect(); k.sort(); k }

#[test]
fn the_setting_keeps_when_it_was_first_turned_on() {
    let db = Db::memory().unwrap();
    assert_eq!(unused(&db), Unused::default(), "Never is the default");
    let on = set_unused(&db, 60, None).unwrap();
    assert_eq!(on.days, 60);
    let since = on.since.expect("turning it on keeps the moment");
    db.set_setting_json(SETTING, &Unused { since: Some(since - 500), ..on.clone() }).unwrap();
    assert_eq!(set_unused(&db, 90, None).unwrap().since, Some(since - 500), "changing the days keeps the first time");
    assert_eq!(set_unused(&db, 45, None).unwrap().days, 0, "a number the setting doesn't offer reads as Never");
    assert!(set_unused(&db, 30, Some(true)).unwrap().allowed);
    // mods with no record count as used from the later of tracking and the setting
    assert_eq!(baseline(&Unused { tracked: Some(100), since: Some(300), ..Default::default() }, 900), 300);
    assert_eq!(baseline(&Unused { tracked: Some(400), since: Some(300), ..Default::default() }, 900), 400);
    assert_eq!(baseline(&Unused::default(), 900), 900, "with nothing tracked yet, every mod counts as used now");
}

/// Every game's mods are one count, though each is read twice (for copies, then for what is broken).
#[test]
fn the_list_counts_the_mods_of_every_game() {
    let d = temp("count");
    let db = library_of(d.path(), &FOLDERS);
    db.conn.execute("INSERT INTO mods (id, game, rel_path, data, scanned_at) SELECT id || '-gi', 'gi', rel_path, data, scanned_at FROM mods", []).unwrap();
    assert_eq!(crate::progress::counted(|| candidates_with(&db, None, 30, true, &|_| None, Stop::Never, now()).unwrap()).1, 2 * FOLDERS.len());
}

#[test]
fn a_mod_off_for_the_set_days_is_offered_and_favourites_profiles_and_recent_ones_never_are() {
    let d = temp("unused");
    let db = library_of(d.path(), &FOLDERS);
    let t0 = now() + 5;
    set_unused(&db, 30, None).unwrap();
    note_loaded(&db, "zzz", &library::list(&db, "zzz").unwrap());
    keep_some(&db, t0);

    assert!(candidates_with(&db, Some("zzz"), 30, false, &|_| None, Stop::Never, t0).unwrap().is_empty(), "nothing on the day it's turned on");
    let later = candidates_with(&db, Some("zzz"), 30, false, &|_| None, Stop::Never, t0 + 40 * DAY).unwrap();
    assert_eq!(later.len(), 1, "{later:?}");
    assert_eq!(later[0].id, mod_of(&db, "DISABLED Idle").id);
    assert_eq!(later[0].reasons, vec![Reason { kind: "unused".into(), days: Some(40), ..Default::default() }]);
    // the one turned on 20 days in shows once it's been off 30 days since
    let ids: Vec<String> = candidates_with(&db, Some("zzz"), 30, false, &|_| None, Stop::Never, t0 + 51 * DAY).unwrap().into_iter().map(|c| c.id).collect();
    assert!(ids.contains(&mod_of(&db, "DISABLED Recent").id) && ids.len() == 2, "{ids:?}");
    // a change that leaves a mod on counts as using it
    let idle = mod_of(&db, "DISABLED Idle");
    let before = now();
    note_on(&db, "zzz", &ModChange { changed: vec![ModEntry { enabled: true, ..idle.clone() }], ..Default::default() });
    assert!(last_on(&db, "zzz").get(&idle.id).is_some_and(|t| *t >= before));
}

#[test]
fn the_daily_run_asks_first_then_moves_to_the_trash_at_most_once_a_day() {
    let d = temp("auto");
    let data = d.path().join("data");
    fs::create_dir_all(&data).unwrap();
    let db = library_of(d.path(), &FOLDERS);
    let t0 = now() + 5;
    assert_eq!(auto_run_at(&db, &data, t0 + 400 * DAY).unwrap().days, 0, "Never does nothing");
    db.set_setting("trash.days", "7").unwrap();
    set_unused(&db, 30, None).unwrap();
    keep_some(&db, t0);
    let idle = mod_of(&db, "DISABLED Idle").id;

    let first = auto_run_at(&db, &data, t0 + 40 * DAY).unwrap();
    assert!(first.ask && first.keeps_files && first.moved.is_empty(), "the first list is shown before anything moves");
    assert_eq!(first.candidates.iter().map(|c| c.id.clone()).collect::<Vec<_>>(), vec![idle.clone()]);
    assert_eq!(library::list(&db, "zzz").unwrap().len(), 5);
    assert_eq!(auto_run_at(&db, &data, t0 + 40 * DAY + 3600).unwrap().days, 0, "once a day");

    set_unused(&db, 30, Some(true)).unwrap();
    let run = auto_run_at(&db, &data, t0 + 41 * DAY).unwrap();
    assert!(!run.ask);
    assert_eq!(run.moved.len(), 1);
    assert_eq!(run.moved[0].change.removed, vec![idle.clone()]);
    let trash = library::trash_list(&db, "zzz").unwrap();
    assert_eq!((trash.len(), trash[0].mod_id.as_str(), trash[0].reason.as_str()), (1, idle.as_str(), "removed"), "it went to the app's trash");
    let left: Vec<String> = library::list(&db, "zzz").unwrap().into_iter().map(|m| m.name).collect();
    assert_eq!(left.len(), 4, "the favourite, the profile's, the one on and the recent one stay: {left:?}");

    // while the trash deletes files at once, it asks every time instead of moving
    db.set_setting("trash.days", "0").unwrap();
    let asked = auto_run_at(&db, &data, t0 + 60 * DAY).unwrap();
    assert!(asked.ask && !asked.keeps_files && asked.moved.is_empty());
    assert_eq!(asked.candidates.len(), 1, "the one turned on 20 days in");
}

#[test]
fn copies_and_unused_mods_are_one_row_with_both_reasons() {
    let d = temp("both");
    let db = library_of(d.path(), &["DISABLED Maid", "DISABLED Maid copy"]);
    // the same files in both
    let a = mod_of(&db, "DISABLED Maid");
    let b = mod_of(&db, "DISABLED Maid copy");
    fs::write(Path::new(&b.path).join("mod.ini"), fs::read(Path::new(&a.path).join("mod.ini")).unwrap()).unwrap();
    let t0 = now() + 5;
    set_unused(&db, 30, None).unwrap();
    start_tracking(&db).unwrap();
    let found = candidates_with(&db, Some("zzz"), 30, false, &|_| None, Stop::Never, t0 + 31 * DAY).unwrap();
    assert_eq!(found.len(), 2, "{found:?}");
    let both: Vec<Vec<&str>> = found.iter().map(kinds).collect();
    assert!(both.contains(&vec!["copy", "unused"]) && both.contains(&vec!["unused"]), "{both:?}");
    let copy = found.iter().find(|c| kinds(c).contains(&"copy")).unwrap();
    let r = copy.reasons.iter().find(|r| r.kind == "copy").unwrap();
    assert!(r.other.is_some() && r.other.as_deref() != Some(copy.id.as_str()) && r.other_name.is_some());
    // with the setting at Never and no days asked for, only the copy is offered
    let copies = candidates_with(&db, Some("zzz"), 0, false, &|_| None, Stop::Never, t0 + 31 * DAY).unwrap();
    assert_eq!(copies.iter().map(kinds).collect::<Vec<_>>(), vec![vec!["copy"]]);
}

fn entry(id: &str, file: u64, updated: i64, file_name: &str, on: bool) -> ModEntry {
    ModEntry {
        id: id.into(), game: "zzz".into(), name: id.into(), enabled: on, installed_at: updated, character: Some("Ellen Joe".into()),
        source: Some(ModSource { site: "gamebanana".into(), mod_id: 5, file_id: Some(file), remote_updated: Some(updated), file_name: Some(file_name.into()), ..Default::default() }),
        ..Default::default()
    }
}

#[test]
fn an_older_version_is_the_same_file_from_before_the_page_was_updated() {
    let old = entry("old", 1, 100, "EllenMaid_v1.zip", false);
    let new = entry("new", 2, 200, "EllenMaid_v2.zip", true);
    let hair = entry("hair", 3, 100, "EllenMaid_Hair.zip", false); // another file of the page
    let used = entry("used", 4, 150, "EllenMaid v1.5.zip", true); // older, but on
    let same_time = entry("twin", 5, 200, "EllenMaid_v2b.zip", false); // installed with the newest
    let mut other_char = entry("jane", 6, 50, "EllenMaid_v0.zip", false);
    other_char.character = Some("Jane Doe".into());
    let mut variant = entry("variant", 7, 120, "EllenMaid_v1.zip", false);
    variant.notes = Some("variant".into());
    let mut sub = entry("sub", 8, 90, "EllenMaid_v1.zip", false);
    sub.parent = Some("new".into());
    let parent = entry("parent", 9, 80, "EllenMaid_v1.zip", false); // has a sub-mod: never offered
    let mut child = entry("child", 10, 80, "EllenMaid_v1.zip", false);
    child.parent = Some("parent".into());
    let pick = |m: &ModEntry| m.notes.clone();
    let found = older_versions(&[old, new, hair, used, same_time, other_char, variant, sub, parent, child], &pick);
    assert_eq!(found, vec![("old".to_string(), "new".to_string())]);
    assert_eq!(file_stem("Maid_v1.2.zip"), file_stem("Maid v1.3.7z"));
    assert_ne!(file_stem("Maid hair.zip"), file_stem("Maid.zip"));
}

#[test]
fn broken_means_no_ini_or_missing_files() {
    let p = |kind: &str, severity: &str| crate::ini::Problem { kind: kind.into(), severity: severity.into(), detail: format!("{kind} {severity}"), ..Default::default() };
    assert_eq!(broken_detail(&[p("overlap", "bad"), p("missing_file", "bad")]).as_deref(), Some("missing_file bad"));
    assert_eq!(broken_detail(&[p("no_ini", "bad")]).as_deref(), Some("no_ini bad"));
    assert_eq!(broken_detail(&[p("missing_file", "warn"), p("no_key", "bad")]), None);
}
