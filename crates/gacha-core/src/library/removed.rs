//! Removed mods: the trash and the archive. Owner: BACKEND area (docs/spec.md, "Trash and archive").
//!
//! A removed mod's folder sits in `<data>/trash/<game>/<trash id>/` for "trash.days" days (setting, default 0) and for
//! `UNDO_SECS` at least, so Undo brings it back at once and without a connection. After that the files go, but its details move to the `archive` table: name,
//! character, GameBanana link, tags, favourite, what the player made of it (own.rs), a small copy of its preview under
//! `<data>/archive/<id>/` (the player's own picture whole). Its kept
//! option values (`mod_vars`) and profile places (`profile_mods`, `profile_vars`) stay, keyed by its mod id. When the
//! same GameBanana mod is installed again it takes that id back (install.rs), so all of it applies again.
//!
//! A mod with no GameBanana link can't be downloaded again, so when its files leave the trash they go to the Recycle
//! Bin unless "trash.unsourced" is "delete" (values "ask", the default, "recycle" and "delete"; "delete" waits for nothing,
//! the player is asked before). They go from the place they had in Mods, so Windows' Restore puts them there. The same goes for a mod with a link that holds something its page may not have (origin.rs `holds_others`: the player combined
//! it with others): whatever that setting says, since nobody was asked about it, and also for the copy an update replaced.

use super::*;
use crate::model::ModSource;

/// The `archive` table, applied with the library's SCHEMA.
pub(super) const ARCHIVE_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS archive (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game TEXT NOT NULL,
    mod_id TEXT NOT NULL,
    gb_mod_id INTEGER,
    name TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT 'removed',
    removed_at INTEGER NOT NULL,
    archived_at INTEGER NOT NULL,
    preview TEXT,
    has_options INTEGER NOT NULL DEFAULT 0,
    data TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS archive_by_game ON archive (game);
";

/// A removed mod, in the trash (files still there) or in the archive (details only). Mirrors `ArchiveEntry` in
/// src/lib/api/library.ts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    /// "t<trash id>" or "a<archive id>".
    pub key: String,
    pub trash_id: Option<i64>,
    pub archive_id: Option<i64>,
    pub game: String,
    pub mod_id: String,
    pub name: String,
    pub character: Option<String>,
    pub source: Option<ModSource>,
    /// A local file or a URL.
    pub preview: Option<String>,
    pub nsfw: bool,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub size_bytes: u64,
    pub removed_at: i64,
    /// When the files leave the trash; None in the archive.
    pub files_until: Option<i64>,
    /// The folder the files are in while they are in the trash; None in the archive.
    pub path: Option<String>,
    pub reason: String,
    pub has_options: bool,
}

/// Pictures up to this size are copied into the archive.
const ARCHIVE_PREVIEW_MAX: u64 = 3 * 1024 * 1024;
/// Beside the entry's own fields in the archive's `data`: what the player made of the mod.
const OWN: &str = "own";
/// A copy an update replaced stays at least this long, even with "trash.days" at 0, so the update can finish.
const REPLACED_MIN_SECS: i64 = 600;
/// How long a removed mod's files wait for Undo, even with "trash.days" at 0.
pub const UNDO_SECS: i64 = 600;

/// How many days removed mods keep their files ("trash.days", default 0 so the files go once Undo had its time, 0 to 3650).
pub fn trash_days(db: &Db) -> i64 {
    db.setting("trash.days").ok().flatten().and_then(|v| v.trim().parse::<i64>().ok()).map(|d| d.clamp(0, 3650)).unwrap_or(0)
}

/// Files of removed mods with no GameBanana link go to the Recycle Bin when they leave the trash by themselves
/// ("trash.unsourced" is "recycle", or "ask" while nobody has chosen). Only "delete" deletes them for good.
pub fn unsourced_to_recycle_bin(db: &Db) -> bool {
    db.setting("trash.unsourced").ok().flatten().is_none_or(|v| v.trim() != "delete")
}

struct TrashRow { id: i64, game: String, mod_id: String, name: String, kept: PathBuf, reason: String, removed_at: i64, size: u64, entry: ModEntry, others: Option<bool> }

impl TrashRow {
    /// It holds something its page may not have. Noted when it went to the trash, and looked up for a row from before that.
    fn others(&self) -> bool { self.others.unwrap_or_else(|| holds_others(&self.kept)) }
}

