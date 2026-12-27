//! Starting over (Settings > About and updates > Reset gachamod). gachamod can't move its database while it has it open, so the
//! button leaves a note and restarts, and the next start does the work before anything opens. Nothing the user made
//! is deleted: the database, the trash and anything unknown move to `backups/before-reset-<time>/`. Only what
//! gachamod can get again goes: downloads, unpacked files, caches, downloaded fixers and the GameBanana sign-in.
//! Mods folders stay where they are, also the ones gachamod keeps in here itself (paks.rs `make_home`). Owner: SYSTEM.
use crate::error::Result;
use std::path::{Path, PathBuf};

const NOTE: &str = "reset-pending";
const DATABASE: &str = "gachamod.sqlite";
/// Stays where it is: the log (to report a problem), the backups, and ReShade's folder, which XXMI's own list may name.
const STAY: [&str; 4] = ["logs", "backups", "graphics", NOTE];
/// Deleted: downloads, unpacked files, caches and sign-ins, which gachamod makes or gets again.
const GO: [&str; 13] = ["downloads", "staging", "cache", "icons", "xxmi-setup", "fixers", "anomaly", "programs", "gb-login", "gb-session.bin", "gb-accounts", "look.json", "devhook-out.txt"];

/// Take what gachamod put into the games out again: after the reset nobody would know it's there. Not while one of them runs.
pub fn leave_games(db: &crate::db::Shared) -> Result<()> {
    let close = |name: &str| crate::error::Error::Invalid(format!("Close {name} first, then reset gachamod"));
    if let Some(g) = crate::games::all().iter().find(|g| g.paks() && crate::launch::running(g.id)) { return Err(close(g.name)); }
    if crate::paks::leave_games(db)? + crate::placed::leave_games(db)? + crate::reshade::leave_games(db)? > 0 { return Err(close("the game")); }
    Ok(())
}

