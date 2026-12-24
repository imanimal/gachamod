//! Keys for the running game, pressed without taking the player out of the menu over it (docs/ingame.md, "Keys without
//! the focus").
//!
//! The loader reads the keyboard only while the game's window is in front, or a window with one certain title
//! (`additional_foreground_window` in d3dx.ini, `live::loader_settings`). gachamod's menu window has that title only for
//! the moment it presses something, so what the player types into its search never reaches a mod. The game doesn't come
//! to the front for it: a game that fences in the cursor whenever it is in front never gets the chance.
//!
//! Every key that goes down is let go again whatever happens: the keys are released when a press ends early (the
//! player clicked elsewhere, an error, a panic), and `watch_over` lets them go when gachamod itself is killed.
//!
//! A loader without that option (`takes_our_title`), or a game that hasn't loaded it yet, still gets the keys the old
//! way, with the game in front for a moment (`live::send`). Owner: INGAME area.

use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::time::Duration;

/// The menu window's title, and the one it has while gachamod presses keys for the game.
pub const TITLE: &str = "gachamod menu";
pub const TITLE_KEYS: &str = "gachamod menu (pressing keys)";
/// The loader's setting that names the window.
pub const SETTING: &str = "additional_foreground_window";

/// Where keys pressed now would go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front { Game, Menu, Other }

/// One moment of a press: these keys go down, those go up, then a pause long enough for the loader, which looks at the
/// keyboard once a frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step { pub down: Vec<u16>, pub up: Vec<u16>, pub ms: u64 }

/// How a press ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Went {
    All,
    /// The window the keys went to lost its place in front (the player clicked elsewhere): the rest wasn't pressed.
    Cut,
}

/// What a press needs from Windows. Tests put a stand-in desktop here.
pub trait Desk {
    fn front(&self) -> Front;
    fn title(&self, title: &str);
    fn keys(&self, codes: &[u16], up: bool);
    fn wait(&self, ms: u64);
}

/// The keys that are down now, let go when this ends, however it ends.
struct Down<'a, D: Desk + ?Sized> { desk: &'a D, codes: Vec<u16> }

impl<D: Desk + ?Sized> Down<'_, D> {
    fn press(&mut self, codes: &[u16]) {
        if codes.is_empty() { return; }
        note(codes, true);
        self.codes.extend_from_slice(codes);
        self.desk.keys(codes, false);
    }
    fn release(&mut self, codes: &[u16]) {
        if codes.is_empty() { return; }
        self.desk.keys(codes, true);
        self.codes.retain(|c| !codes.contains(c));
        note(codes, false);
    }
}

impl<D: Desk + ?Sized> Drop for Down<'_, D> {
    fn drop(&mut self) {
        let left: Vec<u16> = std::mem::take(&mut self.codes).into_iter().rev().collect();
        if !left.is_empty() { self.desk.keys(&left, true); note(&left, false); }
    }
}

/// The menu's title goes back when this ends.
struct Titled<'a, D: Desk + ?Sized>(&'a D);
impl<D: Desk + ?Sized> Drop for Titled<'_, D> { fn drop(&mut self) { self.0.title(TITLE); } }

/// Frames the loader needs to see that a key is up again before it stops looking: a key it last saw down would not
/// count as pressed the next time.
const SETTLE_MS: u64 = 70;

/// Press `steps` into the window that is in front now, the game or the menu. Each step first looks whether that window
/// is still there: keys never go to a window the player clicked meanwhile.
pub fn press<D: Desk + ?Sized>(desk: &D, steps: &[Step]) -> Went { press_unless(desk, steps, &|_| false) }

/// `press`, but not on with step `i` once `stop(i)` says so. The loader then sees every key up before the next message.
pub fn press_unless<D: Desk + ?Sized>(desk: &D, steps: &[Step], stop: &dyn Fn(usize) -> bool) -> Went {
    let to = desk.front();
    if to == Front::Other { return Went::Cut; }
    let _titled = (to == Front::Menu).then(|| { desk.title(TITLE_KEYS); Titled(desk) });
    let mut down = Down { desk, codes: Vec::new() };
    let mut stopped = false;
    for (i, s) in steps.iter().enumerate() {
        if desk.front() != to { return Went::Cut; }
        stopped = stop(i);
        if stopped { break; }
        down.release(&s.up);
        down.press(&s.down);
        desk.wait(s.ms);
    }
    drop(down);
    if to == Front::Menu || stopped { desk.wait(SETTLE_MS); }
    if desk.front() == to && !stopped { Went::All } else { Went::Cut }
}

