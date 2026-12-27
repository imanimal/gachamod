//! Leftovers: temporary files and folders a write, download, install or sign-in makes and removes when it's done,
//! but which stay when gachamod crashes or the PC loses power in the middle. `sweep` runs once a minute after each
//! start and deletes them. Only names gachamod itself makes are touched, only when they're older than `MIN_AGE` (so
//! nothing in use is taken), and links are never followed. Owner: SYSTEM.
//!
//! What is swept, and where:
//! - Every game's Mods folder, and its importer folder when that holds d3dx.ini (ShaderFixes and the rest): the
//!   temporary files of atomic writes (`<file>.gachamod-tmp`, `<file>.gachamod.tmp`), fixed files waiting to be put
//!   in place (`.<file>.gachamod-<8 hex>`) and pictures waiting to be put in place (`.gachamod-preview*`).
//! - XXMI Launcher's folder: the same file names.
//! - The data folder: atomic write files anywhere but the trash and the kept originals, `.part` files in the icon,
//!   banner, backup and cache folders, `.json.tmp` in extension data, sign-in copies of a browser's cookies
//!   (`gb-read`), the mod loader setup's downloads (`xxmi-setup`, after a day), and fixers' half-finished downloads
//!   and swaps (`.downloading-*` after a week, `.placing-*` and `.replaced-*` after a day).
//! - Files written beside a path the user picked (a .gmod export, an extension package): `track` notes each one
//!   in `<data>/temp-files.txt` while it's written and `untrack` drops it, so a crash leaves a line to sweep.
//! - The system temp folder: fixer logs (`gachamod-fixer-*.log`) and update installers and setup's own folders
//!   (`gachamod-setup-*`) from earlier runs.
//!
//! Left alone on purpose: staging, download `.part` files, `.gachamod-moving-*` and the AI helper's run folders have
//! their own cleanups (install.rs `clean_staging`, runner.rs `clean_parts`, library/removed.rs `sweep_moves`,
//! chat_cli.rs `sweep`). A mod folder named "DISABLED gachamod update …" or "DISABLED gachamod import …" can hold the
//! only copy of a mod after a crash, so it stays and shows in Mods as an off mod the user can remove.

use crate::db::Db;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// Younger than this, a temporary file may still be in use.
const MIN_AGE: Duration = Duration::from_secs(10 * 60);
const DAY: Duration = Duration::from_secs(24 * 3600);
const WEEK: Duration = Duration::from_secs(7 * 24 * 3600);
/// Paths `track` noted, one a line.
const TRACKED: &str = "temp-files.txt";

static DATA: Mutex<Option<PathBuf>> = Mutex::new(None);

/// What a sweep removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Swept { pub items: u32, pub bytes: u64 }

/// Where `track` keeps its list. Called once at start.
pub fn init(data_dir: &Path) { *DATA.lock().unwrap_or_else(|e| e.into_inner()) = Some(data_dir.to_path_buf()); }

fn tracked_file() -> Option<PathBuf> { DATA.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|d| d.join(TRACKED)) }

fn edit_tracked(f: impl FnOnce(&mut Vec<String>)) {
    let Some(list) = tracked_file() else { return };
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut lines: Vec<String> = fs::read_to_string(&list).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
    f(&mut lines);
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let _ = if lines.is_empty() { fs::remove_file(&list).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }) } else { crate::xxmi::write_atomic(&list, text.as_bytes()).map_err(|e| std::io::Error::other(e.to_string())) };
}

/// Note a temporary file written outside gachamod's own folders, so a crash before `untrack` leaves it to `sweep`.
pub fn track(path: &Path) {
    let p = path.to_string_lossy().into_owned();
    edit_tracked(|l| if !l.contains(&p) { l.push(p) });
}

/// The temporary file is gone or in place.
pub fn untrack(path: &Path) {
    let p = path.to_string_lossy().into_owned();
    edit_tracked(|l| l.retain(|x| *x != p));
}

