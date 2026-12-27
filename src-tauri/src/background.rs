//! The tray icon, there from the start until gachamod quits, and gachamod in the background: running with no window,
//! only that icon. The main window's WebView2 is closed then,
//! so gachamod uses almost no memory or CPU, while the menu over the game, its hotkeys, automatic reloads, downloads,
//! play time and updates keep going (they all live in this process, not the window).
//!
//! - Closing the window keeps gachamod in the background or quits, as setting "app.background" says ("1" keep, "0"
//!   quit). Unset it quits too: closing never asks. The next start then says once, in a message, that it could stay
//!   (src/shell/trayTip.ts, "app.closed"). While a game runs whose skin menu or live switching needs gachamod, unset
//!   means in the background until that game closes, and the tray icon says so.
//! - Quickstart (`gachamod://play`) starts the game without the window: the window is made hidden so its page can run
//!   Play, then closed a few seconds after the game is up. When the game closes gachamod stays in the background, or
//!   quits when "app.background" is "0". "quickstart.open" ("1") opens the window instead, as before.
//! - Anything that needs the player (a question before the game starts, a game that didn't start, the menu over the
//!   game handing over a page, the tray's Open gachamod) brings the window back.
//! - `--background` (an update installed in the background starts the new version with it, and so does the command line)
//!   starts with no window.
//! - The command line (cli.rs) needs the window's page too: it's made hidden when there's no window, and closed again
//!   half an hour after the last command.
//!
//! Owner: SYSTEM area.

use crate::Opened;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use gacha_core::model::events;

/// Start with no window, only the tray icon.
pub const BACKGROUND_ARG: &str = "--background";
/// "1": closing the window keeps gachamod in the background; "0", or unset: it quits.
const KEEP: &str = "app.background";
/// The tray menu's words, which the window saves in its language: {"open": .., "play": .., "quit": ..}.
const TRAY_LABELS: &str = "tray.labels";
const TRAY: &str = "gachamod";
/// "1" once the window was closed without a choice.
const CLOSED: &str = "app.closed";

/// No game this long after a hidden quickstart: the window comes up, so gachamod is never left waiting unseen.
const NO_GAME_AFTER: Duration = Duration::from_secs(120);
/// A game that closes may be starting again (a launcher or Steam restarting it): gachamod waits this long first.
const AFTER_GAME: Duration = Duration::from_secs(15);
/// The hidden window has done its job this long after the game is up, and closes.
const DONE_AFTER_START: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Background {
    /// The main window is hidden because quickstart started a game through it, and nothing has shown it since.
    hidden: AtomicBool,
    /// The main window was closed and gachamod keeps running, with only the tray icon.
    away: AtomicBool,
    /// A game started since the window went hidden.
    ran: AtomicBool,
    /// The main window is being made again.
    making: AtomicBool,
    /// The main window is being made, or its page hasn't asked for what it was opened with yet: links go to
    /// `Pending` rather than an event nobody hears.
    loading: AtomicBool,
    /// The tray icon is up, or being put up.
    tray: AtomicBool,
    /// The window was closed while a game needed gachamod, without a choice about closing: it quits after the game.
    for_game: AtomicBool,
}

fn st(app: &AppHandle) -> tauri::State<'_, Background> { app.state::<Background>() }

fn main(app: &AppHandle) -> Option<tauri::WebviewWindow> { app.get_webview_window("main") }

/// The window's thread asks here (its close button, the tray), so a busy database holds it for a moment at most: then it's as it was the last
/// time.
fn setting(app: &AppHandle, key: &str) -> Option<String> {
    static LAST: std::sync::Mutex<Vec<(String, Option<String>)>> = std::sync::Mutex::new(Vec::new());
    let s = app.try_state::<crate::state::AppState>()?;
    let now = gacha_core::db::within(&s.db, BUSY).map(|d| d.setting(key).ok().flatten());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let at = last.iter().position(|(k, _)| k == key);
    match (now, at) {
        (Some(v), Some(i)) => { last[i].1 = v.clone(); v }
        (Some(v), None) => { last.push((key.into(), v.clone())); v }
        (None, i) => i.and_then(|i| last[i].1.clone()),
    }
}
/// How long the window's thread waits for the database.
const BUSY: std::time::Duration = std::time::Duration::from_millis(400);