/// One press of a key with these held: down and up again, each long enough for a game at 30 frames a second.
pub fn key_press(code: u16, held: &[u16]) -> Vec<Step> {
    let mut all = held.to_vec();
    all.push(code);
    vec![Step { down: all.clone(), up: vec![], ms: 60 }, Step { down: vec![], up: all.into_iter().rev().collect(), ms: 60 }]
}

// ── the keys that are down, for the watcher of a killed gachamod ──

/// One bit per key code. `watch_over` reads a copy that Windows shares between the two processes.
static BITS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

fn note(codes: &[u16], down: bool) {
    for c in codes {
        let (i, bit) = ((*c as usize >> 6) & 3, 1u64 << (*c & 63));
        if down { BITS[i].fetch_or(bit, Ordering::SeqCst); } else { BITS[i].fetch_and(!bit, Ordering::SeqCst); }
    }
    share::store([0, 1, 2, 3].map(|i| BITS[i].load(Ordering::SeqCst)));
}

fn codes_in(bits: [u64; 4]) -> Vec<u16> { (0..256u16).filter(|c| bits[*c as usize >> 6] >> (*c & 63) & 1 == 1).collect() }

/// Which process this copy of gachamod was started to watch over (`--let-go=<pid>`), if it was.
const LET_GO: &str = "--let-go=";

/// First thing at a start: a copy started by `watch_over` waits here until the gachamod it watches is gone, lets go of
/// the keys that one still held, and returns true (this copy ends). It shows no window and opens no files.
pub fn guard(args: &[String]) -> bool {
    let Some(pid) = args.iter().find_map(|a| a.strip_prefix(LET_GO)).and_then(|p| p.parse::<u32>().ok()) else { return false };
    share::wait_and_let_go(pid);
    true
}

/// Start the copy that lets go of the keys when this process is killed. Once per run, before the first key goes down.
/// It ends with this process.
pub fn watch_over() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        if cfg!(test) || std::env::var_os("GACHAMOD_NO_RELOAD").is_some() { return; }
        share::open_own();
        if let Err(e) = share::start_guard() { crate::logs::warn(format!("couldn't start the copy that lets go of keys: {e}")); }
    });
}

/// The menu window over the game (0: none), told by the window's owner (src-tauri overlay.rs).
static MENU: AtomicIsize = AtomicIsize::new(0);
pub fn set_menu(window: isize) { MENU.store(window, Ordering::Relaxed); }

/// The real desktop, for the game with these processes.
pub struct Windows { pub pids: Vec<u32> }

impl Desk for Windows {
    fn front(&self) -> Front { win::front(&self.pids, MENU.load(Ordering::Relaxed)) }
    fn title(&self, title: &str) { win::title(MENU.load(Ordering::Relaxed), title) }
    fn keys(&self, codes: &[u16], up: bool) { win::keys(codes, up) }
    fn wait(&self, ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
}

/// The menu window over the game is in front.
pub fn menu_in_front() -> bool { win::front(&[], MENU.load(Ordering::Relaxed)) == Front::Menu }

#[cfg(windows)]
mod win {
    use super::Front;
    use crate::devtools::win as input;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetWindowTextW};

    pub fn front(pids: &[u32], menu: isize) -> Front {
        // SAFETY: no arguments.
        let w = unsafe { GetForegroundWindow() } as isize;
        if w != 0 && w == menu { Front::Menu } else if input::foreground_in(pids) { Front::Game } else { Front::Other }
    }

    pub fn title(menu: isize, title: &str) {
        if menu == 0 { return; }
        let t: Vec<u16> = title.encode_utf16().chain([0]).collect();
        // SAFETY: a zero-terminated string; a window that is gone makes the call fail.
        unsafe { SetWindowTextW(menu as _, t.as_ptr()) };
    }

