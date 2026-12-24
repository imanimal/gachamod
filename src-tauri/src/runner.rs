//! The download queue runner: downloads waiting items (up to three at once), installs them one at a time, emits the
//! "queue" event on every change. Owner: ONLINE area (docs/spec.md, "Downloads").

use crate::state::AppState;
use gacha_core::db::Shared;
use gacha_core::model::events;
use gacha_core::queue::{self, ItemState, Queue, QueueItem};
use gacha_core::{download, install, Error};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const MAX_DOWNLOADS: usize = 3;
/// Two archives unpack side by side, so a small mod doesn't wait for a huge one. Placing them stays one at a time (install.rs).
const MAX_INSTALLS: usize = 2;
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

const UPLOADED_BROKEN: &str = "The file on the mod's page is damaged or incomplete, so downloading it again won't help. The page may have another one";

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
    /// The file gachamod picked is no mod of its own (a Blender file, or `later` an update that goes over the mod's own
    /// files) and the mod has other files to try.
    NoMod { later: bool },
}

struct Runner {
    /// Sends an event to the window.
    send: Box<dyn Fn(&str, serde_json::Value) + Send + Sync>,
    data: PathBuf,
    db: Shared,
    http: reqwest::Client,
    queue: Arc<Mutex<Queue>>,
    pump: Arc<tokio::sync::Notify>,
    cancel: Arc<Mutex<HashSet<u64>>>,
    active: Mutex<HashSet<u64>>,
    /// Installs that run now.
    installing: AtomicUsize,
    last_emit: Mutex<Instant>,
}

