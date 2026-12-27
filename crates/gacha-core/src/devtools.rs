//! Tools for mod makers and troubleshooting: 3DMigoto's log, the shader cache, frame analysis dumps, reloading mods
//! in game. Owner: SYSTEM area (docs/spec.md, "Tools").
//!
//! Reloading: 3DMigoto has no way to be told from outside that files changed. It reloads on its reload key (d3dx.ini
//! `reload_config`, F10 as the loaders ship it) and only reads keys while the game window is in front. A change made
//! in gachamod's window never takes the game's window: it waits (`waiting_games`, which the window shows) until the
//! player goes back to the game, where the watcher (`watch`) presses the key for them, or asks for a reload
//! (`reload_in_game`: a button, the "Reload mods in game" shortcut). A change made in the menu over the game reloads with
//! the menu open, where the game takes keys from there. With "Reload the game after each change" on (`AFTER_CHANGE`) the
//! game comes to the front after each change instead.
//!
//! Turning mods on and off is live (live.rs) and needs no reload. Fixes, new mods and other changes to files do.
//! gachamod makes it by itself only for what the player did in the menu over the game or asked to see there (`reloads`,
//! which also tells the windows), unless they turned that off ("<game>.autoReload" is "0", `auto_reload_on`). For
//! everything else, and where gachamod's keys don't reach the game, the window shows one steady "Press F10 in game" line until the game reloaded: live.rs counts the game's loads in d3dx_user.ini
//! (`live::loads`), and the watcher clears the line once that count moves.

use crate::db::{Db, Shared};
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub mod reloads;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderUse { pub path: Option<String>, pub files: u32, pub bytes: u64 }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevStatus {
    pub log: FolderUse,
    pub shader_cache: FolderUse,
    pub shader_fixes: FolderUse,
    /// FrameAnalysis-* folders in the importer folder.
    pub frame_dumps: FolderUse,
    pub d3dx_ini: Option<String>,
    pub d3dx_user_ini: Option<String>,
    /// The copy of d3dx_user.ini the last wipe kept, when it is still there.
    pub wiped_bak: Option<String>,
}

const LOG_FILE: &str = "d3d11_log.txt";
const WIPED_BAK: &str = "d3dx_user.ini.wiped.bak";

fn usage(paths: &[PathBuf]) -> (u32, u64) {
    let mut files = 0u32;
    let mut bytes = 0u64;
    for p in paths {
        for e in walkdir::WalkDir::new(p).into_iter().flatten() {
            if e.file_type().is_file() {
                files += 1;
                bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    (files, bytes)
}

fn frame_dump_dirs(importer: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(importer).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("frameanalysis")))
        .collect()
}

fn folder_use(dir: PathBuf) -> FolderUse {
    let (files, bytes) = if dir.exists() { usage(std::slice::from_ref(&dir)) } else { (0, 0) };
    FolderUse { path: Some(dir.to_string_lossy().into_owned()), files, bytes }
}

fn existing(p: PathBuf) -> Option<String> { p.is_file().then(|| p.to_string_lossy().into_owned()) }

pub fn status(db: &Db, game: &str) -> Result<DevStatus> { status_in(&crate::games::importer_dir(db, game)?) }

pub fn status_in(importer: &Path) -> Result<DevStatus> {
    let dumps = frame_dump_dirs(importer);
    let (files, bytes) = usage(&dumps);
    Ok(DevStatus {
        log: folder_use(importer.join(LOG_FILE)),
        shader_cache: folder_use(importer.join("ShaderCache")),
        shader_fixes: folder_use(importer.join("ShaderFixes")),
        frame_dumps: FolderUse { path: Some(importer.to_string_lossy().into_owned()), files, bytes },
        d3dx_ini: existing(importer.join("d3dx.ini")),
        d3dx_user_ini: existing(importer.join("d3dx_user.ini")),
        wiped_bak: existing(importer.join(WIPED_BAK)),
    })
}

/// The last `lines` lines of d3d11_log.txt.
pub fn log_tail(db: &Db, game: &str, lines: usize) -> Result<String> { log_tail_in(&crate::games::importer_dir(db, game)?, lines) }

/// The end of the log (at most the last 512 KB are read). Empty when there is no log yet.
pub fn log_tail_in(importer: &Path, lines: usize) -> Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let path = importer.join(LOG_FILE);
    let Ok(mut f) = std::fs::File::open(&path) else { return Ok(String::new()) };
    let len = f.metadata()?.len();
    let start = len.saturating_sub(512 * 1024);
    f.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(tail_lines(&String::from_utf8_lossy(&buf), lines.clamp(1, 5000), start > 0))
}

/// The last `n` lines of a text (dropping a cut-off first line when the text was read from the middle of a file).
pub fn tail_lines(text: &str, n: usize, cut: bool) -> String {
    let mut all: Vec<&str> = text.lines().collect();
    if cut && !all.is_empty() { all.remove(0); }
    let from = all.len().saturating_sub(n);
    all[from..].join("\n")
}

fn refuse_while_running(game: &str) -> Result<()> {
    if crate::launch::running(game) {
        let name = crate::games::def(game).map(|g| g.name).unwrap_or(game);
        return Err(Error::GameRunning(name.into()));
    }
    Ok(())
}

/// Delete what is in `dir`. A `dir` that is a link to another folder is left alone, and a link inside it goes as a
/// link, so nothing outside `dir` is ever deleted.
fn remove_contents(dir: &Path) -> Result<u64> {
    if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) { return Ok(0); }
    let (_, bytes) = usage(&[dir.to_path_buf()]);
    let Ok(rd) = std::fs::read_dir(dir) else { return Ok(0) };
    for e in crate::progress::each(rd.flatten().collect::<Vec<_>>()) {
        let p = e.path();
        // remove_dir_all takes a link to a folder away as a link, without going into it
        let folder = e.file_type().is_ok_and(|t| t.is_dir()) || std::fs::metadata(&p).is_ok_and(|m| m.is_dir());
        if folder { std::fs::remove_dir_all(&p)?; } else { std::fs::remove_file(&p)?; }
    }
    Ok(bytes)
}

/// Empty ShaderCache. Returns bytes freed.
pub fn clear_shader_cache(db: &Db, game: &str) -> Result<u64> { clear_shader_cache_in(&crate::games::importer_dir(db, game)?, game) }

pub fn clear_shader_cache_in(importer: &Path, game: &str) -> Result<u64> {
    refuse_while_running(game)?;
    remove_contents(&importer.join("ShaderCache"))
}

/// Send the FrameAnalysis-* folders to the Recycle Bin (they can be gigabytes, and someone may want one back).
/// Returns bytes freed.
pub fn clear_frame_dumps(db: &Db, game: &str) -> Result<u64> { clear_frame_dumps_in(&crate::games::importer_dir(db, game)?) }

pub fn clear_frame_dumps_in(importer: &Path) -> Result<u64> {
    let dumps = frame_dump_dirs(importer);
    let (_, bytes) = usage(&dumps);
    // tests delete for good, so they don't fill the Recycle Bin
    if cfg!(test) { for d in &dumps { std::fs::remove_dir_all(d)?; } } else { crate::recycle::to_recycle_bin(&dumps)?; }
    Ok(bytes)
}

/// Clear the d3dx_user.ini saved values for every mod (3DMigoto's wipe_user_config), after a backup.
/// Returns false when there was nothing to clear (no file, or no mod values in it; no backup is written then). A file
/// that is there but can't be read is an error, not "nothing to clear".
pub fn wipe_user_config(db: &Db, game: &str) -> Result<bool> { wipe_user_config_in(&crate::games::importer_dir(db, game)?, game) }

pub fn wipe_user_config_in(importer: &Path, game: &str) -> Result<bool> {
    use crate::error::IoAt;
    refuse_while_running(game)?;
    let path = importer.join("d3dx_user.ini");
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e).at(&path),
    };
    let out = without_mod_values(&text);
    if out == text { return Ok(false); }
    crate::xxmi::write_atomic(&importer.join(WIPED_BAK), text.as_bytes())?;
    crate::xxmi::write_atomic(&path, out.as_bytes())?;
    Ok(true)
}

/// Swap d3dx_user.ini with the copy kept as d3dx_user.ini.wiped.bak. The file in place now becomes the copy, so
/// nothing saved since the wipe is lost, and doing it again swaps back. When the second write fails, the first is put
/// back, so both files still hold what they did.
pub fn unwipe_user_config_in(importer: &Path, game: &str) -> Result<()> {
    use crate::error::IoAt;
    refuse_while_running(game)?;
    let path = importer.join("d3dx_user.ini");
    let bak = importer.join(WIPED_BAK);
    let saved = std::fs::read(&bak).at(&bak)?;
    let current = crate::xxmi::read_there(&path).at(&path)?;
    if current.as_deref() == Some(saved.as_slice()) { return Ok(()); }
    crate::xxmi::write_atomic(&path, &saved)?;
    let Some(current) = current else { return Ok(()) };
    if let Err(e) = crate::xxmi::write_atomic(&bak, &current) {
        let _ = crate::xxmi::write_atomic(&path, &current);
        return Err(e);
    }
    Ok(())
}

/// d3dx_user.ini without the `$\mods\...` lines; comments and the importer's own values stay.
pub fn without_mod_values(text: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    text.split(nl).filter(|l| !l.trim_start().to_lowercase().starts_with("$\\mods\\")).collect::<Vec<_>>().join(nl)
}

// ── reloading mods in game ──

/// The setting "Reload the game after each change": "1" brings the game to the front and presses its reload key after
/// each change. Off (the default) a change waits until the player goes back to the game or asks for a reload.
pub const AFTER_CHANGE: &str = "reload.afterChange";