    pub fn keys(codes: &[u16], up: bool) {
        let list: Vec<_> = codes.iter().map(|c| input::key(*c, up)).collect();
        input::send(&list);
    }
}

#[cfg(not(windows))]
mod win {
    pub fn front(_pids: &[u32], _menu: isize) -> super::Front { super::Front::Other }
    pub fn title(_menu: isize, _title: &str) {}
    pub fn keys(_codes: &[u16], _up: bool) {}
}

/// The four words of `BITS`, in memory a second copy of gachamod can read after this one is gone.
#[cfg(windows)]
mod share {
    use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE};
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

    static VIEW: AtomicPtr<AtomicU64> = AtomicPtr::new(std::ptr::null_mut());

    /// The same memory for everyone who names the same process.
    fn view(pid: u32) -> *mut AtomicU64 {
        let name: Vec<u16> = format!("Local\\gachamod-keys-{pid}").encode_utf16().chain([0]).collect();
        // SAFETY: a zero-terminated name and a size both sides agree on. The handle stays open for the process's life,
        // which is what keeps the memory there.
        unsafe {
            let h = CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, 32, name.as_ptr());
            if h.is_null() { return std::ptr::null_mut(); }
            MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, 32).Value.cast()
        }
    }

    pub fn open_own() { VIEW.store(view(std::process::id()), Ordering::SeqCst); }

    pub fn store(bits: [u64; 4]) {
        let v = VIEW.load(Ordering::SeqCst);
        if v.is_null() { return; }
        // SAFETY: 32 mapped bytes, aligned to a page, only used as atomics.
        for (i, b) in bits.iter().enumerate() { unsafe { (*v.add(i)).store(*b, Ordering::SeqCst); } }
    }

    pub fn start_guard() -> std::io::Result<()> {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new(std::env::current_exe()?).arg(format!("{}{}", super::LET_GO, std::process::id())).creation_flags(NO_WINDOW).spawn().map(drop)
    }

    pub fn wait_and_let_go(pid: u32) {
        let v = view(pid);
        // SAFETY: the handle is checked and closed; the view is the 32 bytes both copies share.
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() || v.is_null() { return; }
            WaitForSingleObject(h, u32::MAX);
            CloseHandle(h);
            let left = super::codes_in([0, 1, 2, 3].map(|i| (*v.add(i)).load(Ordering::SeqCst)));
            if !left.is_empty() { super::win::keys(&left, true); }
        }
    }
}

