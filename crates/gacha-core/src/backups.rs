//! Copies of a mod's files taken right before the app changes them (a key rebind, a hash fix, an edit the AI helper
//! made), so every change can be undone and nothing the user made is lost. Each backup is a folder
//! `<data>/backups/<id>/` holding the files at their paths inside the mod folder, plus `manifest.json`.
//!
//! Restoring puts the copies back and first backs up what is there now, so the restore itself can be undone (redo).
//! Files the change created are listed in `created` and removed on restore. Owner: skeleton (used by the KEYBINDS,
//! FIXES and AI areas).
//!
//! The same folder also holds the daily copy of the database (db.rs), settings from before an import
//! (settings_file.rs) and the old data a reset moved aside (reset.rs). `entries` lists all of it for Settings ›
//! Storage, and `recycle` moves what the user picks to the Recycle Bin.

use crate::db::{now, Db};
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: String,
    pub game: String,
    pub mod_id: String,
    /// The mod folder when the backup was taken. Restore uses the mod's current folder when the library knows it
    /// (it may have been renamed or disabled since).
    pub mod_dir: String,
    /// Paths inside the mod folder, forward slashes, that were copied.
    pub files: Vec<String>,
    /// Paths that did not exist yet: the change creates them, so a restore removes them.
    pub created: Vec<String>,
    /// Folders that did not exist yet, the deepest last: a restore removes the ones that are empty again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made: Vec<String>,
    /// What the change was ("Rebound F6 to F7").
    pub label: String,
    pub at: i64,
    /// Taken before a change whose files weren't known in advance (a fixer run), and not trimmed to what changed
    /// yet. One left like this by a run that never finished (the app was closed) is trimmed when backups are listed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    /// Taken before a fix (a hash swap, an ORFix call, a fixer run), as opposed to an edit gachamod makes for itself
    /// (in-game switching, key changes). The mod's details list both with Undo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fix: bool,
    /// The fix whose files this put into the mod, by name. An update of the mod takes them out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The fix's name in what players say about it (votes.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The mod's files are as they were before this change, so it is undone. Only filled in by `list` for one mod,
    /// never saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
    /// The mod's files moved since (it was split, combined with other mods or a part turned off), so the copies no
    /// longer fit its folder and `restore` refuses them. Only filled in by `list` for one mod, never saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moved: bool,
}

/// Open backups a change in this run of the app is still working on.
fn active() -> std::sync::MutexGuard<'static, std::collections::HashSet<String>> {
    static ACTIVE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
    ACTIVE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn root(db: &Db) -> PathBuf { crate::pack::data_dir_of(db).join("backups") }

/// A path inside the mod folder, refusing anything that climbs out of it.
pub(crate) fn inside(base: &Path, rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(Error::Invalid(format!("Not a path inside the mod: {rel}")));
    }
    Ok(base.join(p))
}

fn new_id() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("{ms}-{}", N.fetch_add(1, Ordering::Relaxed))
}

/// Copy `files` (paths inside `mod_dir`) before changing them. Files that don't exist yet are noted as created.
pub fn take(db: &Db, game: &str, mod_id: &str, mod_dir: &Path, files: &[String], label: &str) -> Result<Backup> {
    take_in(&root(db), game, mod_id, mod_dir, files, label)
}

