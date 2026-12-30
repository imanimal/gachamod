//! The mod library: what is in a game's Mods folder, turning mods on and off, their metadata, characters and the
//! trash. Owner: LIBRARY area (docs/spec.md, "Library").
//!
//! Mods live where 3DMigoto loads them, in the importer's Mods folder. A mod is off when its folder name, or the name
//! of any folder above it up to Mods, starts with `DISABLED` (3DMigoto skips `DISABLED*` at every level). Each mod
//! folder holds a `.gachamod.json` sidecar (model::Sidecar) so it keeps its id and details through renames, moves and
//! transfers. The `mods` table is a cache of the last scan, updated in place by every change.
//!
//! Saved options: 3DMigoto rewrites d3dx_user.ini in full and drops the values of mods it didn't load. So turning a
//! mod off first copies its values into `mod_vars`, and turning it on writes them back under its new path (or later,
//! when the game is running then). Rows in `mod_vars` for a mod that is on are writes still waiting for the game to
//! close; rows for a mod that is off are its kept values.

use crate::db::{now, Db, Shared};
use crate::error::{Error, IoAt, Result};
use crate::ini::{self, QuickFacts, VarValue};
use crate::aliases::Matcher;
use crate::model::{Character, ModChange, ModEntry, Recount, Sidecar, DISABLED_PREFIX, SIDECAR_FILE};
use crate::{devtools, games, launch, managers, previews, profiles};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS mods (
    id TEXT PRIMARY KEY,
    game TEXT NOT NULL,
    rel_path TEXT NOT NULL,
    data TEXT NOT NULL,
    scanned_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mods_by_game ON mods (game);
CREATE TABLE IF NOT EXISTS characters (
    game TEXT NOT NULL,
    name TEXT NOT NULL,
    gb_category_id INTEGER,
    icon TEXT,
    sort INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (game, name)
);
CREATE TABLE IF NOT EXISTS trash (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game TEXT NOT NULL,
    mod_id TEXT NOT NULL,
    name TEXT NOT NULL,
    kept_path TEXT NOT NULL,
    original_rel TEXT NOT NULL,
    size INTEGER NOT NULL DEFAULT 0,
    reason TEXT NOT NULL,
    removed_at INTEGER NOT NULL,
    data TEXT
);
CREATE TABLE IF NOT EXISTS mod_vars (
    game TEXT NOT NULL,
    mod_id TEXT NOT NULL,
    ini TEXT NOT NULL,
    var TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (game, mod_id, ini, var)
);
";

pub fn migrate(db: &Db) -> Result<()> {
    if !db.has_column("trash", "data")? {
        db.conn.execute_batch("ALTER TABLE trash ADD COLUMN data TEXT")?;
    }
    // characters the player has (CREATE ... IF NOT EXISTS)
    db.conn.execute_batch(crate::owned::SCHEMA)?;
    // the size and time of the sidecar a mod's row was last read from (`stamp`)
    if !db.has_column("mods", "side")? { db.conn.execute_batch("ALTER TABLE mods ADD COLUMN side TEXT")?; }
    // removed mods whose files are gone (CREATE ... IF NOT EXISTS, safe on every database)
    db.conn.execute_batch(removed::ARCHIVE_SCHEMA)?;
    Ok(())
}

mod listing;
pub(crate) use listing::{Kind, Listing};
mod origin;
pub(crate) use origin::{holds_others, pieces, CameFrom, PartMark, Piece, PART_FILE};
use origin::same_download;
mod parts;
pub use parts::{merge, parts, parts_in, set_part, ModPart};
pub(crate) use parts::{drawn_by, same_look};
mod bodies;
pub(crate) use bodies::{a_skin, another_form, fit_together, for_outfit, forget as forget_bodies, never_together};
mod splits;
pub use splits::{leave_splits, put_together, splits, take_apart, Split, SplitBack, SplitPart, SplitsDone};
pub(crate) use splits::states_of;
mod together;
pub use together::{off_for, together};
mod states;
pub use states::put_back;
pub(crate) use states::{noted, put};
mod own;
pub use own::Own;
mod pages;
pub use pages::{set_pages, PageLink};
mod removed;
#[cfg(test)]
pub(crate) use removed::binned;
pub(crate) use removed::{last_trash_id, replaced_copy};
pub use removed::{archive_forget, archive_list, drop_removed, expired_trash_ids, in_trash, purge_expired, purge_expired_shared, removed_by_gb, trash_days, trash_purge, unsourced_to_recycle_bin, ArchiveEntry, Removed, UNDO_SECS};

/// IMM keeps every mod here (3DMigoto skips it because of the DISABLED prefix) ...
pub const IMM_STORE: &str = "DISABLED - ALL MODS ARE STORED HERE (Managed by IMM)";
/// ... and links the enabled ones into here.
pub const IMM_LINKS: &str = "DO NOT MODIFY (Managed by IMM)";

/// Fields the user can change on a mod. `None` leaves a field alone; an empty string clears a text field.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MetaPatch {
    pub name: Option<String>,
    pub character: Option<String>,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
    pub favorite: Option<bool>,
    pub nsfw: Option<bool>,
    pub version: Option<String>,
    /// Make it a sub-mod of this mod (an id), or "" to make it a mod of its own again.
    pub parent: Option<String>,
    /// The official outfit it is for (an id from outfits.json), "default" for the usual look, or "" to let gachamod
    /// find it again.
    pub outfit: Option<String>,
    /// Leave it out of fixes that run on many mods at once or by themselves (Sidecar::no_auto_fix).
    pub no_auto_fix: Option<bool>,
    /// Of its sets that are versions of the same thing, the one for the game (Sidecar::versions).
    pub pick: Option<String>,
}

/// A character name with its GameBanana category and icon, as the UI found it in GameBanana's category tree.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CharacterRef {
    pub name: String,
    pub gb_category_id: Option<u64>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashEntry {
    pub id: i64,
    pub game: String,
    pub mod_id: String,
    pub name: String,
    pub original_rel: String,
    pub size: u64,
    /// "removed" or "replaced" (an update kept the old copy).
    pub reason: String,
    pub removed_at: i64,
}

// ── sidecar helpers, used by every area that places a mod folder ──

/// A new random mod id (32 hex characters).
pub fn new_id() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    hex::encode(b)
}

/// What a mod's folder has for a sidecar.
enum Side {
    /// None, or an empty one: a mod gachamod hasn't met.
    New,
    Read(Sidecar),
    /// It is there and can't be read now (`xxmi::read_there`). What it holds isn't known, so nothing is written over it.
    Held(std::io::Error),
    /// Its text isn't a sidecar's anymore.
    Damaged,
}

fn look(dir: &Path) -> Side {
    match crate::xxmi::read_there(&dir.join(SIDECAR_FILE)) {
        Ok(b) if b.as_ref().is_none_or(|b| b.is_empty()) => Side::New,
        Ok(b) => b.and_then(|b| serde_json::from_str(std::str::from_utf8(&b).ok()?.trim_start_matches('\u{feff}')).ok()).map_or(Side::Damaged, Side::Read),
        Err(e) => Side::Held(e),
    }
}

pub fn read_sidecar(dir: &Path) -> Option<Sidecar> { match look(dir) { Side::Read(s) => Some(s), _ => None } }

/// The sidecar as the library's row knows it.
pub(crate) fn from_row(e: &ModEntry) -> Sidecar {
    let picture = e.preview.as_deref();
    Sidecar {
        format: 1, id: e.id.clone(), name: e.name.clone(), character: e.character.clone(), source: e.source.clone(), version: e.version.clone(),
        installed_at: e.installed_at, tags: e.tags.clone(), notes: e.notes.clone(), favorite: e.favorite, nsfw: e.nsfw,
        preview: picture.filter(|p| p.starts_with("https://") || p.starts_with("http://")).map(String::from),
        custom_preview: picture.filter(|_| e.custom_preview).map(|p| name_of(Path::new(p))),
        parent: e.parent.clone(), no_auto_fix: e.no_auto_fix, no_page: e.no_page, goes: e.goes,
        outfit: e.outfit_set.then(|| e.outfit.clone().unwrap_or_else(|| crate::outfits::DEFAULT.into())), ..Default::default()
    }
}

/// The mod's sidecar, or one from its row when the folder has none or a damaged one. An error when it is there and can't
/// be read: a change saved without knowing what it holds would drop the rest.
pub(crate) fn sidecar_of_entry(dir: &Path, e: &ModEntry) -> Result<Sidecar> {
    let mut sc = match look(dir) {
        Side::Read(s) => s,
        Side::Held(err) => return Err(err).at(dir.join(SIDECAR_FILE)),
        Side::New | Side::Damaged => from_row(e),
    };
    sc.id = e.id.clone();
    Ok(sc)
}

fn is_sidecar(s: &listing::Seen) -> bool { s.kind != Kind::Dir && (s.name == SIDECAR_FILE || (cfg!(windows) && s.name.eq_ignore_ascii_case(SIDECAR_FILE))) }

type SidecarCache = HashMap<PathBuf, (SystemTime, u64, Sidecar)>;
static SIDECARS: LazyLock<Mutex<SidecarCache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `look` at a folder that was read already. The file is opened again only when the folder lists another size
/// or time for it. One written in the last two seconds isn't kept: a second write that soon could list the same time.
/// None: it is still the one the mod's row was read from (`stamp`), and it or an ini is online only, so nothing is
/// downloaded to learn what the row has.
fn sidecar_in(here: &Listing, row: Option<&str>) -> Option<Side> {
    fn away(l: &Listing) -> bool { l.all.iter().any(|s| s.away && (is_sidecar(s) || is_ini(&s.name) || crate::paks::makes_mod(&s.name)) || away(&s.inside)) }
    let Some(s) = here.all.iter().find(|s| is_sidecar(s)) else { return Some(Side::New) };
    if row == Some(stamp(s).as_str()) && away(here) { return None; }
    let known = SIDECARS.lock().ok().and_then(|c| c.get(&s.path).filter(|(t, n, _)| *t == s.time && *n == s.len).map(|(_, _, sc)| sc.clone()));
    if let Some(sc) = known { return Some(Side::Read(sc)); }
    let side = s.path.parent().map_or(Side::New, look);
    if let (Side::Read(sc), Kind::File, true) = (&side, s.kind, s.time.elapsed().is_ok_and(|e| e.as_secs() >= 2)) {
        if let Ok(mut c) = SIDECARS.lock() {
            if c.len() > 50_000 { c.clear(); }
            c.insert(s.path.clone(), (s.time, s.len, sc.clone()));
        }
    }
    Some(side)
}

/// Which version of a sidecar a row was read from: its size and time (`mods.side`).
fn stamp(s: &listing::Seen) -> String {
    format!("{}-{}", s.len, s.time.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos()))
}

/// The sidecar of a mod a scan just found, which has none yet. Whole or not at all, like `write_sidecar`, but there is
/// no old file to compare with or keep, and several can be on their way to the disk at once. One that came in since the
/// scan read the folder stays.
fn write_first_sidecar(dir: &Path, s: &Sidecar) -> Result<()> {
    use std::io::Write;
    if !matches!(look(dir), Side::New) { return Ok(()); }
    let text = serde_json::to_string_pretty(s)?;
    let tmp = dir.join(format!("{SIDECAR_FILE}.new.gachamod-tmp"));
    let done = fs::File::create(&tmp).and_then(|mut f| { f.write_all(text.as_bytes())?; f.sync_all() })
        .and_then(|_| rename_retry(&tmp, &dir.join(SIDECAR_FILE)));
    if done.is_err() { let _ = fs::remove_file(&tmp); }
    Ok(done?)
}

/// Written whole or not at all (a crash mid-write would cost the mod its id), and not at all when nothing changed or when
/// the one there can't be read. A damaged one is kept beside it.
pub fn write_sidecar(dir: &Path, s: &Sidecar) -> Result<()> {
    let file = dir.join(SIDECAR_FILE);
    match look(dir) {
        Side::Held(e) => return Err(e).at(file),
        Side::Damaged => crate::xxmi::set_aside(&file).at(&file)?,
        Side::New | Side::Read(_) => {}
    }
    let mut s = s.clone();
    if s.format == 0 { s.format = 1; }
    crate::xxmi::write_atomic(&file, serde_json::to_string_pretty(&s)?.as_bytes())
}

/// The folder name without the DISABLED prefix (any case, with any spaces, underscores or dashes after it).
pub fn display_folder(name: &str) -> &str {
    if is_disabled_name(name) {
        // the first 8 bytes are ASCII letters, so slicing there is safe
        name[8..].trim_start_matches(|c: char| c.is_whitespace() || c == '_' || c == '-')
    } else { name }
}

/// True when 3DMigoto would skip this folder name.
pub fn is_disabled_name(name: &str) -> bool { name.len() >= 8 && name.as_bytes()[..8].eq_ignore_ascii_case(b"DISABLED") }

// ── paths ──

/// True when any part of a path from Mods ("Ellen Joe/DISABLED Coca Cola") starts with DISABLED.
fn rel_disabled(rel: &str) -> bool { rel.split('/').any(is_disabled_name) }

/// The first folder above the mod (not the mod itself) whose name keeps everything in it off.
fn disabled_parent(rel: &str) -> Option<&str> {
    let mut parts: Vec<&str> = rel.split('/').collect();
    parts.pop();
    parts.into_iter().find(|p| is_disabled_name(p))
}

/// The mod sits in one of IMM's own folders.
pub fn is_imm_rel(rel: &str) -> bool {
    let first = rel.split('/').next().unwrap_or("");
    first.eq_ignore_ascii_case(IMM_STORE) || first.eq_ignore_ascii_case(IMM_LINKS)
}

fn imm_error() -> Error {
    Error::Conflict("IMM manages this mod. Move your mods out of IMM first (Settings, Mods).".into())
}

fn name_of(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

/// `dir` relative to `root` with forward slashes, or None when it isn't inside.
fn rel_of(root: &Path, dir: &Path) -> Option<String> {
    let join = |r: &Path| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
    if let Ok(r) = dir.strip_prefix(root) { return Some(join(r)).filter(|s| !s.is_empty()); }
    let (cr, cd) = (fs::canonicalize(root).ok()?, fs::canonicalize(dir).ok()?);
    cd.strip_prefix(&cr).ok().map(join).filter(|s| !s.is_empty())
}

/// A relative path from the database or the UI, checked so it can't leave the Mods folder.
fn safe_rel(rel: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in rel.split(['/', '\\']) {
        let p = part.trim();
        if p.is_empty() || p == "." { continue; }
        if p == ".." || p.contains(':') { return None; }
        out.push(p);
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// A free name in `parent`: `base`, else "base (2)", "base (3)" ... Windows names are case-insensitive, and so is
/// `exists` on Windows, so "coca cola" and "Coca Cola" clash as they should. Linux would keep both, and the game
/// under Wine would then see two folders with one name, so there the names in `parent` are compared in any case.
fn unique_child(parent: &Path, base: &str) -> PathBuf {
    let names: Vec<String> = if cfg!(windows) { Vec::new() } else {
        fs::read_dir(parent).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect()
    };
    let taken = |name: &str, at: &Path| names.contains(&name.to_lowercase()) || at.exists() || fs::symlink_metadata(at).is_ok();
    let mut name = base.to_string();
    let mut cand = parent.join(&name);
    let mut n = 2;
    while taken(&name, &cand) {
        name = format!("{base} ({n})");
        cand = parent.join(&name);
        n += 1;
    }
    cand
}

/// The name gachamod gives its own half-done moves: a dot folder, which scans and the watcher pass over.
const MOVING: &str = ".gachamod-moving-";

fn taken(to: &Path) -> Error {
    Error::Conflict(format!("Something named \"{}\" is already there, so gachamod left both as they were", name_of(to)))
}

fn in_use(p: &Path) -> Error {
    Error::Conflict(format!("Windows wouldn't let gachamod rename {}. Close any program or File Explorer window using it, then try again", name_of(p)))
}

/// `fs::rename` with three more tries 150 ms apart for a file open in another program (os error 5 or 32).
fn rename_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(e) if matches!(e.raw_os_error(), Some(5) | Some(32)) && tries < 3 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            r => return r,
        }
    }
}

/// Rename a mod folder (or a file) to `to`, which must be free: Windows' rename replaces a file that is there. A file
/// open in another program gets three more tries; a move to another drive (os error 17) goes through `move_across`.
pub(crate) fn rename_dir(from: &Path, to: &Path) -> Result<()> {
    if fs::symlink_metadata(to).is_ok() { return Err(taken(to)); }
    match rename_retry(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(17) => move_across(from, to),
        Err(e) if matches!(e.raw_os_error(), Some(5) | Some(32)) => Err(in_use(from)),
        Err(e) => Err(e.into()),
    }
}

