//! What a running game has of its mods, and how it ended. A game started from HoYoPlay, Steam or its own exe comes up without its mod loader
//! and looks the same from outside. The proof is the loader's DLL: Windows says which processes have that file loaded, so the game's process is
//! never opened, and one that runs as administrator or behind an anti-cheat is no different. Silver Palace and Neverness to Everness have their
//! own answer (paks.rs `Look`). One thread follows each run of a game, from when it's seen until it's closed. Owner: SYSTEM area.
use super::{game_pids, name_matches, processes, stop, Proc};
use crate::db::{Db, Shared};
use crate::games::GameDef;
use crate::model::GameNow;
use crate::paks::InGame;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// ── is the loader in it ──

/// The processes that have this file open or loaded. A file that isn't there: none, since Windows keeps a loaded one. None: Windows doesn't say.
#[cfg(windows)]
pub fn who_has(file: &Path) -> Option<Vec<u32>> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    #[link(name = "ntdll")]
    extern "system" { fn NtQueryInformationFile(file: *mut core::ffi::c_void, status: *mut [usize; 2], out: *mut core::ffi::c_void, len: u32, class: i32) -> i32; }
    const READ_ATTRIBUTES: u32 = 0x80;
    const PROCESS_IDS_USING_FILE: i32 = 47;
    let f = match std::fs::OpenOptions::new().access_mode(READ_ATTRIBUTES).open(file) {
        Ok(f) => f,
        Err(e) => return (e.kind() == std::io::ErrorKind::NotFound).then(Vec::new),
    };
    // a count, then that many ids
    let mut out = vec![0usize; 4096];
    let mut status = [0usize; 2];
    // SAFETY: a file handle that lives through the call, a live local for the status, and a buffer of the length passed.
    let r = unsafe { NtQueryInformationFile(f.as_raw_handle().cast(), &mut status, out.as_mut_ptr().cast(), std::mem::size_of_val(&out[..]) as u32, PROCESS_IDS_USING_FILE) };
    let n = (out[0] as u32) as usize;
    (r == 0).then(|| out[1..].iter().take(n).map(|p| *p as u32).collect())
}
#[cfg(not(windows))]
pub fn who_has(_file: &Path) -> Option<Vec<u32>> { None }

/// A game with a window for this long has its loader, if it gets one: it goes in with the first window.
const SETTLES: Duration = Duration::from_secs(40);
/// XXMI Launcher is still open: this long after the start of the game it isn't at work on it any more.
const GIVES_UP: Duration = Duration::from_secs(180);

/// What says whether the loader is in the game.
#[derive(Debug, Clone, Copy, Default)]
struct Signs {
    /// One of the game's processes has the loader's DLL. None: nobody can say.
    dll: Option<bool>,
    /// The loader saved its values since the game started.
    saved: bool,
    /// The game shows a window.
    window: bool,
    /// XXMI Launcher is open.
    launcher: bool,
    up: Duration,
}
/// None: not sure, or not yet.
fn loader_in(s: Signs) -> Option<bool> {
    if s.saved || s.dll == Some(true) { return Some(true); }
    (s.dll == Some(false) && s.window && s.up >= if s.launcher { GIVES_UP } else { SETTLES }).then_some(false)
}

/// The DLL XXMI Launcher loads into this game. None where Play wouldn't bring one, or where the player loads another one.
fn loaders_dll(db: &Db, g: &GameDef) -> Option<PathBuf> {
    let cfg = super::config(db, g.id).ok().filter(|c| g.xxmi && c.xxmi_available && c.via == "xxmi")?;
    if cfg.dll.is_some_and(|d| d.inject_mode == "SKIP") { return None; }
    Some(crate::games::importer_dir(db, g.id).ok()?.join("d3d11.dll"))
}