/// Beside the entry's own fields in a trash row's `data`: `TrashRow::others`.
pub(super) const OTHERS: &str = "others";

const TRASH_COLS: &str = "id, game, mod_id, name, kept_path, reason, removed_at, size, data";

fn read_trash(r: &rusqlite::Row<'_>) -> rusqlite::Result<TrashRow> {
    let (id, game, mod_id, name): (i64, String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
    let data: Option<String> = r.get(8)?;
    let data = data.and_then(|d| serde_json::from_str::<serde_json::Value>(&d).ok());
    let others = data.as_ref().and_then(|d| d.get(OTHERS)?.as_bool());
    let entry = data.and_then(|d| serde_json::from_value::<ModEntry>(d).ok())
        .unwrap_or_else(|| ModEntry { id: mod_id.clone(), game: game.clone(), name: name.clone(), ..Default::default() });
    Ok(TrashRow {
        id, game, mod_id, name, kept: PathBuf::from(r.get::<_, String>(4)?), reason: r.get(5)?, removed_at: r.get(6)?,
        size: r.get::<_, i64>(7)?.max(0) as u64, entry, others,
    })
}

fn trash_rows(db: &Db, where_sql: &str, args: impl rusqlite::Params) -> Result<Vec<TrashRow>> {
    let mut st = db.conn.prepare(&format!("SELECT {TRASH_COLS} FROM trash WHERE {where_sql} ORDER BY removed_at DESC, id DESC"))?;
    let v = st.query_map(args, read_trash)?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

fn exists(db: &Db, sql: &str, args: impl rusqlite::Params) -> Result<bool> {
    Ok(db.conn.query_row(sql, args, |_| Ok(())).optional()?.is_some())
}

/// A removed mod's files wait in the trash, so it can come back.
pub fn in_trash(db: &Db, mod_id: &str) -> bool { exists(db, "SELECT 1 FROM trash WHERE mod_id = ?1", [mod_id]).unwrap_or(false) }

fn alive(db: &Db, mod_id: &str) -> Result<bool> { exists(db, "SELECT 1 FROM mods WHERE id = ?1", [mod_id]) }

fn has_options(db: &Db, game: &str, mod_id: &str) -> bool {
    exists(db, "SELECT 1 FROM mod_vars WHERE game = ?1 AND mod_id = ?2 LIMIT 1", params![game, mod_id]).unwrap_or(false)
}

/// Forget a mod's kept values and profile places once nothing refers to its id anymore.
fn forget_if_unused(db: &Db, mod_id: &str) -> Result<()> {
    let used = alive(db, mod_id)?
        || exists(db, "SELECT 1 FROM trash WHERE mod_id = ?1", [mod_id])?
        || exists(db, "SELECT 1 FROM archive WHERE mod_id = ?1", [mod_id])?;
    if !used {
        db.conn.execute("DELETE FROM mod_vars WHERE mod_id = ?1", [mod_id])?;
        db.conn.execute("DELETE FROM profile_mods WHERE mod_id = ?1", [mod_id])?;
        db.conn.execute("DELETE FROM profile_vars WHERE mod_id = ?1", [mod_id])?;
        crate::originals::forget(db, mod_id);
    }
    Ok(())
}

/// The numbered folder that holds a trashed mod, when `kept` has the shape remove() gives it:
/// `<data>/trash/<game>/<number>/<folder>`, absolute, with no "." or ".." in it. Anything else is never deleted.
pub(super) fn trash_holder(kept: &Path) -> Option<&Path> {
    use std::path::Component;
    if !kept.is_absolute() || kept.components().any(|c| matches!(c, Component::CurDir | Component::ParentDir)) { return None; }
    kept.file_name()?;
    let holder = kept.parent()?;
    let number = holder.file_name()?.to_str()?;
    let game = holder.parent()?;
    let trash = game.parent()?.file_name()?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) && game.file_name().is_some() && trash.eq_ignore_ascii_case("trash"))
        .then_some(holder)
}

