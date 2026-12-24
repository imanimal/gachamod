//! Download queue and local install commands. Owner: ONLINE area. The runner is in ../runner.rs.
//! Each command changes the queue, saves the item, wakes the runner and emits the new snapshot. The snapshot only
//! goes out as the event: commands don't return it again.
use crate::runner::{discard_files, discard_unpacked, emit_snapshot, keep_archives, lk, persist, persist_all, remove_staging_later, shares_file};
use crate::state::AppState;
use gacha_core::install::{InstallMeta, InstallOutcome};
use gacha_core::queue::{self, ItemState, Queue, QueueItem, QueueRequest, QueueSnapshot};
use gacha_core::{Error, Result};
use tauri::State;

fn done(app: &tauri::AppHandle, st: &AppState) {
    st.pump.notify_one();
    emit_snapshot(app);
}

#[tauri::command(async)]
pub fn queue_get(st: State<'_, AppState>) -> QueueSnapshot { lk(&st.queue).snapshot() }

/// Queue a download. Returns its row (the one already queued when the same file is waiting or running).
#[tauri::command]
pub async fn queue_add(app: tauri::AppHandle, st: State<'_, AppState>, req: QueueRequest) -> Result<QueueItem> {
    if gacha_core::games::def(&req.game).is_none() { return Err(Error::Invalid("Pick a game first".into())); }
    if req.file_id == 0 && req.url.trim().is_empty() && req.local_path.is_none() {
        return Err(Error::Invalid("That file has no download link".into()));
    }
    let item = lk(&st.queue).add(req);
    persist(&st.db, &item);
    done(&app, &st);
    Ok(item)
}

#[tauri::command]
pub async fn queue_cancel(app: tauri::AppHandle, st: State<'_, AppState>, id: u64) -> Result<()> {
    let keep = keep_archives(&st.db);
    let (item, staging) = {
        let mut q = lk(&st.queue);
        let item = q.require(id)?;
        match item.state {
            ItemState::Installing => return Err(Error::Invalid("It's being installed right now and will be done in a moment".into())),
            ItemState::Downloading { .. } => { lk(&st.cancel).insert(id); }
            ItemState::Waiting | ItemState::NeedsChoice { .. } => {}
            _ => return Ok(()),
        }
        let was_downloading = matches!(item.state, ItemState::Downloading { .. });
        let mut before = item.clone();
        // the unpacked files go once the lock is free: only single files are deleted here
        let staging = before.staging.take();
        item.state = ItemState::Cancelled;
        item.finished_at = Some(gacha_core::db::now());
        item.staging = None;
        item.choose.clear();
        // the .part stays either way, so Retry resumes (the download task leaves it too)
        if !was_downloading { discard_unpacked(&st.data_dir, &before, keep); }
        if !keep && item.req.local_path.is_none() { item.archive = None; }
        (item.clone(), if was_downloading { None } else { staging })
    };
    remove_staging_later(&st.data_dir, staging);
    persist(&st.db, &item);
    done(&app, &st);
    Ok(())
}

#[tauri::command]
pub async fn queue_retry(app: tauri::AppHandle, st: State<'_, AppState>, id: u64) -> Result<()> {
    let item = {
        let mut q = lk(&st.queue);
        let item = q.require(id)?;
        // a finished one that had nothing for Mods tries again too: the mod its files go into may be there now
        if !matches!(item.state, ItemState::Failed { .. } | ItemState::Cancelled) && item.elsewhere.is_none() { return Ok(()); }
        item.state = ItemState::Waiting;
        item.finished_at = None;
        item.elsewhere = None;
        item.next = None;
        item.clone()
    };
    persist(&st.db, &item);
    done(&app, &st);
    Ok(())
}

/// Retry every failed or cancelled row of `ids` at once: one save and one snapshot. Others are left as they are.
#[tauri::command]
pub async fn queue_retry_many(app: tauri::AppHandle, st: State<'_, AppState>, ids: Vec<u64>) -> Result<()> {
    let items: Vec<QueueItem> = {
        let mut q = lk(&st.queue);
        ids.into_iter().filter_map(|id| {
            let item = q.get_mut(id)?;
            if !matches!(item.state, ItemState::Failed { .. } | ItemState::Cancelled) { return None; }
            item.state = ItemState::Waiting;
            item.finished_at = None;
            Some(item.clone())
        }).collect()
    };
    if items.is_empty() { return Ok(()); }
    persist_all(&st.db, &items);
    done(&app, &st);
    Ok(())
}

/// Take a row out of the queue, deleting what it left on disk unless another unfinished row downloads the same file.
/// Returns its unpacked files, to delete once the lock is free. Rows go one at a time, so of two rows sharing a file,
/// the second sees the first gone and deletes the file.
fn take_row(st: &AppState, q: &mut Queue, id: u64, keep: bool) -> Result<Option<String>> {
    let item = q.require(id)?.clone();
    let mut staging = None;
    match item.state {
        ItemState::Installing => return Err(Error::Invalid("It's being installed right now. Remove it once it's done".into())),
        ItemState::Downloading { .. } => { lk(&st.cancel).insert(id); }
        ItemState::Waiting | ItemState::NeedsChoice { .. } => {
            staging = item.staging.clone();
            // another row downloading the same file still needs it
            if !shares_file(q, &st.data_dir, &item) { discard_files(&st.data_dir, &QueueItem { staging: None, ..item.clone() }, keep); }
        }
        // a failed or cancelled item keeps its archive and .part for Retry: once the row is gone nothing else would
        // clean them
        ItemState::Failed { .. } | ItemState::Cancelled if !shares_file(q, &st.data_dir, &item) => discard_files(&st.data_dir, &item, keep),
        _ => {}
    }
    q.remove(id);
    Ok(staging)
}

#[tauri::command]
pub async fn queue_remove(app: tauri::AppHandle, st: State<'_, AppState>, id: u64) -> Result<()> {
    let keep = keep_archives(&st.db);
    let staging = take_row(&st, &mut lk(&st.queue), id, keep)?;
    remove_staging_later(&st.data_dir, staging);
    let _ = queue::delete_item(&st.db.lock().unwrap_or_else(|e| e.into_inner()), id);
    done(&app, &st);
    Ok(())
}

/// What `queue_remove_many` left: rows being installed right now stay.
#[derive(serde::Serialize)]
pub struct Removed { skipped: u32 }

/// Remove many rows at once (Clear finished): one lock, one transaction and one snapshot. A row being installed is
/// skipped and counted; rows already gone are ignored.
#[tauri::command]
pub async fn queue_remove_many(app: tauri::AppHandle, st: State<'_, AppState>, ids: Vec<u64>) -> Result<Removed> {
    let keep = keep_archives(&st.db);
    let (mut gone, mut staging, mut skipped) = (Vec::new(), Vec::new(), 0);
    {
        let mut q = lk(&st.queue);
        for id in ids {
            if q.get(id).is_none() { continue; }
            match take_row(&st, &mut q, id, keep) {
                Ok(s) => { gone.push(id); staging.push(s); }
                Err(_) => skipped += 1,
            }
        }
    }
    for s in staging { remove_staging_later(&st.data_dir, s); }
    if !gone.is_empty() {
        let _ = queue::delete_items(&st.db.lock().unwrap_or_else(|e| e.into_inner()), &gone);
        done(&app, &st);
    }
    Ok(Removed { skipped })
}

/// Answer a NeedsChoice item with the candidate keys to install (empty cancels it).
#[tauri::command]
pub async fn queue_choose(app: tauri::AppHandle, st: State<'_, AppState>, id: u64, keys: Vec<String>) -> Result<()> {
    if keys.is_empty() { return queue_cancel(app, st, id).await; }
    let item = {
        let mut q = lk(&st.queue);
        let item = q.require(id)?;
        if !matches!(item.state, ItemState::NeedsChoice { .. }) {
            return Err(Error::Invalid("That download isn't waiting for a choice anymore".into()));
        }
        item.choose = keys;
        item.state = ItemState::Waiting;
        item.clone()
    };
    persist(&st.db, &item);
    done(&app, &st);
    Ok(())
}

/// The button on a download whose files go in the game's own folder: put them there, with a backup. Returns the line that
/// says so and the backup's id, for Undo.
#[tauri::command]
pub async fn queue_put(app: tauri::AppHandle, st: State<'_, AppState>, id: u64) -> Result<(String, String)> {
    let item = lk(&st.queue).require(id)?.clone();
    let file = item.archive.clone().or_else(|| item.req.local_path.clone()).ok_or_else(|| Error::Invalid("The downloaded file is gone. Press Retry to download it again".into()))?;
    let (db, data, game, name) = (st.db.clone(), st.data_dir.clone(), item.req.game.clone(), item.name());
    let put = tauri::async_runtime::spawn_blocking(move || gacha_core::install::put_in_game(&db, &data, &game, std::path::Path::new(&file), &name)).await
        .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))?;
    let row = {
        let mut q = lk(&st.queue);
        let i = q.require(id)?;
        i.elsewhere = Some(put.0.clone());
        i.next = None;
        i.clone()
    };
    persist(&st.db, &row);
    done(&app, &st);
    Ok(put)
}