fn keep(app: &AppHandle) -> Option<bool> {
    match setting(app, KEEP).as_deref() { Some("1") => Some(true), Some("0") => Some(false), _ => None }
}

/// gachamod stays in the background once it has no window to show (unset counts as yes).
fn keeps_running(app: &AppHandle) -> bool { keep(app) != Some(false) }

/// gachamod runs with no window on screen: hidden for a quickstart, or in the background.
pub fn windowless(app: &AppHandle) -> bool {
    let b = st(app);
    b.away.load(Ordering::SeqCst) || b.hidden.load(Ordering::SeqCst)
}

/// The main window went away because gachamod moved to the background, not because it should quit.
pub fn away(app: &AppHandle) -> bool { st(app).away.load(Ordering::SeqCst) }

/// In the background with nothing going on: no window, no game, no download. A downloaded update can install now.
pub fn idle(app: &AppHandle) -> bool {
    away(app) && main(app).is_none() && gacha_core::launch::running_games().is_empty() && at_rest(app)
}

// ── starting ──

/// `gachamod://play`, `gachamod://play/zzz`, and the same through the desktop quickstarts' own scheme
/// (`quickstart.gachamod://play`, gacha-core shortcuts.rs). The same links screens/home/quickstart.ts takes.
fn is_play_link(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    let u = u.strip_prefix("quickstart.").unwrap_or(&u);
    let Some(rest) = u.strip_prefix("gachamod://play") else { return false };
    if rest.is_empty() { return true; }
    rest.strip_prefix('/').is_some_and(|id| id.trim_end_matches('/').chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// This start only carries quickstart links, and the setting leaves the window closed.
pub fn quiet_start(db: &gacha_core::db::Shared, opened: &[Opened]) -> bool {
    !opened.is_empty()
        && opened.iter().all(|o| matches!(o, Opened::Link { url } if is_play_link(url)))
        && gacha_core::db::within(db, BUSY).and_then(|d| d.setting("quickstart.open").ok().flatten()).as_deref() != Some("1")
}

/// The first window's page hasn't asked for what gachamod started with yet.
pub fn starting(app: &AppHandle) { st(app).loading.store(true, Ordering::SeqCst); }

/// Started for a quickstart with the window hidden (the window is made, hidden, by the caller).
pub fn started_hidden(app: &AppHandle) {
    gacha_core::logs::info("Quickstart: starting the game without the window");
    hide_for_game(app);
}

/// Started with `--background`: no window, only the tray icon.
pub fn started_away(app: &AppHandle) {
    gacha_core::logs::info("Started in the background");
    st(app).away.store(true, Ordering::SeqCst);
    tray_on(app);
}

/// The window is (being) made hidden to start a game: show it if no game starts within two minutes.
fn hide_for_game(app: &AppHandle) {
    not_for_game(app);
    let b = st(app);
    b.hidden.store(true, Ordering::SeqCst);
    b.away.store(false, Ordering::SeqCst);
    b.ran.store(false, Ordering::SeqCst);
    tray_on(app);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(NO_GAME_AFTER);
        let b = st(&app);
        if b.hidden.load(Ordering::SeqCst) && !b.ran.load(Ordering::SeqCst) {
            gacha_core::logs::warn("No game started two minutes after quickstart: showing the window");
            show(&app);
        }
    });
}

/// A second start (a link, a file, a shortcut) or the tray's Quickstart, with what it carries.
pub fn second_start(app: &AppHandle, opened: Vec<Opened>) {
    let quiet = app.try_state::<crate::state::AppState>().is_some_and(|s| quiet_start(&s.db, &opened));
    if main(app).is_none() {
        // in the background: the window that opens now picks these up when its page starts
        crate::pending(app, opened);
        if quiet { hide_for_game(app); make_window(app); } else { show(app); }
        return;
    }
    // quickstart while gachamod runs: only the game comes up, unless the setting opens gachamod too
    if !quiet { show(app); }
    deliver(app, opened);
}

