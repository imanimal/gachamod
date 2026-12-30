//! Tauri shell: window setup, links and files handed to the app, and the command list. All file and mod logic lives in
//! `gacha-core`. Commands are grouped by area (docs/spec.md); an area adds its new commands only inside its own block.

mod background;
mod cli;
mod commands;
mod drag;
mod firstscreen;
mod hotkeys;
mod keymenu;
mod overlay;
#[cfg(windows)]
mod own_setup;
mod pace;
mod render;
mod runner;
mod start;
mod state;

use gacha_core::model::events;
use tauri::{Emitter, Manager};

/// A link or file the app was started with or handed (a second start passes its arguments here), or a page the
/// menu over the game handed over (`Go`, overlay.rs) while the window was closed.
#[derive(Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Opened {
    Link { url: String },
    File { path: String },
    Go { game: String, route: Option<serde_json::Value>, ai: Option<serde_json::Value> },
    /// What the player has to know about this start, and the file it is about.
    Note { text: String, file: std::path::PathBuf },
}

fn opened_from_args<I: IntoIterator<Item = String>>(args: I) -> Vec<Opened> {
    args.into_iter().skip(1).filter_map(|a| {
        let lower = a.to_ascii_lowercase();
        // gachamod's own links first: a 1-click link can end in the archive's name ("gachamod:https://.../x.zip") or
        // come percent-encoded (no "://" left in it)
        if lower.starts_with("gachamod:") { Some(Opened::Link { url: a }) }
        // a pack opens its importer; an archive (Open with, or a path on the command line) installs into the current game
        else if [".gmod", ".gachamod", ".zip", ".7z", ".rar"].iter().any(|x| lower.ends_with(x)) { Some(Opened::File { path: a }) }
        else if lower.contains("://") && !lower.starts_with("http") { Some(Opened::Link { url: a }) }
        else { None }
    }).collect()
}

fn hand_to_ui(app: &tauri::AppHandle, items: Vec<Opened>) {
    for o in items {
        match &o {
            Opened::Link { url } => { let _ = app.emit(events::DEEP_LINK, serde_json::json!({ "url": url })); }
            Opened::File { path } => { let _ = app.emit(events::OPEN_FILE, serde_json::json!({ "path": path })); }
            Opened::Go { game, route, ai } => { let _ = app.emit_to("main", overlay::GO, serde_json::json!({ "game": game, "route": route, "ai": ai })); }
            Opened::Note { text, file } => { let _ = app.emit(events::TOAST, serde_json::json!({ "text": text, "bad": true, "reveal": file })); }
        }
    }
}

/// Keep these for the main window's page, which asks once it starts (`startup_opened`).
fn pending(app: &tauri::AppHandle, items: Vec<Opened>) {
    if let Some(p) = app.try_state::<Pending>() { p.0.lock().unwrap_or_else(|e| e.into_inner()).extend(items); }
}

/// A screen smaller than the first window's size (1366x768 at 125%, a handheld) gets the window maximized, so the
/// bottom of the sidebar (Play) is never under the taskbar or past the screen's edge.
fn fit_to_screen(w: &tauri::WebviewWindow) {
    let (Ok(Some(m)), Ok(size)) = (w.current_monitor(), w.outer_size()) else { return };
    let area = m.work_area().size;
    if size.width > area.width || size.height > area.height { let _ = w.maximize(); }
}
/// `fit_to_screen`'s question for a window that isn't made yet, on the main screen.
fn too_big(app: &tauri::AppHandle, conf: &tauri::utils::config::WindowConfig) -> bool {
    let Ok(Some(m)) = app.primary_monitor() else { return false };
    let (area, k) = (m.work_area().size, m.scale_factor());
    conf.width * k > area.width as f64 || conf.height * k > area.height as f64
}

/// Browser flags as this run started with them: hardware acceleration (setting "app.gpu", Settings > Appearance),
/// WebView2's own log (`--browser-log`) and the size of each cache (`storage::window_cache_flag` of the window cache
/// limit, Settings > Storage; None lets WebView2 pick). The windows that share the app's WebView2 folder (the main
/// window, the menu over a game) must all start with the same flags, so a change counts from the next start.
#[derive(Clone, Copy)]
pub struct Flags { pub gpu: bool, pub log: bool, pub cache: Option<u64> }

impl Flags {
    pub fn of<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Flags { app.try_state::<Flags>().map_or(Flags { gpu: true, log: false, cache: None }, |f| *f) }
}

/// Start gachamod with this to turn hardware acceleration off, for a window that draws black and can't reach
/// Settings. A copy already running saves it and starts again.
const NO_GPU_ARG: &str = "--disable-gpu";
/// What a window shows until its page draws. A webview is white by itself, and nobody gets a white window in the face.
pub(crate) const UNDER_THE_PAGE: tauri::window::Color = tauri::window::Color(0x0c, 0x0e, 0x13, 0xff);

/// Start gachamod with this and WebView2 writes its own log, chrome_debug.log, in its folder. WebView2 opens a
/// console window for it, so it is never on otherwise.
const BROWSER_LOG_ARG: &str = "--browser-log";

/// Hardware acceleration is on unless "app.gpu" is "0". `turn_off` saves it off first.
fn gpu_setting(db: &gacha_core::db::Shared, turn_off: bool) -> bool {
    let Ok(d) = db.lock() else { return !turn_off };
    if turn_off {
        let _ = d.set_setting("app.gpu", "0");
        gacha_core::logs::info("Hardware acceleration turned off by --disable-gpu");
    }
    d.setting("app.gpu").ok().flatten().as_deref() != Some("0")
}