fn age(m: &fs::Metadata) -> Duration { m.modified().ok().and_then(|t| t.elapsed().ok()).unwrap_or_default() }

/// A temporary file name gachamod makes inside mod, importer and XXMI folders.
fn is_temp_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    if n.ends_with(".gachamod-tmp") || n.ends_with(".gachamod.tmp") || n.starts_with(".gachamod-preview") { return true; }
    // ".<file>.gachamod-<8 hex>": a fixed file waiting to replace <file>
    n.starts_with('.') && n.rsplit_once(".gachamod-").is_some_and(|(_, id)| id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn remove(p: &Path, m: &fs::Metadata, out: &mut Swept) {
    let bytes = if m.is_dir() { dir_size(p) } else { m.len() };
    let gone = if m.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
    match gone {
        Ok(()) => { out.items += 1; out.bytes += bytes; }
        Err(e) => crate::logs::warn(format!("couldn't remove the leftover {}: {e}", p.display())),
    }
}

fn dir_size(p: &Path) -> u64 {
    walkdir::WalkDir::new(p).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()
}

/// Remove temporary files under `root` that pass `pick`, skipping folders `skip` names. Links aren't followed.
fn sweep_tree(root: &Path, skip: &dyn Fn(&Path) -> bool, pick: &dyn Fn(&Path, &str) -> bool, out: &mut Swept) {
    let walk = walkdir::WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| !(e.file_type().is_dir() && e.depth() > 0 && skip(e.path())));
    for e in walk.flatten() {
        if !e.file_type().is_file() { continue; }
        let name = e.file_name().to_string_lossy();
        if !pick(e.path(), &name) { continue; }
        let Ok(m) = e.metadata() else { continue };
        if age(&m) >= MIN_AGE { remove(e.path(), &m, out); }
    }
}

/// Remove the folders right under `dir` whose names start with `prefix` and are older than `min`.
fn sweep_dirs(dir: &Path, prefix: &str, min: Duration, out: &mut Swept) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().starts_with(prefix) { continue; }
        let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
        if m.is_dir() && age(&m) >= min { remove(&e.path(), &m, out); }
    }
}

/// The game folders to look in: each Mods folder, or the importer folder above it when that's XXMI's (it holds
/// d3dx.ini), plus XXMI Launcher's own folder.
fn game_roots(db: &Db) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| if p.is_dir() && !roots.iter().any(|r| p.starts_with(r)) { roots.retain(|r| !r.starts_with(&p)); roots.push(p); };
    for g in crate::games::all() {
        let Some(mods) = crate::games::paths(db, g.id).ok().and_then(|p| p.mods_dir).map(PathBuf::from) else { continue };
        match mods.parent() {
            Some(imp) if imp.join("d3dx.ini").is_file() => add(imp.to_path_buf()),
            _ => add(mods),
        }
    }
    if let Some(x) = crate::xxmi::find_root(db.setting("xxmi.root").ok().flatten().as_deref()) {
        // XXMI's own files sit a few levels down; its importer folders were added above
        if x.join("Resources").is_dir() { add(x); }
    }
    roots
}

/// Remove every leftover (see the module notes) in the game folders `roots` and the data folder. Runs off the main
/// thread, without the database lock.
pub fn sweep(roots: &[PathBuf], data_dir: &Path) -> Swept {
    let mut out = Swept::default();
    for root in roots { sweep_tree(root, &|_| false, &|_, n| is_temp_file(n), &mut out); }
    sweep_data(data_dir, &mut out);
    sweep_tracked(&mut out);
    if let Some(tmp) = system_temp() { sweep_system_temp(&tmp, &mut out); }
    if out.items > 0 {
        crate::logs::info(format!("removed {} leftover temporary files or folders ({} KB) from runs that didn't finish", out.items, out.bytes / 1024));
    }
    out
}