fn signs(dll: &Path, procs: &[Proc], pids: &[u32], born: SystemTime) -> Signs {
    let saved = dll.parent().and_then(|d| std::fs::metadata(d.join("d3dx_user.ini")).ok()).and_then(|m| m.modified().ok()).is_some_and(|at| at > born);
    Signs { dll: who_has(dll).map(|has| pids.iter().any(|p| has.contains(p))), saved, window: crate::devtools::has_window(pids),
        launcher: procs.iter().any(|p| name_matches(&p.name, crate::xxmi::EXE_NAME)), up: born.elapsed().unwrap_or_default() }
}

// ── who started it ──

/// A start made here, and until when a game that comes up is from it. Saved: gachamod may be closed while the game runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Here { at: u64, until: u64, vanilla: bool }
/// A launcher may update the game first.
const COMES_WITHIN: u64 = 15 * 60_000;
/// A game that closes may be starting itself again, after an update of its own.
const AGAIN_WITHIN: u64 = 60_000;
fn key(game: &str) -> String { format!("{game}.startedHere") }
fn ms(t: SystemTime) -> u64 { t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// Play started this game. `at`: before anything did.
pub fn note_start(db: &Db, game: &str, vanilla: bool, at: SystemTime) {
    let _ = db.set_setting_json(&key(game), &Here { at: ms(at), until: ms(at) + COMES_WITHIN, vanilla });
}
/// The start here that a game born then came from.
fn from_here(db: &Db, game: &str, born: SystemTime) -> Option<Here> {
    db.setting_json::<Here>(&key(game)).ok().flatten().filter(|h| (h.at..=h.until).contains(&ms(born)))
}
fn note_end(db: &Db, game: &str, here: Option<&Here>, at: SystemTime) {
    match here { Some(h) => { let _ = db.set_setting_json(&key(game), &Here { until: ms(at) + AGAIN_WITHIN, ..h.clone() }); } None => { let _ = db.clear_setting(&key(game)); } }
}

// ── the menu ──

/// Setting: "1" once the player has opened the skin menu in a game.
const MENU_KNOWN: &str = "menu.opened";
static MENU_USED: AtomicBool = AtomicBool::new(false);
/// The menu over a game opened.
pub(crate) fn menu_used() { MENU_USED.store(true, Ordering::Relaxed); }

/// What a running game has of the skin menu.
fn menu_of(db: &Db, g: &GameDef, pids: &[u32]) -> GameNow {
    let admin = !crate::devtools::self_elevated() && pids.iter().any(|p| crate::devtools::elevated(*p));
    let works = if g.paks() { crate::paks::switches(db, g.id) } else { crate::live::has_groups(db, g.id) };
    if !works { return GameNow { admin, ..Default::default() }; }
    let menu = crate::live::menu_settings(db, g.id);
    // the game draws its own there, and takes the key itself
    let drawn = menu.style == "game" || (admin && !g.paks() && crate::live::allowed(db, g.id));
    let known = db.setting(MENU_KNOWN).ok().flatten().as_deref() == Some("1") || (drawn && crate::live::drawn_menu_used(db, g.id));
    GameNow { menu: Some(menu.key), menu_known: known, menu_blocked: admin && !drawn, admin, ..Default::default() }
}

// ── how it ended ──

/// Closed this soon after it came up, a game didn't get far.
const QUICK: Duration = Duration::from_secs(60);
/// One that starts itself again after an update, or that its launcher started for another one, is back by then.
const HANDS_OVER: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 12 });

#[derive(Debug, Clone, Copy, Default)]
struct End {
    ran: Duration,
    /// What the game's process said as it ended: 0 when it closed the way it closes for a player. None: Windows doesn't say.
    code: Option<u32>,
    /// Stop, End task or Cancel.
    stopped: bool,
    /// Play started it, with mods that are on.
    with_mods: bool,
    loader: Option<bool>,
    /// Its switcher hadn't got the mods into it yet.
    early: bool,
    /// Genshin Impact, and the player hasn't been told about its "Illegal tool detected".
    kick: bool,
}
/// What the player hears about it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ended { Kicked, Quick }
/// Nothing about a game the player closed.
fn ending(e: End) -> Option<Ended> {
    if e.stopped || !e.with_mods || e.code == Some(0) || e.loader == Some(false) { return None; }
    if e.kick { return Some(Ended::Kicked); }
    (e.ran < QUICK || e.early).then_some(Ended::Quick)
}

