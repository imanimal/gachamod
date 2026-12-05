//! The download queue runner: downloads waiting items (up to three at once), installs them one at a time, emits the
//! "queue" event on every change. Owner: ONLINE area (docs/spec.md, "Downloads").

use crate::state::AppState;
use gacha_core::db::Shared;
use gacha_core::model::events;
use gacha_core::queue::{self, ItemState, Queue, QueueItem};
use gacha_core::{download, install, Error};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const MAX_DOWNLOADS: usize = 3;
/// About eight progress events a second, for all downloads together.
const EMIT_EVERY: Duration = Duration::from_millis(125);

/// A lock that survives a panic in another holder (the data is still usable for a queue).
pub fn lk<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// Send the current queue to the UI. Only for state changes: progress goes out as `events::QUEUE_PROGRESS`.
pub fn emit_snapshot(app: &AppHandle) {
    let st = app.state::<AppState>();
    let snap = lk(&st.queue).snapshot();
    let _ = app.emit(events::QUEUE, &snap);
}

/// Save an item's row (state changes only, not progress).
pub fn persist(db: &Shared, item: &QueueItem) {
    let _ = queue::save_item(&lk(db), item);
}

/// Save several rows in one transaction.
pub fn persist_all(db: &Shared, items: &[QueueItem]) {
    let _ = queue::save_items(&lk(db), items);
}

/// "downloads.keep" is "1": keep archives after installing.
pub fn keep_archives(db: &Shared) -> bool {
    lk(db).setting("downloads.keep").ok().flatten().is_some_and(|v| v == "1")
}

/// An archive with several mods installs all of them without asking, unless "downloads.allParts" is "0".
pub fn install_all_parts(db: &Shared) -> bool {
    lk(db).setting("downloads.allParts").ok().flatten().map_or(true, |v| v != "0")
}

/// "downloads.otherServers" is not "0": a slow GameBanana download carries on from another of its file servers.
pub fn other_servers(db: &Shared) -> bool {
    lk(db).setting("downloads.otherServers").ok().flatten().as_deref() != Some("0")
}

/// Where an item's download goes: `<data>/downloads/<game>/` and `<fileId>-<name>`.
pub fn download_target(data_dir: &Path, item: &QueueItem) -> (PathBuf, String) {
    let game = download::safe_file_name(&item.req.game);
    let name = if item.req.file_name.trim().is_empty() { "mod.zip".to_string() } else { item.req.file_name.clone() };
    (data_dir.join("downloads").join(game), download::safe_file_name(&format!("{}-{}", item.req.file_id, name)))
}

/// Delete a downloaded archive or .part. Only files in gachamod's downloads folder are ever deleted, whatever a saved
/// row says.
fn remove_download(data_dir: &Path, p: &Path) { let _ = install::remove_scratch(&data_dir.join("downloads"), p); }

/// Delete unpacked files, only inside gachamod's staging folder.
fn remove_staging(data_dir: &Path, s: &Path) { let _ = install::remove_scratch(&install::staging_root(data_dir), s); }

/// Remove what an unfinished item left on disk: the .part file, unpacked files, and the archive unless archives are
/// kept (never a local file the user dropped).
pub fn discard_files(data_dir: &Path, item: &QueueItem, keep: bool) {
    if item.req.local_path.is_none() {
        let (dir, name) = download_target(data_dir, item);
        remove_download(data_dir, &download::part_path(&dir, &name));
        if !keep { if let Some(a) = &item.archive { remove_download(data_dir, Path::new(a)); } }
    }
    if let Some(s) = &item.staging { remove_staging(data_dir, Path::new(s)); }
}

/// What a cancel removes: unpacked files and the archive unless archives are kept. The .part stays, so Retry
/// resumes; removing or clearing the row deletes it.
pub fn discard_unpacked(data_dir: &Path, item: &QueueItem, keep: bool) {
    if item.req.local_path.is_none() && !keep { if let Some(a) = &item.archive { remove_download(data_dir, Path::new(a)); } }
    if let Some(s) = &item.staging { remove_staging(data_dir, Path::new(s)); }
}

