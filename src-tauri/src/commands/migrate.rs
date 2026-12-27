//! Moving from other mod managers (gacha-core migrate.rs). Owner: MODTOOLS area.
use crate::runner::{emit_snapshot, lk, persist};
use crate::state::{blocking_job, AppState};
use gacha_core::migrate::{self, MigrateOptions, MigrateResult, MigrateUndo, OtherManager};
use gacha_core::queue::QueueRequest;
use gacha_core::Result;
use tauri::State;

/// What queueing an import's downloads did: how many went in, and notes for mods GameBanana didn't have.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queued { pub queued: u32, pub notes: Vec<String> }

/// The downloads an import offered (`MigrateResult::downloads`), after the player said yes: each mod's file is
/// picked on GameBanana and queued, and installs into the profiles that list it.
#[tauri::command]
pub async fn migrate_download(app: tauri::AppHandle, st: State<'_, AppState>, downloads: Vec<QueueRequest>) -> Result<Queued> {
    let mut reqs = downloads;
    let notes = gacha_core::pack::resolve(&st.http, &mut reqs).await;
    let items: Vec<_> = { let mut q = lk(&st.queue); reqs.into_iter().filter(|r| !gacha_core::blocked::is(r)).map(|req| q.add(req)).collect() };
    for i in &items { persist(&st.db, i); }
    if !items.is_empty() {
        st.pump.notify_one();
        emit_snapshot(&app);
    }
    Ok(Queued { queued: items.len() as u32, notes })
}

/// Other managers that left mods, presets or details for the game. `picked`: a folder or file the user chose
/// (SkinSelectImpact's folder, Fairy's Secret Folder's backup).
#[tauri::command]
pub async fn migrate_detect(st: State<'_, AppState>, game: String, picked: Option<String>) -> Result<Vec<OtherManager>> {
    let db = st.db.clone();
    blocking_job("migrate_detect", move || migrate::detect(&db, &game, picked.as_deref())).await
}

#[tauri::command]
pub async fn migrate_import(st: State<'_, AppState>, game: String, manager: String, options: MigrateOptions) -> Result<MigrateResult> {
    let db = st.db.clone();
    blocking_job("migrate_import", move || migrate::import(&db, &game, &manager, &options)).await
}

#[tauri::command]
pub async fn migrate_undo(st: State<'_, AppState>, undo: MigrateUndo) -> Result<Vec<String>> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    blocking_job("migrate_undo", move || migrate::undo(&db, &data, &undo)).await
}