/// Hand links and files to the window's page, or keep them for it while it loads.
fn deliver(app: &AppHandle, opened: Vec<Opened>) {
    if st(app).loading.load(Ordering::SeqCst) { crate::pending(app, opened); } else { crate::hand_to_ui(app, opened); }
}

/// The window's page asked for what it was opened with: from now on it hears events.
pub fn page_ready(app: &AppHandle) {
    st(app).loading.store(false, Ordering::SeqCst);
    for t in std::mem::take(&mut *HELD.lock().unwrap_or_else(|e| e.into_inner())) { let _ = app.emit(events::TOAST, t); }
}

/// Messages from while there was no window to show them.
static HELD: std::sync::Mutex<Vec<serde_json::Value>> = std::sync::Mutex::new(Vec::new());

/// A message for the player: now, or once the window is there again. One window does what an install still needs (turning the mod on,
/// loading it): the menu over the game for what was downloaded there (`menu`, from the runner) and while gachamod's own window is
/// closed, and that window for the rest. `menu` tells the pages which.
pub fn say<R: tauri::Runtime>(app: &AppHandle<R>, mut toast: serde_json::Value) {
    let here = app.get_webview_window("main").is_some() && !app.state::<Background>().loading.load(Ordering::SeqCst);
    let menu = crate::overlay::listens(app) && whose(&toast, here, crate::overlay::shows(app));
    if let Some(t) = toast.as_object_mut() { if menu { t.insert("menu".into(), true.into()); } else { t.remove("menu"); } }
    if here || menu { let _ = app.emit(events::TOAST, toast); return; }
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    hold(&mut held, toast);
}

/// The newest few, each once. All of the installs: their mods go on when the window hears of them.
fn hold(held: &mut Vec<serde_json::Value>, toast: serde_json::Value) {
    held.retain(|t| *t != toast);
    held.push(toast);
    let words = |t: &serde_json::Value| t["installed"].as_array().is_none_or(|l| l.is_empty());
    let mut over = held.iter().filter(|t| words(t)).count().saturating_sub(8);
    held.retain(|t| !words(t) || over == 0 || { over -= 1; false });
}

/// The menu over the game takes this message. `here`: gachamod's own window is there, `shows`: the menu is open.
fn whose(toast: &serde_json::Value, here: bool, shows: bool) -> bool {
    let installed = !toast["open"].is_null() && toast["bad"] != true;
    // with the menu closed only an install goes there, since its mod still has to go on. Anything else waits for the window
    (installed || shows) && (!here || toast["menu"] == true)
}

/// The command line needs the window's page (cli.rs): made hidden when there is no window. Asked again and again until
/// the page answers.
pub fn page_unseen(app: &AppHandle) {
    let b = st(app);
    if main(app).is_some() || b.making.load(Ordering::SeqCst) { return; }
    b.hidden.store(true, Ordering::SeqCst);
    b.away.store(false, Ordering::SeqCst);
    b.ran.store(false, Ordering::SeqCst);
    tray_on(app);
    make_window(app);
    crate::cli::close_later(app);
}
/// The page is there with nobody looking at it.
pub fn unseen(app: &AppHandle) -> bool { st(app).hidden.load(Ordering::SeqCst) }
/// The command line is done with it: back to the background, or quit when gachamod isn't meant to stay there.
pub fn unseen_done(app: &AppHandle) { if keeps_running(app) { go_away(app) } else { app.exit(0) } }

/// Something for the window's page that must arrive even if the window has to be made first (the menu over the game
/// handing over a page): the window comes up with it.
pub fn show_with(app: &AppHandle, item: Opened) {
    if main(app).is_none() || st(app).loading.load(Ordering::SeqCst) { crate::pending(app, vec![item]); show(app); return; }
    show(app);
    crate::hand_to_ui(app, vec![item]);
}