/// Delete a trashed mod's files: the numbered folder that holds it, only ever one shaped like the trash's
/// (`trash_holder`). With `recycle` the mod's folder goes to the Recycle Bin first, from `home` (`to_bin`). A link (a mod
/// folder that linked to another manager's) is removed as a link: what it points at is never touched.
pub(super) fn delete_files(kept: &Path, recycle: bool, home: Option<&Path>) -> Result<()> {
    let Some(holder) = trash_holder(kept) else { return Ok(()) };
    let Ok(hm) = fs::symlink_metadata(holder) else { return Ok(()) };
    if hm.file_type().is_symlink() { return Ok(fs::remove_dir(holder).or_else(|_| fs::remove_file(holder))?); }
    match fs::symlink_metadata(kept) {
        Ok(m) if m.file_type().is_symlink() => { fs::remove_dir(kept).or_else(|_| fs::remove_file(kept))?; }
        Ok(_) if recycle => to_bin(kept, home)?,
        _ => {}
    }
    fs::remove_dir_all(holder)?;
    Ok(())
}

/// To the Recycle Bin from `home`, the place the mod had in Mods: Windows' Restore puts it back there, and the next
/// scan finds it. From the trash when that place is taken or gone, or is on another drive.
fn to_bin(kept: &Path, home: Option<&Path>) -> Result<()> {
    match home.filter(|h| fs::symlink_metadata(h).is_err() && fs::rename(kept, h).is_ok()) {
        Some(h) => send(h).inspect_err(|_| { let _ = fs::rename(h, kept); }),
        None => send(kept),
    }
}

#[cfg(not(test))]
fn send(p: &Path) -> Result<()> { crate::recycle::to_recycle_bin(&[p.to_path_buf()]) }
/// Tests never touch the real Recycle Bin: the folder goes, and where it went from is noted.
#[cfg(test)]
fn send(p: &Path) -> Result<()> { SENT.with(|s| s.borrow_mut().push(p.to_path_buf())); Ok(fs::remove_dir_all(p)?) }
#[cfg(test)]
thread_local! { pub(super) static SENT: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) }; }
/// The folders that went to the Recycle Bin so far, with the place each went from.
#[cfg(test)]
pub(crate) fn binned() -> Vec<PathBuf> { SENT.with(|s| s.borrow().clone()) }

/// A trash row's files go to the Recycle Bin: asked for, and the mod has no GameBanana link to download it again. Always
/// when only part of it can be downloaded again, unless the player removed it knowing it can't be.
fn recycles(row: &TrashRow, recycle: bool) -> bool {
    let unlinked = row.entry.source.is_none();
    (recycle && unlinked) || ((!unlinked || row.reason == "replaced") && row.others())
}

/// A trash row's files go: to the Recycle Bin when they should (`recycles`), else for good.
fn clear_files(db: &Db, row: &TrashRow, recycle: bool) -> Result<()> {
    let recycle = recycles(row, recycle);
    let root = crate::games::paths(db, &row.game).ok().and_then(|p| p.mods_dir).filter(|_| recycle);
    let home = root.and_then(|r| safe_rel(&row.entry.rel_path).filter(|rel| !rel.as_os_str().is_empty()).map(|rel| Path::new(&r).join(rel)));
    let _hold = crate::watch::hold(&row.game);
    if let Some(h) = &home { crate::watch::expect(&row.game, &[h]); }
    delete_files(&row.kept, recycle, home.as_deref())
}

/// Removed a moment ago: Undo brings it back from these files. Not one the player was told goes for good.
fn waits_for_undo(row: &TrashRow, to_bin: bool, at: i64) -> bool {
    row.reason != "replaced" && row.removed_at > at - UNDO_SECS && (row.entry.source.is_some() || recycles(row, to_bin))
}

/// The app's data folder from a trash path (`<data>/trash/<game>/<id>/<folder>`).
pub(super) fn data_dir_of(kept: &Path) -> Option<PathBuf> {
    kept.ancestors().find(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("trash"))).and_then(Path::parent).map(Path::to_path_buf)
}

/// Where a trashed mod's preview is now (its row still has the path it had under Mods), or its URL.
fn trashed_preview(e: &ModEntry, kept: &Path) -> Option<String> {
    let p = e.preview.as_deref()?;
    if p.starts_with("https://") || p.starts_with("http://") { return Some(p.to_string()); }
    let full = kept.join(Path::new(p).strip_prefix(&e.path).ok()?);
    full.is_file().then(|| full.to_string_lossy().into_owned())
}