/// A message about a game. `about` says which buttons it gets ("without", "closed", "kick"; src/screens/home/gameNews.ts).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct News { pub text: String, pub game: String, pub about: &'static str, pub detail: Option<String> }

fn news(g: &GameDef, about: &'static str, text: String, detail: Option<&str>) -> News { News { text, game: g.id.into(), about, detail: detail.map(String::from) } }
fn without_news(g: &GameDef, outside: bool, switches: bool) -> News {
    let name = g.name;
    if outside { return news(g, "without", format!("{name} runs without your mods, because it wasn't started here"), None); }
    if !switches { return news(g, "without", format!("{name} runs without your mods, because the mod loader didn't start with it"), None); }
    let (tool, detail) = if g.id == "nte" { ("Anomaly", NO_ANOMALY) } else { ("Silverium", "Silverium may not know this version of the game yet. If this happens again, turn off switching skins in Settings, In game") };
    news(g, "without", format!("{name} runs without your mods, because {tool} didn't start with it"), Some(detail))
}
const NO_ANOMALY: &str = "Anomaly may not know this version of the game yet, so the next start does without it. To try it again, turn on switching skins in Settings, In game";

// ── one run ──

static NOW: Mutex<Vec<(&'static str, GameNow)>> = Mutex::new(Vec::new());
/// What is known about the running game. None while it's closed or was only just seen.
pub fn now(game: &str) -> Option<GameNow> { NOW.lock().ok()?.iter().find(|(g, _)| *g == game).map(|(_, n)| n.clone()) }
/// The game runs without its mods, so its reload key brings nothing in.
pub fn runs_bare(game: &str) -> bool { now(game).is_some_and(|n| n.without.is_some()) }
fn put(game: &'static str, now: Option<&GameNow>) {
    if let Ok(mut l) = NOW.lock() { l.retain(|(g, _)| *g != game); if let Some(n) = now { l.push((game, n.clone())); } }
}

/// The skin menu over this running game is gachamod's own window, so it goes away with gachamod.
pub fn needs_gachamod(db: &Db, game: &str) -> bool {
    now(game).is_none_or(|n| n.menu.is_some() && !n.menu_blocked) && crate::live::menu_keys(db).iter().any(|(g, _)| g == game)
}

/// Follow a game that was just seen running until it closes. `tell`: what is known about it changed (None: it closed). `say`: a message.
pub fn follow(db: Shared, game: &str, tell: impl Fn(&str, Option<&GameNow>) + Send + 'static, say: impl Fn(News) + Send + 'static) {
    let Some(g) = crate::games::def(game) else { return };
    let followed = || FOLLOWED.lock().unwrap_or_else(|e| e.into_inner());
    { let mut l = followed(); if l.contains(&g.id) { return; } l.push(g.id); }
    let _ = std::thread::Builder::new().name("gachamod-run".into()).spawn(move || loop {
        let over = run(&db, g, &tell, &say);
        // one that starts itself again at once: the watcher, which looks every 3 s, may not have seen it gone
        let since = std::time::Instant::now();
        if stop::comes_up(AT_ONCE, Duration::from_millis(500), &|| !game_pids(&processes(), g.id).is_empty(), &|| since.elapsed() < AT_ONCE, &|| true) { continue; }
        followed().retain(|x| *x != g.id);
        if let Some(over) = over { after(&db, g, over, &say); }
        return;
    });
}
/// The games a thread follows now.
static FOLLOWED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
const AT_ONCE: Duration = Duration::from_secs(4);

/// A run that ended.
struct Over { end: End, at: std::time::Instant, switches: bool }

fn mods_on(db: &Shared, game: &str) -> bool { db.lock().ok().and_then(|d| crate::library::list(&d, game).ok()).is_some_and(|l| l.iter().any(|m| m.loaded())) }

fn run(db: &Shared, g: &'static GameDef, tell: &dyn Fn(&str, Option<&GameNow>), say: &dyn Fn(News)) -> Option<Over> {
    let (seen, mut pids) = (std::time::Instant::now(), game_pids(&processes(), g.id));
    let born = pids.iter().filter_map(|p| super::started(*p)).min().unwrap_or_else(SystemTime::now);
    let mut held = Held::open(&pids);
    let (here, dll) = match db.lock() { Ok(d) => (from_here(&d, g.id, born), loaders_dll(&d, g)), Err(_) => return None };
    let own = crate::paks::Look::at(db, g.id);
    let (vanilla, switches) = (here.as_ref().is_some_and(|h| h.vanilla), own.as_ref().is_some_and(|l| l.switches));
    let (mut loader, mut old, mut told, mut hung, mut last) = (None, false, false, false, None::<GameNow>);
    loop {
        // once it's in, it stays in. A game that hangs without a window has a message of its own
        if loader != Some(true) && !vanilla && !stop::left_behind(g.id) {
            let procs = processes();
            pids = game_pids(&procs, g.id);
            let look = match (&dll, &own) {
                (Some(dll), _) => loader_in(signs(dll, &procs, &pids, born)),
                (_, Some(own)) => own.mods_in(&pids, born.elapsed().unwrap_or_default(), here.is_some()).map(|m| { old = m == InGame::OldLoader; m == InGame::Yes }),
                _ => None,
            };
            if look.is_some() && look != loader {
                crate::logs::info(format!("{}: the mods {} in the running game", g.id, if look == Some(true) { "are" } else { "aren't" }));
                if switches && here.is_some() { crate::paks::came_up(db, g.id, look == Some(true)); }
                loader = look;
            }
        } else if switches && loader.is_none() && here.is_some() && !vanilla && !hung {
            hung = true;
            crate::paks::came_up(db, g.id, false);
        }
        let without = (loader == Some(false)).then(|| if old { "old" } else if here.is_some() { "loader" } else { "outside" }.to_string());
        if let Ok(d) = db.lock() {
            if MENU_USED.swap(false, Ordering::Relaxed) { let _ = d.set_setting(MENU_KNOWN, "1"); }
            let mut now = menu_of(&d, g, &pids);
            drop(d);
            // without mods there is nothing to pick
            if without.is_some() || vanilla { (now.menu, now.menu_blocked) = (None, false); }
            now.without = without.clone();
            now.mods_in = loader == Some(true);
            if last.as_ref() != Some(&now) { put(g.id, Some(&now)); tell(g.id, Some(&now)); last = Some(now); }
        }
        // (that its loader doesn't know the game is said by paks.rs `loader_came_up`)
        if without.is_some() && !old && !told && mods_on(db, g.id) { told = true; say(without_news(g, here.is_none(), switches)); }
        // the look at the loader is quick, and after it there is only the menu to follow
        if !held.ended(Duration::from_secs(if loader.is_none() { 3 } else { 10 })) { continue; }
        pids = game_pids(&processes(), g.id);
        if pids.is_empty() { break; }
        held.also(&pids);
    }
    let (at, ran) = (std::time::Instant::now(), born.elapsed().unwrap_or_default());
    put(g.id, None);
    tell(g.id, None);
    let kick = match db.lock() { Ok(d) => { note_end(&d, g.id, here.as_ref(), SystemTime::now()); g.id == "gi" && kick_untold(&d) } Err(_) => return None };
    let end = End { ran, code: held.code, stopped: stop::stopped_since(g.id, seen), with_mods: here.is_some() && !vanilla && mods_on(db, g.id), loader,
        early: loader.is_none() && own.is_some_and(|l| l.switches && ran < l.patience()), kick };
    crate::logs::info(format!("{} closed after {} s, code {:?}{}", g.id, ran.as_secs(), held.code, if end.stopped { ", by Stop" } else { "" }));
    Some(Over { end, at, switches })
}

/// Say how it ended, unless the game is back in a moment: an update's restart, or a launcher that hands over.
fn after(db: &Shared, g: &GameDef, Over { end, at, switches }: Over, say: &dyn Fn(News)) {
    let Some(what) = ending(end) else { return };
    let coming = || at.elapsed() < HANDS_OVER || (g.xxmi && super::process_running(crate::xxmi::EXE_NAME));
    let back = || !game_pids(&processes(), g.id).is_empty() || stop::started_since(g.id, at);
    if stop::comes_up(Duration::from_secs(60), Duration::from_secs(1), &back, &coming, &|| true) { return; }
    if what == Ended::Kicked {
        if let Ok(d) = db.lock() { let _ = d.set_setting(super::KICK_TOLD, "0"); }
        return say(news(g, "kick", format!("{} closed by itself. If it said \"Illegal tool detected\", there is a guide for that", g.name), None));
    }
    let without_anomaly = switches && crate::paks::without_switcher(db, g.id);
    say(news(g, "closed", format!("{} closed right after it started. A mod may be the cause", g.name), without_anomaly.then_some(NO_ANOMALY)));
}

/// Genshin Impact runs over XXMI's own d3d11.dll, and its player hasn't heard of the guide.
fn kick_untold(db: &Db) -> bool {
    db.setting(super::KICK_TOLD).ok().flatten().as_deref() != Some("0") && super::kick_check(db, "gi", false).is_ok_and(|k| k.warn)
}

/// The game's processes, held to hear at once when they end and what they said then.
struct Held { open: Vec<isize>, code: Option<u32> }
#[cfg(windows)]
impl Held {
    fn open(pids: &[u32]) -> Held { let mut h = Held { open: Vec::new(), code: None }; h.also(pids); h }
    fn also(&mut self, pids: &[u32]) {
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
        // SAFETY: plain calls; a handle that opens is closed in `ended` or as this is dropped.
        self.code = None;
        for p in pids { let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, *p) }; if !h.is_null() { self.open.push(h as isize); } }
    }
    /// Wait this long at most. True when none of them is left, or when Windows gave none to wait for.
    fn ended(&mut self, wait: Duration) -> bool {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        let Some(first) = self.open.first().copied() else { std::thread::sleep(wait); return true };
        // SAFETY: handles from `also`, each closed once as it leaves the list; the code is a live local.
        unsafe {
            WaitForSingleObject(first as _, wait.as_millis() as u32);
            let code = &mut self.code;
            self.open.retain(|h| {
                if WaitForSingleObject(*h as _, 0) == WAIT_TIMEOUT { return true; }
                let mut c = 0u32;
                // the one that failed counts, when several end
                if GetExitCodeProcess(*h as _, &mut c) != 0 && code.is_none_or(|was| was == 0) { *code = Some(c); }
                CloseHandle(*h as _);
                false
            });
        }
        self.open.is_empty()
    }
}
#[cfg(windows)]
impl Drop for Held {
    // SAFETY: handles from `also` that weren't closed yet.
    fn drop(&mut self) { for h in &self.open { unsafe { windows_sys::Win32::Foundation::CloseHandle(*h as _) }; } }
}
#[cfg(not(windows))]
impl Held {
    fn open(_pids: &[u32]) -> Held { Held { open: Vec::new(), code: None } }
    fn also(&mut self, _pids: &[u32]) {}
    fn ended(&mut self, wait: Duration) -> bool { std::thread::sleep(wait); true }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(3600);
    fn secs(s: u64) -> Duration { Duration::from_secs(s) }

