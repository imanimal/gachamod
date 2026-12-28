//! gachamod setup: the window that installs, repairs and uninstalls gachamod, dressed in a game's theme.
//!
//! The downloaded `gachamod-setup.exe` is this program with the NSIS installer from `tauri build` appended
//! (payload.rs, scripts/build-installer.mjs). It shows its own window and runs that installer silently, so NSIS still
//! does the work: auto-updates, the uninstall entry and src-tauri/windows/hooks.nsh behave as before. The same
//! program without an installer inside is put next to gachamod as `setup.exe`, and Windows' Uninstall and Modify
//! buttons open it for repair and uninstall (hooks.nsh points them there). gachamod opens it with `--apply` to install
//! an update it downloaded, so updates show this window too instead of NSIS's progress bar. From the background it adds
//! `--quiet --open-background`: the window stays hidden unless the update fails, and gachamod starts again with only
//! its tray icon.
//!
//! Which theme it shows is look.rs. With no WebView2 on the PC it falls back to NSIS's own windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
/// What gachamod may touch in a game's folder for mods with a program: the same file gachamod itself goes by.
#[allow(dead_code)]
#[path = "../../crates/gacha-core/src/paks/code/guard.rs"]
mod code_guard;
mod files;
mod games;
mod jobs;
mod leave;
mod look;
mod payload;
/// The same file as gachamod's own: what its mods put outside Mods comes out by one rule.
#[path = "../../crates/gacha-core/src/placed/out.rs"]
#[allow(dead_code)]
mod placed;
mod sys;

use gacha_trust::Folder;
use serde::Serialize;
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

struct Setup {
    cli: cli::Cli,
    payload: Option<payload::Payload>,
    mode: &'static str,
    look: Value,
    /// This run's folder in %TEMP% for the web view's files. No program starts from it.
    temp: PathBuf,
    /// The install folder that repair and uninstall work on.
    dir: Option<PathBuf>,
    busy: AtomicBool,
    /// The page has started the update gachamod handed over (`apply`).
    started: AtomicBool,
}

/// A quiet update (`--quiet`) the page hasn't started this long after setup opened shows the window, so an update that
/// can't get going doesn't sit there unseen.
const QUIET_START: Duration = Duration::from_secs(20);

fn main() {
    // keeps the marks whole in the exe, where gachamod looks for them
    std::hint::black_box(cli::APPLY_MARK);
    std::hint::black_box(cli::APPLY_QUIET_MARK);
    let own = payload::own_exe();
    let cli = cli::parse();
    if cli.take_out { std::process::exit(jobs::take_out_as_admin(cli.with_mods, cli.with_data)); }
    let payload = own.as_ref().and_then(payload::find);
    gacha_trust::sweep();

    // scripts, other installers and NSIS's own reinstall page: NSIS switches go to NSIS, no window
    if cli.nsis {
        std::process::exit(match &payload { Some(p) => pass_to_installer(p), None => pass_to_uninstaller(&cli) });
    }

    // the copy in the install folder can't replace or delete itself, so the window runs from a copy in %TEMP%
    if payload.is_none() && cli.from.is_none() {
        if let Some(here) = install_folder_of_self() {
            if own.as_ref().is_some_and(|o| relaunch_from_temp(o, &here).is_ok()) { return; }
        }
    }

    drop(own);
    let temp = Folder::in_temp().map(Folder::keep).unwrap_or_else(|_| std::env::temp_dir().join(format!("gachamod-setup-{}", std::process::id())));
    let dir = cli.from.clone().or_else(|| sys::installed().map(|i| i.dir));
    let mode = if cli.apply.is_some() { "apply" } else if cli.uninstall { "uninstall" } else if cli.repair { "repair" } else if payload.is_some() { "install" } else { "maintain" };

    // no WebView2 (some older Windows 10 PCs): NSIS's plain windows, which also install WebView2
    if tauri::webview_version().is_err() {
        if let Some(exe) = &cli.apply {
            let _ = std::fs::remove_dir_all(&temp);
            std::process::exit(plain_update(&cli, exe, dir.as_deref()));
        }
        let _ = std::fs::remove_dir_all(&temp);
        std::process::exit(plain_windows(payload.as_ref(), dir.as_deref(), cli.uninstall));
    }

    let look = if mode == "install" { look::for_install(cli.theme.as_deref()) } else { look::for_maintenance(cli.theme.as_deref()) };
    run(Setup { cli, payload, mode, look, temp, dir, busy: AtomicBool::new(false), started: AtomicBool::new(false) });
}

