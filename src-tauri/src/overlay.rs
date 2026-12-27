//! The skin menu over the game (gacha_core::live, menu style "window"): a small always-on-top window with the app's
//! own UI (src/screens/ingame/Overlay.tsx), opened by the menu key or by pressing both sticks of a controller while a
//! game runs. The key list key (gacha_core::keylist) opens the same window on its Keys tab. A window can't show over a
//! game that holds the screen in exclusive fullscreen: opening it minimizes the game, and the menu says what to do
//! (`say_if_minimized`). The menu the game draws itself is only for players who picked it. Owner: INGAME area.
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::model::events;
use gacha_core::live::presses::{Press, Presses};
use gacha_core::{devtools, gamecheck, keylist, launch, live, onscreen_log, Result};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub const LABEL: &str = "overlay";
/// The UI listens for this to load the game the menu was opened for.
const OPENED: &str = "overlay-open";

/// The game the menu is open for.
#[derive(Default)]
pub struct Showing(Mutex<Option<String>>);

/// A pick is being sent to a game that takes keys only while it is in front (`Visit`). It comes to the front for that,
/// which must not close the menu.
/// Counted, since two picks can be on their way.
static PICKING: AtomicUsize = AtomicUsize::new(0);

/// Whether the menu is on screen, on its way or shut, as the player sees it: what a press of its key means.
static PRESSES: Mutex<Presses> = Mutex::new(Presses::new());
fn presses() -> std::sync::MutexGuard<'static, Presses> { PRESSES.lock().unwrap_or_else(|e| e.into_inner()) }

/// The menu stays while a change goes to the game. With a loader that takes the keys from the menu window (`quiet`,
/// live::hands) nothing about the windows or the cursor changes at all. Otherwise the game is in front for a moment and
/// the menu comes back, with the cursor where it was, unless the player went to another window meanwhile.
struct Visit { game: String, quiet: bool, cursor: Option<(i32, i32)> }

impl Visit {
    async fn start(game: &str) -> Visit {
        // the first one in a run waits for the game's answer
        let g = game.to_string();
        let quiet = blocking(move || Ok(live::takes_keys_from_menu(&g))).await.unwrap_or(false);
        if !quiet { PICKING.fetch_add(1, Ordering::Relaxed); }
        Visit { game: game.to_string(), quiet, cursor: devtools::cursor() }
    }

    /// Back in the menu.
    fn end<R: Runtime>(self, app: &AppHandle<R>) {
        // another change still has the game in front: the menu comes back after that one
        if self.quiet || PICKING.load(Ordering::Relaxed) > 1 { return; }
        if !live::player_is_here(&self.game) { return self.leave(app); }
        // the focus change arrives a moment later: only after it does losing focus close the menu again
        refocus(app, self.cursor);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(400)).await;
            if !live::player_is_here(&self.game) { return self.leave(&app); }
            refocus(&app, self.cursor);
            tokio::time::sleep(Duration::from_millis(150)).await;
        });
    }

    /// The player clicked another window: theirs stays in front and the menu closes.
    fn leave<R: Runtime>(&self, app: &AppHandle<R>) { hide(app); }
}
impl Drop for Visit {
    fn drop(&mut self) { if !self.quiet { PICKING.fetch_sub(1, Ordering::Relaxed); } }
}

fn window<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    if let Some(w) = app.get_webview_window(LABEL) { return Some(w); }
    // the same browser flags as the main window, or WebView2 won't start a second window in its folder
    let w = crate::browser_flags(WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into())), crate::Flags::of(app))
        .title(live::hands::TITLE).inner_size(960.0, 640.0).decorations(false).resizable(false).always_on_top(true)
        // the game shows through: the page sets how much (the menu's Background setting)
        .transparent(true)
        .skip_taskbar(true).visible(false).focused(false).build()
        .inspect_err(|e| gacha_core::logs::warn(format!("The menu over the game couldn't be made: {e}"))).ok()?;
    crate::render::watch_window(&w);
    crate::render::hook_webview(&w);
    crate::keymenu::off(&w);
    // clicking back into the game closes the menu. A pick also brings the game forward, and the menu stays for that;
    // so it does when gachamod brought the game forward itself (a profile switch's keys, its reload), and then takes
    // the keyboard back
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() { live::hands::set_menu(h.0 as isize); }
    let handle = app.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::Destroyed = e { LISTENS.store(false, Ordering::Relaxed); live::hands::set_menu(0); presses().gone(Instant::now()); }
        if let WindowEvent::Focused(false) = e {
            if PICKING.load(Ordering::Relaxed) > 0 { return; }
            if devtools::brought_forward_within(STAY_MS) { take_back(&handle); } else { hide(&handle); }
        }
    });
    Some(w)
}