/// Another item that isn't finished downloads to the same file, so that file is not this item's to delete.
pub fn shares_file(q: &Queue, data_dir: &Path, item: &QueueItem) -> bool {
    let at = download_target(data_dir, item);
    q.items.iter().any(|o| o.id != item.id && !o.state.finished() && o.req.local_path.is_none() && download_target(data_dir, o) == at)
}

/// The .part files rows still point at, so Retry on a cancelled or failed row resumes.
fn kept_parts(q: &Queue, data_dir: &Path) -> HashSet<PathBuf> {
    q.items.iter().filter(|i| i.req.local_path.is_none()).map(|i| { let (dir, name) = download_target(data_dir, i); download::part_path(&dir, &name) }).collect()
}

/// Delete .part files no row points at any more (a cancelled row that was cleared or removed). One written to in the
/// last hour is left alone: a download that started as the app opened may be filling it.
fn clean_parts(data_dir: &Path, keep: &HashSet<PathBuf>) {
    let Ok(games) = std::fs::read_dir(data_dir.join("downloads")) else { return };
    let hour = Duration::from_secs(3600);
    for game in games.flatten().filter(|g| g.path().is_dir()) {
        let Ok(files) = std::fs::read_dir(game.path()) else { continue };
        for f in files.flatten() {
            let p = f.path();
            let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > hour);
            if p.extension().is_some_and(|e| e == "part") && p.is_file() && old && !keep.contains(&p) { remove_download(data_dir, &p); }
        }
    }
}

/// Delete unpacked files off the caller's thread: they can be gigabytes.
pub fn remove_staging_later(data_dir: &Path, staging: Option<String>) {
    let data_dir = data_dir.to_path_buf();
    if let Some(s) = staging { tauri::async_runtime::spawn_blocking(move || remove_staging(&data_dir, Path::new(&s))); }
}

/// Words a player can act on.
fn readable(e: &Error) -> String {
    match e {
        Error::Unreachable { site, .. } => format!("{site} didn't answer. Check your connection, then press Retry to pick up where it stopped"),
        Error::RateLimited { site, wait } => format!("{site} is limiting downloads from this PC for a while. Press Retry in {wait}"),
        Error::Site { site, status: 404 | 410, .. } => format!("{site} doesn't have this file anymore. Pick another file on the mod's page"),
        Error::Site { site, status: status @ (408 | 500..=599), .. } => format!("{site} is busy (it answered {status}). Press Retry in a minute"),
        Error::Site { site, status, .. } => format!("{site} answered {status}. Download the file again from the mod's page"),
        // a dropped connection or a download cut short already says what to do
        other => other.to_string(),
    }
}

/// What an install run ended with.
enum Installed {
    Placed(PathBuf, install::InstallOutcome),
    /// The file gachamod picked had no mod in it (a Blender file) and the mod has other files to try.
    NoMod,
}

struct Runner {
    app: AppHandle,
    data: PathBuf,
    db: Shared,
    http: reqwest::Client,
    queue: Arc<Mutex<Queue>>,
    pump: Arc<tokio::sync::Notify>,
    cancel: Arc<Mutex<HashSet<u64>>>,
    active: Mutex<HashSet<u64>>,
    installing: AtomicBool,
    last_emit: Mutex<Instant>,
}

