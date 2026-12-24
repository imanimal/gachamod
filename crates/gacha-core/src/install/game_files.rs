//! Files that replace the game's own (a song in StarRail_Data): they go in the game's folder, only when the player says so,
//! with a backup.

use super::*;

/// Where the archive's files go in the game's folder: a folder in it named like one of the game's own ("StarRail_Data")
/// with game files inside. Returns the folder around it in the archive and the game's folder.
pub(super) fn game_folder_in(db: &crate::db::Shared, game: &str, staging: &Path) -> Option<(PathBuf, PathBuf)> {
    let to = { let d = lock(db).ok()?; crate::games::game_dir(&d, game).ok()? };
    let own: Vec<String> = entries(&to).into_iter().filter(|p| p.is_dir()).map(|p| name_of(&p).to_lowercase()).collect();
    let from = walkdir::WalkDir::new(staging).max_depth(4).into_iter().flatten()
        .filter(|e| e.depth() > 0 && e.file_type().is_dir() && own.contains(&name_of(e.path()).to_lowercase()))
        .find(|e| all_files(e.path()).iter().any(|f| kind::is_game_file(f)))?
        .path().parent()?.to_path_buf();
    Some((from, to))
}

/// Copy a kept download's files into the game's folder (the button on its Downloads row). Files there that would change
/// are backed up first. Returns the line that says so and the backup, for Undo.
pub fn put_in_game(db: &crate::db::Shared, data_dir: &Path, game: &str, archive: &Path, name: &str) -> Result<(String, String)> {
    let staging = stage_any(data_dir, archive)?;
    let done = put(db, game, &staging, name);
    let _ = remove_scratch(&staging_root(data_dir), &staging);
    done
}

fn put(db: &crate::db::Shared, game: &str, staging: &Path, name: &str) -> Result<(String, String)> {
    let (from, to) = game_folder_in(db, game, staging)
        .ok_or_else(|| Error::Invalid("gachamod can't find the game's folder these files go in. The mod's page says where they go".into()))?;
    let own: Vec<String> = entries(&to).into_iter().filter(|p| p.is_dir()).map(|p| name_of(&p).to_lowercase()).collect();
    let plan: Vec<(String, PathBuf)> = all_files(&from).into_iter().map(|f| (rel_key(&from, &f), f))
        .filter(|(r, _)| r.split_once('/').is_some_and(|(top, _)| own.contains(&top.to_lowercase()))).collect();
    let rels: Vec<String> = plan.iter().map(|(r, _)| r.clone()).collect();
    let backup = { let d = lock(db)?; crate::backups::take(&d, game, "gamefiles", &to, &rels, &format!("Put {name} in the game's folder"))? };
    let id = backup.id.clone();
    copy_all(db, &to, &plan, backup)?;
    let n = plan.len();
    Ok((if n == 1 { "Put 1 file in the game's folder. Restart the game to load it".into() } else { format!("Put {n} files in the game's folder. Restart the game to load them") }, id))
}
