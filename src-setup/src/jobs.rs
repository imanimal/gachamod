//! Installing, repairing and uninstalling. NSIS does the work, silently (/S): the installer inside this setup or one
//! downloaded from GitHub, and the uninstall.exe NSIS put next to gachamod. These run it, report progress to the
//! window ("setup-step" events) and check the result.
use crate::code_guard;
use crate::payload::Payload;
use crate::{files, leave, sys};
use gacha_trust::{Folder, Held};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

include!(concat!(env!("OUT_DIR"), "/consts.rs"));

/// Set by the window's Stop button; the running installer is ended.
pub static STOP: AtomicBool = AtomicBool::new(false);

const UNPACK: &str = "Couldn't unpack the installer into";
const HOLD_COPY: &str = "Windows security may be checking the new files, or gachamod is slow to close.";
const HOLD_CLOSE: &str = "gachamod is finishing what it was doing before it closes.";
const HOLD_NET: &str = "The connection to GitHub is slow or blocked.";
const HOLD_REMOVE: &str = "gachamod or a file in the gachamod folder may still be open.";
const HOLD_DATA: &str = "There's a lot to move. Windows asks first if something is too big for the Recycle Bin.";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// unpack, download, verify, close, copy, remove, mods, data or done.
    pub step: &'static str,
    pub text: String,
    /// How far along this step is, 0 to 1, when that can be told.
    pub value: Option<f64>,
    /// What could be holding the step, shown when it takes long.
    pub hold: Option<&'static str>,
}