/// Remove an archive row and its preview folder.
fn drop_archive(db: &Db, id: i64) -> Result<()> {
    let preview: Option<String> = db.conn.query_row("SELECT preview FROM archive WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
    db.conn.execute("DELETE FROM archive WHERE id = ?1", [id])?;
    if let Some(dir) = preview.as_deref().filter(|p| !p.contains("://")).and_then(|p| Path::new(p).parent()) {
        let ours = dir.file_name().is_some_and(|n| n.to_string_lossy() == id.to_string())
            && dir.parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("archive"));
        if ours { let _ = fs::remove_dir_all(dir); }
    }
    Ok(())
}

/// Move a trash row's details into the archive (its files are about to go). Returns the archive id.
fn archive_row(db: &Db, row: &TrashRow) -> Result<i64> {
    // an older record of the same mod is replaced by this one
    let older: Vec<i64> = {
        let mut st = db.conn.prepare("SELECT id FROM archive WHERE game = ?1 AND mod_id = ?2")?;
        let v = st.query_map(params![row.game, row.mod_id], |r| r.get(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    for id in older { drop_archive(db, id)?; }
    let e = &row.entry;
    let gb = e.source.as_ref().map(|s| s.mod_id as i64);
    let mut data = serde_json::to_value(e)?;
    if row.kept.is_dir() { data[OWN] = serde_json::to_value(Own::of(&row.kept, e)?)?; }
    db.conn.execute(
        "INSERT INTO archive (game, mod_id, gb_mod_id, name, reason, removed_at, archived_at, preview, has_options, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9)",
        params![row.game, row.mod_id, gb, row.name, row.reason, row.removed_at, now(), has_options(db, &row.game, &row.mod_id) as i64, data.to_string()],
    )?;
    let aid = db.conn.last_insert_rowid();
    let preview = match trashed_preview(e, &row.kept) {
        Some(u) if u.contains("://") => Some(u),
        Some(file) => {
            let fits = |p: &Path| fs::metadata(p).is_ok_and(|m| m.len() <= ARCHIVE_PREVIEW_MAX);
            // the card's thumbnail when there is one: a few KB instead of a full screenshot kept for good. The player's own
            // picture goes back into the mod
            let thumb = data_dir_of(&row.kept).filter(|_| !(e.custom_preview && fits(Path::new(&file)))).and_then(|d| match previews::find_thumb(&d.join("cache").join("thumbs"), &file) {
                previews::Thumb::Ready(p) => Some(p),
                _ => None,
            });
            let src = thumb.unwrap_or_else(|| PathBuf::from(&file));
            let small = fits(&src);
            let ext = preview_ext(&src.to_string_lossy()).unwrap_or_else(|| "png".into());
            data_dir_of(&row.kept).filter(|_| small).and_then(|data| {
                let dir = data.join("archive").join(aid.to_string());
                let to = dir.join(format!("preview.{ext}"));
                (fs::create_dir_all(&dir).is_ok() && fs::copy(&src, &to).is_ok()).then(|| to.to_string_lossy().into_owned())
            })
        }
        None => None,
    };
    if preview.is_some() { db.conn.execute("UPDATE archive SET preview = ?1 WHERE id = ?2", params![preview, aid])?; }
    Ok(aid)
}

/// Delete one trash entry's files. Its details go to the archive unless the mod is still in the library (an update
/// replaced this copy, or it came back under a new id) or another trash entry holds the same mod.
fn purge_row(db: &Db, row: &TrashRow, strict: bool) -> Result<bool> {
    let replaced = row.reason == "replaced";
    let keep = !replaced && !alive(db, &row.mod_id)?
        && !exists(db, "SELECT 1 FROM trash WHERE mod_id = ?1 AND id <> ?2", params![row.mod_id, row.id])?;
    let aid = if keep { Some(archive_row(db, row)?) } else { None };
    if let Err(e) = clear_files(db, row, unsourced_to_recycle_bin(db)) {
        if let Some(a) = aid { drop_archive(db, a)?; }
        if strict { return Err(e); }
        return Ok(false);
    }
    db.conn.execute("DELETE FROM trash WHERE id = ?1", [row.id])?;
    // an update's old copy never forgets anything: the new copy has the same id
    if !keep && !replaced { forget_if_unused(db, &row.mod_id)?; }
    Ok(true)
}

/// Delete the files of trash entries older than "trash.days" (all of them at 0) and keep their details in the
/// archive, `UNDO_SECS` after the removal at the earliest. Files of mods with no GameBanana link go to the Recycle Bin unless "trash.unsourced" is "delete". Runs at startup, when the setting changes and whenever the trash or archive is listed.
pub fn purge_expired(db: &Db) -> Result<u64> {
    let rows = expired_rows(db)?;
    let mut n = 0;
    for r in crate::progress::each(&rows) { if purge_row(db, r, false)? { n += 1; } }
    Ok(n)
}

/// `purge_expired` with the database free between two mods: the files of a hundred mods take minutes, and everything else in the window
/// would wait for all of them.
pub fn purge_expired_shared(db: &crate::db::Shared) -> Result<u64> {
    let lock = || db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()));
    let ids = expired_trash_ids(&*lock()?)?;
    let mut n = 0;
    for id in crate::progress::each(&ids) {
        {
            let d = lock()?;
            // one restored or deleted in between is gone from here
            if let Some(row) = trash_rows(&d, "id = ?1", [id])?.first() { if purge_row(&d, row, false)? { n += 1; } }
        }
        // whoever waits gets it: a lock taken again at once goes to the same thread
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Ok(n)
}

/// Ids of the trash entries `purge_expired` would delete now.
pub fn expired_trash_ids(db: &Db) -> Result<Vec<i64>> {
    Ok(expired_rows(db)?.iter().map(|r| r.id).collect())
}

fn expired_rows(db: &Db) -> Result<Vec<TrashRow>> {
    // once a run, for the real database: folders an earlier run left in the trash without a row come back as entries
    static LOOKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if db.conn.path().is_some_and(|p| !p.is_empty()) && !LOOKED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let _ = adopt_orphans(db, &crate::pack::data_dir_of(db));
        sweep_moves(db);
    }
    let t = now();
    let cutoff = t - trash_days(db) * 86400;
    // a row whose files are gone holds nothing to wait for (a removal cut short, files deleted by hand)
    let mut rows = trash_rows(db, "(reason <> 'replaced' AND removed_at <= ?1) OR (reason = 'replaced' AND removed_at <= ?2) OR kept_path = ''",
        params![cutoff, cutoff.min(t - REPLACED_MIN_SECS)])?;
    let to_bin = unsourced_to_recycle_bin(db);
    rows.retain(|r| r.kept.as_os_str().is_empty() || !waits_for_undo(r, to_bin, t));
    // an update that was cut short still needs the copy it replaced
    rows.retain(|r| r.reason != "replaced" || !crate::install::half_done(db, &r.game, &r.mod_id));
    let data_dir = crate::pack::data_dir_of(db);
    let mut gone = Vec::new();
    for r in trash_rows(db, "kept_path <> ''", [])? {
        if rows.iter().any(|x| x.id == r.id) || !fs::symlink_metadata(&r.kept).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) { continue; }
        if !moved_with_data(db, &data_dir, &r)? { gone.push(r); }
    }
    Ok(rows.into_iter().chain(gone).collect())
}

