//! The author's copy of each mod file gachamod changes, kept from before its first change, so a mod can go back to
//! exactly what it was whatever happened in between: several edits, Undo and Redo, or a change that taking out by its
//! markers didn't fully reverse. `<data>/originals/<game>/<mod id>/` holds the copies at their paths inside the mod
//! folder (under `files/`), plus `manifest.json` with a fingerprint of each version gachamod wrote since.
//!
//! A copy only counts while the file is one of those versions, or the copy itself. When the mod was updated or edited
//! by hand since, the copy is out of date: nothing uses it, and the next write keeps a new one. A mod's copies go
//! when its record is forgotten for good (`forget`); otherwise they stay, since they are what puts a mod back as the
//! author made it. Settings, Storage lists them and clears them (`clear`). Writers call `keep` before every write. keys.rs puts the copy back when a file it
//! writes has none of gachamod's markers left, so a writer that changes a file without leaving a marker must not
//! share a file with it. Another program's copy (IMM's, taken over by `adopt`) is used only by "Put back original
//! files" (`author`), since that program's changes carry no markers. Owner: skeleton (used by KEYBINDS).

use crate::db::Db;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How many written versions of one file are remembered (Undo and Redo go back to earlier ones).
const KEEP_WRITTEN: usize = 64;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Manifest { files: BTreeMap<String, Entry> }

#[derive(Debug, Default, Serialize, Deserialize)]
struct Entry {
    written: Vec<String>,
    /// The copy is another program's (`adopt`): only `author` uses it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    other: bool,
}

/// One file gachamod is about to write.
pub struct Write<'a> {
    /// Path inside the mod folder, forward slashes.
    pub rel: &'a str,
    /// The file now.
    pub before: &'a [u8],
    /// The file now with gachamod's own marked changes taken out: what is kept when there is no usable copy yet.
    pub clean: &'a [u8],
    /// What gachamod writes.
    pub after: &'a [u8],
}

/// FNV-1a over the bytes, and the length. The same in every build, which std's hasher doesn't promise.
fn print(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes { h ^= u64::from(*b); h = h.wrapping_mul(0x0100_0000_01b3); }
    format!("{h:016x}-{}", bytes.len())
}

fn safe_id(s: &str) -> bool { !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }

fn root(db: &Db) -> PathBuf { crate::pack::data_dir_of(db).join("originals") }

fn mod_dir(root: &Path, game: &str, mod_id: &str) -> Result<PathBuf> {
    if !safe_id(game) || !safe_id(mod_id) { return Err(Error::Invalid("Bad mod id".into())); }
    Ok(root.join(game).join(mod_id))
}