/// WebView2 flags for every window. Passing any replaces wry's own, so those are repeated. WebView2 stops drawing a
/// window it thinks other windows cover, and with more than one monitor it can get that wrong and leave the window
/// black until the mouse moves over it, so that check is off. With hardware acceleration off, it also draws without
/// the graphics card. `log` (`--browser-log`) has WebView2 write chrome_debug.log in its folder. `cache` caps each of
/// WebView2's caches, in bytes.
pub fn browser_args(f: Flags) -> String {
    let mut a = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion");
    if !f.gpu { a.push_str(" --disable-gpu --disable-gpu-compositing"); }
    if f.log { a.push_str(" --enable-logging --v=0"); }
    if let Some(n) = f.cache { a.push_str(&format!(" --disk-cache-size={n}")); }
    a
}

pub fn browser_flags<'a, R: tauri::Runtime, M: Manager<R>>(b: tauri::WebviewWindowBuilder<'a, R, M>, f: Flags) -> tauri::WebviewWindowBuilder<'a, R, M> {
    let b = b.additional_browser_args(&browser_args(f));
    // TESTING: a sandbox copy's windows keep their own WebView2 profile, apart from the real copy's
    match gacha_core::sandbox::webview_dir() { Some(d) => b.data_directory(d), None => b }
}

/// The main window (tauri.conf.json, "create": false), made here so its browser flags can follow the setting.
/// `visible` false: made hidden, for a quickstart that only starts the game, or to show once it's there
/// (background.rs). Closing it goes through `background::close`; it going away ends gachamod unless gachamod moved to
/// the background. Until its page is ready it shows the first screen (firstscreen.rs).
fn main_window(app: &tauri::AppHandle, flags: Flags, visible: bool) -> tauri::Result<tauri::WebviewWindow> {
    let Some(conf) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() else {
        return Err(tauri::Error::WindowNotFound);
    };
    #[cfg(windows)]
    let first = app.try_state::<state::AppState>().and_then(|s| {
        let lang = s.db.lock().ok().and_then(|d| d.setting("ui.lang").ok().flatten());
        firstscreen::over_main(&s.data_dir, lang.as_deref())
    });
    let mut tries = 0;
    loop {
        let b = browser_flags(tauri::WebviewWindowBuilder::from_config(app, &conf)?, flags).background_color(UNDER_THE_PAGE).visible(visible)
            // in its place from the first moment (a hidden one gets its size when it's shown, background.rs)
            .maximized(visible && too_big(app, &conf))
            .on_page_load(|w, e| if w.label() == "main" { match e.event() { tauri::webview::PageLoadEvent::Started => { cli::page_gone(w.app_handle()); start::mark("page asked for"); } tauri::webview::PageLoadEvent::Finished => start::mark("page loaded") } });
        #[cfg(windows)]
        let b = if first.is_some() { b.initialization_script(firstscreen::PAGE) } else { b };
        // TESTING: the taskbar tells a sandbox copy from the real one
        let b = if gacha_core::sandbox::on() { b.title("gachamod (sandbox)") } else { b };
        match b.build() {
            Ok(w) => {
                start::mark("WebView2");
                render::watch_window(&w);
                render::hook_webview(&w);
                keymenu::off(&w);
                let handle = app.clone();
                w.on_window_event(move |e| match e {
                    tauri::WindowEvent::CloseRequested { api, .. } => { api.prevent_close(); background::close(&handle, false); }
                    tauri::WindowEvent::Destroyed => { cli::page_gone(&handle); if !background::away(&handle) { handle.exit(0); } }
                    _ => {}
                });
                return Ok(w);
            }
            // right after Restart, the closing copy's WebView2 may still run with the other setting for a moment
            Err(e) if tries < 4 && app.get_webview_window("main").is_none() => {
                tries += 1;
                gacha_core::logs::warn(format!("The window didn't open ({e}), trying again"));
                std::thread::sleep(std::time::Duration::from_millis(1000));
            }
            Err(e) => return Err(e),
        }
    }
}

/// The main window made again after gachamod ran in the background.
fn open_main(app: &tauri::AppHandle, visible: bool) -> tauri::Result<tauri::WebviewWindow> { main_window(app, Flags::of(app), visible) }

/// What the app was started with, for the UI to pick up once it is listening.
#[tauri::command]
fn startup_opened(app: tauri::AppHandle, st: tauri::State<'_, Pending>) -> Vec<Opened> {
    background::page_ready(&app);
    std::mem::take(&mut *st.0.lock().unwrap_or_else(|e| e.into_inner()))
}