/// A row whose folder isn't where it says but sits at the same place in this data folder (the folder was moved by
/// hand) gets the new path instead of being dropped.
fn moved_with_data(db: &Db, data_dir: &Path, r: &TrashRow) -> Result<bool> {
    let Some(h) = trash_holder(&r.kept) else { return Ok(false) };
    if !crate::games::all().iter().any(|g| g.id == r.game) { return Ok(false); }
    let (Some(number), Some(folder)) = (h.file_name(), r.kept.file_name()) else { return Ok(false) };
    let here = data_dir.join("trash").join(&r.game).join(number).join(folder);
    if here == r.kept || !fs::symlink_metadata(&here).is_ok_and(|m| m.is_dir()) { return Ok(false); }
    db.conn.execute("UPDATE trash SET kept_path = ?1 WHERE id = ?2", params![here.to_string_lossy(), r.id])?;
    Ok(true)
}

/// What a move between drives (`move_across`) left in a Mods folder when gachamod closed partway: a half-made copy, or
/// the original after its copy was already whole in place. Either way the mod is whole somewhere else, so these go.
/// Runs with the database held (every move does too), and looks only in the folders that hold mods.
pub(super) fn sweep_moves(db: &Db) {
    for g in crate::games::all() {
        let Some(root) = crate::games::paths(db, g.id).ok().and_then(|p| p.mods_dir).map(PathBuf::from) else { continue };
        let mut dirs: HashSet<PathBuf> = HashSet::from([root.clone()]);
        for sql in ["SELECT rel_path FROM mods WHERE game = ?1", "SELECT original_rel FROM trash WHERE game = ?1"] {
            let Ok(mut st) = db.conn.prepare(sql) else { continue };
            let Ok(rels) = st.query_map([g.id], |r| r.get::<_, String>(0)) else { continue };
            for rel in rels.flatten() {
                if let Some(parent) = safe_rel(&rel).and_then(|p| p.parent().map(Path::to_path_buf)) { dirs.insert(root.join(parent)); }
            }
        }
        for d in dirs {
            for e in fs::read_dir(&d).into_iter().flatten().flatten() {
                if !e.file_name().to_string_lossy().starts_with(MOVING) || !e.file_type().is_ok_and(|t| t.is_dir()) { continue; }
                match remove_tree(&e.path()) {
                    Ok(()) => crate::logs::info(format!("removed {}, left by a move gachamod didn't finish", e.path().display())),
                    Err(err) => crate::logs::warn(format!("couldn't remove {}: {err}", e.path().display())),
                }
            }
        }
    }
}

