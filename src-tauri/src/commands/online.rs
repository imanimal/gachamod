//! Download queue and local install commands. Owner: ONLINE area. The runner is in ../runner.rs.
//! Each command changes the queue, saves the item, wakes the runner and emits the new snapshot. The snapshot only
//! goes out as the event: commands don't return it again.
use crate::runner::{discard_files, discard_unpacked, emit_snapshot, pause, keep_archives, lk, persist, persist_all, remove_staging_later, shares_file};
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

/// The archives behind a link to another site (GitHub, GitLab, Codeberg, Hugging Face and links that give a file). None for a site
/// that needs a visit.
#[tauri::command]
pub async fn direct_files(st: State<'_, AppState>, url: String) -> Result<gacha_core::direct::DirectFiles> { gacha_core::direct::files(&st.direct, &url).await }

/// Queue a download. Returns its row (the one already queued when the same file is waiting or running).
#[tauri::command]
pub async fn queue_add(window: tauri::Webview, app: tauri::AppHandle, st: State<'_, AppState>, req: QueueRequest) -> Result<QueueItem> {
    let item = add(app, st, req).await?;
    let mut from = FROM_MENU.lock().unwrap_or_else(|e| e.into_inner());
    from.retain(|id| *id != item.id);
    if window.label() == crate::overlay::LABEL { from.push(item.id); }
    Ok(item)
}

/// Get the library `name` that a mod calls and that isn't here ("Get KatMatcapFX" on its card in Problems). False when no file on GameBanana
/// turned out to be it.
#[tauri::command]
pub async fn library_get(app: tauri::AppHandle, st: State<'_, AppState>, game: String, id: String, name: String) -> Result<bool> {
    let (db, g, i) = (st.db.clone(), game.clone(), id.clone());
    let (m, missing) = tauri::async_runtime::spawn_blocking(move || {
        let m = gacha_core::library::get(&lk(&db), &g, &i)?;
        Ok::<_, Error>((m, gacha_core::ini::missing_libraries_shared(&db, &g, &i)?))
    }).await.map_err(|e| Error::Invalid(e.to_string()))??;
    // it came in since the last check
    let Some(ns) = missing.iter().find(|n| gacha_core::libraries::name(n).eq_ignore_ascii_case(&name)) else { return Ok(true) };
    let w = gacha_core::libraries::Wanted { game: &game, ns, needed_by: &m.name, source: m.source.as_ref(), pressed: true };
    let coming = crate::runner::fetch_library(&st.http, &st.data_dir, &st.db, &st.queue, &w).await;
    if coming { done(&app, &st); }
    Ok(coming)
}

/// Downloads the player started in the menu over the game: its page does what comes after the install (`background::say`).
static FROM_MENU: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());
pub fn from_menu(id: u64) -> bool { FROM_MENU.lock().unwrap_or_else(|e| e.into_inner()).contains(&id) }