fn take_in(root: &Path, game: &str, mod_id: &str, mod_dir: &Path, files: &[String], label: &str) -> Result<Backup> {
    std::fs::create_dir_all(root)?;
    // a folder of its own, never one that is already there
    let (id, dir) = loop {
        let id = new_id();
        let dir = root.join(&id);
        match std::fs::create_dir(&dir) {
            Ok(()) => break (id, dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    };
    let mut b = Backup {
        id, game: game.into(), mod_id: mod_id.into(), mod_dir: mod_dir.to_string_lossy().into_owned(),
        files: vec![], created: vec![], made: vec![], label: label.into(), at: now(), open: false, fix: false, from: None, name: None, undone: false, moved: false,
    };
    let copied = (|| {
        for rel in files {
            let rel = rel.replace('\\', "/");
            let src = inside(mod_dir, &rel)?;
            if src.is_file() {
                let dst = inside(&dir, &rel)?;
                if let Some(p) = dst.parent() { std::fs::create_dir_all(p)?; }
                std::fs::copy(&src, &dst)?;
                b.files.push(rel);
            } else if !b.created.contains(&rel) {
                for (i, _) in rel.match_indices('/') {
                    let up = rel[..i].to_string();
                    if !b.made.contains(&up) && !inside(mod_dir, &up)?.exists() { b.made.push(up); }
                }
                b.created.push(rel);
            }
        }
        write_manifest(&dir, &b)
    })();
    // a backup cut short (a full disk, a refused path) would only be a nameless folder in Storage
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(b)
}

fn write_manifest(dir: &Path, b: &Backup) -> Result<()> {
    crate::xxmi::write_atomic(&dir.join("manifest.json"), &serde_json::to_vec_pretty(b)?)
}

/// `take` before a fix, which the mod's details then list with Undo.
pub fn take_fix(db: &Db, game: &str, mod_id: &str, mod_dir: &Path, files: &[String], label: &str) -> Result<Backup> {
    let mut b = take(db, game, mod_id, mod_dir, files, label)?;
    b.fix = true;
    write_manifest(&root(db).join(&b.id), &b)?;
    Ok(b)
}

/// Which fix a backup is of, once it was made. A name that can't be written down only means nobody can say how it went.
pub(crate) fn known_as(db: &Db, mut b: Backup, name: Option<String>) -> Backup {
    b.name = name;
    if let Err(e) = write_manifest(&root(db).join(&b.id), &b) { crate::logs::warn(format!("couldn't note which fix a backup is of: {e}")); }
    b
}

/// `take_fix` for the files of another download, `from`, that go into the mod.
pub fn take_from(db: &Db, game: &str, mod_id: &str, mod_dir: &Path, files: &[String], label: &str, from: Option<&str>) -> Result<Backup> {
    let mut b = take_fix(db, game, mod_id, mod_dir, files, label)?;
    b.from = from.map(String::from);
    write_manifest(&root(db).join(&b.id), &b)?;
    Ok(b)
}

/// The fixes that went into a mod (`take_from`) and are still in it, by name, without those in the folders `but`.
pub fn fixes_in(db: &Db, game: &str, mod_id: &str, but: &[String]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for b in list(db, Some(game), Some(mod_id)).unwrap_or_default().into_iter().filter(|b| !b.undone && !b.moved) {
        if !but.is_empty() && b.files.iter().chain(&b.created).all(|f| but.iter().any(|p| f.strip_prefix(p.as_str()).is_some_and(|r| r.starts_with('/')))) { continue; }
        if let Some(f) = b.from.filter(|f| !v.contains(f)) { v.push(f); }
    }
    v
}

/// Copy every one of `files` before a change that may touch any of them (a fixer, so it counts as a fix). `keep_only`
/// trims it afterwards to the files that did change.
pub fn take_open(db: &Db, game: &str, mod_id: &str, mod_dir: &Path, files: &[String], label: &str) -> Result<Backup> {
    let mut b = take(db, game, mod_id, mod_dir, files, label)?;
    b.open = true;
    b.fix = true;
    active().insert(b.id.clone());
    write_manifest(&root(db).join(&b.id), &b)?;
    Ok(b)
}

/// A backup of renames already made, taken afterwards (an install turned some of the mod's inis off before the mod
/// had an id). Each file is saved under its old name and its new name counts as created, so a restore renames it
/// back. Listed with the mod's fixes.
pub fn take_renamed(db: &Db, game: &str, mod_id: &str, mod_dir: &Path, renamed: &[(String, String)], label: &str) -> Result<Backup> {
    let news: Vec<String> = renamed.iter().map(|(_, to)| to.replace('\\', "/")).collect();
    let mut b = take(db, game, mod_id, mod_dir, &news, label)?;
    let dir = root(db).join(&b.id);
    let moved = (|| {
        b.files.clear();
        b.created.clear();
        for (from, to) in renamed {
            let (from, to) = (from.replace('\\', "/"), to.replace('\\', "/"));
            let saved = inside(&dir, &to)?;
            if !saved.is_file() { continue; }
            let dst = inside(&dir, &from)?;
            if let Some(p) = dst.parent() { std::fs::create_dir_all(p)?; }
            std::fs::rename(&saved, &dst)?;
            b.files.push(from);
            b.created.push(to);
        }
        b.fix = true;
        write_manifest(&dir, &b)
    })();
    if let Err(e) = moved {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(b)
}

/// Trim an open backup whose change never reported back: keep the copies that differ from the mod's files now.
fn settle_open(db: &Db, b: Backup) -> Option<Backup> {
    let dir = root(db).join(&b.id);
    let mod_dir = crate::library::mod_path(db, &b.game, &b.mod_id).ok().filter(|p| p.is_dir()).unwrap_or_else(|| PathBuf::from(&b.mod_dir));
    if !mod_dir.is_dir() { return Some(b); }
    let changed = differing(&dir, &mod_dir, &b.files);
    keep_only(db, b, &changed, &[]).ok().flatten()
}

/// The folder holding backup `id`'s copies.
pub fn folder(db: &Db, id: &str) -> PathBuf { root(db).join(id) }

/// Of `files` (paths inside the mod), the ones whose copy in `copies` (a backup's folder) differs from the file in
/// `mod_dir` now, or that are gone from it. A fixer that saves every file again changes their times but not their
/// bytes, and those copies aren't worth keeping.
pub fn differing(copies: &Path, mod_dir: &Path, files: &[String]) -> Vec<String> {
    files.iter().filter(|rel| {
        let (Ok(a), Ok(b)) = (inside(copies, rel), inside(mod_dir, rel)) else { return true };
        !same_bytes(&a, &b)
    }).cloned().collect()
}

/// Two files with the same bytes, read a piece at a time so big textures aren't read whole.
pub(crate) fn same_bytes(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    if !x.is_file() || !y.is_file() || x.len() != y.len() { return false; }
    let (Ok(mut f), Ok(mut g)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let (mut p, mut q) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let n = match f.read(&mut p) { Ok(n) => n, Err(_) => return false };
        if n == 0 { return true; }
        if g.read_exact(&mut q[..n]).is_err() || p[..n] != q[..n] { return false; }
    }
}

fn read_manifest(root: &Path, id: &str) -> Result<Backup> {
    if id.contains(['/', '\\', '.']) { return Err(Error::Invalid("Bad backup id".into())); }
    let text = std::fs::read(root.join(id).join("manifest.json")).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound { Error::Invalid("That backup is gone".into()) } else { e.into() }
    })?;
    let mut b: Backup = serde_json::from_slice(&text).map_err(|_| Error::Invalid("That backup is damaged, so it can't be restored".into()))?;
    // the folder's name is the id: one written in the file ("", "..") could point trimming and pruning at the whole
    // backups folder
    b.id = id.to_string();
    Ok(b)
}

/// Put a backup's files back. Returns the backup of what was there before, so the restore can be undone.
pub fn restore(db: &Db, id: &str) -> Result<Backup> {
    let b = read_manifest(&root(db), id)?;
    let current = crate::library::mod_path(db, &b.game, &b.mod_id).ok().filter(|p| p.is_dir());
    let before = crate::progress::part(0.0, 0.7, || restore_in(&root(db), id, current))?;
    // put-back parts can make a conflict again (or a removed one go away)
    crate::progress::aside(0.7, 1.0, || crate::library::recount_conflicts(db, &b.game));
    Ok(before)
}

fn restore_in(root: &Path, id: &str, current_dir: Option<PathBuf>) -> Result<Backup> {
    let b = read_manifest(root, id)?;
    let mod_dir = current_dir.unwrap_or_else(|| PathBuf::from(&b.mod_dir));
    if !mod_dir.is_dir() { return Err(Error::Invalid("The mod's folder is gone".into())); }
    if !fits(&b, &mod_dir) {
        return Err(Error::Invalid("The mod's files moved since this change (split, combined with other mods or a part turned off), so gachamod leaves them as they are".into()));
    }
    let touched: Vec<String> = b.files.iter().chain(&b.created).cloned().collect();
    let before = take_in(root, &b.game, &b.mod_id, &mod_dir, &touched, &format!("Before undoing: {}", b.label))?;
    if let Err(e) = put_back(root, &b, &mod_dir) {
        // a restore cut short (a file in use) puts back what was there, so the mod is never left half one way
        if crate::progress::aside(1.0, 1.0, || put_back(root, &before, &mod_dir)).is_ok() { let _ = std::fs::remove_dir_all(root.join(&before.id)); }
        return Err(e);
    }
    Ok(before)
}

/// A change that stopped halfway goes back, and its backup with it. Only files that differ by now are written: the one it
/// stopped at may be open in another program.
pub(crate) fn take_back(db: &Db, b: Backup, mod_dir: &Path) {
    let copies = folder(db, &b.id);
    let in_mod = |rel: &String| inside(mod_dir, rel).ok();
    for rel in differing(&copies, mod_dir, &b.files) {
        if let (Ok(from), Some(to)) = (inside(&copies, &rel), in_mod(&rel)) { let _ = copy_over(&from, &to); }
    }
    for p in b.created.iter().filter_map(in_mod).filter(|p| p.is_file()) { let _ = std::fs::remove_file(p); }
    for p in b.made.iter().rev().filter_map(in_mod) { let _ = std::fs::remove_dir(p); }
    crate::keys::settle(db, b, mod_dir);
}

/// `mod_dir` still holds what the backup was taken of. Copies put back after the mod moved into a folder with others
/// (or was split) would land beside the files they belong to, and copies of a part turned off since would bring back
/// a live folder with only those files in it.
fn fits(b: &Backup, mod_dir: &Path) -> bool {
    let moved = Path::new(&b.mod_dir) != mod_dir;
    let here = |r: &String| inside(mod_dir, r).ok();
    (!moved || b.files.iter().chain(&b.created).filter_map(here).any(|p| p.exists()))
        && b.files.iter().filter_map(here).all(|p| p.parent().is_some_and(Path::is_dir))
}

/// Copy a backup's files into `mod_dir` and remove the ones its change created.
fn put_back(root: &Path, b: &Backup, mod_dir: &Path) -> Result<()> {
    for rel in crate::progress::each(&b.files) {
        let dst = inside(mod_dir, rel)?;
        if let Some(p) = dst.parent() { std::fs::create_dir_all(p)?; }
        copy_over(&inside(&root.join(&b.id), rel)?, &dst)?;
    }
    for rel in &b.created {
        let p = inside(mod_dir, rel)?;
        if p.is_file() { std::fs::remove_file(p)?; }
    }
    for rel in b.made.iter().rev() { let _ = std::fs::remove_dir(inside(mod_dir, rel)?); }
    Ok(())
}

/// Copy `src` over `dst` through a file next to it, so a copy cut short (a full disk) never leaves `dst` half
/// written. A link is written through, like the change was.
fn copy_over(src: &Path, dst: &Path) -> Result<()> {
    let dst = match std::fs::symlink_metadata(dst) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(dst)?,
        _ => dst.to_path_buf(),
    };
    let mut name = dst.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".gachamod-tmp");
    let tmp = dst.with_file_name(name);
    let copied = std::fs::copy(src, &tmp).and_then(|_| std::fs::OpenOptions::new().write(true).open(&tmp)?.sync_all());
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    if let Err(e) = crate::ini::rename_retry(&tmp, &dst) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Trim a backup taken before a change whose files weren't known in advance: keep the copies of `changed`, note
/// `created` (removed on restore) and drop the rest. None, with the backup gone, when nothing changed.
pub fn keep_only(db: &Db, mut b: Backup, changed: &[String], created: &[String]) -> Result<Option<Backup>> {
    let dir = root(db).join(&b.id);
    let dropped: Vec<String> = b.files.iter().filter(|r| !changed.contains(r)).cloned().collect();
    b.files.retain(|r| changed.contains(r));
    b.open = false;
    active().remove(&b.id);
    for c in created { if !b.created.contains(c) { b.created.push(c.clone()); } }
    if b.files.is_empty() && b.created.is_empty() {
        let _ = std::fs::remove_dir_all(&dir);
        return Ok(None);
    }
    // the manifest first: when it can't be written (a full disk), every copy is still there for Undo
    write_manifest(&dir, &b)?;
    for rel in &dropped {
        if let Ok(p) = inside(&dir, rel) { let _ = std::fs::remove_file(p); }
    }
    Ok(Some(b))
}