fn report(app: &AppHandle, step: &'static str, text: impl Into<String>, value: Option<f64>, hold: Option<&'static str>) {
    let _ = app.emit("setup-step", Step { step, text: text.into(), value, hold });
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOpts {
    /// A folder picked under Options; empty means the usual one. An update always goes where gachamod is. The page has asked
    /// for the one gachamod gets inside it already (`files::install_dir`), which leaves that one as it is.
    pub dir: Option<String>,
    pub desktop: bool,
    /// The quickstart shortcut, which starts the game gachamod last had open, with mods.
    pub quickstart: bool,
    pub admin: bool,
    /// The games picked on the card (ids), for a fresh install's note to gachamod (games.rs).
    #[serde(default)]
    pub games: Vec<String>,
}

fn mb(n: f64) -> String { format!("{:.0}", n / 1_048_576.0) }

/// An installer that was checked, held so that it can't be swapped until NSIS is done with it.
pub struct Installer {
    file: Held,
    /// The folder setup saved it in, which goes with it. None: gachamod's, for an update.
    folder: Option<Folder>,
}

impl Installer {
    /// Save an installer in a folder of its own. `bytes` were checked, or come from setup's own file. `failed` is what the
    /// player reads when it can't be saved, up to the folder's name.
    fn save(name: &str, bytes: &[u8], failed: &str) -> Result<Installer, String> {
        let told = |at: &Path, e: std::io::Error| format!("{failed} {}: {e}", at.display());
        let folder = Folder::new().map_err(|e| told(&std::env::temp_dir(), e))?;
        let file = folder.put(name, bytes).map_err(|e| told(folder.path(), e))?;
        Ok(Installer { file, folder: Some(folder) })
    }

    /// The installer inside this setup.
    pub fn inside(p: &Payload) -> Result<Installer, String> {
        let bytes = p.installer().map_err(|e| format!("Couldn't unpack the installer: {e}"))?;
        Installer::save(&format!("gachamod_{}_setup.exe", p.meta.version), &bytes, UNPACK)
    }

    /// An update gachamod downloaded, with its signature file.
    pub fn update(exe: &Path, sig: Option<&Path>) -> Result<Installer, String> { Installer::signed(exe, sig, UPDATE_PUBKEY) }

    /// Held first, then checked: nobody can put another file in between. As administrator it's copied to where only
    /// administrators can write, since the folder it came in may be anybody's.
    fn signed(exe: &Path, sig: Option<&Path>, key: &str) -> Result<Installer, String> {
        let unread = |e| format!("Couldn't read the update in {}: {e}", exe.display());
        let file = Held::open(exe).map_err(unread)?;
        let bytes = file.read().map_err(unread)?;
        let sig = sig.and_then(|s| std::fs::read_to_string(s).ok()).ok_or("The update came without a signature, so it wasn't used.")?;
        verify_with(key, &bytes, &sig)?;
        if !gacha_trust::elevated() { return Ok(Installer { file, folder: None }); }
        let name = exe.file_name().unwrap_or_default().to_string_lossy();
        Installer::save(&name, &bytes, UNPACK)
    }

    /// Start NSIS with its own windows, or with the switches in `args`.
    pub fn start(&self, args: &str) -> std::io::Result<Child> { Command::new(self.file.path()).raw_arg(args).spawn() }

    /// The same, and wait. NSIS's exit code, 2 (its own for a failure) when it didn't start.
    pub fn run(&self, args: &str) -> i32 { self.start(args).and_then(|mut nsis| nsis.wait()).ok().and_then(|s| s.code()).unwrap_or(2) }

    /// Start NSIS with no window (`/S`), for setup's own. NSIS unpacks programs it loads into %TEMP%, so as administrator
    /// that's the folder only administrators can write to. Never with `/R`: gachamod would start with that %TEMP%.
    fn start_quietly(&self, args: &str, own_temp: bool) -> std::io::Result<Child> {
        let mut cmd = Command::new(self.file.path());
        if let (true, Some(f)) = (own_temp, &self.folder) { cmd.env("TEMP", f.path()).env("TMP", f.path()); }
        cmd.raw_arg(args).spawn()
    }
}

/// Run an NSIS installer and wait, telling the window how far the copy of gachamod.exe has got.
fn run_nsis(app: &AppHandle, installer: &Installer, args: &str, dir: &Path, app_size: u64, verb: &str) -> Result<(), String> {
    STOP.store(false, Ordering::SeqCst);
    let target = dir.join(sys::APP_EXE);
    let before = std::fs::metadata(&target).ok().map(|m| (m.len(), m.modified().ok()));
    report(app, "copy", format!("{verb} gachamod"), (app_size > 0).then_some(0.0), Some(HOLD_COPY));
    let mut child = installer.start_quietly(args, gacha_trust::elevated()).map_err(|e| format!("Couldn't start the installer: {e}"))?;
    let mut best = 0.0f64;
    let mut writing = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return match status.code() {
                    Some(0) => Ok(()),
                    Some(c) => Err(nsis_failure(c, dir)),
                    None => Err("The installer stopped.".into()),
                };
            }
            Ok(None) => {}
            Err(e) => return Err(format!("Lost track of the installer: {e}")),
        }
        if STOP.swap(false, Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Stopped. Run setup again to finish, or pick Repair.".into());
        }
        if let (Ok(m), true) = (std::fs::metadata(&target), app_size > 0) {
            let now = (m.len(), m.modified().ok());
            // a fresh install writes a new file; an update rewrites the old one from the start
            if !writing { writing = before.as_ref().map_or(true, |b| now.1 != b.1 || now.0 < b.0); }
            if writing {
                best = best.max((now.0 as f64 / app_size as f64).min(1.0));
                report(app, "copy", format!("{verb} gachamod ({} of {} MB)", mb(best * app_size as f64), mb(app_size as f64)), Some(best), Some(HOLD_COPY));
            }
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

fn nsis_failure(code: i32, dir: &Path) -> String {
    if sys::running_in(dir) { return "gachamod is open and didn't close. Close it, then try again.".into(); }
    match code {
        1 => "The installer was cancelled.".into(),
        2 => "The installer stopped partway. A newer gachamod may be installed, or a file in the gachamod folder is in use.".into(),
        c => format!("The installer stopped with code {c}."),
    }
}

/// What every install and repair checks at the end.
fn finish(app: &AppHandle, dir: &Path, admin: bool) -> Result<PathBuf, String> {
    let exe = dir.join(sys::APP_EXE);
    if !exe.exists() { return Err(format!("The installer finished, but gachamod.exe isn't in {}.", dir.display())); }
    if !admin { sys::clear_admin_flag(&exe); }
    report(app, "done", "Done", Some(1.0), None);
    Ok(dir.to_path_buf())
}

/// Install or update from the installer inside this setup.
pub fn install(app: &AppHandle, payload: &Payload, o: &InstallOpts) -> Result<PathBuf, String> {
    let installed = sys::installed();
    let dir = match (&installed, o.dir.as_deref().map(str::trim).filter(|d| !d.is_empty())) {
        (Some(i), _) => i.dir.clone(),
        (None, Some(d)) => files::install_dir(Path::new(d)),
        (None, None) => sys::usual_dir(),
    };
    report(app, "unpack", "Unpacking the installer", None, None);
    let installer = Installer::inside(payload)?;
    // src-tauri/windows/hooks.nsh reads these, so the installer doesn't ask again
    let _ = sys::set_pref("adminAsked", "1");
    let _ = sys::set_pref("admin", if o.admin { "1" } else { "0" });
    let _ = sys::set_pref("desktopShortcut", if o.desktop { "1" } else { "0" });
    let _ = sys::set_pref("quickstartShortcut", if o.quickstart { "1" } else { "0" });
    if sys::running_in(&dir) { report(app, "close", "Closing gachamod", None, Some(HOLD_CLOSE)); }
    let verb = if installed.is_some() { "Updating" } else { "Copying" };
    run_nsis(app, &installer, &format!("/S /D={}", dir.display()), &dir, payload.meta.app_size, verb)?;
    finish(app, &dir, o.admin)
}

/// Put gachamod's files, shortcuts and registry entries back: the installer inside this setup when it carries the
/// installed version, else GitHub's Latest release (what every copy should run), checked against the update key.
pub async fn repair(app: AppHandle, payload: Option<Payload>, dir: PathBuf) -> Result<PathBuf, String> {
    let installed = sys::installed().and_then(|i| i.version);
    let own = payload.filter(|p| installed.as_deref().map_or(true, |v| sys::version_cmp(&p.meta.version, v).is_eq()));
    let size_now = std::fs::metadata(dir.join(sys::APP_EXE)).map(|m| m.len()).unwrap_or(0);
    let (installer, size) = match own {
        Some(p) => {
            report(&app, "unpack", "Unpacking the installer", None, None);
            (Installer::inside(&p)?, p.meta.app_size)
        }
        None => (download_newest(&app).await?, size_now),
    };
    run_installer(app, installer, size, dir, "Putting back").await
}

/// Install GitHub's Latest release, higher or lower than the copy there, for when this setup has no other version
/// inside it (the setup.exe next to gachamod, or a download of the installed version). It works without opening gachamod, so a copy that won't start can still update.
pub async fn update(app: AppHandle, dir: PathBuf) -> Result<PathBuf, String> {
    let size = std::fs::metadata(dir.join(sys::APP_EXE)).map(|m| m.len()).unwrap_or(0);
    let installer = download_newest(&app).await?;
    run_installer(app, installer, size, dir, "Updating").await
}

/// Install an update gachamod downloaded (`--apply`). The app's updater checked it already; it's checked again here
/// because the file waited on the disk, and held from then on. Then this waits for gachamod to close and runs the installer the way the
/// updater would (/UPDATE: no questions, shortcuts left as they are), quietly, with this window showing progress (or
/// hidden, for `--quiet`). The installer stays on failure so Try again can use it.
pub async fn apply(app: AppHandle, exe: PathBuf, sig: Option<PathBuf>, dir: PathBuf) -> Result<PathBuf, String> {
    report(&app, "verify", "Checking the download", None, None);
    let (check, sig_file) = (exe.clone(), sig.clone());
    let installer = tauri::async_runtime::spawn_blocking(move || Installer::update(&check, sig_file.as_deref())).await.map_err(|e| e.to_string())??;
    let size = std::fs::metadata(dir.join(sys::APP_EXE)).map(|m| m.len()).unwrap_or(0);
    let admin = sys::pref("admin").as_deref() == Some("1");
    tauri::async_runtime::spawn_blocking(move || {
        // gachamod started this window and is quitting; give it a moment before the installer closes it
        for _ in 0..80 {
            if !sys::running_in(&dir) { break; }
            report(&app, "close", "Waiting for gachamod to close", None, Some(HOLD_CLOSE));
            std::thread::sleep(Duration::from_millis(125));
        }
        run_nsis(&app, &installer, &format!("/S /UPDATE /D={}", dir.display()), &dir, size, "Updating")?;
        drop(installer);
        // the installer, its signature and the folder gachamod put them in, once it's empty
        let _ = std::fs::remove_file(&exe);
        if let Some(s) = &sig { let _ = std::fs::remove_file(s); }
        if let Some(folder) = exe.parent() { let _ = std::fs::remove_dir(folder); }
        finish(&app, &dir, admin)
    }).await.map_err(|e| e.to_string())?
}

/// Run an installer over the copy in `dir`, quietly, then check the result.
async fn run_installer(app: AppHandle, installer: Installer, size: u64, dir: PathBuf, verb: &'static str) -> Result<PathBuf, String> {
    let admin = sys::pref("admin").as_deref() == Some("1");
    tauri::async_runtime::spawn_blocking(move || {
        if sys::running_in(&dir) { report(&app, "close", "Closing gachamod", None, Some(HOLD_CLOSE)); }
        run_nsis(&app, &installer, &format!("/S /D={}", dir.display()), &dir, size, verb)?;
        finish(&app, &dir, admin)
    }).await.map_err(|e| e.to_string())?
}

fn net_err(e: reqwest::Error) -> String {
    if e.is_connect() || e.is_timeout() { "Couldn't reach GitHub. Check your internet connection.".into() }
    else if let Some(s) = e.status() { format!("GitHub answered {s}.") }
    else { format!("The download failed: {e}") }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().user_agent("gachamod-setup").connect_timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())
}