// ── the window ──

/// Make the main window again, off the calling thread (WebView2 can't be made inside an event handler or a command).
/// It shows at once, with the first screen (firstscreen.rs), unless it is made for a quickstart.
fn make_window(app: &AppHandle) {
    let b = st(app);
    if main(app).is_some() || b.making.swap(true, Ordering::SeqCst) { return; }
    b.loading.store(true, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let made = crate::open_main(&app, !st(&app).hidden.load(Ordering::SeqCst));
        let b = st(&app);
        b.making.store(false, Ordering::SeqCst);
        match made {
            Ok(w) if b.away.load(Ordering::SeqCst) => { let _ = w.destroy(); }
            Ok(w) if !b.hidden.load(Ordering::SeqCst) => {
                crate::fit_to_screen(&w);
                let _ = w.show();
                let _ = w.set_focus();
            }
            Ok(_) => {}
            Err(e) => {
                gacha_core::logs::error(format!("The window didn't open: {e}"));
                b.loading.store(false, Ordering::SeqCst);
            }
        }
    });
}

/// Bring the main window up and to the front, making it again when gachamod was in the background. After a hidden
/// start it gets its size for the screen first.
pub fn show(app: &AppHandle) {
    not_for_game(app);
    let b = st(app);
    b.away.store(false, Ordering::SeqCst);
    let was_hidden = b.hidden.swap(false, Ordering::SeqCst);
    let Some(w) = main(app) else { make_window(app); return };
    if was_hidden { crate::fit_to_screen(&w); }
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

/// Close the window and keep running with the tray icon. The window's WebView2 goes with it.
fn go_away(app: &AppHandle) {
    let b = st(app);
    b.hidden.store(false, Ordering::SeqCst);
    b.away.store(true, Ordering::SeqCst);
    b.loading.store(false, Ordering::SeqCst);
    let app = app.clone();
    // off the window's own event handler
    std::thread::spawn(move || {
        tray_on(&app);
        // the command line may be in the middle of something the page does for it
        if crate::cli::busy(&app) {
            if let Some(w) = main(&app) { let _ = w.hide(); }
            crate::cli::wait_quiet(&app);
            if !away(&app) { return; }
        }
        if let Some(w) = main(&app) { let _ = w.destroy(); }
        gacha_core::logs::info("Running in the background");
        settle(&app);
    });
}

/// In the background with nothing going on: a downloaded update installs now (and starts again in the background).
fn settle(app: &AppHandle) {
    if idle(app) { crate::commands::app::install_in_background(app); }
}

fn quit(app: &AppHandle) {
    gacha_core::logs::info("Quit from the tray");
    app.exit(0);
}

/// The window's close button or Alt+F4, or (`by_game`) Close gachamod when the game starts, after which the menu over the game has to go on
/// working unless the player chose to quit.
pub fn close(app: &AppHandle, by_game: bool) {
    let keep = keep(app);
    if keep == Some(true) || (by_game && keep.is_none()) { go_away(app); return; }
    if let Some(game) = keep.is_none().then(|| needed_by(app)).flatten() {
        gacha_core::logs::info(format!("Closed while {game} runs: staying for its skin menu until it closes"));
        st(app).for_game.store(true, Ordering::SeqCst);
        tray_on(app);
        tray_says(app, Some(game));
        go_away(app);
        return;
    }
    if keep.is_none() {
        if let Some(s) = app.try_state::<crate::state::AppState>() { if let Some(db) = gacha_core::db::within(&s.db, BUSY) { let _ = db.set_setting(CLOSED, "1"); } }
    }
    app.exit(0);
}

// ── games ──

/// The running game whose skin menu or live switching works only while gachamod runs.
fn needed_by(app: &AppHandle) -> Option<&'static str> {
    let running = gacha_core::launch::running_games();
    if running.is_empty() { return None; }
    let s = app.try_state::<crate::state::AppState>()?;
    let db = gacha_core::db::within(&s.db, BUSY)?;
    running.into_iter().find(|g| gacha_core::launch::loaded::needs_gachamod(&db, g))
}