/// Started once from setup: loads the saved queue, clears old unpacked files, then runs the loop.
pub fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    let r = Arc::new(Runner {
        app: app.clone(),
        data: st.data_dir.clone(),
        db: st.db.clone(),
        http: st.http.clone(),
        queue: st.queue.clone(),
        pump: st.pump.clone(),
        cancel: st.cancel.clone(),
        active: Mutex::new(HashSet::new()),
        installing: AtomicBool::new(false),
        last_emit: Mutex::new(Instant::now() - EMIT_EVERY),
    });
    let loaded = queue::Queue::load(&lk(&r.db));
    match loaded {
        Ok(q) => *lk(&r.queue) = q,
        Err(e) => eprintln!("queue: couldn't load the saved queue: {e}"),
    }
    let data = r.data.clone();
    let parts = kept_parts(&lk(&r.queue), &data);
    // unpacked files a queued install will still use (an answered choice) stay, however old
    let staged: Vec<PathBuf> = lk(&r.queue).items.iter().filter(|i| !i.state.finished()).filter_map(|i| i.staging.as_ref().map(PathBuf::from)).collect();
    tauri::async_runtime::spawn_blocking(move || { install::clean_staging(&data, &staged); clean_parts(&data, &parts); });
    tauri::async_runtime::spawn(async move {
        loop {
            r.tick();
            // every change to the queue wakes this; the timeout is only a fallback, so an idle app stays asleep
            let _ = tokio::time::timeout(Duration::from_secs(30), r.pump.notified()).await;
        }
    });
}

impl Runner {
    fn emit(&self) {
        *lk(&self.last_emit) = Instant::now();
        emit_snapshot(&self.app);
    }

    /// Send how far the running items are, at most every EMIT_EVERY. A row patches its bytes or step from this, so
    /// the whole queue isn't sent and redrawn eight times a second.
    fn emit_progress(&self) {
        let due = {
            let mut last = lk(&self.last_emit);
            if last.elapsed() >= EMIT_EVERY { *last = Instant::now(); true } else { false }
        };
        if !due { return; }
        let list = lk(&self.queue).progress();
        if !list.is_empty() { let _ = self.app.emit(events::QUEUE_PROGRESS, &list); }
    }

    /// Change an item and save it. None when it is gone.
    fn update(&self, id: u64, f: impl FnOnce(&mut QueueItem)) -> Option<QueueItem> { self.update_if(id, |_| true, f) }

    /// `update`, but only while `ok` holds for the item, checked under the same lock as the change. None when it
    /// doesn't (or the item is gone).
    fn update_if(&self, id: u64, ok: impl FnOnce(&QueueItem) -> bool, f: impl FnOnce(&mut QueueItem)) -> Option<QueueItem> {
        let (item, pruned) = {
            let mut q = lk(&self.queue);
            let i = q.get_mut(id)?;
            if !ok(i) { return None; }
            f(i);
            if !i.state.active() { i.progress = None; }
            i.finished_at = i.state.finished().then(gacha_core::db::now);
            let item = i.clone();
            // the list is sent whole on every change, so finished installs stay capped while the app runs too
            let pruned = if matches!(item.state, ItemState::Done { .. }) { q.prune_done() } else { Vec::new() };
            (item, pruned)
        };
        persist(&self.db, &item);
        if !pruned.is_empty() { let _ = queue::delete_items(&lk(&self.db), &pruned); }
        Some(item)
    }

