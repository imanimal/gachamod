//! Local SQLite store, one file (`gachamod.sqlite`) in the app's data folder.
//!
//! The base tables (settings, cache) live here. Each area owns its own tables as an idempotent `SCHEMA` constant
//! (`CREATE TABLE IF NOT EXISTS ...`) in its module, applied by `Db::open`. That keeps areas from editing one shared
//! migration list. To change a released table, add an `ALTER TABLE` guarded by `Db::has_column` in that module's
//! `migrate` function instead of editing its `SCHEMA`.

use crate::error::{Error, Result};
use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use std::path::{Path, PathBuf};

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Error::Invalid("That's no longer there. It may have just been removed".into()),
            e => Error::Db(e.to_string()),
        }
    }
}

const BASE: &str = "
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS cache (key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched_at INTEGER NOT NULL);
";

pub struct Db { pub conn: Connection }

/// The database as the app shares it. Long file work (scans, installs, packs) takes this and locks only for the
/// moments it reads or writes rows, so the UI never waits on a big copy.
pub type Shared = std::sync::Arc<std::sync::Mutex<Db>>;
/// The locked database, as `Shared::lock` gives it.
pub type Guard<'a> = std::sync::MutexGuard<'a, Db>;

/// The database, or None when something else keeps it for longer than this. For the window's own thread: while that waits, the window is
/// frozen and can't even be closed.
pub fn within(db: &Shared, wait: std::time::Duration) -> Option<Guard<'_>> {
    let t0 = std::time::Instant::now();
    loop {
        match db.try_lock() {
            Ok(d) => return Some(d),
            Err(std::sync::TryLockError::Poisoned(_)) => return None,
            Err(std::sync::TryLockError::WouldBlock) if t0.elapsed() >= wait => return None,
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
}

fn backups(path: &Path) -> PathBuf { path.with_file_name("backups") }

/// The daily copies, the oldest first.
fn copies(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with("gachamod-") && n.ends_with(".sqlite") })).collect();
    all.sort();
    all
}

/// One copy of the database a day, the last five kept, in `backups/` beside it. Only of one that was just found whole
/// (`check`), so a damaged one never pushes the good copies out.
fn backup_daily(conn: &Connection, dir: &Path) {
    let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let target = dir.join(format!("gachamod-{day}.sqlite"));
    if target.exists() || std::fs::create_dir_all(dir).is_err() { return; }
    // copied next to it first: a copy cut short would block the day's copy and push a good one out
    let part = dir.join(format!("gachamod-{day}.sqlite.part"));
    let _ = std::fs::remove_file(&part);
    // SQLite writes the copy: the file alone would miss what is still in gachamod.sqlite-wal
    let done = conn.execute("VACUUM INTO ?1", [part.to_string_lossy()]).is_ok()
        && std::fs::OpenOptions::new().write(true).open(&part).and_then(|f| f.sync_all()).is_ok() && std::fs::rename(&part, &target).is_ok();
    if !done {
        let _ = std::fs::remove_file(&part);
        return;
    }
    let mut old = copies(dir);
    while old.len() > 5 { let _ = std::fs::remove_file(old.remove(0)); }
}

/// Why a database didn't open. Only `Damaged` is about what is in the file: a full drive, a file another program holds or
/// a drive that doesn't answer say nothing about it, and nothing may be put in its place then.
enum Fault { Damaged(String), Other(Error) }

impl From<rusqlite::Error> for Fault {
    fn from(e: rusqlite::Error) -> Self {
        if matches!(e.sqlite_error_code(), Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)) { Fault::Damaged(e.to_string()) } else { Fault::Other(e.into()) }
    }
}

impl From<Fault> for Error {
    fn from(f: Fault) -> Self { match f { Fault::Damaged(why) => Error::Db(why), Fault::Other(e) => e } }
}