/// The trash folders rows point at, as (game, number) in lower case.
fn known_holders(db: &Db) -> Result<HashSet<(String, String)>> {
    Ok(trash_rows(db, "kept_path <> ''", [])?.iter().filter_map(|r| {
        let h = trash_holder(&r.kept)?;
        Some((h.parent()?.file_name()?.to_string_lossy().to_lowercase(), h.file_name()?.to_string_lossy().to_lowercase()))
    }).collect())
}

/// Folders in `<data>/trash/<game>/<number>` that no row points at, left by a removal that a crash cut short (or by an
/// older version, which recorded the place only after the move). The row of that number gets its path back when it
/// has none, else a new row stands for the folder, so the files follow "trash.days" like any removed mod instead of
/// staying forever. A folder holding nothing but a half-done copy goes. Returns how many came back.
pub(super) fn adopt_orphans(db: &Db, data_dir: &Path) -> Result<u32> {
    let known = known_holders(db)?;
    let mut n = 0;
    for g in crate::games::all() {
        let Ok(rd) = fs::read_dir(data_dir.join("trash").join(g.id)) else { continue };
        for h in rd.flatten() {
            let number = h.file_name().to_string_lossy().into_owned();
            if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) || !h.file_type().is_ok_and(|t| t.is_dir()) { continue; }
            if known.contains(&(g.id.to_lowercase(), number.to_lowercase())) { continue; }
            let holder = h.path();
            let Ok(kids) = fs::read_dir(&holder).map(|rd| rd.flatten().collect::<Vec<_>>()) else { continue };
            let shown: Vec<&fs::DirEntry> = kids.iter().filter(|k| !k.file_name().to_string_lossy().starts_with('.')).collect();
            if shown.is_empty() {
                // only gachamod's own half-done copies: the original was never removed, so these go
                if kids.iter().all(|k| k.file_name().to_string_lossy().starts_with(MOVING)) { let _ = fs::remove_dir_all(&holder); }
                continue;
            }
            if shown.len() != 1 || !shown[0].file_type().is_ok_and(|t| t.is_dir()) { continue; }
            let kept = shown[0].path();
            let fixed = db.conn.execute("UPDATE trash SET kept_path = ?1 WHERE id = ?2 AND game = ?3 AND kept_path = ''",
                params![kept.to_string_lossy(), number.parse::<i64>().unwrap_or(0), g.id])?;
            if fixed == 0 {
                let sc = read_sidecar(&kept).unwrap_or_default();
                let folder = name_of(&kept);
                let e = ModEntry {
                    id: if valid_id(&sc.id) { sc.id.clone() } else { new_id() }, game: g.id.into(),
                    name: if sc.name.trim().is_empty() { display_folder(&folder).to_string() } else { sc.name.clone() },
                    rel_path: folder.clone(), folder, path: kept.to_string_lossy().into_owned(), character: sc.character.clone(),
                    source: sc.source.clone(), version: sc.version.clone(), installed_at: sc.installed_at, tags: sc.tags.clone(),
                    notes: sc.notes.clone(), favorite: sc.favorite, nsfw: sc.nsfw, size_bytes: dir_facts(&kept).size, ..Default::default()
                };
                db.conn.execute(
                    "INSERT INTO trash (game, mod_id, name, kept_path, original_rel, size, reason, removed_at, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'removed', ?7, ?8)",
                    params![g.id, e.id, e.name, kept.to_string_lossy(), e.rel_path, e.size_bytes as i64, now(), serde_json::to_string(&e)?],
                )?;
            }
            crate::logs::warn(format!("found removed mod files without a record in {}, and listed them in the trash again", holder.display()));
            n += 1;
        }
    }
    Ok(n)
}