/// "Reload the game after each change" is on.
pub fn after_change_on(db: &Db) -> bool { db.setting(AFTER_CHANGE).ok().flatten().as_deref() == Some("1") }

/// gachamod reloads a game's mods by itself when a change made in the menu over it needs that (`reloads`). On unless the
/// player turned it off ("<game>.autoReload" is "0"): then the menu tells them to press the key.
pub fn auto_reload_on(db: &Db, game: &str) -> bool { db.setting(&format!("{game}.autoReload")).ok().flatten().as_deref() != Some("0") }

/// After a change made in gachamod's window, once the database is free: live picks go to a game that is in front, and
/// wait for the others (`live::hold_sends`) unless "Reload the game after each change" brings the game forward. The
/// notes are for the caller's message.
pub fn after_change(db: &Shared) -> Vec<String> {
    let bring = db.lock().map(|d| after_change_on(&d)).unwrap_or(false);
    if bring { crate::live::flush_sends(db) } else { crate::live::hold_sends(db) }
}

static PENDING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn with_pending<T>(f: impl FnOnce(&mut HashSet<String>) -> T) -> Option<T> {
    PENDING.lock().ok().map(|mut g| f(g.get_or_insert_with(HashSet::new)))
}

/// Games where "Reload the game after each change" already tried to bring the game forward for the changes waiting
/// now, so a refusal from Windows isn't tried again every moment. A new change clears it.
static TRIED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn tried(game: &str) -> bool { TRIED.lock().map(|t| t.iter().any(|g| g == game)).unwrap_or(true) }

/// Note that a game's mod files changed (an install, a fix, an option). While the game runs the change waits for it to
/// reload mods: the window shows it, and the watcher started by `watch` presses the reload key when it is time
/// (`reloads::next`) for one made in the menu over the game, or brings the game forward with "Reload the game after each
/// change" on. Cheap; call it after every change.
pub fn mark_changed(game: &str) {
    from_menu(game);
    mark_behind(game);
}

/// The same for what nobody clicked just now (a download that finished, a repair at a scan): also with the menu open, the
/// game isn't reloaded for it.
pub(crate) fn mark_behind(game: &str) {
    reloads::with(game, |m| m.content = true);
    mark(game);
}

fn from_menu(game: &str) { reloads::with(game, |m| m.asked |= m.menu); }

/// Mods went on or off, and nothing else changed: on and off again needs no reload.
pub(crate) fn mark_toggled(game: &str) { from_menu(game); mark(game); }

/// The setting that keeps how long a game's last reload took (ms).
fn took_key(game: &str) -> String { format!("{game}.reloadTook") }

/// The watcher (`watch`), asleep between two looks.
static WATCHER: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
fn wake() { if let Some(t) = WATCHER.get() { t.unpark(); } }
/// Look at once which games run (one was just stopped).
pub fn look_now() { LOOK.store(true, std::sync::atomic::Ordering::Relaxed); wake(); }
static LOOK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The menu over a game opened or closed: closing it with changes waiting reloads at once.
pub fn menu_shows(game: &str, open: bool) { if open { crate::launch::loaded::menu_used(); } reloads::menu_shows(game, open); wake(); }

/// Mods whose files go somewhere else than Mods changed (placed.rs): the game sees that at its next start.
pub(crate) fn mark_placed(game: &str) {
    crate::placed::later(game);
    if crate::launch::running(game) { waits_for_start(game, true); }
}

fn mark(game: &str) {
    // a game that reads its mods only when it starts: its folder follows, and the change waits for the next start
    if crate::games::def(game).is_some_and(|g| g.paks()) {
        crate::paks::later(game);
        crate::placed::later(game);
        // one that switches mods while it runs says so when it couldn't (paks.rs)
        if !crate::paks::switches_live(game) { waits_for_start(game, true); }
        return;
    }
    with_pending(|p| { p.insert(game.to_string()); });
    if let Ok(mut m) = MARKED.lock() {
        m.retain(|(g, _)| g != game);
        m.push((game.to_string(), Instant::now()));
    }
    #[cfg(test)]
    MARKS.with(|l| l.borrow_mut().push((game.to_string(), Instant::now())));
    if let Ok(mut t) = TRIED.lock() { t.retain(|g| g != game); }
    tell_waiting(game);
    crate::shaders::later(game);
    crate::placed::later(game);
    wake();
}

// Games whose waiting changes gachamod loads itself, once, the next time the game is in front, whatever "Reload when
// you go back" says: a profile switch that left something for a reload. The player asked for the whole profile, and
// half of it in the game is worse than one reload.
crate::live::shared_list!(owed, String);

/// Changes of this game wait for a reload. (Tests: ones this thread made, since the list is every thread's.)
pub fn changes_wait(game: &str) -> bool {
    #[cfg(test)]
    { MARKS.with(|l| l.borrow().iter().any(|(g, _)| g == game)) }
    #[cfg(not(test))]
    { with_pending(|p| p.contains(game)).unwrap_or(false) }
}

/// gachamod reloads this game once for the changes that wait now (`owed`).
pub fn owe_reload(game: &str) {
    owed(|l| if !l.iter().any(|g| g == game) { l.push(game.to_string()); });
}

/// One reload of this game is still owed.
pub fn reload_owed(game: &str) -> bool { owed(|l| l.iter().any(|g| g == game)) }

/// The changed files of a game were loaded, or the game closed.
/// Changes of a game that reads its mods when it starts wait for the next start, or they are in the running game after all.
pub(crate) fn waits_for_start(game: &str, wait: bool) {
    if !wait { clear_changed(game); return; }
    with_pending(|p| { p.insert(game.to_string()); });
    tell_waiting(game);
    wake();
}

fn clear_changed(game: &str) {
    owed(|l| l.retain(|g| g != game));
    reloads::with(game, |m| (m.content, m.asked, m.closed) = (false, false, None));
    with_pending(|p| { p.remove(game); });
    if let Ok(mut l) = LOADS_AT.lock() { l.retain(|(g, ..)| g != game); }
    tell_waiting(game);
}

/// When each game's changes were last marked: an automatic reload waits until they settled (`reloads::next`).
static MARKED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
/// Marks closer together than this are one action (a toggle, then the scan and the menu's pictures after it).
const SETTLE: Duration = Duration::from_secs(2);

fn marked_at(game: &str) -> Option<Instant> { MARKED.lock().ok().and_then(|m| m.iter().find(|(g, _)| g == game).map(|(_, t)| *t)) }

// Every `mark_changed` a test thread made, with its time (`reload_requests`).
#[cfg(test)]
thread_local! { static MARKS: std::cell::RefCell<Vec<(String, Instant)>> = const { std::cell::RefCell::new(Vec::new()) }; }

/// Tests: the reload requests this thread made since the last call, oldest first.
#[cfg(test)]
pub(crate) fn reload_requests() -> Vec<(String, Instant)> { MARKS.with(|l| std::mem::take(&mut *l.borrow_mut())) }

/// Each waiting game's load count (`live::loads`) when the watcher first saw its changes waiting, and when its
/// d3dx_user.ini was last read for it. The count moving means the game reloaded and has the changes.
static LOADS_AT: Mutex<Vec<(String, u32, Option<std::time::SystemTime>)>> = Mutex::new(Vec::new());

/// The game reloaded since its changes started waiting: its load count moved. None when the app can't tell (no
/// counter in its Mods folder): the caller falls back to the game coming to the front.
fn reloaded_since(db: &Db, game: &str) -> Option<bool> {
    let user = crate::games::importer_dir(db, game).ok()?.join("d3dx_user.ini");
    let at = std::fs::metadata(&user).and_then(|m| m.modified()).ok();
    let mut l = LOADS_AT.lock().ok()?;
    match l.iter_mut().find(|(g, ..)| g == game) {
        // nothing saved since the last look: no news
        Some((_, _, seen)) if *seen == at => Some(false),
        Some((_, base, seen)) => {
            *seen = at;
            let base = *base;
            drop(l);
            Some(crate::live::loads(db, game)? > base)
        }
        None => {
            let now = crate::live::loads(db, game)?;
            l.push((game.to_string(), now, at));
            Some(false)
        }
    }
}