    #[test]
    fn a_game_runs_without_mods_only_when_its_sure() {
        let s = Signs { dll: Some(false), saved: false, window: true, launcher: false, up: secs(41) };
        assert_eq!(loader_in(s), Some(false));
        assert_eq!(loader_in(Signs { dll: Some(true), up: secs(1), ..s }), Some(true));
        // not yet: it only just came up, or shows no window
        assert_eq!(loader_in(Signs { up: secs(20), ..s }), None);
        assert_eq!(loader_in(Signs { window: false, up: LONG, ..s }), None);
        // XXMI Launcher may still be at it. One that stays open for hours isn't
        assert_eq!(loader_in(Signs { launcher: true, up: secs(100), ..s }), None);
        assert_eq!(loader_in(Signs { launcher: true, up: LONG, ..s }), Some(false));
        // Windows doesn't say, or another DLL in the same folder saves its values
        assert_eq!(loader_in(Signs { dll: None, up: LONG, ..s }), None);
        assert_eq!(loader_in(Signs { saved: true, up: LONG, ..s }), Some(true));
    }

    /// A real DLL in a real process: this one.
    #[cfg(windows)]
    #[test]
    fn windows_says_who_has_a_dll_loaded() {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::FreeLibrary;
        use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
        let d = tempfile::tempdir().unwrap();
        let dll = d.path().join("d3d11.dll");
        assert_eq!(who_has(&dll), Some(vec![]), "gone, so in nobody");
        std::fs::copy(PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("version.dll"), &dll).unwrap();
        assert_eq!(who_has(&dll), Some(vec![]));
        let name: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: a zero-terminated path; the library is let go right after.
        let lib = unsafe { LoadLibraryW(name.as_ptr()) };
        assert!(!lib.is_null());
        assert_eq!(who_has(&dll), Some(vec![std::process::id()]));
        let me = [std::process::id()];
        let s = signs(&dll, &[], &me, SystemTime::now());
        assert_eq!((s.dll, s.saved, s.launcher), (Some(true), false, false));
        assert_eq!(signs(&dll, &[], &[u32::MAX], SystemTime::now()).dll, Some(false));
        unsafe { FreeLibrary(lib) };
        assert_eq!(who_has(&dll), Some(vec![]));
        // its values, from before the game and from while it runs
        let user = d.path().join("d3dx_user.ini");
        std::fs::write(&user, "x").unwrap();
        assert!(!signs(&dll, &[], &me, SystemTime::now() + secs(5)).saved && signs(&dll, &[], &me, SystemTime::now() - secs(5)).saved);
        let xxmi = Proc { pid: 1, name: "xxmi launcher.EXE".into() };
        assert!(signs(&dll, &[xxmi], &me, SystemTime::now()).launcher);
    }