/// The folder this exe sits in, when it's an install folder (the setup.exe next to gachamod and its uninstaller).
fn install_folder_of_self() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join("uninstall.exe").exists().then(|| dir.to_path_buf())
}

fn relaunch_from_temp(own: &File, here: &Path) -> std::io::Result<()> {
    let mut bytes = Vec::new();
    let mut own = own;
    own.seek(SeekFrom::Start(0))?;
    own.read_to_end(&mut bytes)?;
    let folder = Folder::new()?;
    let copy = folder.put("gachamod-setup.exe", &bytes)?;
    Command::new(copy.path()).args(std::env::args_os().skip(1)).arg("--from").arg(here).spawn()?;
    folder.keep();
    Ok(())
}

/// `gachamod-setup.exe /S` and friends: run the installer inside with the same switches and pass on its exit code.
fn pass_to_installer(p: &payload::Payload) -> i32 {
    jobs::Installer::inside(p).map_or(2, |i| i.run(&cli::nsis_tail()))
}

/// The installed setup.exe given NSIS switches: Windows' uninstall entry points here, so scripts that add /S and
/// NSIS's reinstall page (which adds `_?=`) reach the real uninstaller. Without `_?=` it runs in place so this can
/// wait for it, and the folder is tidied afterwards.
fn pass_to_uninstaller(cli: &cli::Cli) -> i32 {
    let Some(dir) = cli.from.clone().or_else(install_folder_of_self) else { return 2 };
    if jobs::uninstaller(&dir).is_none() { return 2; }
    let mut tail = cli::nsis_tail();
    let in_place = tail.contains("_?=");
    if !in_place { tail = format!("{tail} _?={}", dir.display()).trim().to_string(); }
    let code = jobs::run_uninstaller(&dir, &tail).ok().flatten().unwrap_or(2);
    if !in_place && code == 0 && !dir.join(sys::APP_EXE).exists() {
        files::clear(&dir, &["uninstall.exe"]);
        // setup.exe can be this program, which can't be deleted while it runs
        let own: Vec<_> = Some(dir.join("setup.exe")).filter(|f| files::ours(f)).into_iter().collect();
        sys::clean_after_exit(&[], &own, &[dir]);
    }
    code
}

/// Without WebView2, an update from gachamod: the installer with NSIS's progress bar, as gachamod's updater runs it,
/// or with no window at all (`--quiet`). `--open-background` starts gachamod after with only its tray icon; when the
/// update fails, gachamod opens the usual way instead (the version that's there), so the failure isn't unseen.
fn plain_update(c: &cli::Cli, exe: &Path, dir: Option<&Path>) -> i32 {
    let mut args = String::from(if c.quiet { "/S /UPDATE" } else { "/P /UPDATE" });
    if c.open && !c.open_background { args.push_str(" /R"); }
    let code = jobs::Installer::update(exe, c.sig.as_deref()).map_or(2, |i| i.run(&args));
    if let Some(app) = dir.map(|d| d.join(sys::APP_EXE)).filter(|_| c.open_background) {
        let _ = if code == 0 { sys::launch_background(&app) } else { sys::launch(&app) };
    }
    code
}

/// Without WebView2: NSIS's own installer or uninstaller windows. Anything else (Windows' Modify button, a repair)
/// opens the latest release, whose setup has the newest installer inside, which also installs WebView2.
fn plain_windows(payload: Option<&payload::Payload>, dir: Option<&Path>, uninstall: bool) -> i32 {
    if let Some(p) = payload {
        return jobs::Installer::inside(p).map_or(2, |i| i.run(""));
    }
    if let Some(dir) = dir.filter(|d| uninstall && jobs::uninstaller(d).is_some()) {
        return jobs::run_uninstaller(dir, "").ok().flatten().unwrap_or(2);
    }
    sys::open_url(&format!("{}/releases/latest", jobs::HOMEPAGE));
    0
}

// ── the window ──