/// Disconnect one game that loads its mods by itself: everything gachamod put into it goes out, and gachamod forgets where it is. The mods
/// stay in the library.
pub fn disconnect(db: &crate::db::Shared, game: &str) -> Result<()> {
    let g = crate::games::def(game).filter(|g| g.paks()).ok_or_else(|| crate::error::Error::Invalid("This game's mod loader is taken out with Uninstall mod loader".into()))?;
    let close = || crate::error::Error::Invalid(format!("Close {} first, then disconnect it", g.name));
    if crate::launch::running(game) { return Err(close()); }
    for what in ["reshade", "optiscaler"] {
        let on = db.lock().is_ok_and(|d| d.setting(&format!("{game}.{what}")).ok().flatten().as_deref() == Some("1"));
        if on { crate::reshade::set(db, game, what, false)?; }
    }
    if crate::paks::leave_game(db, game)? > 0 { return Err(close()); }
    let d = db.lock().map_err(|_| crate::error::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
    crate::logs::info(format!("Disconnected {game}"));
    crate::games::forget_game(&d, game)
}

/// Ask for a reset at the next start.
pub fn request(data_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(data_dir.join(NOTE), crate::db::now().to_string())?;
    Ok(())
}

/// At start, before the database opens: when a reset was asked for, do it. Returns the folder the old data went to.
pub fn finish(data_dir: &Path) -> Result<Option<PathBuf>> {
    if !data_dir.join(NOTE).is_file() { return Ok(None); }
    // the note goes first: a reset that can't finish must not start again next time, over what the player set up meanwhile
    std::fs::remove_file(data_dir.join(NOTE))?;
    let stamp = chrono::Local::now().format("%Y-%m-%d %H%M%S").to_string();
    let keep = data_dir.join("backups").join(format!("before-reset-{stamp}"));
    std::fs::create_dir_all(&keep)?;
    // only a folder that holds gachamod's database deletes what gachamod can get again: in any other (GACHAMOD_DATA
    // set to a folder with other things in it) a "downloads" or "cache" may be someone else's, so it moves too
    let ours = data_dir.join(DATABASE).is_file();
    // the database before anything else: without it moved nothing starts over, and then nothing else may be gone either
    if ours { aside(&data_dir.join(DATABASE), &keep.join(DATABASE))?; }
    for e in std::fs::read_dir(data_dir)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let p = e.path();
        if STAY.iter().any(|s| s.eq_ignore_ascii_case(&name)) || crate::games::all().iter().any(|g| g.paks() && g.name.eq_ignore_ascii_case(&name)) { continue; }
        if ours && GO.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            continue;
        }
        // the database, the trash, saved originals and anything newer than this list
        if let Err(e) = aside(&p, &keep.join(&name)) { crate::logs::warn(format!("The reset left {name} where it was: {e}")); }
    }
    Ok(Some(keep))
}
/// Move it, waiting a moment for a virus scanner that holds it.
fn aside(from: &Path, to: &Path) -> std::io::Result<()> {
    for _ in 0..8 { if std::fs::rename(from, to).is_ok() { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(150)); }
    std::fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_keeps_what_the_user_made_and_drops_the_rest() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::write(p.join("gachamod.sqlite"), "db").unwrap();
        std::fs::create_dir_all(p.join("trash").join("Ellen")).unwrap();
        std::fs::create_dir_all(p.join("downloads").join("zzz")).unwrap();
        std::fs::create_dir_all(p.join("logs")).unwrap();
        std::fs::create_dir_all(p.join("backups").join("123-0")).unwrap();
        // nothing happens without the note
        assert_eq!(finish(p).unwrap(), None);
        assert!(p.join("gachamod.sqlite").is_file());
        request(p).unwrap();
        let keep = finish(p).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(keep.join("gachamod.sqlite")).unwrap(), "db");
        assert!(keep.join("trash").join("Ellen").is_dir());
        assert!(!p.join("gachamod.sqlite").exists() && !p.join("trash").exists() && !p.join("downloads").exists());
        assert!(p.join("logs").is_dir() && p.join("backups").join("123-0").is_dir());
        assert!(!p.join(NOTE).exists());
    }

    #[test]
    fn mods_kept_in_the_data_folder_stay() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::write(p.join("gachamod.sqlite"), "db").unwrap();
        for g in crate::games::all().iter().filter(|g| g.paks()) {
            let skin = p.join(g.name).join("Mods").join("Skin");
            std::fs::create_dir_all(&skin).unwrap();
            std::fs::write(skin.join("a.pak"), "pak").unwrap();
        }
        request(p).unwrap();
        finish(p).unwrap().unwrap();
        for g in ["Silver Palace", "Neverness to Everness"] { assert!(p.join(g).join("Mods").join("Skin").join("a.pak").is_file(), "{g}"); }
        assert!(!p.join("gachamod.sqlite").exists());
    }

    /// Windows doesn't move what a program holds open.
    #[cfg(windows)]
    #[test]
    fn a_reset_that_cant_finish_doesnt_come_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let held = |p: &Path| std::fs::OpenOptions::new().read(true).share_mode(1).open(p).unwrap();
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::create_dir_all(p.join("trash")).unwrap();
        for f in ["gachamod.sqlite", "gachamod.sqlite-wal", "trash/a.ini"] { std::fs::write(p.join(f), "x").unwrap(); }
        // the database is held: nothing moves
        request(p).unwrap();
        let h = held(&p.join("gachamod.sqlite"));
        assert!(finish(p).is_err());
        assert!(p.join("gachamod.sqlite").is_file() && p.join("trash").join("a.ini").is_file() && p.join("gachamod.sqlite-wal").is_file());
        drop(h);
        assert_eq!(finish(p).unwrap(), None, "the next start is an ordinary one");
        // something else is held: the rest starts over, once
        request(p).unwrap();
        let h = held(&p.join("trash").join("a.ini"));
        assert!(finish(p).unwrap().is_some());
        assert!(!p.join("gachamod.sqlite").exists() && p.join("trash").join("a.ini").is_file());
        std::fs::write(p.join("gachamod.sqlite"), "new").unwrap();
        drop(h);
        assert_eq!(finish(p).unwrap(), None);
        assert_eq!(std::fs::read_to_string(p.join("gachamod.sqlite")).unwrap(), "new");
    }

    #[test]
    fn a_reset_in_a_folder_without_gachamods_database_deletes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::create_dir_all(p.join("downloads")).unwrap();
        std::fs::write(p.join("downloads").join("mine.zip"), "zip").unwrap();
        request(p).unwrap();
        let keep = finish(p).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(keep.join("downloads").join("mine.zip")).unwrap(), "zip");
    }
}
