//! Settings export and import, and gachamod's own updates. Owner: SYSTEM area.
use crate::state::{blocking, blocking_job, AppState};
use gacha_core::app_update::{self, AutoMode, Kind, Meta, Release, UpdateCheck};
use gacha_core::settings_file::{self, ImportSummary};
use gacha_core::{Error, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// `{ done, total }` while an update downloads.
pub const UPDATE_PROGRESS: &str = "app-update-progress";
/// An update finished downloading in the background: `{ version, kind }`. Not for a forced one, which says so once
/// it's installed (`app_update_done`).
pub const UPDATE_READY: &str = "app-update-ready";
/// With updates set to only tell, a background check found an update: `{ version, kind }`. Once per version.
pub const UPDATE_FOUND: &str = "app-update-found";
/// A forced update installed without asking: `{ version, kind }`, read once by the new version (`app_update_done`).
const FORCED: &str = "app.updateForced";

#[track_caller]
fn lock(db: &gacha_core::db::Shared) -> Result<gacha_core::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Invalid("The app's database stopped responding. Restart gachamod".into()))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary { pub games: u32, pub profiles: u32, pub settings: u32 }

/// Write the settings file. `ui` is the window's own choices (theme picks, colours, text size).
#[tauri::command]
pub async fn settings_export(st: State<'_, AppState>, path: String, profiles: bool, ui: BTreeMap<String, String>) -> Result<ExportSummary> {
    let db = st.db.clone();
    blocking(move || {
        let f = settings_file::export(&*lock(&db)?, profiles, &ui)?;
        settings_file::write_file(&PathBuf::from(&path), &f)?;
        let settings = f.settings.len() + f.games.iter().map(|g| g.settings.len()).sum::<usize>();
        Ok(ExportSummary { games: f.games.len() as u32, profiles: f.profiles.as_ref().map_or(0, |p| p.len() as u32), settings: settings as u32 })
    }).await
}

/// What importing a file would change, without changing anything.
#[tauri::command]
pub async fn settings_import_preview(st: State<'_, AppState>, path: String) -> Result<ImportSummary> {
    let db = st.db.clone();
    blocking(move || {
        let f = settings_file::read_file(&PathBuf::from(&path))?;
        settings_file::preview(&*lock(&db)?, &f)
    }).await
}

/// Back up the current settings (with the window's `ui` choices), then apply the file.
#[tauri::command]
pub async fn settings_import(st: State<'_, AppState>, path: String, ui: BTreeMap<String, String>) -> Result<ImportSummary> {
    let db = st.db.clone();
    let data_dir = st.data_dir.clone();
    blocking_job("settings_import", move || {
        let f = settings_file::read_file(&PathBuf::from(&path))?;
        let d = lock(&db)?;
        let backup = settings_file::save_backup(&data_dir, &settings_file::snapshot(&d, &ui)?)?;
        let mut done = gacha_core::progress::part(0.3, 1.0, || settings_file::apply(&d, &f))?;
        done.backup = backup.to_string_lossy().into_owned();
        Ok(done)
    }).await
}

/// Put back what an import changed. Returns the window's choices from before it.
#[tauri::command]
pub async fn settings_import_undo(st: State<'_, AppState>, backup: String) -> Result<BTreeMap<String, String>> {
    let db = st.db.clone();
    let data_dir = st.data_dir.clone();
    blocking_job("settings_import_undo", move || {
        let snap = settings_file::load_backup(&data_dir, &PathBuf::from(&backup))?;
        settings_file::restore(&*lock(&db)?, &snap)?;
        Ok(snap.ui)
    }).await
}


// ── gachamod's own updates ──
//
// Tauri's updater reads latest.json from the release GitHub marks Latest (tauri.conf.json: plugins > updater) and only
// accepts an installer signed with the release key. That release's version is the one every copy should run: any
// other version, higher or lower, is an update (`app_update::is_update`, set as the updater's version comparator), a
// lower one only when the release is a revert (`Meta::moves`).
// The `gachamod` object in latest.json (`app_update::Meta`, written by scripts/release.mjs) says whether it's a next
// version, a fix or a revert, which only changes the wording, and whether it's forced: a forced update downloads and
// installs without asking even with updates set to only tell, then the new version says so in one toast. With updates
// off nothing looks, forced or not. With automatic updates on (the default), gachamod looks at start
// and every 6 hours, downloads an update in the background and installs it when gachamod closes. The toast
// and Settings, About and updates offer to restart now instead. The install shows gachamod setup's window (src-setup,
// the setup.exe the installer puts next to gachamod) in gachamod's look; without it, NSIS's small progress window.
// gachamod running in the background (background.rs) rarely closes, so there the update installs as soon as nothing
// is going on, with setup's window hidden, and the new version starts in the background again
// (`install_in_background`).