/// How long after gachamod brought the game forward losing focus doesn't close the menu.
const STAY_MS: u64 = 1500;

/// The menu stayed through the game coming forward: once gachamod stops sending it keys, put the menu back in front.
fn take_back<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        while devtools::brought_forward_within(STAY_MS) { tokio::time::sleep(Duration::from_millis(250)).await; }
        let game = handle.try_state::<Showing>().and_then(|s| s.0.lock().ok().and_then(|g| g.clone()));
        if game.is_some_and(|g| live::player_is_here(&g)) { refocus(&handle, None); } else { hide(&handle); }
    });
}

/// Counts the times the menu opened, so only the newest asks the game who is on screen.
static OPENINGS: AtomicU64 = AtomicU64::new(0);

/// While the menu shows, the game tells who is on screen as it changes (`live::ask_who_is_on`): asked as it opens and
/// again before each question runs out.
fn keep_asking<R: Runtime>(app: &AppHandle<R>, game: &str) {
    let mine = OPENINGS.fetch_add(1, Ordering::Relaxed) + 1;
    let (app, game) = (app.clone(), game.to_string());
    let _ = std::thread::Builder::new().name("gachamod-asks".into()).spawn(move || {
        let shows = || OPENINGS.load(Ordering::Relaxed) == mine && app.get_webview_window(LABEL).is_some_and(|w| w.is_visible().unwrap_or(false));
        // the window takes the keyboard a moment after it was asked to
        std::thread::sleep(Duration::from_millis(60));
        let mut told = false;
        // Neverness and Silver Palace say it through their switcher, which answers at once
        while gacha_core::paks::tells_who(&game) && shows() {
            let db = app.state::<AppState>().db.clone();
            if gacha_core::paks::ask_who_plays(&db, &game) { let _ = app.emit_to(LABEL, HERE, serde_json::json!({ "game": game })); }
            std::thread::sleep(Duration::from_secs(1));
        }
        while shows() {
            // the first answer goes to the page from here: the watcher may not have looked at the game's file yet
            if live::ask_who_is_on(&game) && !told { told = true; let _ = app.emit_to(LABEL, HERE, serde_json::json!({ "game": game })); }
            for i in 0..20 {
                if !shows() { return; }
                // the game loaded its mods again meanwhile, which forgets the question: ask at once
                if i > 0 && !live::question_holds(&game) { break; }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    });
}

/// Make the window ahead of time when a game with a menu starts, so the first press opens at once, and let it go
/// when no such game runs any more.
pub fn on_game_state<R: Runtime>(app: &AppHandle<R>) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let running = launch::running_in(&launch::processes());
    // the skin menu's key or the key list's key may be the app's, each on its own
    let (wanted, pad) = st.db.lock().map(|d| {
        let menus = live::menu_keys(&d);
        let wanted = menus.iter().any(|(g, _)| running.contains(&g.as_str()))
            || keylist::window_keys(&d).iter().any(|(g, _)| running.contains(&g.as_str()));
        (wanted, pad_sets(&menus, &running))
    }).unwrap_or_default();
    set_pad_games(pad);
    if wanted { let _ = window(app); } else if let Some(w) = app.get_webview_window(LABEL) { let _ = w.destroy(); }
}

pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    let was = w.is_visible().unwrap_or(false);
    let _ = w.hide();
    presses().gone(Instant::now());
    // changes that wait for a reload go in now
    if was { if let Some(g) = app.try_state::<Showing>().and_then(|s| s.0.lock().ok().and_then(|g| g.clone())) { devtools::menu_shows(&g, false); } }
}