/// Which build this setup came with (gacha-core `BUILD`): the copy next to gachamod is of the same one.
const BUILD: u64 = {
    let (text, mut n, mut i) = (include_bytes!("../../crates/gacha-core/build.txt"), 0, 0);
    while i < text.len() { if text[i].is_ascii_digit() { n = n * 10 + (text[i] - b'0') as u64; } i += 1; }
    n
};

struct Release { version: String, kind: Option<String>, build: Option<u64>, url: String, sig: String }

/// The newest release's version and Windows installer, from the note the app's updater reads.
async fn newest(client: &reqwest::Client, wait: Duration) -> Result<Release, String> {
    let text = tokio::time::timeout(wait, async { client.get(LATEST_JSON).send().await?.error_for_status()?.text().await }).await
        .map_err(|_| format!("GitHub didn't answer for {} seconds.", wait.as_secs()))?.map_err(net_err)?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|_| "Couldn't read GitHub's answer about the newest version.".to_string())?;
    let p = &v["platforms"]["windows-x86_64"];
    let (Some(url), Some(sig)) = (p["url"].as_str(), p["signature"].as_str()) else { return Err("The newest release has no Windows installer.".into()) };
    // the release kind the app's updater reads too: next, fix or revert (missing on older releases)
    let kind = v["gachamod"]["kind"].as_str().map(String::from);
    Ok(Release { version: v["version"].as_str().unwrap_or("").trim_start_matches('v').to_string(), kind, build: v["gachamod"]["build"].as_u64(), url: url.into(), sig: sig.into() })
}