const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Default)]
pub struct Updates {
    /// The update the last check found.
    found: Mutex<Option<Update>>,
    /// A downloaded and verified installer, run when gachamod closes unless the user restarts first (or, in the
    /// background, once nothing is going on).
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    /// One download at a time.
    downloading: AtomicBool,
    /// The version a background check last told about, so it says so once.
    told: Mutex<Option<String>>,
}

fn app_version(app: &AppHandle) -> String { app.package_info().version.to_string() }

fn auto_mode(app: &AppHandle) -> AutoMode {
    let st = app.state::<AppState>();
    let Ok(d) = st.db.lock() else { return AutoMode::Off };
    AutoMode::from_setting(d.setting(app_update::SETTING).ok().flatten().as_deref())
}

/// What latest.json says about `u` beside Tauri's fields.
fn meta(u: &Update) -> Meta { Meta::from_feed(&u.raw_json) }

/// The update may install without the player picking Update now: automatic updates are on, or it's forced and
/// updates aren't off.
fn installs_unasked(app: &AppHandle, u: &Update) -> bool {
    match auto_mode(app) { AutoMode::Install => true, AutoMode::Tell => meta(u).force, AutoMode::Off => false }
}

fn release_of(app: &AppHandle, u: &Update) -> Release {
    let m = meta(u);
    let mut r = Release::new(&u.version, u.body.as_deref(), u.date.map(|d| d.to_string()));
    r.kind = m.kind_for(&u.version, &app_version(app));
    r.force = m.force;
    r
}

/// What's known without asking the feed again.
fn status(app: &AppHandle, reachable: bool) -> UpdateCheck {
    let up = app.state::<Updates>();
    let ready = up.ready.lock().unwrap().as_ref().map(|(u, _)| u.version.clone());
    let found = up.found.lock().unwrap().as_ref().map(|u| release_of(app, u));
    // a download still counts while a check couldn't reach the feed (`ask` drops one the feed no longer points at)
    let release = found.or_else(|| up.ready.lock().unwrap().as_ref().map(|(u, _)| release_of(app, u)));
    let is_ready = matches!((&ready, &release), (Some(v), Some(r)) if *v == r.version);
    UpdateCheck { current: app_version(app), reachable, available: release.is_some(), ready: is_ready, release }
}

/// Where to get a new version by hand when the updater can't.
const RELEASES_HINT: &str = "Get the newest version from gachamod's releases page on GitHub";

/// Ask the feed. No answer (offline, GitHub busy, no release up yet) is `reachable: false`, since trying later can
/// fix it; an answer the updater can't use is an error, since it won't.
async fn ask(app: &AppHandle) -> Result<UpdateCheck> {
    use tauri_plugin_updater::Error as U;
    // the Latest release's version is the one to run, so a lower one is an update too
    let builder = app.updater_builder().timeout(Duration::from_secs(30))
        .version_comparator(|current, remote| app_update::is_update(&remote.version.to_string(), &current.to_string()));
    let res = match builder.build() {
        Ok(u) => u.check().await,
        Err(e) => Err(e),
    };
    match res {
        Ok(found) => {
            let found = found.filter(|u| meta(u).moves(&u.version, &app_version(app)));
            let up = app.state::<Updates>();
            // the feed points somewhere else now (a revert, or back to this version): a download of what it pointed
            // at before mustn't install
            let want = found.as_ref().map(|u| u.version.clone());
            let mut ready = up.ready.lock().unwrap();
            if ready.as_ref().is_some_and(|(u, _)| Some(&u.version) != want.as_ref()) {
                gacha_core::logs::info("Update: the Latest release changed, so the earlier download won't install");
                *ready = None;
            }
            drop(ready);
            *up.found.lock().unwrap() = found;
            Ok(status(app, true))
        }
        Err(e) => {
            gacha_core::logs::info(format!("Update check: {e}"));
            if matches!(e, U::Reqwest(_) | U::Network(_) | U::ReleaseNotFound) { return Ok(status(app, false)); }
            Err(Error::detailed(Error::Invalid(format!("gachamod couldn't read the update info. {RELEASES_HINT}")), e))
        }
    }
}