/// Down the left side of the game's window: wide enough for the characters and a grid of skins, as tall as fits,
/// and never wider or taller than the game. Close to the edge, so what stays covered while a toggle changes is as far
/// from the character as it can be. True when it lies over where a game shows one: the middle, or on a character screen
/// (Zenless's agent list) about a third from the left. The menu then clears that side for a moment.
fn place<R: Runtime>(w: &WebviewWindow<R>, game: &str) -> bool {
    let Some((x, y, gw, gh)) = devtools::game_rect(game) else { let _ = w.center(); return true };
    let scale = w.scale_factor().unwrap_or(1.0);
    let px = |v: f64| (v * scale).round() as i32;
    let margin = px(12.0);
    let height = ((gh as f64 * 0.78) as i32).clamp(px(420.0), px(860.0)).min(gh.max(px(240.0)));
    let width = ((gw as f64 * 0.58) as i32).clamp(px(640.0), px(1040.0)).min((gw - margin).max(px(360.0)));
    let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
    let left = margin.min((gw - width).max(0));
    let _ = w.set_position(PhysicalPosition::new(x + left, y + (gh - height) / 2));
    left + width > gw / 4
}

/// Put the menu back in front with the keyboard, if it is open, and the mouse cursor back where it was (`cursor`):
/// the game held it in the middle of its window while it was in front.
fn refocus<R: Runtime>(app: &AppHandle<R>, cursor: Option<(i32, i32)>) {
    let Some(w) = app.get_webview_window(LABEL).filter(|w| w.is_visible().unwrap_or(false)) else { return };
    let _ = w.set_focus();
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() { devtools::raise(h.0 as isize); }
    if let Some(at) = cursor { devtools::put_cursor(at); }
}

/// The menu's key, the key list's (`tab` "keys") or the controller shortcut went down at `at` while `game` runs. Called on the
/// window's thread too, so the work goes to another one.
pub fn pressed<R: Runtime>(app: &AppHandle<R>, games: Vec<String>, tab: Option<&'static str>, at: Instant) {
    let does = presses().press(at, Instant::now());
    if does == Press::Nothing { return; }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let shows = app.try_state::<Showing>().and_then(|s| s.0.lock().ok().and_then(|g| g.clone()));
        let game = match (does == Press::Close, shows) { (true, Some(g)) => g, (_, shows) => match devtools::meant(&games, shows.as_deref()) {
            Some(g) => g,
            // over a game this key does nothing in: the next press starts anew
            None => return presses().gone(Instant::now()),
        } };
        if does == Press::Close {
            hide(&app);
            let _ = devtools::show_game(&game);
        } else {
            if tab.is_none() { gamecheck::note_menu(&game, "window"); }
            let full = devtools::exclusive_fullscreen(&game);
            open(&app, &game, tab);
            if full { say_if_minimized(&app, &game, if tab.is_none() { fullscreen_text(&game) } else { fullscreen_keys_text(&game) }); }
        }
        // last, as it waits for the database
        record(&app, &game, if tab.is_none() { "menu key" } else { "key list key" });
    });
}

/// The page has drawn the menu after `overlay-open`: from now on a press closes it.
#[tauri::command(async)]
pub fn overlay_seen() { LISTENS.store(true, Ordering::Relaxed); presses().seen(Instant::now()); }

/// The menu's page is up and hears events.
static LISTENS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn listens<R: Runtime>(app: &AppHandle<R>) -> bool { LISTENS.load(Ordering::Relaxed) && app.get_webview_window(LABEL).is_some() }
/// The menu is open.
pub fn shows<R: Runtime>(app: &AppHandle<R>) -> bool { app.get_webview_window(LABEL).is_some_and(|w| w.is_visible().unwrap_or(false)) }

/// Windows says a game holds the screen in exclusive fullscreen, which it also says of some borderless ones. Only a
/// game that really does goes away as the menu opens: then `text` says what to change.
fn say_if_minimized<R: Runtime>(app: &AppHandle<R>, game: &str, text: String) {
    let (app, game) = (app.clone(), game.to_string());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if devtools::minimized(&game) { let _ = app.emit(events::TOAST, serde_json::json!({ "text": text, "bad": true })); }
    });
}

fn fullscreen_text(game: &str) -> String {
    let name = gacha_core::games::def(game).map_or("The game", |g| g.name);
    format!("{name} runs in exclusive fullscreen, where no window can show over it. Set the window mode to borderless to use the skin menu")
}