    #[test]
    fn a_start_here_is_told_from_one_elsewhere() {
        let db = Db::memory().unwrap();
        let t = UNIX_EPOCH + secs(1_800_000_000);
        assert_eq!(from_here(&db, "zzz", t), None);
        note_start(&db, "zzz", true, t);
        assert_eq!(from_here(&db, "zzz", t - secs(5)), None, "it ran before");
        assert!(from_here(&db, "zzz", t + secs(600)).is_some_and(|h| h.vanilla), "its launcher updated it first");
        assert_eq!(from_here(&db, "gi", t), None);
        let here = from_here(&db, "zzz", t + secs(9));
        // closed after an hour: it may start itself again, and a start much later is somebody else's
        note_end(&db, "zzz", here.as_ref(), t + secs(3600));
        assert!(from_here(&db, "zzz", t + secs(3620)).is_some_and(|h| h.vanilla));
        assert_eq!(from_here(&db, "zzz", t + secs(3700)), None);
        // one from HoYoPlay ends whatever was noted before
        note_end(&db, "zzz", None, t + secs(4000));
        assert_eq!(from_here(&db, "zzz", t + secs(9)), None);
        note_start(&db, "zzz", false, t + secs(5000));
        assert!(from_here(&db, "zzz", t + secs(5030)).is_some_and(|h| !h.vanilla));
    }