/// Every page of the database is read and makes sense, and it holds gachamod's tables when it should (`filled`): a file
/// cut to nothing opens as a new one.
fn check(conn: &Connection, filled: bool) -> Result<(), Fault> {
    let said: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    // a page that couldn't be fetched comes back as a line with SQLite's code: 11 (SQLITE_CORRUPT) is the only damage
    let code = said.rsplit_once("error code=").and_then(|(_, n)| n.trim().parse::<i32>().ok());
    if code.is_some_and(|c| c & 0xff != 11) { return Err(Fault::Other(Error::Db(said))); }
    // damage in the file starts like this. Anything else is a value a table's rules don't allow, and all of it can be read
    if said.starts_with("*** in database") { return Err(Fault::Damaged(said)); }
    if said != "ok" { crate::logs::warn(format!("The database has a value it shouldn't: {said}")); }
    if filled && conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE name = 'settings'", [], |r| r.get::<_, i64>(0))? == 0 {
        return Err(Fault::Damaged("it is empty".into()));
    }
    Ok(())
}

impl Db {
    /// Put it where every job can lock it.
    pub fn shared(self) -> Shared { std::sync::Arc::new(std::sync::Mutex::new(self)) }

    pub fn open(path: &Path) -> Result<Self> { Ok(Self::open_sound(path)?) }