/// Backups, newest first, optionally for one game or one mod. For one mod, each says whether it is undone or no
/// longer fits the mod's folder. A merged mod's split is kept under "<id>-split" (merged.rs, so a restore goes to the
/// folder it was taken in) and lists with the mod that kept the id.
pub fn list(db: &Db, game: Option<&str>, mod_id: Option<&str>) -> Result<Vec<Backup>> {
    let root = root(db);
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(&root) else { return Ok(out) };
    for e in crate::progress::each(rd.flatten().collect::<Vec<_>>()) {
        let Some(id) = e.file_name().to_str().map(String::from) else { continue };
        let Ok(mut b) = read_manifest(&root, &id) else { continue };
        let of = |m: &str| m == b.mod_id || b.mod_id.strip_suffix("-split") == Some(m);
        if game.is_some_and(|g| g != b.game) || mod_id.is_some_and(|m| !of(m)) { continue; }
        b.fix |= fix_label(&b.label);
        // left open by a run that never finished: trim it now (one a run is still working on is left out)
        if b.open {
            if active().contains(&b.id) { continue; }
            if let Some(b) = settle_open(db, b) { out.push(b); }
            continue;
        }
        out.push(b);
    }
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    if mod_id.is_some() {
        for b in &mut out {
            let dir = crate::library::mod_path(db, &b.game, &b.mod_id).ok().filter(|p| p.is_dir()).unwrap_or_else(|| PathBuf::from(&b.mod_dir));
            (b.moved, b.undone) = state_in(&root, b, &dir);
        }
    }
    Ok(out)
}