/// Started once from setup: loads the saved queue, clears old unpacked files, then runs the loop.
pub fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    let to = app.clone();
    let r = Arc::new(Runner {
        send: Box::new(move |event, what| { let _ = to.emit(event, what); }),
        data: st.data_dir.clone(),
        db: st.db.clone(),
        http: st.http.clone(),
        queue: st.queue.clone(),
        pump: st.pump.clone(),
        cancel: st.cancel.clone(),
        active: Mutex::new(HashSet::new()),
        installing: AtomicUsize::new(0),
        last_emit: Mutex::new(Instant::now() - EMIT_EVERY),
    });
    let loaded = queue::Queue::load(&r.db.lock().unwrap_or_else(|e| e.into_inner()));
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
        let snap = lk(&self.queue).snapshot();
        (self.send)(events::QUEUE, serde_json::json!(snap));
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
        if !list.is_empty() { (self.send)(events::QUEUE_PROGRESS, serde_json::json!(list)); }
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
        if !pruned.is_empty() { let _ = queue::delete_items(&self.db.lock().unwrap_or_else(|e| e.into_inner()), &pruned); }
        Some(item)
    }

    /// Start what can start: downloads and installs into free slots.
    fn tick(self: &Arc<Self>) {
        let mut downloads = Vec::new();
        let mut installs = Vec::new();
        {
            let mut q = lk(&self.queue);
            let mut active = lk(&self.active);
            let mut slots = MAX_DOWNLOADS.saturating_sub(active.len());
            let mut room = MAX_INSTALLS.saturating_sub(self.installing.load(Ordering::SeqCst));
            // two downloads never write the same .part at once
            let mut busy: HashSet<(PathBuf, String)> = q.items.iter()
                .filter(|i| matches!(i.state, ItemState::Downloading { .. }) && i.req.local_path.is_none())
                .map(|i| download_target(&self.data, i)).collect();
            for item in q.items.iter_mut() {
                if item.state != ItemState::Waiting { continue; }
                if item.ready_to_install() || item.staging.is_some() {
                    if room > 0 {
                        room -= 1;
                        item.state = ItemState::Installing;
                        item.progress = None;
                        installs.push(item.clone());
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
            self.installing.fetch_add(installs.len(), Ordering::SeqCst);
        }
        if downloads.is_empty() && installs.is_empty() { return; }
        for d in &downloads { persist(&self.db, d); }
        for i in &installs { persist(&self.db, i); }
        self.emit();
        for d in downloads {
            let r = self.clone();
            tauri::async_runtime::spawn(async move { r.run_download(d).await });
        }
        for i in installs {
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
                let switch = Some(&download::GAMEBANANA);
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
                        Some(i) => { let _ = queue::record_download(&self.db.lock().unwrap_or_else(|e| e.into_inner()), &i, &path, d.size, &d.md5); }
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
        (self.send)(events::TOAST, serde_json::json!({ "text": text, "bad": true, "failed": { "game": item.req.game, "item": id, "file": file } }));
    }

    /// The page's picture and its file extension, None when it doesn't come in time.
    async fn fetch_preview(&self, url: &str) -> Option<(Vec<u8>, &'static str)> {
        /// A preview picture bigger than this isn't kept, nor read past.
        const MAX: usize = 20 << 20;
        let mut resp = self.http.get(url).timeout(Duration::from_secs(8)).send().await.ok()?;
        if !resp.status().is_success() || resp.content_length().is_some_and(|n| n > MAX as u64) { return None; }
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
        let bytes = tokio::time::timeout(Duration::from_secs(8), read).await.ok()??;
        (!bytes.is_empty()).then_some((bytes, ext))
    }

    async fn run_install(self: Arc<Self>, item: QueueItem) {
        let id = item.id;
        let result = self.clone().install(&item).await;
        self.installing.fetch_sub(1, Ordering::SeqCst);
        match result {
            Ok(Installed::NoMod { later }) => {
                // the next file downloads from here; the one with no mod in it isn't worth keeping
                let installing = |i: &QueueItem| i.state == ItemState::Installing;
                if self.update_if(id, installing, |i| { i.try_next_file(later); }).is_some() && !keep_archives(&self.db) {
                    if let Some(a) = &item.archive { remove_download(&self.data, Path::new(a)); }
                }
                self.emit();
            }
            Ok(Installed::Placed(staging, o)) if o.needs_choice.is_some() => {
                let candidates = o.needs_choice.unwrap_or_default();
                let s = staging.to_string_lossy().into_owned();
                self.update(id, |i| { i.staging = Some(s.clone()); i.choose.clear(); i.state = ItemState::NeedsChoice { candidates: candidates.clone(), looks: o.looks, home: o.home }; });
                self.emit();
                (self.send)(events::VARIANTS_NEEDED, serde_json::json!({ "id": id, "game": item.req.game, "name": item.name(), "candidates": candidates, "home": o.home }));
            }
            Ok(Installed::Placed(_, o)) => {
                let ids: Vec<String> = o.installed.iter().map(|m| m.id.clone()).collect();
                // the row also leads to a mod whose files the download replaced; it isn't new, so it isn't in `fresh`
                let shown: Vec<String> = ids.iter().cloned().chain(o.replaced_in.as_ref().map(|m| m.id.clone())).collect();
                let archive = item.archive.clone();
                // a file that isn't a mod for the loader stays, for the button that shows it or puts it where it goes
                let keep = keep_archives(&self.db) || o.elsewhere.is_some();
                self.update(id, |i| {
                    i.staging = None;
                    i.choose.clear();
                    if !keep && i.req.local_path.is_none() { i.archive = None; }
                    i.elsewhere = o.elsewhere.clone();
                    i.next = o.next.clone();
                    i.state = ItemState::Done { mod_ids: shown.clone() };
                });
                if !keep && item.req.local_path.is_none() { if let Some(a) = archive { remove_download(&self.data, Path::new(&a)); } }
                // what goes over it (a new .ini for the game's last update) follows, now that its files are in
                if !shown.is_empty() {
                    if let Some(req) = item.follow_up() { let next = lk(&self.queue).add(req); persist(&self.db, &next); }
                }
                self.emit();
                (self.send)(events::LIBRARY_CHANGED, serde_json::json!({ "game": item.req.game }));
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
                // from a .gmod file: a profile says whether it is on, or the player, never the window by itself
                let as_sent = !item.req.meta.setups.is_empty();
                // not a mod for the loader: the toast shows the file, or offers what gachamod can do with it (App.tsx)
                let elsewhere = o.elsewhere.as_ref().map(|_| serde_json::json!({ "item": id, "game": item.req.game, "file": item.archive.as_ref().or(item.req.local_path.as_ref()), "next": o.next }));
                (self.send)(events::TOAST, serde_json::json!({ "text": text, "bad": elsewhere.is_some(), "open": open, "installed": fresh, "asSent": as_sent, "reveal": o.shader_fixes, "elsewhere": elsewhere, "undo": o.undo }));
            }
            Err(e) => {
                // a broken archive is fetched again on Retry
                let broken = e.to_string().starts_with(gacha_core::archive::DAMAGED) && item.req.local_path.is_none();
                if broken {
                    if let Some(a) = &item.archive { remove_download(&self.data, Path::new(a)); }
                    self.update(id, |i| i.archive = None);
                }
                // the download had the page's checksum: the author's file is the broken one
                let as_uploaded = broken && item.req.md5.as_deref().is_some_and(|m| !m.trim().is_empty());
                self.fail(id, if as_uploaded { UPLOADED_BROKEN.into() } else { readable(&e) }, &item, false);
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
                let (data, passwords) = (self.data.clone(), item.req.meta.passwords.clone());
                let report = self.reporter(item.id, last.clone());
                // the picture comes while the archive unpacks
                let picture = item.req.meta.preview_url.clone().filter(|u| u.starts_with("https://")).map(|u| { let r = self.clone(); tauri::async_runtime::spawn(async move { r.fetch_preview(&u).await }) });
                let staging = tauri::async_runtime::spawn_blocking(move || install::with_progress(Default::default(), report, || install::stage_with(&data, Path::new(&src), &passwords))).await
                    .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))?;
                // a file gachamod picked itself that turns out to be a Blender file or the like: try the mod's next one
                if !item.req.alternates.is_empty() {
                    let (s, db, game, meta) = (staging.clone(), self.db.clone(), item.req.game.clone(), item.req.meta.clone());
                    let holds = tauri::async_runtime::spawn_blocking(move || install::holds(&db, &game, &s, &meta)).await.unwrap_or(install::Holds::Mod);
                    if holds != install::Holds::Mod {
                        remove_staging_later(&self.data, Some(staging.to_string_lossy().into_owned()));
                        return Ok(Installed::NoMod { later: holds == install::Holds::AddOn });
                    }
                }
                if let Some(picture) = picture {
                    if !picture.inner().is_finished() {
                        let step = install::InstallProgress { step: "Getting the preview picture".into(), ..lk(&last).clone() };
                        self.update_if(item.id, |i| i.state == ItemState::Installing, |i| i.progress = Some(step));
                        self.emit();
                    }
                    if let Ok(Some((bytes, ext))) = picture.await { let _ = std::fs::write(staging.join(format!("{}.{ext}", install::PREVIEW_STEM)), &bytes); }
                }
                staging
            }
        };
        let (db, data, game, meta, choose, s) = (self.db.clone(), self.data.clone(), item.req.game.clone(), item.req.meta.clone(), item.choose.clone(), staging.clone());
        let all = choose.is_empty() && install_all_parts(&db);
        let (report, start) = (self.reporter(item.id, last.clone()), lk(&last).clone());
        let outcome = tauri::async_runtime::spawn_blocking(move || install::with_progress(start, report, || {
            if all { install::place_all(&db, &data, &game, &s, &meta) } else { install::place(&db, &data, &game, &s, &meta, &choose) }
        })).await
            .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())))?;
        Ok(Installed::Placed(staging, outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gacha_core::queue::{AltFile, QueueRequest};
    use std::io::Write;

    /// A runner over a throwaway folder, and the events it sends.
    fn runner(root: &Path) -> (Arc<Runner>, Arc<Mutex<Vec<(String, serde_json::Value)>>>) {
        let mods = root.join("loader/Mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(root.join("loader/d3dx.ini"), "[Loader]\n").unwrap();
        let db = gacha_core::db::Db::memory().unwrap();
        let paths = gacha_core::games::GamePaths { importer_dir: Some(root.join("loader").to_string_lossy().into()), mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() };
        gacha_core::games::save_paths(&db, "ss", &paths).unwrap();
        let sent: Arc<Mutex<Vec<(String, serde_json::Value)>>> = Arc::default();
        let log = sent.clone();
        let r = Runner {
            send: Box::new(move |event, what| lk(&log).push((event.into(), what))),
            data: root.join("data"), db: Arc::new(Mutex::new(db)), http: reqwest::Client::new(), queue: Arc::default(), pump: Arc::default(), cancel: Arc::default(),
            active: Mutex::default(), installing: AtomicUsize::new(0), last_emit: Mutex::new(Instant::now()),
        };
        (Arc::new(r), sent)
    }

    /// Queue a file, let it run to its message and return the row and the messages (text, bad).
    fn run(r: &Arc<Runner>, sent: &Mutex<Vec<(String, serde_json::Value)>>, file: AltFile, alternates: Vec<AltFile>) -> (QueueItem, Vec<(String, bool)>) {
        let meta = install::InstallMeta { name: Some("Coat".into()), ..Default::default() };
        let id = lk(&r.queue).add(QueueRequest { game: "ss".into(), file_id: file.file_id, file_name: file.file_name, md5: file.md5, meta, alternates, ..Default::default() }).id;
        tauri::async_runtime::block_on(async {
            for _ in 0..100 {
                r.tick();
                let _ = tokio::time::timeout(Duration::from_millis(200), r.pump.notified()).await;
                if lk(sent).iter().any(|(e, _)| e == events::TOAST) { break; }
            }
        });
        let item = lk(&r.queue).get(id).cloned().unwrap();
        let toasts = lk(sent).iter().filter(|(e, _)| e == events::TOAST).map(|(_, t)| (t["text"].as_str().unwrap().to_string(), t["bad"].as_bool().unwrap())).collect();
        (item, toasts)
    }

    /// Where the download of file `id` would lie, so the queue takes it from there instead of the internet.
    fn place_of(data: &Path, id: u64, name: &str) -> PathBuf {
        let dir = data.join("downloads/ss");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!("{id}-{name}"))
    }

    fn downloaded(data: &Path, id: u64, name: &str, files: &[(&str, &str)]) -> AltFile {
        let path = place_of(data, id, name);
        let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (f, text) in files {
            z.start_file(*f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        AltFile { file_id: id, file_name: name.into(), md5: Some(gacha_core::archive::md5_file(&path).unwrap()), ..Default::default() }
    }

    /// On a page whose first pick is a loader or a program, one click ends with the page's mod: one message, and nothing
    /// on the way that looks like an error.
    #[test]
    fn a_first_pick_without_a_mod_ends_with_the_mod() {
        let loader: &[(&str, &str)] = &[("MyMI/d3dx.ini", "[Loader]\ntarget = Game.exe\n"), ("MyMI/d3d11.dll", "x"), ("MyMI/Decompiler/cmd_Decompiler.exe", "x"),
            ("MyMI/ShaderFixes/mouse.ini", "[Constants]\n$x = 1\n"), ("MyMI/ShaderFixes/12c3af9e5df8f22e-vs_replace.txt", "x")];
        let program: &[(&str, &str)] = &[("fix all/fix_all.exe", "x"), ("fix all/readme.txt", "x")];
        for (name, first) in [("mymi.zip", loader), ("fix_all.zip", program)] {
            let t = tempfile::tempdir().unwrap();
            let (r, sent) = runner(t.path());
            let first = downloaded(&r.data, 1, name, first);
            let coat = downloaded(&r.data, 2, "coat.zip", &[("Coat/coat.ini", "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n"), ("Coat/Coat.ib", "x")]);
            let (item, toasts) = run(&r, &sent, first, vec![coat]);
            assert!(matches!(&item.state, ItemState::Done { mod_ids } if mod_ids.len() == 1), "{:?}", item.state);
            assert_eq!((item.skipped, item.elsewhere, item.next), (vec![name.to_string()], None, None));
            assert_eq!(toasts, [(format!("Installed Coat. Skipped {name}, which had no mod in it"), false)]);
            let sent = lk(&sent);
            let states: Vec<&str> = sent.iter().filter(|(e, _)| e == events::QUEUE).map(|(_, q)| q["items"][0]["state"].as_str().unwrap()).collect();
            assert!(states.ends_with(&["done"]) && !states.contains(&"failed"), "{states:?}");
            assert!(!t.path().join("loader/ShaderFixes").exists() && mods_in(&t.path().join("loader/Mods")) == 1);
        }
    }

    /// A fix for a mod that nothing names waits in the list with the question, and nothing goes into Mods before the answer. The
    /// message after it says where it went and carries the backup for Undo.
    #[test]
    fn a_fix_waits_for_the_mod_it_is_for() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let body = "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\nvb0 = ResourceP\nvb1 = ResourceT\ndrawindexed = auto\n[ResourceCoat]\nfilename = Coat.ib\n[ResourceP]\nfilename = CoatP.buf\n[ResourceT]\nfilename = CoatT.buf\n";
        let coat = downloaded(&r.data, 2, "coat.zip", &[("Coat/coat.ini", body), ("Coat/Coat.ib", "x"), ("Coat/CoatP.buf", "x"), ("Coat/CoatT.buf", "x")]);
        run(&r, &sent, coat, vec![]);
        lk(&sent).clear();
        let fix = downloaded(&r.data, 5, "shorter.zip", &[("coat.ini", body)]);
        let meta = install::InstallMeta { name: Some("Shorter".into()), ..Default::default() };
        let id = lk(&r.queue).add(QueueRequest { game: "ss".into(), file_id: 5, file_name: fix.file_name, md5: fix.md5, meta, ..Default::default() }).id;
        let until = |done: &dyn Fn(&QueueItem) -> bool| tauri::async_runtime::block_on(async {
            for _ in 0..100 {
                r.tick();
                let _ = tokio::time::timeout(Duration::from_millis(200), r.pump.notified()).await;
                if lk(&r.queue).get(id).is_some_and(done) { break; }
            }
            lk(&r.queue).get(id).cloned().unwrap()
        });
        let item = until(&|i| matches!(i.state, ItemState::NeedsChoice { .. }));
        let ItemState::NeedsChoice { candidates, home: true, .. } = &item.state else { panic!("{:?}", item.state) };
        assert_eq!(candidates.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Coat", "As a separate mod"]);
        assert!(lk(&sent).iter().any(|(e, p)| e == events::VARIANTS_NEEDED && p["home"] == true) && mods_in(&t.path().join("loader/Mods")) == 1);
        let key = candidates[0].key.clone();
        r.update(id, |i| { i.choose = vec![key]; i.state = ItemState::Waiting; });
        let item = until(&|i| i.state.finished());
        assert!(matches!(&item.state, ItemState::Done { mod_ids } if mod_ids.len() == 1) && mods_in(&t.path().join("loader/Mods")) == 1, "{:?}", item.state);
        let sent = lk(&sent);
        let toast = &sent.iter().find(|(e, _)| e == events::TOAST).unwrap().1;
        assert_eq!((toast["text"].as_str(), toast["bad"].as_bool(), toast["undo"].is_string()), (Some("Shorter went into Coat. Undo it in the mod's details"), Some(false), true));
    }

    /// An archive that is broken on the page itself: the download is whole, so "Download it again" would lead nowhere.
    #[test]
    fn a_file_broken_on_the_page_says_so() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let path = place_of(&r.data, 3, "coat.zip");
        std::fs::write(&path, b"PK\x03\x04 and nothing that makes it a zip").unwrap();
        let file = AltFile { file_id: 3, file_name: "coat.zip".into(), md5: Some(gacha_core::archive::md5_file(&path).unwrap()), ..Default::default() };
        let (item, toasts) = run(&r, &sent, file, vec![]);
        assert_eq!(item.state, ItemState::Failed { message: UPLOADED_BROKEN.into() });
        assert_eq!(toasts, [(format!("Couldn't install Coat: {UPLOADED_BROKEN}"), true)]);
    }

    /// A mod from a .gmod file goes in off, also one that was on where it came from, and the window hears to leave it so.
    #[test]
    fn a_shared_mod_goes_in_off() {
        for was_on in [false, true] {
            let t = tempfile::tempdir().unwrap();
            let (r, sent) = runner(t.path());
            let coat = downloaded(&r.data, 5, "coat.zip", &[("Coat/coat.ini", "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n"), ("Coat/Coat.ib", "x")]);
            let setup = install::ModSetup { rel_path: "Coat".into(), enabled: was_on, ..Default::default() };
            let meta = install::InstallMeta { name: Some("Coat".into()), setups: vec![setup], ..Default::default() };
            lk(&r.queue).add(QueueRequest { game: "ss".into(), file_id: 5, file_name: coat.file_name, md5: coat.md5, meta, ..Default::default() });
            tauri::async_runtime::block_on(async {
                for _ in 0..100 {
                    r.tick();
                    let _ = tokio::time::timeout(Duration::from_millis(200), r.pump.notified()).await;
                    if lk(&sent).iter().any(|(e, _)| e == events::TOAST) { break; }
                }
            });
            let sent = lk(&sent);
            let toast = &sent.iter().find(|(e, _)| e == events::TOAST).unwrap().1;
            assert_eq!((toast["installed"].as_array().unwrap().len(), toast["asSent"].as_bool()), (1, Some(true)), "{toast}");
            assert!(t.path().join("loader/Mods/DISABLED Coat/coat.ini").is_file());
        }
    }

    /// How many mods lie in the Mods folder.
    fn mods_in(mods: &Path) -> usize { std::fs::read_dir(mods).unwrap().flatten().map(|g| std::fs::read_dir(g.path()).unwrap().count()).sum() }
}