/// `ask` for the checks in the background, which only log.
async fn find(app: &AppHandle) -> UpdateCheck { ask(app).await.unwrap_or_else(|_| status(app, false)) }

/// Download and check the installer of `u`, keeping it for the restart or the quit.
async fn download(app: &AppHandle, mut u: Update) -> Result<()> {
    let up = app.state::<Updates>();
    if up.downloading.swap(true, Ordering::SeqCst) {
        return Err(Error::Conflict("The update is already downloading".into()));
    }
    // the check's 30 seconds would cut a slow download short
    u.timeout = Some(Duration::from_secs(30 * 60));
    let emitter = app.clone();
    let (mut done, mut last) = (0u64, 0u64);
    let res = u.download(move |chunk, total| {
        done += chunk as u64;
        // about every 256 KB, so the UI isn't flooded
        if done - last >= 256 * 1024 || total == Some(done) {
            last = done;
            let _ = emitter.emit(UPDATE_PROGRESS, serde_json::json!({ "done": done, "total": total }));
        }
    }, || {}).await;
    up.downloading.store(false, Ordering::SeqCst);
    let bytes = res.map_err(update_download_error)?;
    *up.ready.lock().unwrap() = Some((u, bytes));
    Ok(())
}

/// Why the update didn't download, in words a player can act on. The updater's own text goes to the log.
fn update_download_error(e: tauri_plugin_updater::Error) -> Error {
    use tauri_plugin_updater::Error as U;
    gacha_core::logs::warn(format!("Update download: {e}"));
    match e {
        U::Minisign(_) | U::SignedVersionMismatch { .. } | U::MissingSignedVersion | U::Base64(_) | U::SignatureUtf8(_) =>
            Error::Invalid(format!("The downloaded update didn't pass gachamod's signature check, so it won't be installed. {RELEASES_HINT}")),
        U::Reqwest(r) => Error::unreachable("GitHub", r.without_url()),
        // "Download request failed with status: 404 Not Found"
        U::Network(m) => match m.rsplit("status: ").next().and_then(|s| s.get(..3)).and_then(|s| s.parse::<u16>().ok()) {
            Some(status) => Error::Site { site: "GitHub".into(), status, message: format!("The update didn't download. {RELEASES_HINT}") },
            None => Error::detailed(Error::Invalid(format!("The update didn't download. {RELEASES_HINT}")), m),
        },
        U::Io(io) => Error::Io(io),
        other => Error::detailed(Error::Invalid(format!("The update didn't download. {RELEASES_HINT}")), other),
    }
}

/// Look for an update now.
#[tauri::command]
pub async fn app_update_check(app: AppHandle) -> Result<UpdateCheck> { ask(&app).await }

/// What the last check found and whether it's downloaded, without going online.
#[tauri::command]
pub fn app_update_status(app: AppHandle) -> UpdateCheck { status(&app, true) }

/// Install the update now: download it if it isn't yet, then run the installer, which closes gachamod and opens the
/// new version.
#[tauri::command]
pub async fn app_update_install(app: AppHandle) -> Result<()> {
    let up = app.state::<Updates>();
    let found = up.found.lock().unwrap().clone();
    let have = up.ready.lock().unwrap().as_ref().map(|(u, _)| u.version.clone());
    if let Some(f) = found.filter(|f| have.as_deref() != Some(f.version.as_str())) {
        download(&app, f).await?;
    }
    // closing now would cut off mods being moved or written halfway
    if gacha_core::progress::busy() {
        return Err(Error::Invalid("gachamod is installing mods right now. Update once that's done".into()));
    }
    let Some((u, bytes)) = up.ready.lock().unwrap().take() else {
        return Err(Error::Invalid("There's no update to install. Check for updates first".into()));
    };
    // setup's window takes over once gachamod has closed, and opens the new version
    if hand_to_setup(&u, &bytes, Then::Open) {
        app.exit(0);
        return Ok(());
    }
    gacha_core::logs::quitting();
    // on Windows this starts the installer and ends the process
    if let Err(e) = u.install(&bytes) {
        *up.ready.lock().unwrap() = Some((u, bytes));
        return Err(Error::detailed(Error::Invalid("The installer didn't start".into()), e));
    }
    app.restart()
}