/// A fix taken before backups said so, known by its label (the labels `take_fix` callers use).
fn fix_label(l: &str) -> bool {
    l.starts_with("Fixed ") && l.contains(" for the game update") || l.starts_with("Added the ORFix call")
        || l.starts_with("Ran ") && l.contains(" on ")
}

/// Whether a backup no longer fits the mod's folder `dir`, and whether its change is undone there.
pub(crate) fn state_in(root: &Path, b: &Backup, dir: &Path) -> (bool, bool) {
    let moved = !fits(b, dir);
    (moved, !moved && is_undone(&root.join(&b.id), dir, b))
}

/// The files in `mod_dir` match the backup's copies and the files the change made are gone.
fn is_undone(copies: &Path, mod_dir: &Path, b: &Backup) -> bool {
    if b.files.is_empty() && b.created.is_empty() { return false; }
    differing(copies, mod_dir, &b.files).is_empty() && b.created.iter().all(|c| inside(mod_dir, c).is_ok_and(|p| !p.exists()))
}

/// Remove backups older than `days`. Returns how many went.
pub fn prune(db: &Db, days: i64) -> Result<usize> {
    let cut = now() - days * 86_400;
    let old: Vec<Backup> = list(db, None, None)?.into_iter().filter(|b| b.at < cut).collect();
    crate::fixlog::keep(db, &old);
    Ok(old.iter().filter(|b| std::fs::remove_dir_all(root(db).join(&b.id)).is_ok()).count())
}