    /// Start what can start: downloads into free slots, one install when none runs.
    fn tick(self: &Arc<Self>) {
        let mut downloads = Vec::new();
        let mut install = None;
        {
            let mut q = lk(&self.queue);
            let mut active = lk(&self.active);
            let mut slots = MAX_DOWNLOADS.saturating_sub(active.len());
            let installing = self.installing.load(Ordering::SeqCst);
            // two downloads never write the same .part at once
            let mut busy: HashSet<(PathBuf, String)> = q.items.iter()
                .filter(|i| matches!(i.state, ItemState::Downloading { .. }) && i.req.local_path.is_none())
                .map(|i| download_target(&self.data, i)).collect();
            for item in q.items.iter_mut() {
                if item.state != ItemState::Waiting { continue; }
                if item.ready_to_install() || item.staging.is_some() {
                    if install.is_none() && !installing {
                        item.state = ItemState::Installing;
                        item.progress = None;
                        install = Some(item.clone());
                    }
                } else if slots > 0 && !active.contains(&item.id) && busy.insert(download_target(&self.data, item)) {
                    slots -= 1;
                    item.archive = None;
                    item.progress = None;
                    item.state = ItemState::Downloading { received: 0, total: (item.req.size > 0).then_some(item.req.size) };
                    active.insert(item.id);
                    // a cancel that arrived as the last try ended must not stop this one
                    lk(&self.cancel).remove(&item.id);
                    downloads.push(item.clone());
                }
            }
            if install.is_some() { self.installing.store(true, Ordering::SeqCst); }
        }
        if downloads.is_empty() && install.is_none() { return; }
        for d in &downloads { persist(&self.db, d); }
        if let Some(i) = &install { persist(&self.db, i); }
        self.emit();
        for d in downloads {
            let r = self.clone();
            tauri::async_runtime::spawn(async move { r.run_download(d).await });
        }
        if let Some(i) = install {
            let r = self.clone();
            tauri::async_runtime::spawn(async move { r.run_install(i).await });
        }
    }

    fn still_downloading(&self, id: u64) -> bool {
        matches!(lk(&self.queue).get(id).map(|i| &i.state), Some(ItemState::Downloading { .. }))
    }

    /// Say on a row what it is doing when the bar alone doesn't ("Connecting to gamebanana.com"); "" clears it.
    fn note(&self, id: u64, text: String) {
        {
            let mut q = lk(&self.queue);
            let Some(i) = q.get_mut(id) else { return };
            if text.is_empty() { i.progress = None; } else { i.progress = Some(install::InstallProgress { step: text, ..Default::default() }); }
        }
        self.emit();
    }

    fn on_progress(&self, id: u64, received: u64, total: Option<u64>) -> bool {
        if lk(&self.cancel).contains(&id) { return false; }
        {
            let mut q = lk(&self.queue);
            let Some(i) = q.get_mut(id) else { return false };
            let fallback = (i.req.size > 0).then_some(i.req.size);
            match &mut i.state {
                ItemState::Downloading { received: r, total: t } => { *r = received; *t = total.or(fallback); }
                _ => return false,
            }
        }
        self.emit_progress();
        true
    }

    async fn run_download(self: Arc<Self>, item: QueueItem) {
        let id = item.id;
        let (dir, name) = download_target(&self.data, &item);
        let url = if item.req.file_id > 0 { format!("https://gamebanana.com/dl/{}", item.req.file_id) } else { item.req.url.clone() };
        let want_md5 = item.req.md5.clone().filter(|m| !m.trim().is_empty()).map(|m| m.trim().to_ascii_lowercase());

        // a finished copy from before (archives kept, or a reinstall) is used as is when it matches: by its hash, or
        // for a GameBanana file without one, by its size (a file id is never reused for other bytes)
        let done = dir.join(&name);
        let reuse = if done.is_file() {
            self.note(id, "Checking the copy downloaded before".into());
            let p = done.clone();
            let md5 = tauri::async_runtime::spawn_blocking(move || gacha_core::archive::md5_file(&p).ok()).await.ok().flatten();
            let size = std::fs::metadata(&done).map(|m| m.len()).unwrap_or(0);
            let same = match (&want_md5, &md5) {
                (Some(w), Some(m)) => w == m,
                (None, Some(_)) => item.req.file_id > 0 && item.req.size > 0 && size == item.req.size,
                _ => false,
            };
            match md5 {
                Some(m) if same => Some(download::Downloaded { size, path: done.clone(), md5: m }),
                _ => { remove_download(&self.data, &done); None }
            }
        } else { None };

        let result = match reuse {
            Some(d) => Ok(d),
            None if url.starts_with("https://") || url.starts_with("http://") => {
                let (r, n) = (self.clone(), self.clone());
                let switch = other_servers(&self.db).then_some(&download::GAMEBANANA);
                download::download_noting(&self.http, &url, &dir, &name, switch, want_md5.as_deref(), move |rec, total| r.on_progress(id, rec, total), move |t| n.note(id, t)).await
            }
            None => Err(Error::Invalid("This item has no download link. Remove it and queue the file again".into())),
        };

        lk(&self.active).remove(&id);
        let cancelled = lk(&self.cancel).remove(&id);
        let live = !cancelled && self.still_downloading(id);
        match result {
            Ok(d) if !live => remove_download(&self.data, &d.path),
            Ok(d) => {
                if want_md5.as_deref().is_some_and(|w| w != d.md5) {
                    remove_download(&self.data, &d.path);
                    self.fail(id, download::DAMAGED.into(), &item, true);
                } else {
                    let path = d.path.to_string_lossy().into_owned();
                    let still = |i: &QueueItem| matches!(i.state, ItemState::Downloading { .. });
                    match self.update_if(id, still, |i| { i.archive = Some(path.clone()); i.state = ItemState::Waiting; }) {
                        Some(i) => { let _ = queue::record_download(&lk(&self.db), &i, &path, d.size, &d.md5); }
                        // cancelled or removed just as it finished: it stays that way
                        None => { lk(&self.cancel).remove(&id); remove_download(&self.data, &d.path); }
                    }
                    self.emit();
                }
            }
            // a cancelled row keeps its .part so Retry carries on from there; a removed row's .part goes with it
            Err(_) if !live => {
                let q = lk(&self.queue);
                if !q.items.iter().any(|i| i.id == id) && !shares_file(&q, &self.data, &item) {
                    remove_download(&self.data, &download::part_path(&dir, &name));
                }
            }
            Err(e) => self.fail(id, readable(&e), &item, true),
        }
        self.pump.notify_one();
    }