/// The same for the key list key.
fn fullscreen_keys_text(game: &str) -> String {
    let name = gacha_core::games::def(game).map_or("The game", |g| g.name);
    format!("{name} runs in exclusive fullscreen, where no window can show over it. Set the window mode to borderless to see the key list")
}

/// Show the menu window over `game`, on `tab` ("keys") or where it was.
fn open<R: Runtime>(app: &AppHandle<R>, game: &str, tab: Option<&str>) {
    let Some(w) = window(app) else { return presses().gone(Instant::now()) };
    if let Ok(mut s) = app.state::<Showing>().0.lock() { *s = Some(game.to_string()); }
    let covers = place(&w, game);
    devtools::menu_shows(game, true);
    let _ = w.show();
    let _ = w.set_focus();
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() { devtools::raise(h.0 as isize); }
    let payload = match tab {
        Some(t) => serde_json::json!({ "game": game, "tab": t, "covers": covers }),
        None => serde_json::json!({ "game": game, "covers": covers }),
    };
    let _ = app.emit_to(LABEL, OPENED, payload);
    keep_asking(app, game);
}

/// The game saved a change in who is on screen (`live::on_screen_moved`). The menu, when it shows for that game, asks
/// again, so a character switched in just before it opened still comes first.
pub fn on_screen_changed<R: Runtime>(app: &AppHandle<R>, game: &str) {
    record(app, game, "on screen changed");
    if !app.get_webview_window(LABEL).is_some_and(|w| w.is_visible().unwrap_or(false)) { return; }
    let showing = app.try_state::<Showing>().and_then(|s| s.0.lock().ok().map(|g| g.as_deref() == Some(game))).unwrap_or(false);
    if showing { let _ = app.emit_to(LABEL, HERE, serde_json::json!({ "game": game })); }
}

/// The UI listens for this to read again who is on screen.
const HERE: &str = "overlay-here";

/// A line in the on-screen recorder's log, when it is on (gacha_core::onscreen_log).
fn record<R: Runtime>(app: &AppHandle<R>, game: &str, why: &str) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let Ok(d) = st.db.lock() else { return };
    onscreen_log::note(&d, game, why);
}

/// Each running game whose menu a controller opens, with the button sets that open it. Set by on_game_state, which
/// runs on every game start and stop and every menu change, so the pad thread never reads the database itself.
static PAD_GAMES: Mutex<Vec<(String, Vec<Vec<String>>)>> = Mutex::new(Vec::new());
/// The pad thread, woken when PAD_GAMES changes. It sleeps parked while no such game runs.
static PAD_THREAD: OnceLock<std::thread::Thread> = OnceLock::new();
/// Bumped on every change to PAD_GAMES, so the thread copies the list only when it changed.
static PAD_GEN: AtomicU64 = AtomicU64::new(0);

fn pad_sets(menus: &[(String, live::MenuSettings)], running: &[&str]) -> Vec<(String, Vec<Vec<String>>)> {
    menus.iter().filter(|(g, s)| s.pad && running.contains(&g.as_str()))
        .map(|(g, s)| (g.clone(), s.binds_of("open").iter().map(|b| b.split_whitespace().map(String::from).collect()).collect()))
        .collect()
}

fn set_pad_games(games: Vec<(String, Vec<Vec<String>>)>) {
    if let Ok(mut g) = PAD_GAMES.lock() { *g = games; }
    PAD_GEN.fetch_add(1, Ordering::Release);
    if let Some(t) = PAD_THREAD.get() { t.unpark(); }
}