fn run(s: Setup) {
    let look = s.look.clone();
    let webview_dir = s.temp.join("webview");
    let title = match s.mode { "uninstall" => "Uninstall gachamod", "repair" => "Repair gachamod", "apply" => "Update gachamod", _ => "gachamod setup" };
    let quiet = s.cli.quiet && s.cli.apply.is_some();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(s)
        .invoke_handler(tauri::generate_handler![info, data_size, install_dir, found_games, install, repair, update, apply, latest, uninstall, stop, open_app, open_page, open_folder, open_recycle_bin, plain_installer, keep_lang])
        .setup(move |app| {
            // the page opens in gachamod's language (src/lib/i18n reads it from here)
            let init = format!("window.__GM_SETUP__ = {};", json!({ "look": look, "lang": look::app_lang() }));
            let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("setup.html".into()))
                .title(title)
                // until the page draws: a webview is white by itself
                .background_color(if look::is_light(&look, sys::windows_is_light()) { tauri::window::Color(0xf3, 0xf4, 0xf7, 0xff) } else { tauri::window::Color(0x0c, 0x0e, 0x13, 0xff) })
                .inner_size(800.0, 520.0)
                .resizable(false)
                .maximizable(false)
                .decorations(false)
                .shadow(true)
                .center()
                .visible(false)
                .data_directory(webview_dir)
                .initialization_script(&init)
                .build()?;
            if let Ok(h) = w.hwnd() { sys::no_key_menu(h.0 as _); }
            // the page shows the window once it has drawn; this is in case it can't. A quiet update stays hidden (the page
            // shows it if the update fails) unless the page hasn't started it by QUIET_START.
            std::thread::spawn(move || {
                std::thread::sleep(if quiet { QUIET_START } else { Duration::from_millis(2500) });
                if quiet && w.state::<Setup>().started.load(Ordering::SeqCst) { return; }
                if !w.is_visible().unwrap_or(true) { let _ = w.show(); let _ = w.set_focus(); }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.state::<Setup>().busy.load(Ordering::SeqCst) { api.prevent_close(); }
            }
        })
        .build(tauri::generate_context!())
        .expect("start the setup window")
        .run(|app, e| {
            if let RunEvent::Exit = e { clean_up(&app.state::<Setup>()); }
        });
}

/// This run's own folder, and the copy of setup itself when it ran from one, once the process has ended.
fn clean_up(s: &Setup) {
    let mut trees = vec![s.temp.clone()];
    if s.cli.from.is_some() {
        if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
            if gacha_trust::ours(&d) { trees.push(d); }
        }
    }
    if gacha_trust::elevated() {
        // cmd can be led through a junction somebody puts in the way, so as administrator it only gets the folders nobody
        // else can write to. The web view may still have files open here: a later setup sweeps those
        for t in trees.iter().filter(|t| !gacha_trust::guarded(t)) { let _ = std::fs::remove_dir_all(t); }
        trees.retain(|t| gacha_trust::guarded(t));
    }
    sys::clean_after_exit(&trees, &[], &[]);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstalledInfo { dir: String, version: Option<String>, ok: bool }

/// An update gachamod handed over: its version, whether to open gachamod after (`--open`), keep the window hidden
/// unless it fails (`--quiet`) and start gachamod after with only its tray icon (`--open-background`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApplyInfo { version: Option<String>, open: bool, quiet: bool, background: bool }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    mode: &'static str,
    /// The version this setup installs (its own when it has no installer inside).
    version: String,
    payload: bool,
    installed: Option<InstalledInfo>,
    running: bool,
    default_dir: String,
    data_dirs: Vec<String>,
    /// The Mods folders in there, which stay.
    own_mods: Vec<leave::OwnMods>,
    /// ReShade in there stays too: XXMI loads it.
    reshade_stays: bool,
    /// The games with mods in them that gachamod can take out again, by id.
    in_games: Vec<&'static str>,
    admin: bool,
    desktop: bool,
    quickstart: bool,
    look: Value,
    homepage: &'static str,
    /// An update gachamod downloaded, to install now (`--apply`).
    apply: Option<ApplyInfo>,
    /// The games a fresh install asks about.
    games: Vec<games::Choice>,
}