/// Delete trash files now: one entry (its details stay in the archive), or every expired one with `None`.
pub fn trash_purge(db: &Db, trash_id: Option<i64>) -> Result<u64> {
    let Some(id) = trash_id else { return purge_expired(db) };
    let rows = trash_rows(db, "id = ?1", [id])?;
    let Some(row) = rows.first() else { return Ok(0) };
    purge_row(db, row, true)?;
    Ok(1)
}

/// Removed mods of one game (or all games), newest first: trash entries with their files, then archived details.
pub fn archive_list(db: &Db, game: Option<&str>) -> Result<Vec<ArchiveEntry>> {
    let _ = crate::progress::aside(0.0, 0.9, || purge_expired(db));
    let (days, to_bin, at) = (trash_days(db), unsourced_to_recycle_bin(db), now());
    let mut out: Vec<ArchiveEntry> = Vec::new();
    for r in trash_rows(db, "kept_path <> '' AND (?1 IS NULL OR game = ?1)", [game])? {
        let e = &r.entry;
        out.push(ArchiveEntry {
            key: format!("t{}", r.id), trash_id: Some(r.id), archive_id: None, game: r.game.clone(), mod_id: r.mod_id.clone(), name: r.name.clone(),
            character: e.character.clone(), source: e.source.clone(), preview: trashed_preview(e, &r.kept), nsfw: e.nsfw, tags: e.tags.clone(),
            favorite: e.favorite, size_bytes: r.size, removed_at: r.removed_at, files_until: Some(r.removed_at + if waits_for_undo(&r, to_bin, at) { UNDO_SECS.max(days * 86400) } else { days * 86400 }), reason: r.reason.clone(),
            has_options: has_options(db, &r.game, &r.mod_id),
            path: Some(r.kept.to_string_lossy().into_owned()),
        });
    }
    let rows: Vec<(i64, String, String, String, String, i64, Option<String>, String)> = {
        let mut st = db.conn.prepare(
            "SELECT id, game, mod_id, name, reason, removed_at, preview, data FROM archive WHERE (?1 IS NULL OR game = ?1)
             AND NOT EXISTS (SELECT 1 FROM mods WHERE mods.id = archive.mod_id) ORDER BY removed_at DESC, id DESC")?;
        let v = st.query_map([game], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    for (id, g, mod_id, name, reason, removed_at, preview, data) in rows {
        let e: ModEntry = serde_json::from_str(&data).unwrap_or_default();
        let preview = preview.filter(|p| p.contains("://") || Path::new(p).is_file());
        out.push(ArchiveEntry {
            key: format!("a{id}"), trash_id: None, archive_id: Some(id), has_options: has_options(db, &g, &mod_id), game: g, mod_id, name,
            character: e.character, source: e.source, preview, nsfw: e.nsfw, tags: e.tags, favorite: e.favorite, size_bytes: e.size_bytes,
            removed_at, files_until: None, reason, path: None,
        });
    }
    out.sort_by(|a, b| b.removed_at.cmp(&a.removed_at).then_with(|| a.key.cmp(&b.key)));
    Ok(out)
}

/// Forget removed mods for good: their trash files, archived details, kept values and profile places. Keys are
/// ArchiveEntry keys ("t12", "a3"). With `recycle`, the files of mods with no GameBanana link go to the Recycle Bin
/// instead of being deleted; the rest are deleted either way. Returns how many went.
pub fn archive_forget(db: &Db, keys: &[String], recycle: bool) -> Result<u64> {
    let mut n = 0;
    for k in crate::progress::each(keys) {
        let id: Option<i64> = k.get(1..).and_then(|s| s.parse().ok());
        let Some(id) = id else { continue };
        if k.starts_with('t') {
            let rows = trash_rows(db, "id = ?1", [id])?;
            let Some(r) = rows.first() else { continue };
            clear_files(db, r, recycle)?;
            db.conn.execute("DELETE FROM trash WHERE id = ?1", [id])?;
            forget_if_unused(db, &r.mod_id)?;
            n += 1;
        } else if k.starts_with('a') {
            let mod_id: Option<String> = db.conn.query_row("SELECT mod_id FROM archive WHERE id = ?1", [id], |r| r.get(0)).optional()?;
            let Some(mod_id) = mod_id else { continue };
            drop_archive(db, id)?;
            forget_if_unused(db, &mod_id)?;
            n += 1;
        }
    }
    Ok(n)
}

/// A removed mod that a new install of the same GameBanana mod takes the place of.
#[derive(Debug, Clone)]
pub struct Removed {
    /// Its library id, which the new install takes back.
    pub mod_id: String,
    pub name: String,
    /// What the player made of it, for the new copy.
    pub own: Own,
    trash: Option<(i64, PathBuf)>,
    archive: Option<i64>,
}
impl Removed {
    /// Its folder, while the trash has it.
    pub fn files(&self) -> Option<&Path> { self.trash.as_ref().map(|(_, p)| p.as_path()).filter(|p| p.is_dir()) }
}

/// Removed mods of a game that came from this GameBanana mod, newest first, one per mod id, leaving out ids that are
/// in the library again.
pub fn removed_by_gb(db: &Db, game: &str, gb_mod_id: u64) -> Result<Vec<Removed>> {
    let mut out: Vec<Removed> = Vec::new();
    let mut seen = HashSet::new();
    for r in trash_rows(db, "game = ?1 AND kept_path <> '' AND reason <> 'replaced'", [game])? {
        if r.entry.source.as_ref().is_none_or(|s| s.mod_id != gb_mod_id) || alive(db, &r.mod_id)? || !seen.insert(r.mod_id.clone()) { continue; }
        out.push(Removed { mod_id: r.mod_id, own: Own::of(&r.kept, &r.entry).unwrap_or_else(|_| Own::of_entry(&r.entry)), name: r.entry.name, trash: Some((r.id, r.kept)), archive: None });
    }
    let rows: Vec<(i64, String, String, Option<String>)> = {
        let mut st = db.conn.prepare("SELECT id, mod_id, data, preview FROM archive WHERE game = ?1 AND gb_mod_id = ?2 ORDER BY removed_at DESC, id DESC")?;
        let v = st.query_map(params![game, gb_mod_id as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    for (id, mod_id, data, preview) in rows {
        if alive(db, &mod_id)? || !seen.insert(mod_id.clone()) { continue; }
        let e: ModEntry = serde_json::from_str(&data).unwrap_or_default();
        let kept = serde_json::from_str::<serde_json::Value>(&data).ok().and_then(|mut v| serde_json::from_value::<Own>(v.get_mut(OWN)?.take()).ok());
        let mut own = kept.unwrap_or_else(|| Own::of_entry(&e));
        if e.custom_preview { own.picture = preview.and_then(|p| Some((fs::read(&p).ok()?, preview_ext(&p)?))); }
        out.push(Removed { mod_id, name: e.name, own, trash: None, archive: Some(id) });
    }
    Ok(out)
}

/// The last number a trash row got.
pub(crate) fn last_trash_id(db: &Db) -> Result<i64> { Ok(db.conn.query_row("SELECT COALESCE(MAX(id), 0) FROM trash", [], |r| r.get(0))?) }

/// The copy of a mod that an update replaced since the trash row `after`, and where its files are.
pub(crate) fn replaced_copy(db: &Db, game: &str, mod_id: &str, after: i64) -> Option<(ModEntry, PathBuf)> {
    trash_rows(db, "game = ?1 AND mod_id = ?2 AND id > ?3 AND reason = 'replaced' AND kept_path <> ''", params![game, mod_id, after]).ok()?
        .into_iter().find(|r| r.kept.is_dir()).map(|r| (r.entry, r.kept))
}

/// Drop a removed mod's entry once a new install took its place (its old trash files go too).
pub fn drop_removed(db: &Db, r: &Removed) -> Result<()> {
    if let Some((id, kept)) = &r.trash {
        let _ = delete_files(kept, holds_others(kept), None);
        db.conn.execute("DELETE FROM trash WHERE id = ?1", [id])?;
    }
    if let Some(id) = r.archive { drop_archive(db, id)?; }
    Ok(())
}