pub async fn add(app: tauri::AppHandle, st: State<'_, AppState>, req: QueueRequest) -> Result<QueueItem> {
    if gacha_core::games::def(&req.game).is_none() { return Err(Error::Invalid("Pick a game first".into())); }
    if req.file_id == 0 && req.url.trim().is_empty() && req.local_path.is_none() {
        return Err(Error::Invalid("That file has no download link. Pick another file on the mod's page".into()));
    }
    gacha_core::blocked::refuse(&req)?;
    gacha_core::direct::allow(&req)?;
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
        item.offline = None;
        item.paused = None;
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

/// Stop downloads for now, the running ones and those that wait for their turn. What is here of each stays.
#[tauri::command]
pub async fn queue_pause(app: tauri::AppHandle, st: State<'_, AppState>, ids: Vec<u64>) -> Result<()> {
    let items: Vec<QueueItem> = {
        let mut q = lk(&st.queue);
        ids.into_iter().filter_map(|id| {
            let item = q.get_mut(id)?;
            pause(&st.data_dir, &st.cancel, item).then(|| item.clone())
        }).collect()
    };
    if items.is_empty() { return Ok(()); }
    persist_all(&st.db, &items);
    done(&app, &st);
    Ok(())
}

/// Paused downloads go on from where they stopped.
#[tauri::command]
pub async fn queue_resume(app: tauri::AppHandle, st: State<'_, AppState>, ids: Vec<u64>) -> Result<()> {
    let items: Vec<QueueItem> = {
        let mut q = lk(&st.queue);
        q.ask_now();
        ids.into_iter().filter_map(|id| { let i = q.get_mut(id)?; i.paused.take()?; Some(i.clone()) }).collect()
    };
    if items.is_empty() { return Ok(()); }
    persist_all(&st.db, &items);
    done(&app, &st);
    Ok(())
}

/// How many downloads the last run of gachamod left. Told once, to the window that asks first.
#[tauri::command]
pub fn queue_from_last_time() -> u32 { crate::runner::FROM_LAST_TIME.swap(0, std::sync::atomic::Ordering::SeqCst) }

/// Try a failed or cancelled row again. One that waits for a site that doesn't answer asks that site at once.
#[tauri::command]
pub async fn queue_retry(app: tauri::AppHandle, st: State<'_, AppState>, id: u64) -> Result<()> {
    let waits = { let mut q = lk(&st.queue); let i = q.require(id)?; i.offline.clone().filter(|_| i.state == ItemState::Waiting).map(|site| (site, i.link())) };
    if let Some((site, url)) = waits {
        if !gacha_core::download::answers(if site == "GameBanana" { &st.http } else { &st.direct }, &url).await { return Err(Error::unreachable(site, "asked again by hand")); }
        lk(&st.queue).came_back(&site);
        done(&app, &st);
        return Ok(());
    }
    let item = {
        let mut q = lk(&st.queue);
        q.ask_now();
        let item = q.require(id)?;
        // a finished one that had nothing for Mods tries again too: the mod its files go into may be there now
        if !matches!(item.state, ItemState::Failed { .. } | ItemState::Cancelled) && item.elsewhere.is_none() && item.paused.is_none() { return Ok(()); }
        item.again();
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
        q.ask_now();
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

/// Mods of the kinds that go somewhere else than Mods (placed.rs) which somebody put there by hand.
#[tauri::command]
pub async fn placed_by_hand(st: State<'_, AppState>, game: String) -> Result<Vec<gacha_core::placed::ByHand>> {
    let db = st.db.clone();
    tauri::async_runtime::spawn_blocking(move || { let d = db.lock().unwrap_or_else(|e| e.into_inner()).second()?; Ok(gacha_core::placed::by_hand(&d, &game)) }).await
        .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))
}

/// Bring one of those into the library.
#[tauri::command]
pub async fn placed_add(app: tauri::AppHandle, st: State<'_, AppState>, game: String, path: String) -> Result<gacha_core::model::ModEntry> {
    let (db, data, g) = (st.db.clone(), st.data_dir.clone(), game.clone());
    let new = tauri::async_runtime::spawn_blocking(move || gacha_core::placed::take_in(&db, &data, &g, &path)).await.unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))?;
    use tauri::Emitter;
    let _ = app.emit(gacha_core::model::events::LIBRARY_CHANGED, serde_json::json!({ "game": game }));
    Ok(new)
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
pub async fn install_local(app: tauri::AppHandle, st: State<'_, AppState>, game: String, paths: Vec<String>, choose: Vec<String>, again: Option<bool>) -> Result<InstallOutcome> {
    if gacha_core::games::def(&game).is_none() { return Err(Error::Invalid("Pick a game first".into())); }
    let paths: Vec<String> = paths.into_iter().filter(|p| !p.trim().is_empty()).collect();
    if paths.is_empty() { return Err(Error::Invalid("Nothing to install".into())); }
    let one = paths.len() == 1;
    // what was queued, by name, and what wasn't there: the rest still installs
    let (mut added, mut missing): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for p in &paths {
        let path = std::path::Path::new(p);
        if !path.exists() { missing.push(format!("\"{p}\" isn't there anymore. Drop it on gachamod again from where it is now")); continue; }
        let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = if path.is_dir() { file_name.clone() } else { path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
        added.push(name.clone());
        let req = QueueRequest {
            game: game.clone(), file_name, local_path: Some(p.clone()),
            size: std::fs::metadata(path).map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0),
            meta: InstallMeta { name: Some(name), again: again == Some(true), ..Default::default() }, ..Default::default()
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

/// The language files for translating mod pages, loaded if they aren't here (gacha-core translate.rs). Says how far it is with
/// "translate-progress" {from, to, part}.
#[tauri::command]
pub async fn translate_get(app: tauri::AppHandle, st: State<'_, AppState>, from: String, to: String) -> Result<Vec<gacha_core::translate::Ready>> {
    let window = crate::pace::Teller::new(&app, "translate-progress");
    gacha_core::translate::get(&st.http, &st.data_dir, &from, &to, |done, all| {
        window.tell("", done >= all, serde_json::json!({ "from": from, "to": to, "part": done as f64 / all.max(1) as f64 }));
    }).await
}

/// One of those files, as raw bytes.
#[tauri::command]
pub async fn translate_file(st: State<'_, AppState>, from: String, to: String, kind: String) -> Result<tauri::ipc::Response> {
    let dir = st.data_dir.clone();
    crate::state::blocking(move || gacha_core::translate::file(&dir, &from, &to, &kind)).await.map(tauri::ipc::Response::new)
}