/// On a thread of its own: it looks through the player's mods.
#[tauri::command(async)]
fn info(s: State<'_, Setup>) -> Info {
    let reg = sys::installed();
    let data = sys::data_dirs();
    let installed = s.dir.clone().map(|dir| InstalledInfo {
        ok: dir.join(sys::APP_EXE).exists(),
        version: reg.as_ref().filter(|r| r.dir == dir).and_then(|r| r.version.clone()),
        dir: dir.display().to_string(),
    });
    Info {
        mode: s.mode,
        version: s.payload.as_ref().map_or_else(|| env!("CARGO_PKG_VERSION").to_string(), |p| p.meta.version.clone()),
        payload: s.payload.is_some(),
        installed,
        running: s.dir.as_deref().is_some_and(sys::running_in),
        default_dir: sys::usual_dir().display().to_string(),
        data_dirs: data.iter().map(|d| d.display().to_string()).collect(),
        own_mods: leave::own_mods(&data),
        reshade_stays: leave::reshade_for_xxmi(&data).is_some(),
        in_games: leave::in_games(&data, &leave::goes(&data).unwrap_or_default()),
        // on unless the player turned it off: gachamod reaches more games as administrator
        admin: sys::pref("admin").as_deref() == Some("1") || sys::pref("adminAsked").as_deref() != Some("1"),
        desktop: sys::pref("desktopShortcut").as_deref() != Some("0"),
        // on for a fresh install; an update adds it only when asked to
        quickstart: match sys::pref("quickstartShortcut").as_deref() { Some("1") => true, Some(_) => false, None => reg.is_none() },
        look: s.look.clone(),
        homepage: jobs::HOMEPAGE,
        apply: s.cli.apply.as_ref().map(|_| ApplyInfo {
            version: s.cli.apply_version.clone(),
            open: s.cli.open,
            quiet: s.cli.quiet,
            background: s.cli.open_background,
        }),
        games: games::choices(),
    }
}

/// The games on the install card that are on this PC, so the card starts with them ticked.
#[tauri::command]
async fn found_games() -> Result<Vec<&'static str>, String> {
    tauri::async_runtime::spawn_blocking(games::found).await.map_err(|e| e.to_string())
}

/// How much "delete gachamod's data" would move to the Recycle Bin, in bytes.
#[tauri::command]
async fn data_size() -> Result<u64, String> {
    let goes = tauri::async_runtime::spawn_blocking(|| leave::goes(&sys::data_dirs()).map(|all| all.iter().map(|p| if p.is_dir() { sys::dir_size(p) } else { p.metadata().map_or(0, |m| m.len()) }).sum()));
    goes.await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// Where gachamod goes when this folder is picked, for the page to show before anybody presses Install.
#[tauri::command]
fn install_dir(picked: String) -> String { files::install_dir(Path::new(picked.trim())).display().to_string() }

struct Busy<'a>(&'a AtomicBool);
impl<'a> Busy<'a> {
    fn start(flag: &'a AtomicBool) -> Result<Self, String> {
        if flag.swap(true, Ordering::SeqCst) { return Err("Setup is already working on something.".into()); }
        Ok(Self(flag))
    }
}
impl Drop for Busy<'_> { fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); } }

#[tauri::command]
async fn install(app: AppHandle, s: State<'_, Setup>, opts: jobs::InstallOpts) -> Result<String, String> {
    let _busy = Busy::start(&s.busy)?;
    let p = s.payload.clone().ok_or("This setup has no installer inside it.")?;
    // a fresh install hands the games picked on the card to gachamod's first start
    let picked = if sys::installed().is_none() { games::in_order(&opts.games) } else { vec![] };
    let dir = tauri::async_runtime::spawn_blocking(move || jobs::install(&app, &p, &opts)).await.map_err(|e| e.to_string())??;
    if !picked.is_empty() { games::leave_note(&picked); }
    Ok(dir.display().to_string())
}

#[tauri::command]
async fn repair(app: AppHandle, s: State<'_, Setup>) -> Result<String, String> {
    let _busy = Busy::start(&s.busy)?;
    let dir = s.dir.clone().unwrap_or_else(sys::default_dir);
    let dir = jobs::repair(app, s.payload.clone(), dir).await?;
    Ok(dir.display().to_string())
}

/// Download the newest gachamod from GitHub and install it over the copy there.
#[tauri::command]
async fn update(app: AppHandle, s: State<'_, Setup>) -> Result<String, String> {
    let _busy = Busy::start(&s.busy)?;
    let dir = s.dir.clone().ok_or("gachamod isn't installed.")?;
    let dir = jobs::update(app, dir).await?;
    Ok(dir.display().to_string())
}