#[derive(Default)]
struct Pending(std::sync::Mutex<Vec<Opened>>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    // SYSTEM: Linux. WebKitGTK's DMA-BUF renderer leaves the window blank with some NVIDIA drivers, and its older
    // path draws everywhere. Set before the first window; a value the user set stays.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1"); }
    // started again as administrator: wait for the copy that asked to be gone
    gacha_core::devtools::after_restart(&std::env::args().collect::<Vec<_>>());
    // a start that isn't an administrator's while an administrator's copy runs: hand that copy the link or file and
    // quit (Windows hides it from the single-instance check)
    // TESTING: a sandbox copy (gacha_core::sandbox) runs beside the real one, so it skips both single-instance checks:
    // it neither hands its start to the real copy nor takes the real copy's place
    let sandbox = gacha_core::sandbox::on();
    if !sandbox && gacha_core::devtools::hand_to_elevated_copy(&context.config().identifier) { return; }
    let builder = tauri::Builder::default();
    let builder = if sandbox { builder } else { builder
        // a second start (a gachamod:// link, a double-clicked .gachamod) hands its arguments here and exits
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // SYSTEM: gachamod.exe --disable-gpu while it runs: saved, and gachamod starts again without it
            if argv.iter().any(|a| a == NO_GPU_ARG) && app.try_state::<Flags>().is_some_and(|f| f.gpu) {
                if let Some(st) = app.try_state::<state::AppState>() { gpu_setting(&st.db, true); }
                gacha_core::logs::quitting();
                app.restart();
            }
            // SYSTEM: an update's new version starting in the background while this copy still runs: nothing to do
            if argv.iter().any(|a| a == background::BACKGROUND_ARG) { return; }
            background::second_start(app, opened_from_args(argv));
        })) };
    builder
        .plugin(tauri_plugin_dialog::init())
        // SYSTEM: gachamod's own updates (commands/app.rs)
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(commands::app::Updates::default())
        .plugin(hotkeys::plugin())
        .manage(hotkeys::Held::default())
        .manage(overlay::Showing::default())
        .manage(Pending::default())
        .manage(background::Background::default())
        .manage(cli::Cli::default())
        // EXTENSIONS: extension pages and their files (http://gmext.localhost/<id>/<file> on Windows)
        .register_asynchronous_uri_scheme_protocol("gmext", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || responder.respond(commands::extensions::serve(&app, &req)));
        })
        // From here to the window: only what the window needs. After it, nothing on this thread may wait for the database,
        // a file or the registry: WebView2 asks this thread for the page and everything on it (start.rs)
        .setup(|app| {
            start::mark("setup");
            #[cfg(windows)]
            firstscreen::thread();
            // GACHAMOD_DATA moves the app's own data (database, trash, downloads) elsewhere: a portable copy or a test run.
            // TESTING: a sandbox copy keeps it in `<sandbox>/data` whatever GACHAMOD_DATA says
            let data_dir = match (gacha_core::sandbox::data_dir(), std::env::var_os("GACHAMOD_DATA")) {
                (Some(d), _) => d,
                (None, Some(d)) if !d.is_empty() => std::path::PathBuf::from(d),
                _ => app.path().app_data_dir()?,
            };
            // SYSTEM: gachamod's own log, and a crash file for every panic
            let logs_dir = gacha_core::logs::init(&data_dir);
            gacha_core::logs::catch_panics(env!("CARGO_PKG_VERSION"));
            gacha_core::logs::started(&format!("{} (build {})", gacha_core::APP_VERSION, gacha_core::BUILD));
            // SYSTEM: Reset gachamod left a note: start over before anything opens the database
            match gacha_core::reset::finish(&data_dir) {
                Ok(Some(old)) => gacha_core::logs::info(format!("Started over. The old data is in {}", old.display())),
                Ok(None) => {}
                Err(e) => gacha_core::logs::error(format!("Couldn't start over: {e}")),
            }
            if !gacha_core::sandbox::on() { gacha_core::devtools::accept_hand_offs(&app.config().identifier); }
            let (state, damaged) = state::AppState::new(data_dir)?;
            start::mark("database");
            // SYSTEM: a loader folder picked wrongly in an older version (games.rs)
            if let Ok(d) = state.db.lock() {
                if let Err(e) = gacha_core::games::mend(&d) { gacha_core::logs::warn(format!("Couldn't check the mod loader folders: {e}")); }
            }
            // SYSTEM: Linux, the user's own command for starting Windows programs (wine.rs)
            gacha_core::wine::set_custom_runner(state.db.lock().ok().and_then(|d| d.setting(gacha_core::wine::RUNNER_SETTING).ok().flatten()));
            // SYSTEM: a language picked in gachamod setup becomes the Language setting
            commands::system::adopt_setup_lang(&state);
            // SYSTEM: the window opens once hardware acceleration is known, before anything else can open one
            let gpu = gpu_setting(&state.db, std::env::args().any(|a| a == NO_GPU_ARG));
            // SYSTEM: the rendering log (render.rs) watches the windows from the moment they open
            gacha_core::render_log::init(&logs_dir, render::setting(&state.db));
            let log = std::env::args().any(|a| a == BROWSER_LOG_ARG);
            let cache_limit = state.db.lock().ok().and_then(|d| gacha_core::storage::window_cache_limit(&d));
            let flags = Flags { gpu, log, cache: cache_limit.map(gacha_core::storage::window_cache_flag) };
            // SYSTEM: a quickstart start keeps the window hidden while it starts the game, and --background (an
            // update installed in the background) starts with no window at all (background.rs)
            let opened = opened_from_args(std::env::args());
            let away = std::env::args().any(|a| a == background::BACKGROUND_ARG);
            let hidden = !away && background::quiet_start(&state.db, &opened);
            app.manage(state);
            // the console (src/dev/console) shows the log as it's written
            let logs_to = app.handle().clone();
            gacha_core::logs::set_sink(move |level, text| { let _ = logs_to.emit(events::APP_LOG, serde_json::json!({ "level": level.name(), "text": text })); });
            app.manage(flags);
            // INGAME: the menus' pictures are drawn after the opening ("menus" below), not by the page's first scan
            gacha_core::live::draw_later();
            *app.state::<Pending>().0.lock().unwrap() = damaged.map(|(text, file)| Opened::Note { text, file }).into_iter().chain(opened).collect();
            runner::start(app.handle().clone());
            if away {
                background::started_away(app.handle());
            } else {
                background::starting(app.handle());
                main_window(app.handle(), flags, !hidden)?;
                if hidden { background::started_hidden(app.handle()); } else { background::tray_later(app.handle()); }
            }
            // SYSTEM: the command line (gachamod-cli)
            cli::start(app.handle().clone());
            let sys = app.handle().clone();
            start::later("system", move || render::write_system(&sys, flags));
            render::start(app.handle().clone());
            // SYSTEM: a window cache over its limit (Settings > Storage) is trimmed at the next start. Measured once,
            // a minute in and off the main thread, so the start isn't slowed by it
            if cache_limit.is_some() {
                let data = app.state::<state::AppState>().data_dir.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    if let Err(e) = gacha_core::storage::queue_window_cache_trim(cache_limit, &data) { gacha_core::logs::warn(format!("Couldn't check the window cache size: {e}")); }
                });
            }
            // SYSTEM: temporary files a crash or power cut left in Mods, XXMI's and gachamod's folders go a minute in
            {
                let st = app.state::<state::AppState>();
                gacha_core::leftovers::init(&st.data_dir);
                gacha_core::leftovers::sweep_later(st.db.clone(), st.data_dir.clone());
            }
            // LIBRARY: each game's Mods folder is watched, so mods added, renamed or removed outside gachamod show up
            // at once (gacha_core::watch runs the same scan as Rescan and says when the list changed)
            let watched = app.handle().clone();
            let watch_db = app.state::<state::AppState>().db.clone();
            start::later("watch", move || gacha_core::watch::start(watch_db, move |g| {
                let _ = watched.emit(events::LIBRARY_CHANGED, serde_json::json!({ "game": g }));
            }));
            // LIBRARY: mods' shaders are compiled ahead, so the game's next reload doesn't stop to do it
            gacha_core::shaders::start(app.state::<state::AppState>().db.clone());
            // LIBRARY: a mod with a program waits for the player's yes, or needs a loader that isn't here yet (gacha_core::paks::code)
            let code_app = app.handle().clone();
            gacha_core::paks::code::on_look(move |game, now| {
                let _ = code_app.emit(events::CODE_MODS, serde_json::json!({ "game": game }));
                if now.missing.is_empty() { return; }
                let (app, game, missing) = (code_app.clone(), game.to_string(), now.missing.clone());
                tauri::async_runtime::spawn(async move {
                    let st = app.state::<state::AppState>();
                    match gacha_core::paks::code::get(&st.http, &st.data_dir, &missing, |_, _| {}).await {
                        Ok(()) => gacha_core::paks::later(&game),
                        Err(e) => background::say(&app, serde_json::json!({ "text": format!("Couldn't load what your mods with a program need, so they aren't in the game yet: {e}"), "bad": true })),
                    }
                });
            });
            // LIBRARY: Silver Palace's own folder gets the mods that are on (gacha_core::paks)
            let paks_app = app.handle().clone();
            let switch_app = app.handle().clone();
            gacha_core::paks::start(app.state::<state::AppState>().db.clone(), move |_, e| {
                background::say(&paks_app, serde_json::json!({ "text": e.to_string(), "bad": true }));
            }, move |game, on, takes| {
                let _ = switch_app.emit("game-switching", serde_json::json!({ "game": game, "on": on, "ms": takes.map(|t| t.as_millis() as u64) }));
            });
            // LIBRARY: sounds, settings, presets and Endfield Framework's mods go where they belong (gacha_core::placed)
            let placed_app = app.handle().clone();
            gacha_core::placed::start(app.state::<state::AppState>().db.clone(), move |_, text| background::say(&placed_app, serde_json::json!({ "text": text, "bad": true })));
            // INGAME: live.ini says who holds the menu key for this run. After an update every picture of the menus is
            // drawn again, which takes many seconds: on a connection of its own, so nothing waits for it, and once more
            // when something was written meanwhile, so live.ini and the pictures are never older than what the player did
            let live_db = app.state::<state::AppState>().db.clone();
            start::later("menus", move || {
                let own = live_db.lock().ok().and_then(|d| d.second().ok());
                let Some(own) = own else { return gacha_core::live::draw_anywhere() };
                for _ in 0..8 {
                    let was = own.changes();
                    gacha_core::live::draw_here();
                    gacha_core::live::on_start(&own);
                    gacha_core::live::draw_anywhere();
                    if own.changes() == was { break; }
                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
            });
            // SYSTEM: the window shows which running games have changes waiting for a reload
            let waiting = app.handle().clone();
            gacha_core::devtools::on_waiting(move |g, w| { let _ = waiting.emit(events::RELOAD_WAITING, serde_json::json!({ "game": g, "waiting": w })); });
            let reloads = app.handle().clone();
            gacha_core::devtools::reloads::on_reload(move |g, phase, names| { let _ = reloads.emit(events::MODS_RELOAD, serde_json::json!({ "game": g, "phase": phase.name(), "names": names, "seconds": gacha_core::devtools::reloads::seconds(g) })); });
            // LIBRARY: cards shown before their thumbnail existed switch to it as it's made
            let thumbs = app.handle().clone();
            gacha_core::previews::on_thumbs(move |made| { let _ = thumbs.emit(events::THUMBS_MADE, made); });
            // every long command's progress, for the fill on the button that started it and "12 of 24" beside its words
            // (lib/progress.ts). A stage that counts nothing has null for both numbers
            let steps = app.handle().clone();
            gacha_core::progress::set_sink(move |key, value, count| {
                let (done, total) = count.unzip();
                let _ = steps.emit(events::WORK_PROGRESS, serde_json::json!({ "key": key, "value": value, "done": done, "total": total }));
            });
            // SYSTEM: game start/stop events and automatic F10 reloads; links and .gachamod files nobody else holds
            let handle = app.handle().clone();
            let notes = app.handle().clone();
            let follow = app.handle().clone();
            let hangs = app.handle().clone();
            let menus = app.handle().clone();
            gacha_core::devtools::watch(app.state::<state::AppState>().db.clone(), move |g, r| {
                // FIXES: before the windows hear of it, since a mod's details then ask about the last fix
                if let Ok(d) = handle.state::<state::AppState>().db.lock() { gacha_core::votes::on_game_state(&d, g, r); }
                let _ = handle.emit(events::GAME_STATE, serde_json::json!({ "game": g, "running": r }));
                // SYSTEM: whether its mods are in it, how it ends, and what the player hears about that
                if r {
                    let (tell, news) = (handle.clone(), handle.clone());
                    gacha_core::launch::loaded::follow(handle.state::<state::AppState>().db.clone(), g,
                        move |g, now| { let _ = tell.emit(events::GAME_NOW, serde_json::json!({ "game": g, "now": now })); },
                        move |n| background::say(&news, serde_json::json!({ "text": n.text, "bad": true, "news": { "game": n.game, "about": n.about, "detail": n.detail } })));
                }
                // INGAME: a game that runs as administrator decides who holds the menu key
                if r { if let Ok(d) = handle.state::<state::AppState>().db.lock() { gacha_core::live::note_elevation(&d, g); } }
                // SETTINGS/AI: play time for the year card, counted here so it adds up with no window
                if let Ok(d) = handle.state::<state::AppState>().db.lock() { gacha_core::playtime::note(&d, g, r); }
                // LIBRARY: options that waited for the game to close
                if !r { if let Ok(d) = handle.state::<state::AppState>().db.lock() { gacha_core::library::game_closed(&d, g); } }
                hotkeys::on_game_state(&handle, r);
                overlay::on_game_state(&handle);
                background::on_game_state(&handle, r);
            }, move |_, text| background::say(&notes, serde_json::json!({ "text": text, "bad": false })), move |g| {
                // INGAME: the game saved its values: picks made in its own menu show in the app's windows too
                let (moved, here) = follow.state::<state::AppState>().db.lock()
                    .map(|d| (gacha_core::live::follow_game(&d, g), gacha_core::live::on_screen_moved(&d, g))).unwrap_or((false, false));
                if moved { let _ = follow.emit(events::LIBRARY_CHANGED, serde_json::json!({ "game": g })); }
                // the menu over the game follows who is on screen while the player hasn't moved in it yet
                if here { overlay::on_screen_changed(&follow, g); }
            }, move |g, h| { let _ = hangs.emit(events::GAME_HUNG, serde_json::json!({ "game": g, "hung": h })); },
                // INGAME: the first mod came while the game ran: its menu opens from now on
                move || { hotkeys::on_game_state(&menus, true); overlay::on_game_state(&menus); });
            // INGAME: both sticks pressed in opens the skin menu. The menu window is made again whenever its key is
            // pressed, so the main window going away ends the app (main_window) unless it went to the background
            // TESTING: a sandbox copy leaves the controller and gachamod's updates to the real copy
            if !gacha_core::sandbox::on() {
                overlay::watch_pad(app.handle().clone());
                commands::app::start_auto_update(app.handle().clone());
            }
            // SYSTEM: usage counts and crash reports go out every few minutes and at quit, when they're on
            let (http, tdb) = { let s = app.state::<state::AppState>(); (s.http.clone(), s.db.clone()) };
            let started = tdb.clone();
            start::later("links", move || {
                let off = started.lock().map(|d| { gacha_core::telemetry::note_start(&d); gacha_core::platform::turned_off(&d) }).unwrap_or_default();
                if let Ok(exe) = std::env::current_exe() { let _ = gacha_core::platform::register_free(&exe, &off); }
            });
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                loop {
                    gacha_core::telemetry::flush(&http, &tdb).await;
                    tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                }
            });
            // BACKEND: trash older than "trash.days" leaves its files and keeps its details in the archive. It runs off
            // the main thread and takes the database for one mod at a time, so commands never wait on the whole trash
            let purge_db = app.state::<state::AppState>().db.clone();
            let data = app.state::<state::AppState>().data_dir.clone();
            start::later("trash", move || {
                // an update that a crash cut short needs what is in the trash
                for g in gacha_core::games::all() { gacha_core::install::finish_half_done(&purge_db, g.id); }
                // old thumbnails and pack pictures too (Settings, Storage)
                let trims = purge_db.lock().is_ok_and(|d| d.setting("storage.trim").ok().flatten().as_deref() != Some("0"));
                if trims { gacha_core::storage::prune_caches(&data); }
                let _ = gacha_core::library::purge_expired_shared(&purge_db);
                // removed just before the last close: those files still wait for Undo
                std::thread::sleep(std::time::Duration::from_secs(gacha_core::library::UNDO_SECS as u64 + 5));
                let _ = gacha_core::library::purge_expired_shared(&purge_db);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // ── dnd: dragging mods out of the window ──
            drag::drag_out,
            drag::drag_fetch,
            // ── skeleton ──
            startup_opened,
            start::start_done,
            firstscreen::first_screen_off,
            firstscreen::first_screen_since,
            firstscreen::first_screen_next,
            firstscreen::first_screen_save,
            commands::common::app_info,
            commands::common::settings_get,
            commands::common::settings_set,
            commands::common::open_path,
            commands::common::reveal_path,
            commands::common::open_url,
            commands::backups::backup_restore,
            commands::backups::backup_list,
            commands::backups::backup_entries,
            commands::backups::backup_recycle,
            // ── LIBRARY ──
            commands::library::library_scan,
            commands::library::library_list,
            commands::library::mod_get,
            commands::library::mod_parts,
            commands::library::mod_set_part,
            commands::library::mods_merge,
            commands::library::mods_splits,
            commands::library::mods_put_together,
            commands::library::mods_take_apart,
            commands::library::mods_leave_splits,
            commands::library::mods_set_enabled,
            commands::library::mods_overlapping,
            commands::library::mods_together,
            commands::library::mods_off_for,
            commands::nesting::mods_suggest_parents,
            commands::nesting::mods_dismiss_parent,
            commands::library::mod_update_meta,
            commands::library::mods_remove,
            commands::library::trash_list,
            commands::library::trash_restore,
            commands::library::trash_purge,
            commands::library::characters_list,
            commands::library::characters_sync,
            commands::characters::owned_list,
            commands::characters::owned_set,
            commands::characters::owned_import,
            commands::characters::owned_import_file,
            commands::characters::owned_export,
            commands::characters::owned_export_file,
            commands::characters::owned_fetch,
            commands::characters::foreign_detect,
            commands::characters::foreign_import,
            commands::characters::foreign_undo,
            commands::library::mods_mark_updates,
            commands::library::mods_set_pages,
            commands::library::mod_set_preview,
            commands::library::mod_set_preview_data,
            commands::library::mod_custom_preview,
            commands::library::mod_clear_preview,
            commands::profiles::profiles_list,
            commands::profiles::profiles_reorder,
            commands::profiles::profile_create,
            commands::profiles::profile_update,
            commands::profiles::profile_delete,
            commands::profiles::profile_activate,
            commands::profiles::profile_capture,
            hotkeys::hotkeys_sync,
            hotkeys::hotkeys_pause,
            // ── MODTOOLS ──
            commands::modtools::mod_inspect,
            commands::modtools::mod_set_var,
            commands::modtools::conflicts_scan,
            commands::modtools::conflict_ignore,
            commands::modtools::conflict_ignore_groups,
            commands::modtools::conflict_drop,
            commands::modtools::lint_scan,
            commands::modtools::lint_fix,
            commands::modtools::merged_split,
            commands::account::gb_account,
            commands::account::gb_sign_in,
            commands::account::gb_sign_out,
            commands::account::gb_switch,
            commands::account::gb_forget_account,
            commands::account::gb_follow,
            commands::account::gb_like,
            commands::account::gb_subscribe,
            commands::account::gb_subscribed_mods,
            commands::account::gb_thank,
            commands::account::gb_mod_me,
            commands::account::gb_following,
            commands::account::gb_content_settings,
            commands::account::gb_remote_state,
            commands::account::gb_remote_pair,
            commands::account::gb_remote_enroll,
            commands::account::gb_remote_unpair,
            commands::account::gb_remote_queue,
            commands::modtools::fixes_info,
            commands::modtools::fixes_health,
            commands::modtools::fixes_apply,
            commands::modtools::fixes_history,
            commands::modtools::fixes_vote,
            commands::modtools::fixes_question,
            commands::modtools::fixes_question_close,
            commands::modtools::fixes_facts,
            commands::modtools::fixers_list,
            commands::modtools::fixers_remove,
            commands::modtools::fixers_download,
            commands::modtools::fixers_github,
            commands::modtools::fixers_question,
            commands::modtools::fixers_allow,
            commands::modtools::fixers_run,
            commands::modtools::fixers_run_all,
            commands::modtools::fixers_stop_waiting,
            commands::modtools::mod_mesh,
            commands::ingame::live_info,
            commands::ingame::live_add,
            commands::ingame::live_remove,
            commands::ingame::live_pick,
            commands::ingame::live_menu_set,
            commands::ingame::live_set_all,
            commands::ingame::keylist_get,
            commands::ingame::keylist_set,
            commands::ingame::keylist_choose,
            commands::ingame::keylist_choose_many,
            commands::ingame::keylist_names,
            commands::ingame::keylist_values,
            commands::ingame::keylist_starts,
            commands::ingame::app_restart_admin,
            commands::otherkeys::otherkeys_clashes,
            commands::otherkeys::otherkeys_ask,
            commands::otherkeys::otherkeys_move,
            commands::otherkeys::otherkeys_change,
            commands::otherkeys::otherkeys_keep,
            commands::otherkeys::otherkeys_kept,
            commands::otherkeys::otherkeys_copies,
            // ── SYSTEM: logs, crash reports, usage counts, feedback, administrator ──
            commands::report::report_state,
            commands::report::report_set,
            commands::report::report_reset_id,
            commands::report::telemetry_events,
            commands::report::feedback_send,
            commands::report::log_write,
            commands::report::log_tail,
            commands::report::report_ui_error,
            // ── testing: reports, sandbox copies, the Testing page's checklist ──
            commands::report::reports_list,
            commands::report::reports_dir,
            commands::report::report_save,
            commands::report::sandbox_info,
            commands::report::sandbox_managers,
            commands::report::sandbox_list,
            commands::report::sandbox_start,
            commands::report::sandbox_open,
            commands::report::sandbox_close,
            commands::report::tests_get,
            commands::report::tests_set,
            render::render_events,
            render::render_state,
            commands::report::admin_state,
            commands::report::admin_set_always,
            commands::report::shortcuts_state,
            commands::report::shortcuts_create,
            commands::report::shortcuts_remove,
            commands::report::shortcuts_create_game,
            commands::report::shortcuts_remove_game,
            commands::report::shortcuts_follow,
            commands::report::game_check_setup,
            commands::report::game_check_saved,
            commands::report::game_check_menu,
            commands::report::game_check_send,
            overlay::overlay_game,
            overlay::overlay_hide,
            overlay::overlay_seen,
            overlay::overlay_pick,
            overlay::overlay_clicked,
            overlay::overlay_toggle,
            overlay::overlay_profile,
            overlay::overlay_open_app,
            commands::modtools::hash_lookup,
            commands::modtools::pack_plan,
            commands::modtools::pack_folders,
            commands::modtools::pack_export,
            commands::modtools::pack_inspect,
            commands::modtools::pack_import,
            commands::modtools::pack_goes_off,
            commands::modtools::pack_undo,
            commands::modtools::pack_stop,
            commands::modtools::pack_copy,
            commands::modtools::pack_code_make,
            commands::modtools::pack_code_open,
            commands::modtools::imm_detect,
            commands::modtools::imm_takeover,
            commands::modtools::nrmm_detect,
            commands::modtools::nrmm_takeover,
            commands::migrate::migrate_detect,
            commands::migrate::migrate_import,
            commands::migrate::migrate_undo,
            commands::migrate::migrate_download,
            commands::modtools::keys_list,
            commands::modtools::keys_rebind,
            commands::modtools::keys_rebind_many,
            commands::modtools::keys_set_off,
            commands::modtools::keys_numpad,
            commands::modtools::keys_numpad_move,
            commands::modtools::keys_put_back,
            commands::modtools::keys_on_screen,
            commands::modtools::keys_on_screen_all,
            commands::modtools::keys_on_screen_mods,
            commands::modtools::keys_clashes,
            commands::modtools::keys_outline,
            // ── ONLINE ──
            commands::online::queue_get,
            commands::online::direct_files,
            commands::online::queue_add,
            commands::online::library_get,
            commands::online::queue_cancel,
            commands::online::queue_pause,
            commands::online::queue_resume,
            commands::online::queue_from_last_time,
            commands::online::queue_retry,
            commands::online::queue_remove,
            commands::online::queue_remove_many,
            commands::online::queue_retry_many,
            commands::online::queue_choose,
            commands::online::placed_by_hand,
            commands::online::placed_add,
            commands::online::fixes_loose,
            commands::online::fix_move_in,
            commands::online::install_local,
            commands::online::translate_get,
            commands::online::translate_file,
            // ── SYSTEM ──
            commands::system::games_list,
            commands::system::games_detect,
            commands::system::patches_refresh,
            commands::system::patches_characters,
            commands::system::game_set_paths,
            commands::system::game_set_shown,
            commands::system::games_adopt,
            commands::system::xxmi_status,
            commands::system::xxmi_open,
            commands::system::xxmi_install,
            commands::system::xxmi_uninstall,
            commands::system::app_reset,
            commands::system::app_relaunch,
            commands::system::setup_games,
            commands::system::launch_config_get,
            commands::system::launch_config_set,
            commands::system::launch_unsafe_off,
            commands::system::game_launch,
            commands::system::game_stop,
            commands::system::game_close,
            commands::system::game_cancel,
            commands::system::game_disconnect,
            commands::system::graphics_status,
            commands::system::graphics_set,
            commands::system::graphics_packs,
            commands::system::graphics_pack,
            commands::system::graphics_preset,
            commands::system::switcher_status,
            commands::system::switcher_shown,
            commands::system::switcher_set,
            commands::system::code_state,
            commands::system::code_set,
            commands::system::code_mine,
            commands::system::code_prefer,
            commands::system::code_settings,
            commands::system::code_settings_set,
            commands::system::pak_loader_set,
            commands::system::game_kick_check,
            commands::system::dev_status,
            commands::system::dev_log_tail,
            commands::system::dev_clear_shader_cache,
            commands::system::dev_clear_frame_dumps,
            commands::system::dev_reload,
            commands::system::dev_reload_waiting,
            commands::system::dev_wipe_user_config,
            commands::system::dev_unwipe_user_config,
            commands::storage::storage_measure,
            commands::storage::storage_cancel,
            commands::storage::storage_remove_copies,
            commands::storage::storage_recycle_archives,
            commands::storage::storage_clear,
            commands::storage::storage_unused,
            commands::storage::storage_cleanup_list,
            commands::storage::storage_cleanup_auto,
            commands::system::integrations_get,
            commands::system::integration_set,
            commands::system::app_data_dir,
            commands::system::save_look,
            commands::system::setup_available,
            commands::system::setup_open,
            cli::cli_ready,
            cli::cli_say,
            cli::cli_info,
            cli::cli_set_path,
            cli::cli_terminal,
            cli::cli_commands,
            background::app_show,
            background::app_close,
            background::app_tray_words,
            // ── BACKEND ──
            commands::library::mod_fetch_preview,
            commands::library::archive_list,
            commands::library::archive_forget,
            commands::profiles::profile_members,
            commands::profiles::profile_stays_on,
            commands::profiles::profile_snapshot,
            commands::profiles::profile_restore,
            commands::profiles::profiles_deleted,
            commands::profiles::profile_restore_deleted,
            commands::profiles::profile_set_mods,
            commands::profiles::profile_versions,
            commands::profiles::profile_restore_version,
            commands::system::game_icon,
            commands::app::settings_export,
            commands::app::settings_import_preview,
            commands::app::settings_import,
            commands::app::settings_import_undo,
            commands::app::app_update_check,
            commands::app::app_update_status,
            commands::app::app_update_install,
            commands::app::app_update_done,
            // ── SETTINGS/AI ──
            commands::ai::ai_chatbots_installed,
            commands::ai::ai_clis,
            commands::ai::ai_run,
            commands::ai::ai_cancel,
            commands::ai::ai_cli_sign_in,
            commands::ai::ai_keys,
            commands::ai::ai_key_set,
            commands::ai::ai_key_remove,
            commands::ai::ai_mod_files,
            // ── EXTENSIONS ──
            commands::extensions::extensions_list,
            commands::extensions::extensions_repos,
            commands::extensions::extensions_install,
            commands::extensions::extensions_install_file,
            commands::extensions::extensions_link_folder,
            commands::extensions::extensions_remove,
            commands::extensions::extensions_restore,
            commands::extensions::extensions_set_enabled,
            commands::extensions::extensions_themes,
            commands::extensions::extensions_needs,
            commands::extensions::extensions_open_app,
            commands::extensions::extensions_fetch,
            commands::extensions::extensions_read_file,
            commands::extensions::extensions_list_dir,
            commands::extensions::extensions_storage_get,
            commands::extensions::extensions_storage_set,
            commands::extensions::extensions_pack_folder,
            commands::extensions::extensions_pack_theme,
            commands::extensions::extensions_peek,
            commands::extensions::extensions_allow,
            commands::extensions::extensions_page_ready,
            commands::extensions::extensions_set_mods,
            commands::extensions::extensions_options,
            commands::extensions::extensions_set_options,
            commands::extensions::extensions_profiles,
            commands::extensions::extensions_use_profile,
            commands::extensions::extensions_save_profile,
            commands::extensions::extensions_queue,
            commands::extensions::extensions_look,
            commands::extensions::extensions_make,
            commands::extensions::extensions_made,
        ])
        .build(context)
        .expect("error while running gachamod")
        .run(|app, e| {
            // the last window closed while gachamod runs in the background: keep running (app.exit still quits)
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = &e {
                if background::away(app) { api.prevent_exit(); }
            }
            if let tauri::RunEvent::Exit = e {
                gacha_core::logs::quitting();
                // what's left to send goes now, for a few seconds at most
                if let Some(s) = app.try_state::<state::AppState>() {
                    let (http, db) = (s.http.clone(), s.db.clone());
                    // on a thread of its own: with the database stuck this would wait for good, and gachamod could neither quit nor restart
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || { tauri::async_runtime::block_on(gacha_core::telemetry::flush(&http, &db)); let _ = tx.send(()); });
                    let _ = rx.recv_timeout(std::time::Duration::from_secs(3));
                }
                // last: a downloaded update installs now (this ends the process)
                commands::app::install_on_quit(app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::{browser_args, opened_from_args, Flags, Opened};

    fn kinds(args: &[&str]) -> Vec<String> {
        let all = std::iter::once("gachamod.exe").chain(args.iter().copied()).map(String::from);
        opened_from_args(all).into_iter().map(|o| match o {
            Opened::Link { url } => format!("link {url}"),
            Opened::File { path } => format!("file {path}"),
            Opened::Go { game, .. } => format!("go {game}"),
            Opened::Note { text, .. } => format!("note {text}"),
        }).collect()
    }

    #[test]
    fn links_and_files_from_the_command_line() {
        assert_eq!(kinds(&["gachamod:https://gamebanana.com/mmdl/1857996,Mod,527935"]), vec!["link gachamod:https://gamebanana.com/mmdl/1857996,Mod,527935"]);
        // a 1-click link straight to an archive is still a link, not a file on this PC
        assert_eq!(kinds(&["gachamod:https://files.gamebanana.com/mods/coca_cola.zip"]), vec!["link gachamod:https://files.gamebanana.com/mods/coca_cola.zip"]);
        assert_eq!(kinds(&["GACHAMOD:https%3A%2F%2Fgamebanana.com%2Fmmdl%2F1%2CMod%2C2"]), vec!["link GACHAMOD:https%3A%2F%2Fgamebanana.com%2Fmmdl%2F1%2CMod%2C2"]);
        assert_eq!(kinds(&["gachamod://play/zzz"]), vec!["link gachamod://play/zzz"]);
        assert_eq!(kinds(&[r"D:\Downloads\Ellen Maid.zip", r"C:\Shared\Team.gmod", r"C:\Shared\Old.gachamod"]), vec![r"file D:\Downloads\Ellen Maid.zip", r"file C:\Shared\Team.gmod", r"file C:\Shared\Old.gachamod"]);
        assert!(kinds(&["--disable-gpu", "https://gamebanana.com/mods/1", r"C:\notes.txt"]).is_empty());
    }

    fn args(gpu: bool, log: bool) -> String { browser_args(Flags { gpu, log, cache: None }) }

    #[test]
    fn webview2_logs_only_when_asked() {
        assert!(!args(true, false).contains("--enable-logging"));
        assert!(!args(false, false).contains("--enable-logging"));
        assert!(args(true, true).contains("--enable-logging"));
        assert!(args(false, false).contains("--disable-gpu"));
        assert!(!args(true, false).contains("--disable-gpu"));
    }

    #[test]
    fn the_cache_size_is_passed_only_when_limited() {
        assert!(!args(true, false).contains("--disk-cache-size"));
        assert!(browser_args(Flags { gpu: true, log: false, cache: Some(196_608_000) }).ends_with(" --disk-cache-size=196608000"));
    }
}