/// Something in the backups folder, for the list in Settings › Storage. Mirrors `BackupEntry` in
/// src/lib/api/common.ts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Its file or folder name in the backups folder.
    pub id: String,
    /// "mod" (a mod's files from before a change), "database" (the daily copy of the database), "settings" (settings
    /// from before an import), "reset" (the old data a reset moved aside) or "other".
    pub kind: String,
    /// For "mod": the game, the mod and what the change was ("Rebound F6 to F7").
    pub game: Option<String>,
    pub mod_id: Option<String>,
    pub label: Option<String>,
    /// When it was taken, in seconds.
    pub at: i64,
    pub bytes: u64,
    /// Files copied ("mod"), or files inside it.
    pub files: u32,
    pub path: String,
}

/// Everything in the backups folder, newest first. Backups an unfinished run left open are trimmed first, and one a
/// change is still working on is left out.
pub fn entries(db: &Db) -> Vec<Entry> {
    let _ = crate::progress::aside(0.0, 0.3, || list(db, None, None));
    crate::progress::part(0.3, 1.0, || entries_in(&root(db)))
}

fn secs(t: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    t.ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

/// Bytes and files under a path (a file counts as one).
fn size_of(p: &Path) -> (u64, u32) {
    let mut out = (0u64, 0u32);
    for e in walkdir::WalkDir::new(p).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        out.0 += e.metadata().map(|m| m.len()).unwrap_or(0);
        out.1 += 1;
    }
    out
}