    #[test]
    fn only_a_game_that_broke_off_early_is_news() {
        let crash = End { ran: secs(20), code: Some(0xC000_0005), with_mods: true, ..Default::default() };
        assert_eq!(ending(crash), Some(Ended::Quick));
        assert_eq!(ending(End { code: None, ..crash }), Some(Ended::Quick), "Windows didn't say how");
        // the player closed it, in the game or with Stop
        assert_eq!(ending(End { code: Some(0), ..crash }), None);
        assert_eq!(ending(End { stopped: true, ..crash }), None);
        // played for a while, without mods, or without the loader: no mod did that
        assert_eq!(ending(End { ran: secs(61), ..crash }), None);
        assert_eq!(ending(End { with_mods: false, ..crash }), None);
        assert_eq!(ending(End { loader: Some(false), ..crash }), None);
        // one whose switcher hadn't got the mods in yet
        assert_eq!(ending(End { ran: secs(100), early: true, ..crash }), Some(Ended::Quick));
        // Genshin Impact's kick comes at any time, and never after a normal end
        assert_eq!(ending(End { ran: LONG, kick: true, ..crash }), Some(Ended::Kicked));
        assert_eq!(ending(End { ran: LONG, kick: true, code: Some(0), ..crash }), None);
    }

    /// The DLL that proves it is the one XXMI Launcher loads. No other way of loading mods is judged by it.
    #[test]
    fn only_a_start_through_xxmi_is_judged() {
        let (dir, db) = (tempfile::tempdir().unwrap(), Db::memory().unwrap());
        let (root, zzz) = (dir.path().to_path_buf(), crate::games::def("zzz").unwrap());
        crate::xxmi_setup::write_config(&root, &[crate::xxmi_setup::Target { code: "ZZMI".into(), game_dir: None }]).unwrap();
        db.set_setting("xxmi.root", &root.to_string_lossy()).unwrap();
        let set = |via_xxmi| crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { importer_dir: Some(root.join("ZZMI").to_string_lossy().into_owned()), via_xxmi, ..Default::default() }).unwrap();
        set(true);
        assert_eq!(loaders_dll(&db, zzz), Some(root.join("ZZMI").join("d3d11.dll")));
        // the player brings a DLL of their own, or starts the game without XXMI
        crate::xxmi::set_importer_config(Some(&root.to_string_lossy()), "ZZMI", &serde_json::json!({ "Importer": { "xxmi_dll_inject_mode": "SKIP" } })).unwrap();
        assert_eq!(loaders_dll(&db, zzz), None);
        crate::xxmi::set_importer_config(Some(&root.to_string_lossy()), "ZZMI", &serde_json::json!({ "Importer": { "xxmi_dll_inject_mode": "HOOK" } })).unwrap();
        db.set_setting_json("zzz.launch", &crate::launch::LaunchConfig { via: "direct".into(), ..Default::default() }).unwrap();
        assert_eq!(loaders_dll(&db, zzz), None);
        for id in ["pgr", "sp", "nte"] { assert_eq!(loaders_dll(&db, crate::games::def(id).unwrap()), None, "{id}"); }
    }

    /// Closing the window keeps gachamod for a game only while its F7 menu is gachamod's and works there (src-tauri background.rs).
    #[test]
    fn a_game_needs_gachamod_for_its_menu_only() {
        let db = Db::memory().unwrap();
        assert!(!needs_gachamod(&db, "sp"), "no mods, so no menu");
        db.conn.execute("INSERT INTO mods (id, game, rel_path, data, scanned_at) VALUES ('m', 'sp', 'm', '{}', 0)", []).unwrap();
        assert!(needs_gachamod(&db, "sp"), "it came up just now");
        let with = |now: GameNow| { put("sp", Some(&now)); let needs = needs_gachamod(&db, "sp"); put("sp", None); needs };
        let menu = GameNow { menu: Some("F7".into()), ..Default::default() };
        assert!(with(menu.clone()));
        assert!(!with(GameNow { menu_blocked: true, admin: true, ..menu }), "F7 can't open it");
        assert!(!with(GameNow { without: Some("outside".into()), ..Default::default() }), "it has no mods");
        db.set_setting("sp.elevated", "1").unwrap();
        assert!(crate::devtools::self_elevated() || !needs_gachamod(&db, "sp"));
    }

    #[test]
    fn the_words_say_why() {
        let g = |id| crate::games::def(id).unwrap();
        assert_eq!(without_news(g("zzz"), true, false).text, "Zenless Zone Zero runs without your mods, because it wasn't started here");
        assert_eq!(without_news(g("sp"), true, true).text, "Silver Palace runs without your mods, because it wasn't started here");
        assert_eq!(without_news(g("zzz"), false, false).text, "Zenless Zone Zero runs without your mods, because the mod loader didn't start with it");
        let nte = without_news(g("nte"), false, true);
        assert!(nte.text.ends_with("because Anomaly didn't start with it") && nte.detail.unwrap().contains("the next start does without it"));
    }

    /// A whole run, with a small program as the game: what the window hears, and what the player reads.
    #[cfg(windows)]
    #[test]
    fn a_run_from_start_to_end() {
        let d = tempfile::tempdir().unwrap();
        let mods = d.path().join("HIMI").join("Mods");
        std::fs::create_dir_all(mods.join("Elysia")).unwrap();
        std::fs::write(mods.join("Elysia").join("mod.ini"), "[TextureOverrideBody]\nhash = 12345678\n").unwrap();
        let db: Shared = std::sync::Arc::new(Mutex::new(Db::memory().unwrap()));
        crate::games::save_paths(&db.lock().unwrap(), "hi3", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
        crate::library::scan(&db, "hi3").unwrap();
        assert!(mods_on(&db, "hi3"));
        let g = crate::games::def("hi3").unwrap();
        let play = |code: &str, vanilla: Option<bool>, stopped: bool| {
            let at = SystemTime::now();
            let mut child = std::process::Command::new("cmd.exe").args(["/c", &format!("ping -n 2 127.0.0.1 >nul & exit {code}")]).spawn().unwrap();
            if let Some(v) = vanilla { note_start(&db.lock().unwrap(), "hi3", v, at); }
            super::super::TEST_PROCS.with(|t| *t.borrow_mut() = Some(vec![Proc { pid: child.id(), name: g.process_names[0].into() }]));
            let (told, said) = (std::cell::RefCell::new(Vec::new()), std::cell::RefCell::new(Vec::new()));
            let hear = |n: News| said.borrow_mut().push((n.about, n.text));
            let over = run(&db, g, &|_, now| {
                told.borrow_mut().push(now.is_some());
                super::super::TEST_PROCS.with(|t| *t.borrow_mut() = Some(vec![]));
                if stopped && now.is_some() { assert!(stop::close("hi3").unwrap()); }
            }, &hear);
            after(&db, g, over.unwrap(), &hear);
            super::super::TEST_PROCS.with(|t| *t.borrow_mut() = None);
            let _ = child.wait();
            assert_eq!((told.into_inner(), now("hi3")), (vec![true, false], None));
            db.lock().unwrap().clear_setting(&key("hi3")).unwrap();
            said.into_inner()
        };
        assert_eq!(play("5", Some(false), false), [("closed", "Honkai Impact 3rd closed right after it started. A mod may be the cause".to_string())]);
        assert_eq!(play("0", Some(false), false), [], "the player closed it");
        assert_eq!(play("5", Some(false), true), [], "Stop");
        assert_eq!(play("5", Some(true), false), [], "without mods");
        assert_eq!(play("5", None, false), [], "started elsewhere");
    }

    #[cfg(windows)]
    #[test]
    fn a_process_that_ends_says_how() {
        let run = |code: &str| std::process::Command::new("cmd.exe").args(["/c", &format!("ping -n 2 127.0.0.1 >nul & exit {code}")]).spawn().unwrap();
        for (code, said) in [("0", 0), ("3", 3)] {
            let mut child = run(code);
            let mut held = Held::open(&[child.id()]);
            assert!(!held.ended(Duration::ZERO));
            while !held.ended(secs(5)) {}
            assert_eq!(held.code, Some(said));
            let _ = child.wait();
        }
    }
}