    /// Mark the item failed and say so. `downloading` is whether it failed getting the file rather than installing it.
    fn fail(&self, id: u64, message: String, item: &QueueItem, downloading: bool) {
        let now = self.update(id, |i| { i.staging = None; i.choose.clear(); i.state = ItemState::Failed { message: message.clone() }; });
        self.emit();
        // the UI adds a way to fix it when the game has no Mods folder yet, else Retry and a button that shows the file
        // (App.tsx)
        let text = if downloading { format!("Couldn't download {}: {message}", item.name()) } else { format!("Couldn't install {}: {message}", item.name()) };
        let file = now.and_then(|i| i.req.local_path.or(i.archive)).filter(|p| Path::new(p).exists());
        let _ = self.app.emit(events::TOAST, serde_json::json!({ "text": text, "bad": true, "failed": { "game": item.req.game, "item": id, "file": file } }));
    }

    async fn fetch_preview(&self, url: &str, staging: &Path) {
        /// A preview picture bigger than this isn't kept, nor read past.
        const MAX: usize = 20 << 20;
        let Ok(mut resp) = self.http.get(url).timeout(Duration::from_secs(8)).send().await else { return };
        if !resp.status().is_success() || resp.content_length().is_some_and(|n| n > MAX as u64) { return; }
        let ext = match resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("") {
            t if t.contains("png") => "png",
            t if t.contains("webp") => "webp",
            t if t.contains("gif") => "gif",
            _ => "jpg",
        };
        let read = async {
            let mut bytes = Vec::new();
            while let Some(chunk) = resp.chunk().await.ok()? {
                bytes.extend_from_slice(&chunk);
                if bytes.len() > MAX { return None; }
            }
            Some(bytes)
        };
        let Ok(Some(bytes)) = tokio::time::timeout(Duration::from_secs(8), read).await else { return };
        if bytes.is_empty() { return; }
        let _ = std::fs::write(staging.join(format!("{}.{ext}", install::PREVIEW_STEM)), &bytes);
    }

