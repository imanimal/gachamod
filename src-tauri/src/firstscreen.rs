//! What the main window shows from its first moment on, while WebView2 and the page load behind it: the opening's own first
//! frame, and over it gachamod's name, one tip and a turning ring. When the page is ready the words fade and the window
//! stands there just as the opening finds it.
//!
//! It is a window of its own inside the main window, over all of it, and WebView2's waits outside the visible part. `over_main` hooks the main window's
//! creation (WebviewWindowBuilder makes the window and its WebView2 in one go), so the window never shows without it.
//! The ring turns on a thread of its own: nothing the window's thread or the page does stops it. The page takes it away
//! once its opening can run (`first_screen_off`, src/splash/splash.ts).
//!
//! The pictures are made by the page for the next start, in the theme, language and scale on screen
//! (src/splash/nextStart.ts), and kept in `<data>/first.json`: nothing here knows a theme. Without them (the first start, the
//! first after an update from before this) the words are drawn here, in the colours of look.json. Windows only: on Linux
//! the page shows its own. Owner: SHELL area.

use gacha_paint::{SavedCloth, SavedLayer, SavedLit, SavedStream};
use serde::Deserialize;

const FILE: &str = "first.json";
/// Each opening's picture, `<opening>.json`, and in `next` which opening the next start plays and in what look. The page says that the moment
/// it changes, long before the new picture is painted: a game switched to and played at once closes the window first.
const EACH: &str = "first";
/// Where an opening's picture is kept. None for a name that is none.
fn file_of(data: &std::path::Path, opening: &str) -> Option<std::path::PathBuf> {
    let name = if opening.is_empty() { "none" } else { opening };
    name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-').then(|| data.join(EACH).join(format!("{name}.json")))
}
/// The picture for this start, and the look it has to have. From before there was one for each: `first.json`, whatever it shows.
#[cfg_attr(not(windows), allow(dead_code))]
fn picked(data: &std::path::Path) -> Option<(std::path::PathBuf, Option<String>)> {
    match std::fs::read_to_string(data.join(EACH).join("next")) {
        Ok(next) => { let (opening, look) = next.split_once('\n')?; Some((file_of(data, opening)?, Some(look.to_string()))) }
        Err(_) => Some((data.join(FILE), None)),
    }
}

/// The page's pictures for the next start. `png`: the window as the opening finds it. `parts`: what lies over it until then.
/// A file from before there were parts has the words in `png`, on nothing but `bg`.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Deserialize)]
struct Saved { #[serde(default)] look: Option<String>, bg: String, scale: f32, png: String, #[serde(default)] parts: Option<Vec<SavedPart>>, #[serde(default)] layers: Vec<SavedLayer>, #[serde(default)] cloths: Vec<SavedCloth>, #[serde(default)] streams: Vec<SavedStream>, ring: SavedRing, #[serde(default)] opening: Option<String>, #[serde(default)] art: Option<u32> }
impl Saved {
    /// An older gachamod made it, and that opening's picture has changed since (src/splash/art.json).
    #[cfg_attr(not(windows), allow(dead_code))]
    fn outdated(&self) -> bool {
        let now: std::collections::HashMap<String, u32> = serde_json::from_str(include_str!("../../src/splash/art.json")).unwrap_or_default();
        self.opening.as_ref().is_some_and(|o| now.get(o).copied() != self.art)
    }
}
/// A part of the window. With `n` over 1 it moves: `n` pictures of it, side by side and line by line in `png`, each up for
/// `ms`, and after the last one on from picture `from`. `holes`: it stands still and the scene shows through.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Deserialize)]
struct SavedPart { x: i32, y: i32, w: i32, h: i32, png: String, #[serde(default)] n: u32, #[serde(default)] ms: f32, #[serde(default)] from: u32, #[serde(default)] holes: bool }
/// Where the ring turns, in the picture's pixels: a circle, or a polygon of so many `sides` with a corner at the right. `rest`:
/// how strong the part is that isn't lit. `turn`: seconds for one turn. `still`: animations are off, so it only breathes.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Deserialize)]
struct SavedRing { x: f32, y: f32, r: f32, w: f32, color: String, #[serde(default)] still: bool, #[serde(default)] sides: u32, rest: Option<f32>, turn: Option<f32>, #[serde(default)] lit: Option<SavedLit> }

/// The most a first.json may weigh. Most are a few hundred KB; a painting that lives has 6 MB, and 14 on a screen at 300 %.
const MOST: usize = 20 << 20;

/// Which opening the next start plays, and in what look.
#[tauri::command]
pub async fn first_screen_next(st: tauri::State<'_, crate::state::AppState>, opening: Option<String>, look: String) -> gacha_core::Result<()> {
    let data = st.data_dir.clone();
    crate::state::blocking(move || {
        let opening = opening.unwrap_or_default();
        if file_of(&data, &opening).is_none() { return Err(gacha_core::Error::Invalid("Not an opening".into())); }
        std::fs::create_dir_all(data.join(EACH))?;
        gacha_core::xxmi::write_atomic(&data.join(EACH).join("next"), format!("{opening}\n{look}").as_bytes())
    }).await
}

/// Keep the page's pictures for the next start.
#[tauri::command]
pub async fn first_screen_save(st: tauri::State<'_, crate::state::AppState>, first: serde_json::Value) -> gacha_core::Result<()> {
    let data = st.data_dir.clone();
    crate::state::blocking(move || {
        let file = first["opening"].as_str().or(Some("")).and_then(|o| file_of(&data, o)).ok_or_else(|| gacha_core::Error::Invalid("Not an opening".into()))?;
        let text = serde_json::to_string(&first)?;
        if text.len() > MOST || serde_json::from_value::<Saved>(first).is_err() { return Err(gacha_core::Error::Invalid("Not a first screen".into())); }
        std::fs::create_dir_all(data.join(EACH))?;
        let _ = std::fs::remove_file(data.join(FILE));
        gacha_core::xxmi::write_atomic(&file, text.as_bytes())
    }).await
}

/// The page is ready to show: the first screen fades, and this answers once it's gone. True when there was one.
#[tauri::command]
pub async fn first_screen_off() -> bool {
    #[cfg(windows)]
    { tauri::async_runtime::spawn_blocking(win::off).await.unwrap_or(false) }
    #[cfg(not(windows))]
    { false }
}

/// Since when it has been in the window (ms since 1970), for what goes on moving in the opening. None: there is none.
#[tauri::command]
pub fn first_screen_since() -> Option<f64> {
    #[cfg(windows)]
    { win::since() }
    #[cfg(not(windows))]
    { None }
}

/// For the page's start (an initialization script): a first screen is over it.
pub const PAGE: &str = "window.__gmFirst = true;";

#[cfg(windows)]
pub use win::{away, over_main, thread};

#[cfg(windows)]
mod win {
    use super::{Saved, SavedCloth, SavedLayer, SavedLit, SavedPart, SavedStream};
    use gacha_paint::{over, smooth, times, Area, Layer, Lit, Living, Pic};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
    use std::time::{Duration, Instant};
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES};
    use windows::Win32::Graphics::Dwm::DwmFlush;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::*;

    // Every tip here also stands in src/splash/tips.ts; build.rs takes the translations from the page's catalogs.
    include!(concat!(env!("OUT_DIR"), "/first_tips.rs"));

    /// How long the words take to fade once the page is ready.
    const FADE: Duration = Duration::from_millis(110);
    /// A window that is just coming up is still finding its size; after this it has it.
    const SETTLED: Duration = Duration::from_millis(400);
    /// One turn of the ring, and one breath of a still one (kit.css .spin, ringBreathe).
    const TURN: f32 = 0.7;
    const BREATH: f32 = 1.8;
    /// How much of the ring is bright, and how bright the rest is.
    const ARC: f32 = 0.32;
    const REST: f32 = 0.26;
    /// How often a living picture is drawn anew, at the most, and how long it takes from rest to moving.
    const LIVELY: Duration = Duration::from_millis(33);
    const WAKING: Duration = Duration::from_millis(700);
    /// A page that never says it's ready (its code didn't load) shows itself after this long.
    const LONGEST: Duration = Duration::from_secs(45);

    const GONE: u32 = WM_APP + 71;
    const PING: u32 = WM_APP + 72;
    const RAISE: u32 = WM_APP + 73;
    const SUBCLASS: usize = 0x676d_6673;

    struct Ring { x: f32, y: f32, r: f32, w: f32, color: [f32; 3], still: bool, sides: u32, rest: f32, turn: f32 }
    /// A part of the scene at (x, y), `w` by `h`: one of the `n` pictures in `pic`. With `holes` it's a `Pic::soft`.
    #[derive(Clone)]
    struct Part { x: i32, y: i32, w: i32, h: i32, pic: Pic, n: u32, ms: f32, from: u32, holes: bool }
    /// What moves, read once the window shows.
    #[derive(Default)]
    struct Late { parts: Vec<SavedPart>, layers: Vec<SavedLayer>, lit: Option<SavedLit>, cloths: Vec<SavedCloth>, streams: Vec<SavedStream> }
    /// What stands in the middle of a window of colour `bg`: `base`, `w` by `h`, and until the end the parts, the ring and the layers over it.
    /// `scale`: the screen's that it is for by now, `made`: the one the page made it for. `stage`: the scene as it is by now, all but the ring and
    /// what goes round with it, where the picture lives. `came`: when the layers were there, which is after the window: they come up softly.
    struct Scene { bg: u32, w: i32, h: i32, scale: f32, made: f32, base: Option<Arc<Pic>>, stage: Option<Pic>, parts: Vec<Part>, layers: Vec<Layer>, lit: Option<Lit>, late: Late, ring: Ring, came: Option<Duration> }
    struct Cover {
        scene: Mutex<Scene>,
        hwnd: AtomicIsize,
        since: Instant,
        /// When the window came up: what moves starts then.
        shown: OnceLock<Instant>,
        leaving: AtomicBool,
        /// Since when it fades.
        fading: OnceLock<Instant>,
        /// The stage has changed since it was last on the window.
        fresh: AtomicBool,
        gone: (Mutex<bool>, Condvar),
        /// Asked of the window's thread and not answered yet (ms since `since`, 0 for nothing).
        asked: AtomicU64,
    }