type WaitingHook = Box<dyn Fn(&str, bool) + Send + Sync>;
static ON_WAITING: std::sync::OnceLock<WaitingHook> = std::sync::OnceLock::new();
/// Games the window was last told have changes waiting.
static TOLD_WAITING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Call `f(game, waiting)` whenever a game's changes start or stop waiting for it to load them. Set once, by the app.
pub fn on_waiting(f: impl Fn(&str, bool) + Send + Sync + 'static) { let _ = ON_WAITING.set(Box::new(f)); }

/// The game hasn't loaded every change: changed files, or live picks held back (`live::held`).
fn has_waiting(game: &str) -> bool { with_pending(|p| p.contains(game)).unwrap_or(false) || crate::live::held(game) }

/// Tell the window when a game's waiting changes come or go (live.rs calls it after holding picks or keying them in).
pub(crate) fn tell_waiting(game: &str) {
    let now = has_waiting(game);
    let Ok(mut told) = TOLD_WAITING.lock() else { return };
    if told.iter().any(|g| g == game) == now { return; }
    if now { told.push(game.to_string()); } else { told.retain(|g| g != game); }
    drop(told);
    if let Some(f) = ON_WAITING.get() { f(game, now); }
}

/// The running games with changes waiting for them to load (the window shows these).
pub fn waiting_games() -> Vec<String> {
    crate::launch::running_in(&crate::launch::processes()).into_iter().filter(|g| has_waiting(g)).map(String::from).collect()
}

/// The game's window is in front.
pub(crate) fn in_front(game: &str) -> bool {
    let pids = crate::launch::game_pids(&crate::launch::processes(), game);
    !pids.is_empty() && win::foreground_in(&pids)
}

/// What differs from what the game loaded: the names of the mods, and whether it needs a reload at all.
pub(crate) fn differs(db: &Shared, game: &str) -> (bool, Vec<String>) {
    let content = reloads::with(game, |m| m.content);
    match db.lock().ok().and_then(|d| crate::live::waits_for_load(&d, game)) {
        Some((names, gone)) => (content || gone || !names.is_empty(), names),
        // gachamod didn't see this game load anything
        None => (true, Vec::new()),
    }
}

/// The game started just now and hasn't read its mods yet: it saves its values right after it did. `STARTS`: a game that
/// never says so.
fn starting(db: &Shared, game: &str, pids: &[u32]) -> bool {
    const STARTS: Duration = Duration::from_secs(45);
    let Some(at) = pids.iter().filter_map(|p| crate::launch::started(*p)).min() else { return false };
    if at.elapsed().map_or(true, |e| e > STARTS) { return false; }
    let user = db.lock().ok().and_then(|d| crate::games::importer_dir(&d, game).ok()).map(|i| i.join("d3dx_user.ini"));
    !user.and_then(|u| std::fs::metadata(u).and_then(|m| m.modified()).ok()).is_some_and(|saved| saved > at)
}

fn loads_of(db: &Shared, game: &str) -> Option<u32> { db.lock().ok().and_then(|d| crate::live::loads(&d, game)) }

/// Start the background watcher (called once from the app's setup): changes waiting for a running game go in once it
/// is in front (held live picks by keys, changed files by its reload key), `on_note` says what can't, `on_state(game, running)`
/// whenever a game starts or stops, and `on_saved(game)` when a running game with live characters saves its values
/// (picks made in its own menu are in them). `on_menu()`: a game that runs already got the first thing its menu shows.
pub fn watch(
    db: Shared, on_state: impl Fn(&str, bool) + Send + 'static, on_note: impl Fn(&str, String) + Send + 'static,
    on_saved: impl Fn(&str) + Send + 'static, on_hung: impl Fn(&str, bool) + Send + 'static, on_menu: impl Fn() + Send + 'static,
) {
    let spawned = std::thread::Builder::new().name("gachamod-watch".into()).spawn(move || {
        let mut last_state = Instant::now() - Duration::from_secs(10);
        let mut was_running: Vec<&'static str> = Vec::new();
        let mut saved_at: HashMap<&'static str, Option<std::time::SystemTime>> = HashMap::new();
        let _ = WATCHER.set(std::thread::current());
        // running games with live characters, and where each saves its values
        let mut watched: Vec<(&'static str, PathBuf)> = Vec::new();
        let mut quiet = crate::launch::stop::Quiet::default();
        let mut menus: Vec<&'static str> = Vec::new();
        loop {
            // a look every 700 ms, and closer ones while the menu is open with something to do
            std::thread::park_timeout(Duration::from_millis(if reloads::hurry() { 150 } else { 700 }));
            for g in reloads::loading() {
                if !crate::launch::running(&g) { reloads::closed(&g); continue; }
                if reloads::look(&g, loads_of(&db, &g)) {
                    if let Ok(mut l) = LOADS_AT.lock() { l.retain(|(x, ..)| *x != g); }
                    if let Ok(d) = db.lock() { let _ = d.set_setting(&took_key(&g), &reloads::with(&g, |m| m.took).to_string()); }
                }
            }
            // a save is news (a pick made in the game's own menu): the app shows it within a second
            for (g, user) in &watched {
                let at = std::fs::metadata(user).and_then(|m| m.modified()).ok();
                if saved_at.insert(g, at).is_some_and(|before| before != at) { on_saved(g); }
            }
            let mut pending: Vec<String> = with_pending(|p| p.iter().cloned().collect()).unwrap_or_default();
            for g in crate::live::held_games() { if !pending.contains(&g) { pending.push(g); } }
            // a game that answers again is no longer called hung at once
            let every = Duration::from_millis(if crate::launch::stop::any_hung() { 600 } else { 3000 });
            let state_due = LOOK.swap(false, std::sync::atomic::Ordering::Relaxed) || last_state.elapsed() >= every;
            if pending.is_empty() && !state_due { continue; }
            let procs = crate::launch::processes();
            if state_due {
                last_state = Instant::now();
                let now = crate::launch::running_in(&procs);
                // (asked before the start is told, so what comes in between is news at the next look)
                let menus_now: Vec<&'static str> = db.lock().map(|d| now.iter().copied().filter(|g| crate::live::has_menu(&d, g)).collect()).unwrap_or_default();
                for g in now.iter().filter(|g| !was_running.contains(g)) {
                    let took = db.lock().ok().and_then(|d| d.setting(&took_key(g)).ok().flatten()).and_then(|v| v.parse().ok()).unwrap_or(0);
                    reloads::with(g, |m| if m.took == 0 { m.took = took; });
                    on_state(g, true);
                }
                for g in was_running.iter().filter(|g| !now.contains(g)) { on_state(g, false); }
                if gained(&was_running, &menus, &menus_now) { on_menu(); }
                menus = menus_now;
                for (g, hangs) in quiet.look(&procs, &now) {
                    if hangs { crate::logs::warn(format!("{g} doesn't respond: {}", if crate::launch::stop::left_behind(g) { "no window and nothing done for a while" } else { "its window doesn't answer" })); }
                    on_hung(g, hangs);
                }
                was_running = now;
                watched = was_running.iter().filter_map(|g| {
                    let imp = db.lock().ok().and_then(|d| crate::live::has_groups(&d, g).then(|| crate::games::importer_dir(&d, g).ok()).flatten());
                    imp.map(|i| (*g, i.join("d3dx_user.ini")))
                }).collect();
                saved_at.retain(|g, _| watched.iter().any(|(w, _)| w == g));
            }
            for game in pending {
                let pids = crate::launch::game_pids(&procs, &game);
                // closed, or GACHAMOD_NO_RELOAD=1 (test runs beside a real game, no keys): held picks go where the
                // game loads them, and changed files load at its next start
                if pids.is_empty() || std::env::var_os("GACHAMOD_NO_RELOAD").is_some() {
                    if crate::live::held(&game) { crate::live::send_held(&db, &game); }
                    clear_changed(&game);
                    reloads::say(&game, reloads::Phase::Nothing, Vec::new());
                    continue;
                }
                // no key makes it read its mods again
                if crate::games::def(&game).is_some_and(|g| g.paks()) { continue; }
                let (auto, after) = db.lock().map(|d| (auto_reload_on(&d, &game), after_change_on(&d))).unwrap_or((false, false));
                let auto = (auto && reloads::with(&game, |m| m.asked)) || reload_owed(&game);
                let files = with_pending(|p| p.contains(&game)).unwrap_or(false);
                // the player presses the key: the window shows the change until the game's load count says it reloaded
                // (or, with no count to read, until the game is in front)
                let reloaded = || db.lock().ok().and_then(|d| reloaded_since(&d, &game));
                let gone_when_seen = |pids: &[u32]| match reloaded() {
                    Some(r) => r,
                    None => win::foreground_in(pids),
                };
                // a game that runs as administrator never sees keys from an app that doesn't: say so once. Held picks
                // wait for the player's own press
                let blocked = !self_elevated() && pids.iter().any(|p| win::elevated(Some(*p)));
                let (needed, names) = if files { differs(&db, &game) } else { (false, Vec::new()) };
                // on and off again: the game has what is on
                if files && !needed {
                    clear_changed(&game);
                    reloads::say(&game, reloads::Phase::Nothing, Vec::new());
                    if !crate::live::held(&game) { continue; }
                }
                let files = files && needed;
                if blocked {
                    if files { reloads::say(&game, reloads::Phase::Manual, names.clone()); }
                    if let Some(n) = db.lock().ok().and_then(|d| f10_note(&d, &game)) { on_note(&game, n); }
                    if crate::live::held(&game) { crate::live::send_held(&db, &game); }
                    if files && gone_when_seen(&pids) { loaded(&db, &game); reloads::say(&game, reloads::Phase::Done, names); }
                    continue;
                }
                let files = if files && !(auto || after) && gone_when_seen(&pids) {
                    loaded(&db, &game);
                    reloads::say(&game, reloads::Phase::Done, names.clone());
                    false
                } else { files };
                // the player pressed the key before gachamod did
                let files = if files && !reloads::with(&game, |m| m.loading) && reloaded() == Some(true) {
                    loaded(&db, &game);
                    reloads::say(&game, reloads::Phase::Done, names.clone());
                    false
                } else { files };
                let working = crate::progress::working() || crate::live::drawing();
                let settled = !working && marked_at(&game).is_none_or(|m| m.elapsed() >= SETTLE);
                // the player is in the menu over the game, and the game takes keys from there
                let quiet = crate::live::takes_keys_from_menu(&game);
                if !quiet && !win::foreground_in(&pids) {
                    // the menu closed just now, and the game takes the keyboard in a moment
                    if reloads::closing(&game) { continue; }
                    if files { reloads::say(&game, if auto || after { reloads::Phase::Later } else { reloads::Phase::Manual }, names.clone()); }
                    // "Reload the game after each change": bring it forward, once for the changes waiting now, after
                    // the action that made them is done
                    if !after || tried(&game) || !settled { continue; }
                    if let Ok(mut t) = TRIED.lock() { t.push(game.clone()); }
                    if let Err(e) = focus(&game, "carry on") { on_note(&game, e.to_string()); continue; }
                }
                let picks = crate::live::held(&game);
                let (menu, closed, loading) = reloads::with(&game, |m| (m.menu, m.closed.is_some(), m.loading));
                let press = files && match reloads::next(&reloads::Waiting {
                    auto: auto || after, blocked, needed, reachable: true, menu, closed, since: marked_at(&game).map_or(SETTLE, |m| m.elapsed()),
                    working: crate::progress::working() || crate::live::drawing(), loading: loading || starting(&db, &game, &pids), lately: reloads::lately(&game),
                }) {
                    reloads::Next::Press => true,
                    reloads::Next::Say(phase) => { reloads::say(&game, phase, names.clone()); false }
                };
                if !picks && !press { continue; }
                // let the window settle after coming to the front, then key in held picks and press the reload key
                if !quiet { std::thread::sleep(Duration::from_millis(300)); }
                // and only if the player is still there: they may have gone to another window in that time
                if !win::foreground_in(&pids) && !crate::live::takes_keys_from_menu(&game) { continue; }
                if picks { crate::live::send_held(&db, &game); }
                if press {
                    let _one = RELOADING.lock().unwrap_or_else(|e| e.into_inner());
                    // the player asked for it meanwhile: that was this one
                    if reloads::with(&game, |m| m.loading) { continue; }
                    let key = db.lock().ok().map(|d| reload_key(&d, &game)).unwrap_or_default();
                    let before = loads_of(&db, &game);
                    // not when the player clicked elsewhere meanwhile: it goes in with the next look
                    if !matches!(crate::live::press_key(&game, key.code, &key.held, 1, false), Ok(crate::live::hands::Went::All)) { continue; }
                    reloads::pressed(&game, before, names);
                    loaded(&db, &game);
                }
            }
        }
    });
    if spawned.is_err() { /* no watcher: reloads stay manual, nothing else depends on it */ }
}

/// A game that was running at the last look has a menu now and had none then. Its key and window are otherwise only looked at when it
/// starts, and the first mod may come after that. One that goes away keeps them until the game closes.
fn gained(ran: &[&str], had: &[&str], has: &[&str]) -> bool { has.iter().any(|g| ran.contains(g) && !had.contains(g)) }

/// The game reloaded mods (its reload key was pressed, or its load count moved): nothing waits any more, and what is
/// on now is what it has loaded (`live::note_loaded`).
fn loaded(db: &Shared, game: &str) {
    clear_changed(game);
    if let Ok(d) = db.lock() { crate::live::note_loaded(&d, game); }
}

/// Bring the running game's window to the front (keys sent after this reach it). `then` finishes the error text
/// ("press F10").
fn focus(game: &str, then: &str) -> Result<()> {
    let g = crate::games::require_def(game)?;
    let pids = crate::launch::game_pids(&crate::launch::processes(), game);
    if pids.is_empty() { return Err(Error::Invalid(format!("{} isn't running", g.name))); }
    let Some(w) = win::main_window(&pids) else {
        return Err(Error::Invalid(format!("Couldn't find {}'s window. Click the game and {then}", g.name)));
    };
    if win::foreground_in(&pids) { return Ok(()); }
    if let Ok(mut at) = BROUGHT_FORWARD.lock() { *at = Some(Instant::now()); }
    // Windows now and then refuses the first try (another window just took the keyboard), so try twice
    for _ in 0..2 {
        win::bring_forward(w);
        std::thread::sleep(Duration::from_millis(300));
        if win::foreground_in(&pids) { break; }
    }
    if !win::foreground_in(&pids) {
        return Err(Error::Invalid(format!("Windows didn't let gachamod bring {} to the front. Click the game and {then}", g.name)));
    }
    Ok(())
}

/// When gachamod last brought a game's window to the front itself (`focus`: key taps, a reload).
static BROUGHT_FORWARD: Mutex<Option<Instant>> = Mutex::new(None);

/// gachamod brought a game's window to the front within the last `ms`: the menu window over the game stays open
/// through that (a profile switch sends its keys and reload that way).
pub fn brought_forward_within(ms: u64) -> bool {
    BROUGHT_FORWARD.lock().ok().and_then(|at| *at).is_some_and(|at| at.elapsed() < Duration::from_millis(ms))
}

/// Bring the game to the front for a key tap (live switching).
pub(crate) fn focus_game(game: &str) -> Result<()> {
    if keys_blocked(game) { return Err(Error::Invalid(blocked_text(game))); }
    focus(game, "try again")
}

/// A process runs as administrator.
pub fn elevated(pid: u32) -> bool { win::elevated(Some(pid)) }

/// gachamod itself runs as administrator.
pub fn self_elevated() -> bool { win::elevated(None) }

/// The running game runs as administrator while gachamod doesn't. Windows then drops every key gachamod presses for
/// the game and never passes gachamod a hotkey pressed in it.
#[cfg(not(test))]
pub fn keys_blocked(game: &str) -> bool {
    if self_elevated() { return false; }
    crate::launch::game_pids(&crate::launch::processes(), game).iter().any(|p| win::elevated(Some(*p)))
}

/// In unit tests this is only what the test says, so a game open on the PC running the tests can't change their results.
#[cfg(test)]
pub fn keys_blocked(_game: &str) -> bool { TEST_BLOCKED.with(|b| b.get()) }

#[cfg(test)]
thread_local! { static TEST_BLOCKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

fn blocked_text(game: &str) -> String {
    let name = crate::games::def(game).map_or("The game", |g| g.name);
    let key = key_name(game);
    format!("{name} runs as administrator, so gachamod can't press keys in it. Press {key} in the game, or restart gachamod as administrator")
}

/// The key that makes 3DMigoto load mods again in a game, as `press` takes it, and its name ("F10", "Ctrl+F5").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReloadKey { pub code: u32, pub held: Vec<u32>, pub name: String }

impl Default for ReloadKey {
    fn default() -> Self { ReloadKey { code: 0x79, held: Vec::new(), name: "F10".into() } }
}

/// Each game's reload key name, from the last time it was read (messages that have no database at hand use it).
static KEY_NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// The reload key in an importer folder's d3dx.ini: `reload_config`, or the older `reload_fixes`. F10, the key every
/// loader ships with, when neither names a keyboard key.
pub fn reload_key_in(importer: Option<&Path>) -> ReloadKey {
    let text = importer.and_then(|i| std::fs::read(i.join("d3dx.ini")).ok()).map(|b| crate::ini::decode(&b));
    text.and_then(|t| {
        ["reload_config", "reload_fixes"].iter().find_map(|k| crate::gamecheck::d3dx_value(&t, k).and_then(|v| crate::keys::press_of(&v)))
    })
    .map(|(code, held, name)| ReloadKey { code, held, name })
    .unwrap_or_default()
}

/// A game's reload key (`reload_key_in` for its importer folder).
pub fn reload_key(db: &Db, game: &str) -> ReloadKey {
    let key = reload_key_in(crate::games::importer_dir(db, game).ok().as_deref());
    if let Ok(mut m) = KEY_NAMES.lock() { m.get_or_insert_with(HashMap::new).insert(game.to_string(), key.name.clone()); }
    key
}

/// The name of a game's reload key as last read, F10 before that.
pub fn key_name(game: &str) -> String {
    KEY_NAMES.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(game).cloned())).unwrap_or_else(|| "F10".into())
}

/// Games told this run that a change waits for the reload key.
static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The line that says a change waits for the reload key in the game: once per game each time gachamod starts, and only
/// when the game runs as administrator, so the app can't press keys in it at all. Otherwise the window's steady
/// "Press F10 in game" line says it (src/shell/ReloadWaiting.tsx), not a message per change.
pub fn f10_note(db: &crate::db::Db, game: &str) -> Option<String> {
    let blocked = keys_blocked(game);
    if !blocked || crate::games::def(game).is_some_and(|g| g.paks()) || crate::launch::loaded::runs_bare(game) { return None; }
    let mut told = TOLD.lock().ok()?;
    if told.iter().any(|g| g == game) { return None; }
    told.push(game.to_string());
    drop(told);
    crate::telemetry::note(db, vec![crate::telemetry::UiEvent::new("f10 note", serde_json::json!({ "game": game, "blocked": blocked }))]);
    let key = reload_key(db, game).name;
    let name = crate::games::def(game).map_or("The game", |g| g.name);
    // the window's toast adds "Restart as administrator" to this line (src/lib/elevation.ts looks for its start)
    Some(format!("Press {key} in the game to load changes. {name} runs as administrator, so gachamod can't press it for you"))
}

/// Start gachamod again as administrator. Windows asks the player first, in front of `owner` (gachamod's window, 0
/// for none). True: the new copy is starting, so the caller quits and the new copy waits for it (`after_restart`).
/// False: the player said no and this copy carries on.
pub fn restart_elevated(owner: isize) -> Result<bool> {
    crate::sandbox::refuse(crate::sandbox::NO_ADMIN)?;
    let exe = std::env::current_exe()?;
    crate::logs::info("asking Windows to restart gachamod as administrator");
    match win::run_as_admin(&exe, &format!("--after-restart={}", std::process::id()), owner) {
        Ok(()) => Ok(true),
        Err(ERROR_CANCELLED) => { crate::logs::info("the administrator prompt got a no"); Ok(false) }
        Err(code) => Err(Error::Invalid(format!("Windows couldn't restart gachamod as administrator (error {code})"))),
    }
}

/// Windows' error when the player answers No to its administrator prompt.
const ERROR_CANCELLED: u32 = 1223;

/// Where Windows keeps "Run this program as an administrator" for each program (the Compatibility tab).
const LAYERS: &str = "Software\\Microsoft\\Windows NT\\CurrentVersion\\AppCompatFlags\\Layers";

/// gachamod starts as administrator every time: Windows' own setting for its exe, which the installer sets when the
/// player says yes.
pub fn always_admin() -> bool {
    std::env::current_exe().ok().and_then(|e| win::reg_value(LAYERS, &e.to_string_lossy())).is_some_and(|v| runas_in(&v))
}

/// The installer's own key. `admin` ("1" or "0") is the player's choice, which the installer puts back after an
/// upgrade that uninstalled the old version (that takes the Layers value with it). See src-tauri/windows/hooks.nsh.
const OWN_KEY: &str = "Software\\gachamod";

/// Turn "always as administrator" on or off. It counts from the next start (Windows asks each time, unless its
/// administrator prompts are off).
pub fn set_always_admin(on: bool) -> Result<()> {
    crate::sandbox::refuse(crate::sandbox::NO_ADMIN)?;
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    let flags = with_runas(&win::reg_value(LAYERS, &exe).unwrap_or_default(), on);
    if !win::set_reg_value(LAYERS, &exe, flags.as_deref()) {
        return Err(Error::Invalid("Windows didn't let gachamod change how it starts. Right-click gachamod.exe, open Properties, Compatibility, and tick Run this program as an administrator".into()));
    }
    win::set_reg_value(OWN_KEY, "admin", Some(if on { "1" } else { "0" }));
    Ok(())
}

fn runas_in(flags: &str) -> bool { flags.split_whitespace().any(|f| f.eq_ignore_ascii_case("RUNASADMIN")) }

/// The program's compatibility flags with RUNASADMIN added or taken out, the others kept. None: no flags left.
fn with_runas(flags: &str, on: bool) -> Option<String> {
    let mut v: Vec<&str> = flags.split_whitespace().filter(|f| *f != "~" && !f.eq_ignore_ascii_case("RUNASADMIN")).collect();
    if on { v.push("RUNASADMIN"); }
    (!v.is_empty()).then(|| format!("~ {}", v.join(" ")))
}

/// Windows hides a copy of gachamod that runs as administrator from one that doesn't, so a gachamod:// link or a
/// double-clicked .gmod file would start a second copy. Called first thing at a start: when an administrator's
/// copy runs and this one isn't one, hand it this start's arguments the way the single-instance plugin does and
/// return true (this copy quits). `id` is the app's identifier.
pub fn hand_to_elevated_copy(id: &str) -> bool {
    if self_elevated() || !win::mutex_hidden(&format!("{id}-sim")) { return false; }
    let mut data = std::env::current_dir().unwrap_or_default().to_string_lossy().into_owned();
    for a in std::env::args_os() { data.push('\0'); data.push_str(&a.to_string_lossy()); }
    if !win::copy_data(&format!("{id}-sic"), &format!("{id}-siw"), &data) { crate::logs::warn("a second start couldn't reach the administrator's copy"); }
    true
}

/// Running as administrator: let copies that aren't hand over their arguments (`hand_to_elevated_copy`).
pub fn accept_hand_offs(id: &str) {
    if self_elevated() { win::allow_copy_data(&format!("{id}-sic"), &format!("{id}-siw")); }
}

/// A copy started by `restart_elevated` waits here until the old one is gone, so it isn't taken for a second start.
pub fn after_restart(args: &[String]) {
    let Some(pid) = args.iter().find_map(|a| a.strip_prefix("--after-restart=")).and_then(|p| p.parse::<u32>().ok()) else { return };
    win::wait_for_exit(pid, 15_000);
}

/// Give a window of the app the keyboard (the skin menu over a game). Windows refuses the plain request when the
/// app didn't get the last key press, as when a controller opened the menu.
pub fn raise(window: isize) { win::bring_forward(window as win::Win); }

/// Bring the game to the front (after the skin menu over it closes).
pub fn show_game(game: &str) -> Result<()> { focus(game, "carry on") }

/// True while `game` holds the screen in exclusive fullscreen, where no other window can show over it: its window
/// is in front and fills its monitor, and Windows says a Direct3D program holds the screen
/// (`SHQueryUserNotificationState`). Windowed and borderless games, and another program in exclusive fullscreen,
/// give false, so the menu over the game opens there.
pub fn exclusive_fullscreen(game: &str) -> bool {
    let pids = crate::launch::game_pids(&crate::launch::processes(), game);
    !pids.is_empty() && win::foreground_of(&pids).is_some_and(win::covers_monitor) && win::exclusive_fullscreen()
}

/// Which of these running games a key is meant for: the one in front, else the one the menu was over last, else one with a window. None
/// when another game is in front, or only games that hang are left (Silver Palace's dead process took F7 from Neverness, 2026-12-24).
pub fn meant(games: &[String], last: Option<&str>) -> Option<String> {
    let procs = crate::launch::processes();
    let front = crate::launch::running_in(&procs).into_iter().find(|g| win::foreground_in(&crate::launch::game_pids(&procs, g)));
    let with_window: Vec<&str> = games.iter().map(String::as_str).filter(|g| win::any_window(&crate::launch::game_pids(&procs, g))).collect();
    pick_meant(games, front, last, &with_window)
}
fn pick_meant(games: &[String], front: Option<&str>, last: Option<&str>, with_window: &[&str]) -> Option<String> {
    if let Some(f) = front { return games.iter().find(|g| *g == f).cloned(); }
    with_window.iter().find(|g| Some(**g) == last).or(with_window.first()).map(|g| g.to_string())
}

/// One of these processes shows a window, minimized or not.
pub fn has_window(pids: &[u32]) -> bool { win::any_window(pids) }
/// Windows says the game's main window doesn't answer. `last` is its window at the look before: over one that hangs Windows can put a stand-in
/// of its own, and then the game seems to have none.
pub fn deaf(pids: &[u32], last: &mut isize) -> bool {
    if let Some(w) = win::main_window(pids) { *last = w as isize; }
    *last != 0 && win::belongs(*last, pids) && crate::render_log::ui_hung(*last)
}
/// Ask the game's main window to close, as its X does. None without a window, false when Windows doesn't let gachamod.
pub fn ask_to_close(pids: &[u32]) -> Option<bool> { win::ask_to_close(pids) }

/// The running game's window is minimized.
pub fn minimized(game: &str) -> bool {
    let pids = crate::launch::game_pids(&crate::launch::processes(), game);
    !pids.is_empty() && win::main_window(&pids).is_some_and(win::minimized)
}

/// The running game's window: left, top, width and height in screen pixels.
pub fn game_rect(game: &str) -> Option<(i32, i32, i32, i32)> {
    let pids = crate::launch::game_pids(&crate::launch::processes(), game);
    if pids.is_empty() { return None; }
    win::rect(win::main_window(&pids)?)
}

/// Where the mouse cursor is, in screen pixels.
pub fn cursor() -> Option<(i32, i32)> { win::cursor() }

/// Put the mouse cursor back at a spot and free it. A game in front keeps the cursor in the middle of its window and
/// fenced in; the skin menu brings the game forward for a pick and then puts the cursor back where it was.
pub fn put_cursor(at: (i32, i32)) { win::put_cursor(at.0, at.1) }

/// One controller's buttons and triggers at the moment it was read.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pad { pub buttons: u16, pub left_trigger: u8, pub right_trigger: u8 }

/// Read the controllers in the slots marked connected, or in all four slots when `probe_all`, and update the marks.
/// Asking XInput about an empty slot is slow, so the caller probes all of them only now and then.
pub fn pad_states(connected: &mut [bool; 4], probe_all: bool) -> Vec<Pad> { win::pad_states(connected, probe_all) }

/// Every one of these controller buttons ("XB_LEFT_THUMB", "XB_A", "XB_LEFT_TRIGGER") is held on one of `pads`.
/// False for no buttons, and for one XInput doesn't report (the guide button).
pub fn pad_held(pads: &[Pad], buttons: &[String]) -> bool {
    if buttons.is_empty() { return false; }
    // XInput's bits for wButtons; the triggers are two bytes of their own
    let (mut mask, mut lt, mut rt) = (0u16, false, false);
    for b in buttons {
        let up = b.to_ascii_uppercase();
        mask |= match up.split_once('_').map_or("", |(_, name)| name) {
            "DPAD_UP" => 0x0001, "DPAD_DOWN" => 0x0002, "DPAD_LEFT" => 0x0004, "DPAD_RIGHT" => 0x0008,
            "START" => 0x0010, "BACK" => 0x0020, "LEFT_THUMB" => 0x0040, "RIGHT_THUMB" => 0x0080,
            "LEFT_SHOULDER" => 0x0100, "RIGHT_SHOULDER" => 0x0200, "A" => 0x1000, "B" => 0x2000, "X" => 0x4000, "Y" => 0x8000,
            "LEFT_TRIGGER" => { lt = true; 0 }
            "RIGHT_TRIGGER" => { rt = true; 0 }
            _ => return false,
        };
    }
    pads.iter().any(|p| p.buttons & mask == mask && (!lt || p.left_trigger > 30) && (!rt || p.right_trigger > 30))
}

/// Held while the reload key is pressed, so the watcher and the player never press it for the same change.
static RELOADING: Mutex<()> = Mutex::new(());

/// "Reload mods in game" (a button, the shortcut, the palette): bring the game window forward, key in the live picks
/// held back for it, and press its reload key (`reload_key`) so changed mods load without a restart. With only held
/// picks waiting the keys are enough, and the game doesn't reload.
pub fn reload_in_game(db: &Shared, game: &str) -> Result<()> {
    if let Some(g) = crate::games::def(game).filter(|g| g.paks()) {
        return Err(Error::Invalid(if crate::paks::switches_live(game) { format!("{} shows changes by itself, so there is nothing to reload", g.name) } else { format!("{} only reads mods when it starts. Start it again to see the change", g.name) }));
    }
    if keys_blocked(game) { return Err(Error::Invalid(blocked_text(game))); }
    let _one = RELOADING.lock().unwrap_or_else(|e| e.into_inner());
    // it is reading them right now
    if reloads::with(game, |m| m.loading) { return Ok(()); }
    let key = db.lock().ok().map(|d| reload_key(&d, game)).unwrap_or_default();
    // from the menu over the game it needs no window but that one
    if !crate::live::takes_keys_from_menu(game) { focus(game, &format!("press {}", key.name))?; }
    let picks = crate::live::held(game);
    if picks { crate::live::send_held(db, game); }
    // a pick that couldn't be keyed in waits for this load too (it marks the files changed)
    if !picks || with_pending(|p| p.contains(game)).unwrap_or(false) {
        // cut short (the player clicked elsewhere): the change keeps waiting
        let (before, (_, names)) = (loads_of(db, game), differs(db, game));
        if crate::live::press_key(game, key.code, &key.held, 1, true)? == crate::live::hands::Went::All {
            reloads::pressed(game, before, names);
            loaded(db, game);
        }
    } else {
        clear_changed(game);
    }
    Ok(())
}

/// Windows' own setting for apps, light or dark.
#[cfg(windows)]
pub fn windows_is_light() -> bool { win::windows_is_light() }

#[cfg(windows)]
pub(crate) mod win {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_MENU,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, WM_CLOSE,
    };

    pub type Win = HWND;

    fn pid_of(w: HWND) -> u32 {
        let mut pid = 0u32;
        // SAFETY: `w` came from Windows; the out pointer is a live local.
        unsafe { GetWindowThreadProcessId(w, &mut pid) };
        pid
    }

    /// The foreground window belongs to one of these processes.
    pub fn foreground_in(pids: &[u32]) -> bool {
        // SAFETY: no arguments.
        let w = unsafe { GetForegroundWindow() };
        !w.is_null() && pids.contains(&pid_of(w))
    }

    struct Search { pids: Vec<u32>, found: HWND }

    unsafe extern "system" fn each(w: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` is the address of the Search that main_window keeps alive during EnumWindows.
        let s = unsafe { &mut *(l as *mut Search) };
        // SAFETY: plain queries on a window handle Windows passed in.
        let visible = unsafe { IsWindowVisible(w) } != 0 && unsafe { GetWindowTextLengthW(w) } > 0;
        if visible && s.pids.contains(&pid_of(w)) { s.found = w; return 0; }
        1
    }

    /// The game's visible, titled top-level window.
    pub fn main_window(pids: &[u32]) -> Option<Win> {
        let mut s = Search { pids: pids.to_vec(), found: std::ptr::null_mut() };
        // SAFETY: the callback only runs during this call, while `s` lives.
        unsafe { EnumWindows(Some(each), &mut s as *mut Search as LPARAM) };
        (!s.found.is_null()).then_some(s.found)
    }

    unsafe extern "system" fn any(w: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` is the address of the Search that any_window keeps alive during EnumWindows; plain queries on a handle Windows passed in.
        let s = unsafe { &mut *(l as *mut Search) };
        if unsafe { IsWindowVisible(w) } != 0 && s.pids.contains(&pid_of(w)) { s.found = w; return 0; }
        1
    }
    /// A visible top-level window of one of these processes, titled or not.
    pub fn any_window(pids: &[u32]) -> bool {
        let mut s = Search { pids: pids.to_vec(), found: std::ptr::null_mut() };
        // SAFETY: the callback only runs during this call, while `s` lives.
        unsafe { EnumWindows(Some(any), &mut s as *mut Search as LPARAM) };
        !s.found.is_null()
    }

    /// This window is one of these processes'. A handle can go to another program once its window is gone.
    pub fn belongs(w: isize, pids: &[u32]) -> bool { pids.contains(&pid_of(w as HWND)) }

    pub fn ask_to_close(pids: &[u32]) -> Option<bool> {
        // SAFETY: a message without pointers to a handle from EnumWindows.
        main_window(pids).map(|w| unsafe { PostMessageW(w, WM_CLOSE, 0, 0) } != 0)
    }

    /// The window in front, when it belongs to one of these processes.
    pub fn foreground_of(pids: &[u32]) -> Option<Win> {
        // SAFETY: no arguments.
        let w = unsafe { GetForegroundWindow() };
        (!w.is_null() && pids.contains(&pid_of(w))).then_some(w)
    }

    /// The window covers the whole of its monitor (fullscreen, exclusive or borderless).
    pub fn covers_monitor(w: Win) -> bool {
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        let Some((x, y, cw, ch)) = rect(w) else { return false };
        // SAFETY: a window handle Windows gave us; the struct is zeroed with its size set as the API requires.
        unsafe {
            let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if mon.is_null() || GetMonitorInfoW(mon, &mut mi) == 0 { return false; }
            let m = mi.rcMonitor;
            x <= m.left && y <= m.top && x + cw >= m.right && y + ch >= m.bottom
        }
    }

    pub fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        // SAFETY: MapVirtualKeyW is a pure lookup.
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } } }
    }

    pub fn send(inputs: &[INPUT]) {
        // SAFETY: a valid slice of INPUT structs and its size.
        unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    }


    /// Whether a process (None: this one) runs as administrator. One we aren't allowed to look at does.
    pub fn elevated(pid: Option<u32>) -> bool {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
        // SAFETY: handles are checked before use and closed (the current-process handle is a constant that needs no
        // close); the out pointers are live locals of the size passed.
        unsafe {
            let proc = match pid { Some(p) => OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p), None => GetCurrentProcess() };
            if proc.is_null() { return pid.is_some(); }
            let mut token = std::ptr::null_mut();
            let opened = OpenProcessToken(proc, TOKEN_QUERY, &mut token) != 0;
            if pid.is_some() { CloseHandle(proc); }
            if !opened { return pid.is_some(); }
            let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut n = 0u32;
            let got = GetTokenInformation(token, TokenElevation, &mut e as *mut TOKEN_ELEVATION as *mut _, std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut n) != 0;
            CloseHandle(token);
            got && e.TokenIsElevated != 0
        }
    }

    /// Start `exe` as administrator through Windows' prompt, owned by the window `owner` (0: none), and wait for the
    /// answer. Err holds Windows' error code: 1223 when the player said no.
    pub fn run_as_admin(exe: &std::path::Path, args: &str, owner: isize) -> Result<(), u32> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
        use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain(std::iter::once(0)).collect() };
        let (verb, file, params) = (wide("runas".as_ref()), wide(exe.as_os_str()), wide(args.as_ref()));
        // The shell wants COM in a single-threaded apartment, which a pooled worker thread may not have (or may have
        // the other kind), so the prompt gets a thread of its own. No UI: a refusal comes back as an error code
        // instead of a Windows message box, and the call returns only once the player has answered.
        let asked = std::thread::spawn(move || {
            // SAFETY: COM is set up and torn down on this thread only. Every string is zero-terminated and outlives
            // the call; the struct is plain data, zeroed, with its size set as the API requires.
            unsafe {
                let com = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as _);
                let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
                sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
                sei.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
                sei.hwnd = owner as HWND;
                sei.lpVerb = verb.as_ptr();
                sei.lpFile = file.as_ptr();
                sei.lpParameters = params.as_ptr();
                sei.nShow = SW_SHOWNORMAL as i32;
                let r = if ShellExecuteExW(&mut sei) != 0 { Ok(()) } else { Err(GetLastError()) };
                if com >= 0 { CoUninitialize(); }
                r
            }
        });
        asked.join().unwrap_or(Err(0))
    }

    pub fn wait_for_exit(pid: u32, ms: u32) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        // SAFETY: the handle is checked and closed. A process that is already gone gives no handle.
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() { return; }
            WaitForSingleObject(h, ms);
            CloseHandle(h);
        }
    }

    pub fn minimized(w: Win) -> bool {
        // SAFETY: a plain query on a window handle.
        (unsafe { IsIconic(w) }) != 0
    }

    pub fn exclusive_fullscreen() -> bool {
        use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
        let mut state = 0;
        // SAFETY: the out pointer is a live local.
        unsafe { SHQueryUserNotificationState(&mut state) == 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN }
    }

    pub fn rect(w: Win) -> Option<(i32, i32, i32, i32)> {
        use windows_sys::Win32::Foundation::RECT;
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: a window handle from EnumWindows and a live local.
        if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(w, &mut r) } == 0 { return None; }
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }

    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        // SAFETY: the out pointer is a live local.
        (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    pub fn put_cursor(x: i32, y: i32) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ClipCursor, SetCursorPos};
        // SAFETY: a null rectangle lets the cursor go anywhere again; plain screen coordinates.
        unsafe { ClipCursor(std::ptr::null()); SetCursorPos(x, y); }
    }

    pub fn pad_states(connected: &mut [bool; 4], probe_all: bool) -> Vec<super::Pad> {
        use windows_sys::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_STATE};
        let mut pads = Vec::new();
        for (i, on) in connected.iter_mut().enumerate() {
            if !probe_all && !*on { continue; }
            // SAFETY: XINPUT_STATE is plain data and the pointer is a live local.
            let mut st: XINPUT_STATE = unsafe { std::mem::zeroed() };
            // any error (not connected, most often) drops the slot until the next probe
            *on = unsafe { XInputGetState(i as u32, &mut st) } == 0;
            if *on { pads.push(super::Pad { buttons: st.Gamepad.wButtons, left_trigger: st.Gamepad.bLeftTrigger, right_trigger: st.Gamepad.bRightTrigger }); }
        }
        pads
    }

    /// Restore and focus a window. Windows only lets the foreground app hand focus away, so when the plain call is
    /// refused this taps Alt (which lifts the lock) and joins the foreground thread's input for a moment.
    pub fn bring_forward(w: Win) {
        // SAFETY: Win32 window calls on a handle from EnumWindows; the thread attach is undone before returning.
        unsafe {
            if IsIconic(w) != 0 { ShowWindow(w, SW_RESTORE); }
            if SetForegroundWindow(w) != 0 && GetForegroundWindow() == w { return; }
            send(&[key(VK_MENU, false), key(VK_MENU, true)]);
            if SetForegroundWindow(w) != 0 && GetForegroundWindow() == w { return; }
            let fg = GetForegroundWindow();
            let fg_thread = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
            let me = GetCurrentThreadId();
            if fg_thread != 0 && fg_thread != me {
                AttachThreadInput(me, fg_thread, 1);
                BringWindowToTop(w);
                SetForegroundWindow(w);
                AttachThreadInput(me, fg_thread, 0);
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

    /// A text value under HKEY_CURRENT_USER\`key`.
    pub fn reg_value(key: &str, name: &str) -> Option<String> {
        use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
        let (k, n) = (wide(key), wide(name));
        let mut buf = vec![0u16; 1024];
        let mut bytes = (buf.len() * 2) as u32;
        // SAFETY: zero-terminated strings and a buffer whose size in bytes is passed along.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes) };
        if r != 0 { return None; }
        let len = (bytes as usize / 2).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]).trim_end_matches('\0').to_string())
    }

    /// Windows' own setting for apps, light or dark. Dark when it doesn't say.
    pub fn windows_is_light() -> bool {
        use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
        let (k, n) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("AppsUseLightTheme"));
        let (mut v, mut bytes) = (0u32, 4u32);
        // SAFETY: zero-terminated strings and a number of the size that is passed along.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut v).cast(), &mut bytes) };
        r == 0 && v == 1
    }

    /// Set (or with None, delete) a text value under HKEY_CURRENT_USER\`key`. True when it worked. Never from a sandbox
    /// copy (sandbox.rs).
    pub fn set_reg_value(key: &str, name: &str, value: Option<&str>) -> bool {
        if crate::sandbox::on() { return false; }
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
        };
        let (k, n) = (wide(key), wide(name));
        // SAFETY: zero-terminated strings; the key handle is closed before returning.
        unsafe {
            let Some(value) = value else {
                let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr());
                return r == 0 || r == 2; // gone already counts
            };
            let mut h: HKEY = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, std::ptr::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, std::ptr::null(), &mut h, std::ptr::null_mut()) != 0 { return false; }
            let v = wide(value);
            let r = RegSetValueExW(h, n.as_ptr(), 0, REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32);
            RegCloseKey(h);
            r == 0
        }
    }

    /// A named mutex exists that this process may not open: one an administrator's process made.
    pub fn mutex_hidden(name: &str) -> bool {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED};
        use windows_sys::Win32::System::Threading::OpenMutexW;
        const SYNCHRONIZE: u32 = 0x0010_0000;
        let n = wide(name);
        // SAFETY: a zero-terminated name; a handle that opens is closed at once.
        unsafe {
            let h = OpenMutexW(SYNCHRONIZE, 0, n.as_ptr());
            if !h.is_null() { CloseHandle(h); return false; }
            GetLastError() == ERROR_ACCESS_DENIED
        }
    }

    /// Send `data` to the window with this class and title as the single-instance plugin does (WM_COPYDATA, the
    /// parts split by NUL). True when it took it.
    pub fn copy_data(class: &str, title: &str, data: &str) -> bool {
        use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, FindWindowW, SendMessageTimeoutW, SMTO_NORMAL, WM_COPYDATA};
        // the plugin's marker for NUL-separated arguments
        const NUL_SEPARATED: usize = 1543;
        let (c, t) = (wide(class), wide(title));
        // SAFETY: zero-terminated strings; the data outlives the synchronous send.
        unsafe {
            let w = FindWindowW(c.as_ptr(), t.as_ptr());
            if w.is_null() { return false; }
            AllowSetForegroundWindow(pid_of(w));
            let cds = COPYDATASTRUCT { dwData: NUL_SEPARATED, cbData: data.len() as u32, lpData: data.as_ptr() as *mut _ };
            SendMessageTimeoutW(w, WM_COPYDATA, 0, &cds as *const _ as isize, SMTO_NORMAL, 5000, std::ptr::null_mut()) != 0
        }
    }

    /// Let processes that aren't administrators send WM_COPYDATA to this process's window with this class and title.
    pub fn allow_copy_data(class: &str, title: &str) {
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{ChangeWindowMessageFilterEx, FindWindowW, MSGFLT_ALLOW, WM_COPYDATA};
        let (c, t) = (wide(class), wide(title));
        // SAFETY: zero-terminated strings; the window is checked to be this process's.
        unsafe {
            let w = FindWindowW(c.as_ptr(), t.as_ptr());
            if w.is_null() || pid_of(w) != GetCurrentProcessId() { return; }
            ChangeWindowMessageFilterEx(w, WM_COPYDATA, MSGFLT_ALLOW, std::ptr::null_mut());
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod win {
    pub type Win = usize;
    pub fn reg_value(_key: &str, _name: &str) -> Option<String> { None }
    pub fn set_reg_value(_key: &str, _name: &str, _value: Option<&str>) -> bool { false }
    pub fn mutex_hidden(_name: &str) -> bool { false }
    pub fn copy_data(_class: &str, _title: &str, _data: &str) -> bool { false }
    pub fn allow_copy_data(_class: &str, _title: &str) {}
    pub fn foreground_in(_pids: &[u32]) -> bool { false }
    pub fn main_window(_pids: &[u32]) -> Option<Win> { None }
    pub fn any_window(_pids: &[u32]) -> bool { true }
    pub fn belongs(_w: isize, _pids: &[u32]) -> bool { false }
    pub fn ask_to_close(pids: &[u32]) -> Option<bool> {
        Some(pids.iter().all(|p| std::process::Command::new("kill").arg(p.to_string()).status().is_ok_and(|s| s.success())))
    }
    pub fn foreground_of(_pids: &[u32]) -> Option<Win> { None }
    pub fn covers_monitor(_w: Win) -> bool { false }
    pub fn elevated(_pid: Option<u32>) -> bool { false }
    pub fn run_as_admin(_exe: &std::path::Path, _args: &str, _owner: isize) -> Result<(), u32> { Err(0) }
    pub fn wait_for_exit(_pid: u32, _ms: u32) {}
    pub fn exclusive_fullscreen() -> bool { false }
    pub fn minimized(_w: Win) -> bool { false }
    pub fn rect(_w: Win) -> Option<(i32, i32, i32, i32)> { None }
    pub fn cursor() -> Option<(i32, i32)> { None }
    pub fn put_cursor(_x: i32, _y: i32) {}
    pub fn pad_states(_connected: &mut [bool; 4], _probe_all: bool) -> Vec<super::Pad> { Vec::new() }

    pub fn bring_forward(_w: Win) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first mod came while the game ran, and F7 did nothing until its next start.
    #[test]
    fn a_game_that_runs_already_can_get_its_menu() {
        assert!(gained(&["zzz"], &[], &["zzz"]));
        // it started just now (the start does it), had it before, or lost it
        assert!(!gained(&[], &[], &["zzz"]) && !gained(&["zzz"], &["zzz"], &["zzz"]) && !gained(&["zzz"], &["zzz"], &[]));
        assert!(gained(&["zzz", "gi"], &["zzz"], &["zzz", "gi"]));
    }

    #[test]
    fn a_key_goes_to_the_game_in_front() {
        let both = ["sp".to_string(), "nte".to_string()];
        assert_eq!(pick_meant(&both, Some("nte"), None, &["sp", "nte"]).as_deref(), Some("nte"));
        // a game without a menu in front, and a dead one behind it
        assert_eq!(pick_meant(&both[..1], Some("nte"), None, &[]), None);
        assert_eq!(pick_meant(&both[..1], None, None, &[]), None);
        // the menu itself is in front
        assert_eq!(pick_meant(&both, None, Some("nte"), &["sp", "nte"]).as_deref(), Some("nte"));
        assert_eq!(pick_meant(&both, None, None, &["nte"]).as_deref(), Some("nte"));
    }

    #[test]
    fn pad_held_needs_every_button_on_one_pad() {
        let both = ["XB_LEFT_THUMB".to_string(), "XB_RIGHT_THUMB".to_string()];
        let sticks = Pad { buttons: 0x0040 | 0x0080, ..Default::default() };
        assert!(pad_held(&[sticks], &both));
        // split across two controllers doesn't count
        assert!(!pad_held(&[Pad { buttons: 0x0040, ..Default::default() }, Pad { buttons: 0x0080, ..Default::default() }], &both));
        assert!(pad_held(&[Pad::default(), sticks], &both));
        assert!(!pad_held(&[], &both));
        assert!(!pad_held(&[sticks], &[]));
        assert!(!pad_held(&[sticks], &["XB_GUIDE".to_string()]));
        let lt = ["xb_a".to_string(), "XB_LEFT_TRIGGER".to_string()];
        assert!(!pad_held(&[Pad { buttons: 0x1000, left_trigger: 30, ..Default::default() }], &lt));
        assert!(pad_held(&[Pad { buttons: 0x1000, left_trigger: 31, ..Default::default() }], &lt));
    }

    #[test]
    fn runas_joins_and_leaves_the_other_flags() {
        assert_eq!(with_runas("", true).as_deref(), Some("~ RUNASADMIN"));
        assert_eq!(with_runas("~ HIGHDPIAWARE", true).as_deref(), Some("~ HIGHDPIAWARE RUNASADMIN"));
        assert_eq!(with_runas("~ RUNASADMIN HIGHDPIAWARE", false).as_deref(), Some("~ HIGHDPIAWARE"));
        assert_eq!(with_runas("~ RUNASADMIN", false), None);
        assert_eq!(with_runas("~ runasadmin", true).as_deref(), Some("~ RUNASADMIN"));
        assert!(runas_in("~ HIGHDPIAWARE RUNASADMIN") && !runas_in("~ HIGHDPIAWARE"));
    }

    #[test]
    fn tails_logs_and_wipes_only_mod_values() {
        assert_eq!(tail_lines("a\nb\nc\nd", 2, false), "c\nd");
        assert_eq!(tail_lines("art of a line\nb", 5, true), "b");
        let ini = "; AUTOMATICALLY GENERATED FILE - DO NOT EDIT\r\n[Constants]\r\n$\\mods\\furina\\furina.ini\\swapvar = 1\r\n$\\debugger\\show_debug_output = 0\r\n$\\Mods\\x\\y.ini\\v = 2\r\n";
        assert_eq!(without_mod_values(ini), "; AUTOMATICALLY GENERATED FILE - DO NOT EDIT\r\n[Constants]\r\n$\\debugger\\show_debug_output = 0\r\n");
    }

    #[test]
    fn measures_and_clears_dev_folders() {
        let dir = std::env::temp_dir().join(format!("gachamod-dev-test-{}-{}", std::process::id(), crate::db::now()));
        std::fs::create_dir_all(dir.join("ShaderCache")).unwrap();
        std::fs::create_dir_all(dir.join("FrameAnalysis-2026-11-13-101010")).unwrap();
        std::fs::write(dir.join("ShaderCache").join("a.bin"), [0u8; 100]).unwrap();
        std::fs::write(dir.join("FrameAnalysis-2026-11-13-101010").join("log.txt"), [0u8; 50]).unwrap();
        std::fs::write(dir.join(LOG_FILE), "one\ntwo\nthree\n").unwrap();
        let st = status_in(&dir).unwrap();
        assert_eq!((st.shader_cache.files, st.shader_cache.bytes), (1, 100));
        assert_eq!(st.frame_dumps.bytes, 50);
        assert_eq!(log_tail_in(&dir, 2).unwrap(), "two\nthree");
        // "gi" is not running in a test, so clearing is allowed
        assert_eq!(clear_shader_cache_in(&dir, "gi").unwrap(), 100);
        assert_eq!(clear_frame_dumps_in(&dir).unwrap(), 50);
        assert!(dir.join("ShaderCache").exists() && !dir.join("FrameAnalysis-2026-11-13-101010").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn putting_back_options_swaps_and_loses_nothing() {
        let dir = std::env::temp_dir().join(format!("gachamod-unwipe-test-{}-{}", std::process::id(), crate::db::now()));
        std::fs::create_dir_all(&dir).unwrap();
        let ini = dir.join("d3dx_user.ini");
        let bak = dir.join(WIPED_BAK);
        std::fs::write(&ini, "[Constants]\n$\\mods\\a\\a.ini\\v = 1\n").unwrap();
        assert!(wipe_user_config_in(&dir, "gi").unwrap());
        // options saved after the wipe
        std::fs::write(&ini, "[Constants]\n$\\mods\\a\\a.ini\\v = 9\n").unwrap();
        unwipe_user_config_in(&dir, "gi").unwrap();
        assert!(std::fs::read_to_string(&ini).unwrap().contains("v = 1"));
        assert!(std::fs::read_to_string(&bak).unwrap().contains("v = 9"), "the file that was replaced is kept");
        // again: back to what was there
        unwipe_user_config_in(&dir, "gi").unwrap();
        assert!(std::fs::read_to_string(&ini).unwrap().contains("v = 9"));
        assert!(std::fs::read_to_string(&bak).unwrap().contains("v = 1"));
        // the file in place can't be read: it isn't taken for a missing one
        #[cfg(windows)]
        {
            let held = crate::xxmi::hold(&ini);
            let r = unwipe_user_config_in(&dir, "gi");
            drop(held);
            assert!(r.is_err());
            assert!(std::fs::read_to_string(&ini).unwrap().contains("v = 9"));
        }
        // no file in place: the copy is just put back
        std::fs::remove_file(&ini).unwrap();
        unwipe_user_config_in(&dir, "gi").unwrap();
        assert!(std::fs::read_to_string(&ini).unwrap().contains("v = 1"));
        // a copy that can't be written: the file in place goes back to what it held, and the copy keeps its own
        std::fs::write(&ini, "[Constants]\n$\\mods\\a\\a.ini\\v = 5\n").unwrap();
        let mut ro = std::fs::metadata(&bak).unwrap().permissions();
        ro.set_readonly(true);
        std::fs::set_permissions(&bak, ro.clone()).unwrap();
        assert!(unwipe_user_config_in(&dir, "gi").is_err());
        assert!(std::fs::read_to_string(&ini).unwrap().contains("v = 5"));
        assert!(std::fs::read_to_string(&bak).unwrap().contains("v = 1"));
        ro.set_readonly(false);
        std::fs::set_permissions(&bak, ro).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_linked_shader_cache_is_not_followed() {
        let d = tempfile::tempdir().unwrap();
        let outside = d.path().join("outside");
        std::fs::create_dir_all(outside.join("inner")).unwrap();
        std::fs::write(outside.join("keep.txt"), "mine").unwrap();
        std::fs::write(outside.join("inner").join("keep.txt"), "mine").unwrap();
        let imp = d.path().join("imp");
        std::fs::create_dir_all(imp.join("ShaderCache")).unwrap();
        std::fs::write(imp.join("ShaderCache").join("a.bin"), [0u8; 10]).unwrap();
        let junction = |link: &Path, to: &Path| std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(link).arg(to).output().unwrap().status.success();
        // a link inside the cache goes as a link
        assert!(junction(&imp.join("ShaderCache").join("linked"), &outside.join("inner")));
        assert_eq!(clear_shader_cache_in(&imp, "gi").unwrap(), 10);
        assert!(std::fs::read_dir(imp.join("ShaderCache")).unwrap().next().is_none());
        assert!(outside.join("inner").join("keep.txt").is_file());
        // the cache itself a link: nothing goes
        std::fs::remove_dir(imp.join("ShaderCache")).unwrap();
        assert!(junction(&imp.join("ShaderCache"), &outside));
        assert_eq!(clear_shader_cache_in(&imp, "gi").unwrap(), 0);
        assert!(outside.join("keep.txt").is_file() && outside.join("inner").join("keep.txt").is_file());
        let _ = std::fs::remove_dir(imp.join("ShaderCache"));
    }

    #[test]
    fn pending_marks_collect() {
        mark_changed("zzz-test");
        assert!(with_pending(|p| p.contains("zzz-test")).unwrap());
        with_pending(|p| { p.remove("zzz-test"); });
    }
}

#[cfg(test)]
pub(crate) mod press_tests {
    use super::reloads::{next, Next, Waiting};
    use super::{focus_game, keys_blocked, TEST_BLOCKED};
    use std::time::{Duration, Instant};

    /// The reloads the watcher would press for one action with automatic reloads on and the game in front: `marks`
    /// are its `mark_changed` times, the job ran until `job_end`. Looks every 700 ms, as the watcher does; a load takes 4 s.
    pub(crate) fn presses(marks: &[Instant], job_end: Instant) -> u32 {
        let Some(&first) = marks.iter().min() else { return 0 };
        let (mut last, mut n, mut at): (Option<Instant>, u32, Instant) = (None, 0, first);
        while at < job_end + Duration::from_secs(70) {
            let marked = marks.iter().copied().filter(|m| *m <= at).max().unwrap_or(first);
            // a mark since the last press waits for the next one
            let needed = last.is_none_or(|t| marked > t);
            let w = Waiting { auto: true, needed, reachable: true, since: at - marked, working: at < job_end, loading: last.is_some_and(|t| at - t < Duration::from_secs(4)), ..Default::default() };
            if next(&w) == Next::Press { last = Some(at); n += 1; }
            at += Duration::from_millis(700);
        }
        n
    }

    #[test]
    fn a_game_run_as_administrator_takes_no_keys() {
        assert!(!keys_blocked("zzz"));
        TEST_BLOCKED.with(|b| b.set(true));
        assert!(focus_game("zzz").unwrap_err().to_string().starts_with("Zenless Zone Zero runs as administrator"));
    }

    #[test]
    fn one_action_is_one_reload() {
        let start = Instant::now();
        let ms = |n: u64| start + Duration::from_millis(n);
        // a fix on three mods: each mod's run marks the game when it ends, seconds apart, inside one job
        assert_eq!(presses(&[ms(0), ms(4_000), ms(8_500)], ms(9_000)), 1);
        // a toggle, then the scan after it and the menu's pictures drawn again a second later, with no job around them
        assert_eq!(presses(&[ms(0), ms(900), ms(1_800)], ms(0)), 1);
        // two actions half a minute apart are two
        assert_eq!(presses(&[ms(0), ms(30_000)], ms(0)), 2);
    }
}