/// Fixes that were installed as mods of their own, with the mod each belongs in (install/addon.rs).
#[tauri::command]
pub async fn fixes_loose(st: State<'_, AppState>, game: String) -> Result<Vec<gacha_core::install::LooseFix>> {
    let db = st.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mods = { let d = db.lock().unwrap_or_else(|e| e.into_inner()); gacha_core::library::list(&d, &game)? };
        Ok(gacha_core::install::loose_fixes(&mods))
    }).await.unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))
}

/// Put one of them into its mod and its own folder in the trash, with what Undo needs to bring both back.
#[tauri::command]
pub async fn fix_move_in(app: tauri::AppHandle, st: State<'_, AppState>, game: String, id: String, into: String) -> Result<gacha_core::install::MovedIn> {
    let (db, data) = (st.db.clone(), st.data_dir.clone());
    let g = game.clone();
    let done = tauri::async_runtime::spawn_blocking(move || gacha_core::install::move_in(&db, &data, &g, &id, &into)).await
        .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))?;
    let _ = tauri::Emitter::emit(&app, gacha_core::model::events::LIBRARY_CHANGED, serde_json::json!({ "game": game }));
    Ok(done)
}

/// Install archives or folders from disk (drag and drop, or a file picker). Each path becomes a queue item without a
/// download step, so it gets the same progress, variant picker and toasts. Folders are copied, never moved.
/// `choose` (candidate keys) applies when there is one path. Returns right away; results arrive as queue events.
#[tauri::command]
pub async fn install_local(app: tauri::AppHandle, st: State<'_, AppState>, game: String, paths: Vec<String>, choose: Vec<String>) -> Result<InstallOutcome> {
    if gacha_core::games::def(&game).is_none() { return Err(Error::Invalid("Pick a game first".into())); }
    let paths: Vec<String> = paths.into_iter().filter(|p| !p.trim().is_empty()).collect();
    if paths.is_empty() { return Err(Error::Invalid("Nothing to install".into())); }
    let one = paths.len() == 1;
    // what was queued, by name, and what wasn't there: the rest still installs
    let (mut added, mut missing): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for p in &paths {
        let path = std::path::Path::new(p);
        if !path.exists() { missing.push(format!("\"{p}\" isn't there anymore")); continue; }
        let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = if path.is_dir() { file_name.clone() } else { path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
        added.push(name.clone());
        let req = QueueRequest {
            game: game.clone(), file_name, local_path: Some(p.clone()),
            size: std::fs::metadata(path).map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0),
            meta: InstallMeta { name: Some(name), ..Default::default() }, ..Default::default()
        };
        let item = {
            let mut q = lk(&st.queue);
            let mut item = q.add(req);
            if one && !choose.is_empty() {
                if let Some(i) = q.get_mut(item.id) { i.choose = choose.clone(); item = i.clone(); }
            }
            item
        };
        persist(&st.db, &item);
    }
    // a dropped file or folder can hold any number of mods, so the note names what was dropped rather than counting
    let Some(first) = added.first() else { return Err(Error::Invalid(missing.swap_remove(0))) };
    done(&app, &st);
    let note = if added.len() == 1 { format!("Installing {first}") } else { format!("Installing {first} and {} more", added.len() - 1) };
    Ok(InstallOutcome { notes: std::iter::once(note).chain(missing).collect(), ..Default::default() })
}