    async fn run_install(self: Arc<Self>, item: QueueItem) {
        let id = item.id;
        let result = self.clone().install(&item).await;
        self.installing.store(false, Ordering::SeqCst);
        match result {
            Ok(Installed::NoMod) => {
                // the next file downloads from here; the one with no mod in it isn't worth keeping
                let installing = |i: &QueueItem| i.state == ItemState::Installing;
                if self.update_if(id, installing, |i| { i.try_next_file(); }).is_some() && !keep_archives(&self.db) {
                    if let Some(a) = &item.archive { remove_download(&self.data, Path::new(a)); }
                }
                self.emit();
            }
            Ok(Installed::Placed(staging, o)) if o.needs_choice.is_some() => {
                let candidates = o.needs_choice.unwrap_or_default();
                let s = staging.to_string_lossy().into_owned();
                self.update(id, |i| { i.staging = Some(s.clone()); i.choose.clear(); i.state = ItemState::NeedsChoice { candidates: candidates.clone() }; });
                self.emit();
                let _ = self.app.emit(events::VARIANTS_NEEDED, serde_json::json!({ "id": id, "game": item.req.game, "name": item.name(), "candidates": candidates }));
            }
            Ok(Installed::Placed(_, o)) => {
                let ids: Vec<String> = o.installed.iter().map(|m| m.id.clone()).collect();
                // the row also leads to a mod whose files the download replaced; it isn't new, so it isn't in `fresh`
                let shown: Vec<String> = ids.iter().cloned().chain(o.replaced_in.as_ref().map(|m| m.id.clone())).collect();
                let archive = item.archive.clone();
                let keep = keep_archives(&self.db);
                self.update(id, |i| {
                    i.staging = None;
                    i.choose.clear();
                    if !keep && i.req.local_path.is_none() { i.archive = None; }
                    i.unsure = o.unsure.clone();
                    i.state = ItemState::Done { mod_ids: shown.clone() };
                });
                if !keep && item.req.local_path.is_none() { if let Some(a) = archive { remove_download(&self.data, Path::new(&a)); } }
                self.emit();
                let _ = self.app.emit(events::LIBRARY_CHANGED, serde_json::json!({ "game": item.req.game }));
                let name = o.installed.first().map(|m| m.name.clone()).filter(|_| o.installed.len() == 1).unwrap_or_else(|| item.name());
                let character = o.installed.first().and_then(|m| m.character.clone()).or_else(|| item.req.meta.character.clone());
                let verb = if item.req.meta.replaces.is_some() { "Updated" } else { "Installed" };
                let what = if o.bundle && o.installed.len() > 1 { format!("{} mods from {}", o.installed.len(), item.name()) }
                    else if o.installed.len() > 1 { format!("{} variants of {name}", o.installed.len()) } else { name };
                let character = if o.bundle { None } else { character };
                let mut text = match character { Some(c) => format!("{verb} {what} for {c}"), None => format!("{verb} {what}") };
                // nothing new went in (files that replaced a mod's own, or only a library the loader has): the notes say what happened
                let nothing = o.installed.is_empty() && o.shader_fixes.is_none() && !o.notes.is_empty();
                if nothing { text = o.notes.join(". "); }
                else if !o.notes.is_empty() { text = format!("{text}. {}", o.notes.join(". ")); }
                if !item.skipped.is_empty() { text = format!("{text}. Skipped {}, which had no mod in it", item.skipped.join(", ")); }
                // the toast opens the mod; a new one (not an update) is turned on by the UI first (library/afterInstall.ts)
                let open = o.installed.first().or(o.replaced_in.as_ref()).map(|m| serde_json::json!({ "game": item.req.game, "modId": m.id }));
                let fresh: Vec<&String> = if item.req.meta.replaces.is_none() { ids.iter().collect() } else { Vec::new() };
                // files gachamod couldn't place: the toast asks to look at them (App.tsx), unless turned off
                let review = o.unsure.as_ref().and_then(|_| o.installed.first()).map(|m| m.path.clone());
                let _ = self.app.emit(events::TOAST, serde_json::json!({ "text": text, "bad": false, "open": open, "installed": fresh, "reveal": o.shader_fixes, "review": review }));
            }
            Err(e) => {
                // a broken archive is fetched again on Retry
                if e.to_string().starts_with(gacha_core::archive::DAMAGED) && item.req.local_path.is_none() {
                    if let Some(a) = &item.archive { remove_download(&self.data, Path::new(a)); }
                    self.update(id, |i| i.archive = None);
                }
                self.fail(id, readable(&e), &item, false);
            }
        }
        self.pump.notify_one();
    }