fn sweep_data(data: &Path, out: &mut Swept) {
    // the trash holds removed mods and originals the authors' files: never swept; staging and downloads have their own
    let skip = |p: &Path| p.parent() == Some(data) && p.file_name().is_some_and(|n| {
        let n = n.to_string_lossy().to_ascii_lowercase();
        matches!(n.as_str(), "trash" | "originals" | "staging" | "downloads" | "gb-read" | "xxmi-setup" | "fixers")
    });
    sweep_tree(data, &skip, &|p, n| {
        let n = n.to_ascii_lowercase();
        if n.ends_with(".gachamod-tmp") || n.ends_with(".gachamod.tmp") { return true; }
        let under = |dir: &str| p.strip_prefix(data).ok().and_then(|r| r.components().next()).is_some_and(|c| c.as_os_str().eq_ignore_ascii_case(dir));
        (n.ends_with(".part") && (under("icons") || under("backups") || under("media") || under("cache")))
            || (n.ends_with(".json.tmp") && under("extension-data"))
    }, out);
    // a sign-in's copy of the browser's cookies
    sweep_dirs(&data.join("gb-read"), "", MIN_AGE, out);
    // the mod loader setup unpacks and downloads here; the next setup starts over anyway
    sweep_dirs(&data.join("xxmi-setup"), "", DAY, out);
    for e in fs::read_dir(data.join("xxmi-setup")).into_iter().flatten().flatten() {
        let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
        if m.is_file() && age(&m) >= DAY { remove(&e.path(), &m, out); }
    }
    for g in fs::read_dir(data.join("fixers")).into_iter().flatten().flatten() {
        if !g.file_type().is_ok_and(|t| t.is_dir()) { continue; }
        sweep_dirs(&g.path(), ".downloading-", WEEK, out);
        sweep_dirs(&g.path(), ".placing-", DAY, out);
        sweep_dirs(&g.path(), ".replaced-", DAY, out);
    }
}

/// Files `track` noted that are still there: a crash came before `untrack`.
fn sweep_tracked(out: &mut Swept) {
    let Some(list) = tracked_file() else { return };
    let Ok(text) = fs::read_to_string(&list) else { return };
    let mut left = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let p = PathBuf::from(line);
        // only ever a temporary name, whatever the list says
        let name = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if !name.ends_with(".part") { continue; }
        match fs::symlink_metadata(&p) {
            Ok(m) if m.is_file() && age(&m) >= MIN_AGE => remove(&p, &m, out),
            Ok(_) => left.push(line.to_string()),
            Err(_) => {}
        }
    }
    edit_tracked(|l| *l = left);
}

/// The PC's own temporary folder, which a sandbox copy (sandbox.rs) leaves to the real one.
fn system_temp() -> Option<PathBuf> { (!crate::sandbox::on()).then(std::env::temp_dir) }

fn sweep_system_temp(tmp: &Path, out: &mut Swept) {
    let me = std::process::id();
    for e in fs::read_dir(tmp).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let ours = (name.starts_with("gachamod-fixer-") && name.ends_with(".log")) || name.starts_with("gachamod-setup-");
        if !ours || name.contains(&format!("-{me}-")) || name.ends_with(&format!("-{me}")) { continue; }
        let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
        if !m.file_type().is_symlink() && age(&m) >= DAY { remove(&e.path(), &m, out); }
    }
}