    fn open_sound(path: &Path) -> Result<Self, Fault> {
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir).map_err(|e| Fault::Other(e.into()))?; }
        let (there, dir) = (path.exists(), backups(path));
        let conn = Connection::open(path)?;
        if there {
            match check(&conn, !copies(&dir).is_empty()) {
                Ok(()) => backup_daily(&conn, &dir),
                // a page the drive doesn't give right now may be one nobody needs: the day goes without a copy
                Err(Fault::Other(e)) => crate::logs::warn(format!("Couldn't check the database: {e}")),
                Err(damaged) => return Err(damaged),
            }
        }
        Self::init(conn).map_err(|e| match e { Error::Db(t) if t.contains("malformed") => Fault::Damaged(t), e => Fault::Other(e) })
    }

    /// The app's database at a start. A damaged one goes into `backups` as `damaged-<time>.sqlite` (nothing is deleted) and
    /// the newest daily copy that is whole takes its place, or a new one when there is none: then also what to tell the
    /// player, and where the damaged one is.
    pub fn start(path: &Path) -> Result<(Self, Option<(String, PathBuf)>)> {
        let next = path.with_file_name("gachamod.sqlite.next");
        // a start that was cut short between the two renames below
        if !path.exists() && next.is_file() { std::fs::rename(&next, path)?; }
        let why = match Self::open_sound(path) {
            Ok(db) => return Ok((db, None)),
            Err(Fault::Other(e)) => return Err(e),
            Err(Fault::Damaged(why)) => why,
        };
        let dir = backups(path);
        std::fs::create_dir_all(&dir)?;
        // the copy is written and checked before the damaged one moves, so a full drive changes nothing
        let (mut day, mut unread) = (None, None);
        for c in copies(&dir).iter().rev() {
            let bytes = match crate::xxmi::read_there(c) { Ok(b) => b.unwrap_or_default(), Err(e) => { unread.get_or_insert(e); continue } };
            crate::xxmi::write_atomic(&next, &bytes)?;
            match Connection::open(&next).map_err(Fault::from).and_then(|c| check(&c, true)) {
                Ok(()) => { day = c.file_stem().map(|n| n.to_string_lossy().trim_start_matches("gachamod-").to_string()); break; }
                Err(Fault::Damaged(_)) => {}
                Err(Fault::Other(e)) => { let _ = std::fs::remove_file(&next); return Err(e); }
            }
        }
        if day.is_none() {
            let _ = std::fs::remove_file(&next);
            // the only copy may be a good one that another program holds for a moment
            if let Some(e) = unread { return Err(e.into()); }
        }
        let kept = dir.join(format!("damaged-{}.sqlite", chrono::Local::now().format("%Y-%m-%d %H%M%S-%3f")));
        let at = |p: &Path, end: &str| PathBuf::from(format!("{}{end}", p.display()));
        // -wal and -shm first: left behind, SQLite would read them into the copy
        const PARTS: [&str; 3] = ["-wal", "-shm", ""];
        for (i, end) in PARTS.iter().enumerate() {
            match std::fs::rename(at(path, end), at(&kept, end)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    for end in &PARTS[..i] { let _ = std::fs::rename(at(&kept, end), at(path, end)); }
                    return Err(e.into());
                }
                _ => {}
            }
        }
        if day.is_some() { std::fs::rename(&next, path)?; }
        crate::logs::error(format!("The database was damaged ({why}). It is kept as {}, and gachamod started with {}", kept.display(), day.as_ref().map_or("a new one".into(), |d| format!("the copy from {d}"))));
        let text = match day {
            Some(d) => format!("gachamod's data was damaged, so the copy from {d} is in use. Newer changes to settings and profiles are gone"),
            None => "gachamod's data was damaged and there was no copy, so gachamod starts over. Your mods are still there".into(),
        };
        Ok((Self::open(path)?, Some((text, kept))))
    }

    pub fn memory() -> Result<Self> { Self::init(Connection::open_in_memory()?) }

    /// A second, read-only connection to the same file. Scans that read a few rows and then every mod's files (Problems,
    /// Conflicts) run on it instead of holding the shared lock, so toggles and lists don't wait on them. WAL lets it read
    /// while the main connection writes.
    pub fn reader(&self) -> Result<Db> {
        let path = self.conn.path().filter(|p| !p.is_empty()).ok_or_else(|| Error::Db("the database has no file to read from".into()))?;
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        Ok(Db { conn })
    }

    /// Another connection to the same file that writes too, for a job that reads files or draws for many seconds and
    /// would keep the shared lock all that time. What it read can be old by the time it writes: `changes` says whether
    /// anything else was written since.
    pub fn second(&self) -> Result<Db> {
        let path = self.conn.path().filter(|p| !p.is_empty()).ok_or_else(|| Error::Db("the database has no file to open again".into()))?;
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Db { conn })
    }

    /// A number that is another one after any other connection wrote to the file.
    pub fn changes(&self) -> i64 { self.conn.query_row("PRAGMA data_version", [], |r| r.get(0)).unwrap_or(0) }

    fn init(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(BASE)?;
        let db = Db { conn };
        // every area's own tables (see the module docs above)
        for schema in [crate::library::SCHEMA, crate::profiles::SCHEMA, crate::queue::SCHEMA, crate::games::SCHEMA, crate::fixlog::SCHEMA, crate::votes::SCHEMA] {
            db.conn.execute_batch(schema)?;
        }
        crate::library::migrate(&db)?;
        crate::profiles::migrate(&db)?;
        crate::queue::migrate(&db)?;
        crate::games::migrate(&db)?;
        crate::fixlog::migrate(&db)?;
        Ok(db)
    }

    /// True when `table` has `column` (for guarded `ALTER TABLE` steps in a module's `migrate`).
    pub fn has_column(&self, table: &str, column: &str) -> Result<bool> {
        let mut st = self.conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let names: Vec<String> = st.query_map([], |r| r.get::<_, String>(1))?.collect::<std::result::Result<_, _>>()?;
        Ok(names.iter().any(|n| n == column))
    }

    // ── settings: small string values, keyed like "zzz.launch.args" or "ui.nsfw" ──

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value])?;
        Ok(())
    }
    pub fn clear_setting(&self, key: &str) -> Result<()> {
        self.conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }
    /// A JSON setting, or `None` when missing or unreadable.
    pub fn setting_json<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        Ok(self.setting(key)?.and_then(|s| serde_json::from_str(&s).ok()))
    }
    pub fn set_setting_json<T: serde::Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.set_setting(key, &serde_json::to_string(value)?)
    }

    // ── response cache ──

    pub fn cache_get(&self, key: &str, ttl_secs: i64) -> Result<Option<String>> {
        let now = now();
        Ok(self.conn.query_row("SELECT body FROM cache WHERE key = ?1 AND fetched_at > ?2", params![key, now - ttl_secs], |r| r.get(0)).optional()?)
    }
    pub fn cache_put(&self, key: &str, body: &str) -> Result<()> {
        self.conn.execute("INSERT INTO cache (key, body, fetched_at) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET body = excluded.body, fetched_at = excluded.fetched_at", params![key, body, now()])?;
        Ok(())
    }
    pub fn cache_prune(&self, older_than: i64) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM cache WHERE fetched_at < ?1", [older_than])?)
    }
}