    /// A reporter for `install::with_progress` that shows each step on the item's row.
    fn reporter(self: &Arc<Self>, id: u64, last: Arc<Mutex<install::InstallProgress>>) -> impl Fn(&install::InstallProgress) + 'static {
        let r = self.clone();
        move |p| {
            *lk(&last) = p.clone();
            let p = p.clone();
            // a step is not a state change, so it is saved with the next one rather than on every step
            let mut q = lk(&r.queue);
            if let Some(i) = q.get_mut(id).filter(|i| i.state == ItemState::Installing) { i.progress = Some(p); }
            drop(q);
            r.emit_progress();
        }
    }

    async fn install(self: Arc<Self>, item: &QueueItem) -> gacha_core::Result<Installed> {
        let last = Arc::new(Mutex::new(install::InstallProgress::default()));
        let kept = item.staging.as_ref().map(PathBuf::from).filter(|p| p.is_dir());
        let staging = match kept {
            Some(s) => s,
            None => {
                let src = item.req.local_path.clone().or_else(|| item.archive.clone())
                    .ok_or_else(|| Error::Invalid("The downloaded file is gone. Press Retry to download it again".into()))?;
                let data = self.data.clone();
                let report = self.reporter(item.id, last.clone());
                let staging = tauri::async_runtime::spawn_blocking(move || install::with_progress(Default::default(), report, || install::stage_any(&data, Path::new(&src)))).await
                    .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))?;
                // a file gachamod picked itself that turns out to be a Blender file or the like: try the mod's next one
                if !item.req.alternates.is_empty() {
                    let s = staging.clone();
                    let has = tauri::async_runtime::spawn_blocking(move || install::holds_a_mod(&s)).await.unwrap_or(true);
                    if !has {
                        remove_staging_later(&self.data, Some(staging.to_string_lossy().into_owned()));
                        return Ok(Installed::NoMod);
                    }
                }
                if let Some(url) = item.req.meta.preview_url.as_deref().filter(|u| u.starts_with("https://")) {
                    let step = install::InstallProgress { step: "Getting the preview picture".into(), ..lk(&last).clone() };
                    self.update_if(item.id, |i| i.state == ItemState::Installing, |i| i.progress = Some(step));
                    self.emit();
                    self.fetch_preview(url, &staging).await;
                }
                staging
            }
        };
        let (db, data, game, meta, choose, s) = (self.db.clone(), self.data.clone(), item.req.game.clone(), item.req.meta.clone(), item.choose.clone(), staging.clone());
        let all = choose.is_empty() && install_all_parts(&db);
        let (report, start) = (self.reporter(item.id, last.clone()), lk(&last).clone());
        let outcome = tauri::async_runtime::spawn_blocking(move || install::with_progress(start, report, || {
            let o = install::place(&db, &data, &game, &s, &meta, &choose)?;
            match o.needs_choice {
                Some(c) if all => {
                    // what the first call did on its own (shader fixes, a library left out) stays in the message
                    let mut done = install::place(&db, &data, &game, &s, &meta, &c.into_iter().map(|c| c.key).collect::<Vec<_>>())?;
                    done.notes.splice(0..0, o.notes);
                    done.shader_fixes = done.shader_fixes.or(o.shader_fixes);
                    Ok(done)
                }
                _ => Ok(o),
            }
        })).await
            .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))?;
        Ok(Installed::Placed(staging, outcome))
    }
}