    static UP: Mutex<Option<Arc<Cover>>> = Mutex::new(None);
    /// The window's own thread.
    static MAIN: AtomicU32 = AtomicU32::new(0);
    /// The longest the window's thread left a message lying while the first screen showed (ms).
    static AWAY: AtomicU64 = AtomicU64::new(0);
    pub fn away() -> u64 { AWAY.load(Ordering::Relaxed) }

    /// This thread makes and serves the window (once, at the start).
    pub fn thread() { MAIN.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed); }

    fn up() -> Option<Arc<Cover>> { UP.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    fn set_up(c: Option<Arc<Cover>>) { *UP.lock().unwrap_or_else(|e| e.into_inner()) = c; }

    // ── over the main window ──

    /// Watches the window's thread for the main window until dropped.
    pub struct Watch(HHOOK);
    impl Drop for Watch { fn drop(&mut self) { unsafe { let _ = UnhookWindowsHookEx(self.0); } } }

    /// The main window that is built while the answer lives shows the first screen from its first moment. `data`: the
    /// app's data folder. `lang`: the Language setting.
    pub fn over_main(data: &Path, lang: Option<&str>) -> Option<Watch> {
        let thread = MAIN.load(Ordering::Relaxed);
        if thread == 0 { return None; }
        let scene = Scene::saved(data).unwrap_or_else(|| Scene::words(data, lang));
        set_up(Some(Arc::new(Cover {
            scene: Mutex::new(scene), hwnd: AtomicIsize::new(0), since: Instant::now(), shown: OnceLock::new(), leaving: AtomicBool::new(false), fading: OnceLock::new(), fresh: AtomicBool::new(false),
            gone: (Mutex::new(false), Condvar::new()), asked: AtomicU64::new(0),
        })));
        // SAFETY: a hook on this process's own window thread, taken away when `Watch` drops
        match unsafe { SetWindowsHookExW(WH_CBT, Some(made), None, thread) } {
            Ok(h) => Some(Watch(h)),
            Err(e) => { gacha_core::logs::warn(format!("The first screen couldn't be shown: {e}")); set_up(None); None }
        }
    }

    unsafe extern "system" fn made(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if code == HCBT_CREATEWND as i32 {
            let h = HWND(wp.0 as *mut _);
            let mut name = [0u16; 64];
            let n = GetClassNameW(h, &mut name).max(0) as usize;
            if String::from_utf16_lossy(&name[..n]) == "Tauri Window" { let _ = SetWindowSubclass(h, Some(main_proc), SUBCLASS, 0); }
        }
        CallNextHookEx(None, code, wp, lp)
    }

    /// The main window's messages, ahead of tao's.
    unsafe extern "system" fn main_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
        match msg {
            WM_SHOWWINDOW if wp.0 != 0 => { if let Some(c) = up() { make(h, &c); } }
            WM_WINDOWPOSCHANGED => {
                let shown = (*(lp.0 as *const WINDOWPOS)).flags.contains(SWP_SHOWWINDOW);
                let r = DefSubclassProc(h, msg, wp, lp);
                if let Some(cover) = up().map(|c| c.hwnd()).filter(|c| !c.is_invalid()) {
                    fit(h, cover);
                    // drawn before Windows shows the window's first frame
                    if shown { let _ = RedrawWindow(Some(cover), None, None, RDW_INVALIDATE | RDW_UPDATENOW); }
                }
                return r;
            }
            // WebView2's window comes in on top
            WM_PARENTNOTIFY if wp.0 as u32 & 0xffff == WM_CREATE => { let _ = PostMessageW(Some(h), RAISE, WPARAM(0), LPARAM(0)); }
            RAISE => { if let Some(c) = up() { fit(h, c.hwnd()); } return LRESULT(0); }
            WM_ERASEBKGND => if let Some(c) = up() {
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let bg = c.scene().bg;
                fill(HDC(wp.0 as *mut _), &r, bg);
                return LRESULT(1);
            },
            WM_NCDESTROY => { let _ = RemoveWindowSubclass(h, Some(main_proc), SUBCLASS); }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }

    /// Over the whole window, on top of everything in it. WebView2 draws in a layer of its own, which can show over a
    /// window that is on top of it, so until the page is ready its window stands just below the visible part: the page
    /// draws there as it always does.
    unsafe fn fit(main: HWND, cover: HWND) {
        if cover.is_invalid() { return; }
        let mut r = RECT::default();
        if GetClientRect(main, &mut r).is_err() { return; }
        let _ = SetWindowPos(cover, Some(HWND_TOP), 0, 0, r.right, r.bottom, SWP_NOACTIVATE);
        put_web(main, r.bottom);
    }
    /// WebView2's window (wry's), `y` below the top of the main window.
    unsafe fn put_web(main: HWND, y: i32) {
        if let Ok(web) = FindWindowExW(Some(main), None, w!("WRY_WEBVIEW"), None) { let _ = SetWindowPos(web, None, 0, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
    }

    unsafe fn make(main: HWND, c: &Arc<Cover>) {
        if !c.hwnd().is_invalid() || c.leaving.load(Ordering::SeqCst) { return; }
        static CLASS: OnceLock<u16> = OnceLock::new();
        let inst: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        CLASS.get_or_init(|| RegisterClassExW(&WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS, lpfnWndProc: Some(cover_proc), hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: w!("gachamod first screen"), ..Default::default()
        }));
        c.scene().fit_scale(GetDpiForWindow(main) as f32 / 96.0);
        let mut r = RECT::default();
        let _ = GetClientRect(main, &mut r);
        let made = CreateWindowExW(WS_EX_NOPARENTNOTIFY, w!("gachamod first screen"), PCWSTR::null(), WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0, 0, r.right, r.bottom, Some(main), None, Some(inst), None);
        let Ok(h) = made else { return };
        c.hwnd.store(h.0 as isize, Ordering::SeqCst);
        let _ = c.shown.set(Instant::now());
        crate::start::mark("window");
        let c = c.clone();
        let _ = std::thread::Builder::new().name("first screen".into()).spawn(move || c.turn());
    }

    unsafe extern "system" fn cover_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                if let Some(c) = up() { let r = ps.rcPaint; c.draw(h, dc, c.age(), 1.0, (r.left, r.top, r.right, r.bottom)); }
                let _ = EndPaint(h, &ps);
                return LRESULT(0);
            }
            // the window moves and maximizes by it, as by the title bar that isn't there yet
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if let Ok(main) = GetParent(h) {
                    let mut p = POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 };
                    let _ = ClientToScreen(h, &mut p);
                    let _ = ReleaseCapture();
                    let at = LPARAM((((p.y as u16 as u32) << 16) | p.x as u16 as u32) as isize);
                    let _ = PostMessageW(Some(main), if msg == WM_LBUTTONDOWN { WM_NCLBUTTONDOWN } else { WM_NCLBUTTONDBLCLK }, WPARAM(HTCAPTION as usize), at);
                }
                return LRESULT(0);
            }
            PING => { if let Some(c) = up() { c.answered(); } return LRESULT(0); }
            GONE => {
                if let Ok(main) = GetParent(h) { put_web(main, 0); }
                let _ = DestroyWindow(h);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, msg, wp, lp)
    }

    pub fn since() -> Option<f64> {
        let (age, now) = (up()?.shown.get()?.elapsed(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?);
        Some((now - age).as_secs_f64() * 1000.0)
    }

    /// Fade it and take it away. True when there was one on screen.
    pub fn off() -> bool {
        let Some(c) = up() else { return false };
        c.leaving.store(true, Ordering::SeqCst);
        // the window was never shown (a quickstart)
        if c.hwnd().is_invalid() { set_up(None); return false; }
        let gone = c.gone.0.lock().unwrap_or_else(|e| e.into_inner());
        let _ = c.gone.1.wait_timeout_while(gone, Duration::from_secs(2), |g| !*g);
        true
    }

    impl Cover {
        fn hwnd(&self) -> HWND { HWND(self.hwnd.load(Ordering::SeqCst) as *mut _) }
        fn scene(&self) -> MutexGuard<'_, Scene> { self.scene.lock().unwrap_or_else(|e| e.into_inner()) }
        /// How long the window has been up.
        fn age(&self) -> Duration { self.shown.get().map_or(Duration::ZERO, |t| t.elapsed()) }

        fn answered(&self) {
            let asked = self.asked.swap(0, Ordering::Relaxed);
            if asked > 0 { AWAY.fetch_max((self.since.elapsed().as_millis() as u64).saturating_sub(asked), Ordering::Relaxed); }
        }

        /// The thread that turns the ring and moves what moves, fades the words once the page is ready, and has the window
        /// taken away.
        fn turn(self: Arc<Self>) {
            let h = self.hwnd();
            let (late, grown) = { let mut s = self.scene(); (std::mem::take(&mut s.late), s.scale / s.made) };
            let parts: Vec<Part> = late.parts.into_iter().filter_map(|p| Part::read(p, grown)).collect();
            // those that go along with the painting come with it
            let (along, layers): (Vec<Layer>, _) = late.layers.into_iter().filter_map(|l| Layer::read(l, grown, unpack)).partition(|l| l.on.is_some());
            let lit = late.lit.and_then(|l| { let (x, y) = { let s = self.scene(); (s.ring.x, s.ring.y) }; Lit::read(l, x, y, grown, unpack) });
            { let mut s = self.scene(); s.parts.extend(parts); s.layers = layers; s.lit = lit; s.came = Some(self.age()); }
            if !late.cloths.is_empty() {
                let c = self.clone();
                let _ = std::thread::Builder::new().name("first screen's painting".into()).spawn(move || c.live(late.cloths, late.streams, along, grown));
            }
            let mut pinged = Instant::now();
            // when it was last drawn, and whether the window has been looked at since it has its size
            let (mut before, mut settled) = (None, false);
            loop {
                let frame = Instant::now();
                // the window's thread answers this when it's free: the start's line in the log says how long it wasn't
                if self.asked.load(Ordering::Relaxed) == 0 && pinged.elapsed() > Duration::from_millis(60) {
                    pinged = Instant::now();
                    self.asked.store((self.since.elapsed().as_millis() as u64).max(1), Ordering::Relaxed);
                    unsafe { let _ = PostMessageW(Some(h), PING, WPARAM(0), LPARAM(0)); }
                }
                if self.leaving.load(Ordering::SeqCst) || self.since.elapsed() > LONGEST { let _ = self.fading.set(Instant::now()); }
                let shown = self.left();
                let age = self.age();
                // the last picture is the still one, whatever the stage has come to by now
                if shown <= 0.0 { self.scene().stage = None; }
                let fresh = self.fresh.swap(false, Ordering::SeqCst) || shown <= 0.0;
                let (mut areas, mut round) = (Vec::new(), Vec::new());
                if fresh { let (ring, rest) = self.scene().pieces(size_of(h), before, age); areas.push(ring); round.extend(rest); }
                else { areas = self.scene().changed(size_of(h), before, age, shown < 1.0); }
                if !settled && age > SETTLED {
                    settled = true;
                    let (size, s) = (size_of(h), self.scene());
                    if s.base.is_some() && (size.0 > s.w + 2 || size.1 > s.h + 2) { areas = vec![(0, 0, size.0, size.1)]; }
                }
                before = Some(age);
                // SAFETY: GDI may draw on a window of another thread; one that is gone gives no device context
                unsafe {
                    let dc = GetDC(Some(h));
                    if !dc.is_invalid() {
                        for a in round { if !self.bare(h, dc, a) { self.draw(h, dc, age, shown, a); } }
                        for a in areas { self.draw(h, dc, age, shown, a); }
                        ReleaseDC(Some(h), dc);
                    }
                    // with the screen, or by the clock where Windows doesn't wait (a window nobody can see)
                    let took = frame.elapsed();
                    if DwmFlush().is_err() || frame.elapsed() < Duration::from_millis(4) { std::thread::sleep(Duration::from_millis(15)); }
                    // a slower PC gets fewer pictures of what moves everywhere, since the page is loading beside it
                    if took > Duration::from_millis(10) && shown >= 1.0 { std::thread::sleep((took * 2).saturating_sub(frame.elapsed())); }
                }
                // the words are gone: the window looks as the page under it does
                if shown <= 0.0 { break; }
            }
            set_up(None);
            unsafe { if PostMessageW(Some(h), GONE, WPARAM(0), LPARAM(0)).is_ok() {
                let t = Instant::now();
                while IsWindow(Some(h)).as_bool() && t.elapsed() < Duration::from_secs(1) { std::thread::sleep(Duration::from_millis(2)); }
            } }
            *self.gone.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
            self.gone.1.notify_all();
        }

        /// How much of the first screen is left once it fades, from 1 to 0.
        fn left(&self) -> f32 { self.fading.get().map_or(1.0, |f| (1.0 - f.elapsed().as_secs_f32() / FADE.as_secs_f32()).max(0.0)) }

        /// The thread that keeps the picture alive: it draws the stage anew as often as this PC can do it at its leisure.
        fn live(&self, cloths: Vec<SavedCloth>, streams: Vec<SavedStream>, along: Vec<Layer>, grown: f32) {
            let Some((still, words, mut layers)) = ({ let s = self.scene(); s.base.clone().map(|b| (b, s.parts.iter().filter(|p| p.holes).map(|p| (p.x, p.y, p.pic.clone())).collect(), s.layers.iter().filter(|l| l.stays() && !l.stands).cloned().collect::<Vec<_>>())) }) else { return };
            let mut back = still.as_ref().clone();
            layers.extend(along);
            let Some(living) = Living::read(cloths, streams, grown, still, words, layers, unpack) else { return };
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 3).clamp(1, 6);
            let (began, mut next, mut every) = (self.age(), Instant::now(), LIVELY);
            while self.left() > 0.0 {
                let (frame, age) = (Instant::now(), self.age());
                let (since, left) = (age.saturating_sub(began), self.left());
                // it comes to rest a little before the rest of it is gone
                let ease = smooth(since.as_secs_f32() / WAKING.as_secs_f32()) * smooth(left * 1.25 - 0.25);
                living.draw(&mut back.px, (age, since), ease, (left * 256.0) as u32, threads);
                {
                    let mut s = self.scene();
                    if self.left() <= 0.0 { break; }
                    match &mut s.stage { Some(now) => std::mem::swap(now, &mut back), None => { s.stage = Some(back.clone()); s.layers.retain(|l| l.stands || !l.stays()); } }
                }
                self.fresh.store(true, Ordering::SeqCst);
                // a slower PC gets fewer pictures, not a full processor
                every = (every * 3 + LIVELY.max(frame.elapsed() * 2)) / 4;
                next = (next + every).max(Instant::now());
                if left >= 1.0 { std::thread::sleep(next - Instant::now()); }
            }
        }

        /// An area of a living picture that nothing else lies on, straight from the stage. False where it has to be put together.
        unsafe fn bare(&self, h: HWND, dc: HDC, (x0, y0, x1, y1): Area) -> bool {
            let s = self.scene();
            let Some(p) = s.stage.as_ref().or(s.base.as_deref()).filter(|p| size_of(h) == (p.w, p.h)) else { return false };
            if x1 > x0 && y1 > y0 { SetDIBitsToDevice(dc, x0, y0, (x1 - x0) as u32, (y1 - y0) as u32, x0, 0, 0, (y1 - y0) as u32, p.px[(y0 * p.w) as usize * 4..].as_ptr().cast(), &header(p.w, y1 - y0), DIB_RGB_COLORS); }
            true
        }

        /// An area of the window as it is `age` after it came up, with the words `shown` of the way (1 whole, 0 gone).
        unsafe fn draw(&self, h: HWND, dc: HDC, age: Duration, shown: f32, (x0, y0, x1, y1): Area) {
            let size = size_of(h);
            let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(size.0), y1.min(size.1));
            let (w, hh) = (x1 - x0, y1 - y0);
            if w <= 0 || hh <= 0 { return; }
            for (y0, y1, px) in self.scene().bands(age, shown, size, (x0, y0, x1, y1)) {
                SetDIBitsToDevice(dc, x0, y0, w as u32, (y1 - y0) as u32, 0, 0, 0, (y1 - y0) as u32, px.as_ptr().cast(), &header(w, y1 - y0), DIB_RGB_COLORS);
            }
        }
    }

    /// How wide and high the inside of a window is.
    fn size_of(h: HWND) -> (i32, i32) {
        let mut r = RECT::default();
        // SAFETY: a plain read into a local; a window that is gone leaves it empty
        let _ = unsafe { GetClientRect(h, &mut r) };
        (r.right, r.bottom)
    }

    unsafe fn fill(dc: HDC, r: &RECT, rgb: u32) {
        let b = CreateSolidBrush(colorref(rgb));
        FillRect(dc, r, b);
        let _ = DeleteObject(b.into());
    }
    /// 0x00RRGGBB as Windows writes it, 0x00BBGGRR.
    fn colorref(rgb: u32) -> COLORREF { COLORREF((rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16 & 0xff) }
    /// What Windows has to know about a `Pic`.
    fn header(w: i32, h: i32) -> BITMAPINFO {
        BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() }
    }

    // ── the picture ──

    fn hex(s: &str) -> Option<u32> { let s = s.strip_prefix('#')?; if s.len() == 6 { u32::from_str_radix(s, 16).ok() } else { None } }
    /// A colour as the pictures have it, blue first, and back.
    fn parts(c: u32) -> [f32; 3] { [(c & 255) as f32, (c >> 8 & 255) as f32, (c >> 16 & 255) as f32] }
    fn joined(c: [f32; 3]) -> u32 { c.iter().rev().fold(0, |n, v| n << 8 | (v.round().clamp(0.0, 255.0) as u32)) }
    fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
    /// A colour over a pixel, `k` of the way.
    fn put(px: &mut [u8], c: [f32; 3], k: f32) { for i in 0..3 { px[i] = (px[i] as f32 + (c[i] - px[i] as f32) * k + 0.5) as u8; } }

    fn unpack(png: &str) -> Option<Pic> {
        use base64::Engine;
        let png = base64::engine::general_purpose::STANDARD.decode(png).ok()?;
        let img = tauri::image::Image::from_bytes(&png).ok()?;
        let (w, h) = (img.width() as i32, img.height() as i32);
        if w < 1 || h < 1 || w as i64 * h as i64 > 60_000_000 { return None; }
        Some(Pic::of(w, h, img.rgba()))
    }

    /// What `paint` draws on an empty picture.
    fn painted(w: i32, h: i32, paint: impl FnOnce(HDC)) -> Option<Pic> {
        // SAFETY: the bits are Windows' own until the picture is deleted, and copied before that
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let pic = CreateDIBSection(Some(dc), &header(w, h), DIB_RGB_COLORS, &mut bits, None, 0).ok().map(|bmp| {
                let old = SelectObject(dc, bmp.into());
                paint(dc);
                let _ = GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4).to_vec();
                SelectObject(dc, old);
                let _ = DeleteObject(bmp.into());
                Pic { w, h, px }
            });
            let _ = DeleteDC(dc);
            pic
        }
    }

    /// The same picture in another size.
    fn sized(p: Pic, w: i32, h: i32) -> Option<Pic> {
        if (w, h) == (p.w, p.h) { return Some(p); }
        // SAFETY: `px` is as long as its header says
        painted(w, h, |dc| unsafe {
            SetStretchBltMode(dc, HALFTONE);
            let _ = SetBrushOrgEx(dc, 0, 0, None);
            StretchDIBits(dc, 0, 0, w, h, 0, 0, p.w, p.h, Some(p.px.as_ptr().cast()), &header(p.w, p.h), DIB_RGB_COLORS, SRCCOPY);
        })
    }

    impl Part {
        /// `k`: how much bigger the scene is by now than the page made it.
        fn read(p: SavedPart, k: f32) -> Option<Part> {
            if p.holes {
                let (w, h) = (times(p.w, k).max(1), times(p.h, k).max(1));
                return Some(Part { x: times(p.x, k), y: times(p.y, k), w, h, pic: unpack(&p.png)?.soft(w, h)?, n: 1, ms: 0.0, from: 0, holes: true });
            }
            let (pic, n) = (unpack(&p.png)?, p.n.max(1));
            if p.w < 1 || p.h < 1 { return None; }
            let (across, down) = (pic.w / p.w, pic.h / p.h);
            if ((across * down) as u32) < n || (n > 1 && (!(p.ms >= 1.0) || p.from >= n)) { return None; }
            let (w, h) = (times(p.w, k).max(1), times(p.h, k).max(1));
            Some(Part { x: times(p.x, k), y: times(p.y, k), w, h, pic: sized(pic, across * w, down * h)?, n, ms: p.ms, from: p.from, holes: false })
        }

        /// Which of its pictures is up.
        fn up_at(&self, age: Duration) -> u32 {
            if self.n < 2 { return 0; }
            let k = (age.as_secs_f32() * 1000.0 / self.ms) as u32;
            if k < self.n { k } else { self.from + (k - self.from) % (self.n - self.from) }
        }
    }

    impl Scene {
        /// The page's pictures from the last start.
        fn saved(data: &Path) -> Option<Scene> {
            let (file, look) = super::picked(data)?;
            let s: Saved = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
            if !(0.4..=8.0).contains(&s.scale) || s.outdated() || look.is_some_and(|l| s.look.as_deref() != Some(l.as_str())) { return None; }
            let pic = unpack(&s.png)?;
            let (w, h) = (pic.w, pic.h);
            let g = s.ring;
            let ring = Ring { x: g.x, y: g.y, r: g.r, w: g.w, color: parts(hex(&g.color)?), still: g.still, sides: g.sides, rest: g.rest.unwrap_or(REST), turn: g.turn.unwrap_or(TURN).max(0.1) };
            let mut scene = Scene { bg: hex(&s.bg)?, w, h, scale: s.scale, made: s.scale, base: None, stage: None, parts: Vec::new(), layers: Vec::new(), lit: None, late: Late { layers: s.layers, lit: g.lit, cloths: s.cloths, streams: s.streams, ..Default::default() }, ring, came: None };
            match s.parts {
                None => scene.parts.push(Part { x: 0, y: 0, w, h, pic, n: 1, ms: 0.0, from: 0, holes: false }),
                Some(all) => {
                    let (now, late): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| p.n < 2);
                    scene.base = Some(Arc::new(pic));
                    scene.parts = now.into_iter().filter_map(|p| Part::read(p, 1.0)).collect();
                    scene.late.parts = late;
                }
            }
            Some(scene)
        }

        /// Drawn for another scale (another screen, or Windows' setting changed): made the right size.
        fn fit_scale(&mut self, scale: f32) {
            let k = scale / self.scale;
            if (k - 1.0).abs() < 0.02 { return; }
            (self.w, self.h) = (times(self.w, k).max(1), times(self.h, k).max(1));
            self.base = self.base.take().and_then(|b| sized(b.as_ref().clone(), self.w, self.h)).map(Arc::new);
            self.parts = std::mem::take(&mut self.parts).into_iter().filter_map(|p| {
                let (across, down, w, h) = (p.pic.w / p.w, p.pic.h / p.h, times(p.w, k).max(1), times(p.h, k).max(1));
                Some(Part { x: times(p.x, k), y: times(p.y, k), w, h, pic: if p.holes { p.pic.fitted(w, h)? } else { sized(p.pic, across * w, down * h)? }, ..p })
            }).collect();
            for v in [&mut self.ring.x, &mut self.ring.y, &mut self.ring.r, &mut self.ring.w] { *v *= k; }
            self.scale = scale;
        }

        /// How far the layers have come up `age` after the window did.
        fn risen(&self, age: Duration) -> f32 { self.came.map_or(1.0, |c| smooth(age.saturating_sub(c).as_secs_f32() / 0.35)) }

        /// Where the scene's left top corner is in a window of `size`.
        fn corner(&self, size: (i32, i32)) -> (i32, i32) { ((size.0 - self.w) / 2, (size.1 - self.h) / 2) }

        /// The part of a window of `size` that the ring turns in.
        fn round(&self, size: (i32, i32)) -> Area {
            let ((x, y), g) = (self.corner(size), &self.ring);
            let (cx, cy, reach) = (x as f32 + g.x, y as f32 + g.y, g.r + g.w + 1.0);
            ((cx - reach) as i32, (cy - reach) as i32, (cx + reach) as i32 + 1, (cy + reach) as i32 + 1)
        }

        /// What looks different `age` after the window came up than it did at `before` (None: it hasn't been drawn). `all`: everything
        /// over the base, while it fades.
        fn changed(&self, size: (i32, i32), before: Option<Duration>, age: Duration, all: bool) -> Vec<Area> {
            let (x, y) = self.corner(size);
            let mut out: Vec<Area> = self.parts.iter().filter(|p| (all && !(p.holes && self.stage.is_some())) || (p.n > 1 && before.is_none_or(|b| p.up_at(b) != p.up_at(age))))
                .map(|p| (x + p.x, y + p.y, x + p.x + p.w, y + p.y + p.h)).collect();
            if self.ring.w > 0.0 { out.push(self.round(size)); }
            let was = before.unwrap_or(age);
            let mut over: Vec<Area> = self.layers.iter().filter(|l| all || before.is_none() || self.risen(was) < 1.0 || (l.moves() && l.calm(was) != l.calm(age))).flat_map(|l| {
                let (a, b) = (l.area(was), l.area(age));
                if a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3 { vec![(a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))] } else { vec![a, b] }
            }).collect();
            if let Some(l) = &self.lit { over.extend(l.changed(if all { -1.0 } else { was.as_secs_f32() / self.ring.turn }, age.as_secs_f32() / self.ring.turn)); }
            // each of them is drawn with all that lies on it, so one within another comes with that one
            for a in over {
                let a = (x + a.0, y + a.1, x + a.2, y + a.3);
                let within = |a: &Area, b: &Area| a.0 >= b.0 && a.1 >= b.1 && a.2 <= b.2 && a.3 <= b.3;
                if !out.iter().any(|b| within(&a, b)) { out.retain(|b| !within(b, &a)); out.push(a); }
            }
            out
        }

        /// The part of the window that the light and what goes round with it are in, and the parts round that.
        fn pieces(&self, size: (i32, i32), before: Option<Duration>, age: Duration) -> (Area, [Area; 4]) {
            let (x, y) = self.corner(size);
            let ring = self.lit.iter().flat_map(|l| l.pieces.iter().map(|p| p.area)).chain(self.layers.iter().flat_map(|l| [l.area(before.unwrap_or(age)), l.area(age)]))
                .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
            let r = ring.unwrap_or_default();
            let r = ((r.0 + x).max(0), (r.1 + y).max(0), (r.2 + x).min(size.0), (r.3 + y).min(size.1));
            (r, [(0, 0, size.0, r.1), (0, r.1, r.0, r.3), (r.2, r.1, size.0, r.3), (0, r.3, size.0, size.1)])
        }

        /// `look` for a large area by a few threads, each a band of it from one line to another.
        fn bands(&self, age: Duration, shown: f32, size: (i32, i32), (x0, y0, x1, y1): Area) -> Vec<(i32, i32, Vec<u8>)> {
            let n = if (x1 - x0) as i64 * ((y1 - y0) as i64) < 300_000 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get() as i32 / 3).clamp(1, 4) };
            let at = |i: i32| y0 + (y1 - y0) * i / n;
            std::thread::scope(|s| {
                let all: Vec<_> = (1..n).map(|i| s.spawn(move || (at(i), at(i + 1), self.look(age, shown, size, (x0, at(i), x1, at(i + 1)))))).collect();
                let first = (at(0), at(1), self.look(age, shown, size, (x0, at(0), x1, at(1))));
                std::iter::once(first).chain(all.into_iter().filter_map(|t| t.join().ok())).collect()
            })
        }

        /// The pixels of an area of a window of `size`, `age` after it came up. `shown`: how much is left of what lies over
        /// the base.
        fn look(&self, age: Duration, shown: f32, size: (i32, i32), area: Area) -> Vec<u8> {
            let (x0, y0, x1, y1) = area;
            let back = parts(self.bg);
            let row = [back[0] as u8, back[1] as u8, back[2] as u8, 0].repeat((x1 - x0) as usize);
            let mut out = row.repeat((y1 - y0) as usize);
            let (x, y) = self.corner(size);
            // the picture that starts at `from` in `pic`, over `w` by `h` at (x, y)
            let lay = |out: &mut [u8], pic: &Pic, from: (i32, i32), x: i32, y: i32, w: i32, h: i32| {
                let (l, r) = (x.max(x0), (x + w).min(x1));
                if l >= r { return; }
                let n = (r - l) as usize * 4;
                for line in y.max(y0)..(y + h).min(y1) {
                    let to = ((line - y0) as usize * (x1 - x0) as usize + (l - x0) as usize) * 4;
                    let at = ((line - y + from.1) as usize * pic.w as usize + (l - x + from.0) as usize) * 4;
                    out[to..to + n].copy_from_slice(&pic.px[at..at + n]);
                }
            };
            // (what a part covers all of needs nothing under it)
            let hidden = shown >= 1.0 && self.parts.iter().any(|p| !p.holes && x0 >= x + p.x && y0 >= y + p.y && x1 <= x + p.x + p.w && y1 <= y + p.y + p.h);
            if let Some(b) = self.stage.as_ref().or(self.base.as_deref()).filter(|_| !hidden) { lay(&mut out, b, (0, 0), x, y, self.w, self.h); }
            // in a bigger window than it was made for its edges run out into the colour around it
            let soft = 56.0 * self.scale;
            let deep = x0 >= x + soft as i32 && y0 >= y + soft as i32 && x1 <= x + self.w - soft as i32 && y1 <= y + self.h - soft as i32;
            if self.base.is_some() && !deep && age > SETTLED && (size.0 > self.w + 2 || size.1 > self.h + 2) {
                for (i, px) in out.chunks_exact_mut(4).enumerate() {
                    let (px_x, px_y) = (x0 + i as i32 % (x1 - x0) - x, y0 + i as i32 / (x1 - x0) - y);
                    let edge = px_x.min(px_y).min(self.w - 1 - px_x).min(self.h - 1 - px_y) as f32 / soft;
                    if (0.0..1.0).contains(&edge) { put(px, back, 1.0 - edge); }
                }
            }
            // what stands in the scene moves under the words, and stays when they go
            let (here, rise) = ((x0 - x, y0 - y, x1 - x, y1 - y), self.risen(age));
            for l in self.layers.iter().filter(|l| l.stands) { l.draw(&mut out, l.calm(age), rise, (0.0, 0.0), here); }
            // (a stage has faded already as far as it has to)
            let (left, strong) = if self.stage.is_some() { (None, shown) } else { ((shown < 1.0).then(|| out.clone()), 1.0) };
            for p in &self.parts {
                if p.holes { if self.stage.is_none() { over(&mut out, &p.pic, (p.x, p.y), here); } continue; }
                let (k, across) = (p.up_at(age) as i32, p.pic.w / p.w);
                lay(&mut out, &p.pic, ((k % across) * p.w, (k / across) * p.h), x + p.x, y + p.y, p.w, p.h);
            }
            self.draw_ring(&mut out, age, size, area);
            if let Some(l) = &self.lit { l.draw(&mut out, age.as_secs_f32() / self.ring.turn, (strong * 256.0) as u32, here); }
            for l in self.layers.iter().filter(|l| !l.stands) { l.draw(&mut out, l.calm(age), strong * rise, (0.0, 0.0), here); }
            // all that lies over the base fades as one: what looks the same under it doesn't change
            if let Some(left) = left {
                for (d, b) in out.iter_mut().zip(&left) { if d != b { *d = (*b as f32 + (*d as f32 - *b as f32) * shown + 0.5) as u8; } }
            }
            out
        }

        fn draw_ring(&self, out: &mut [u8], age: Duration, size: (i32, i32), (x0, y0, x1, y1): Area) {
            use std::f32::consts::TAU;
            let (g, (x, y)) = (&self.ring, self.corner(size));
            if g.w <= 0.0 { return; }
            let (cx, cy, t) = (x as f32 + g.x, y as f32 + g.y, age.as_secs_f32());
            let turned = if g.still { 0.0 } else { (t / g.turn).fract() };
            let breath = 0.62 + 0.38 * (t / BREATH * TAU).cos();
            // half of what a polygon's side takes of the round, and how near the middle its line comes
            let half = if g.sides > 2 { TAU / g.sides as f32 / 2.0 } else { 0.0 };
            let near = g.r * half.cos();
            let (l, top, r, bottom) = self.round(size);
            for py in top.max(y0)..bottom.min(y1) {
                for px in l.max(x0)..r.min(x1) {
                    let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                    let far = (dx * dx + dy * dy).sqrt();
                    if far < near - g.w || far > g.r + g.w { continue; }
                    let off = if half > 0.0 { far * (dy.atan2(dx).rem_euclid(2.0 * half) - half).cos() - near } else { far - g.r };
                    let edge = (g.w / 2.0 + 0.5 - off.abs()).clamp(0.0, 1.0);
                    if edge <= 0.0 { continue; }
                    let at = (dx.atan2(-dy) / TAU - turned).rem_euclid(1.0);
                    // a pixel's width of blend at each end of the bright part
                    let one = 1.0 / (TAU * g.r);
                    let lit = ((ARC - at) / one + 0.5).clamp(0.0, 1.0) * (at / one + 0.5).clamp(0.0, 1.0);
                    let i = ((py - y0) as usize * (x1 - x0) as usize + (px - x0) as usize) * 4;
                    put(&mut out[i..i + 4], g.color, edge * if g.still { breath } else { g.rest + (1.0 - g.rest) * lit });
                }
            }
        }

        /// The words drawn with Windows' own font, in the look the app had last (look.json), or the one of the game picked
        /// in setup.
        fn words(data: &Path, lang: Option<&str>) -> Scene {
            let read = |f: &str| std::fs::read_to_string(data.join(f)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()).unwrap_or_default();
            let look = read("look.json");
            let game = read("setup-game.json")["games"][0].as_str().map(String::from);
            let theme = look["theme"].as_str().map(String::from).or(game).unwrap_or_default();
            // the scheme the app had last. When it follows Windows, that can be from before Windows changed
            // as it was picked, else as Windows is: also on the very first start, when nothing is kept yet
            let light = match look["scheme"].as_str().filter(|_| look["choice"].as_str() != Some("system")) { Some(s) => s == "light", None => gacha_core::devtools::windows_is_light() };
            // the colours index.html gives each opening
            let (bg, ink) = match (theme.as_str(), light) {
                ("zzz", _) | ("dot", false) => (0x000000, 0xf2f2f2),
                ("gi", _) => (0x0d1328, 0xece5d8),
                ("hsr", _) => (0x090b18, 0xe6e9f6),
                ("ww", _) => (0x080b13, 0xeceef2),
                ("ef", _) => (0x1b1b1b, 0xebeae6),
                ("pp", _) => (0x1b2554, 0xf6f0d8),
                ("hi3", _) => (0x13152a, 0xf1f1f4),
                ("sp", _) => (0x03031c, 0xf1eae8),
                ("nte", _) => (0x000000, 0xf7f7f9),
                ("dot", true) => (0xffffff, 0x000000),
                (_, true) => (0xfbfbfb, 0x18181b),
                _ => (0x101012, 0xf2f2f3),
            };
            let still = look["motion"].as_str() == Some("reduced");
            let tips = TIPS.iter().find(|(l, _)| *l == language(lang)).or(TIPS.first()).map_or(&[][..], |(_, t)| t);
            let pick = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as usize);
            let tip = tips.get(pick % tips.len().max(1)).copied().unwrap_or_default().replace(['[', ']'], "");
            // drawn at one and a half times the size, the commonest, and fitted to the window's scale
            drawn(bg, ink, &tip, still, 1.5)
        }
    }

    /// The language the page will use (src/lib/i18n systemLang): the setting, else Windows'.
    fn language(setting: Option<&str>) -> &'static str {
        let windows = || unsafe {
            let mut b = [0u16; 85];
            let n = LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut b), LOCALE_ALLOW_NEUTRAL_NAMES).max(1) as usize;
            String::from_utf16_lossy(&b[..n - 1])
        };
        let l = setting.filter(|l| *l != "auto" && !l.is_empty()).map(String::from).unwrap_or_else(windows).to_lowercase();
        match l.as_str() {
            l if l == "zh" || ["zh-cn", "zh-sg", "zh-hans"].iter().any(|p| l.starts_with(p)) => "zh-CN",
            l if l.starts_with("zh") => "zh-TW",
            l if l.starts_with("ja") => "ja",
            l if l.starts_with("ko") => "ko",
            l if l.starts_with("es") => "es",
            l if l.starts_with("pt") => "pt-BR",
            l if l.starts_with("ru") => "ru",
            _ => "en",
        }
    }

    fn drawn(bg: u32, ink: u32, tip: &str, still: bool, scale: f32) -> Scene {
        let s = |v: f32| (v * scale).round() as i32;
        let (w, h) = (s(560.0), s(220.0));
        let ring = Ring { x: w as f32 / 2.0, y: s(104.0) as f32, r: 10.0 * scale, w: 2.6 * scale, color: parts(ink), still, sides: 0, rest: REST, turn: TURN };
        // SAFETY: plain drawing on the picture it's given
        let pic = painted(w, h, |dc| unsafe {
            fill(dc, &RECT { left: 0, top: 0, right: w, bottom: h }, bg);
            SetBkMode(dc, TRANSPARENT);
            let text = |words: &str, size: f32, weight: i32, color: u32, top: f32, bottom: f32, how: DRAW_TEXT_FORMAT| {
                let font = CreateFontW(-s(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, &HSTRING::from("Segoe UI"));
                let was = SelectObject(dc, font.into());
                SetTextColor(dc, colorref(color));
                let mut wide: Vec<u16> = words.encode_utf16().collect();
                let mut r = RECT { left: 0, top: s(top), right: w, bottom: s(bottom) };
                DrawTextW(dc, &mut wide, &mut r, how | DT_CENTER | DT_NOPREFIX);
                SelectObject(dc, was);
                let _ = DeleteObject(font.into());
            };
            text("gachamod", 34.0, 600, ink, 22.0, 80.0, DT_SINGLELINE | DT_VCENTER);
            text(tip, 14.5, 400, joined(mix(parts(bg), parts(ink), 0.78)), 142.0, 220.0, DT_WORDBREAK);
        });
        let all = pic.map(|pic| Part { x: 0, y: 0, w, h, pic, n: 1, ms: 0.0, from: 0, holes: false });
        Scene { bg, w, h, scale, made: scale, base: None, stage: None, parts: all.into_iter().collect(), layers: Vec::new(), lit: None, late: Late::default(), ring, came: None }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use base64::Engine;

        const WHOLE: Area = (0, 0, 40, 40);
        const ONE: Duration = Duration::from_millis(1);
        fn small() -> Scene {
            let ring = Ring { x: 20.0, y: 20.0, r: 10.0, w: 3.0, color: [255.0; 3], still: false, sides: 0, rest: REST, turn: TURN };
            Scene { bg: 0x101012, w: 40, h: 40, scale: 1.0, made: 1.0, base: None, stage: None, parts: Vec::new(), layers: Vec::new(), lit: None, late: Late::default(), ring, came: None }
        }
        fn plain(w: i32, h: i32, c: [u8; 3]) -> Pic { Pic { w, h, px: [c[2], c[1], c[0], 0].repeat((w * h) as usize) } }
        /// The red of a pixel in what `look` gave for an area `w` wide.
        fn red(px: &[u8], w: i32, x: i32, y: i32) -> u8 { px[((y * w + x) * 4 + 2) as usize] }

        /// A PNG as the page sends it.
        fn png(w: u32, h: u32, colour: impl Fn(u32, u32) -> [u8; 3]) -> String { packed(w, h, 2, colour) }
        /// `kind` 2: red, green and blue, 6: and how solid it is.
        fn packed<const N: usize>(w: u32, h: u32, kind: u8, colour: impl Fn(u32, u32) -> [u8; N]) -> String {
            let raw: Vec<u8> = (0..h).flat_map(|y| std::iter::once(0).chain((0..w).flat_map(|x| colour(x, y)).collect::<Vec<_>>()).collect::<Vec<_>>()).collect();
            let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
            let mut chunk = |name: &[u8; 4], data: &[u8]| {
                out.extend((data.len() as u32).to_be_bytes());
                let body = [name.as_slice(), data].concat();
                let crc = !body.iter().fold(!0u32, |mut c, b| { c ^= *b as u32; for _ in 0..8 { c = if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }; } c });
                out.extend(&body);
                out.extend(crc.to_be_bytes());
            };
            chunk(b"IHDR", &[&w.to_be_bytes()[..], &h.to_be_bytes()[..], &[8, kind, 0, 0, 0][..]].concat());
            // stored, not packed
            let adler = raw.iter().fold((1u32, 0u32), |(a, b), v| { let a = (a + *v as u32) % 65521; (a, (b + a) % 65521) });
            let len = raw.len() as u16;
            chunk(b"IDAT", &[&[0x78, 1, 1][..], &len.to_le_bytes()[..], &(!len).to_le_bytes()[..], &raw[..], &(adler.1 << 16 | adler.0).to_be_bytes()[..]].concat());
            chunk(b"IEND", &[]);
            base64::engine::general_purpose::STANDARD.encode(out)
        }

        #[test]
        fn the_ring_turns_and_fades() {
            let s = small();
            let (a, b) = (s.look(Duration::ZERO, 1.0, (40, 40), WHOLE), s.look(Duration::from_millis(350), 1.0, (40, 40), WHOLE));
            assert_ne!(a, b, "half a turn later it looks different");
            // just past the top it is bright at first, and half a turn later that's the dim part
            assert!(red(&a, 40, 21, 10) > 200 && red(&b, 40, 21, 10) < 120);
            assert!(s.look(Duration::ZERO, 0.0, (40, 40), WHOLE).chunks_exact(4).all(|p| p == [0x12, 0x10, 0x10, 0]), "nothing left once it's gone");
            assert_eq!(s.look(Duration::ZERO, 1.0, (40, 40), (5, 5, 35, 35)).len(), 900 * 4);
            assert_eq!(s.changed((40, 40), Some(ONE), ONE, false), [(6, 6, 35, 35)]);
        }

        #[test]
        fn a_ring_with_sides_runs_along_them() {
            let mut s = small();
            (s.ring.sides, s.ring.rest) = (6, 1.0);
            let px = s.look(Duration::ZERO, 1.0, (40, 40), WHOLE);
            // a corner at the right, a flat side on top
            assert!(red(&px, 40, 29, 19) > 200, "corner");
            assert!(red(&px, 40, 19, 11) > 200 && red(&px, 40, 19, 9) < 60, "the top side is nearer than the corners");
        }

        #[test]
        fn the_words_go_and_the_opening_stays() {
            let mut s = small();
            s.ring.w = 0.0;
            s.base = Some(Arc::new(plain(40, 40, [100, 0, 0])));
            s.parts.push(Part { x: 10, y: 10, w: 20, h: 10, pic: plain(20, 10, [200, 0, 0]), n: 1, ms: 0.0, from: 0, holes: false });
            let at = |shown: f32| { let px = s.look(ONE, shown, (40, 40), WHOLE); (red(&px, 40, 0, 0), red(&px, 40, 15, 15)) };
            assert_eq!((at(1.0), at(0.5), at(0.0)), ((100, 200), (100, 150), (100, 100)));
            // an eye that's open again over the shut one the words came with: it never gets darker on the way
            s.parts.push(Part { x: 12, y: 12, w: 6, h: 6, pic: plain(6, 6, [100, 0, 0]), n: 1, ms: 0.0, from: 0, holes: false });
            let eye = s.look(ONE, 0.5, (40, 40), WHOLE);
            assert_eq!((red(&eye, 40, 15, 15), red(&eye, 40, 25, 15)), (100, 150));
            s.parts.pop();
            assert!(s.changed((40, 40), Some(ONE), ONE, false).is_empty(), "nothing moves in it");
            assert_eq!(s.changed((40, 40), Some(ONE), ONE, true), [(10, 10, 30, 20)]);
            // a bigger window: the middle stays the middle, and later its edges run out into the colour around it
            let far = s.look(ONE, 1.0, (60, 60), (0, 0, 60, 60));
            assert_eq!((red(&far, 60, 5, 5), red(&far, 60, 10, 30), red(&far, 60, 25, 25)), (0x10, 100, 200));
            assert_eq!(red(&s.look(SETTLED * 2, 1.0, (60, 60), (0, 0, 60, 60)), 60, 10, 30), 0x10);
        }

        #[test]
        fn what_moves_plays_and_goes_round() {
            let d = tempfile::tempdir().unwrap();
            let strip = png(30, 20, |x, y| [(x / 10 + y / 10 * 3) as u8 * 20 + 20, 0, 0]);
            let file = serde_json::json!({ "bg": "#101012", "scale": 1.0, "png": png(40, 40, |_, _| [9, 9, 9]), "tip": "keys",
                "parts": [{ "x": 0, "y": 0, "w": 40, "h": 8, "png": png(40, 8, |_, _| [250, 0, 0]) }, { "x": 20, "y": 20, "w": 10, "h": 10, "n": 5, "ms": 100, "from": 2, "png": strip }],
                "ring": { "x": 20, "y": 20, "r": 0, "w": 0, "color": "#ffffff", "still": false } });
            std::fs::write(d.path().join("first.json"), file.to_string()).unwrap();
            let mut s = Scene::saved(d.path()).unwrap();
            assert_eq!((s.parts.len(), s.late.parts.len()), (1, 1), "what moves is read later");
            let late = std::mem::take(&mut s.late.parts);
            s.parts.extend(late.into_iter().filter_map(|p| Part::read(p, s.scale)));
            let at = |ms: u64| red(&s.look(Duration::from_millis(ms), 1.0, (40, 40), WHOLE), 40, 25, 25);
            assert_eq!([0, 150, 250, 350, 450, 550, 650, 750, 850].map(at), [20, 40, 60, 80, 100, 60, 80, 100, 60]);
            assert_eq!(s.changed((40, 40), Some(Duration::from_millis(410)), Duration::from_millis(450), false), []);
            assert_eq!(s.changed((40, 40), Some(Duration::from_millis(410)), Duration::from_millis(510), false), [(20, 20, 30, 30)]);
        }

        /// A layer in `small`: red in its left half, nothing in its right one.
        fn half_red(x: i32, y: i32) -> Layer {
            let pic = Pic { w: 10, h: 10, px: (0..100).flat_map(|i| if i % 10 < 5 { [0, 0, 200, 255] } else { [0; 4] }).collect() };
            Layer::of(x, y, pic)
        }

        #[test]
        fn layers_turn_and_breathe() {
            let mut s = small();
            s.ring.w = 0.0;
            s.base = Some(Arc::new(plain(40, 40, [100, 0, 0])));
            s.layers.push(half_red(15, 15));
            let at = |s: &Scene, ms: u64, x, y| red(&s.look(Duration::from_millis(ms), 1.0, (40, 40), WHOLE), 40, x, y);
            assert_eq!((at(&s, 0, 17, 20), at(&s, 0, 22, 20)), (200, 100));
            assert!(s.changed((40, 40), Some(ONE), ONE, false).is_empty() && s.changed((40, 40), None, ONE, false) == [(15, 15, 25, 25)], "one that stands is drawn once");
            // a quarter on, the way a clock goes, its left is on top
            s.layers[0].turn = 4.0;
            assert_eq!((at(&s, 1000, 20, 17), at(&s, 1000, 20, 22), at(&s, 3000, 20, 22)), (200, 100, 200));
            assert_eq!(at(&s, 0, 15, 15), 100, "only the circle in its box shows");
            // round the scene's middle: what was on top is at the right, and where it was is drawn too
            (s.layers[0].y, s.layers[0].mid) = (5, (20.0, 20.0));
            assert_eq!((at(&s, 0, 17, 10), at(&s, 1000, 30, 17), at(&s, 1000, 17, 10)), (200, 200, 100));
            assert_eq!(s.changed((40, 40), Some(Duration::ZERO), Duration::from_secs(1), false), [(15, 5, 25, 15), (25, 15, 35, 25)]);
            (s.layers[0].turn, s.layers[0].breath) = (0.0, 2.0);
            assert_eq!((at(&s, 0, 17, 10), at(&s, 500, 17, 10), at(&s, 1000, 17, 10), at(&s, 2000, 17, 10)), (100, 149, 200, 100));
            assert!(s.look(ONE, 0.0, (40, 40), WHOLE).chunks_exact(4).all(|p| p[2] == 100), "they go with the words");
        }

        /// What stands in the scene moves under the words and is there without them, just where it is by then.
        #[test]
        fn what_stands_in_the_scene_stays_when_the_words_go() {
            let mut s = small();
            s.ring.w = 0.0;
            s.base = Some(Arc::new(plain(40, 40, [100, 0, 0])));
            s.layers.push(half_red(15, 15));
            (s.layers[0].stands, s.layers[0].turn) = (true, 4.0);
            // words over its lower half
            s.parts.push(Part { x: 0, y: 20, w: 40, h: 20, pic: Pic { w: 40, h: 20, px: [0, 0, 50, 255].repeat(800) }, n: 1, ms: 0.0, from: 0, holes: true });
            let at = |s: &Scene, ms: u64, shown: f32, x, y| red(&s.look(Duration::from_millis(ms), shown, (40, 40), WHOLE), 40, x, y);
            assert_eq!((at(&s, 1000, 1.0, 20, 17), at(&s, 3000, 1.0, 20, 22)), (200, 50), "the words lie on it");
            assert_eq!((at(&s, 1000, 0.0, 20, 17), at(&s, 3000, 0.0, 20, 22), at(&s, 3000, 0.0, 20, 17)), (200, 200, 100));
            // off its place and back in two seconds
            s.parts.clear();
            (s.layers[0].turn, s.layers[0].drift) = (0.0, Some((10.0, 0.0, 2.0)));
            assert_eq!([(0, 17), (1000, 17), (1000, 27), (2000, 17)].map(|(ms, x)| at(&s, ms, 1.0, x, 20)), [200, 100, 200, 200]);
            assert_eq!(s.changed((40, 40), Some(Duration::ZERO), Duration::from_secs(1), false), [(15, 15, 25, 25), (25, 15, 35, 25)]);
            assert!(s.bands(ONE, 1.0, (40, 40), WHOLE) == [(0, 40, s.look(ONE, 1.0, (40, 40), WHOLE))]);
            let (large, all) = ((900, 700), (0, 0, 900, 700));
            assert!(s.bands(ONE, 1.0, large, all).into_iter().flat_map(|b| b.2).eq(s.look(ONE, 1.0, large, all)), "however many draw it");
            // it comes up softly once it is read
            s.came = Some(Duration::from_secs(4));
            assert_eq!((at(&s, 4000, 1.0, 17, 20), at(&s, 6000, 1.0, 17, 20)), (100, 200));
        }

        /// Frames of a first.json as the window has them, and what one costs: FIRST_JSON=<file> FIRST_OUT=<folder> [FIRST_MS=0,500,...].
        #[test]
        #[ignore]
        fn film_of_a_first_screen() {
            let d = tempfile::tempdir().unwrap();
            std::fs::copy(std::env::var("FIRST_JSON").unwrap(), d.path().join("first.json")).unwrap();
            let t = Instant::now();
            let mut s = Scene::saved(d.path()).unwrap();
            let shows = t.elapsed();
            let late = std::mem::take(&mut s.late);
            s.layers = late.layers.into_iter().filter_map(|l| Layer::read(l, 1.0, unpack)).collect();
            let size = (s.w, s.h);
            println!("there after {shows:?}, layers {} after {:?}, window {size:?}", s.layers.len(), t.elapsed());
            let mut before = Duration::ZERO;
            let (t, mut areas) = (Instant::now(), 0);
            for i in 1..=60u64 {
                let age = Duration::from_micros(i * 16_667);
                for a in s.changed(size, Some(before), age, false) { let a = (a.0.max(0), a.1.max(0), a.2.min(size.0), a.3.min(size.1)); areas += (a.2 - a.0) * (a.3 - a.1); std::hint::black_box(s.bands(age, 1.0, size, a)); }
                before = age;
            }
            println!("a frame takes {:?} and draws {} % of the window", t.elapsed() / 60, areas / 60 * 100 / (size.0 * size.1));
            let out = std::path::PathBuf::from(std::env::var("FIRST_OUT").unwrap());
            std::fs::create_dir_all(&out).unwrap();
            for ms in std::env::var("FIRST_MS").unwrap_or("0,1000,2000".into()).split(',').filter_map(|v| v.parse::<u64>().ok()) {
                let px = s.look(Duration::from_millis(ms), if ms == 0 { 0.0 } else { 1.0 }, size, (0, 0, size.0, size.1));
                let mut ppm = format!("P6 {} {} 255\n", size.0, size.1).into_bytes();
                ppm.extend(px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]));
                std::fs::write(out.join(format!("native-{ms:05}.ppm")), ppm).unwrap();
            }
        }

        #[test]
        fn a_light_shows_what_it_passes() {
            let d = tempfile::tempdir().unwrap();
            // the way of the light is bright all round, with nothing in the middle
            let round = |x: i32, y: i32| (8.0..14.0).contains(&((x as f32 - 19.5).hypot(y as f32 - 19.5)));
            let file = serde_json::json!({ "bg": "#101012", "scale": 1.0, "png": png(40, 40, |_, _| [100, 0, 0]), "parts": [], "layers": [{ "x": 16, "y": 16, "w": 8, "h": 8, "png": png(8, 8, |_, _| [30, 0, 0]), "turn": 3, "mid": [20, 20], "breath": 1 }],
                "ring": { "x": 20, "y": 20, "r": 0, "w": 0, "color": "#ffffff", "turn": 1, "lit": { "x": 0, "y": 0, "w": 40, "h": 40, "png": png(40, 40, |_, _| [250, 0, 0]), "tail": 0.6 } } });
            std::fs::write(d.path().join("first.json"), file.to_string()).unwrap();
            let mut s = Scene::saved(d.path()).unwrap();
            let late = std::mem::take(&mut s.late);
            assert!(s.layers.is_empty() && s.lit.is_none(), "read later");
            s.layers = late.layers.into_iter().filter_map(|l| Layer::read(l, 1.0, unpack)).collect();
            assert_eq!((s.layers.len(), s.layers[0].mid, s.layers[0].breath), (1, (20.0, 20.0), 1.0));
            let mut lit = late.lit.unwrap();
            let twice = Lit::read(SavedLit { png: lit.png.clone(), ..lit }, 40.0, 40.0, 2.0, unpack).unwrap();
            assert_eq!(twice.pieces.iter().map(|p| p.px.len()).sum::<usize>(), 80 * 80, "made as large as the scene is by now");
            lit = SavedLit { x: 0, y: 0, w: 40, h: 40, png: png(40, 40, |_, _| [250, 0, 0]), tail: 0.6 };
            let mut lit = Lit::read(lit, 20.0, 20.0, 1.0, unpack).unwrap();
            for p in &mut lit.pieces { for (i, c) in p.px.iter_mut().enumerate() { let wide = p.area.2 - p.area.0; if !round(p.area.0 + i as i32 % wide, p.area.1 + i as i32 / wide) { *c = 0; } } }
            s.lit = Some(lit);
            let at = |ms: u64, x, y| red(&s.look(Duration::from_millis(ms), 1.0, (40, 40), WHOLE), 40, x, y);
            // a quarter of a turn on it's at the right. The top is a quarter behind it, the bottom ahead, the left half a turn behind
            assert!(at(250, 30, 19) > 235 && (130..200).contains(&at(250, 19, 9)) && (100..115).contains(&at(250, 9, 20)));
            assert_eq!((at(250, 19, 30), at(750, 30, 20) < 115), (100, true));
            // drawing only what changed gives the same picture as drawing it all
            let mut kept = s.look(Duration::ZERO, 1.0, (40, 40), WHOLE);
            for ms in (16..2100u64).step_by(16) {
                let (was, now) = (Duration::from_millis(ms - 16), Duration::from_millis(ms));
                for (x0, y0, x1, y1) in s.changed((40, 40), Some(was), now, false) {
                    let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(40), y1.min(40));
                    let px = s.look(now, 1.0, (40, 40), (x0, y0, x1, y1));
                    for (i, line) in px.chunks_exact((x1 - x0) as usize * 4).enumerate() { let to = ((y0 as usize + i) * 40 + x0 as usize) * 4; kept[to..to + line.len()].copy_from_slice(line); }
                }
                assert!(kept == s.look(now, 1.0, (40, 40), WHOLE), "at {ms} ms");
            }
        }

        #[test]
        fn a_painting_lives_and_comes_to_rest() {
            use base64::Engine;
            let d = tempfile::tempdir().unwrap();
            // a red bar on a dark ground, whose net of three by three knots lies ten pixels to the right as its round of four seconds begins
            let bar = |x: u32| (28..36).contains(&x);
            let net = |sway: i16| base64::engine::general_purpose::STANDARD.encode((0..9).flat_map(|_| [16 * sway, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into_iter().flat_map(i16::to_le_bytes)).collect::<Vec<u8>>());
            let cloth = |png: String, sway: i16, solid: bool| serde_json::json!({ "x": 0, "y": 0, "w": 64, "h": 64, "png": png, "solid": solid, "step": 32, "periods": [4, 9], "crawl": 2, "shine": 3, "light": "#ffffff", "cols": 3, "rows": 3, "net": net(sway) });
            let file = serde_json::json!({ "bg": "#101012", "scale": 1.0, "png": png(64, 64, |x, _| if bar(x) { [200, 0, 0] } else { [40, 0, 0] }),
                "parts": [{ "x": 0, "y": 56, "w": 64, "h": 8, "holes": true, "png": packed(64, 8, 6, |x, _| [250, 0, 0, if x < 8 { 255 } else { 0 }]) }],
                // the ground has only what the still picture doesn't: what lies under the bar
                "cloths": [cloth(packed(64, 64, 6, |x, _| [40, 0, 0, if bar(x) { 255 } else { 0 }]), 0, true), cloth(packed(64, 64, 6, |x, _| [200, 0, 0, if bar(x) { 255 } else { 0 }]), 10, false)],
                "streams": [{ "way": [[4, 20, 0], [60, 20, 0]], "n": 1, "seconds": 5, "a": 1, "on": 0, "kinds": 1, "w": 6, "h": 6, "png": png(6, 6, |_, _| [120, 0, 0]) }],
                "layers": [{ "x": 50, "y": 40, "w": 8, "h": 8, "png": png(8, 8, |_, _| [90, 0, 0]), "breath": 2, "share": 0.5, "at": 0.75, "on": 0 }],
                "ring": { "x": 32, "y": 32, "r": 0, "w": 0, "color": "#ffffff" } });
            std::fs::write(d.path().join("first.json"), file.to_string()).unwrap();
            let mut s = Scene::saved(d.path()).unwrap();
            let still = s.look(ONE, 0.0, (64, 64), (0, 0, 64, 64));
            assert_eq!((red(&s.look(ONE, 1.0, (64, 64), (0, 0, 64, 64)), 64, 4, 60), red(&still, 64, 4, 60)), (250, 40), "its words are there before it lives");
            let late = std::mem::take(&mut s.late);
            let layers = late.layers.into_iter().filter_map(|l| Layer::read(l, 1.0, unpack)).collect();
            let living = Living::read(late.cloths, late.streams, 1.0, s.base.clone().unwrap(), s.parts.iter().map(|p| (p.x, p.y, p.pic.clone())).collect(), layers, unpack).unwrap();
            let at = |ms: u64, ease: f32, shown: u32, threads: usize| { let mut px = vec![0; 64 * 64 * 4]; living.draw(&mut px, (Duration::from_millis(ms), Duration::from_millis(ms)), ease, shown, threads); px };
            let look = |px: &[u8]| [(20, 30), (32, 30), (43, 30), (4, 60)].map(|(x, y)| red(px, 64, x, y));
            assert_eq!((look(&at(0, 0.0, 256, 1)), look(&at(0, 1.0, 256, 1)), look(&at(2000, 1.0, 256, 1))), ([40, 200, 40, 250], [40, 40, 200, 250], [200, 40, 40, 250]), "at rest, then to the right and to the left");
            assert!(at(700, 1.0, 256, 1) == at(700, 1.0, 256, 5), "whoever draws it");
            assert!(at(1300, 0.0, 0, 2).chunks_exact(4).zip(still.chunks_exact(4)).all(|(a, b)| a[..3] == b[..3]), "it goes to the picture the opening finds");
            // the mark is somewhere on its way, and the window beside it lights up for the first half of its two seconds
            let some = |ms: u64| at(ms, 1.0, 256, 1).chunks_exact(4).enumerate().filter(|(i, p)| (15..25).contains(&(i / 64)) && !(18..46).contains(&(i % 64)) && p[2] > 60).count();
            assert!((0..5000).step_by(250).any(|ms| some(ms) > 4), "a mark passes");
            assert_eq!([500, 1000, 1500].map(|ms| red(&at(ms, 1.0, 256, 1), 64, 54, 44)), [40, 90, 40]);
        }

        #[test]
        fn a_picture_from_before_still_shows() {
            let d = tempfile::tempdir().unwrap();
            let file = serde_json::json!({ "bg": "#0d1328", "scale": 1.0, "png": png(40, 40, |_, _| [200, 0, 0]), "ring": { "x": 20, "y": 20, "r": 5, "w": 2, "color": "#ffffff" } });
            std::fs::write(d.path().join("first.json"), file.to_string()).unwrap();
            let s = Scene::saved(d.path()).unwrap();
            let at = |shown: f32| red(&s.look(ONE, shown, (60, 60), (0, 0, 60, 60)), 60, 12, 12);
            assert_eq!((at(1.0), at(0.0)), (200, 0x0d), "its words go too, and nothing but the colour stays");
        }

        #[test]
        fn a_picture_whose_opening_has_changed_since_doesnt_show() {
            let d = tempfile::tempdir().unwrap();
            let shows = |opening: &str, art: Option<u32>| {
                let file = serde_json::json!({ "bg": "#0d1328", "scale": 1.0, "png": png(8, 8, |_, _| [200, 0, 0]), "opening": opening, "art": art, "ring": { "x": 4, "y": 4, "r": 2, "w": 1, "color": "#ffffff" } });
                std::fs::write(d.path().join("first.json"), file.to_string()).unwrap();
                Scene::saved(d.path()).is_some()
            };
            let now: std::collections::HashMap<String, u32> = serde_json::from_str(include_str!("../../src/splash/art.json")).unwrap();
            assert!(shows("sp", Some(now["sp"])) && shows("zzz", None));
            assert!(!shows("sp", Some(now["sp"] - 1)) && !shows("sp", None));
        }

        /// The owner started into Zenless with Neverness' picture: the game was switched and played before the new one was painted.
        #[test]
        fn a_start_never_shows_another_openings_picture() {
            let d = tempfile::tempdir().unwrap();
            let put = |at: &str, opening: &str, look: Option<&str>, red: u8| {
                let file = serde_json::json!({ "bg": "#000000", "scale": 1.0, "png": png(8, 8, |_, _| [red, 0, 0]), "opening": opening, "look": look, "ring": { "x": 4, "y": 4, "r": 2, "w": 1, "color": "#ffffff" } });
                std::fs::create_dir_all(d.path().join("first")).unwrap();
                std::fs::write(d.path().join(at), file.to_string()).unwrap();
            };
            let next = |opening: &str, look: &str| std::fs::write(d.path().join("first/next"), format!("{opening}\n{look}")).unwrap();
            let shows = || Scene::saved(d.path()).map(|s| s.base.as_ref().map_or(s.parts[0].pic.px[2], |b| b.px[2]));
            // from before: the only one there is
            put("first.json", "gi", None, 10);
            assert_eq!(shows(), Some(10));
            put("first/gi.json", "gi", Some("dark"), 20);
            next("gi", "dark");
            assert_eq!(shows(), Some(20));
            // switched to a game whose opening has no picture yet: none, not the last game's
            next("zzz", "dark");
            assert_eq!(shows(), None);
            put("first/zzz.json", "zzz", Some("dark"), 30);
            assert_eq!(shows(), Some(30));
            // its picture is from another look (light, another size of text)
            next("zzz", "light");
            assert_eq!(shows(), None);
            next("../../x", "dark");
            assert_eq!(shows(), None);
        }

        #[test]
        fn another_scale_makes_it_another_size() {
            let mut s = small();
            s.base = Some(Arc::new(plain(40, 40, [100, 0, 0])));
            s.parts.push(Part { x: 10, y: 10, w: 20, h: 10, pic: plain(40, 10, [200, 0, 0]), n: 2, ms: 50.0, from: 0, holes: false });
            s.fit_scale(1.5);
            assert_eq!((s.w, s.h, s.ring.x, s.ring.r), (60, 60, 30.0, 15.0));
            assert_eq!((s.parts[0].x, s.parts[0].w, s.parts[0].h, s.parts[0].pic.w), (15, 30, 15, 60));
            let px = s.look(ONE, 1.0, (60, 60), (0, 0, 60, 60));
            // (Windows' scaling rounds a little)
            assert!(red(&px, 60, 2, 2).abs_diff(100) < 4 && red(&px, 60, 17, 17).abs_diff(200) < 4);
            s.fit_scale(1.51);
            assert_eq!(s.w, 60, "close enough stays as drawn");
        }

        #[test]
        fn windows_reads_the_pixels_as_they_are_meant() {
            let mut s = small();
            s.base = Some(Arc::new(plain(40, 40, [250, 120, 7])));
            let px = s.look(ONE, 1.0, (40, 40), WHOLE);
            // SAFETY: a picture of 40 by 40 on one of the same size
            let drawn = painted(40, 40, |dc| unsafe { SetDIBitsToDevice(dc, 0, 0, 40, 40, 0, 0, 0, 40, px.as_ptr().cast(), &header(40, 40), DIB_RGB_COLORS); }).unwrap();
            assert!(drawn.px.chunks_exact(4).zip(px.chunks_exact(4)).all(|(a, b)| a[..3] == b[..3]));
            // a brush of the same colour, as `fill` writes it
            let filled = painted(2, 2, |dc| unsafe { fill(dc, &RECT { left: 0, top: 0, right: 2, bottom: 2 }, 0xfa7807) }).unwrap();
            assert_eq!(filled.px[..3], [7, 120, 250]);
            // and so do the pictures the page made
            assert_eq!(unpack(&png(1, 1, |_, _| [250, 120, 7])).unwrap().px[..3], [7, 120, 250]);
        }

        #[test]
        fn every_language_has_its_tips() {
            for l in ["en", "zh-CN", "zh-TW", "ja", "ko", "es", "pt-BR", "ru"] {
                let (_, tips) = TIPS.iter().find(|(id, _)| *id == l).expect(l);
                assert!(tips.len() >= 3 && tips.iter().all(|t| !t.is_empty()), "{l}");
            }
            assert_ne!(TIPS[0].1[0], TIPS[1].1[0]);
            assert_eq!((language(Some("ja")), language(Some("zh-TW")), language(Some("pt-BR"))), ("ja", "zh-TW", "pt-BR"));
        }

        #[test]
        fn without_a_picture_the_words_are_drawn() {
            let d = tempfile::tempdir().unwrap();
            assert!(Scene::saved(d.path()).is_none());
            std::fs::write(d.path().join("look.json"), r#"{"theme":"gi","scheme":"light"}"#).unwrap();
            let s = Scene::words(d.path(), Some("ko"));
            assert_eq!(s.bg, 0x0d1328);
            let drawn = s.parts[0].pic.px.chunks_exact(4).filter(|p| p[..3] != [0x28, 0x13, 0x0d]).count();
            assert!(drawn > 2000, "{drawn} pixels of words");
        }
    }
}