/// The window is back, or a game starts through it: gachamod isn't only there for the running game any more.
fn not_for_game(app: &AppHandle) { if st(app).for_game.swap(false, Ordering::SeqCst) { tray_says(app, None); } }

/// Nothing would be cut short by quitting now: no download, and no mods being moved or written.
fn at_rest(app: &AppHandle) -> bool {
    if gacha_core::progress::busy() { return false; }
    let Some(s) = app.try_state::<crate::state::AppState>() else { return true };
    let downloading = crate::runner::lk(&s.queue).items.iter().any(|i| i.state.active());
    !downloading
}

/// A game started or stopped. Without a window, the hidden one closes once the game is up, and when the last game
/// closes (and stays closed) gachamod stays in the background or quits.
pub fn on_game_state(app: &AppHandle, running: bool) {
    let b = st(app);
    if running {
        if !b.hidden.load(Ordering::SeqCst) { return; }
        b.ran.store(true, Ordering::SeqCst);
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(DONE_AFTER_START);
            if st(&app).hidden.load(Ordering::SeqCst) && !gacha_core::launch::running_games().is_empty() { go_away(&app); }
        });
        return;
    }
    if !windowless(app) { return; }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(AFTER_GAME);
        crate::cli::wait_quiet(&app);
        while st(&app).for_game.load(Ordering::SeqCst) && !at_rest(&app) { std::thread::sleep(Duration::from_secs(5)); }
        if !windowless(&app) || !gacha_core::launch::running_games().is_empty() { return; }
        if !keeps_running(&app) || st(&app).for_game.load(Ordering::SeqCst) {
            gacha_core::logs::info("The game closed and gachamod wasn't told to stay in the background: quitting");
            app.exit(0);
        } else if st(&app).hidden.load(Ordering::SeqCst) {
            go_away(&app);
        } else {
            settle(&app);
        }
    });
}

// ── the tray icon ──

/// The icon's menu, in the words the window saved last: Open gachamod, Quickstart, Quit gachamod.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let words: serde_json::Value = setting(app, TRAY_LABELS).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let word = |k: &str, fallback: &str| words.get(k).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or(fallback).to_string();
    MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("open", word("open", "Open gachamod")).build(app)?)
        .item(&MenuItemBuilder::with_id("play", word("play", "Quickstart")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("quit", word("quit", "Quit gachamod")).build(app)?)
        .build()
}

/// What pointing at the icon says: gachamod, or why it stays without a window ({game} in the window's words, "tray.labels").
fn tray_says(app: &AppHandle, game: Option<&str>) {
    let words: serde_json::Value = setting(app, TRAY_LABELS).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let tip = game.map_or_else(|| "gachamod".to_string(), |id| {
        let name = words["names"][id].as_str().or_else(|| gacha_core::games::def(id).map(|g| g.name)).unwrap_or(id);
        words["stays"].as_str().filter(|s| s.contains("{game}")).unwrap_or("gachamod is here for the skin menu in {game}, and closes with the game").replace("{game}", name)
    });
    if let Some(t) = app.tray_by_id(TRAY) { let _ = t.set_tooltip(Some(tip)); }
}

/// Put the icon up, once. Click: open gachamod, or bring its window to the front.
fn tray_on(app: &AppHandle) {
    if st(app).tray.swap(true, Ordering::SeqCst) { return; }
    let built = (|| -> tauri::Result<()> {
        let menu = tray_menu(app)?;
        let mut tray = TrayIconBuilder::with_id(TRAY).tooltip("gachamod").menu(&menu).show_menu_on_left_click(false)
            .on_menu_event(|app, e| match e.id().as_ref() {
                "open" => show(app),
                "play" => second_start(app, vec![Opened::Link { url: gacha_core::shortcuts::PLAY_LINK.into() }]),
                "quit" => quit(app),
                _ => {}
            })
            .on_tray_icon_event(|tray, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { show(tray.app_handle()); }
            });
        if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
        tray.build(app)?;
        Ok(())
    })();
    if let Err(e) = built {
        st(app).tray.store(false, Ordering::SeqCst);
        gacha_core::logs::warn(format!("The tray icon didn't show: {e}"));
    }
}