fn entries_in(root: &Path) -> Vec<Entry> {
    let mut out = vec![];
    let all: Vec<std::fs::DirEntry> = std::fs::read_dir(root).into_iter().flatten().flatten().collect();
    for e in crate::progress::each(all) {
        let id = e.file_name().to_string_lossy().into_owned();
        if active().contains(&id) { continue; }
        let path = e.path();
        let (bytes, files) = size_of(&path);
        // when it was made: copies keep the time of the file they copy, so creation comes first
        let at = e.metadata().ok().and_then(|m| secs(m.created()).or_else(|| secs(m.modified()))).unwrap_or(0);
        let mut it = Entry { id: id.clone(), kind: "other".into(), at, bytes, files, path: path.to_string_lossy().into_owned(), ..Default::default() };
        let low = id.to_lowercase();
        if path.is_dir() {
            if let Ok(b) = read_manifest(root, &id) {
                it.kind = "mod".into();
                it.files = b.files.len() as u32;
                (it.game, it.mod_id, it.label, it.at) = (Some(b.game), Some(b.mod_id), Some(b.label), b.at);
            } else if low.starts_with("before-reset-") {
                it.kind = "reset".into();
            }
        } else if low.starts_with("gachamod-") && low.ends_with(".sqlite") {
            it.kind = "database".into();
        } else if low.starts_with("settings-") && low.ends_with(".json") {
            it.kind = "settings".into();
        }
        out.push(it);
    }
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    out
}

/// Move backups (ids from `entries`) to the Recycle Bin. Returns the bytes moved. One a change is still working on
/// stays.
pub fn recycle(db: &Db, ids: &[String]) -> Result<u64> {
    let root = root(db);
    crate::fixlog::keep(db, &ids.iter().filter_map(|id| read_manifest(&root, id).ok()).map(|mut b| { b.fix |= fix_label(&b.label); b }).collect::<Vec<_>>());
    recycle_in(&root, ids)
}