/// GitHub's Latest release, for the window to offer when it differs from the installed copy.
#[derive(Serialize)]
pub struct Latest {
    pub version: String,
    pub kind: Option<String>,
    /// It's a newer build than this setup's, which the version alone can't say.
    pub newer: bool,
}

pub async fn latest_version() -> Result<Latest, String> {
    let r = newest(&client()?, Duration::from_secs(10)).await?;
    if r.version.is_empty() { Err("GitHub's answer about the newest version has no version number.".into()) } else { Ok(Latest { version: r.version, kind: r.kind, newer: r.build.is_some_and(|b| b > BUILD) }) }
}

/// Download the newest release's installer (the one the app's updater uses) and check its signature.
async fn download_newest(app: &AppHandle) -> Result<Installer, String> {
    report(app, "download", "Asking GitHub for the newest gachamod", None, Some(HOLD_NET));
    let client = client()?;
    let wait = Duration::from_secs(30);
    let Release { version, url, sig, .. } = newest(&client, wait).await?;
    let mut resp = tokio::time::timeout(wait, client.get(&url).send()).await.map_err(|_| "GitHub didn't answer for 30 seconds.".to_string())?
        .map_err(net_err)?.error_for_status().map_err(net_err)?;
    let total = resp.content_length().unwrap_or(0);
    let mut bytes: Vec<u8> = Vec::with_capacity(total as usize);
    let mut last = std::time::Instant::now() - Duration::from_secs(1);
    loop {
        let chunk = tokio::time::timeout(wait, resp.chunk()).await.map_err(|_| "The download stalled for 30 seconds.".to_string())?.map_err(net_err)?;
        let Some(c) = chunk else { break };
        bytes.extend_from_slice(&c);
        if last.elapsed() >= Duration::from_millis(100) {
            last = std::time::Instant::now();
            let size = if total > 0 { format!(" ({} of {} MB)", mb(bytes.len() as f64), mb(total as f64)) } else { format!(" ({} MB)", mb(bytes.len() as f64)) };
            report(app, "download", format!("Downloading gachamod {version}{size}"), (total > 0).then(|| bytes.len() as f64 / total as f64), Some(HOLD_NET));
        }
    }
    report(app, "verify", "Checking the download", None, None);
    verify_with(UPDATE_PUBKEY, &bytes, &sig)?;
    // the version is only the site's word, so it stays out of the file's name
    Installer::save("gachamod_newest_setup.exe", &bytes, "Couldn't save the download into")
}

