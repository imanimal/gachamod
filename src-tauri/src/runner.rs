//! The download queue runner: downloads waiting items (up to three at once), installs them one at a time, emits the
//! "queue" event on every change. Owner: ONLINE area (docs/spec.md, "Downloads").

use crate::state::AppState;
use gacha_core::db::Shared;
use gacha_core::model::{events, ModSource};
use gacha_core::queue::{self, Down, ItemState, PausedAt, Queue, QueueItem};
use gacha_core::{download, install, Error};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const MAX_DOWNLOADS: usize = 3;
/// Two archives unpack side by side, so a small mod doesn't wait for a huge one. Placing them stays one at a time (install.rs).
const MAX_INSTALLS: usize = 2;
/// How often a site that doesn't answer is asked whether it's back.
const ASK_EVERY: Duration = Duration::from_secs(30);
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

/// Where an item's download goes: `<data>/downloads/<game>/` and `<fileId>-<name>`. A file of another site has a number made from its
/// link, so two files with one name never share a .part.
pub fn download_target(data_dir: &Path, item: &QueueItem) -> (PathBuf, String) {
    let game = download::safe_file_name(&item.req.game);
    let name = if item.req.file_name.trim().is_empty() { "mod.zip".to_string() } else { item.req.file_name.clone() };
    let id = if item.req.file_id > 0 || item.req.url.is_empty() { item.req.file_id.to_string() } else { gacha_core::direct::short_id(&item.req.url) };
    (data_dir.join("downloads").join(game), download::safe_file_name(&format!("{id}-{name}")))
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

/// Stop a download for now, or keep one that waits for its turn from starting. What is here of it stays, and the row says how
/// much. False when there is nothing to stop.
pub fn pause(data_dir: &Path, cancel: &Mutex<HashSet<u64>>, item: &mut QueueItem) -> bool {
    let at = match item.state {
        ItemState::Downloading { received, total } => { lk(cancel).insert(item.id); PausedAt { received, total } }
        _ if item.paused.is_none() && item.to_download() => {
            let (dir, name) = download_target(data_dir, item);
            PausedAt { received: std::fs::metadata(download::part_path(&dir, &name)).map_or(0, |m| m.len()), total: (item.req.size > 0).then_some(item.req.size) }
        }
        _ => return false,
    };
    (item.state, item.paused, item.offline, item.progress) = (ItemState::Waiting, Some(at), None, None);
    true
}

/// How many downloads the last run left. The window takes it once (`queue_from_last_time`).
pub static FROM_LAST_TIME: AtomicU32 = AtomicU32::new(0);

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

const UPLOADED_BROKEN: &str = "The file on the mod's page is damaged, so downloading it again won't help. Pick another file on the mod's page";

/// The same without the page's checksum, so another try can bring it whole.
const BROKEN: &str = "The downloaded archive is damaged or incomplete. Press Retry to download it again";

/// An antivirus takes the file while it waits, or while it's unpacked.
const VANISHED: &str = "The downloaded file is gone. An antivirus may have taken it. Allow it there, then press Retry";

/// Words a player can act on.
fn readable(e: &Error) -> String {
    match e {
        // the site itself does answer, or the download would wait for it (`waits_for_site`)
        Error::Unreachable { site, .. } => format!("{site} is there, but the server with this file didn't answer. Press Retry in a few minutes, and the download goes on from where it stopped"),
        Error::RateLimited { site, wait } => format!("{site} is limiting downloads from this PC for a while. Press Retry in {wait}"),
        Error::Site { site, status: 404 | 410, .. } => format!("{site} doesn't have this file anymore. Pick another file on the mod's page"),
        Error::Site { site, status: status @ (408 | 500..=599), .. } => format!("{site} is busy (it answered {status}). Press Retry in a minute"),
        Error::Site { site, status: 200..=299, .. } => format!("{site}{A_PAGE}. Open the mod's page in your browser, download it there, then drop it on gachamod"),
        Error::Site { site, status, .. } => format!("{site}{REFUSED}{status}). Open the mod's page in your browser, download it there, then drop it on gachamod"),
        // the raw part is for the log
        other => match other.parts() {
            Some((said, raw)) => { gacha_core::logs::warn(format!("a download or install failed: {said}: {raw}")); said }
            None => other.to_string(),
        },
    }
}

/// The page to get a file from in the browser, for one the site refuses to send to gachamod. The row's button goes by these words too
/// (Downloads.tsx).
const REFUSED: &str = " refused this file (";
const A_PAGE: &str = " sent a web page instead of this file";
fn page_to_open(item: &QueueItem, message: &str) -> Option<String> {
    let page = item.req.meta.source.as_ref().map(|s| s.url.clone()).filter(|u| u.starts_with("https://"));
    (message.contains(REFUSED) || message.contains(A_PAGE)).then(|| page.or_else(|| (item.req.gb_mod_id > 0).then(|| format!("https://gamebanana.com/mods/{}", item.req.gb_mod_id)))
        .or_else(|| (item.req.file_id == 0 && item.req.url.starts_with("https://")).then(|| item.req.url.clone()))).flatten()
}

/// Whether a file from the same page was added after the one the mod had. Yes when nothing says so.
fn newer(had: &ModSource, new: Option<&ModSource>) -> bool {
    let Some(n) = new.filter(|n| n.mod_id == had.mod_id) else { return true };
    if n.file_id.is_some() && n.file_id == had.file_id { return false; }
    match (had.remote_updated, n.remote_updated) { (Some(h), Some(n)) => n > h, _ => true }
}

/// What a new download of the same file did about the files the mod lacked.
fn files_back(back: usize, of: usize) -> String {
    match (back, of) {
        (0, 1) => "The missing file isn't in the download either".into(),
        (0, _) => "The missing files aren't in the download either".into(),
        (1, 1) => "The missing file is back".into(),
        _ if back == of => format!("{of} missing files are back"),
        _ => format!("{back} of {of} missing files are back"),
    }
}

/// What an install run ended with.
enum Installed {
    Placed(PathBuf, install::InstallOutcome),
    /// The file gachamod picked is no mod of its own (a Blender file, or `later` an update that goes over the mod's own
    /// files) and the mod has other files to try.
    NoMod { later: bool },
}

/// Queue the file that holds a library some mod calls. False when none was found.
pub async fn fetch_library(http: &reqwest::Client, data: &Path, db: &Shared, queue: &Mutex<Queue>, w: &gacha_core::libraries::Wanted<'_>) -> bool {
    // one at a time: twenty mods that came in together need the same one
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    let key = gacha_core::libraries::key(w.ns);
    if lk(queue).items.iter().any(|i| i.req.game == w.game && !i.state.finished() && i.req.meta.library.as_deref() == Some(key.as_str())) { return true; }
    let Some(req) = gacha_core::libraries::find(http, data, w).await else { return false };
    gacha_core::logs::info(format!("{}: {} calls {}, which is in {}", w.game, w.needed_by, w.ns, req.file_name));
    let item = lk(queue).add(req);
    persist(db, &item);
    true
}

struct Runner {
    /// Sends an event to the window.
    send: Box<dyn Fn(&str, serde_json::Value) + Send + Sync>,
    data: PathBuf,
    db: Shared,
    http: reqwest::Client,
    /// For files of other sites than GameBanana (direct.rs).
    direct: reqwest::Client,
    queue: Arc<Mutex<Queue>>,
    pump: Arc<tokio::sync::Notify>,
    cancel: Arc<Mutex<HashSet<u64>>>,
    active: Mutex<HashSet<u64>>,
    /// Downloads that got no answer while their site did, and how much of each was here then.
    again: Mutex<HashMap<u64, u64>>,
    /// Installs that run now.
    installing: AtomicUsize,
    last_emit: Mutex<Instant>,
}

/// Started once from setup: loads the saved queue, clears old unpacked files, then runs the loop.
pub fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    let to = app.clone();
    let r = Arc::new(Runner {
        send: Box::new(move |event, what| if event == events::TOAST { crate::background::say(&to, what) } else { let _ = to.emit(event, what); }),
        data: st.data_dir.clone(),
        db: st.db.clone(),
        http: st.http.clone(),
        direct: st.direct.clone(),
        queue: st.queue.clone(),
        pump: st.pump.clone(),
        cancel: st.cancel.clone(),
        active: Mutex::new(HashSet::new()),
        again: Mutex::default(),
        installing: AtomicUsize::new(0),
        last_emit: Mutex::new(Instant::now() - EMIT_EVERY),
    });
    let loaded = queue::Queue::load(&r.db.lock().unwrap_or_else(|e| e.into_inner()));
    match loaded {
        Ok(q) => {
            FROM_LAST_TIME.store(q.items.iter().filter(|i| i.state == ItemState::Waiting && i.paused.is_none()).count() as u32, Ordering::SeqCst);
            *lk(&r.queue) = q;
        }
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
            // every change to the queue wakes this, and a site that has to be asked again; else the timeout is only a
            // fallback, so an idle app stays asleep
            let now = Instant::now();
            let next = lk(&r.queue).down.values().filter(|d| !d.asking).map(|d| d.ask_at.saturating_duration_since(now)).min();
            let _ = tokio::time::timeout(next.unwrap_or(ASK_EVERY).min(ASK_EVERY), r.pump.notified()).await;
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
        let (mut downloads, mut installs, mut ask, mut gone) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut waits = false;
        {
            let mut q = lk(&self.queue);
            let q = &mut *q;
            let mut active = lk(&self.active);
            let mut slots = MAX_DOWNLOADS.saturating_sub(active.len());
            let mut room = MAX_INSTALLS.saturating_sub(self.installing.load(Ordering::SeqCst));
            // two downloads never write the same .part at once
            let mut busy: HashSet<(PathBuf, String)> = q.items.iter()
                .filter(|i| matches!(i.state, ItemState::Downloading { .. }) && i.req.local_path.is_none())
                .map(|i| download_target(&self.data, i)).collect();
            let mut sites: HashSet<String> = HashSet::new();
            // two that go into one mod take turns in the order they came, so the one picked last wins
            let mut into: HashSet<u64> = q.items.iter().filter(|i| i.state == ItemState::Installing).flat_map(|i| i.pages()).collect();
            for item in q.items.iter_mut() {
                if item.state != ItemState::Waiting || item.paused.is_some() { continue; }
                if item.ready_to_install() || item.staging.is_some() {
                    if room > 0 && !item.pages().any(|p| into.contains(&p)) {
                        room -= 1;
                        into.extend(item.pages());
                        item.state = ItemState::Installing;
                        item.progress = None;
                        installs.push(item.clone());
                    }
                    continue;
                }
                // it was here and isn't any more: it's fetched again once, and the second time something takes it away
                if item.archive.take().is_some() && std::mem::replace(&mut item.vanished, true) { gone.push(item.clone()); continue; }
                // its site doesn't answer: it waits for that, and says so
                let site = download::site_of(&item.link());
                if q.down.contains_key(&site) {
                    if item.offline.as_ref() != Some(&site) { item.offline = Some(site.clone()); waits = true; }
                    sites.insert(site);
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
            // nobody waits for it any more: the next download finds out by itself
            q.down.retain(|site, d| d.asking || sites.contains(site));
            let now = Instant::now();
            for (site, d) in q.down.iter_mut().filter(|(_, d)| !d.asking && d.ask_at <= now) { d.asking = true; ask.push((site.clone(), d.url.clone())); }
        }
        for i in gone { self.fail(i.id, VANISHED.into(), &i, false); }
        for (site, url) in ask {
            let r = self.clone();
            tauri::async_runtime::spawn(async move { r.ask(&site, &url).await });
        }
        if downloads.is_empty() && installs.is_empty() {
            if waits { self.emit(); }
            return;
        }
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

    /// Whether the site of a link answers, asked the way its files are.
    async fn answers(&self, url: &str) -> bool { download::answers(if download::site_of(url) == "GameBanana" { &self.http } else { &self.direct }, url).await }

    /// Ask a site that didn't answer whether it's back. When it is, all that waited for it goes on.
    async fn ask(&self, site: &str, url: &str) {
        let back = self.answers(url).await;
        {
            let mut q = lk(&self.queue);
            if back { q.came_back(site); } else if let Some(d) = q.down.get_mut(site) { d.asking = false; d.ask_at = Instant::now() + ASK_EVERY; }
        }
        if back { gacha_core::logs::info(format!("{site} answers again, the downloads go on")); self.emit(); }
        self.pump.notify_one();
    }

    /// A download ended without an answer. Is it the connection, or only this file? Without a connection its site is down and it
    /// waits; with one it's tried once more from where it is. False: that didn't help either.
    async fn waits_for_site(&self, id: u64, url: &str, part: &Path) -> bool {
        let site = download::site_of(url);
        let known = lk(&self.queue).down.contains_key(&site);
        if known || !self.answers(url).await {
            if !known { gacha_core::logs::info(format!("{site} doesn't answer, its downloads wait for it")); }
            lk(&self.queue).down.entry(site).or_insert_with(|| Down { ask_at: Instant::now() + ASK_EVERY, asking: false, url: url.into() });
            return true;
        }
        let have = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
        lk(&self.again).insert(id, have).is_none_or(|before| have > before)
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
        let url = item.link();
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
                let (http, switch) = if item.req.file_id > 0 { (&self.http, Some(&download::GAMEBANANA)) } else { (&self.direct, None) };
                download::download_noting(http, &url, &dir, &name, switch, want_md5.as_deref(), move |rec, total| r.on_progress(id, rec, total), move |t| n.note(id, t)).await
            }
            None => Err(Error::Invalid("This download has no link anymore. Clear it from the list, then install the mod again from the mod's page".into())),
        };

        let part = download::part_path(&dir, &name);
        let waits = match &result {
            Err(e) if download::no_answer(e) && self.still_downloading(id) => self.waits_for_site(id, &url, &part).await,
            _ => false,
        };
        lk(&self.active).remove(&id);
        let cancelled = lk(&self.cancel).remove(&id);
        let live = !cancelled && self.still_downloading(id);
        match result {
            // paused just as it finished: Resume installs it
            Ok(d) if !live => if self.update_if(id, |i| i.state == ItemState::Waiting, |i| i.archive = Some(d.path.to_string_lossy().into_owned())).is_none() { remove_download(&self.data, &d.path) },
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
                    remove_download(&self.data, &part);
                }
            }
            Err(_) if waits => {
                self.update_if(id, |i| matches!(i.state, ItemState::Downloading { .. }), |i| i.state = ItemState::Waiting);
                self.emit();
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
        (self.send)(events::TOAST, serde_json::json!({ "text": text, "bad": true, "menu": crate::commands::online::from_menu(id), "failed": { "game": item.req.game, "item": id, "file": file, "page": page_to_open(item, &message) } }));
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
        // the file the mod had, for what to call this one
        let had = item.req.meta.replaces.as_deref().and_then(|m| gacha_core::library::get(&lk(&self.db), &item.req.game, m).ok()?.source);
        // the same file once more ("Download again"): what the mod lacks now, to say what came back
        let again = had.as_ref().is_some_and(|h| h.file_id.is_some() && item.req.meta.source.as_ref().is_some_and(|n| n.mod_id == h.mod_id && n.file_id == h.file_id));
        let lacked = if again { self.missing(&item).await } else { Vec::new() };
        let result = self.clone().install(&item).await;
        self.installing.fetch_sub(1, Ordering::SeqCst);
        match result {
            Ok(Installed::NoMod { later }) => {
                // the next file downloads from here; the one with no mod in it isn't worth keeping, one that follows is
                let installing = |i: &QueueItem| i.state == ItemState::Installing;
                if self.update_if(id, installing, |i| { i.try_next_file(later); }).is_some() && !later && !keep_archives(&self.db) {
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
                // nothing new went in (files that replaced a mod's own, or only a library the loader has): the notes say what happened
                let nothing = o.installed.is_empty() && o.shader_fixes.is_none() && !o.notes.is_empty();
                // a file that isn't a mod for the loader stays, for the button that shows it or puts it where it goes
                let keep = keep_archives(&self.db) || o.elsewhere.is_some();
                self.update(id, |i| {
                    i.staging = None;
                    i.choose.clear();
                    if !keep && i.req.local_path.is_none() { i.archive = None; }
                    i.elsewhere = o.elsewhere.clone();
                    i.note = (nothing && o.elsewhere.is_none()).then(|| o.notes.join(". "));
                    i.here = o.here;
                    i.next = o.next.clone();
                    i.state = ItemState::Done { mod_ids: shown.clone() };
                });
                if !keep && item.req.local_path.is_none() { if let Some(a) = archive { remove_download(&self.data, Path::new(&a)); } }
                // what goes over it (a new .ini for the game's last update) follows, now that its files are in
                if !shown.is_empty() {
                    if let Some(req) = item.follow_up(&ids) { let next = lk(&self.queue).add(req); persist(&self.db, &next); }
                    self.wake_waiting(&item.req.game, &o.installed);
                    let linked = item.req.meta.source.clone();
                    let (r, game) = (self.clone(), item.req.game.clone());
                    tauri::async_runtime::spawn(async move { r.fetch_libraries(&game, shown, linked).await });
                }
                self.emit();
                (self.send)(events::LIBRARY_CHANGED, serde_json::json!({ "game": item.req.game }));
                let back = if lacked.is_empty() { None } else { let still = self.missing(&item).await; Some(lacked.iter().filter(|f| !still.contains(f)).count()) };
                let name = o.installed.first().map(|m| m.name.clone()).filter(|_| o.installed.len() == 1).unwrap_or_else(|| item.name());
                let character = o.installed.first().and_then(|m| m.character.clone()).or_else(|| item.req.meta.character.clone());
                // one that has none of the mod's parts went in beside it, as a new mod
                let updated = item.req.meta.replaces.is_some() && !o.beside;
                let had = had.filter(|_| updated);
                let verb = if updated { "Updated" } else { "Installed" };
                let what = if o.bundle && o.installed.len() > 1 { format!("{} mods from {}", o.installed.len(), item.name()) }
                    else if o.installed.len() > 1 { format!("{} variants of {name}", o.installed.len()) } else { name };
                let character = if o.bundle { None } else { character };
                let downloaded = format!("Downloaded {what} again");
                let mut text = match character { Some(c) => format!("{verb} {what} for {c}"), None => format!("{verb} {what}") };
                // another version of the file, or the same one again, is no update
                let swapped = updated && !again && (item.req.swap || had.is_some_and(|h| !newer(&h, item.req.meta.source.as_ref())));
                if let Some(by) = item.req.meta.needed_by.as_deref().filter(|_| !nothing) { text = format!("Got {}, which {by} needs", item.name()); }
                if again { text = back.map_or(downloaded.clone(), |n| format!("{downloaded}. {}", files_back(n, lacked.len()))); }
                else if swapped { text = format!("Now using {}", item.req.file_name); }
                // the copy it took the place of waits in the trash for Undo (screens/library/afterInstall.ts)
                let replaced = o.installed.first().filter(|_| updated).and_then(|m| {
                    let old = gacha_core::library::trash_list(&lk(&self.db), &item.req.game).ok()?.into_iter().find(|t| t.mod_id == m.id && t.reason == "replaced")?;
                    Some(serde_json::json!({ "trash": old.id, "file": item.req.file_name, "how": if again { "again" } else if swapped { "swap" } else { "update" } }))
                });
                if nothing { text = o.notes.join(". "); }
                else if !o.notes.is_empty() { text = format!("{text}. {}", o.notes.join(". ")); }
                if !item.skipped.is_empty() { text = format!("{text}. Skipped {}, which had no mod in it", item.skipped.join(", ")); }
                // the toast opens the mod; a new one (not an update) is turned on by the UI first (library/afterInstall.ts)
                let open = o.installed.first().or(o.replaced_in.as_ref()).map(|m| serde_json::json!({ "game": item.req.game, "modId": m.id, "page": m.source.as_ref().map(|s| s.mod_id) }));
                let fresh: Vec<&String> = if !updated { ids.iter().collect() } else { Vec::new() };
                // from a .gmod file: a profile says whether it is on, or the player, never the window by itself
                let as_sent = !item.req.meta.setups.is_empty();
                // not a mod for the loader: the toast shows the file, or offers what gachamod can do with it (App.tsx)
                let elsewhere = o.elsewhere.as_ref().map(|_| serde_json::json!({ "item": id, "game": item.req.game, "file": item.archive.as_ref().or(item.req.local_path.as_ref()), "next": o.next }));
                (self.send)(events::TOAST, serde_json::json!({ "text": text, "bad": elsewhere.is_some() || back == Some(0), "open": open, "installed": fresh, "asSent": as_sent, "menu": crate::commands::online::from_menu(id), "reveal": o.shader_fixes, "elsewhere": elsewhere, "undo": o.undo, "replaced": replaced, "here": o.here.then_some(id) }));
            }
            // the file went while it was unpacked: `tick` fetches it again once
            Err(_) if item.req.local_path.is_none() && item.staging.is_none() && item.archive.as_deref().is_some_and(|a| !Path::new(a).exists()) => {
                self.update_if(id, |i| i.state == ItemState::Installing, |i| i.state = ItemState::Waiting);
                self.emit();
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
                self.fail(id, if as_uploaded { UPLOADED_BROKEN.into() } else if broken { BROKEN.into() } else { readable(&e) }, &item, false);
            }
        }
        self.pump.notify_one();
    }

    /// The files the mod this download replaces lacks right now.
    async fn missing(&self, item: &QueueItem) -> Vec<String> {
        let (db, game, id) = (self.db.clone(), item.req.game.clone(), item.req.meta.replaces.clone().unwrap_or_default());
        tauri::async_runtime::spawn_blocking(move || gacha_core::ini::missing_files(&db, &game, &id)).await.unwrap_or_default()
    }

    /// Libraries the new mods call that aren't here (RabbitFX, KatMatcapFX) are downloaded too, from the mod's page or wherever GameBanana has
    /// them (gacha-core libraries.rs). One nobody could find stays on the mod's card in Problems.
    async fn fetch_libraries(self: Arc<Self>, game: &str, mods: Vec<String>, page: Option<ModSource>) {
        for id in mods {
            let (db, g, i) = (self.db.clone(), game.to_string(), id.clone());
            let missing = tauri::async_runtime::spawn_blocking(move || gacha_core::ini::missing_libraries_shared(&db, &g, &i)).await.ok().and_then(|r| r.ok()).unwrap_or_default();
            if missing.is_empty() { continue; }
            let Ok(m) = gacha_core::library::get(&lk(&self.db), game, &id) else { continue };
            let source = m.source.clone().or_else(|| page.clone());
            for ns in missing {
                let w = gacha_core::libraries::Wanted { game, ns: &ns, needed_by: &m.name, source: source.as_ref(), pressed: false };
                if fetch_library(&self.http, &self.data, &self.db, &self.queue, &w).await { self.emit(); self.pump.notify_one(); }
            }
        }
    }

    /// Downloads whose files go into a mod that wasn't here go in now that it is.
    fn wake_waiting(&self, game: &str, new: &[gacha_core::model::ModEntry]) {
        let pages: Vec<u64> = new.iter().filter_map(|m| m.source.as_ref()).map(|s| s.mod_id).filter(|i| *i > 0).collect();
        let woken: Vec<QueueItem> = lk(&self.queue).items.iter_mut().filter(|i| i.req.game == game && i.waited_for(&pages)).map(|i| { i.again(); i.clone() }).collect();
        for i in &woken { persist(&self.db, i); }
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
                    .ok_or_else(|| Error::Invalid(VANISHED.into()))?;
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
                // one the player picked that goes over the page's main file, which isn't here: that one first
                if let Some(main) = &item.req.main {
                    let (s, db, game, meta) = (staging.clone(), self.db.clone(), item.req.game.clone(), item.req.meta.clone());
                    if tauri::async_runtime::spawn_blocking(move || install::over_its_main(&db, &game, &s, &meta)).await.unwrap_or(false) {
                        remove_staging_later(&self.data, Some(staging.to_string_lossy().into_owned()));
                        self.update_if(item.id, |i| i.state == ItemState::Installing, |i| i.req.alternates = vec![main.clone()]);
                        return Ok(Installed::NoMod { later: true });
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
            data: root.join("data"), db: Arc::new(Mutex::new(db)), http: reqwest::Client::new(), direct: reqwest::Client::new(), queue: Arc::default(), pump: Arc::default(), cancel: Arc::default(),
            active: Mutex::default(), again: Mutex::default(), installing: AtomicUsize::new(0), last_emit: Mutex::new(Instant::now()),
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
        said(&sent);
        let sent = lk(&sent);
        let toast = &sent.iter().find(|(e, _)| e == events::TOAST).unwrap().1;
        assert_eq!((toast["text"].as_str(), toast["bad"].as_bool(), toast["undo"].is_string()), (Some("Shorter went into Coat. Undo it in the mod's details"), Some(false), true));
    }

    /// Textures the player picked on a page whose mod isn't here bring that mod: it goes in first, and they go over it. Textures for the
    /// mod of another page wait, and go in by themselves once that one is there.
    #[test]
    fn textures_go_in_with_their_mod() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let ini = "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\nps-t0 = ResourceBody\n[ResourceCoat]\nfilename = Coat.ib\n[ResourceBody]\nfilename = CoatBody.dds\n";
        let coat = downloaded(&r.data, 2, "coat.zip", &[("Coat/coat.ini", ini), ("Coat/Coat.ib", "x"), ("Coat/CoatBody.dds", "white")]);
        let red = downloaded(&r.data, 5, "red.zip", &[("CoatBody.dds", "red")]);
        let blue = downloaded(&r.data, 6, "blue.zip", &[("CoatBody.dds", "blue")]);
        let meta = |name: &str, page: u64| install::InstallMeta { name: Some(name.into()), source: Some(gacha_core::model::ModSource { site: "gamebanana".into(), mod_id: page, ..Default::default() }), ..Default::default() };
        let add = |f: &AltFile, meta: install::InstallMeta, main: Option<AltFile>| lk(&r.queue).add(QueueRequest { game: "ss".into(), gb_mod_id: meta.source.as_ref().unwrap().mod_id, file_id: f.file_id, file_name: f.file_name.clone(), md5: f.md5.clone(), meta, main, ..Default::default() }).id;
        let until = |done: &dyn Fn(&Queue) -> bool| tauri::async_runtime::block_on(async {
            for _ in 0..100 { r.tick(); let _ = tokio::time::timeout(Duration::from_millis(200), r.pump.notified()).await; if done(&lk(&r.queue)) { return; } }
            panic!("{:?}", lk(&r.queue).items);
        });
        let body = || std::fs::read_to_string(walk(&t.path().join("loader/Mods"), "CoatBody.dds").unwrap()).unwrap();
        // for the mod of page 7, which isn't here
        let needs = vec![install::NeededMod { id: 7, name: "Coat".into(), required: true }];
        let waits = add(&blue, install::InstallMeta { needs, ..meta("Blue", 8) }, None);
        until(&|q| q.get(waits).is_some_and(|i| i.state.finished()));
        assert!(lk(&r.queue).get(waits).unwrap().elsewhere.as_deref().is_some_and(|l| l.contains("a mod you don't have")));
        lk(&sent).clear();
        // on its own page: the main file goes in first
        add(&red, install::InstallMeta { others: true, ..meta("Coat", 7) }, Some(coat));
        until(&|q| q.items.len() == 3 && q.items.iter().all(|i| i.state.finished() && i.elsewhere.is_none()));
        assert_eq!(mods_in(&t.path().join("loader/Mods")), 1);
        assert_eq!(body(), "red", "the one the player picked last wins");
        let said: Vec<String> = lk(&sent).iter().filter(|(e, _)| e == events::TOAST).map(|(_, t)| t["text"].as_str().unwrap().to_string()).collect();
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(said[0].starts_with("Installed Coat") && said[1..].iter().all(|s| s.starts_with("Replaced CoatBody.dds in Coat")), "{said:?}");
    }

    fn walk(dir: &Path, name: &str) -> Option<PathBuf> {
        std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find_map(|p| if p.is_dir() { walk(&p, name) } else { (p.file_name()? == name).then_some(p) })
    }

    /// A server for one file that hangs up on everybody until `up`, on a port of its own.
    fn site(body: &'static [u8]) -> (String, Arc<std::sync::atomic::AtomicBool>, Arc<Mutex<Vec<String>>>) {
        use std::io::{BufRead, BufReader};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let (up, asked): (Arc<std::sync::atomic::AtomicBool>, Arc<Mutex<Vec<String>>>) = Default::default();
        let (on, log) = (up.clone(), asked.clone());
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            let mut lines = BufReader::new(s.try_clone().unwrap()).lines().map_while(std::result::Result::ok);
            let first = lines.next().unwrap_or_default();
            for l in lines { if l.is_empty() { break; } }
            lk(&log).push(first.split(' ').take(2).collect::<Vec<_>>().join(" "));
            if !on.load(Ordering::SeqCst) { continue; }
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            if !first.starts_with("HEAD") { let _ = s.write_all(body); }
        });
        (format!("http://{addr}"), up, asked)
    }

    fn zip_of(files: &[(&str, &str)]) -> &'static [u8] {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (f, text) in files {
            z.start_file(*f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        Box::leak(z.finish().unwrap().into_inner().into_boxed_slice())
    }

    /// The message comes a moment after the row is done.
    fn said(sent: &Mutex<Vec<(String, serde_json::Value)>>) {
        for _ in 0..200 { if lk(sent).iter().any(|(e, _)| e == events::TOAST) { return; } std::thread::sleep(Duration::from_millis(10)); }
    }

    /// The runner's loop without its waiting, until `done`.
    fn turn(r: &Arc<Runner>, done: impl Fn(&Queue) -> bool) {
        tauri::async_runtime::block_on(async {
            for _ in 0..400 { r.tick(); let _ = tokio::time::timeout(Duration::from_millis(50), r.pump.notified()).await; if done(&lk(&r.queue)) { return; } }
            panic!("{:?}", lk(&r.queue).items);
        });
    }

    /// Asks GameBanana: `cargo test -p gachamod --lib brings_its_libraries -- --ignored --nocapture`. A mod that calls one library from its own
    /// page and one from a tool page its text links to: both come by themselves, once.
    #[test]
    #[ignore]
    fn a_mod_brings_its_libraries() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let loader = t.path().join("loader");
        let paths = gacha_core::games::GamePaths { importer_dir: Some(loader.to_string_lossy().into()), mods_dir: Some(loader.join("Mods").to_string_lossy().into()), ..Default::default() };
        gacha_core::games::save_paths(&lk(&r.db), "zzz", &paths).unwrap();
        for n in ["Coat", "Coat two"] {
            let from = t.path().join(n);
            std::fs::create_dir_all(&from).unwrap();
            std::fs::write(from.join("coat.ini"), "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\nrun = CommandList\\KatMatcapFX\\Clear\nrun = CommandList\\KatJiggerPhysic\\DispatchBegin\ndrawindexed = auto\n").unwrap();
            let source = ModSource { site: "gamebanana".into(), mod_id: 732787, file_id: Some(1946232), url: "https://gamebanana.com/mods/732787".into(), ..Default::default() };
            lk(&r.queue).add(QueueRequest { game: "zzz".into(), local_path: Some(from.to_string_lossy().into()), meta: install::InstallMeta { name: Some(n.into()), character: Some("Phoenix Reffaella".into()), source: Some(source), again: true, ..Default::default() }, ..Default::default() });
        }
        turn(&r, |q| q.items.len() >= 4 && q.items.iter().all(|i| i.state.finished()));
        std::thread::sleep(Duration::from_secs(3));
        let mods = gacha_core::library::list(&lk(&r.db), "zzz").unwrap();
        for m in &mods { println!("{} | {} | {:?} | {:?} | on {} | {:?}", m.rel_path, m.name, m.character, m.library, m.enabled, m.notes); }
        for (_, w) in lk(&sent).iter().filter(|(e, _)| e == events::TOAST) { println!("{}", w["text"]); }
        let mut libs: Vec<&str> = mods.iter().filter_map(|m| m.library.as_deref()).collect();
        libs.sort_unstable();
        assert_eq!((libs, mods.len(), lk(&r.queue).items.len()), (vec!["KatJiggerPhysic", "KatMatcapFX"], 4, 4));
    }

    /// The connection goes with a queue full of downloads: nothing fails and nothing more starts, one question finds out when it's
    /// back, and then all go in by themselves.
    #[test]
    fn without_a_connection_downloads_wait_and_go_on() {
        download::SECOND.store(2, Ordering::Relaxed);
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let body = zip_of(&[("Coat/coat.ini", "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n"), ("Coat/Coat.ib", "x")]);
        let (at, up, asked) = site(body);
        let ids: Vec<u64> = (0..6).map(|n| lk(&r.queue).add(QueueRequest { game: "ss".into(), url: format!("{at}/dl/{n}.zip"), file_name: format!("{n}.zip"), meta: install::InstallMeta { name: Some(format!("Coat {n}")), ..Default::default() }, ..Default::default() }).id).collect();
        turn(&r, |q| q.items.iter().all(|i| i.offline.is_some()));
        assert!(lk(&r.queue).items.iter().all(|i| i.state == ItemState::Waiting && i.offline.as_deref() == Some("127.0.0.1")));
        assert!(!lk(&sent).iter().any(|(e, _)| e == events::TOAST), "nothing is said to have failed");
        let started: HashSet<String> = lk(&asked).iter().filter(|l| l.starts_with("GET")).cloned().collect();
        assert_eq!(started.len(), MAX_DOWNLOADS, "{started:?}");
        // still away: the next question isn't due, and one that is changes nothing
        lk(&asked).clear();
        for _ in 0..5 { r.tick(); }
        assert!(lk(&asked).is_empty());
        lk(&r.queue).ask_now();
        turn(&r, |q| q.down.values().all(|d| !d.asking && d.ask_at > Instant::now()));
        assert_eq!(*lk(&asked), ["HEAD /"]);
        assert!(lk(&r.queue).items.iter().all(|i| i.offline.is_some()));
        // back
        up.store(true, Ordering::SeqCst);
        lk(&r.queue).ask_now();
        turn(&r, |q| q.items.iter().all(|i| matches!(i.state, ItemState::Done { .. })));
        assert!(lk(&r.queue).down.is_empty());
        assert_eq!(ids.len(), mods_in(&t.path().join("loader/Mods")));
    }

    /// The site is there and one file isn't sent: that one fails, with what to press, and the others aren't held up.
    #[test]
    fn a_file_that_never_comes_fails_by_itself() {
        download::SECOND.store(2, Ordering::Relaxed);
        let t = tempfile::tempdir().unwrap();
        let (r, _) = runner(t.path());
        // answers the question, hangs up on the file
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            let head: Vec<String> = std::io::BufRead::lines(std::io::BufReader::new(s.try_clone().unwrap())).map_while(std::result::Result::ok).take_while(|l| !l.is_empty()).collect();
            if head[0].starts_with("HEAD") { let _ = s.write_all(b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); }
        });
        let id = lk(&r.queue).add(QueueRequest { game: "ss".into(), url: format!("http://{at}/a.zip"), file_name: "a.zip".into(), ..Default::default() }).id;
        turn(&r, |q| q.get(id).unwrap().state.finished());
        let q = lk(&r.queue);
        assert!(matches!(&q.get(id).unwrap().state, ItemState::Failed { message } if message.contains("Press Retry")), "{:?}", q.items);
        assert!(q.down.is_empty());
    }

    /// Pause keeps what is here, over a restart too, and Resume asks the server for the rest only.
    #[test]
    fn a_paused_download_goes_on_where_it_stopped() {
        use std::io::{BufRead, BufReader};
        let t = tempfile::tempdir().unwrap();
        let (r, _) = runner(t.path());
        let ini = format!("[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n;{}", (0..60_000u32).map(|n| format!("{:x}", n.wrapping_mul(2_654_435_761))).collect::<String>());
        let body = zip_of(&[("Coat/coat.ini", &ini), ("Coat/Coat.ib", "x")]);
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let starts: Arc<Mutex<Vec<usize>>> = Arc::default();
        let log = starts.clone();
        std::thread::spawn(move || for mut s in l.incoming().flatten() {
            let head: Vec<String> = BufReader::new(s.try_clone().unwrap()).lines().map_while(std::result::Result::ok).take_while(|l| !l.is_empty()).collect();
            let from: usize = head.iter().find_map(|l| l.to_lowercase().strip_prefix("range: bytes=")?.trim_end_matches('-').parse().ok()).unwrap_or(0);
            lk(&log).push(from);
            let rest = &body[from..];
            let _ = write!(s, "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if from > 0 { "206 Partial Content" } else { "200 OK" }, rest.len());
            for c in rest.chunks(16 << 10) { if s.write_all(c).is_err() { break; } if from == 0 { std::thread::sleep(Duration::from_millis(30)); } }
        });
        let id = lk(&r.queue).add(QueueRequest { game: "ss".into(), url: format!("http://{at}/a.zip"), file_name: "a.zip".into(), size: body.len() as u64, ..Default::default() }).id;
        turn(&r, |q| matches!(q.get(id).unwrap().state, ItemState::Downloading { received, .. } if received > 60_000));
        assert!(pause(&r.data, &r.cancel, lk(&r.queue).get_mut(id).unwrap()));
        for _ in 0..40 { r.tick(); std::thread::sleep(Duration::from_millis(5)); }
        let row = lk(&r.queue).get(id).cloned().unwrap();
        let had = row.paused.unwrap();
        assert!(row.state == ItemState::Waiting && had.received > 60_000 && had.total == Some(body.len() as u64), "{row:?}");
        assert!(!pause(&r.data, &r.cancel, lk(&r.queue).get_mut(id).unwrap()), "paused already");
        assert_eq!(*lk(&starts), [0], "nothing starts it again");
        // the row is saved as it is, and gachamod starts again
        persist(&r.db, &row);
        let again = Queue::load(&lk(&r.db)).unwrap();
        assert_eq!(again.items[0].paused, Some(had));
        *lk(&r.queue) = again;
        while !lk(&r.active).is_empty() { std::thread::sleep(Duration::from_millis(5)); }
        lk(&r.queue).get_mut(id).unwrap().paused = None;
        turn(&r, |q| q.get(id).unwrap().state.finished());
        assert!(matches!(lk(&r.queue).get(id).unwrap().state, ItemState::Done { .. }), "{:?}", lk(&r.queue).items);
        let starts = lk(&starts);
        assert!(starts.len() == 2 && starts[1] >= had.received as usize, "{starts:?}");
    }

    /// An antivirus takes the finished file before it's installed: it comes once more by itself, and then the row says what happened.
    #[test]
    fn a_file_that_vanishes_is_fetched_again_once() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let (at, up, asked) = site(zip_of(&[("Coat/coat.ini", "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n"), ("Coat/Coat.ib", "x")]));
        up.store(true, Ordering::SeqCst);
        let id = lk(&r.queue).add(QueueRequest { game: "ss".into(), url: format!("{at}/a.zip"), file_name: "a.zip".into(), meta: install::InstallMeta { name: Some("Coat".into()), ..Default::default() }, ..Default::default() }).id;
        // it takes every one that comes
        let taken = |r: &Arc<Runner>| { let mut q = lk(&r.queue); let i = q.get_mut(id).unwrap(); if let Some(a) = &i.archive { let _ = std::fs::remove_file(a); } };
        tauri::async_runtime::block_on(async {
            for _ in 0..200 { taken(&r); r.tick(); let _ = tokio::time::timeout(Duration::from_millis(20), r.pump.notified()).await; if lk(&r.queue).get(id).unwrap().state.finished() { break; } }
        });
        assert_eq!(lk(&r.queue).get(id).unwrap().state, ItemState::Failed { message: VANISHED.into() });
        said(&sent);
        assert_eq!(lk(&asked).len(), 2);
        assert!(lk(&sent).iter().any(|(e, t)| e == events::TOAST && t["text"] == format!("Couldn't install Coat: {VANISHED}")));
        // allowed there, Retry brings it
        lk(&r.queue).get_mut(id).unwrap().again();
        turn(&r, |q| q.get(id).unwrap().state.finished());
        assert!(matches!(lk(&r.queue).get(id).unwrap().state, ItemState::Done { .. }));
    }

    /// "Use this file" on another version of a mod says which file is in use now, and only a newer one is an update.
    #[test]
    fn an_older_file_is_no_update() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let files: &[(&str, &str)] = &[("Coat/coat.ini", "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n"), ("Coat/Coat.ib", "x")];
        let mut had: Option<String> = None;
        // the last one is newer, and the player picked it from the page's files
        for (id, name, added, says) in [(5, "coat.zip", 500, "Installed Coat"), (4, "skirtless.zip", 400, "Now using skirtless.zip"), (6, "coat_2.zip", 600, "Updated Coat"), (6, "coat_2.zip", 600, "Downloaded Coat again"), (7, "red.zip", 700, "Now using red.zip")] {
            lk(&sent).clear();
            if says == "Updated Coat" { gacha_core::library::set_enabled(&lk(&r.db), "ss", had.as_slice(), true).unwrap(); }
            let f = downloaded(&r.data, id, name, files);
            let source = ModSource { site: "gamebanana".into(), mod_id: 7, file_id: Some(id), remote_updated: Some(added), ..Default::default() };
            let meta = install::InstallMeta { name: Some("Coat".into()), source: Some(source), replaces: had.clone(), ..Default::default() };
            let row = lk(&r.queue).add(QueueRequest { game: "ss".into(), gb_mod_id: 7, file_id: id, file_name: f.file_name, md5: f.md5, meta, swap: id == 7, ..Default::default() }).id;
            turn(&r, |q| q.get(row).unwrap().state.finished());
            if let ItemState::Done { mod_ids } = &lk(&r.queue).get(row).unwrap().state { had = mod_ids.first().cloned(); }
            said(&sent);
            let sent = lk(&sent);
            let message = &sent.iter().find(|(e, _)| e == events::TOAST).unwrap().1;
            assert_eq!(message["text"], says);
            let how = [("Now using", "swap"), ("Updated", "update"), ("Downloaded", "again")].iter().find(|(s, _)| says.starts_with(s)).map(|h| h.1);
            assert_eq!(message["replaced"]["how"].as_str(), how, "{says}");
            // Undo of an update: the version from before is back and on, as it was
            if says == "Updated Coat" {
                let d = lk(&r.db);
                let now = || { let m = gacha_core::library::get(&d, "ss", had.as_ref().unwrap()).unwrap(); (m.source.unwrap().file_id, m.enabled) };
                assert_eq!(now(), (Some(6), true));
                gacha_core::library::trash_restore(&d, message["replaced"]["trash"].as_i64().unwrap()).unwrap();
                assert_eq!(now(), (Some(4), true));
                let other = gacha_core::library::trash_list(&d, "ss").unwrap().into_iter().find(|t| t.reason == "replaced").unwrap();
                gacha_core::library::trash_restore(&d, other.id).unwrap();
                assert_eq!(now(), (Some(6), true));
            }
            if id != 7 { continue; }
            // Undo gives the copy it took the place of back, and that one can come back too
            let d = lk(&r.db);
            let file = || gacha_core::library::get(&d, "ss", had.as_ref().unwrap()).unwrap().source.unwrap().file_id;
            assert_eq!((file(), &message["replaced"]["file"]), (Some(7), &serde_json::json!("red.zip")));
            gacha_core::library::trash_restore(&d, message["replaced"]["trash"].as_i64().unwrap()).unwrap();
            assert_eq!(file(), Some(6));
            let other = gacha_core::library::trash_list(&d, "ss").unwrap().into_iter().find(|t| t.reason == "replaced").unwrap();
            gacha_core::library::trash_restore(&d, other.id).unwrap();
            assert_eq!(file(), Some(7));
        }
    }

    /// An add-on sent as an update: the message says what went in and that the mod stays, and the window turns the new one on.
    #[test]
    fn an_add_on_sent_as_an_update_is_a_new_mod() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let coat: &[(&str, &str)] = &[("Coat/coat.ini", "[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n"), ("Coat/Coat.ib", "x")];
        let icons: &[(&str, &str)] = &[("Icons/icons.ini", "[TextureOverrideIcon]\nhash = 24d78191\nthis = ResourceIcon\n[ResourceIcon]\nfilename = icon.dds\n"), ("Icons/icon.dds", "x")];
        let mut had: Option<String> = None;
        for (id, name, files, says) in [(5, "coat.zip", coat, "Installed Coat"), (6, "icons.zip", icons, "Installed Coat. Coat stays as it was, because this file has none of the mod's parts")] {
            lk(&sent).clear();
            let f = downloaded(&r.data, id, name, files);
            let source = ModSource { site: "gamebanana".into(), mod_id: 7, file_id: Some(id), remote_updated: Some(id as i64 * 100), ..Default::default() };
            let meta = install::InstallMeta { name: Some("Coat".into()), source: Some(source), replaces: had.clone(), ..Default::default() };
            let row = lk(&r.queue).add(QueueRequest { game: "ss".into(), gb_mod_id: 7, file_id: id, file_name: f.file_name, md5: f.md5, meta, ..Default::default() }).id;
            turn(&r, |q| q.get(row).unwrap().state.finished());
            let ItemState::Done { mod_ids } = lk(&r.queue).get(row).unwrap().state.clone() else { panic!("{name}") };
            said(&sent);
            let message = lk(&sent).iter().find(|(e, _)| e == events::TOAST).unwrap().1.clone();
            assert_eq!((message["text"].as_str().unwrap(), message["replaced"].is_null(), message["installed"].as_array().unwrap().len()), (says, true, 1));
            assert_ne!(Some(&mod_ids[0]), had.as_ref());
            had = mod_ids.first().cloned();
        }
        assert_eq!(gacha_core::library::list(&lk(&r.db), "ss").unwrap().len(), 2);
    }

    /// "Download again" says whether the files that were gone are back, never only which file is in use.
    #[test]
    fn a_new_download_says_what_came_back() {
        let t = tempfile::tempdir().unwrap();
        let (r, sent) = runner(t.path());
        let ini = "[TextureOverrideCoat]\nhash = 0011aabb\nvb0 = ResourcePosition\nib = ResourceCoat\nps-t0 = ResourceLook\n\
            [ResourcePosition]\nfilename = CoatPosition.buf\n[ResourceCoat]\nfilename = Coat.ib\n[ResourceLook]\nfilename = Coat.dds\n";
        // its author never put Coat.dds in
        let files: &[(&str, &str)] = &[("Coat/coat.ini", ini), ("Coat/CoatPosition.buf", "x"), ("Coat/Coat.ib", "x")];
        let mut had: Option<String> = None;
        for (gone, says, bad) in [(&[][..], "Installed Coat", false), (&["CoatPosition.buf", "Coat.ib"][..], "Downloaded Coat again. 2 of 3 missing files are back", false), (&[][..], "Downloaded Coat again. The missing file isn't in the download either", true)] {
            if let Some(id) = &had { let dir = gacha_core::library::get(&lk(&r.db), "ss", id).unwrap().path; for f in gone { std::fs::remove_file(Path::new(&dir).join(f)).unwrap(); } }
            lk(&sent).clear();
            let f = downloaded(&r.data, 5, "coat.zip", files);
            let source = ModSource { site: "gamebanana".into(), mod_id: 7, file_id: Some(5), remote_updated: Some(500), ..Default::default() };
            let meta = install::InstallMeta { name: Some("Coat".into()), source: Some(source), replaces: had.clone(), ..Default::default() };
            let row = lk(&r.queue).add(QueueRequest { game: "ss".into(), gb_mod_id: 7, file_id: 5, file_name: f.file_name, md5: f.md5, meta, ..Default::default() }).id;
            turn(&r, |q| q.get(row).unwrap().state.finished());
            if let ItemState::Done { mod_ids } = &lk(&r.queue).get(row).unwrap().state { had = mod_ids.first().cloned(); }
            said(&sent);
            let sent = lk(&sent);
            let toast = &sent.iter().find(|(e, _)| e == events::TOAST).unwrap().1;
            assert_eq!((toast["text"].as_str().unwrap(), toast["bad"].as_bool().unwrap()), (says, bad));
        }
        assert_eq!([files_back(1, 1), files_back(8, 8), files_back(0, 8)], ["The missing file is back", "8 missing files are back", "The missing files aren't in the download either"]);
    }

    /// A page that refuses gachamod: the words say what to do, and the message brings the page along.
    #[test]
    fn a_refused_file_leads_to_its_page() {
        let source = ModSource { site: "gamebanana".into(), mod_id: 7, url: "https://gamebanana.com/mods/7".into(), ..Default::default() };
        let item = Queue::default().add(QueueRequest { gb_mod_id: 7, meta: install::InstallMeta { source: Some(source), ..Default::default() }, ..Default::default() });
        let said = readable(&Error::Site { site: "GameBanana".into(), status: 403, message: "x".into() });
        assert_eq!(said, "GameBanana refused this file (403). Open the mod's page in your browser, download it there, then drop it on gachamod");
        assert_eq!(page_to_open(&item, &said).as_deref(), Some("https://gamebanana.com/mods/7"));
        let busy = readable(&Error::Site { site: "GameBanana".into(), status: 503, message: "x".into() });
        assert_eq!((page_to_open(&item, &busy), busy.contains("Press Retry in a minute")), (None, true));
        // Windows' own words stay in the log
        assert_eq!(readable(&Error::Io(std::io::Error::other("The directory is not empty. (os error 145)"))), "Windows couldn't read or write a file. Try again");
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