/// A start with a window: the icon comes once the opening is over, so it never holds the window's thread during it.
/// On Linux only the background puts it up: there the library behind it can be missing.
pub fn tray_later(app: &AppHandle) {
    if !cfg!(windows) { return; }
    let app = app.clone();
    crate::start::later("tray", move || tray_on(&app));
}

// ── commands ──

/// The window saved the icon's words (another language): an icon that is up gets them now.
#[tauri::command]
pub fn app_tray_words(app: AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY) else { return };
    if let Err(e) = tray_menu(&app).and_then(|m| tray.set_menu(Some(m))) { gacha_core::logs::warn(format!("The tray icon kept its old words: {e}")); }
}

/// The UI needs the player (a question, a game that didn't start): show the window.
#[tauri::command]
pub fn app_show(app: AppHandle) { show(&app); }

/// Close the window: `by_game`, because the game starts.
#[tauri::command]
pub fn app_close(app: AppHandle, by_game: bool) { close(&app, by_game); }


#[cfg(test)]
mod tests {
    use super::{hold, is_play_link, whose};

    #[test]
    fn installs_wait_for_the_window_however_many() {
        let mut held = Vec::new();
        for n in 0..12 { hold(&mut held, serde_json::json!({ "text": format!("Installed {n}"), "installed": [n.to_string()] })); hold(&mut held, serde_json::json!({ "text": format!("Note {n}") })); }
        let texts: Vec<&str> = held.iter().map(|t| t["text"].as_str().unwrap()).collect();
        assert_eq!(texts.iter().filter(|t| t.starts_with("Installed")).count(), 12);
        assert_eq!(texts.iter().filter(|t| t.starts_with("Note")).copied().collect::<Vec<_>>(), (4..12).map(|n| format!("Note {n}")).collect::<Vec<_>>());
    }

    /// An install that no window takes leaves its mod off until gachamod is opened again.
    #[test]
    fn every_install_has_one_window() {
        let msg = |menu: bool| serde_json::json!({ "text": "Installed Coat", "bad": false, "open": { "game": "ef", "modId": "m1" }, "installed": ["m1"], "menu": menu });
        let failed = serde_json::json!({ "text": "Couldn't download Coat", "bad": true });
        // both windows: by where it was downloaded, also with the menu closed again
        assert!(whose(&msg(true), true, true) && whose(&msg(true), true, false) && !whose(&msg(false), true, true) && !whose(&failed, true, true));
        // one that failed: where it was pressed, while somebody looks there
        let failed_there = serde_json::json!({ "text": "Couldn't download Coat", "bad": true, "menu": true });
        assert!(whose(&failed_there, true, true) && !whose(&failed_there, true, false));
        // gachamod's own window is closed
        assert!(whose(&msg(false), false, false) && whose(&msg(true), false, true));
        // what only has to be read waits for a window somebody looks at
        assert!(whose(&failed, false, true) && !whose(&failed, false, false));
    }

    #[test]
    fn play_links() {
        assert!(is_play_link("gachamod://play"));
        assert!(is_play_link("gachamod://play/"));
        assert!(is_play_link("GACHAMOD://play/zzz"));
        assert!(is_play_link("gachamod://play/zzz/"));
        assert!(is_play_link("quickstart.gachamod://play"));
        assert!(is_play_link("quickstart.gachamod://play/zzz"));
        assert!(!is_play_link("quickstart.gachamod://mod/123"));
        assert!(!is_play_link("gachamod://play/zzz/x"));
        assert!(!is_play_link("gachamod://playlist"));
        assert!(!is_play_link("gachamod://mod/123"));
    }
}