/// The same check the app's updater makes: signed with the key in src-tauri/tauri.conf.json.
fn verify_with(key: &str, data: &[u8], sig: &str) -> Result<(), String> {
    use base64::Engine;
    let text = |s: &str| base64::engine::general_purpose::STANDARD.decode(s.trim()).ok().and_then(|b| String::from_utf8(b).ok());
    let bad = || "The download isn't signed with gachamod's key, so it wasn't used.".to_string();
    let key = minisign_verify::PublicKey::decode(&text(key).ok_or_else(bad)?).map_err(|_| bad())?;
    let sig = minisign_verify::Signature::decode(&text(sig).ok_or_else(bad)?).map_err(|_| bad())?;
    key.verify(data, &sig, true).map_err(|_| bad())
}

/// Skin switching in Silver Palace puts two program files into the game's folder (gacha-core paks/silverium.rs). The game would go
/// on loading them once gachamod is gone, so they go first. Only the ones gachamod put there, unchanged.
fn take_out_silverium(data: &Path) -> Left {
    let mut left = Left::new();
    let Ok(win) = std::fs::read_to_string(data.join("silverium").join("in-game.txt")) else { return left };
    let win = PathBuf::from(win.trim());
    let list = win.join("SilveriumMods").join("gachamod-silverium.json");
    let Ok(ours) = std::fs::read_to_string(&list) else { return left };
    // the runtime is Silverium's own or one of gachamod's builds of it
    for (name, sizes) in [("winmm.dll", &[7_920_488][..]), ("SilveriumRuntime.asi", &[679_424, 683_520, 715_264])] {
        let at = win.join(name);
        if ours.contains(name) && std::fs::metadata(&at).is_ok_and(|m| sizes.contains(&m.len())) && !gone(&at) { left.push(at.display().to_string()); }
    }
    if !left.is_empty() { return left; }
    // the runtime's settings, a few lines of text
    if ours.contains("SilveriumPatterns.json") { let _ = std::fs::remove_file(win.join("SilveriumPatterns.json")); }
    let _ = std::fs::remove_file(list);
    left
}

/// Files that are still in a game's folder. They never stop an uninstall: `uninstall` asks Windows for permission once, and its last page names what stays.
pub type Left = Vec<String>;