/// Unix seconds.
pub fn now() -> i64 { chrono::Utc::now().timestamp() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opens_and_keeps_settings() {
        let db = Db::memory().unwrap();
        db.set_setting("a", "1").unwrap();
        assert_eq!(db.setting("a").unwrap().as_deref(), Some("1"));
        db.set_setting_json("j", &vec![1, 2]).unwrap();
        assert_eq!(db.setting_json::<Vec<i32>>("j").unwrap(), Some(vec![1, 2]));
    }

    #[test]
    fn the_reader_sees_new_rows_and_cannot_write() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(&d.path().join("gachamod.sqlite")).unwrap();
        let r = db.reader().unwrap();
        db.set_setting("a", "1").unwrap();
        assert_eq!(r.setting("a").unwrap().as_deref(), Some("1"));
        assert!(r.set_setting("b", "2").is_err());
        assert!(Db::memory().unwrap().reader().is_err());
    }

    #[test]
    fn a_second_connection_writes_and_sees_what_the_first_wrote() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(&d.path().join("gachamod.sqlite")).unwrap();
        let two = db.second().unwrap();
        let was = two.changes();
        two.set_setting("mine", "1").unwrap();
        assert_eq!(two.changes(), was, "its own writes don't count");
        assert_eq!(db.setting("mine").unwrap().as_deref(), Some("1"));
        db.set_setting("a", "1").unwrap();
        assert_ne!(two.changes(), was);
        assert_eq!(two.setting("a").unwrap().as_deref(), Some("1"));
    }

    /// A database with one setting, its folder, and copies of it from three days, each with that day's setting.
    fn with_copies() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let (path, dir) = (d.path().join("gachamod.sqlite"), d.path().join("backups"));
        drop(Db::open(&path).unwrap());
        for day in ["2020-01-01", "2020-01-02", "2020-01-03"] {
            let db = Db::open(&path).unwrap();
            db.set_setting("day", day).unwrap();
            for n in 0..400 { db.cache_put(&format!("{day} {n}"), &"x".repeat(900)).unwrap(); }
            drop(db);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::copy(&path, dir.join(format!("gachamod-{day}.sqlite"))).unwrap();
        }
        Db::open(&path).unwrap().set_setting("day", "today").unwrap();
        std::fs::remove_file(today(&dir)).unwrap();
        (d, path, dir)
    }
    fn today(dir: &Path) -> PathBuf { dir.join(format!("gachamod-{}.sqlite", chrono::Utc::now().format("%Y-%m-%d"))) }
    /// What is in a folder: names and contents.
    fn photo(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().is_file()).map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect();
        v.sort();
        v
    }
    /// Zeros over some pages in the middle, as a drive that lost them leaves a file.
    fn damage(file: &Path) {
        let mut b = std::fs::read(file).unwrap();
        let mid = b.len() / 2 / 4096 * 4096;
        b[mid..mid + 5 * 4096].fill(0);
        std::fs::write(file, b).unwrap();
    }

    #[test]
    fn a_damaged_database_goes_back_to_the_newest_whole_copy() {
        for all in [false, true] {
            let (_d, path, dir) = with_copies();
            // the newest copy is a damaged one too, as older versions left them
            damage(&dir.join("gachamod-2020-01-03.sqlite"));
            if all { std::fs::write(&path, vec![7u8; 8192]).unwrap(); } else { damage(&path); }
            let (copies, bad) = (photo(&dir), std::fs::read(&path).unwrap());
            let (db, said) = Db::start(&path).unwrap();
            let (text, kept) = said.unwrap();
            assert!(text.contains("the copy from 2020-01-02"), "{text}");
            assert_eq!(db.setting("day").unwrap().as_deref(), Some("2020-01-02"));
            assert_eq!(std::fs::read(&kept).unwrap(), bad, "the damaged one is kept");
            let now = photo(&dir);
            assert!(copies.iter().all(|c| now.contains(c)), "no copy went");
            db.set_setting("day", "after").unwrap();
            drop(db);
            let (db, said) = Db::start(&path).unwrap();
            assert!(said.is_none());
            assert_eq!(db.setting("day").unwrap().as_deref(), Some("after"));
        }
    }

    #[test]
    fn a_database_cut_to_nothing_isnt_a_new_one() {
        let (_d, path, dir) = with_copies();
        std::fs::write(&path, b"").unwrap();
        let (db, said) = Db::start(&path).unwrap();
        assert!(said.is_some());
        assert_eq!(db.setting("day").unwrap().as_deref(), Some("2020-01-03"));
        drop(db);
        // a first start that was cut short has no copies: nothing to say
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&path, b"").unwrap();
        assert!(Db::start(&path).unwrap().1.is_none());
    }

    #[test]
    fn a_value_against_a_tables_rules_isnt_damage() {
        let (_d, path, dir) = with_copies();
        Connection::open(&path).unwrap().execute_batch("CREATE TABLE t (a); INSERT INTO t VALUES (NULL); PRAGMA writable_schema = ON;
            UPDATE sqlite_master SET sql = 'CREATE TABLE t (a NOT NULL)' WHERE name = 't'; PRAGMA writable_schema = OFF").unwrap();
        let found: String = Connection::open(&path).unwrap().query_row("PRAGMA quick_check(1)", [], |r| r.get(0)).unwrap();
        assert_eq!(found, "NULL value in t.a");
        let (db, said) = Db::start(&path).unwrap();
        assert!(said.is_none());
        assert_eq!(db.setting("day").unwrap().as_deref(), Some("today"));
        assert!(today(&dir).is_file());
    }

    #[test]
    fn without_a_copy_a_damaged_database_is_kept_and_a_new_one_made() {
        let (_d, path, dir) = with_copies();
        std::fs::remove_dir_all(&dir).unwrap();
        damage(&path);
        let bad = std::fs::read(&path).unwrap();
        let (db, said) = Db::start(&path).unwrap();
        let (text, kept) = said.unwrap();
        assert!(text.contains("starts over"), "{text}");
        assert_eq!(std::fs::read(kept).unwrap(), bad);
        assert_eq!(db.setting("day").unwrap(), None);
    }

    #[test]
    fn a_restart_between_the_two_renames_goes_on() {
        let (_d, path, dir) = with_copies();
        std::fs::rename(&path, dir.join("damaged-x.sqlite")).unwrap();
        std::fs::copy(dir.join("gachamod-2020-01-03.sqlite"), path.with_file_name("gachamod.sqlite.next")).unwrap();
        let (db, _) = Db::start(&path).unwrap();
        assert_eq!(db.setting("day").unwrap().as_deref(), Some("2020-01-03"));
        assert!(!path.with_file_name("gachamod.sqlite.next").exists());
    }

    /// The last changes before a crash are in gachamod.sqlite-wal. Read into the copy that takes over, they'd damage it.
    #[test]
    fn a_write_ahead_file_goes_aside_with_the_damaged_one() {
        let (_d, path, dir) = with_copies();
        let crashed = tempfile::tempdir().unwrap();
        let there = crashed.path().join("gachamod.sqlite");
        {
            let db = Db::open(&path).unwrap();
            db.conn.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
            for n in 0..300 { db.set_setting(&format!("late {n}"), &"z".repeat(500)).unwrap(); }
            for end in ["", "-wal"] { std::fs::copy(path.with_file_name(format!("gachamod.sqlite{end}")), there.with_file_name(format!("gachamod.sqlite{end}"))).unwrap(); }
        }
        std::fs::create_dir(backups(&there)).unwrap();
        std::fs::copy(dir.join("gachamod-2020-01-03.sqlite"), backups(&there).join("gachamod-2020-01-03.sqlite")).unwrap();
        std::fs::write(&there, vec![7u8; 8192]).unwrap();
        let (db, said) = Db::start(&there).unwrap();
        assert!(said.is_some());
        assert_eq!((db.setting("day").unwrap().as_deref(), db.setting("late 1").unwrap()), (Some("2020-01-03"), None));
        assert!(check(&db.conn, true).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn a_held_database_or_a_drive_that_takes_nothing_moves_nothing() {
        let (d, path, dir) = with_copies();
        let was = (photo(d.path()), photo(&dir));
        let held = crate::xxmi::hold(&path);
        assert!(Db::start(&path).is_err());
        drop(held);
        assert_eq!((photo(d.path()), photo(&dir)), was);
        // damaged, and the copy can't be written beside it (a full drive, no rights)
        damage(&path);
        std::fs::create_dir(path.with_file_name("gachamod.sqlite.next")).unwrap();
        let was = (photo(d.path()), photo(&dir));
        assert!(Db::start(&path).is_err());
        assert_eq!((photo(d.path()), photo(&dir)), was);
        std::fs::remove_dir(path.with_file_name("gachamod.sqlite.next")).unwrap();
        assert!(Db::start(&path).unwrap().1.is_some());
    }

    #[test]
    fn a_damaged_database_pushes_no_copy_out() {
        let (_d, path, dir) = with_copies();
        for n in 4..=5 { std::fs::copy(dir.join("gachamod-2020-01-03.sqlite"), dir.join(format!("gachamod-2020-01-0{n}.sqlite"))).unwrap(); }
        damage(&path);
        let was = photo(&dir);
        assert!(Db::open(&path).is_err());
        assert_eq!(photo(&dir), was);
    }

    #[test]
    fn the_daily_copy_has_what_is_still_beside_the_file() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("gachamod.sqlite");
        let db = Db::open(&path).unwrap();
        // somebody reads an older state all the while, so SQLite can't bring the changes into the file itself
        let reader = Connection::open(&path).unwrap();
        reader.execute_batch("BEGIN; SELECT COUNT(*) FROM settings").unwrap();
        reader.query_row("SELECT COUNT(*) FROM settings", [], |r| r.get::<_, i64>(0)).unwrap();
        db.set_setting("last", "change").unwrap();
        drop(Db::open(&path).unwrap());
        let copy = today(&d.path().join("backups"));
        let kept: Option<String> = Connection::open(copy).unwrap().query_row("SELECT value FROM settings WHERE key = 'last'", [], |r| r.get(0)).optional().unwrap();
        assert_eq!(kept.as_deref(), Some("change"));
    }

    /// `cargo test --release -p gacha-core speed_of_a_start_with_50_mb -- --ignored --nocapture`
    #[test]
    #[ignore = "run it to measure"]
    fn speed_of_a_start_with_50_mb() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("gachamod.sqlite");
        let db = Db::open(&path).unwrap();
        let tx = db.conn.unchecked_transaction().unwrap();
        for n in 0..3000 { db.set_setting(&format!("s{n}"), &"y".repeat(300)).unwrap(); }
        for n in 0..6000 { db.cache_put(&format!("https://gamebanana.com/apiv11/Mod/{n}"), &format!("{{\"n\":{n},\"text\":\"{}\"}}", "word ".repeat(1600))).unwrap(); }
        tx.commit().unwrap();
        drop(db);
        println!("{:.1} MB", std::fs::metadata(&path).unwrap().len() as f64 / 1e6);
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
        for n in 0..5 {
            let t = std::time::Instant::now();
            let conn = Connection::open(&path).unwrap();
            check(&conn, true).ok().unwrap();
            println!("{n}: checked in {:.1} ms", ms(t));
        }
        let copy = today(&d.path().join("backups"));
        let _ = std::fs::remove_file(&copy);
        for what in ["start with the day's copy", "start", "start"] {
            let t = std::time::Instant::now();
            drop(Db::start(&path).unwrap());
            println!("{what}: {:.1} ms", ms(t));
        }
        let t = std::time::Instant::now();
        std::fs::copy(&path, d.path().join("plain")).unwrap();
        println!("the file copied as before: {:.1} ms", ms(t));
    }

    #[test]
    fn the_daily_copy_keeps_five_and_only_touches_its_own_files() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("gachamod.sqlite");
        drop(Db::open(&path).unwrap());
        let dir = d.path().join("backups");
        std::fs::create_dir_all(&dir).unwrap();
        for n in 1..=6 { std::fs::write(dir.join(format!("gachamod-2020-01-0{n}.sqlite")), "old").unwrap(); }
        std::fs::write(dir.join("gachamod-notes.txt"), "mine").unwrap();
        let today = dir.join(format!("gachamod-{}.sqlite", chrono::Utc::now().format("%Y-%m-%d")));
        let _ = std::fs::remove_file(&today);
        drop(Db::open(&path).unwrap());
        assert!(today.is_file());
        assert!(dir.join("gachamod-notes.txt").is_file());
        let copies = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".sqlite")).count();
        assert_eq!(copies, 5);
        assert!(!std::fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
    }
}