fn read(dir: &Path) -> Manifest {
    std::fs::read(dir.join("manifest.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The copy of `rel` when `current` is the copy or a version gachamod wrote since, and whether it is another
/// program's.
fn usable(m: &Manifest, dir: &Path, rel: &str, current: &[u8]) -> Option<(Vec<u8>, bool)> {
    let e = m.files.get(rel)?;
    let copy = std::fs::read(crate::backups::inside(&dir.join("files"), rel).ok()?).ok()?;
    (copy == current || e.written.contains(&print(current))).then_some((copy, e.other))
}

/// Before writing: keep the author's copy of each file that has no usable one, and note what will be written.
pub fn keep(db: &Db, game: &str, mod_id: &str, writes: &[Write]) -> Result<()> { keep_in(&root(db), game, mod_id, writes) }

fn keep_in(root: &Path, game: &str, mod_id: &str, writes: &[Write]) -> Result<()> {
    if writes.is_empty() { return Ok(()); }
    let dir = mod_dir(root, game, mod_id)?;
    std::fs::create_dir_all(&dir)?;
    let mut m: Manifest = crate::xxmi::read_own(&dir.join("manifest.json"))?;
    for w in writes {
        let rel = w.rel.replace('\\', "/");
        if usable(&m, &dir, &rel, w.before).is_none() {
            let copy = crate::backups::inside(&dir.join("files"), &rel)?;
            if let Some(p) = copy.parent() { std::fs::create_dir_all(p)?; }
            crate::xxmi::write_atomic(&copy, w.clean)?;
            m.files.insert(rel.clone(), Entry::default());
        }
        let e = m.files.entry(rel).or_default();
        let p = print(w.after);
        e.written.retain(|x| *x != p);
        e.written.push(p);
        if e.written.len() > KEEP_WRITTEN { e.written.drain(..e.written.len() - KEEP_WRITTEN); }
    }
    write_manifest(&dir, &m)
}

/// Whole or not at all: a manifest that can't be read makes every copy look out of date, and the next write would
/// keep a new copy over the author's.
fn write_manifest(dir: &Path, m: &Manifest) -> Result<()> {
    crate::xxmi::write_atomic(&dir.join("manifest.json"), &serde_json::to_vec_pretty(m)?)
}

/// The author's copy of `rel`, when the file is still as gachamod left it (`current` is what is there now).
pub fn original(db: &Db, game: &str, mod_id: &str, rel: &str, current: &[u8]) -> Option<Vec<u8>> {
    original_in(&root(db), game, mod_id, rel, current)
}

fn original_in(root: &Path, game: &str, mod_id: &str, rel: &str, current: &[u8]) -> Option<Vec<u8>> {
    copy_in(root, game, mod_id, rel, current).filter(|(_, other)| !other).map(|(c, _)| c)
}

fn copy_in(root: &Path, game: &str, mod_id: &str, rel: &str, current: &[u8]) -> Option<(Vec<u8>, bool)> {
    let dir = mod_dir(root, game, mod_id).ok()?;
    usable(&read(&dir), &dir, &rel.replace('\\', "/"), current)
}

/// Like `original`, but also a copy another program kept (`adopt`). For "Put back original files", which undoes that
/// program's edits too.
pub fn author(db: &Db, game: &str, mod_id: &str, rel: &str, current: &[u8]) -> Option<Vec<u8>> {
    copy_in(&root(db), game, mod_id, rel, current).map(|(c, _)| c)
}

/// Take another program's copy of a file it changed without markers (IMM keeps the author's inis in
/// DISABLED_IMM_INI_BACKUP before it edits keys), when the file has no usable copy yet. Only `author` uses such a
/// copy: an edit of gachamod's that leaves no marker keeps the other program's changes. True when it was taken.
pub fn adopt(db: &Db, game: &str, mod_id: &str, rel: &str, copy: &[u8], current: &[u8]) -> Result<bool> {
    adopt_in(&root(db), game, mod_id, rel, copy, current)
}

fn adopt_in(root: &Path, game: &str, mod_id: &str, rel: &str, copy: &[u8], current: &[u8]) -> Result<bool> {
    let dir = mod_dir(root, game, mod_id)?;
    let rel = rel.replace('\\', "/");
    let mut m: Manifest = crate::xxmi::read_own(&dir.join("manifest.json"))?;
    if usable(&m, &dir, &rel, current).is_some() { return Ok(false); }
    let path = crate::backups::inside(&dir.join("files"), &rel)?;
    if let Some(p) = path.parent() { std::fs::create_dir_all(p)?; }
    crate::xxmi::write_atomic(&path, copy)?;
    m.files.insert(rel, Entry { written: vec![print(current)], other: true });
    write_manifest(&dir, &m)?;
    Ok(true)
}

// ── cleaning up ──

fn dir_bytes(dir: &Path) -> u64 {
    walkdir::WalkDir::new(dir).follow_links(false).into_iter().flatten()
        .filter(|e| e.file_type().is_file()).map(|e| e.metadata().map(|m| m.len()).unwrap_or(0)).sum()
}

/// Forget the copies of one mod, in every game. For a mod whose record is gone for good.
pub fn forget(db: &Db, mod_id: &str) {
    if !safe_id(mod_id) { return; }
    for e in std::fs::read_dir(root(db)).into_iter().flatten().flatten() {
        // a link in place of a game's folder isn't followed
        if !e.file_type().is_ok_and(|t| t.is_dir()) { continue; }
        let dir = e.path().join(mod_id);
        if dir.is_dir() { let _ = std::fs::remove_dir_all(dir); }
    }
}

/// Delete copies, one game's or every game's (`game` None). With `only_gone`, only the copies of mods that are in
/// neither the library nor the trash, which nothing can put back. Returns the bytes freed.
pub fn clear(db: &Db, game: Option<&str>, only_gone: bool) -> Result<u64> {
    let exists = |id: &str| db.conn.query_row("SELECT 1 FROM mods WHERE id = ?1", [id], |_| Ok(())).is_ok() || crate::library::in_trash(db, id);
    clear_in(&root(db), game, only_gone.then_some(&exists as &dyn Fn(&str) -> bool))
}

/// `exists` tells which mod ids still exist; copies of those stay. None deletes every copy.
fn clear_in(root: &Path, game: Option<&str>, exists: Option<&dyn Fn(&str) -> bool>) -> Result<u64> {
    let mut freed = 0;
    let inside = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().collect::<Vec<_>>();
    // a link in place of a game's folder isn't followed
    let games: Vec<PathBuf> = inside(root).into_iter()
        .filter(|g| g.file_type().is_ok_and(|t| t.is_dir()) && game.is_none_or(|x| g.file_name().to_string_lossy().eq_ignore_ascii_case(x))).map(|g| g.path()).collect();
    let (all, mut done) = (games.iter().map(|g| inside(g).len()).sum(), 0);
    for gp in games {
        for m in inside(&gp) {
            crate::progress::count(done, all);
            done += 1;
            let mp = m.path();
            if !mp.is_dir() || exists.is_some_and(|f| f(&m.file_name().to_string_lossy())) { continue; }
            let n = dir_bytes(&mp);
            std::fs::remove_dir_all(&mp)?;
            freed += n;
        }
        // a game's folder left empty goes too
        let _ = std::fs::remove_dir(&gp);
    }
    crate::progress::count(done, all);
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_list_that_cant_be_read_costs_no_author_copy() {
        let root = temp("held");
        keep_in(&root, "gi", "one", &[w(b"author", b"edit")]).unwrap();
        let held = crate::xxmi::hold(&root.join("gi/one/manifest.json"));
        let r = keep_in(&root, "gi", "one", &[Write { rel: "sub/a.ini", before: b"edit", clean: b"edit", after: b"second edit" }]);
        drop(held);
        assert!(r.is_err());
        assert_eq!(original_in(&root, "gi", "one", "sub/a.ini", b"edit").as_deref(), Some(&b"author"[..]));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn clearing_keeps_what_still_exists() {
        let root = temp("clear");
        keep_in(&root, "gi", "alive", &[w(b"author", b"edit")]).unwrap();
        keep_in(&root, "gi", "gone", &[w(b"author", b"edit")]).unwrap();
        keep_in(&root, "zzz", "other", &[w(b"author", b"edit")]).unwrap();
        let alive = |id: &str| id == "alive";
        assert!(clear_in(&root, Some("gi"), Some(&alive)).unwrap() > 0);
        assert!(original_in(&root, "gi", "alive", "sub/a.ini", b"edit").is_some());
        assert!(original_in(&root, "gi", "gone", "sub/a.ini", b"edit").is_none());
        assert!(original_in(&root, "zzz", "other", "sub/a.ini", b"edit").is_some(), "another game's copies stay");
        assert!(clear_in(&root, None, None).unwrap() > 0);
        assert!(original_in(&root, "gi", "alive", "sub/a.ini", b"edit").is_none());
        assert!(!root.join("gi").exists(), "an empty game folder goes");
        let _ = std::fs::remove_dir_all(root);
    }

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("gm-originals-{name}-{}", crate::library::new_id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn w<'a>(before: &'a [u8], after: &'a [u8]) -> Write<'a> { Write { rel: "sub\\a.ini", before, clean: before, after } }

    #[test]
    fn kept_once_and_follows_every_write() {
        let root = temp("follow");
        assert!(original_in(&root, "gi", "m1", "sub/a.ini", b"author").is_none(), "nothing kept yet");
        keep_in(&root, "gi", "m1", &[w(b"author", b"edit 1")]).unwrap();
        keep_in(&root, "gi", "m1", &[w(b"edit 1", b"edit 2")]).unwrap();
        // the copy is still the author's, from any version gachamod wrote (Undo goes back to edit 1)
        for now in [&b"edit 2"[..], b"edit 1", b"author"] {
            assert_eq!(original_in(&root, "gi", "m1", "sub/a.ini", now).as_deref(), Some(&b"author"[..]));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn out_of_date_after_an_update_or_a_hand_edit() {
        let root = temp("stale");
        keep_in(&root, "gi", "m1", &[w(b"v1", b"v1 edited")]).unwrap();
        // the mod was updated: its new file isn't something gachamod wrote, so the old copy isn't used
        assert!(original_in(&root, "gi", "m1", "sub/a.ini", b"v2").is_none());
        // the next write keeps the new version as the original
        keep_in(&root, "gi", "m1", &[Write { rel: "sub/a.ini", before: b"v2", clean: b"v2", after: b"v2 edited" }]).unwrap();
        assert_eq!(original_in(&root, "gi", "m1", "sub/a.ini", b"v2 edited").as_deref(), Some(&b"v2"[..]));
        assert!(original_in(&root, "gi", "m1", "sub/a.ini", b"v1 edited").is_none(), "the old versions are forgotten");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn another_programs_copy_is_only_for_put_back() {
        let root = temp("adopt");
        assert!(adopt_in(&root, "gi", "m1", "a.ini", b"author", b"imm edit").unwrap());
        assert!(original_in(&root, "gi", "m1", "a.ini", b"imm edit").is_none());
        assert_eq!(copy_in(&root, "gi", "m1", "a.ini", b"imm edit").map(|(c, _)| c).as_deref(), Some(&b"author"[..]));
        // a gachamod edit on top keeps the copy, still only for put back
        keep_in(&root, "gi", "m1", &[Write { rel: "a.ini", before: b"imm edit", clean: b"imm edit", after: b"imm edit; gachamod" }]).unwrap();
        assert!(original_in(&root, "gi", "m1", "a.ini", b"imm edit; gachamod").is_none());
        assert_eq!(copy_in(&root, "gi", "m1", "a.ini", b"imm edit; gachamod").map(|(c, _)| c).as_deref(), Some(&b"author"[..]));
        // a file that already has a copy keeps it
        assert!(!adopt_in(&root, "gi", "m1", "a.ini", b"other", b"imm edit").unwrap());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_odd_ids_and_paths() {
        let root = temp("odd");
        assert!(keep_in(&root, "gi", "../x", &[w(b"a", b"b")]).is_err());
        assert!(keep_in(&root, "gi", "m1", &[Write { rel: "../a.ini", before: b"a", clean: b"a", after: b"b" }]).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