#[cfg(not(windows))]
mod share {
    pub fn open_own() {}
    pub fn store(_bits: [u64; 4]) {}
    pub fn start_guard() -> std::io::Result<()> { Ok(()) }
    pub fn wait_and_let_go(_pid: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeSet;

    /// A desktop with a game that fences in the cursor whenever it is in front, a loader that looks at the keyboard
    /// once a frame while the game or the right title is in front, and a player who may click elsewhere.
    struct Stand {
        now: Cell<u64>, frame: u64, front: Cell<Front>, title: RefCell<String>, held: RefCell<BTreeSet<u16>>, last: RefCell<BTreeSet<u16>>,
        /// The keys the loader saw go down, with everything held at that moment.
        seen: RefCell<Vec<(u16, Vec<u16>)>>, fenced_ms: Cell<u64>, leaves_at: Option<u64>, pressed_into_other: Cell<u32>, breaks_at: Option<u64>,
    }

    impl Stand {
        fn new(front: Front, frame: u64) -> Self {
            Stand { now: Cell::new(0), frame, front: Cell::new(front), title: RefCell::new(TITLE.into()), held: Default::default(), last: Default::default(),
                seen: Default::default(), fenced_ms: Cell::new(0), leaves_at: None, pressed_into_other: Cell::new(0), breaks_at: None }
        }
        fn hears(&self) -> bool { self.front.get() == Front::Game || self.front.get() == Front::Menu && *self.title.borrow() == TITLE_KEYS }
    }

    impl Desk for Stand {
        fn front(&self) -> Front { self.front.get() }
        fn title(&self, t: &str) { *self.title.borrow_mut() = t.into(); }
        fn keys(&self, codes: &[u16], up: bool) {
            for c in codes { if up { self.held.borrow_mut().remove(c); } else { self.held.borrow_mut().insert(*c); if self.front.get() == Front::Other { self.pressed_into_other.set(self.pressed_into_other.get() + 1); } } }
        }
        fn wait(&self, ms: u64) {
            for _ in 0..ms {
                let t = self.now.get() + 1;
                self.now.set(t);
                if self.leaves_at == Some(t) { self.front.set(Front::Other); }
                if self.breaks_at == Some(t) { panic!("the test breaks here"); }
                if self.front.get() == Front::Game { self.fenced_ms.set(self.fenced_ms.get() + 1); }
                if t % self.frame == 0 && self.hears() {
                    let held = self.held.borrow().clone();
                    for c in held.difference(&self.last.borrow()) { self.seen.borrow_mut().push((*c, held.iter().copied().collect())); }
                    *self.last.borrow_mut() = held;
                }
            }
        }
    }

    const CTRL: u16 = 0x11;
    const UP: u16 = 0x26;
    fn toggle(times: usize) -> Vec<Step> { (0..times).flat_map(|_| key_press(UP, &[CTRL])).collect() }
    fn ups(s: &Stand) -> usize { s.seen.borrow().iter().filter(|(c, held)| *c == UP && held.contains(&CTRL)).count() }

    #[test]
    fn keys_reach_the_loader_from_the_menu_and_the_cursor_stays_free() {
        for frame in [4, 7, 16, 33] {
            let s = Stand::new(Front::Menu, frame);
            assert_eq!(press(&s, &toggle(3)), Went::All);
            assert_eq!(ups(&s), 3, "a frame of {frame} ms");
            assert_eq!((s.fenced_ms.get(), s.title.borrow().as_str(), s.held.borrow().len()), (0, TITLE, 0));
            // and the same key again counts again: the loader saw it go up
            assert_eq!(press(&s, &toggle(1)), Went::All);
            assert_eq!(ups(&s), 4, "a frame of {frame} ms");
        }
    }

    #[test]
    fn what_the_player_types_in_the_menu_never_reaches_a_mod() {
        let s = Stand::new(Front::Menu, 16);
        s.keys(&[0x48], false);
        s.wait(200);
        assert!(s.seen.borrow().is_empty());
    }

    #[test]
    fn a_click_elsewhere_at_any_moment_leaves_no_key_down() {
        for at in 1..700 {
            let s = Stand { leaves_at: Some(at), ..Stand::new(Front::Menu, 16) };
            let went = press(&s, &toggle(4));
            assert!(s.held.borrow().is_empty(), "a key stays down after {at} ms");
            assert_eq!(s.title.borrow().as_str(), TITLE);
            assert_eq!((s.fenced_ms.get(), s.pressed_into_other.get()), (0, 0), "the game or another window got something at {at} ms");
            assert_eq!(went == Went::Cut, s.now.get() >= at, "{at} ms");
        }
    }

    #[test]
    fn nothing_is_pressed_into_another_window() {
        let s = Stand::new(Front::Other, 16);
        assert_eq!(press(&s, &toggle(1)), Went::Cut);
        assert_eq!(s.now.get(), 0);
    }

    #[test]
    fn an_error_in_the_middle_lets_go_of_the_keys() {
        let s = Stand { breaks_at: Some(30), ..Stand::new(Front::Menu, 16) };
        let broke = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| press(&s, &toggle(1))));
        assert!(broke.is_err() && s.held.borrow().is_empty() && s.title.borrow().as_str() == TITLE);
    }

    #[test]
    fn the_keys_that_are_down_are_known_to_the_watcher() {
        let mut bits = [0u64; 4];
        for c in [CTRL, 0x0C, 0x87, 0xBF] { bits[c as usize >> 6] |= 1 << (c & 63); }
        assert_eq!(codes_in(bits), [0x0C, CTRL, 0x87, 0xBF]);
        assert!(!guard(&["gachamod.exe".into(), "--after-restart=4".into()]));
    }
}
