//! Settings › Storage: measuring disk space and the cleanups it offers (gacha-core storage.rs). Owner: SYSTEM area.
use crate::pace::Teller;
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::model::ModChange;
use gacha_core::storage::{self, cleanup, Options, Report};
use gacha_core::{Error, Result};
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[track_caller]
fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

/// `full` false reads only the library (instant); true walks every folder and compares copies, sending
/// `storage-progress` for each step. `storage_cancel` stops it with what it has.
#[tauri::command]
pub async fn storage_measure(app: AppHandle, st: State<'_, AppState>, full: bool) -> Result<Report> {
    let db = st.db.clone();
    let data = st.data_dir.clone();
    let to = Teller::new(&app, storage::PROGRESS_EVENT);
    blocking(move || storage::measure(&db, &data, &Options { full, outside: full }, &|s| to.tell(&format!("{} {:?}", s.step, s.game), s.done == s.total, s))).await
}

#[tauri::command]
pub async fn storage_cancel() -> Result<()> {
    storage::cancel();
    Ok(())
}

/// Send copies of a mod to the trash (kept at least 10 minutes, so Undo works with "trash.days" at 0).
#[tauri::command]
pub async fn storage_remove_copies(st: State<'_, AppState>, game: String, ids: Vec<String>) -> Result<ModChange> {
    let db = st.db.clone();
    let data = st.data_dir.clone();
    blocking_job("storage_remove_copies", move || storage::remove_copies(&*lock(&db)?, &data, &game, &ids)).await
}

/// Move kept archives to the Recycle Bin, leaving the ones a download in the queue still uses.
#[tauri::command]
pub async fn storage_recycle_archives(st: State<'_, AppState>, game: Option<String>) -> Result<u64> {
    let data = st.data_dir.clone();
    let busy: Vec<PathBuf> = {
        let q = st.queue.lock().map_err(|_| Error::Invalid("The download list stopped responding. Restart gachamod".into()))?;
        q.items.iter().filter(|i| !i.state.finished()).flat_map(|i| {
            let (dir, name) = crate::runner::download_target(&data, i);
            [Some(dir.join(name)), i.archive.as_ref().map(PathBuf::from)]
        }).flatten().collect()
    };
    blocking_job("storage_recycle_archives", move || storage::recycle_archives(&data, game.as_deref(), &busy)).await
}

/// Delete something gachamod can make again, or a copy that has no use (gacha-core storage.rs `clear` names the
/// kinds). Unpacked downloads stay while any download is still in the queue. Returns the bytes freed.
#[tauri::command]
pub async fn storage_clear(st: State<'_, AppState>, kind: String, game: Option<String>) -> Result<u64> {
    let db = st.db.clone();
    let data = st.data_dir.clone();
    // measuring the window's cache doesn't need the database, so it isn't held meanwhile
    if kind == "webview-trim" {
        return blocking(move || { let limit = storage::window_cache_limit(&*lock(&db)?); storage::queue_window_cache_trim(limit, &data) }).await;
    }
    let busy = if kind == "staging" {
        let q = st.queue.lock().map_err(|_| Error::Invalid("The download list stopped responding. Restart gachamod".into()))?;
        q.items.iter().any(|i| !i.state.finished())
    } else { false };
    blocking_job("storage_clear", move || storage::clear(&*lock(&db)?, &data, &kind, game.as_deref(), busy)).await
}

/// "Clear unused mods after": read it, or with `days` change it (0 for Never). `allowed` says whether the daily run
/// may move mods without asking (the person said yes to the first list).
#[tauri::command]
pub async fn storage_unused(st: State<'_, AppState>, days: Option<i64>, allowed: Option<bool>) -> Result<cleanup::Unused> {
    let db = st.db.clone();
    blocking(move || {
        let d = lock(&db)?;
        match days { Some(n) => cleanup::set_unused(&d, n, allowed), None => Ok(cleanup::unused(&d)) }
    }).await
}

/// Mods cleanup's list: mods not turned on in `days` days (none with 0), copies, older versions and broken mods. Notes
/// which mods are on first, then reads the inis on a second connection, so toggles don't wait for it.
#[tauri::command]
pub async fn storage_cleanup_list(st: State<'_, AppState>, days: i64, game: Option<String>) -> Result<Vec<cleanup::Candidate>> {
    let db = st.db.clone();
    blocking_job("storage_cleanup_list", move || {
        let reader = {
            let d = lock(&db)?;
            for g in gacha_core::games::GAMES {
                if game.as_deref().is_some_and(|x| x != g.id) { continue; }
                if let Ok(mods) = gacha_core::library::list(&d, g.id) { cleanup::note_loaded(&d, g.id, &mods); }
            }
            d.reader().ok()
        };
        match reader {
            Some(r) => cleanup::candidates(&r, game.as_deref(), days, true),
            None => cleanup::candidates(&*lock(&db)?, game.as_deref(), days, true),
        }
    }).await
}

/// The daily "Clear unused mods after" run, which the window asks for once after it starts. It does nothing when the
/// setting is Never or it already ran today.
#[tauri::command]
pub async fn storage_cleanup_auto(st: State<'_, AppState>) -> Result<cleanup::AutoRun> {
    let db = st.db.clone();
    let data = st.data_dir.clone();
    blocking_job("storage_cleanup_auto", move || cleanup::auto_run(&*lock(&db)?, &data)).await
}
