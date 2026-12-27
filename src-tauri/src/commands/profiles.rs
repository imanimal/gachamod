//! Profile commands. Owner: LIBRARY area.
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::model::{Profile, ProfilePatch};
use gacha_core::profiles::{self, SwitchReport};
use gacha_core::Result;
use tauri::State;

/// The database, or a plain error when an earlier failure left it locked.
#[track_caller]
fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| gacha_core::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

#[tauri::command]
pub async fn profiles_list(st: State<'_, AppState>, game: String) -> Result<Vec<Profile>> {
    let db = st.db.clone();
    blocking(move || profiles::list(&*lock(&db)?, &game)).await
}

/// Put a game's profiles in the order of `ids`; returns the list.
#[tauri::command]
pub async fn profiles_reorder(st: State<'_, AppState>, game: String, ids: Vec<i64>) -> Result<Vec<Profile>> {
    let db = st.db.clone();
    blocking(move || profiles::reorder(&*lock(&db)?, &game, &ids)).await
}

#[tauri::command]
pub async fn profile_create(st: State<'_, AppState>, game: String, name: String, copy_from: Option<i64>) -> Result<Profile> {
    let db = st.db.clone();
    blocking_job("profile_create", move || profiles::create(&*lock(&db)?, &game, &name, copy_from)).await
}

#[tauri::command]
pub async fn profile_update(st: State<'_, AppState>, id: i64, patch: ProfilePatch) -> Result<Profile> {
    let db = st.db.clone();
    blocking(move || profiles::update(&*lock(&db)?, id, &patch)).await
}

/// Deleting the profile in use switches to the next one first; the report says what changed then. `keep`: it can be
/// restored for a while (`profiles_deleted`).
#[tauri::command]
pub async fn profile_delete(st: State<'_, AppState>, id: i64, keep: Option<bool>) -> Result<Option<SwitchReport>> {
    let db = st.db.clone();
    blocking_job("profile_delete", move || {
        let mut r = if keep == Some(true) { profiles::delete_kept(&*lock(&db)?, id)? } else { profiles::delete(&*lock(&db)?, id)? };
        if let Some(r) = r.as_mut() { r.change.notes.extend(gacha_core::devtools::after_change(&db)); }
        Ok(r)
    }).await
}

#[tauri::command]
pub async fn profile_activate(st: State<'_, AppState>, id: i64) -> Result<SwitchReport> {
    let db = st.db.clone();
    blocking_job("profile_activate", move || {
        let mut r = profiles::activate(&*lock(&db)?, id)?;
        // live skins switch in the running game once the database is free, when it's in front
        r.change.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(r)
    }).await
}

#[tauri::command]
pub async fn profile_capture(st: State<'_, AppState>, id: i64) -> Result<Profile> {
    let db = st.db.clone();
    blocking_job("profile_capture", move || profiles::capture(&*lock(&db)?, id)).await
}

/// Library ids of the mods that are on in a profile.
#[tauri::command]
pub async fn profile_members(st: State<'_, AppState>, id: i64) -> Result<Vec<String>> {
    let db = st.db.clone();
    blocking(move || profiles::members(&*lock(&db)?, id)).await
}

/// The libraries that stay on in a profile because mods that switch in game use them.
#[tauri::command]
pub async fn profile_stays_on(st: State<'_, AppState>, id: i64) -> Result<Vec<profiles::StaysOn>> {
    let db = st.db.clone();
    blocking(move || profiles::stays_on(&db, id)).await
}

#[tauri::command]
pub async fn profile_snapshot(st: State<'_, AppState>, id: i64) -> Result<profiles::ProfileSnapshot> {
    let db = st.db.clone();
    blocking(move || profiles::snapshot(&*lock(&db)?, id)).await
}

#[tauri::command]
pub async fn profile_restore(st: State<'_, AppState>, snapshot: profiles::ProfileSnapshot) -> Result<Profile> {
    let db = st.db.clone();
    blocking_job("profile_restore", move || profiles::restore(&*lock(&db)?, &snapshot)).await
}

/// A game's deleted profiles that can still be restored, the last one deleted first.
#[tauri::command]
pub async fn profiles_deleted(st: State<'_, AppState>, game: String) -> Result<Vec<profiles::DeletedProfile>> {
    let db = st.db.clone();
    blocking(move || profiles::deleted(&*lock(&db)?, &game)).await
}

#[tauri::command]
pub async fn profile_restore_deleted(st: State<'_, AppState>, id: i64) -> Result<Profile> {
    let db = st.db.clone();
    blocking_job("profile_restore_deleted", move || profiles::restore_deleted(&*lock(&db)?, id)).await
}

/// Turn mods on or off in a profile without switching to it.
#[tauri::command]
pub async fn profile_set_mods(st: State<'_, AppState>, profile_id: i64, mod_ids: Vec<String>, enabled: bool) -> Result<SwitchReport> {
    let db = st.db.clone();
    blocking_job("profile_set_mods", move || {
        let mut r = profiles::set_mods(&*lock(&db)?, profile_id, &mod_ids, enabled)?;
        r.change.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(r)
    }).await
}

/// A profile's earlier versions, newest first, each with what changed after it.
#[tauri::command]
pub async fn profile_versions(st: State<'_, AppState>, id: i64) -> Result<Vec<profiles::ProfileVersion>> {
    let db = st.db.clone();
    blocking(move || profiles::versions(&*lock(&db)?, id)).await
}

/// Put an earlier version of a profile back (what it replaces becomes another version).
#[tauri::command]
pub async fn profile_restore_version(st: State<'_, AppState>, version_id: i64) -> Result<SwitchReport> {
    let db = st.db.clone();
    blocking_job("profile_restore_version", move || {
        let mut r = profiles::restore_version(&*lock(&db)?, version_id)?;
        r.change.notes.extend(gacha_core::devtools::after_change(&db));
        Ok(r)
    }).await
}