fn recycle_in(root: &Path, ids: &[String]) -> Result<u64> {
    let mut paths = vec![];
    let mut bytes = 0;
    crate::progress::aside(0.0, 0.2, || -> Result<()> { for id in crate::progress::each(ids) {
        let mut parts = Path::new(id).components();
        if !matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
            return Err(Error::Invalid("Bad backup id".into()));
        }
        if active().contains(id) { continue; }
        let p = root.join(id);
        if !p.exists() { continue; }
        bytes += size_of(&p).0;
        paths.push(p);
    } Ok(()) })?;
    // tests delete for good, so they don't fill the Recycle Bin
    if cfg!(test) {
        for p in &paths { if p.is_dir() { std::fs::remove_dir_all(p)?; } else { std::fs::remove_file(p)?; } }
    } else {
        crate::progress::part(0.2, 1.0, || crate::recycle::to_recycle_bin(&paths))?;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("gm-backups-{name}-{}", new_id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// Installing and turning on a mod sets up in-game switching, which takes backups too. Those aren't fixes, and
    /// listing them under the mod's fixes showed two "changes" on a mod nobody had changed.
    #[test]
    fn only_fixes_count_as_fixes() {
        assert!(fix_label("Fixed Enhanced Xingqiu for the game update (5 hashes)"));
        assert!(fix_label("Added the ORFix call to Xingqiu.ini"));
        assert!(fix_label("Ran ZZZ Mod Fixer on Ellen"));
        assert!(!fix_label("Before switching Enhanced Xingqiu in game"));
        assert!(!fix_label("Before switching Enhanced Xingqiu in game again"));
        assert!(!fix_label("Rebound F6 to F7"));
        assert!(!fix_label("Before undoing: Added the ORFix call to Xingqiu.ini"));
    }

    #[test]
    fn take_and_restore_round_trip() {
        let base = temp("rt");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(m.join("sub")).unwrap();
        std::fs::write(m.join("a.ini"), "old a").unwrap();
        std::fs::write(m.join("sub/b.ini"), "old b").unwrap();
        let b = take_in(&root, "zzz", "7", &m, &["a.ini".into(), "sub\\b.ini".into(), "new.ini".into()], "Fix").unwrap();
        assert_eq!(b.files, vec!["a.ini", "sub/b.ini"]);
        assert_eq!(b.created, vec!["new.ini"]);
        std::fs::write(m.join("a.ini"), "new a").unwrap();
        std::fs::write(m.join("sub/b.ini"), "new b").unwrap();
        std::fs::write(m.join("new.ini"), "made").unwrap();
        let before = restore_in(&root, &b.id, None).unwrap();
        assert_eq!(std::fs::read_to_string(m.join("a.ini")).unwrap(), "old a");
        assert_eq!(std::fs::read_to_string(m.join("sub/b.ini")).unwrap(), "old b");
        assert!(!m.join("new.ini").exists());
        // redo: restoring the "before" backup brings the change back
        restore_in(&root, &before.id, None).unwrap();
        assert_eq!(std::fs::read_to_string(m.join("a.ini")).unwrap(), "new a");
        assert_eq!(std::fs::read_to_string(m.join("new.ini")).unwrap(), "made");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_backup_knows_when_its_change_is_undone() {
        let base = temp("undone");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join("a.ini"), "old a").unwrap();
        let b = take_in(&root, "zzz", "7", &m, &["a.ini".into(), "new.ini".into()], "Fix").unwrap();
        std::fs::write(m.join("a.ini"), "new a").unwrap();
        std::fs::write(m.join("new.ini"), "made").unwrap();
        assert!(!is_undone(&root.join(&b.id), &m, &b));
        let before = restore_in(&root, &b.id, None).unwrap();
        assert!(is_undone(&root.join(&b.id), &m, &b));
        assert!(!is_undone(&root.join(&before.id), &m, &before), "the redo copy isn't in effect");
        restore_in(&root, &before.id, None).unwrap();
        assert!(!is_undone(&root.join(&b.id), &m, &b));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_file_saved_again_with_the_same_bytes_is_not_a_change() {
        let base = temp("same");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join("a.ini"), "old a").unwrap();
        std::fs::write(m.join("big.dds"), vec![7u8; 200_000]).unwrap();
        std::fs::write(m.join("gone.ini"), "x").unwrap();
        let b = take_in(&root, "zzz", "7", &m, &["a.ini".into(), "big.dds".into(), "gone.ini".into()], "Fix").unwrap();
        // a fixer that rewrites everything: only a.ini really changes, and gone.ini is removed
        std::fs::write(m.join("a.ini"), "new a").unwrap();
        std::fs::write(m.join("big.dds"), vec![7u8; 200_000]).unwrap();
        std::fs::remove_file(m.join("gone.ini")).unwrap();
        assert_eq!(differing(&root.join(&b.id), &m, &b.files), vec!["a.ini", "gone.ini"]);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn entries_say_what_each_backup_is_and_recycle_moves_them() {
        let base = temp("entries");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join("a.ini"), "old a").unwrap();
        let b = take_in(&root, "zzz", "7", &m, &["a.ini".into()], "Rebound F6 to F7").unwrap();
        std::fs::write(root.join("gachamod-2026-11-17.sqlite"), "db").unwrap();
        std::fs::write(root.join("settings-2026-11-17-101010.000.json"), "{}").unwrap();
        std::fs::create_dir_all(root.join("before-reset-2026-11-18 165959")).unwrap();
        std::fs::write(root.join("before-reset-2026-11-18 165959").join("gachamod.sqlite"), "old").unwrap();
        let list = entries_in(&root);
        let kind = |id: &str| list.iter().find(|e| e.id == id).map(|e| e.kind.as_str());
        assert_eq!(kind(&b.id), Some("mod"));
        assert_eq!(kind("gachamod-2026-11-17.sqlite"), Some("database"));
        assert_eq!(kind("settings-2026-11-17-101010.000.json"), Some("settings"));
        assert_eq!(kind("before-reset-2026-11-18 165959"), Some("reset"));
        let one = list.iter().find(|e| e.id == b.id).unwrap();
        assert_eq!((one.game.as_deref(), one.label.as_deref(), one.files), (Some("zzz"), Some("Rebound F6 to F7"), 1));
        assert!(one.bytes >= 5);
        // a name that climbs out of the folder is refused, and nothing moves
        assert!(recycle_in(&root, &["..".into()]).is_err());
        assert!(recycle_in(&root, &["../mod".into()]).is_err());
        let reset = list.iter().find(|e| e.kind == "reset").unwrap().bytes;
        let moved = recycle_in(&root, &[b.id.clone(), "before-reset-2026-11-18 165959".into(), "missing".into()]).unwrap();
        assert_eq!(moved, one.bytes + reset);
        assert!(!root.join(&b.id).exists() && !root.join("before-reset-2026-11-18 165959").exists());
        assert!(m.join("a.ini").is_file(), "the mod's own files stay");
        assert_eq!(entries_in(&root).len(), 2);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_manifest_never_names_another_folder() {
        let base = temp("id");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join("a.ini"), "a").unwrap();
        let b = take_in(&root, "zzz", "7", &m, &["a.ini".into()], "Fix").unwrap();
        // a manifest edited by hand (or damaged) whose id is the whole backups folder
        let manifest = root.join(&b.id).join("manifest.json");
        let text = std::fs::read_to_string(&manifest).unwrap().replace(&format!("\"{}\"", b.id), "\"\"");
        std::fs::write(&manifest, text).unwrap();
        assert_eq!(read_manifest(&root, &b.id).unwrap().id, b.id);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_backup_cut_short_leaves_nothing() {
        let base = temp("short");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join("a.ini"), "a").unwrap();
        assert!(take_in(&root, "zzz", "7", &m, &["a.ini".into(), "../x.ini".into()], "Fix").is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_restore_cut_short_puts_the_files_back_as_they_were() {
        let base = temp("rollback");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(m.join("a.ini"), "old a").unwrap();
        std::fs::write(m.join("b.ini"), "old b").unwrap();
        let b = take_in(&root, "zzz", "7", &m, &["a.ini".into(), "b.ini".into()], "Fix").unwrap();
        std::fs::write(m.join("a.ini"), "new a").unwrap();
        // b.ini can't be written now: a folder took its place
        std::fs::remove_file(m.join("b.ini")).unwrap();
        std::fs::create_dir_all(m.join("b.ini")).unwrap();
        assert!(restore_in(&root, &b.id, None).is_err());
        assert_eq!(std::fs::read_to_string(m.join("a.ini")).unwrap(), "new a");
        assert!(m.join("b.ini").is_dir());
        let left: Vec<String> = std::fs::read_dir(&m).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left.len(), 2, "no copies left beside the files: {left:?}");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1, "the copy taken before the restore goes with it");
        let _ = std::fs::remove_dir_all(base);
    }

    /// A mod combined with others moves into a new folder: its old backups would put copies beside it.
    #[test]
    fn a_backup_that_no_longer_fits_the_mod_is_refused() {
        let base = temp("moved");
        let (root, m) = (base.join("backups"), base.join("mod"));
        std::fs::create_dir_all(m.join("Part")).unwrap();
        std::fs::write(m.join("a.ini"), "old a").unwrap();
        std::fs::write(m.join("Part/b.ini"), "old b").unwrap();
        let b = take_in(&root, "zzz", "7", &m, &["a.ini".into()], "Fix").unwrap();
        let p = take_in(&root, "zzz", "7", &m, &["Part/b.ini".into()], "Fix").unwrap();
        let top = base.join("top");
        std::fs::create_dir_all(&top).unwrap();
        std::fs::rename(&m, top.join("mod")).unwrap();
        assert!(restore_in(&root, &b.id, Some(top.clone())).is_err());
        assert!(!top.join("a.ini").exists());
        // a folder only renamed (turned off, moved to another group) still has the files
        assert!(restore_in(&root, &b.id, Some(top.join("mod"))).is_ok());
        // a part turned off since: its file would bring the part back with nothing else in it
        std::fs::rename(top.join("mod/Part"), top.join("mod/DISABLED Part")).unwrap();
        assert!(restore_in(&root, &p.id, Some(top.join("mod"))).is_err());
        assert!(!top.join("mod/Part").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn refuses_paths_outside_the_mod() {
        let base = temp("esc");
        assert!(take_in(&base.join("b"), "zzz", "1", &base, &["../x.ini".into()], "x").is_err());
        assert!(read_manifest(&base, "../x").is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