/// A move to another drive: copy into a hidden folder beside `to`, check each file's size, put the copy in place, and
/// only then, with all of it written through to the drive, take the original away. Every failure before that removes
/// the copy and leaves the original as it was, so the files are always whole in one place or the other.
fn move_across(from: &Path, to: &Path) -> Result<()> {
    let (Some(to_parent), Some(from_parent)) = (to.parent(), from.parent()) else { return Err(taken(to)) };
    let tmp = unique_child(to_parent, &format!("{MOVING}{}", name_of(to)));
    if let Err(e) = crate::progress::part(0.0, 0.9, || copy_tree(from, &tmp)) {
        let _ = remove_tree(&tmp);
        return Err(e);
    }
    if fs::symlink_metadata(to).is_ok() {
        let _ = remove_tree(&tmp);
        return Err(taken(to));
    }
    if let Err(e) = fs::rename(&tmp, to) {
        let _ = remove_tree(&tmp);
        return Err(e.into());
    }
    crate::platform::flush_dir(to_parent);
    // the original first goes out of sight under a hidden name: a file in use stops it here, before anything is deleted
    let hidden = unique_child(from_parent, &format!("{MOVING}{}", name_of(from)));
    if let Err(e) = rename_retry(from, &hidden) {
        let _ = remove_tree(to);
        return Err(if matches!(e.raw_os_error(), Some(5) | Some(32)) { in_use(from) } else { e.into() });
    }
    if let Err(e) = remove_tree(&hidden) {
        crate::logs::warn(format!("moved {} to {}, but some of the old copy stayed in {}: {e}", from.display(), to.display(), hidden.display()));
    }
    Ok(())
}

/// Copy a file or a folder's tree to `to`, which must not exist yet, checking each file's size. The top may be a link
/// (a mod folder linked to another manager's), whose files are copied; a link further in stops the copy, since what it
/// points at isn't the mod's to move.
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fn file(from: &Path, to: &Path, len: u64, copied: &mut dyn FnMut(u64)) -> Result<()> {
        let n = crate::platform::copy_through(from, to)?;
        if n != len || fs::metadata(to)?.len() != len {
            return Err(Error::Invalid(format!("The copy of {} came out the wrong size, so the original was kept", name_of(from))));
        }
        copied(len);
        Ok(())
    }
    fn tree(from: &Path, to: &Path, top: &Path, copied: &mut dyn FnMut(u64)) -> Result<()> {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            let ft = e.file_type()?;
            let target = to.join(e.file_name());
            if ft.is_symlink() {
                return Err(Error::Conflict(format!("{} holds a link to another folder, which gachamod doesn't copy between drives. Move or delete it in File Explorer instead", name_of(top))));
            }
            if ft.is_dir() { tree(&e.path(), &target, top, copied)?; } else { file(&e.path(), &target, e.metadata()?.len(), copied)?; }
        }
        Ok(())
    }
    let meta = fs::metadata(from)?;
    // one big mod can take many seconds, so the bar moves with its bytes
    let (all, mut done) = (dir_facts(from).size, 0);
    let mut copied = |n: u64| { done += n; crate::progress::step(done as usize, all as usize); };
    if meta.is_dir() { tree(from, to, from, &mut copied) } else { file(from, to, meta.len(), &mut copied) }
}

/// Delete a file or folder gachamod made itself (a copy, a hidden half-done move). A link goes, never what it points at.
pub(crate) fn remove_tree(p: &Path) -> std::io::Result<()> {
    let m = fs::symlink_metadata(p)?;
    if m.file_type().is_symlink() { return fs::remove_dir(p).or_else(|_| fs::remove_file(p)); }
    if m.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }
}

#[cfg(test)]
fn copy_dir(from: &Path, to: &Path) -> Result<()> { copy_tree(from, to) }

// ── characters ──

/// The best character among `names` for some hints, by the rules in aliases.rs (no alias table).
pub fn match_character(names: &[String], hints: &[&str]) -> Option<String> { Matcher::plain(names).best(hints) }

/// The same with the game's alias table: "Ei" finds Raiden Shogun, "Anbi" finds Anby.
pub fn match_character_for(game: &str, names: &[String], hints: &[&str]) -> Option<String> { Matcher::new(game, names).best(hints) }

pub(crate) fn character_names(db: &Db, game: &str) -> Result<Vec<String>> {
    let mut st = db.conn.prepare("SELECT name FROM characters WHERE game = ?1 ORDER BY sort")?;
    let v = st.query_map([game], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

/// A matcher over the game's roster and alias table.
/// Before GameBanana's list has come in once (the first scan, or no connection) the names of the characters gachamod
/// knows the models of stand in for it.
pub fn matcher(db: &Db, game: &str) -> Result<Matcher> {
    let names = character_names(db, game)?;
    Ok(Matcher::new(game, &if names.is_empty() { crate::live::known_characters(game) } else { names }))
}

// ── reading a mod folder ──

pub(crate) fn is_ini(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.ends_with(".ini") && l != "desktop.ini"
}

/// An ini another manager turned off by renaming it: "DISABLED_mod.ini" (3DMigoto skips it) or "mod.ini.disabled".
pub(crate) fn is_off_ini(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    (is_ini(name) && is_disabled_name(name)) || l.ends_with(".ini.disabled") || l.ends_with(".ini.disable")
}

/// The ini name a turned-off ini had: "DISABLED_mod.ini" -> "mod.ini", "mod.ini.disabled" -> "mod.ini".
fn live_ini_name(name: &str) -> Option<String> {
    let l = name.to_ascii_lowercase();
    let n = if l.ends_with(".ini.disabled") { &name[..name.len() - 9] } else if l.ends_with(".ini.disable") { &name[..name.len() - 8] } else { name };
    let n = display_folder(n);
    (is_ini(n) && n.len() > 4).then(|| n.to_string())
}

/// `Listing::only_off_inis` of a mod's folder. Most mods have a live ini right in it, which answers without the rest.
pub(crate) fn only_off_inis(dir: &Path) -> bool {
    let mut here = Listing::top(dir).unwrap_or_default();
    if here.all.iter().any(|s| s.kind != Kind::Dir && is_ini(&s.name) && !is_off_ini(&s.name)) { return false; }
    here.deepen();
    here.only_off_inis()
}

fn is_image(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".gif"].iter().any(|x| l.ends_with(x))
}

/// Hestia turns a mod off by moving its files into this folder inside the mod's own folder.
pub(crate) const HESTIA_OFF: &str = "DISABLED_BY_HESTIA";

/// Folders other tools write into Mods for themselves, on or off: SkinSelectImpact's KeyViewer, Fairy's Secret
/// Folder's in-game menu (old and new names), and Hestia's details folder in each mod and in Mods (its hestia.ini
/// only keeps saved values).
const TOOL_DIRS: &[&str] = &["additionalfiles_ssi", "zzzzzz_zzzmodmanagerui", "000_zzzmanager_ui", "\u{2b22}hestia"];

/// Folders that are never mods or groups.
pub(crate) fn skip_dir(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.starts_with('.') || l == "shaderfixes" || l == "shadercache" || l == "__macosx" || l == crate::live::DIR
        || TOOL_DIRS.contains(&display_folder(&l))
}

const GENERIC: &[&str] = &["mod", "mods", "files", "file", "data", "content", "mod files", "modfiles"];

#[derive(Default)]
pub(crate) struct Facts { size: u64, files: u32, inis: u32, root_files: Vec<String> }

/// Size, file count and ini count of a mod folder.
fn dir_facts(dir: &Path) -> Facts { Listing::whole(dir).facts() }

/// The picture that shows a mod (docs/spec.md, "Previews"): the user's own (set_preview) when its file is there, else
/// preview.(png|jpg|jpeg|webp|gif) in the mod root, else the sidecar's preview (the GameBanana picture saved at install,
/// a file there or a URL), else the first root-level image that no ini loads and that isn't named like a texture, else
/// such a picture up to three folders down (previews::nested_picture).
fn pick_preview(dir: &Path, here: &Listing, files: &[String], sc: &Sidecar) -> Option<String> {
    if let Some(full) = custom_preview_path(dir, sc) { return Some(full.to_string_lossy().into_owned()); }
    let mut images: Vec<&String> = files.iter().filter(|f| is_image(f)).collect();
    images.sort_by_key(|f| f.to_ascii_lowercase());
    if let Some(p) = images.iter().find(|f| previews::is_preview_name(f)) {
        return Some(dir.join(p).to_string_lossy().into_owned());
    }
    if let Some(p) = sc.preview.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        if p.starts_with("http://") || p.starts_with("https://") { return Some(p.to_string()); }
        if let Some(rel) = safe_rel(p) {
            // a pack made on Windows may spell the name in another case than the file
            let listed = files.iter().any(|f| f == p);
            let full = if listed { dir.join(p) } else { crate::ini::find_ci(dir, p).unwrap_or_else(|| dir.join(rel)) };
            if (listed || full.is_file()) && !previews::looks_like_texture(p) { return Some(full.to_string_lossy().into_owned()); }
        }
    }
    // pictures other managers save: JASM's .JASM_Cover.png, EMMM's preview_custom.png, FlairX's preview001.jpg ...
    if let Some(p) = images.iter().find(|f| managers::is_cover_name(f)) {
        return Some(dir.join(p).to_string_lossy().into_owned());
    }
    previews::root_picture_in(dir, here, files)
        .or_else(|| previews::nested_picture(dir, here))
        .map(|p| dir.join(p).to_string_lossy().into_owned())
}

fn folder_time(dir: &Path) -> i64 {
    fs::metadata(dir).ok()
        .and_then(|m| m.created().or_else(|_| m.modified()).ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or_else(now)
}

fn group_of(rel: &str) -> Option<String> { rel.rsplit_once('/').map(|(g, _)| g.to_string()) }

/// Hints for guessing a character: the group folders from Mods down, then the folder name, then the mod's name.
fn hints_for<'a>(rel: &'a str, name: &'a str) -> Vec<&'a str> {
    let mut v: Vec<&str> = rel.split('/').map(display_folder).collect();
    v.push(name);
    v
}

/// Which of the mods read together are libraries for others (`QuickFacts::library`): one of the others has to call it, or it is a known
/// one. `facts`: None for a row that stands as it was. One that came from a character's page beside the mod that calls it had that mod's
/// name and character, from before gachamod told them apart: it gets its own.
fn note_libraries(entries: &mut [ModEntry], facts: &[Option<QuickFacts>], stamps: &mut [Option<String>]) {
    let mut callers: HashMap<&str, HashSet<usize>> = HashMap::new();
    for (i, f) in facts.iter().enumerate() { for c in f.iter().flat_map(|f| &f.calls) { callers.entry(c).or_default().insert(i); } }
    for i in 0..entries.len() {
        let Some(f) = &facts[i] else { continue };
        let Some(space) = f.library(|n| callers.get(n).is_some_and(|c| c.iter().any(|&j| j != i))) else { continue };
        let name = ini::library_name(space);
        let page = entries[i].source.as_ref().map(|s| s.mod_id);
        let named_after_another = page.is_some() && entries.iter().enumerate().any(|(j, o)| j != i && o.name == entries[i].name && o.source.as_ref().map(|s| s.mod_id) == page && facts[j].as_ref().is_some_and(|f| !f.draws.is_empty()));
        let e = &mut entries[i];
        if named_after_another {
            let dir = Path::new(&e.path).to_path_buf();
            if let Side::Read(mut sc) = look(&dir) {
                (sc.name, sc.character, sc.nsfw) = (name.clone(), None, false);
                sc.notes = sc.notes.or(sc.source.take().map(|s| s.url));
                sc.source = None;
                if write_sidecar(&dir, &sc).is_ok() { (e.name, e.notes, e.source, e.nsfw, stamps[i]) = (sc.name, sc.notes, None, false, None); }
            }
        }
        is_library(e, name);
    }
}

fn is_library(e: &mut ModEntry, name: String) {
    (e.library, e.character, e.outfit, e.outfit_set) = (Some(name), None, None, false);
    // the picture that came with it is of the mod whose page it was on
    if e.source.is_none() && !e.custom_preview { (e.preview, e.thumb) = (None, None); }
}

/// `note_libraries` for one mod, against the ones in the library.
fn note_library(db: &Db, game: &str, e: &mut ModEntry, f: &QuickFacts) {
    if f.library(|_| true).is_none() { return; }
    let others = list(db, game).unwrap_or_default();
    if let Some(s) = f.library(|n| called(&others, n, &e.id)) { let name = ini::library_name(s); is_library(e, name); }
}

/// One of `mods` other than `but` calls into this namespace (`ini::norm_ns`).
pub(crate) fn called(mods: &[ModEntry], space: &str, but: &str) -> bool {
    mods.iter().any(|o| o.id != but && ini::quick_facts(Path::new(&o.path)).calls.iter().any(|c| c == space))
}

/// A mod's row from its folder as read (`here`), and what its inis say.
fn build_entry(game: &str, root: &Path, rel: &str, enabled: bool, sc: &Sidecar, here: &Listing, m: &Matcher) -> (ModEntry, QuickFacts) {
    let dir = root.join(rel);
    let facts = here.facts();
    let qf: QuickFacts = ini::quick_facts_in(here);
    let folder = rel.rsplit('/').next().unwrap_or(rel).to_string();
    let group = group_of(rel);
    // a character saved under another name ("Ei", "RaidenShogun") shows under the roster's name
    let character = sc.character.as_deref().map(str::trim).filter(|c| !c.is_empty()).map(|c| m.exact(c).unwrap_or_else(|| c.to_string())).or_else(|| {
        // group folders first, then the mod's own folder ("Jane Doe Maid" in a folder that isn't a character's)
        let parts: Vec<&str> = group.as_deref().map(|g| g.split('/').map(display_folder).collect()).unwrap_or_default();
        m.best(&parts).or_else(|| m.best(&[display_folder(&folder)]))
    });
    let name = if sc.name.trim().is_empty() { display_folder(&folder).to_string() } else { sc.name.clone() };
    let mut e = ModEntry {
        id: sc.id.clone(),
        game: game.into(),
        name,
        folder,
        rel_path: rel.into(),
        path: dir.to_string_lossy().into_owned(),
        enabled,
        standby: false,
        character,
        group,
        source: sc.source.clone(),
        version: sc.version.clone(),
        installed_at: sc.installed_at,
        size_bytes: facts.size,
        file_count: facts.files,
        ini_count: if qf.ini_count > 0 { qf.ini_count } else { facts.inis },
        preview: pick_preview(&dir, here, &facts.root_files, sc),
        thumb: None,
        custom_preview: custom_preview_path(&dir, sc).is_some(),
        tags: sc.tags.clone(),
        notes: sc.notes.clone(),
        favorite: sc.favorite,
        nsfw: sc.nsfw,
        has_keys: qf.has_keys,
        conflicts: 0,
        update_available: false,
        parts: here.part_folders().len() as u32,
        parent: sc.parent.clone().filter(|p| !p.is_empty() && *p != sc.id),
        outfit: None,
        outfit_set: false,
        no_auto_fix: sc.no_auto_fix,
        no_page: sc.no_page,
        code: games::def(game).is_some_and(|g| g.paks()) && crate::paks::code::in_listing(here),
        code_only: false,
        goes: sc.goes,
        library: None,
    };
    if e.code {
        let mut sets = false;
        here.files(10, &|_| true, &mut |_, _, s| sets |= crate::paks::makes_mod(&s.name));
        e.code_only = !sets;
    }
    // the official outfit it needs equipped (outfits.rs)
    (e.outfit, e.outfit_set) = crate::outfits::for_entry(&e, sc.outfit.as_deref(), &qf.hashes);
    bodies::note(&e, &qf);
    (e, qf)
}

/// Where mod card thumbnails are kept (previews::find_thumb).
fn thumbs_dir(db: &Db) -> PathBuf { crate::pack::data_dir_of(db).join("cache").join("thumbs") }

/// Fill each entry's `thumb` from the cache. Ones not made yet are made right away (`now`, for one mod) or on
/// background threads, which tell the UI as each is made (previews::on_thumbs). `seen`: the size and time a scan read
/// with each mod's folder for its picture.
fn attach_thumbs(cache: &Path, entries: &mut [ModEntry], now: bool, seen: &[Option<(u64, SystemTime)>]) {
    use previews::Thumb;
    let mut later = Vec::new();
    let kept = if seen.is_empty() { HashMap::new() } else { previews::kept_thumbs(cache) };
    for (i, e) in entries.iter_mut().enumerate() {
        let Some(p) = e.preview.clone() else { e.thumb = None; continue };
        let quick = seen.get(i).copied().flatten().and_then(|s| previews::find_kept(cache, &kept, &p, s));
        let t = match quick.unwrap_or_else(|| previews::find_thumb(cache, &p)) {
            Thumb::Ready(t) => Some(t),
            Thumb::NotNeeded => None,
            Thumb::ToMake if now => previews::thumb_now(cache, &p),
            Thumb::ToMake => { later.push(p); None }
        };
        e.thumb = t.map(|t| t.to_string_lossy().into_owned());
    }
    previews::make_thumbs_later(cache, later);
}

/// The user's own preview file inside `dir`, when the sidecar names one and it is still there. Only a `preview.<ext>`
/// right in the mod's folder counts, the only name set_preview writes: replacing or clearing the preview deletes this
/// file, so a sidecar from someone else's pack must never point it at one of the mod's own files.
fn custom_preview_path(dir: &Path, sc: &Sidecar) -> Option<PathBuf> {
    let name = sc.custom_preview.as_deref().map(str::trim)?;
    if name.contains(['/', '\\', ':']) || !previews::is_preview_name(name) { return None; }
    let full = crate::ini::find_ci(dir, name).unwrap_or_else(|| dir.join(name));
    full.is_file().then_some(full)
}

// ── finding mods ──

/// `around`: the folder another manager keeps as one mod, for one of its variants that gachamod already has as a mod of
/// its own, and whether it is the first of them.
struct Found { dir: PathBuf, rel: String, name_hint: String, ini_off: bool, here: Listing, around: Option<(PathBuf, bool)> }

/// `whole`: the caller wants everything in each mod's folder, not only where the mods are. `before`: how many mods there
/// were last time, for the bar. `chars`: the game's characters, when the caller has them.
struct Walk<'a> { canon_root: Option<PathBuf>, found: Vec<Found>, links: HashSet<PathBuf>, whole: bool, before: usize, chars: Option<&'a Matcher> }