/// Sweep a minute after start, off the main thread, unless "storage.trim" is "0" (Settings, Storage).
pub fn sweep_later(db: crate::db::Shared, data_dir: PathBuf) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        let Ok(d) = db.lock() else { return };
        if d.setting("storage.trim").ok().flatten().as_deref() == Some("0") { return; }
        let roots = game_roots(&d);
        drop(d);
        sweep(&roots, &data_dir);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old(p: &Path) {
        let f = fs::File::options().write(true).open(p).unwrap();
        f.set_modified(std::time::SystemTime::now() - Duration::from_secs(3600)).unwrap();
    }

    #[test]
    fn names_it_takes_and_names_it_leaves() {
        for n in ["d3dx_user.ini.gachamod-tmp", "mod.ini.gachamod.tmp", ".gachamod-preview.png", ".mod.ini.gachamod-0a1b2c3d"] {
            assert!(is_temp_file(n), "{n}");
        }
        for n in ["mod.ini", ".gachamod.json", "d3dx.ini.gachamod.bak", ".gachamod-nested.json", ".mod.ini.gachamod-xyz", "notes.tmp", "x.part"] {
            assert!(!is_temp_file(n), "{n}");
        }
    }

    #[test]
    fn sweeps_old_leftovers_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("gachamod-leftovers-{}", crate::library::new_id()));
        let data = root.join("data");
        let mods = root.join("Mods").join("Ellen");
        for d in [&mods, &data.join("icons"), &data.join("trash/zzz/1/Mod"), &data.join("gb-read/read-1")] { fs::create_dir_all(d).unwrap(); }
        let files = [
            (mods.join("mod.ini.gachamod-tmp"), true, true),
            (mods.join("fresh.ini.gachamod-tmp"), false, false),
            (mods.join("mod.ini"), true, false),
            (data.join("icons/a.ico.part"), true, true),
            (data.join("trash/zzz/1/Mod/mod.ini.gachamod-tmp"), true, false),
            (data.join("settings.json.gachamod-tmp"), true, true),
        ];
        for (p, make_old, _) in &files { fs::write(p, "x").unwrap(); if *make_old { old(p); } }
        let mut out = Swept::default();
        sweep_tree(&root.join("Mods"), &|_| false, &|_, n| is_temp_file(n), &mut out);
        sweep_data(&data, &mut out);
        for (p, _, gone) in &files { assert_eq!(!p.exists(), *gone, "{}", p.display()); }
        // a sign-in copy is a folder; it is new here, so it stays until it's old
        assert!(data.join("gb-read/read-1").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_sandbox_leaves_the_pcs_temporary_files_alone() {
        assert_eq!(system_temp(), Some(std::env::temp_dir()));
        assert_eq!(crate::sandbox::with_root(&std::env::temp_dir().join("sb"), system_temp), None);
    }

    #[test]
    fn what_setup_left_in_the_system_temp_goes_after_a_day() {
        let root = std::env::temp_dir().join(format!("gachamod-leftovers-{}", crate::library::new_id()));
        fs::create_dir_all(&root).unwrap();
        // the names setup gives its folders now (crates/gacha-trust) and in alpha 3 and 4, a new one, and somebody else's
        let all = [("gachamod-setup-0a1b2c3d", 2, true), ("gachamod-setup-update-4", 2, true), ("gachamod-setup-ff", 0, false), ("gachamod.txt", 2, false)];
        for (n, days, _) in all {
            let f = fs::File::create(root.join(n)).unwrap();
            f.set_modified(std::time::SystemTime::now() - DAY * days).unwrap();
        }
        sweep_system_temp(&root, &mut Swept::default());
        for (n, _, gone) in all { assert_eq!(!root.join(n).exists(), gone, "{n}"); }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn tracked_files_go_when_left_behind() {
        let root = std::env::temp_dir().join(format!("gachamod-tracked-{}", crate::library::new_id()));
        fs::create_dir_all(&root).unwrap();
        init(&root);
        let (left, done, not_temp) = (root.join("export.gachamod.part"), root.join("other.part"), root.join("keep.txt"));
        for p in [&left, &not_temp] { fs::write(p, "x").unwrap(); old(p); }
        track(&left);
        track(&done);
        untrack(&done);
        track(&not_temp);
        let mut out = Swept::default();
        sweep_tracked(&mut out);
        assert!(!left.exists() && not_temp.exists());
        assert!(!root.join(TRACKED).exists());
        fs::remove_dir_all(&root).unwrap();
    }
}