/// Automatic updates: at start and every 6 hours, unless turned off. An update downloads quietly and a toast says
/// it's ready (in the background with nothing going on, it installs right away); set to only tell, a toast says it's
/// out and nothing downloads. A forced update downloads either way and says nothing until it's installed.
pub fn start_auto_update(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // give the window time to start listening for the toast
        tokio::time::sleep(Duration::from_secs(12)).await;
        loop {
            if auto_mode(&app) != AutoMode::Off {
                let c = find(&app).await;
                let found = app.state::<Updates>().found.lock().unwrap().clone();
                if let Some(u) = found {
                    let said = serde_json::json!({ "version": u.version, "kind": release_of(&app, &u).kind });
                    let force = meta(&u).force;
                    if !installs_unasked(&app, &u) {
                        let up = app.state::<Updates>();
                        let mut told = up.told.lock().unwrap();
                        if told.as_deref() != Some(u.version.as_str()) {
                            let _ = app.emit(UPDATE_FOUND, &said);
                            *told = Some(u.version.clone());
                        }
                    } else if !c.ready {
                        match download(&app, u).await {
                            Ok(()) => {
                                if !force { let _ = app.emit(UPDATE_READY, &said); }
                                if crate::background::idle(&app) { install_in_background(&app); }
                            }
                            Err(e) => gacha_core::logs::warn(format!("Update download: {e}")),
                        }
                    }
                }
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// A forced update is about to install without asking: keep what it is, so the new version can say so once.
fn note_forced(app: &AppHandle, u: &Update) {
    if !meta(u).force { return; }
    let said = serde_json::json!({ "version": u.version, "kind": release_of(app, u).kind });
    let st = app.state::<AppState>();
    let Ok(d) = st.db.lock() else { return };
    let _ = d.set_setting_json(FORCED, &said);
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Done { pub version: String, pub kind: Kind }

/// A forced update installed this version without asking: what to tell the player, once.
#[tauri::command]
pub fn app_update_done(app: AppHandle, st: State<'_, AppState>) -> Result<Option<Done>> {
    let d = lock(&st.db)?;
    let Some(done) = d.setting(FORCED)? else { return Ok(None) };
    d.clear_setting(FORCED)?;
    // an install that didn't happen (cancelled, failed) leaves nothing to tell
    Ok(serde_json::from_str::<Done>(&done).ok().filter(|x| !app_update::is_update(&x.version, &app_version(&app))))
}

/// At quit: run a downloaded update's installer, without opening gachamod again after. Only with automatic updates
/// on, or a forced update with updates not off, so turning them off after a download keeps this version.
pub fn install_on_quit(app: &AppHandle) {
    let Some(up) = app.try_state::<Updates>() else { return };
    let mut ready = up.ready.lock().unwrap();
    if !ready.as_ref().is_some_and(|(u, _)| installs_unasked(app, u)) { return; }
    let Some((u, bytes)) = ready.take() else { return };
    drop(ready);
    note_forced(app, &u);
    if hand_to_setup(&u, &bytes, Then::Closed) { return; }
    if let Err(e) = u.restart_after_install(false).install(&bytes) {
        gacha_core::logs::warn(format!("Update install at quit: {e}"));
    }
}

/// gachamod runs in the background with nothing going on (`background::idle`, which the caller checks): install a
/// downloaded update now, since a copy in the background rarely quits. Only with automatic updates on (or a forced
/// update with updates not off), and only
/// through a gachamod setup that installs with its window hidden and starts the new version in the background
/// (`--quiet --open-background`). Never the updater's own install here: it would start the new version with this
/// copy's arguments (a `gachamod://play` start would start the game again) or with its window.
/// True: setup has the update and gachamod is quitting. False: nothing changed, and the update still installs at quit
/// or with Restart now.
pub fn install_in_background(app: &AppHandle) -> bool {
    let Some(up) = app.try_state::<Updates>() else { return false };
    if gacha_core::progress::busy() { return false; }
    // held until it's taken, so a second call can't hand the same update over again
    let mut ready = up.ready.lock().unwrap();
    let Some((u, bytes)) = ready.as_ref() else { return false };
    if !installs_unasked(app, u) { return false; }
    note_forced(app, u);
    if !hand_to_setup(u, bytes, Then::Background) {
        // it still installs at quit, which notes it again
        let st = app.state::<AppState>();
        if let Ok(d) = st.db.lock() { let _ = d.clear_setting(FORCED); };
        return false;
    }
    let version = u.version.clone();
    // setup has it now: the install at quit mustn't hand it over a second time
    ready.take();
    drop(ready);
    gacha_core::logs::info(format!("Update: installing {version} in the background"));
    app.exit(0);
    true
}

/// What gachamod setup does once it has installed an update gachamod handed over.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Then {
    /// gachamod was quitting anyway, so it stays closed.
    Closed,
    /// Restart now: open the new version (`--open`).
    Open,
    /// gachamod ran in the background: setup's window stays hidden unless the install fails (`--quiet`) and the new
    /// version starts with only its tray icon (`--open-background`).
    Background,
}

/// Start gachamod setup to install a downloaded update: `setup.exe --apply <installer> --sig <file>`, plus what to do
/// after (`Then`). Setup checks the signature again, waits for gachamod to close and runs the installer quietly with
/// its own progress window, or none (`Then::Background`). False when there's no setup.exe that can (a plain `tauri
/// build`, a dev build, or an older setup.exe the installer couldn't replace), so nothing was started.
fn hand_to_setup(u: &Update, bytes: &[u8], then: Then) -> bool {
    let Some(setup) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("setup.exe"))) else { return false };
    // an older setup.exe ignores --apply and would open its usual window instead (src-setup cli.rs APPLY_MARK), and
    // one without --quiet and --open-background would show its window and leave gachamod closed (APPLY_QUIET_MARK)
    const KNOWS_APPLY: &[u8] = b"gachamod-setup:apply-v1";
    const KNOWS_QUIET: &[u8] = b"gachamod-setup:apply-quiet-v1";
    let Ok(prog) = std::fs::read(&setup) else { return false };
    let knows = |mark: &[u8]| prog.windows(mark.len()).any(|w| w == mark);
    if !knows(KNOWS_APPLY) || (then == Then::Background && !knows(KNOWS_QUIET)) { return false; }
    drop(prog);
    // a zipped update (older release files) is left to the updater, which unpacks it
    if bytes.starts_with(b"PK") { return false; }
    // setup clears out folders by this name in %TEMP% a day later if the update never ran
    let dir = std::env::temp_dir().join(format!("gachamod-setup-update-{}", std::process::id()));
    let exe = dir.join(format!("gachamod_{}_x64-setup.exe", u.version));
    let sig = dir.join("update.sig");
    let written = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&exe, bytes)).and_then(|_| std::fs::write(&sig, &u.signature));
    if let Err(e) = written {
        gacha_core::logs::warn(format!("Update: couldn't save the installer for setup: {e}"));
        let _ = std::fs::remove_dir_all(&dir);
        return false;
    }
    let mut cmd = std::process::Command::new(&setup);
    cmd.arg("--apply").arg(&exe).arg("--sig").arg(&sig).arg("--apply-version").arg(&u.version);
    match then {
        Then::Closed => {}
        Then::Open => { cmd.arg("--open"); }
        Then::Background => { cmd.arg("--quiet").arg("--open-background"); }
    }
    match cmd.spawn() {
        Ok(_) => true,
        Err(e) => {
            gacha_core::logs::warn(format!("Update: setup didn't start: {e}"));
            let _ = std::fs::remove_dir_all(&dir);
            false
        }
    }
}

/// gachamod is closing to start again (as administrator): the new copy installs the update itself, so this one
/// doesn't run the installer under it.
pub fn skip_update_on_quit(app: &AppHandle) {
    if let Some(up) = app.try_state::<Updates>() { up.ready.lock().unwrap().take(); }
}