/// The mods found in the folder at `rel` (`below`) are the parts of one mod, by the rules an install goes by (install.rs
/// `bundle_groups`): they aren't for different characters, and of several, none has a file of its own from another
/// manager. One about the GameBanana mod `gb` doesn't count: that is the mod they are the parts of. A folder at the top
/// of Mods named like a character holds that character's mods, whatever a manager wrote into it.
fn are_parts(rel: &str, below: &[Found], gb: Option<u64>, chars: Option<&Matcher>) -> bool {
    let of_its_own = |f: &Found| { let o = managers::own(&f.dir, &f.here.file_names()); !o.managers.is_empty() && (gb.is_none() || o.gb_mod_id != gb) };
    if below.is_empty() || (below.len() > 1 && below.iter().any(of_its_own)) { return false; }
    let Some(m) = chars else { return true };
    if !rel.contains('/') && m.exact(display_folder(rel)).is_some() { return false; }
    let who: HashSet<String> = below.iter().filter_map(|f| {
        let hints: Vec<&str> = f.rel[rel.len()..].split('/').filter(|p| !p.is_empty()).rev().map(display_folder).collect();
        m.best(&hints)
    }).collect();
    who.len() < 2
}

/// The folder isn't a mod by itself, but what is in it are the parts of one (`are_parts`), for a folder that came in as
/// one mod of another manager's.
pub(crate) fn holds_parts(root: &Path, dir: &Path, m: &Matcher) -> bool {
    let Some(rel) = rel_of(root, dir) else { return false };
    let mut w = Walk { canon_root: fs::canonicalize(root).ok(), found: Vec::new(), links: HashSet::new(), whole: false, before: 0, chars: Some(m) };
    walk_dir(&mut w, dir, &rel, None, 0, Listing::top(dir).unwrap_or_default());
    !w.found.iter().any(|f| f.dir == dir || f.here.all.iter().any(is_sidecar)) && are_parts(&rel, &w.found, None, Some(m))
}

/// One pass over the tree (docs/spec.md, "Finding mods"). `outer`: the parent's display name when the parent holds
/// only this folder, so a generic inner name ("mod", "files") takes the outer one. `here`: the folder, read.
fn walk_dir(w: &mut Walk, dir: &Path, rel: &str, outer: Option<&str>, depth: u32, mut here: Listing) {
    if depth > 12 { return; }
    crate::progress::step(w.found.len(), w.before);
    let mut has_side = false;
    let mut has_ini = false;
    let mut off_ini = false;
    let mut kids: Vec<(PathBuf, String)> = Vec::new();
    for s in &here.all {
        let name = s.name.as_str();
        let mut is_dir = s.kind == Kind::Dir;
        if s.kind == Kind::Link {
            // a link back into Mods (IMM's enabled mods) would list a mod twice: note where it points and stop
            let Ok(target) = fs::canonicalize(&s.path) else { continue };
            if w.canon_root.as_ref().is_some_and(|r| target.starts_with(r)) {
                w.links.insert(target);
                continue;
            }
            is_dir = target.is_dir();
        }
        if is_dir {
            if !skip_dir(name) && !crate::install::underway(&s.path) { kids.push((s.path.clone(), name.to_string())); }
        } else if name == SIDECAR_FILE {
            has_side = true;
        } else if is_off_ini(name) {
            off_ini = true;
        } else if is_ini(name) || crate::paks::makes_mod(name) {
            has_ini = true;
        }
        // a mod with a program, in the shape gachamod keeps one in (paks/code.rs)
        has_ini |= is_dir && name == crate::paks::code::WIN && crate::paks::code::holds(dir);
    }
    // No Reload Mod Manager's own folder and its group folders hold its inis next to the mods: groups, never mods
    let scaffold = crate::nrmm::is_scaffold(rel);
    let hestia_off = kids.iter().any(|(_, n)| n.eq_ignore_ascii_case(HESTIA_OFF));
    if !rel.is_empty() && !scaffold && (has_side || has_ini || off_ini || hestia_off) {
        let name_hint = hinted(&name_of(dir), outer);
        // only turned-off inis here: off, unless a sub-folder still has a live one
        let by_ini = (off_ini || hestia_off) && !has_ini;
        if w.whole || by_ini { here.deepen(); }
        let ini_off = by_ini && here.only_off_inis();
        w.found.push(Found { dir: dir.to_path_buf(), rel: rel.to_string(), name_hint, ini_off, here, around: None });
        return;
    }
    kids.sort_by_key(|(_, n)| n.to_ascii_lowercase());
    // the folders below are read here, several at once, and each read is all that folder needs
    let whole = w.whole;
    let inside = ini::spread(&kids, |(p, _)| if whole { Listing::for_walk(p) } else { Listing::top(p).unwrap_or_default() });
    // one folder holds the ini and loads files from the folders beside it ("resources/Roxy.ini" loading
    // "../toggles/Menu.dds"): this folder is the mod. Not when that one has been a mod of its own: then the other mods
    // beside it, which load files from there too, are gone
    if !rel.is_empty() && !scaffold && kids.len() >= 2 {
        let with_ini: Vec<(&PathBuf, &Listing)> = kids.iter().zip(&inside).filter(|(_, l)| l.all.iter().any(|s| is_ini(&s.name))).map(|((p, _), l)| (p, l)).collect();
        if with_ini.len() == 1 && !with_ini[0].1.all.iter().any(|s| s.name == SIDECAR_FILE) && crate::install::reaches_out(with_ini[0].0, dir) {
            if w.whole { here.deepen(); }
            w.found.push(Found { dir: dir.to_path_buf(), rel: rel.to_string(), name_hint: display_folder(&name_of(dir)).to_string(), ini_off: false, here, around: None });
            return;
        }
    }
    let own_name = name_of(dir);
    let only = if kids.len() == 1 && !rel.is_empty() { Some(display_folder(&own_name).to_string()) } else { None };
    let at = w.found.len();
    for ((path, name), l) in kids.into_iter().zip(inside) {
        let child_rel = if rel.is_empty() { name } else { format!("{rel}/{name}") };
        walk_dir(w, &path, &child_rel, only.as_deref(), depth + 1, l);
    }
    if rel.is_empty() || scaffold || w.found.len() == at { return; }
    // another manager keeps the folder as one mod (its file for a mod is in here): it is one, and what is in it are its
    // parts, like the folders of an archive gachamod installs. Ones gachamod has as mods already stay that
    let theirs = managers::own(dir, &here.file_names());
    if theirs.managers.is_empty() || !are_parts(rel, &w.found[at..], theirs.gb_mod_id, w.chars) { return; }
    if w.found[at..].iter().any(|f| f.here.all.iter().any(is_sidecar)) {
        for (i, f) in w.found[at..].iter_mut().enumerate() { f.around.get_or_insert_with(|| (dir.to_path_buf(), i == 0)); }
        return;
    }
    w.found.truncate(at);
    if w.whole { here.deepen(); }
    let ini_off = w.whole && here.only_off_inis();
    w.found.push(Found { dir: dir.to_path_buf(), rel: rel.to_string(), name_hint: hinted(&own_name, outer), ini_off, here, around: None });
}

/// What to call the mod in a folder: the folder's name, or the one around it when that says more.
fn hinted(folder: &str, outer: Option<&str>) -> String {
    let own = display_folder(folder);
    match outer {
        Some(o) if GENERIC.contains(&own.to_ascii_lowercase().as_str()) || own.eq_ignore_ascii_case(o) => o.to_string(),
        _ => own.to_string(),
    }
}

/// Every mod folder under `root` by the rules of "Finding mods": (folder, path from root). Read-only.
pub(crate) fn mod_dirs(root: &Path) -> Vec<(PathBuf, String)> { mods_around(root, None).into_iter().map(|(d, rel, _)| (d, rel)).collect() }

/// `mod_dirs`, with the folder another manager keeps as one mod around some of them (`Found::around`).
pub(crate) fn mods_around(root: &Path, chars: Option<&Matcher>) -> Vec<(PathBuf, String, Option<(PathBuf, bool)>)> {
    let mut w = Walk { canon_root: fs::canonicalize(root).ok(), found: Vec::new(), links: HashSet::new(), whole: false, before: 0, chars };
    walk_dir(&mut w, root, "", None, 0, Listing::top(root).unwrap_or_default());
    w.found.into_iter().map(|f| (f.dir, f.rel, f.around)).collect()
}

fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }

/// Counts, for each enabled mod, the other enabled mods that override any of the same hashes. Hashes that 5 or more
/// enabled mods share are left out (shared buffers, UI, effects).
fn compute_conflicts(entries: &mut [ModEntry], hashes: &[ini::Spans], live: &HashMap<String, u32>, ignored: &HashSet<String>) {
    let mut by_hash: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        if !e.enabled { continue; }
        for h in hashes[i].keys() { by_hash.entry(h).or_default().push(i); }
    }
    let mut others: Vec<HashSet<usize>> = vec![HashSet::new(); entries.len()];
    for v in by_hash.into_iter().flat_map(|(h, v)| ini::rival_groups(v, h, hashes)) {
        if v.len() < 2 || v.len() >= 5 { continue; }
        for &a in &v {
            for &b in &v {
                // two live mods of one character never show together
                let same_group = live.get(&entries[a].id).is_some_and(|g| live.get(&entries[b].id) == Some(g));
                if a != b && !same_group && !others[a].contains(&b) && !ignored.contains(&ini::pair_key(&entries[a].id, &entries[b].id)) && !fit_together(&entries[a], &entries[b]) { others[a].insert(b); }
            }
        }
    }
    for (i, e) in entries.iter_mut().enumerate() { e.conflicts = others[i].len() as u32; }
}

/// Count conflicts again for every mod in the list, without a full scan, after something that changes them: a mod
/// turned on or off, a conflict ignored, shared parts taken out or put back. Saves the rows whose count moved, and
/// returns them as (id, new count).
pub(crate) fn recount_conflicts(db: &Db, game: &str) -> Vec<(String, u32)> {
    recount(db, game).map(|(_, moved)| moved).unwrap_or_default()
}

/// `recount_conflicts`, also handing back every mod with its new count.
fn recount(db: &Db, game: &str) -> Result<(Vec<ModEntry>, Vec<(String, u32)>)> {
    let mut entries = list(db, game)?;
    let before: Vec<u32> = entries.iter().map(|e| e.conflicts).collect();
    // only the mods that are on count
    let on: Vec<&Path> = entries.iter().filter(|e| e.enabled).map(|e| Path::new(&e.path)).collect();
    let mut facts = crate::progress::aside(0.0, 1.0, || ini::quick_facts_all(&on)).into_iter();
    let hashes: Vec<ini::Spans> = entries.iter().map(|e| if e.enabled { facts.next().map(|f| f.spans).unwrap_or_default() } else { Default::default() }).collect();
    let live = crate::live::groups_by_mod(db, game);
    compute_conflicts(&mut entries, &hashes, &live, &ini::ignored_pairs(db, game));
    let mut moved = Vec::new();
    // one write for every row that moved
    let tx = db.conn.unchecked_transaction()?;
    for (e, was) in entries.iter().zip(before) {
        if e.conflicts != was { save_row(db, e)?; moved.push((e.id.clone(), e.conflicts)); }
    }
    tx.commit()?;
    Ok((entries, moved))
}

/// `recount`, then the new counts on the entries a change hands back. With `before` (every row from before the
/// change) it also fills `recounted`, and lists in `changed` any mod the change switched that isn't there yet.
fn recount_into(db: &Db, game: &str, change: &mut ModChange, before: Option<&[ModEntry]>) {
    if change.changed.is_empty() && change.removed.is_empty() { return; }
    let Ok((now, _)) = recount(db, game) else { return };
    let by_id: HashMap<&str, &ModEntry> = now.iter().map(|e| (e.id.as_str(), e)).collect();
    for e in &mut change.changed { if let Some(n) = by_id.get(e.id.as_str()) { e.conflicts = n.conflicts; } }
    let Some(before) = before else { return };
    // recounts inside the change saved their counts already, so compare with before it, not with the last recount
    let was: HashMap<&str, &ModEntry> = before.iter().map(|e| (e.id.as_str(), e)).collect();
    let listed: HashSet<String> = change.changed.iter().map(|e| e.id.clone()).collect();
    let mut recounted = Vec::new();
    for e in &now {
        if listed.contains(&e.id) { continue; }
        match was.get(e.id.as_str()) {
            Some(w) if w.enabled == e.enabled && w.standby == e.standby && w.path == e.path => {
                if w.conflicts != e.conflicts { recounted.push(Recount { id: e.id.clone(), conflicts: e.conflicts }); }
            }
            _ => change.changed.push(e.clone()),
        }
    }
    change.recounted = Some(recounted);
}

#[track_caller]
fn lock(db: &Shared) -> Result<crate::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

// ── the library ──

/// Walk the game's Mods folder, adopt new mod folders (write a sidecar), drop rows for folders that are gone, refresh
/// the `mods` table, and return every mod. Rules for what counts as a mod are in docs/spec.md ("Finding mods").
pub fn scan(db: &Shared, game: &str) -> Result<Vec<ModEntry>> {
    let _hold = crate::watch::hold(game);
    let seen = crate::progress::part(0.0, 0.9, || read_mods(db, game))?;
    crate::shaders::later(game);
    crate::paks::later(game);
    crate::placed::later(game);
    let d = lock(db)?;
    crate::progress::aside(0.9, 1.0, || save_scan(&d, game, seen))
}

/// What a scan read from the folders (`read_mods`), before it has the database again to save it (`save_scan`).
struct Scanned {
    root: PathBuf,
    /// The rows as they were before the folders were read.
    prev: HashMap<String, ModEntry>,
    entries: Vec<ModEntry>,
    /// The hashes each entry's inis override, for the conflict counts.
    hashes: Vec<ini::Spans>,
    /// The `stamp` of the sidecar each entry was read from, None when it is about to change or couldn't be read.
    stamps: Vec<Option<String>>,
}