/// Delete a file. A program the game has loaded can't be deleted, but renamed: no game loads it by that name. As administrator Windows deletes it at the next start.
fn gone(at: &Path) -> bool {
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
    if std::fs::remove_file(at).is_ok() { return true; }
    if let Ok(m) = std::fs::metadata(at) { let mut p = m.permissions(); #[allow(clippy::permissions_set_readonly_false)] p.set_readonly(false); let _ = std::fs::set_permissions(at, p); }
    if std::fs::remove_file(at).is_ok() { return true; }
    let mut old = at.as_os_str().to_owned();
    old.push(".gachamod-old");
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(at, &old).is_err() { return false; }
    // SAFETY: the string is NUL-ended and outlives the call; no new name means delete.
    unsafe { MoveFileExW(sys::wide(&old).as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    true
}

/// What gachamod put into the games' folders goes with gachamod. What couldn't go comes back.
fn take_out_of_the_game() -> Left {
    let mut left = Left::new();
    for d in sys::data_dirs() { left.extend(take_out_silverium(&d)); }
    // ReShade and OptiScaler (gacha-core ingame_files.rs): what is on its list and still has the size it had
    for d in sys::data_dirs() {
        let list = d.join("in-game-files.json");
        let Some(items) = std::fs::read(&list).ok().and_then(|b| serde_json::from_slice::<Vec<serde_json::Value>>(&b).ok()) else { continue };
        // the list lies where any program can write: only these names beside an Unreal game's exe (gacha-core ingame_files.rs `may_be`)
        let may_be = |p: &Path| {
            let up: Vec<String> = p.components().rev().take(4).map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
            let up: Vec<&str> = up.iter().map(String::as_str).collect();
            p.is_absolute() && !p.components().any(|c| matches!(c, std::path::Component::ParentDir)) && match up[..] {
                ["d3d12core.dll", "d3d12_optiscaler", "win64", "binaries"] => true,
                [name, "win64", "binaries", _] => ["dxgi.dll", "reshade64.dll", "reshade.ini", "optiscaler.ini", "amd_fidelityfx_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll",
                    "amd_fidelityfx_framegeneration_dx12.dll", "libxess.dll", "libxell.dll", "libxess_fg.dll"].contains(&name),
                _ => false,
            }
        };
        // a settings file is written to by the program in the game: it's gachamod's while the program beside it is
        let same = |i: &serde_json::Value| i["path"].as_str().and_then(|p| std::fs::metadata(p).ok()).map(|m| Some(m.len()) == i["size"].as_u64());
        let folder = |i: &serde_json::Value| i["path"].as_str().and_then(|p| Path::new(p).parent().map(Path::to_path_buf));
        let set = |i: &serde_json::Value| i["settings"] == true;
        let ours: Vec<PathBuf> = items.iter().filter(|i| if set(i) { !items.iter().any(|p| !set(p) && folder(p) == folder(i) && same(p) == Some(false)) } else { same(i) == Some(true) })
            .filter_map(|i| i["path"].as_str().map(PathBuf::from)).filter(|p| may_be(p)).collect();
        let held: Left = ours.into_iter().filter(|at| at.is_file() && !gone(at)).map(|at| at.display().to_string()).collect();
        if held.is_empty() { let _ = std::fs::remove_file(list); }
        left.extend(held);
    }
    // sounds, settings, and mods for Endfield Framework (gacha-core placed.rs): the game's own files come back
    for d in sys::data_dirs() {
        left.extend(crate::placed::take_out_all(&d));
    }
    // the mod loader in Neverness to Everness (gacha-core paks/sigcheck.rs): the same two files, by name and size
    for d in sys::data_dirs() {
        let note = d.join("nte-loader").join("in-game.txt");
        let Ok(win) = std::fs::read_to_string(&note) else { continue };
        let had = left.len();
        for (win, (name, size)) in win.lines().map(|l| PathBuf::from(l.trim())).flat_map(|w| [("UniversalSigBypasser.asi", 42_496), ("version.dll", 2_568_424), ("dsound.dll", 2_568_424)].map(|f| (w.clone(), f))) {
            let at = win.join(name);
            if std::fs::metadata(&at).is_ok_and(|m| m.len() == size) && !gone(&at) { left.push(at.display().to_string()); }
        }
        if left.len() == had { let _ = std::fs::remove_file(note); }
    }
    for d in sys::data_dirs() {
        left.extend(take_out_anomaly(&d));
        left.extend(take_out_programs(&d));
    }
    left
}

/// Anomaly in Neverness to Everness (gacha-core paks/anomaly.rs): its dwmapi.dll, by size, and the folder beside that which gachamod made.
/// The note lies where any program can write, so only a folder with a game's exe counts, by its real path.
fn take_out_anomaly(data: &Path) -> Left {
    let mut left = Left::new();
    let note = data.join("anomaly").join("in-game.txt");
    let Ok(all) = std::fs::read_to_string(&note) else { return left };
    for win in all.lines().map(|l| PathBuf::from(l.trim())).filter(|w| leave::local(w)) {
        let Ok((win, _held)) = gacha_trust::hold_folder(&win) else { continue };
        let (home, entry) = (win.join("Anomaly"), win.join("dwmapi.dll"));
        if !win.ends_with("Binaries/Win64") || !home.join("gachamod.json").is_file() || std::fs::symlink_metadata(&home).map_or(true, |m| !m.is_dir()) { continue; }
        if std::fs::metadata(&entry).is_ok_and(|m| m.len() == 56_832) && !gone(&entry) { left.push(entry.display().to_string()); }
        if std::fs::remove_dir_all(&home).is_err() { left.push(home.display().to_string()); }
    }
    if left.is_empty() { let _ = std::fs::remove_file(note); }
    left
}

/// gachamod's uninstaller in its folder. In a folder shared with a game, an uninstall.exe can be the game's: that one is
/// neither run nor deleted.
pub fn uninstaller(dir: &Path) -> Option<PathBuf> { Some(dir.join("uninstall.exe")).filter(|f| files::ours(f)) }

/// Run gachamod's uninstaller with `args` and wait. Its exit code, None when it was ended.
///
/// It lies in a folder any program can write to and nothing says what should be in it, so a setup that runs as
/// administrator doesn't hand that on: the uninstaller runs as the signed-in user, whose gachamod it is (NSIS installs for
/// one Windows account). What that user can't do, this does: close a gachamod that runs as administrator, and delete
/// gachamod's files from a folder only administrators can write to.
pub fn run_uninstaller(dir: &Path, args: &str) -> Result<Option<i32>, String> {
    let un = uninstaller(dir).ok_or("gachamod's uninstaller isn't there")?;
    if !gacha_trust::elevated() { return Command::new(&un).raw_arg(args).status().map(|s| s.code()).map_err(|e| e.to_string()); }
    if !args.is_empty() { sys::close_app(dir); }
    let code = gacha_trust::start_as_user(&un, args)?.wait();
    if code == 0 && !args.is_empty() { for f in [sys::APP_EXE, "gachamod-cli.exe", "quickstart.ico"].iter().map(|n| dir.join(n)).filter(|f| files::ours(f)) { let _ = std::fs::remove_file(f); } }
    Ok(Some(code))
}

/// Programs of mods and what loads them (gacha-core paks/code.rs): what gachamod's list beside each game's exe names, by the rule that wrote it
/// (`code_guard`, the same file).
fn take_out_programs(data: &Path) -> Left {
    let mut left = Left::new();
    for win in code_guard::places(data).iter().filter(|w| leave::local(w)) {
        let Ok((win, _held)) = gacha_trust::hold_folder(win) else { continue };
        if code_guard::clear(&win) > 0 { left.push(win.display().to_string()); }
    }
    if left.is_empty() { let _ = std::fs::remove_file(data.join(code_guard::PLACES)); }
    left
}

/// Uninstall with NSIS's uninstaller, run in place so this can wait for it, then tidy what it can't (itself and the
/// folder). With `delete_data`, gachamod's data goes to the Recycle Bin, all but the Mods folders in it, and its registry
/// choices are removed. With `take_mods`, the mods that are on come out of Silver Palace and Neverness to Everness: checked
/// before anything else changes, and done once gachamod is gone, which would put them back.
///
/// Nothing stops it: what one step can't do is tried another way, then left and named (`Uninstalled::left`).
pub fn uninstall(app: &AppHandle, dir: &Path, delete_data: bool, take_mods: bool) -> Uninstalled {
    let data = sys::data_dirs();
    let going = if delete_data { leave::goes(&data).unwrap_or_default() } else { Vec::new() };
    // a mod whose own copy wouldn't stay isn't taken out of the game
    let mods = take_mods && leave::can_take_out(&data, &going).is_ok();
    take_out_of_the_game();
    if sys::running_in(dir) { report(app, "close", "Closing gachamod", None, Some(HOLD_CLOSE)); }
    report(app, "remove", "Removing gachamod", None, Some(HOLD_REMOVE));
    let ran = if uninstaller(dir).is_some() { run_uninstaller(dir, &format!("/S _?={}", dir.display())).unwrap_or(None) } else { None };
    if ran != Some(0) {
        // no uninstaller that can run, or it stopped: take out what the installer put in
        sys::close_app(dir);
        files::clear(dir, &[sys::APP_EXE, "gachamod-cli.exe", "quickstart.ico"]);
        // the folder on the player's PATH when Settings put it there, for the command line
        let _ = gachamod_cli::path::set(dir, false);
        sys::clear_admin_flag(&dir.join(sys::APP_EXE));
        sys::forget_install(dir);
    }
    files::clear(dir, &["uninstall.exe", "setup.exe"]);
    // not while gachamod could still read it
    leave::leave_note(&data);
    if mods { report(app, "mods", "Taking the mods out of the games", None, None); }
    // once gachamod is gone, which would put them back
    let mut left = out_of_the_games(&data, &going, mods);
    if !left.is_empty() && !gacha_trust::elevated() {
        // a game in Program Files: only an administrator may delete there. Windows asks once, and No is fine too
        let args = format!("--take-out{}{}", if mods { " --with-mods" } else { "" }, if delete_data { " --with-data" } else { "" });
        if sys::run_as_admin(&args) { left = out_of_the_games(&data, &going, mods); }
    }
    let mods = mods && left.is_empty();
    if files::ours(&dir.join(sys::APP_EXE)) { left.push(dir.join(sys::APP_EXE).display().to_string()); }
    let mut gone = false;
    if delete_data {
        report(app, "data", "Moving gachamod's data to the Recycle Bin", None, Some(HOLD_DATA));
        gone = !going.is_empty() && sys::recycle(&going.iter().filter(|p| p.exists()).cloned().collect::<Vec<_>>()).is_ok();
        if !gone { left.extend(going.iter().filter(|p| p.exists()).map(|p| p.display().to_string())); }
        sys::forget_prefs();
        // the programs gachamod noted as its own, when it ran as administrator (gacha-core paks/code/known.rs). They are for a library that stays
        let _ = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).delete_subkey_all(r"SOFTWARE\gachamod\Programs");
    }
    report(app, "done", "Done", Some(1.0), None);
    Uninstalled { left, mods, data: gone }
}

/// How an uninstall ended: files that are still there, whether the mods came out of the games, and whether the data went.
#[derive(serde::Serialize)]
pub struct Uninstalled { pub left: Left, pub mods: bool, pub data: bool }

fn out_of_the_games(data: &[PathBuf], going: &[PathBuf], mods: bool) -> Left {
    let mut left = take_out_of_the_game();
    if mods { if let Err(e) = leave::take_out(data, going) { left.push(e); } }
    left
}

/// `--take-out`: the part of `uninstall` that needs an administrator, in a setup without a window. How many files stay.
pub fn take_out_as_admin(mods: bool, delete_data: bool) -> i32 {
    let data = sys::data_dirs();
    let going = if delete_data { leave::goes(&data).unwrap_or_default() } else { Vec::new() };
    out_of_the_games(&data, &going, mods && leave::can_take_out(&data, &going).is_ok()).len() as i32
}

#[cfg(test)]
mod tests;