/// A controller's buttons that open the menu, like the key: both sticks pressed in until the player picks others
/// (`MenuSettings::binds`, "open"). The pad is only read while a game with a menu runs.
pub fn watch_pad<R: Runtime>(app: AppHandle<R>) {
    let _ = std::thread::Builder::new().name("gachamod-pad".into()).spawn(move || {
        let _ = PAD_THREAD.set(std::thread::current());
        let mut was_down = false;
        // XInput slots with a controller in them; empty ones are asked again only every two seconds
        let mut connected = [false; 4];
        let mut tick = 0u32;
        // which games want it comes from on_game_state, not a timer
        let mut games: Vec<(String, Vec<Vec<String>>)> = Vec::new();
        let mut seen = u64::MAX;
        loop {
            let version = PAD_GEN.load(Ordering::Acquire);
            if version != seen {
                seen = version;
                games = PAD_GAMES.lock().map(|g| g.clone()).unwrap_or_default();
            }
            if games.is_empty() {
                was_down = false;
                tick = 0;
                std::thread::park();
                continue;
            }
            // nothing says when a controller is plugged in, so empty slots are asked again every two seconds
            let probe = tick % 50 == 0;
            tick = tick.wrapping_add(1);
            let pads = devtools::pad_states(&mut connected, probe);
            if pads.is_empty() {
                was_down = false;
                tick = 0;
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            let held: Vec<String> = games.iter().filter(|(_, sets)| sets.iter().any(|s| devtools::pad_held(&pads, s))).map(|(g, _)| g.clone()).collect();
            let down = !held.is_empty();
            if down && !was_down { pressed(&app, held, None, Instant::now()); }
            was_down = down;
            std::thread::sleep(Duration::from_millis(40));
        }
    });
}

/// The game the menu was opened for (the UI asks when it loads).
#[tauri::command]
pub fn overlay_game(st: tauri::State<'_, Showing>) -> Option<String> { st.0.lock().ok().and_then(|s| s.clone()) }

/// The app's own window listens for this to show what the menu handed over.
pub const GO: &str = "app-go";

/// A page the menu doesn't have (Settings, Mods' Problems tab) or a job for the AI helper: gachamod's own window comes to the
/// front with it, made again first when gachamod runs in the background (background.rs). The menu loses the keyboard
/// to that window and closes.
#[tauri::command]
pub fn overlay_open_app(app: AppHandle, game: String, route: Option<serde_json::Value>, ai: Option<serde_json::Value>) {
    crate::background::show_with(&app, crate::Opened::Go { game, route, ai });
}

/// Close the menu and hand the keys back to the game.
#[tauri::command]
pub async fn overlay_hide(app: AppHandle, game: Option<String>) -> Result<()> {
    hide(&app);
    blocking(move || { if let Some(g) = game { let _ = devtools::show_game(&g); } Ok(()) }).await
}

/// Send what was picked, unless the player went to another window meanwhile: then it waits until they are back in the
/// game, and nothing comes forward over what they went to.
fn send(db: &gacha_core::db::Shared, game: &str) -> Vec<String> {
    if live::player_is_here(game) { live::flush_sends(db) } else { live::hold_sends(db) }
}

/// The clicks on profiles, beside those on each group's skins (`live::clicked`).
const PROFILE: u32 = u32::MAX;

/// Switch to a profile from the menu's Profiles tab: the same switch as the app's, with its live skins sent to the
/// game at once (`Visit`), and the menu stays open on its tab.
#[tauri::command]
pub async fn overlay_profile(app: AppHandle, st: tauri::State<'_, AppState>, game: String, id: i64, turn: Option<u64>) -> Result<gacha_core::profiles::SwitchReport> {
    let db = st.db.clone();
    let (g, turn) = (game.clone(), turn.unwrap_or(u64::MAX));
    if turn != u64::MAX { live::clicked(&game, PROFILE, turn); }
    let visit = Visit::start(&game).await;
    let report = blocking_job("overlay_profile", move || {
        let mut r = {
            let d = db.lock().map_err(|_| gacha_core::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
            if !live::is_newest(&g, PROFILE, turn) { return Err(gacha_core::Error::Gone("Another profile was picked after this one".into())); }
            gacha_core::progress::part(0.0, 0.7, || gacha_core::profiles::activate(&d, id))?
        };
        // the keys: half a second for the one message a whole profile is, and for each character the game's own list of
        // it has differently (live.rs flush counts them)
        let said = gacha_core::progress::aside(0.7, 0.97, || send(&db, &r.profile.game));
        r.change.notes.extend(said);
        // what doesn't switch in game: the menu stays up through the reload. A player who left gets it when they are back
        if devtools::reload_owed(&r.profile.game) && live::player_is_here(&r.profile.game) {
            match devtools::reload_in_game(&db, &r.profile.game) {
                Ok(()) => r.loads_secs = Some(devtools::reloads::seconds(&r.profile.game)),
                Err(e) => r.change.notes.push(e.to_string()),
            }
        }
        Ok(r)
    }).await;
    visit.end(&app);
    let report = report?;
    let _ = app.emit(events::LIBRARY_CHANGED, serde_json::json!({ "game": game }));
    Ok(report)
}

/// Change a mod's toggle from the menu: its own key, pressed `times` times (gacha_core::keylist::press). The menu stays.
#[tauri::command]
pub async fn overlay_toggle(app: AppHandle, st: tauri::State<'_, AppState>, game: String, mod_id: String, ini: String, section: String, back: bool, times: u32) -> Result<keylist::Pressed> {
    let db = st.db.clone();
    let visit = Visit::start(&game).await;
    let out = blocking(move || keylist::press(&db, &game, &mod_id, &ini, &section, back, times)).await;
    visit.end(&app);
    out
}

/// A click in the menu whose change comes a moment later, with the number of its pick or 0 for another change: an older pick
/// still on its way ends (`live::is_newest`), and doesn't close the menu.
#[tauri::command]
pub fn overlay_clicked(game: String, group: u32, turn: u64) { live::clicked(&game, group, turn); }

/// Picks from the menu on their way: only the last one of them closes it.
static PICKS: AtomicUsize = AtomicUsize::new(0);

/// Show a skin from the menu: the same pick as in the app, then the other windows hear the library changed.
/// `close` (the menu's "Close after picking"): the pick closes the menu and puts the game in front, also when the
/// skin waits for a reload: gachamod reloads the game for it right here. A pick whose keys didn't reach the game, or
/// whose reload the player has to make, keeps the menu, so its note shows. When the player left the menu meanwhile,
/// nothing brings the game forward over what they went to. `turn`: the click's number. An older click's pick that gets here
/// after a newer one's does nothing, and only the last click closes the menu.
#[tauri::command]
pub async fn overlay_pick(app: AppHandle, st: tauri::State<'_, AppState>, game: String, group: u32, slot: u32, close: Option<bool>, turn: Option<u64>) -> Result<live::Picked> {
    let db = st.db.clone();
    let g = game.clone();
    let turn = turn.unwrap_or(u64::MAX);
    if turn != u64::MAX { live::clicked(&game, group, turn); }
    PICKS.fetch_add(1, Ordering::Relaxed);
    let visit = Visit::start(&game).await;
    let picked = blocking_job("overlay_pick", move || {
        let mut picked = {
            let d = db.lock().map_err(|_| gacha_core::Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
            if !live::is_newest(&g, group, turn) { return Ok((live::Picked::default(), false)); }
            live::pick(&d, &g, group, slot)?
        };
        picked.note = send(&db, &g).into_iter().next();
        let by_player = picked.reload && (devtools::keys_blocked(&g) || !db.lock().is_ok_and(|d| devtools::auto_reload_on(&d, &g) || devtools::after_change_on(&d)));
        if picked.reload && !by_player { devtools::reloads::ask(&g); }
        if picked.reload && !by_player && live::is_newest(&g, group, turn) && live::player_is_here(&g) {
            if let Err(e) = devtools::reload_in_game(&db, &g) { picked.note = Some(e.to_string()); }
        }
        Ok((picked, by_player))
    }).await;
    let by_player = picked.as_ref().is_ok_and(|p| p.1);
    let picked = picked.map(|p| p.0);
    let alone = PICKS.fetch_sub(1, Ordering::Relaxed) == 1;
    if close.unwrap_or(false) && alone && live::is_last(turn) && !by_player && picked.as_ref().is_ok_and(|p| p.note.is_none()) {
        let here = app.get_webview_window(LABEL).is_some_and(|w| w.is_visible().unwrap_or(false)) && live::player_is_here(&game);
        hide(&app);
        let g = game.clone();
        if here { let _ = blocking(move || { let _ = devtools::show_game(&g); Ok(()) }).await; }
        drop(visit);
        let _ = app.emit(events::LIBRARY_CHANGED, serde_json::json!({ "game": game }));
        return picked;
    }
    visit.end(&app);
    let picked = picked?;
    let _ = app.emit(events::LIBRARY_CHANGED, serde_json::json!({ "game": game }));
    Ok(picked)
}