/// Install the update gachamod downloaded and handed over with `--apply`. Then `--open-background` starts gachamod
/// with only its tray icon. A quiet update (`--quiet`) does what's left here and ends setup at once while the window is
/// still hidden, since nobody is looking and the hidden page's timers may lag. Once the window shows (the update failed
/// first, then Try again), the page finishes as usual.
#[tauri::command]
async fn apply(app: AppHandle, s: State<'_, Setup>) -> Result<String, String> {
    let _busy = Busy::start(&s.busy)?;
    s.started.store(true, Ordering::SeqCst);
    let exe = s.cli.apply.clone().ok_or("gachamod didn't hand over an update.")?;
    let dir = s.dir.clone().ok_or("gachamod isn't installed.")?;
    let dir = jobs::apply(app.clone(), exe, s.cli.sig.clone(), dir).await?;
    let program = dir.join(sys::APP_EXE);
    if s.cli.open_background { let _ = sys::launch_background(&program); }
    if s.cli.quiet {
        // in a quiet update the page leaves opening gachamod to this (Setup.tsx run)
        if s.cli.open && !s.cli.open_background { let _ = sys::launch(&program); }
        if app.get_webview_window("main").is_some_and(|w| !w.is_visible().unwrap_or(false)) { app.exit(0); }
    }
    Ok(dir.display().to_string())
}

/// GitHub's Latest release: its version and kind (next, fix or revert).
#[tauri::command]
async fn latest() -> Result<jobs::Latest, String> { jobs::latest_version().await }

#[tauri::command]
async fn uninstall(app: AppHandle, s: State<'_, Setup>, delete_data: bool, take_mods: bool) -> Result<jobs::Uninstalled, String> {
    let _busy = Busy::start(&s.busy)?;
    let dir = s.dir.clone().ok_or("gachamod isn't installed.")?;
    tauri::async_runtime::spawn_blocking(move || jobs::uninstall(&app, &dir, delete_data, take_mods)).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn stop() { jobs::STOP.store(true, Ordering::SeqCst); }

#[tauri::command]
fn open_app(s: State<'_, Setup>, dir: Option<String>) -> Result<(), String> {
    let dir = dir.map(PathBuf::from).or_else(|| s.dir.clone()).unwrap_or_else(sys::default_dir);
    sys::launch(&dir.join(sys::APP_EXE))
}

/// The language picked in setup, for gachamod to start in (look.rs leave_lang_note).
#[tauri::command]
fn keep_lang(lang: String) -> Result<(), String> { look::leave_lang_note(&lang) }

#[tauri::command]
fn open_page(url: String) -> Result<(), String> {
    if !url.starts_with("https://") { return Err("Only web pages open from here.".into()); }
    if sys::open_url(&url) { Ok(()) } else { Err("Windows couldn't open the page.".into()) }
}

/// Show one of gachamod's data folders in Explorer, or a Mods folder in them (the uninstall page names them).
#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    let data = sys::data_dirs();
    if !data.contains(&path) && !leave::own_mods(&data).iter().any(|m| m.path == path) { return Err("Only gachamod's data folders open from here.".into()); }
    if !path.is_dir() { return Err("That folder isn't there.".into()); }
    if sys::open_url(&path.to_string_lossy()) { Ok(()) } else { Err("Windows couldn't open the folder.".into()) }
}

/// The Recycle Bin, where "delete gachamod's data" put the folders.
#[tauri::command]
fn open_recycle_bin() -> Result<(), String> {
    if sys::open_url("shell:RecycleBinFolder") { Ok(()) } else { Err("Windows couldn't open the Recycle Bin.".into()) }
}

/// NSIS's own installer window, for someone who'd rather use it (or when this one fails). Setup closes once it ends.
#[tauri::command]
fn plain_installer(app: AppHandle, s: State<'_, Setup>) -> Result<(), String> {
    let installer = match &s.cli.apply {
        Some(update) => jobs::Installer::update(update, s.cli.sig.as_deref())?,
        None => jobs::Installer::inside(s.payload.as_ref().ok_or("This setup has no installer inside it.")?)?,
    };
    let mut child = installer.start("").map_err(|e| format!("Couldn't start the installer: {e}"))?;
    if let Some(w) = app.get_webview_window("main") { let _ = w.hide(); }
    std::thread::spawn(move || { let _ = child.wait(); drop(installer); app.exit(0); });
    Ok(())
}
