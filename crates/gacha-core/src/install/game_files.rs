//! Files that replace the game's own (a voice file, cursors): where they go in the game's folder, and that no program is among them.

use super::*;

/// A program among the files: by its name, or by how every Windows program begins. In the game's folder the game would run it.
pub(super) fn program_in(staging: &Path) -> Option<String> {
    const RUNS: &[&str] = &["dll", "asi", "exe", "com", "scr", "sys", "ocx", "cpl", "drv", "msi", "bat", "cmd", "ps1", "vbs", "js", "wsf", "hta", "lua", "luac", "py", "pyw", "jar", "ahk", "reg", "lnk"];
    let begins = |f: &Path| { use std::io::Read; let mut b = [0u8; 2]; fs::File::open(f).and_then(|mut h| h.read_exact(&mut b)).is_ok() && &b == b"MZ" };
    all_files(staging).iter().find(|f| RUNS.contains(&ext_of(f).as_str()) || begins(f)).map(|f| name_of(f))
}
pub(super) fn has_program(name: &str) -> String {
    format!("{name} is a program that would run inside the game, so gachamod doesn't put these files in the game's folder. The mod's page says how to install it")
}

/// The folder in the archive that is laid out like the game's: one in it is named like one of the game's own ("StarRail_Data"),
/// with game files inside.
pub(super) fn like_the_games(root: &Path, staging: &Path) -> Option<PathBuf> {
    let own: Vec<String> = entries(root).into_iter().filter(|p| p.is_dir()).map(|p| name_of(&p).to_lowercase()).collect();
    Some(walkdir::WalkDir::new(staging).max_depth(4).into_iter().flatten()
        .filter(|e| e.depth() > 0 && e.file_type().is_dir() && own.contains(&name_of(e.path()).to_lowercase()))
        .find(|e| all_files(e.path()).iter().any(|f| kind::is_game_file(f)))?
        .path().parent()?.to_path_buf())
}