/// The part of a scan that takes seconds on a big library. It runs without the database, so the app can change mods
/// meanwhile.
fn read_mods(db: &Shared, game: &str) -> Result<Scanned> {
    crate::install::finish_half_done(db, game);
    let (root, prev, stamps, chars, thumbs, slots) = {
        let d = lock(db)?;
        crate::progress::aside(0.0, 0.0, || parts::merge_split_installs(&d, game));
        let root = games::mods_dir(&d, game)?;
        let prev: HashMap<String, ModEntry> = list(&d, game)?.into_iter().map(|m| (m.id.clone(), m)).collect();
        let mut st = d.conn.prepare("SELECT id, side FROM mods WHERE game = ?1 AND side IS NOT NULL")?;
        let stamps: HashMap<String, String> = st.query_map([game], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        // which mod of each No Reload Mod Manager group shows
        let slots = games::importer_dir(&d, game).map(|i| crate::nrmm::active_slots(&i)).unwrap_or_default();
        (root, prev, stamps, matcher(&d, game)?, thumbs_dir(&d), slots)
    };

    if games::def(game).is_some_and(|g| g.paks()) { crate::paks::code::shape_new(&root); }
    // a Mods folder that can't be read lists nothing, and saving that would forget every mod's row
    let top = Listing::top(&root)?;
    let mut w = Walk { canon_root: fs::canonicalize(&root).ok(), found: Vec::new(), links: HashSet::new(), whole: true, before: prev.len(), chars: Some(&chars) };
    crate::progress::part(0.0, 0.2, || walk_dir(&mut w, &root, "", None, 0, top));

    // sidecars first, so a copied folder (same id twice) gives the new id to the copy, not to the original
    let found = std::mem::take(&mut w.found);
    let rows: HashMap<&str, &ModEntry> = prev.values().map(|e| (e.rel_path.as_str(), e)).collect();
    let sides: Vec<Option<Side>> = ini::spread(&found, |f| sidecar_in(&f.here, rows.get(f.rel.as_str()).and_then(|r| stamps.get(&r.id)).map(String::as_str)));
    let held: Vec<&std::io::Error> = sides.iter().filter_map(|s| match s { Some(Side::Held(e)) => Some(e), _ => None }).collect();
    if let Some(e) = held.first() { crate::logs::warn(format!("{game}: the details of {} mods can't be read right now ({e}), so the library keeps what it knew", held.len())); }
    let mut keeper: HashMap<String, usize> = HashMap::new();
    let row_at = |i: usize| rows.get(found[i].rel.as_str()).copied();
    for (i, s) in sides.iter().enumerate() {
        let id = match s { Some(Side::Read(s)) => &s.id, None => match row_at(i) { Some(r) => &r.id, None => continue }, _ => continue };
        if !valid_id(id) { continue; }
        let at_home = prev.get(id).is_some_and(|p| p.rel_path == found[i].rel);
        if at_home || !keeper.contains_key(id) { keeper.insert(id.clone(), i); }
    }
    // one that can't be read is the mod the library had there, unless that mod's sidecar turned up in another folder
    for (i, s) in sides.iter().enumerate() {
        if let (Some(Side::Held(_) | Side::Damaged), Some(r)) = (s, row_at(i)) { keeper.entry(r.id.clone()).or_insert(i); }
    }

    let mods: Vec<(usize, Found, Option<Side>)> = found.into_iter().zip(sides).enumerate().map(|(i, (f, s))| (i, f, s)).collect();
    let read = |(i, f, side): &(usize, Found, Option<Side>)| {
        let enabled = if f.rel.split('/').next().is_some_and(|p| p.eq_ignore_ascii_case(IMM_STORE)) {
            fs::canonicalize(&f.dir).is_ok_and(|c| w.links.contains(&c))
        } else { !rel_disabled(&f.rel) && !f.ini_off && crate::nrmm::shows(&f.rel, &f.dir, &slots) };
        let row = rows.get(f.rel.as_str()).copied().filter(|r| keeper.get(&r.id) == Some(i));
        let picture = |e: &ModEntry| e.preview.as_deref().and_then(|p| Path::new(p).strip_prefix(root.join(&f.rel)).ok()).and_then(|p| f.here.find(p)).map(|s| (s.len, s.time));
        // the sidecar can't be read now, or is online only and known: the row stands, and nothing is written. The inis of
        // a mod that is off aren't read either, since its row has what they say
        if let (None | Some(Side::Held(_)), Some(r)) = (side, row) {
            let e = ModEntry { enabled, standby: false, path: root.join(&f.rel).to_string_lossy().into_owned(), ..r.clone() };
            let active = if enabled { ini::quick_facts_in(&f.here).spans } else { Default::default() };
            let at = picture(&e);
            return (e, active, None, at, side.is_none().then(|| stamps.get(&r.id).cloned()).flatten());
        }
        let (sc, write) = match (side, row) {
            (Some(Side::Read(s)), _) => {
                let (mut s, mut write) = (s.clone(), false);
                if !valid_id(&s.id) || keeper.get(&s.id) != Some(i) { s.id = new_id(); write = true; }
                if s.name.trim().is_empty() { s.name = f.name_hint.clone(); write = true; }
                (s, write)
            }
            (Some(Side::Damaged), Some(r)) => (from_row(r), true),
            _ => {
                let hints = hints_for(&f.rel, &f.name_hint);
                let mut sc = Sidecar {
                    format: 1, id: new_id(), name: f.name_hint.clone(), character: crate::paks::hero_of(&f.here, &|n| chars.exact(n)).or_else(|| chars.best(&hints)),
                    installed_at: folder_time(&f.dir), ..Default::default()
                };
                // what another mod manager knew about it: name, character, GameBanana link, picture ...
                if let Some(fm) = managers::read(&f.dir) { managers::merge(&mut sc, &fm, &chars, &f.name_hint, true); }
                (sc, !matches!(side, Some(Side::Held(_))))
            }
        };
        let file = f.here.all.iter().find(|s| is_sidecar(s));
        if write { let _ = if file.is_some() { write_sidecar(&f.dir, &sc) } else { write_first_sidecar(&f.dir, &sc) }; }
        let (mut e, mut facts) = build_entry(game, &root, &f.rel, enabled, &sc, &f.here, &chars);
        if let Some(p) = prev.get(&e.id) { e.update_available = p.update_available; }
        let at = picture(&e);
        (e, std::mem::take(&mut facts.spans), Some(facts), at, file.filter(|_| !write && matches!(side, Some(Side::Read(_)))).map(stamp))
    };
    let mut entries = Vec::with_capacity(mods.len());
    let mut hashes = Vec::with_capacity(mods.len());
    let mut facts = Vec::with_capacity(mods.len());
    let mut pictures = Vec::with_capacity(mods.len());
    let mut read_from = Vec::with_capacity(mods.len());
    // Rescan's fill: the walk above can only guess how many there are, so reading each mod found fills most of the bar
    crate::progress::part(0.2, 1.0, || {
        for some in mods.chunks(64) {
            crate::progress::count(entries.len(), mods.len());
            for (e, active, said, picture, from) in ini::spread(some, &read) {
                entries.push(e);
                hashes.push(active);
                facts.push(said);
                pictures.push(picture);
                read_from.push(from);
            }
        }
        crate::progress::count(entries.len(), mods.len());
    });
    note_libraries(&mut entries, &facts, &mut read_from);
    attach_thumbs(&thumbs, &mut entries, false, &pictures);
    Ok(Scanned { root, prev, entries, hashes, stamps: read_from })
}

/// The same mod in the same place with the same details. What a scan works out again (conflicts, which live skin
/// shows) or only passes on (an update found) doesn't count.
fn same_row(a: &ModEntry, b: &ModEntry) -> bool {
    let plain = |e: &ModEntry| ModEntry { enabled: e.loaded(), standby: false, conflicts: 0, update_available: false, ..e.clone() };
    plain(a) == plain(b)
}

/// Save what a scan read and return every mod. A mod the app changed, removed or added while the folders were read has
/// a newer row than what the scan saw, so that row stays.
fn save_scan(d: &Db, game: &str, seen: Scanned) -> Result<Vec<ModEntry>> {
    let Scanned { root, prev, entries: read, hashes: read_hashes, stamps: read_from } = seen;
    // the folder went away during the walk (a drive pulled out): keep the rows for when it comes back
    if !root.is_dir() { return Err(games::mods_gone(game, &root)); }
    let rows: HashMap<String, ModEntry> = list(d, game)?.into_iter().map(|m| (m.id.clone(), m)).collect();
    let newer = |r: &ModEntry| !prev.get(&r.id).is_some_and(|p| same_row(p, r));
    let taken: HashSet<&str> = rows.values().filter(|r| newer(r)).map(|r| r.rel_path.as_str()).collect();
    let there = |e: &ModEntry| Path::new(&e.path).is_dir();
    let (mut entries, mut hashes, mut stamps) = (Vec::with_capacity(read.len()), Vec::with_capacity(read.len()), Vec::with_capacity(read.len()));
    for ((mut e, active), mut from) in read.into_iter().zip(read_hashes).zip(read_from) {
        match rows.get(&e.id) {
            // the second: turned off and on again meanwhile, and read in between
            Some(r) if newer(r) || (e.rel_path != r.rel_path && !there(&e)) => (e, from) = (r.clone(), None),
            Some(r) => e.update_available = r.update_available,
            // removed meanwhile, or added by the app under another id
            None if taken.contains(e.rel_path.as_str()) || !there(&e) => continue,
            None => {}
        }
        entries.push(e);
        hashes.push(active);
        stamps.push(from);
    }
    // added or renamed by the app while the folders were read, which didn't show it
    let listed: HashSet<String> = entries.iter().map(|e| e.id.clone()).collect();
    for r in rows.values().filter(|r| newer(r) && !listed.contains(&r.id) && there(r)) {
        hashes.push(ini::quick_facts(Path::new(&r.path)).spans);
        entries.push(r.clone());
        stamps.push(None);
    }
    // live skins that aren't showing count as off (live.rs)
    crate::live::overlay(d, game, &mut entries);
    compute_conflicts(&mut entries, &hashes, &crate::live::groups_by_mod(d, game), &ini::ignored_pairs(d, game));

    let at = now();
    let tx = d.conn.unchecked_transaction()?;
    {
        let mut up = tx.prepare(
            "INSERT INTO mods (id, game, rel_path, data, scanned_at, side) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET game = excluded.game, rel_path = excluded.rel_path, data = excluded.data, scanned_at = excluded.scanned_at, side = excluded.side")?;
        for (e, from) in entries.iter().zip(&stamps) { up.execute(params![e.id, game, e.rel_path, serde_json::to_string(e)?, at, from])?; }
    }
    // by id: two scans can end in the same second, so `scanned_at` can't tell which rows this one wrote
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    tx.execute("DELETE FROM mods WHERE game = ?1 AND id NOT IN (SELECT value FROM json_each(?2))", params![game, serde_json::to_string(&ids)?])?;
    tx.commit()?;

    let added: Vec<ModEntry> = entries.iter().filter(|e| !rows.contains_key(&e.id)).cloned().collect();
    // and mods whose folders were turned on or off outside gachamod: that is the player's doing too. (A skin that switches
    // in game stays as its character's pick says: `live::open_folders`.)
    let live = crate::live::groups_by_mod(d, game);
    let outside = entries.iter().filter(|e| !live.contains_key(&e.id) && rows.get(&e.id).is_some_and(|r| r.loaded() != e.loaded())).cloned();
    let news: Vec<ModEntry> = added.into_iter().chain(outside).collect();
    if !news.is_empty() { let _ = profiles::on_change(d, game, &ModChange { changed: news, ..Default::default() }); }
    game_closed(d, game);
    if crate::live::settle(d, game) { return list(d, game); }
    Ok(entries)
}

/// The mods from the last scan. Empty when the game was never scanned (the UI calls scan on first open).
pub fn list(db: &Db, game: &str) -> Result<Vec<ModEntry>> {
    let mut st = db.conn.prepare("SELECT data FROM mods WHERE game = ?1 ORDER BY rel_path")?;
    let rows = st.query_map([game], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for r in rows { if let Ok(e) = serde_json::from_str::<ModEntry>(&r?) { out.push(e); } }
    Ok(out)
}

pub fn get(db: &Db, game: &str, id: &str) -> Result<ModEntry> {
    let data: Option<String> = db.conn.query_row("SELECT data FROM mods WHERE game = ?1 AND id = ?2", params![game, id], |r| r.get(0)).optional()?;
    let data = data.ok_or_else(|| Error::Invalid("That mod isn't in the library anymore. Rescan to refresh the list".into()))?;
    serde_json::from_str(&data).map_err(|e| {
        crate::logs::warn(format!("couldn't read the library row of mod {id}: {e}"));
        // the row may still hold a readable name even when the rest doesn't fit
        let name = serde_json::from_str::<serde_json::Value>(&data).ok()
            .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(str::to_string)).filter(|n| !n.trim().is_empty());
        Error::Invalid(format!("gachamod's record of {} is damaged. Rescan to read it again", name.as_deref().unwrap_or("this mod")))
    })
}

fn save_row(db: &Db, e: &ModEntry) -> Result<()> {
    db.conn.execute(
        "INSERT INTO mods (id, game, rel_path, data, scanned_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET game = excluded.game, rel_path = excluded.rel_path, data = excluded.data, scanned_at = excluded.scanned_at",
        params![e.id, e.game, e.rel_path, serde_json::to_string(e)?, now()],
    )?;
    Ok(())
}

/// What every change needs to know about the game.
struct Ctx { game: String, root: PathBuf, importer: Option<PathBuf>, running: bool }

fn ctx(db: &Db, game: &str) -> Result<Ctx> {
    Ok(Ctx { game: game.into(), root: games::mods_dir(db, game)?, importer: games::importer_dir(db, game).ok(), running: launch::running(game) })
}

// ── saved options ──

fn kept_vars(db: &Db, game: &str, id: &str) -> Result<Vec<VarValue>> {
    let mut st = db.conn.prepare("SELECT ini, var, value FROM mod_vars WHERE game = ?1 AND mod_id = ?2 ORDER BY ini, var")?;
    let v = st.query_map(params![game, id], |r| Ok(VarValue { ini: r.get(0)?, var: r.get(1)?, value: r.get(2)? }))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

fn keep_vars(db: &Db, game: &str, id: &str, values: &[VarValue], replace: bool) -> Result<()> {
    let tx = db.conn.unchecked_transaction()?;
    if replace { tx.execute("DELETE FROM mod_vars WHERE game = ?1 AND mod_id = ?2", params![game, id])?; }
    for v in values {
        tx.execute("INSERT OR REPLACE INTO mod_vars (game, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![game, id, v.ini, v.var, v.value])?;
    }
    tx.commit()?;
    Ok(())
}

/// Forget the values kept for a mod.
pub(crate) fn drop_kept(db: &Db, game: &str, id: &str) -> Result<()> { keep_vars(db, game, id, &[], true) }

/// Copy a mod's values out of d3dx_user.ini before it is turned off or removed. Values already kept stay unless
/// the file has newer ones.
fn stash_from_ini(db: &Db, cx: &Ctx, e: &ModEntry) {
    let Some(imp) = &cx.importer else { return };
    let Ok(mut v) = ini::user_vars(imp, &e.rel_path) else { return };
    if v.is_empty() { return; }
    // options that waited for the game to close: what it saved without them is the mod's start value, not a pick
    let waiting = kept_vars(db, &cx.game, &e.id).unwrap_or_default();
    if !waiting.is_empty() {
        let still = ini::without_newer(imp, &e.rel_path, Path::new(&e.path), waiting);
        v.retain(|n| !still.iter().any(|w| w.ini.eq_ignore_ascii_case(&n.ini) && w.var.eq_ignore_ascii_case(&n.var)));
    }
    let _ = keep_vars(db, &cx.game, &e.id, &v, false);
}

/// Write a turned-on mod's kept values into d3dx_user.ini. True when there was nothing to write or it worked.
fn write_kept(db: &Db, cx: &Ctx, e: &ModEntry) -> bool {
    let Ok(vals) = kept_vars(db, &cx.game, &e.id) else { return false };
    if vals.is_empty() { return true; }
    let Some(imp) = &cx.importer else { return false };
    match ini::set_user_vars(imp, &e.rel_path, &vals) {
        Ok(()) => { let _ = db.conn.execute("DELETE FROM mod_vars WHERE game = ?1 AND mod_id = ?2", params![cx.game, e.id]); true }
        Err(_) => false,
    }
}

/// Write waiting values for every mod that is on (or just `only`). Call only while the game is closed.
fn flush_mod_vars(db: &Db, cx: &Ctx, only: Option<&str>) {
    let ids: Vec<String> = match db.conn.prepare("SELECT DISTINCT mod_id FROM mod_vars WHERE game = ?1")
        .and_then(|mut st| st.query_map([&cx.game], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()) {
        Ok(v) => v,
        Err(_) => return,
    };
    for id in ids {
        if only.is_some_and(|o| o != id) { continue; }
        let Ok(e) = get(db, &cx.game, &id) else { continue };
        if !e.loaded() { continue; }
        // options the player set again in the game while these waited are the newer ones
        if let (Some(imp), Ok(waiting)) = (&cx.importer, kept_vars(db, &cx.game, &id)) {
            let left = ini::without_newer(imp, &e.rel_path, Path::new(&e.path), waiting.clone());
            if left.len() < waiting.len() && keep_vars(db, &cx.game, &id, &left, true).is_err() { continue; }
        }
        write_kept(db, cx, &e);
    }
}

/// The game closed (`devtools::watch` saw it go): options that waited for that go into d3dx_user.ini, so its next
/// start loads them.
pub fn game_closed(db: &Db, game: &str) {
    if launch::running(game) { return; }
    crate::live::game_closed(db, game);
    if let Ok(cx) = ctx(db, game) { flush_mod_vars(db, &cx, None); }
    let _ = profiles::flush_pending(db, game);
    crate::placed::later(game);
}

/// A mod's saved option values wherever they are right now: from d3dx_user.ini when it is on, or from gachamod's own
/// store when it is off (3DMigoto drops a turned-off mod's values the next time it saves, so LIBRARY keeps them).
pub fn saved_vars(db: &Db, game: &str, id: &str) -> Result<Vec<VarValue>> {
    let e = get(db, game, id)?;
    let kept = kept_vars(db, game, id)?;
    if !e.loaded() { return Ok(kept); }
    let importer = games::importer_dir(db, game).ok();
    let mut out = importer.as_deref().and_then(|imp| ini::user_vars(imp, &e.rel_path).ok()).unwrap_or_default();
    // values still waiting to be written win over what the file has, unless the player set them again in the game
    let waiting = match &importer {
        Some(imp) if !kept.is_empty() => ini::without_newer(imp, &e.rel_path, Path::new(&e.path), kept),
        _ => kept,
    };
    for k in waiting {
        match out.iter_mut().find(|v| v.ini.eq_ignore_ascii_case(&k.ini) && v.var.eq_ignore_ascii_case(&k.var)) {
            Some(v) => v.value = k.value,
            None => out.push(k),
        }
    }
    Ok(out)
}

/// Keep option values for a mod (an import of a turned-off mod). They are written to d3dx_user.ini when it is turned on.
pub fn stash_vars(db: &Db, game: &str, id: &str, values: &[VarValue]) -> Result<()> {
    let e = get(db, game, id)?;
    keep_vars(db, game, id, values, true)?;
    if e.loaded() && !launch::running(game) {
        if let Ok(cx) = ctx(db, game) { write_kept(db, &cx, &e); }
    }
    Ok(())
}

// ── turning mods on and off ──

/// Rows under the folder `from_rel` (the folder's own row too, when it is a mod) after that folder was renamed to
/// `to_rel`. Saved, and added to `out`.
fn move_rows(db: &Db, cx: &Ctx, from_rel: &str, to_rel: &str, out: &mut Vec<ModEntry>) -> Result<()> {
    let from_dir = cx.root.join(safe_rel(from_rel).unwrap_or_default());
    let to_dir = cx.root.join(safe_rel(to_rel).unwrap_or_default());
    let inside = format!("{from_rel}/");
    for mut r in list(db, &cx.game)? {
        let rest = if r.rel_path == from_rel { String::new() } else if let Some(x) = r.rel_path.strip_prefix(&inside) { x.to_string() } else { continue };
        r.rel_path = if rest.is_empty() { to_rel.to_string() } else { format!("{to_rel}/{rest}") };
        let dir = match safe_rel(&rest) { Some(x) => to_dir.join(x), None => to_dir.clone() };
        r.path = dir.to_string_lossy().into_owned();
        if let Some(p) = &r.preview {
            if let Ok(x) = Path::new(p).strip_prefix(&from_dir) { r.preview = Some(to_dir.join(x).to_string_lossy().into_owned()); }
        }
        r.folder = r.rel_path.rsplit('/').next().unwrap_or(&r.rel_path).to_string();
        r.group = group_of(&r.rel_path);
        save_row(db, &r)?;
        out.push(r);
    }
    Ok(())
}

/// Turning on a mod inside a folder named DISABLED... (the user or another manager turned off the whole folder): name
/// that folder back, each one above the mod. The other mods in it that were only off because of it get DISABLED on
/// their own folder first, so they stay off. Their rows follow the new paths and go to `out`; `e` is updated in place.
fn open_disabled_parents(db: &Db, cx: &Ctx, e: &mut ModEntry, out: &mut Vec<ModEntry>) -> Result<()> {
    loop {
        let parts: Vec<String> = e.rel_path.split('/').map(String::from).collect();
        let Some(i) = parts[..parts.len().saturating_sub(1)].iter().position(|p| is_disabled_name(p)) else { return Ok(()) };
        let folder_rel = parts[..=i].join("/");
        let inside = format!("{folder_rel}/");
        let own = format!("{}/", e.rel_path);

        // the outermost mod of each branch, so a sub-mod inside another mod isn't renamed twice
        let mut others: Vec<ModEntry> = list(db, &cx.game)?.into_iter()
            .filter(|r| r.id != e.id && r.rel_path.starts_with(&inside) && !r.rel_path.starts_with(&own)).collect();
        others.sort_by_key(|r| r.rel_path.len());
        let mut kept_off: Vec<String> = Vec::new();
        for r in others {
            if rel_disabled(&r.rel_path[inside.len()..]) || kept_off.iter().any(|k| r.rel_path.starts_with(&format!("{k}/"))) { continue; }
            let Some(rel) = safe_rel(&r.rel_path) else { continue };
            let dir = cx.root.join(rel);
            if !dir.is_dir() || only_off_inis(&dir) { continue; }
            let parent = dir.parent().map(Path::to_path_buf).unwrap_or_else(|| cx.root.clone());
            let base = match display_folder(&r.folder).trim() { "" => "Mod", b => b };
            let new = unique_child(&parent, &format!("{DISABLED_PREFIX}{base}"));
            crate::watch::expect(&cx.game, &[&dir, &new]);
            rename_dir(&dir, &new)?;
            let new_rel = match group_of(&r.rel_path) { Some(g) => format!("{g}/{}", name_of(&new)), None => name_of(&new) };
            move_rows(db, cx, &r.rel_path, &new_rel, out)?;
            kept_off.push(r.rel_path);
        }

        let Some(rel) = safe_rel(&folder_rel) else { return Ok(()) };
        let old = cx.root.join(rel);
        let parent = old.parent().map(Path::to_path_buf).unwrap_or_else(|| cx.root.clone());
        let base = match display_folder(&parts[i]).trim() { "" => "Mods", b => b }.to_string();
        let new = unique_child(&parent, &base);
        crate::watch::expect(&cx.game, &[&old, &new]);
        rename_dir(&old, &new)?;
        let new_rel = if i == 0 { name_of(&new) } else { format!("{}/{}", parts[..i].join("/"), name_of(&new)) };
        let mut moved = Vec::new();
        move_rows(db, cx, &folder_rel, &new_rel, &mut moved)?;
        for m in moved {
            if m.id == e.id { *e = m; } else { out.push(m); }
        }
    }
}

/// Rename one mod's folder to turn it on or off and update its row. False when it already was. Other rows whose
/// folders moved on the way (a DISABLED folder above the mod named back) go to `moved`.
fn toggle_one(db: &Db, cx: &Ctx, e: &mut ModEntry, on: bool, notes: &mut Vec<String>, moved: &mut Vec<ModEntry>) -> Result<bool> {
    if e.loaded() == on { return Ok(false); }
    if is_imm_rel(&e.rel_path) { return Err(imm_error()); }
    let rel = safe_rel(&e.rel_path).ok_or_else(|| Error::Invalid(format!("{}'s folder path looks wrong. Rescan to refresh the list", e.name)))?;
    let old = cx.root.join(rel);
    if !old.is_dir() { return Err(Error::Invalid(format!("{}'s folder is gone. Rescan to refresh the list", e.name))); }
    if crate::nrmm::gated(&e.rel_path, &old) { return Err(crate::nrmm::managed_error()); }
    // a DISABLED folder above it named back: with its own folder and inis live, that alone turns it on
    let opened = on && disabled_parent(&e.rel_path).is_some();
    if opened { open_disabled_parents(db, cx, e, moved)?; }
    let old = cx.root.join(safe_rel(&e.rel_path).unwrap_or_default());
    // its inis or Hestia's box may be renamed inside it, or the folder itself
    crate::watch::expect(&cx.game, &[&old]);
    if on {
        if !rel_disabled(&e.rel_path) {
            // another manager turned it off by renaming its inis ("DISABLED_mod.ini", "mod.ini.disabled"): name them back
            let mut renamed = wake_inis(&old, 0)?;
            // Hestia's box: its files go back up into the mod's folder
            renamed += open_hestia_box(&old)?;
            if renamed == 0 && !opened { return Err(Error::Invalid(format!("{} has no ini that gachamod can turn on. Open the folder to check it", e.name))); }
            e.enabled = true;
            e.standby = false;
            save_row(db, e)?;
            if kept_vars(db, &cx.game, &e.id).is_ok_and(|v| !v.is_empty()) && !cx.running { write_kept(db, cx, e); }
            return Ok(true);
        }
    }
    let parent = old.parent().map(Path::to_path_buf).unwrap_or_else(|| cx.root.clone());
    let base = match display_folder(&e.folder).trim() { "" => "Mod", b => b }.to_string();
    let want = if on { base } else { format!("{DISABLED_PREFIX}{base}") };
    if !on { stash_from_ini(db, cx, e); }
    let new = unique_child(&parent, &want);
    crate::watch::expect(&cx.game, &[&new]);
    rename_dir(&old, &new)?;

    let folder = name_of(&new);
    e.rel_path = match group_of(&e.rel_path) { Some(g) => format!("{g}/{folder}"), None => folder.clone() };
    e.path = new.to_string_lossy().into_owned();
    if let Some(p) = &e.preview {
        // a local preview moved with the folder
        if let Ok(r) = Path::new(p).strip_prefix(&old) { e.preview = Some(new.join(r).to_string_lossy().into_owned()); }
    }
    e.folder = folder;
    e.enabled = on;
    e.standby = false;
    if !on { e.conflicts = 0; }
    save_row(db, e)?;

    if on && kept_vars(db, &cx.game, &e.id).is_ok_and(|v| !v.is_empty()) {
        // they come with the load that brings the mod
        if cx.running {
            let vals = kept_vars(db, &cx.game, &e.id).unwrap_or_default();
            if !crate::live::options::with_the_mod(db, &cx.game, e, &vals) { notes.push(format!("Options for {} come back the next time the game starts", e.name)); }
        }
        else { write_kept(db, cx, e); }
    }
    Ok(true)
}

/// Name back the inis another manager turned off by name: the ones right in the folder, or with none there the ones in
/// its parts that are on. How many.
fn wake_inis(dir: &Path, depth: u32) -> Result<u32> {
    let mut renamed = 0;
    for f in root_files(dir).into_iter().filter(|f| is_off_ini(f)) {
        let Some(live) = live_ini_name(&f) else { continue };
        if dir.join(&live).exists() { continue; }
        fs::rename(dir.join(&f), dir.join(&live))?;
        renamed += 1;
    }
    if renamed > 0 || depth > 8 { return Ok(renamed); }
    for d in Listing::top(dir).unwrap_or_default().dirs().filter(|d| !skip_dir(&d.name) && !is_disabled_name(&d.name)) { renamed += wake_inis(&d.path, depth + 1)?; }
    Ok(renamed)
}

/// Move the files Hestia put in DISABLED_BY_HESTIA back up into the mod folder. How many moved.
fn open_hestia_box(dir: &Path) -> Result<u32> {
    let Some(b) = fs::read_dir(dir)?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(HESTIA_OFF) && e.path().is_dir()) else { return Ok(0) };
    let b = b.path();
    let items: Vec<PathBuf> = fs::read_dir(&b)?.flatten().map(|e| e.path()).collect();
    // check every name first, so a clash moves nothing
    if let Some(taken) = items.iter().map(|p| dir.join(name_of(p))).find(|t| t.exists()) {
        return Err(Error::Conflict(format!("\"{}\" is in the mod's folder twice: once in {HESTIA_OFF} and once beside it. Remove one, then try again", name_of(&taken))));
    }
    for p in &items { rename_dir(p, &dir.join(name_of(p)))?; }
    let _ = fs::remove_dir(&b);
    Ok(items.len() as u32)
}

fn finish(db: &Db, game: &str, change: &ModChange) { finish_as(db, game, change, devtools::mark_changed); }

/// `finish` for mods that only went on or off: a reload is only needed when they stay that way.
fn finish_toggles(db: &Db, game: &str, change: &ModChange) { finish_as(db, game, change, devtools::mark_toggled); }

fn finish_as(db: &Db, game: &str, change: &ModChange, mark: fn(&str)) {
    if change.changed.is_empty() && change.removed.is_empty() { return; }
    // only mods of other places: the loader has nothing to read again
    if change.removed.is_empty() && change.changed.iter().all(|m| m.goes.is_some_and(|g| g != crate::model::Goes::Eff)) { devtools::mark_placed(game); } else { mark(game); }
    let _ = profiles::on_change(db, game, change);
    crate::storage::cleanup::note_on(db, game, change);
}

/// Turn mods on or off by renaming their folders. With the "one skin per character" setting on (default), turning a
/// mod on turns off the other enabled mods of the same character that clash with it (`clashes`: they change the same
/// parts). Live skins (live.rs) switch in game instead: their folders stay on and the character's pick changes, with no
/// reload; a live skin that has to show next to the one showing (`leave_groups`) stops switching first.
pub fn set_enabled(db: &Db, game: &str, ids: &[String], on: bool) -> Result<ModChange> { set_enabled_with(db, game, ids, on, None) }

/// `set_enabled` where the user already answered whether the character's other mods stay on: `Some(false)` keeps
/// them on ("Keep both on"), `Some(true)` turns them off, `None` follows the "<game>.oneSkin" setting ("0" keeps
/// them; anything else turns them off, since the UI asks before it gets here when the setting says to).
///
/// Sub-mods go with their parent: turning a sub-mod on turns its parent on, turning a parent off turns its sub-mods
/// off, and turning it on again brings back the ones that were on. A sub-mod never turns another mod off.
pub fn set_enabled_with(db: &Db, game: &str, ids: &[String], on: bool, turn_off_others: Option<bool>) -> Result<ModChange> {
    let _hold = crate::watch::hold(game);
    let one_skin = on && match turn_off_others {
        Some(v) => v,
        None => db.setting(&format!("{game}.oneSkin"))?.map(|v| v != "0").unwrap_or(true),
    };
    let before = list(db, game)?;
    // a game with `.pak` mods crashes on two sets that change the same file: of several asked for at once, the newest goes on
    let mut left = Vec::new();
    let fewer: Vec<String>;
    let ids = if on && ids.len() > 1 && games::def(game).is_some_and(|g| g.paks()) {
        let row = |id: &str| before.iter().find(|m| m.id == id);
        let mut newest = ids.to_vec();
        newest.sort_by_key(|i| std::cmp::Reverse(row(i).map_or(0, |m| m.installed_at)));
        let (go, stay) = together::without_crash(db, game, &newest)?;
        left.extend(stay.iter().filter_map(|(a, b)| Some(format!("{} stays off. {} changes the same files, and the game can only load one of them", row(a)?.name, row(b)?.name))));
        fewer = go;
        &fewer[..]
    } else { ids };
    let look = states::Look::at(db, game, &before);
    // "keep the others on" for a live skin while its character shows another: it leaves in-game switching, since a
    // live character shows one skin at a time
    let (mut released, mut notes) = if on && turn_off_others == Some(false) { crate::progress::aside(0.0, 0.1, || crate::live::release(db, game, ids))? } else { (Vec::new(), Vec::new()) };
    let again;
    let rows = if released.is_empty() { &before } else { again = list(db, game)?; &again };
    let (targets, flags, family) = with_family(rows, ids, on);
    notes.extend(family);
    if on {
        let (out, said) = crate::progress::aside(0.0, 0.1, || leave_groups(db, game, rows, &targets))?;
        released.extend(out);
        notes.extend(said);
    }
    notes.extend(left);
    let mut change = crate::progress::part(0.1, 0.7, || route(db, game, &targets, one_skin))?;
    for id in &released {
        if !change.changed.iter().any(|e| &e.id == id) { if let Ok(e) = get(db, game, id) { change.changed.push(e); } }
    }
    for (id, flag) in flags { let _ = set_off_with_parent(db, game, &id, flag); }
    change.notes.splice(0..0, notes);
    change.notes.extend(crate::paks::checks::left_for_the_start(game, &before, &change.changed));
    change.notes.extend(crate::placed::left_for_the_start(game, &change.changed));
    // the mods it shared parts with gain or lose their Conflict tag too
    crate::progress::aside(0.7, 1.0, || recount_into(db, game, &mut change, Some(&before)));
    change.states = states::Look::at(db, game, &change.changed).since(look, false);
    // every path above keeps the profile in step; one that just got a group of its own changed no pick, so it is new here
    let _ = profiles::on_change(db, game, &change);
    profiles::note_choice_now(db, game, ids, on);
    Ok(change)
}

/// Two mods change the same parts of the game, so only one of them can show. Two that dress a character's body clash when
/// it is the same body, in whatever outfit, and never when each dresses another form (`bodies::same_body`). For the rest
/// their parts say. They clash when they draw the same meshes
/// (`parts::same_look`), or when they override hashes in common and neither changes just a piece of what the other changes:
/// a mod whose shared hashes are at most half of the other's (a bottom or a hair mesh next to a full outfit) goes on top of
/// it. The hashes alone miss most pairs in Wuthering Waves, where outfits of one character bring other textures and share
/// little but the meshes. A mod whose parts can't be read clashes, as it did when only the character was compared.
pub(crate) fn share_parts(a: &ModEntry, b: &ModEntry) -> bool { same_thing((a, &ini::quick_facts(Path::new(&a.path))), (b, &ini::quick_facts(Path::new(&b.path)))) }

fn same_thing(a: (&ModEntry, &QuickFacts), b: (&ModEntry, &QuickFacts)) -> bool {
    // a library shows nothing itself, and the mod beside it can be the one that needs it
    if a.0.library.is_some() || b.0.library.is_some() { return false; }
    if a.0.goes.is_some() || b.0.goes.is_some() { return crate::placed::clash(a.0, b.0); }
    // the game crashes on two sets that both change the same file, however little else they share
    if a.1.paks && b.1.paks { return a.1.active.is_empty() || b.1.active.is_empty() || a.1.active.iter().any(|h| b.1.active.binary_search(h).is_ok()); }
    bodies::same_body(a, b).unwrap_or_else(|| same_parts(a.1, b.1))
}

fn same_parts(a: &QuickFacts, b: &QuickFacts) -> bool {
    if a.active.is_empty() || b.active.is_empty() || parts::same_look(a, b) { return true; }
    let theirs: HashSet<&str> = b.active.iter().map(String::as_str).collect();
    let shared = a.active.iter().filter(|h| theirs.contains(h.as_str()) && ini::meet(&a.spans, &b.spans, h)).count();
    shared > 0 && shared * 2 > a.active.len().max(b.active.len())
}

/// The one-skin rule's test: `b` goes off when `a` comes on. Never within one family (a sub-mod and its parent), never
/// for a pair whose conflict the user ignored (`ignored`: ini::ignored_pairs), else when they change the same parts.
fn clashes(a: &ModEntry, b: &ModEntry, ignored: &HashSet<String>) -> bool { may_clash(a, b, ignored) && share_parts(a, b) }

fn may_clash(a: &ModEntry, b: &ModEntry, ignored: &HashSet<String>) -> bool {
    a.root() != b.root() && !ignored.contains(&ini::pair_key(&a.id, &b.id))
}

/// Of `others`, the mods that change the same parts as any of `ids` (the UI asks before turning a mod on only about
/// these). A sub-mod turns nothing off; one whose parent is off brings it, and the parent counts instead.
pub fn overlapping(db: &Db, game: &str, ids: &[String], others: &[String]) -> Result<Vec<String>> {
    let ignored = ini::ignored_pairs(db, game);
    let going: Vec<ModEntry> = ids.iter().filter_map(|i| get(db, game, i).ok()).filter_map(|g| match g.parent.as_deref() {
        None => Some(g),
        Some(p) => get(db, game, p).ok().filter(|p| !p.enabled && !ids.contains(&p.id)),
    }).collect();
    let near: Vec<ModEntry> = others.iter().filter_map(|o| get(db, game, o).ok()).filter(|o| going.iter().any(|g| may_clash(g, o, &ignored))).collect();
    // each mod's inis are read once, however many it is compared with
    let dirs: Vec<&Path> = going.iter().chain(&near).map(|m| Path::new(&m.path)).collect();
    let read = ini::quick_facts_all(&dirs);
    let (ours, theirs) = read.split_at(going.len());
    Ok(near.iter().zip(theirs)
        .filter(|(o, facts)| going.iter().zip(ours).any(|(g, own)| may_clash(g, o, &ignored) && same_thing((g, own), (o, facts))))
        .map(|(o, _)| o.id.clone()).collect())
}

/// Live skins among the mods going on that have to show next to another mod of their group, which a group can't do
/// (it shows one of its mods at a time): a sub-mod, and a mod that doesn't clash with the skin its group shows (a
/// bottom next to an outfit, another form of the character). Each gets a group of its own (`live::stand_beside`). The
/// ids taken out, and notes.
fn leave_groups(db: &Db, game: &str, rows: &[ModEntry], targets: &[(String, bool)]) -> Result<(Vec<String>, Vec<String>)> {
    let live = crate::live::groups_by_mod(db, game);
    if live.is_empty() { return Ok((Vec::new(), Vec::new())); }
    let ignored = ini::ignored_pairs(db, game);
    let by_id: HashMap<&str, &ModEntry> = rows.iter().map(|m| (m.id.as_str(), m)).collect();
    let (mut subs, mut beside) = (Vec::new(), Vec::new());
    for (id, on) in targets {
        let (Some(g), Some(m)) = (live.get(id), by_id.get(id.as_str())) else { continue };
        if !on { continue; }
        if m.parent.is_some() {
            if in_shared_group(&live, id) { subs.push(id.clone()); }
            continue;
        }
        let shown = rows.iter().find(|o| o.enabled && o.id != *id && live.get(&o.id) == Some(g));
        if shown.is_some_and(|s| !clashes(m, s, &ignored)) { beside.push(id.clone()); }
    }
    if subs.is_empty() && beside.is_empty() { return Ok((Vec::new(), Vec::new())); }
    let (mut out, notes) = crate::live::release(db, game, &[subs.clone(), beside].concat())?;
    // a sub-mod whose group shows none of its mods, or shows it: taken out all the same
    let rest: Vec<String> = subs.into_iter().filter(|s| !out.contains(s)).collect();
    if !rest.is_empty() {
        crate::live::stand_beside(db, game, &rest)?;
        out.extend(rest);
    }
    Ok((out, notes))
}

/// The mod switches in game in a group with other mods (a character's skins), not in one of its own.
fn in_shared_group(live: &HashMap<String, u32>, id: &str) -> bool {
    live.get(id).is_some_and(|g| live.iter().any(|(o, n)| o != id && n == g))
}

/// The mods a switch reaches through sub-mod links, the `off_with_parent` marks to write afterwards, and notes.
fn with_family(rows: &[ModEntry], ids: &[String], on: bool) -> (Vec<(String, bool)>, Vec<(String, bool)>, Vec<String>) {
    let by_id: HashMap<&str, &ModEntry> = rows.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut targets: Vec<(String, bool)> = ids.iter().map(|i| (i.clone(), on)).collect();
    let mut flags: Vec<(String, bool)> = Vec::new();
    let mut notes = Vec::new();
    let has = |t: &[(String, bool)], id: &str| t.iter().any(|(i, _)| i == id);
    // a switched sub-mod is the user's own choice now
    for id in ids {
        if by_id.get(id.as_str()).is_some_and(|m| m.parent.is_some()) { flags.push((id.clone(), false)); }
    }
    if on {
        let mut parents: Vec<String> = Vec::new();
        for id in ids {
            let Some(m) = by_id.get(id.as_str()) else { continue };
            let Some(p) = m.parent.as_deref().and_then(|p| by_id.get(p)) else { continue };
            // a parent on standby (its group shows another skin) is off to the player, so it comes on too
            if p.enabled || has(&targets, &p.id) || parents.contains(&p.id) { continue; }
            notes.push(format!("Turned on {} too, since {} is a sub-mod", p.name, m.name));
            parents.push(p.id.clone());
        }
        targets.extend(parents.into_iter().map(|p| (p, true)));
        let turning: Vec<String> = targets.iter().map(|(i, _)| i.clone()).collect();
        for m in rows {
            let Some(p) = m.parent.as_deref() else { continue };
            if !turning.iter().any(|t| t == p) || has(&targets, &m.id) || m.loaded() || !off_with_parent(m) { continue; }
            notes.push(format!("Turned the sub-mod {} back on", m.name));
            targets.push((m.id.clone(), true));
            flags.push((m.id.clone(), false));
        }
    } else {
        for m in rows {
            let Some(p) = m.parent.as_deref() else { continue };
            if !ids.iter().any(|i| i == p) || has(&targets, &m.id) || !m.loaded() { continue; }
            notes.push(format!("Turned off the sub-mod {} too", m.name));
            targets.push((m.id.clone(), false));
            flags.push((m.id.clone(), true));
        }
    }
    (targets, flags, notes)
}

fn off_with_parent(m: &ModEntry) -> bool { read_sidecar(Path::new(&m.path)).is_some_and(|s| s.off_with_parent) }

fn set_off_with_parent(db: &Db, game: &str, id: &str, flag: bool) -> Result<()> {
    let dir = PathBuf::from(get(db, game, id)?.path);
    let Some(mut sc) = read_sidecar(&dir) else { return Ok(()) };
    if sc.off_with_parent == flag { return Ok(()); }
    sc.off_with_parent = flag;
    write_sidecar(&dir, &sc)
}

/// Set each mod to a state, without the one-skin rule (profile switches). Live skins switch in game.
pub(crate) fn apply_states(db: &Db, game: &str, targets: &[(String, bool)]) -> Result<ModChange> {
    let before = list(db, game)?;
    let mut change = crate::progress::part(0.0, 0.7, || route(db, game, targets, false))?;
    change.notes.extend(crate::paks::checks::left_for_the_start(game, &before, &change.changed));
    change.notes.extend(crate::placed::left_for_the_start(game, &change.changed));
    crate::progress::aside(0.7, 1.0, || recount_into(db, game, &mut change, Some(&before)));
    Ok(change)
}

/// Rename folders only, live skins included (live.rs turns a live skin's folder on or off with this).
pub(crate) fn apply_folders(db: &Db, game: &str, targets: &[(String, bool)]) -> Result<ModChange> { apply(db, game, targets, false) }

/// Save a row as it is (live.rs marks skins as showing or on standby).
pub(crate) fn put_row(db: &Db, e: &ModEntry) -> Result<()> { save_row(db, e) }

/// Live skins go to live.rs, the rest are renamed. Conflict counts are the caller's to redo (`recount_into`), once.
fn route(db: &Db, game: &str, targets: &[(String, bool)], one_skin: bool) -> Result<ModChange> {
    let live = crate::live::groups_by_mod(db, game);
    let (picks, rest): (Vec<(String, bool)>, Vec<(String, bool)>) = targets.iter().cloned().partition(|(i, _)| live.contains_key(i));
    if picks.is_empty() { return apply_inner(db, game, &rest, one_skin); }
    let all = targets.len();
    let mut change = if rest.is_empty() { ModChange::default() } else { crate::progress::share(0, rest.len(), all, || apply_inner(db, game, &rest, one_skin))? };
    let sw = match crate::progress::share(rest.len(), picks.len(), all, || crate::live::switch(db, game, &picks)) {
        Ok(sw) => sw,
        // the plain mods were already renamed: return them so the cards and Undo match the disk, the error as a note
        Err(e) if !change.changed.is_empty() => {
            change.notes.push(format!("Couldn't switch the skins: {e}"));
            return Ok(change);
        }
        Err(e) => return Err(e),
    };
    if one_skin {
        // a live skin that shows now turns off the character's other skins that aren't live
        let shown: Vec<String> = sw.changed.iter().filter(|e| e.enabled).filter_map(|e| e.character.clone()).collect();
        let listed: HashSet<&str> = targets.iter().map(|(i, _)| i.as_str()).collect();
        let shown_rows: Vec<&ModEntry> = sw.changed.iter().filter(|e| e.enabled && e.parent.is_none()).collect();
        let ignored = ini::ignored_pairs(db, game);
        let offs: Vec<(String, bool)> = list(db, game)?.into_iter()
            .filter(|o| o.loaded() && !live.contains_key(&o.id) && !listed.contains(o.id.as_str())
                && o.character.as_deref().is_some_and(|oc| shown.iter().any(|c| c.eq_ignore_ascii_case(oc)))
                && shown_rows.iter().any(|s| s.character.as_deref().is_some_and(|c| o.character.as_deref().is_some_and(|oc| oc.eq_ignore_ascii_case(c))) && clashes(s, o, &ignored)))
            .map(|o| (o.id, false)).collect();
        if !offs.is_empty() {
            // the swap the player asked for: no note, the cards show it
            let off = crate::progress::aside(1.0, 1.0, || apply_inner(db, game, &offs, false))?;
            change.notes.extend(off.notes);
            change.changed.extend(off.changed);
        }
        // also one that was on already: it may have just got a group of its own next to the page (`leave_groups`)
        let on: Vec<ModEntry> = targets.iter().filter(|(_, on)| *on).filter_map(|(i, _)| get(db, game, i).ok()).filter(|e| e.enabled && e.parent.is_none()).collect();
        let beside = hide_beside(db, game, &on.iter().collect::<Vec<_>>(), &listed, &ignored)?;
        change.changed.extend(beside);
    }
    let _ = profiles::on_change(db, game, &sw);
    change.changed.extend(sw.changed);
    change.notes.extend(sw.notes);
    Ok(change)
}

/// The one-skin rule among live mods of one character in different groups: its page, and the mods that stand beside it
/// (`live::stand_beside`). The ones that change the same parts as a mod that just went on (`turned`) go off, live. The
/// rows that changed.
fn hide_beside(db: &Db, game: &str, turned: &[&ModEntry], listed: &HashSet<&str>, ignored: &HashSet<String>) -> Result<Vec<ModEntry>> {
    let live = crate::live::groups_by_mod(db, game);
    let same = |a: &ModEntry, b: &ModEntry| a.character.as_deref().is_some_and(|c| b.character.as_deref().is_some_and(|d| c.eq_ignore_ascii_case(d)));
    let offs: Vec<(String, bool)> = list(db, game)?.into_iter()
        .filter(|o| o.enabled && o.parent.is_none() && live.contains_key(&o.id) && !listed.contains(o.id.as_str())
            && turned.iter().any(|t| t.id != o.id && same(t, o) && live.get(&t.id) != live.get(&o.id) && clashes(t, o, ignored)))
        .map(|o| (o.id, false)).collect();
    if offs.is_empty() { return Ok(Vec::new()); }
    let c = crate::live::switch(db, game, &offs)?;
    let _ = profiles::on_change(db, game, &c);
    Ok(c.changed)
}

/// `hide_beside` for a skin picked in a menu, with the one-skin rule on.
pub(crate) fn one_skin_after_pick(db: &Db, game: &str, id: &str) -> Result<()> {
    if db.setting(&format!("{game}.oneSkin"))?.as_deref() == Some("0") { return Ok(()); }
    let picked = get(db, game, id)?;
    if picked.enabled && picked.parent.is_none() { hide_beside(db, game, &[&picked], &HashSet::from([id]), &ini::ignored_pairs(db, game))?; }
    Ok(())
}

/// `apply_inner`, then the Conflict counts again.
fn apply(db: &Db, game: &str, targets: &[(String, bool)], one_skin: bool) -> Result<ModChange> {
    let mut change = crate::progress::part(0.0, 0.7, || apply_inner(db, game, targets, one_skin))?;
    crate::progress::aside(0.7, 1.0, || recount_into(db, game, &mut change, None));
    Ok(change)
}

/// Rename the targets' folders. Leaves the Conflict counts as they were.
fn apply_inner(db: &Db, game: &str, targets: &[(String, bool)], one_skin: bool) -> Result<ModChange> {
    // the watcher leaves the renames below to these rows (watch::expect)
    let _hold = crate::watch::hold(game);
    let cx = ctx(db, game)?;
    let mut rows: HashMap<String, ModEntry> = list(db, game)?.into_iter().map(|m| (m.id.clone(), m)).collect();
    let mut change = ModChange::default();
    let mut errors: Vec<(String, Error)> = Vec::new();
    let listed: HashSet<&str> = targets.iter().map(|(i, _)| i.as_str()).collect();
    if targets.iter().all(|(i, _)| !rows.contains_key(i)) && !targets.is_empty() {
        return Err(Error::Invalid("Those mods aren't in the library anymore. Rescan to refresh the list".into()));
    }

    // every mod asked for goes on, several of one character included: the rule only turns off the ones not asked for
    let mut seen: HashSet<&str> = HashSet::new();
    let mut turned_on: Vec<String> = Vec::new();
    let mut moved: Vec<ModEntry> = Vec::new();
    for (id, on) in crate::progress::each(targets) {
        if !seen.insert(id.as_str()) { continue; }
        let Some(e) = rows.get_mut(id) else { continue };
        if *on { turned_on.push(id.clone()); }
        match toggle_one(db, &cx, e, *on, &mut change.notes, &mut moved) {
            Ok(true) => change.changed.push(e.clone()),
            Ok(false) => {}
            Err(err) => errors.push((e.name.clone(), err)),
        }
        // rows another mod's change moved (a DISABLED folder named back): later targets read their new paths
        for m in moved.drain(..) {
            rows.insert(m.id.clone(), m.clone());
            match change.changed.iter_mut().find(|c| c.id == m.id) { Some(c) => *c = m, None => change.changed.push(m) }
        }
    }

    if one_skin {
        // live skins aren't renamed here (route sends them to live.rs)
        let live = crate::live::groups_by_mod(db, game);
        let ignored = ini::ignored_pairs(db, game);
        for id in &turned_on {
            if live.contains_key(id) { continue; }
            // a sub-mod is an add-on, never another skin: it turns nothing off, a live skin showing included
            let Some(turned) = rows.get(id).filter(|e| e.enabled && e.parent.is_none()).cloned() else { continue };
            let Some(c) = turned.character.clone() else { continue };
            change.changed.extend(crate::live::hide_group(db, game, &c, &turned));
            change.changed.extend(hide_beside(db, game, &[&turned], &listed, &ignored)?);
            // only mods that change the same parts go off: a hair recolour or a bottom stays on next to an outfit
            let others: Vec<String> = rows.values()
                .filter(|o| o.enabled && o.id != *id && !listed.contains(o.id.as_str()) && !live.contains_key(&o.id) && o.character.as_deref().is_some_and(|oc| oc.eq_ignore_ascii_case(&c)))
                .filter(|o| clashes(&turned, o, &ignored))
                .map(|o| o.id.clone()).collect();
            for oid in others {
                let Some(o) = rows.get_mut(&oid) else { continue };
                match toggle_one(db, &cx, o, false, &mut change.notes, &mut moved) {
                    Ok(true) => change.changed.push(o.clone()),
                    Ok(false) => {}
                    Err(err) => errors.push((o.name.clone(), err)),
                }
            }
        }
    }

    if change.changed.is_empty() {
        if let Some((_, err)) = errors.into_iter().next() { return Err(err); }
    } else {
        for (name, err) in errors { change.notes.push(format!("Couldn't change {name}: {err}")); }
    }
    finish_toggles(db, game, &change);
    if !cx.running { flush_mod_vars(db, &cx, None); }
    Ok(change)
}

// ── details ──

pub fn update_meta(db: &Db, game: &str, id: &str, patch: &MetaPatch) -> Result<ModEntry> {
    let mut e = get(db, game, id)?;
    let dir = PathBuf::from(&e.path);
    let mut sc = sidecar_of_entry(&dir, &e)?;
    let text = |s: &str| { let t = s.trim(); (!t.is_empty()).then(|| t.to_string()) };
    if let Some(n) = &patch.name { sc.name = text(n).unwrap_or_else(|| display_folder(&e.folder).to_string()); }
    if let Some(c) = &patch.character { sc.character = text(c); }
    if let Some(t) = &patch.tags {
        let mut tags: Vec<String> = Vec::new();
        for t in t.iter().filter_map(|t| text(t)) { if !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) { tags.push(t); } }
        sc.tags = tags;
    }
    if let Some(n) = &patch.notes { sc.notes = text(n); }
    if let Some(f) = patch.favorite { sc.favorite = f; }
    if let Some(n) = patch.nsfw { sc.nsfw = n; }
    if let Some(n) = patch.no_auto_fix { sc.no_auto_fix = n; }
    if let Some(v) = &patch.version { sc.version = text(v); }
    if let Some(p) = &patch.pick {
        let of = crate::paks::checks::versions_of(&dir, p).ok_or_else(|| Error::Invalid(format!("{} changed since the last check. Check again", e.name)))?;
        sc.versions.retain(|v| !of.iter().any(|o| o.eq_ignore_ascii_case(v)));
        sc.versions.push(p.clone());
    }
    if let Some(p) = &patch.parent {
        sc.parent = match text(p) {
            None => None,
            Some(p) => Some(parent_for(db, game, &e, &p)?),
        };
        sc.off_with_parent = false;
    }
    if let Some(o) = &patch.outfit { sc.outfit = text(o); }
    if dir.is_dir() { write_sidecar(&dir, &sc)?; }
    e.name = sc.name.clone();
    e.character = sc.character.clone().filter(|_| e.library.is_none());
    e.tags = sc.tags.clone();
    e.notes = sc.notes.clone();
    e.favorite = sc.favorite;
    e.nsfw = sc.nsfw;
    e.no_auto_fix = sc.no_auto_fix;
    e.version = sc.version.clone();
    e.parent = sc.parent.clone();
    if patch.outfit.is_some() || patch.character.is_some() || patch.name.is_some() {
        (e.outfit, e.outfit_set) = crate::outfits::for_entry(&e, sc.outfit.as_deref(), &ini::quick_facts(&dir).hashes);
    }
    save_row(db, &e)?;
    // it has no conflict with its parent, and one again without it
    if patch.parent.is_some() { recount_conflicts(db, game); e = get(db, game, id)?; }
    if patch.pick.is_some() && e.loaded() { devtools::mark_changed(game); }
    // a sub-mod shows next to its parent, which its character's live group can't do (it shows one of its mods at a
    // time): it leaves that group, and keeps showing or staying off as it did. A group of its own (live.rs `solo`) is
    // fine, it shows with its parent
    if e.parent.is_some() && in_shared_group(&crate::live::groups_by_mod(db, game), id) {
        match crate::live::remove(db, game, &[id.to_string()]) {
            Ok(_) => return get(db, game, id),
            Err(err) => crate::logs::warn(format!("{} stays switching in game after it became a sub-mod: {err}", e.name)),
        }
    }
    Ok(e)
}

/// The id a mod can be a sub-mod of when the user picks `pick`: a sub-mod's own parent stands in for it, so sub-mods
/// are never more than one level deep.
fn parent_for(db: &Db, game: &str, e: &ModEntry, pick: &str) -> Result<String> {
    let p = get(db, game, pick).map_err(|_| Error::Invalid("That mod isn't in the library anymore".into()))?;
    let root = p.root().to_string();
    if root == e.id { return Err(Error::Invalid(format!("{} is already a sub-mod of {}", p.name, e.name))); }
    if list(db, game)?.iter().any(|o| o.parent.as_deref() == Some(e.id.as_str())) {
        return Err(Error::Invalid(format!("{} already has sub-mods, so it can't be a sub-mod", e.name)));
    }
    Ok(root)
}

// ── the user's own preview ──

const PREVIEW_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];
/// Previews bigger than this are refused (a pasted screenshot is a few MB).
const PREVIEW_MAX: usize = 25 * 1024 * 1024;

/// The image type of a file name or a bare extension ("PNG", "photo.jpeg"), lowercased, when gachamod shows it.
pub fn preview_ext(name_or_ext: &str) -> Option<String> {
    let l = name_or_ext.trim().to_ascii_lowercase();
    let ext = l.rsplit_once('.').map(|(_, e)| e).unwrap_or(&l);
    PREVIEW_EXTS.contains(&ext).then(|| ext.to_string())
}

fn root_files(dir: &Path) -> Vec<String> {
    fs::read_dir(dir).map(|rd| rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// Write the sidecar and refresh the row's preview after a preview change.
fn save_preview(db: &Db, game: &str, mut e: ModEntry, dir: &Path, sc: &Sidecar) -> Result<ModEntry> {
    write_sidecar(dir, sc)?;
    let here = Listing::whole(dir);
    e.preview = pick_preview(dir, &here, &here.facts().root_files, sc);
    e.custom_preview = custom_preview_path(dir, sc).is_some();
    attach_thumbs(&thumbs_dir(db), std::slice::from_mut(&mut e), true, &[]);
    save_row(db, &e)?;
    finish(db, game, &ModChange { changed: vec![e.clone()], ..Default::default() });
    Ok(e)
}

/// Make `bytes` (an image of type `ext`) the mod's preview: copied in as `preview.<ext>`, which wins over every
/// other image. Preview files already there are kept, renamed to `preview-original.<ext>` (clear_preview puts them
/// back). Setting another custom preview replaces the last one gachamod copied in.
pub fn set_preview(db: &Db, game: &str, id: &str, bytes: &[u8], ext: &str) -> Result<ModEntry> {
    let ext = preview_ext(ext).ok_or_else(|| Error::Invalid("Use a PNG, JPG, WebP, or GIF image".into()))?;
    if bytes.is_empty() { return Err(Error::Invalid("That image is empty".into())); }
    if bytes.len() > PREVIEW_MAX { return Err(Error::Invalid("That image is over 25 MB. Pick a smaller one".into())); }
    let e = get(db, game, id)?;
    let dir = PathBuf::from(&e.path);
    if !dir.is_dir() { return Err(Error::Invalid("That mod's folder isn't there anymore. Rescan to refresh the list".into())); }
    let mut sc = sidecar_of_entry(&dir, &e)?;
    let name = format!("preview.{ext}");
    let placed = place_picture(&dir, &name, bytes, || {
        // the last custom preview is gachamod's own copy: replace it
        if let Some(old) = custom_preview_path(&dir, &sc) { fs::remove_file(old)?; }
        sc.custom_preview = None;
        // keep every other preview.* file under a new name so the new one wins
        let mut found: Vec<String> = root_files(&dir).into_iter().filter(|f| is_image(f) && f.to_ascii_lowercase().starts_with("preview.")).collect();
        found.sort();
        for f in found {
            let to = free_original(&dir, &f);
            rename_dir(&dir.join(&f), &to)?;
            sc.preview_backups.push(name_of(&to));
        }
        Ok(())
    });
    if let Err(err) = placed {
        // whatever moved before the failure stays findable from the sidecar
        if !sc.preview_backups.is_empty() { let _ = write_sidecar(&dir, &sc); }
        return Err(err);
    }
    sc.custom_preview = Some(name);
    save_preview(db, game, e, &dir, &sc)
}

/// `preview-original.<ext>`, or "preview-original (2).<ext>" and so on: where a preview file set aside is kept.
fn free_original(dir: &Path, f: &str) -> PathBuf {
    let fext = preview_ext(f).unwrap_or_else(|| "png".into());
    let mut to = dir.join(format!("preview-original.{fext}"));
    let mut n = 2;
    while fs::symlink_metadata(&to).is_ok() { to = dir.join(format!("preview-original ({n}).{fext}")); n += 1; }
    to
}

/// Put `bytes` in the mod's folder as `name` once `make_room` has cleared the way. The picture is written to a hidden
/// file first, so a full drive fails before anything in the folder changes, and the hidden file goes on any failure.
fn place_picture(dir: &Path, name: &str, bytes: &[u8], make_room: impl FnOnce() -> Result<()>) -> Result<()> {
    let tmp = unique_child(dir, &format!(".gachamod-{name}"));
    if let Err(e) = fs::write(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    let done = make_room().and_then(|_| rename_dir(&tmp, &dir.join(name)));
    if done.is_err() { let _ = fs::remove_file(&tmp); }
    done
}

/// set_preview from an image file anywhere on disk (the file is copied, never moved).
pub fn set_preview_file(db: &Db, game: &str, id: &str, src: &Path) -> Result<ModEntry> {
    let ext = preview_ext(&name_of(src)).ok_or_else(|| Error::Invalid("Use a PNG, JPG, WebP, or GIF image".into()))?;
    let len = fs::metadata(src)?.len();
    if len as usize > PREVIEW_MAX { return Err(Error::Invalid("That image is over 25 MB. Pick a smaller one".into())); }
    let bytes = fs::read(src)?;
    set_preview(db, game, id, &bytes, &ext)
}

/// Save a downloaded picture (GameBanana's first image, previews::download) as the mod's `preview.<ext>`. It is not a
/// custom preview: preview files already there are kept as `preview-original.<ext>`, and when the user picked their
/// own preview it stays in front and this one waits as `preview-gamebanana.<ext>`.
pub fn save_fetched_preview(db: &Db, game: &str, id: &str, bytes: &[u8], ext: &str) -> Result<ModEntry> {
    let ext = preview_ext(ext).ok_or_else(|| Error::Invalid("That isn't a PNG, JPG, WebP, or GIF picture".into()))?;
    if bytes.is_empty() { return Err(Error::Invalid("That picture is empty".into())); }
    if bytes.len() > PREVIEW_MAX { return Err(Error::Invalid("That picture is over 25 MB".into())); }
    let e = get(db, game, id)?;
    let dir = PathBuf::from(&e.path);
    if !dir.is_dir() { return Err(Error::Invalid("That mod's folder isn't there anymore. Rescan to refresh the list".into())); }
    let mut sc = sidecar_of_entry(&dir, &e)?;
    let custom = custom_preview_path(&dir, &sc).is_some();
    let name = if custom { format!("preview-gamebanana.{ext}") } else { format!("preview.{ext}") };
    place_picture(&dir, &name, bytes, || {
        // gachamod's own earlier download goes: only a picture by that name right in the folder
        let ours = |p: &str| !p.contains(['/', '\\', ':']) && preview_ext(p).is_some() && p.to_ascii_lowercase().starts_with("preview-gamebanana.");
        for old in sc.preview.iter().filter(|p| ours(p)).cloned().chain(Some(name.clone()).filter(|_| custom)) {
            let p = dir.join(old);
            if fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) { fs::remove_file(&p)?; }
        }
        if !custom {
            let mut found: Vec<String> = root_files(&dir).into_iter().filter(|f| previews::is_preview_name(f)).collect();
            found.sort();
            for f in found { rename_dir(&dir.join(&f), &free_original(&dir, &f))?; }
        }
        Ok(())
    })?;
    sc.preview = Some(name);
    save_preview(db, game, e, &dir, &sc)
}

/// The user's own preview picture, read before it's replaced or reset so Undo can put it back. None when the mod
/// has none.
pub fn custom_preview_bytes(db: &Db, game: &str, id: &str) -> Result<Option<Vec<u8>>> {
    let e = get(db, game, id)?;
    let dir = PathBuf::from(&e.path);
    let sc = sidecar_of_entry(&dir, &e)?;
    Ok(match custom_preview_path(&dir, &sc) { Some(p) => Some(fs::read(p)?), None => None })
}

/// Remove the user's own preview and put back the preview files set_preview renamed.
pub fn clear_preview(db: &Db, game: &str, id: &str) -> Result<ModEntry> {
    let e = get(db, game, id)?;
    let dir = PathBuf::from(&e.path);
    let mut sc = sidecar_of_entry(&dir, &e)?;
    if let Some(p) = custom_preview_path(&dir, &sc) { fs::remove_file(p)?; }
    sc.custom_preview = None;
    for b in std::mem::take(&mut sc.preview_backups) {
        // only a name `free_original` gives: a sidecar from elsewhere could name the mod's own files
        let b = b.trim().to_string();
        if b.contains(['/', '\\', ':']) || !b.to_ascii_lowercase().starts_with("preview-original") || preview_ext(&b).is_none() { continue; }
        let from = dir.join(&b);
        if !from.is_file() { continue; }
        let to = dir.join(format!("preview.{}", preview_ext(&b).unwrap_or_else(|| "png".into())));
        // another preview arrived meanwhile (an update): leave the old one under its kept name
        if fs::symlink_metadata(&to).is_ok() { continue; }
        fs::rename(&from, &to)?;
    }
    save_preview(db, game, e, &dir, &sc)
}

/// Register a folder that another area just placed under the Mods folder (an install, an import). Writes or keeps
/// its sidecar (`sidecar` wins over one already in the folder, except for the id when `sidecar.id` is empty), adds
/// it to the `mods` table and returns it.
pub fn add_folder(db: &Db, game: &str, dir: &Path, sidecar: Option<Sidecar>) -> Result<ModEntry> {
    let cx = ctx(db, game)?;
    if !dir.is_dir() { return Err(Error::Invalid("That mod folder isn't there".into())); }
    let rel = rel_of(&cx.root, dir).ok_or_else(|| Error::Invalid("That folder isn't inside the game's Mods folder".into()))?;
    let chars = matcher(db, game)?;
    let existing = match look(dir) { Side::Read(s) => Some(s), Side::Held(e) => return Err(e).at(dir.join(SIDECAR_FILE)), Side::New | Side::Damaged => None };
    let folder = name_of(dir);
    let mut sc = match (sidecar, existing.clone()) {
        (Some(mut s), ex) => {
            if !valid_id(&s.id) { s.id = ex.map(|e| e.id).filter(|i| valid_id(i)).unwrap_or_else(new_id); }
            s
        }
        (None, Some(ex)) => ex,
        (None, None) => Sidecar { format: 1, name: display_folder(&folder).to_string(), installed_at: folder_time(dir), ..Default::default() },
    };
    if !valid_id(&sc.id) { sc.id = new_id(); }
    if sc.name.trim().is_empty() { sc.name = display_folder(&folder).to_string(); }
    if sc.installed_at == 0 { sc.installed_at = now(); }
    if sc.character.as_deref().is_none_or(|c| c.trim().is_empty()) {
        let name = sc.name.clone();
        sc.character = chars.best(&hints_for(&rel, &name));
    }
    // the id belongs to another folder that is still there (a copy): this one gets a new id
    if let Ok(other) = get(db, game, &sc.id) {
        if other.rel_path != rel && safe_rel(&other.rel_path).is_some_and(|r| cx.root.join(r).is_dir()) { sc.id = new_id(); }
    } else if db.conn.query_row("SELECT 1 FROM mods WHERE id = ?1 AND game <> ?2", params![sc.id, game], |_| Ok(())).optional()?.is_some() {
        sc.id = new_id();
    }
    if existing.as_ref() != Some(&sc) { write_sidecar(dir, &sc)?; }
    let here = Listing::whole(dir);
    let (mut e, facts) = build_entry(game, &cx.root, &rel, !rel_disabled(&rel) && !here.only_off_inis(), &sc, &here, &chars);
    note_library(db, game, &mut e, &facts);
    crate::live::overlay(db, game, std::slice::from_mut(&mut e));
    attach_thumbs(&thumbs_dir(db), std::slice::from_mut(&mut e), true, &[]);
    save_row(db, &e)?;
    if e.loaded() && !cx.running { flush_mod_vars(db, &cx, Some(&e.id)); }
    let mut change = ModChange { changed: vec![e], ..Default::default() };
    recount_into(db, game, &mut change, None);
    finish(db, game, &change);
    Ok(change.changed.remove(0))
}

// ── trash ──

/// Move mods to the app's trash folder (`<data>/trash/<game>/<trash id>`), kept "trash.days" days (removed.rs).
pub fn remove(db: &Db, data_dir: &Path, game: &str, ids: &[String], reason: &str) -> Result<ModChange> {
    let (mut change, states) = noted(db, game, || remove_mods(db, data_dir, game, ids, reason))?;
    change.states = states;
    Ok(change)
}

/// Files that wait for nothing: "trash.days" is 0, and mods without a page are deleted for good.
fn deletes_now(db: &Db) -> bool { trash_days(db) == 0 && !removed::unsourced_to_recycle_bin(db) }

/// `remove` for the window: files that go at once go a mod at a time, and the database is free in between.
pub fn remove_shared(db: &crate::db::Shared, data_dir: &Path, game: &str, ids: &[String]) -> Result<ModChange> {
    let (all, half) = (ids.len(), ids.len().div_ceil(2));
    {
        let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
        if !deletes_now(&d) { return remove(&d, data_dir, game, ids, "removed"); }
        let _hold = crate::watch::hold(game);
        let (mut change, states) = noted(&d, game, || crate::progress::share(0, half, all, || to_trash(&d, data_dir, game, ids, "removed")))?;
        change.states = states;
        drop(d);
        let _ = crate::progress::share(half, all - half, all, || purge_expired_shared(db));
        Ok(change)
    }
}

fn remove_mods(db: &Db, data_dir: &Path, game: &str, ids: &[String], reason: &str) -> Result<ModChange> {
    let _hold = crate::watch::hold(game);
    // the settings of a mod with a program lie in the game's folder while it is on (paks/code.rs): the player's go to the trash with it
    if games::def(game).is_some_and(|g| g.paks()) { crate::paks::fetch_settings(db, game, ids); }
    // deleting the files after the move is as much work again: the move counts for half of the mods. Not for copies
    // something replaced, which stay a while either way
    let (delete_now, all) = (deletes_now(db), ids.len());
    let half = if delete_now && reason != "replaced" { all.div_ceil(2) } else { all };
    let change = crate::progress::share(0, half, all, || to_trash(db, data_dir, game, ids, reason))?;
    // the files go now and only the details stay
    if delete_now { let _ = crate::progress::share(half, all - half, all, || purge_expired(db)); }
    Ok(change)
}

/// `remove` up to the trash.
fn to_trash(db: &Db, data_dir: &Path, game: &str, ids: &[String], reason: &str) -> Result<ModChange> {
    // a live mod that shows goes to "none" by keys first, so it leaves the running game at once
    let mut hidden = crate::progress::aside(0.0, 0.0, || crate::live::before_remove(db, game, ids));
    let cx = ctx(db, game)?;
    let before = list(db, game)?;
    let mut change = ModChange::default();
    // each error with the mod's name, when its row could be read
    let mut errors: Vec<(Option<String>, Error)> = Vec::new();
    crate::progress::part(0.0, 0.8, || -> Result<()> { for id in crate::progress::each(ids) {
        let e = match get(db, game, id) { Ok(e) => e, Err(err) => { errors.push((None, err)); continue; } };
        if is_imm_rel(&e.rel_path) { errors.push((Some(e.name.clone()), imm_error())); continue; }
        let Some(rel) = safe_rel(&e.rel_path) else { continue };
        let old = cx.root.join(rel);
        if !old.is_dir() {
            // already gone from disk: just forget it
            db.conn.execute("DELETE FROM mods WHERE id = ?1", [id])?;
            change.removed.push(id.clone());
            continue;
        }
        if e.loaded() { stash_from_ini(db, &cx, &e); }
        // the folder's own name on disk, never a name from the row
        let folder = Some(name_of(&old)).filter(|n| !n.is_empty() && n != "." && n != "..").unwrap_or_else(|| "Mod".into());
        let (tid, kept) = match trash_slot(db, data_dir, game, &e, reason, &folder, holds_others(&old)) {
            Ok(x) => x,
            Err(err) => { errors.push((Some(e.name.clone()), err)); continue; }
        };
        let holder = kept.parent().map(Path::to_path_buf).unwrap_or_default();
        crate::watch::expect(game, &[&old]);
        let moved = fs::create_dir_all(&holder).map_err(Error::from).and_then(|_| rename_dir(&old, &kept));
        if let Err(err) = moved {
            db.conn.execute("DELETE FROM trash WHERE id = ?1", [tid])?;
            let _ = fs::remove_dir(&holder);
            errors.push((Some(e.name.clone()), err));
            continue;
        }
        db.conn.execute("DELETE FROM mods WHERE id = ?1", [id])?;
        change.removed.push(id.clone());
    } Ok(()) })?;
    hidden.retain(|id| !change.removed.contains(id));
    crate::live::stays(db, game, hidden);
    if change.removed.is_empty() {
        if let Some((_, err)) = errors.into_iter().next() { return Err(err); }
    } else {
        for (name, err) in errors {
            change.notes.push(match name { Some(name) => format!("Couldn't remove {name}: {err}"), None => err.to_string() });
        }
    }
    crate::progress::aside(0.8, 1.0, || recount_into(db, game, &mut change, Some(&before)));
    finish(db, game, &change);
    Ok(change)
}

/// A new trash row for a mod and the path its folder goes to, both written before anything moves, so a crash midway
/// leaves a row that points where the files are. A numbered folder already on disk (left by an older database) is
/// never shared: the row takes the next number.
fn trash_slot(db: &Db, data_dir: &Path, game: &str, e: &ModEntry, reason: &str, folder: &str, others: bool) -> Result<(i64, PathBuf)> {
    let mut data = serde_json::to_value(e)?;
    data[removed::OTHERS] = others.into();
    for _ in 0..20 {
        db.conn.execute(
            "INSERT INTO trash (game, mod_id, name, kept_path, original_rel, size, reason, removed_at, data) VALUES (?1, ?2, ?3, '', ?4, ?5, ?6, ?7, ?8)",
            params![game, e.id, e.name, e.rel_path, e.size_bytes as i64, reason, now(), data.to_string()],
        )?;
        let tid = db.conn.last_insert_rowid();
        let holder = data_dir.join("trash").join(game).join(tid.to_string());
        if fs::symlink_metadata(&holder).is_ok() {
            db.conn.execute("DELETE FROM trash WHERE id = ?1", [tid])?;
            continue;
        }
        let kept = holder.join(folder);
        db.conn.execute("UPDATE trash SET kept_path = ?1 WHERE id = ?2", params![kept.to_string_lossy(), tid])?;
        return Ok((tid, kept));
    }
    Err(Error::Conflict("gachamod's trash folder has no free place right now. Restart gachamod, then try again".into()))
}

pub fn trash_list(db: &Db, game: &str) -> Result<Vec<TrashEntry>> {
    let mut st = db.conn.prepare(
        "SELECT id, game, mod_id, name, original_rel, size, reason, removed_at FROM trash WHERE game = ?1 AND kept_path <> '' ORDER BY removed_at DESC, id DESC")?;
    let v = st.query_map([game], |r| Ok(TrashEntry {
        id: r.get(0)?, game: r.get(1)?, mod_id: r.get(2)?, name: r.get(3)?, original_rel: r.get(4)?,
        size: r.get::<_, i64>(5)?.max(0) as u64, reason: r.get(6)?, removed_at: r.get(7)?,
    }))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

pub fn trash_restore(db: &Db, trash_id: i64) -> Result<ModChange> {
    let (game, mod_id, kept, original_rel, data, reason): (String, String, String, String, Option<String>, String) = db.conn.query_row(
        "SELECT game, mod_id, kept_path, original_rel, data, reason FROM trash WHERE id = ?1", [trash_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
    let mut kept = PathBuf::from(kept);
    if !kept.is_dir() {
        db.conn.execute("DELETE FROM trash WHERE id = ?1", [trash_id])?;
        return Err(Error::Invalid("That mod's files aren't in the trash anymore".into()));
    }
    let _hold = crate::watch::hold(&game);
    let cx = ctx(db, &game)?;
    let before = list(db, &game)?;
    let holder = kept.parent().map(Path::to_path_buf);
    let rel = safe_rel(&original_rel).unwrap_or_else(|| PathBuf::from(name_of(&kept)));
    let mut want = cx.root.join(&rel);
    // the copy an update replaced, while the new one is there: they change places, so the profiles, the sub-mods and the
    // places in the game that know the mod by its id know this one again
    let newer = if reason == "replaced" { get(db, &game, &mod_id).ok().filter(|n| Path::new(&n.path).is_dir()) } else { None };
    let mut swapped = None;
    if let Some(n) = &newer {
        want = PathBuf::from(&n.path);
        let mut own = Own::of(&want, n)?;
        own.stays = pieces(&want).into_iter().filter(|p| p.from == CameFrom::Player).map(|p| p.rel).collect();
        // beside the new copy first (off), which only leaves once the old one is on its drive
        let next = unique_child(want.parent().unwrap_or(&cx.root), &format!("{DISABLED_PREFIX}gachamod undo {}", &new_id()[..8]));
        crate::watch::expect(&game, &[&next, &want]);
        crate::progress::part(0.0, 0.4, || rename_dir(&kept, &next))?;
        let out = holder.as_deref().and_then(removed::data_dir_of).ok_or_else(|| Error::Invalid("That mod's files aren't in the trash anymore".into()))
            .and_then(|data| crate::progress::aside(0.4, 0.7, || noted(db, &game, || to_trash(db, &data, &game, std::slice::from_ref(&n.id), "replaced"))));
        match out {
            Ok((_, states)) => swapped = Some((own, states.was)),
            Err(e) => { rename_dir(&next, &kept)?; return Err(e); }
        }
        kept = next;
    }
    let parent = want.parent().map(Path::to_path_buf).unwrap_or_else(|| cx.root.clone());
    fs::create_dir_all(&parent)?;
    let mut target = unique_child(&parent, &name_of(&want));
    crate::watch::expect(&game, &[&target]);
    match crate::progress::part(0.0, 0.7, || rename_dir(&kept, &target)) {
        Ok(()) => {}
        // in the Mods folder already, and the new copy is out: it stays under that name
        Err(_) if swapped.is_some() => target = kept,
        Err(e) => return Err(e),
    }
    if let Some(p) = holder { let _ = fs::remove_dir(p); }

    let prev: Option<ModEntry> = data.and_then(|d| serde_json::from_str(&d).ok());
    let rel = rel_of(&cx.root, &target).unwrap_or_else(|| name_of(&target));
    let mut sc = read_sidecar(&target).unwrap_or_else(|| from_row(&ModEntry { id: mod_id.clone(), ..prev.clone().unwrap_or_default() }));
    let mut write = false;
    if !valid_id(&sc.id) { sc.id = mod_id.clone(); write = true; }
    // with what the player set since the update
    if let Some((own, _)) = &swapped {
        crate::install::keep_part_states(&target, &own.parts);
        own.details(&mut sc);
        own.options(db, &game, &mod_id, &target)?;
        write = true;
    }
    // another mod took the id meanwhile: this one comes back as its own mod
    if db.conn.query_row("SELECT 1 FROM mods WHERE id = ?1", [&sc.id], |_| Ok(())).optional()?.is_some() { sc.id = new_id(); write = true; }
    if write { write_sidecar(&target, &sc)?; }
    let chars = matcher(db, &game)?;
    let here = Listing::whole(&target);
    let (mut e, facts) = build_entry(&game, &cx.root, &rel, !rel_disabled(&rel) && !here.only_off_inis(), &sc, &here, &chars);
    note_library(db, &game, &mut e, &facts);
    e.update_available = prev.is_some_and(|p| p.update_available);
    crate::live::restored(db, &game, &mut e);
    attach_thumbs(&thumbs_dir(db), std::slice::from_mut(&mut e), true, &[]);
    save_row(db, &e)?;
    db.conn.execute("DELETE FROM trash WHERE id = ?1", [trash_id])?;
    if e.loaded() && !cx.running { flush_mod_vars(db, &cx, Some(&e.id)); }
    let mut notes = Vec::new();
    if let Some((own, was)) = &swapped {
        own.files(db, &game, e.clone(), &mut notes);
        crate::live::settle(db, &game);
        put(db, &game, was)?;
        e = get(db, &game, &e.id)?;
    }
    let mut change = ModChange { changed: vec![e], notes, ..Default::default() };
    crate::progress::aside(0.7, 1.0, || recount_into(db, &game, &mut change, Some(&before)));
    finish(db, &game, &change);
    Ok(change)
}

// ── characters ──

/// The game's characters with mod counts.
pub fn characters(db: &Db, game: &str) -> Result<Vec<Character>> {
    let mut out: Vec<Character> = {
        let mut st = db.conn.prepare("SELECT name, gb_category_id, icon FROM characters WHERE game = ?1 ORDER BY sort, name")?;
        let v = st.query_map([game], |r| Ok(Character {
            name: r.get(0)?, gb_category_id: r.get::<_, Option<i64>>(1)?.map(|v| v.max(0) as u64), icon: r.get(2)?, mod_count: 0, enabled_count: 0,
        }))?.collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    let mut index: HashMap<String, usize> = out.iter().enumerate().map(|(i, c)| (c.name.to_lowercase(), i)).collect();
    for m in list(db, game)? {
        let Some(c) = m.character.as_deref().map(str::trim).filter(|c| !c.is_empty()) else { continue };
        let i = *index.entry(c.to_lowercase()).or_insert_with(|| {
            out.push(Character { name: c.to_string(), ..Default::default() });
            out.len() - 1
        });
        out[i].mod_count += 1;
        if m.enabled { out[i].enabled_count += 1; }
    }
    out.sort_by(|a, b| b.enabled_count.cmp(&a.enabled_count).then(b.mod_count.cmp(&a.mod_count)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

/// Replace the game's character list (from GameBanana's categories, sent by the UI).
pub fn characters_sync(db: &Db, game: &str, list: &[CharacterRef]) -> Result<()> {
    let tx = db.conn.unchecked_transaction()?;
    tx.execute("DELETE FROM characters WHERE game = ?1", [game])?;
    let mut seen = HashSet::new();
    for (i, c) in list.iter().enumerate() {
        let name = c.name.trim();
        if name.is_empty() || !seen.insert(name.to_lowercase()) { continue; }
        tx.execute("INSERT INTO characters (game, name, gb_category_id, icon, sort) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![game, name, c.gb_category_id.map(|v| v as i64), c.icon, i as i64])?;
    }
    tx.commit()?;
    Ok(())
}

/// The best character match for some text (a folder name, a GameBanana category name, a mod name), or None. Only
/// characters on the game's roster: an install names a folder after the answer, so before GameBanana's list has
/// loaded it goes to "Other" rather than to a name only the alias table knows.
pub fn infer_character(db: &Db, game: &str, hints: &[&str]) -> Option<String> {
    let names = character_names(db, game).ok()?;
    let found = Matcher::new(game, &names).best(hints)?;
    names.iter().any(|n| n.trim() == found).then_some(found)
}

/// This mod has no newer version online after all.
pub(crate) fn no_update(db: &Db, game: &str, id: &str) -> Result<()> {
    let left: Vec<String> = list(db, game)?.into_iter().filter(|m| m.update_available && m.id != id).map(|m| m.id).collect();
    mark_updates(db, game, &left)
}

/// Set which mods have a newer version online (the UI's update check). Others are cleared.
pub fn mark_updates(db: &Db, game: &str, ids: &[String]) -> Result<()> {
    let want: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let tx = db.conn.unchecked_transaction()?;
    for mut e in list(db, game)? {
        let flag = want.contains(e.id.as_str());
        if e.update_available != flag {
            e.update_available = flag;
            tx.execute("UPDATE mods SET data = ?1 WHERE id = ?2", params![serde_json::to_string(&e)?, e.id])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// The absolute folder of a mod.
pub fn mod_path(db: &Db, game: &str, id: &str) -> Result<PathBuf> { Ok(PathBuf::from(get(db, game, id)?.path)) }

#[cfg(test)]
mod tests;
#[cfg(test)]
mod speed_tests;

