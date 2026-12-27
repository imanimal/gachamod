//! One click from nothing to mods: gets XXMI Launcher and each game's model importer the way XXMI's own Install button
//! does, without opening XXMI. XXMI has no command for an unattended install (its `--update` skips importers that aren't
//! installed yet), so this follows its package code (docs/research.md, "XXMI Launcher"):
//! - the launcher: the portable zip from SpectrumQT/XXMI-Launcher's latest release, unpacked into the root
//!   (%APPDATA%\XXMI Launcher). The zip has `Resources\Bin\XXMI Launcher.exe` at its top.
//! - the 3DMigoto libraries: SpectrumQT/XXMI-Libs-Package's zip and its Manifest.json, into `Resources\Packages\XXMI`.
//! - each importer: its package zip (ZZMI from leotorrez/ZZMI-Package, and so on) unpacked into `<root>\<CODE>` (d3dx.ini,
//!   Core, ShaderFixes), a Mods folder, and d3d11.dll and d3dcompiler_47.dll copied in from the libraries.
//! - the config: each importer added to `Launcher.enabled_importers`, with its `game_folder` when the game was found.
//! XXMI counts an importer as installed once `Core\<CODE>\main.ini` exists (WWMI has another file, `core_ini`), and
//! checks and updates all of it on its next start. Nothing already there is replaced: a d3dx.ini, Mods folder or game
//! folder the user has stays. Owner: SYSTEM.
use crate::error::{Error, IoAt, Result};
use crate::xxmi::{self, CONFIG_FILE, EXE_NAME};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const LAUNCHER_REPO: &str = "SpectrumQT/XXMI-Launcher";
const LIBS_REPO: &str = "SpectrumQT/XXMI-Libs-Package";
const LIBS: [&str; 2] = ["d3d11.dll", "d3dcompiler_47.dll"];
/// What XXMI checks in the libraries' folder before every start. Without one of them it asks to repair itself.
const LIBS_PACKAGE: [&str; 4] = ["3dmloader.dll", "d3d11.dll", "d3dcompiler_47.dll", "Manifest.json"];

/// The GitHub repository each importer's package comes from (XXMI's `<code>_package.py`). A new importer can come from
/// the remote game data (remote_games.rs) before a release lists it here.
pub fn package_repo(code: &str) -> Option<&'static str> {
    Some(match code.to_ascii_uppercase().as_str() {
        "GIMI" => "SilentNightSound/GIMI-Package",
        "SRMI" => "SpectrumQT/SRMI-Package",
        "ZZMI" => "leotorrez/ZZMI-Package",
        "WWMI" => "SpectrumQT/WWMI-Package",
        "HIMI" => "leotorrez/HIMI-Package",
        "EFMI" => "SpectrumQT/EFMI-Package",
        _ => return crate::remote_games::package_repo(code),
    })
}

/// A game to set up: its importer code and, when known, the folder with its exe.
#[derive(Debug, Clone)]
pub struct Target { pub code: String, pub game_dir: Option<PathBuf> }

/// What the install is doing, for the UI ("xxmi-setup" event). `total` is the download size when known; `overall` is
/// how far the whole install is (0..1), for the fill on the button that started it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupProgress { pub step: String, pub done: u64, pub total: Option<u64>, pub overall: Option<f64> }

#[derive(Deserialize)]
struct Release { assets: Vec<Asset> }
#[derive(Deserialize)]
struct Asset { name: String, browser_download_url: String }

/// A repository's latest release. One address behind a VPN or a phone network is often past the API's hourly limit
/// before gachamod asks, so any failure there reads the release's web page, which has no such limit.
async fn latest(http: &reqwest::Client, repo: &str) -> Result<Release> {
    match from_api(http, repo).await {
        Ok(r) => Ok(r),
        Err(e) => match from_page(http, repo).await {
            Some(r) => { crate::logs::info(format!("Read {repo}'s latest release from its page: {e}")); Ok(r) }
            None => Err(e),
        },
    }
}

/// The latest release from github.com itself: its address ends in the tag, and the asset list is a page of links.
async fn from_page(http: &reqwest::Client, repo: &str) -> Option<Release> {
    let r = http.get(format!("https://github.com/{repo}/releases/latest")).send().await.ok()?;
    let tag = r.url().path().split_once("/releases/tag/")?.1.to_string();
    let r = http.get(format!("https://github.com/{repo}/releases/expanded_assets/{tag}")).send().await.ok()?;
    if !r.status().is_success() { return None; }
    let assets = page_assets(&r.text().await.ok()?);
    (!assets.is_empty()).then_some(Release { assets })
}

fn page_assets(html: &str) -> Vec<Asset> {
    html.split("href=\"").skip(1).filter_map(|s| s.split('"').next())
        .filter(|h| h.starts_with('/') && h.contains("/releases/download/"))
        .map(|h| Asset { name: h.rsplit('/').next().unwrap_or_default().to_string(), browser_download_url: format!("https://github.com{h}") })
        .collect()
}

async fn from_api(http: &reqwest::Client, repo: &str) -> Result<Release> {
    let r = http.get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send().await.map_err(|e| Error::unreachable("GitHub", e.without_url()))?;
    let status = r.status().as_u16();
    if status == 403 || status == 429 {
        return Err(Error::RateLimited { site: "GitHub".into(), wait: "an hour" });
    }
    if !r.status().is_success() {
        return Err(Error::Site { site: "GitHub".into(), status, message: format!("{repo}'s latest release didn't come") });
    }
    r.json::<Release>().await.map_err(|e| Error::Decode(e.to_string()))
}

fn pick<'a>(rel: &'a Release, ok: impl Fn(&str) -> bool) -> Option<&'a Asset> {
    rel.assets.iter().find(|a| ok(&a.name.to_ascii_lowercase()))
}

/// The root XXMI uses or will use: a folder the user set, the one it's in now, else %APPDATA%\XXMI Launcher. On
/// Linux a new one goes in `C:\XXMI Launcher` of the first Wine or Proton prefix (Steam's come first), since XXMI
/// has to run in one.
pub fn root_for(custom: Option<&str>) -> Result<PathBuf> {
    #[cfg(windows)]
    {
        xxmi::find_root(custom).or_else(xxmi::default_root)
            .ok_or_else(|| Error::Invalid("Windows didn't say where the AppData folder is".into()))
    }
    #[cfg(not(windows))]
    {
        xxmi::find_root(custom).or_else(|| crate::wine::prefixes().into_iter().next().map(|p| p.join("drive_c").join("XXMI Launcher")))
            .ok_or_else(|| Error::NotSetUp("gachamod found no Wine or Proton prefix to put XXMI Launcher in. Install and start the game once, or pick the XXMI Launcher folder in Settings".into()))
    }
}

/// An importer code is a short name of letters and digits ("ZZMI"), so it can't name a folder outside the ones meant.
fn plain_code(code: &str) -> bool { !code.is_empty() && code.len() <= 16 && code.chars().all(|c| c.is_ascii_alphanumeric()) }

/// A path lowercased with backslashes, no `.` parts and no trailing backslash, for comparing folders the way Windows
/// does.
fn low(p: &Path) -> String {
    p.components().collect::<PathBuf>().to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// The importer folder XXMI's config names for `code`, else `<root>\<CODE>`. A configured folder that is XXMI's own
/// folder, one above it or a drive counts as not set, so nothing is unpacked into it or taken from it.
fn importer_dir(root: &Path, code: &str) -> PathBuf {
    let cfg = std::fs::read_to_string(root.join(CONFIG_FILE)).ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok());
    let folder = cfg.as_ref().and_then(|c| c["Importers"][code]["Importer"]["importer_folder"].as_str().map(str::to_string))
        .map(|s| s.trim_end_matches(['/', '\\']).to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| code.to_string());
    let p = crate::wine::from_config(&folder, root).unwrap_or_else(|| crate::wine::join_rel(root, &folder));
    let (r, d) = (low(root), low(&p));
    let odd = p.parent().is_none() || p.components().any(|c| matches!(c, std::path::Component::ParentDir))
        || r == d || r.starts_with(&format!("{d}\\"));
    if odd { root.join(code) } else { p }
}

/// The file XXMI reads `code`'s version from, inside the importer folder. WWMI has no main.ini.
fn core_ini(code: &str) -> PathBuf {
    Path::new("Core").join(code).join(if code.eq_ignore_ascii_case("WWMI") { "WuWa-Model-Importer.ini" } else { "main.ini" })
}

/// An importer counts as installed once its core ini is there (XXMI's own check) and its d3dx.ini, which gachamod and
/// XXMI both need to use it.
pub fn importer_installed(root: &Path, code: &str) -> bool {
    let dir = importer_dir(root, code);
    dir.join(core_ini(code)).is_file() && dir.join("d3dx.ini").is_file()
}

/// True when everything for `targets` is in place already.
pub fn ready(custom: Option<&str>, codes: &[&str]) -> bool {
    let Ok(root) = root_for(custom) else { return false };
    root.join("Resources").join("Bin").join(EXE_NAME).is_file() && codes.iter().all(|c| importer_installed(&root, c))
}

/// Install what's missing for `targets`: the launcher, the libraries and each importer, then XXMI's config. Returns
/// XXMI's root. `progress` hears each step and the bytes of each download.
pub async fn install(http: &reqwest::Client, data_dir: &Path, custom: Option<&str>, targets: &[Target],
    progress: &mut (dyn FnMut(SetupProgress) + Send)) -> Result<PathBuf> {
    let root = root_for(custom)?;
    if crate::launch::process_running(EXE_NAME) {
        return Err(Error::Conflict("Close XXMI Launcher first. It rewrites the settings when it closes".into()));
    }
    let work = data_dir.join("xxmi-setup");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let r = run(http, &work, &root, targets, progress).await;
    let _ = std::fs::remove_dir_all(&work);
    r.map(|_| root)
}

/// How big the parts are, in MB: XXMI Launcher is nearly all of it.
const LAUNCHER_MB: f64 = 61.0;
const LIBS_MB: f64 = 4.0;
const IMPORTER_MB: f64 = 1.0;
/// What unpacking a part, and writing the settings at the end, counts for beside those.
const UNPACK_MB: f64 = 1.0;

/// One bar over the whole install: it goes by the megabytes and never moves back.
struct Bar { all: f64, before: f64, shown: f64, sizes: Vec<f64> }
impl Bar {
    fn of(launcher: bool, libs: bool, importers: usize) -> Self {
        let sizes: Vec<f64> = launcher.then_some(LAUNCHER_MB).into_iter().chain(libs.then_some(LIBS_MB)).chain(std::iter::repeat_n(IMPORTER_MB, importers)).rev().collect();
        Bar { all: sizes.iter().map(|mb| mb + UNPACK_MB).sum::<f64>() + UNPACK_MB, before: 0.0, shown: 0.0, sizes }
    }
    /// `done` of `total` bytes of the part that comes now.
    fn at(&mut self, done: u64, total: Option<u64>) -> f64 {
        let part = total.filter(|&t| t > 0).map_or(0.0, |t| (done as f64 / t as f64).min(1.0)) * self.sizes.last().copied().unwrap_or(0.0);
        self.shown = self.shown.max((self.before + part) / self.all).min(1.0);
        self.shown
    }
    /// The part of `mb` is in place.
    fn through(&mut self, mb: f64) { self.sizes.pop(); self.before += mb + UNPACK_MB; }
}

async fn run(http: &reqwest::Client, work: &Path, root: &Path, targets: &[Target], progress: &mut (dyn FnMut(SetupProgress) + Send)) -> Result<()> {
    let libs = root.join("Resources").join("Packages").join("XXMI");
    let launcher_missing = !root.join("Resources").join("Bin").join(EXE_NAME).is_file();
    let libs_there = || LIBS_PACKAGE.iter().all(|f| libs.join(f).is_file());
    let libs_missing = !targets.is_empty() && !libs_there();
    let importers = targets.iter().filter(|t| !importer_installed(root, &t.code.to_ascii_uppercase())).count();
    let bar = std::sync::Arc::new(std::sync::Mutex::new(Bar::of(launcher_missing, libs_missing, importers)));
    let at = bar.clone();
    let mut tell = move |mut p: SetupProgress| {
        p.overall = at.lock().ok().map(|mut b| b.at(p.done, p.total));
        progress(p);
    };
    let progress: &mut (dyn FnMut(SetupProgress) + Send) = &mut tell;
    let next = |mb: f64| { if let Ok(mut b) = bar.lock() { b.through(mb); } };

    // the launcher
    if launcher_missing {
        progress(SetupProgress { step: "Asking GitHub for XXMI Launcher".into(), done: 0, total: None, overall: None });
        let rel = latest(http, LAUNCHER_REPO).await?;
        let a = pick(&rel, |n| n.contains("portable") && n.ends_with(".zip"))
            .ok_or_else(|| Error::Invalid("XXMI Launcher's latest release has no portable zip. Try again later".into()))?;
        let zip = fetch(http, work, a, "Downloading XXMI Launcher", progress).await?;
        progress(SetupProgress { step: "Unpacking XXMI Launcher".into(), done: 0, total: None, overall: None });
        unpack(zip, work.join("launcher"), root.to_path_buf(), false, Some(Path::new("Resources").join("Bin").join(EXE_NAME))).await?;
        next(LAUNCHER_MB);
    }
    if targets.is_empty() { return write_config(root, targets); }

    // the 3DMigoto libraries every importer uses (looked for again: the launcher's zip may have brought them)
    if !libs_there() {
        progress(SetupProgress { step: "Asking GitHub for the part that puts mods into the game".into(), done: 0, total: None, overall: None });
        let rel = latest(http, LIBS_REPO).await?;
        let a = pick(&rel, |n| n.ends_with(".zip"))
            .ok_or_else(|| Error::Invalid("The latest release of the part that puts mods into the game has no zip. Try again later".into()))?;
        let zip = fetch(http, work, a, "Downloading the part that puts mods into the game", progress).await?;
        let manifest = match pick(&rel, |n| n == "manifest.json") {
            // half a KB, which nobody needs to see counted
            Some(m) => Some(fetch(http, work, m, "Downloading the part that puts mods into the game", &mut |p| progress(SetupProgress { done: 0, total: None, ..p })).await?),
            None => None,
        };
        unpack(zip, work.join("libs"), libs.clone(), false, None).await?;
        if let Some(path) = manifest { copy_over(&path, &libs.join("Manifest.json"))?; }
        next(LIBS_MB);
    }

    // each game's importer
    for t in targets {
        let code = t.code.to_ascii_uppercase();
        if !plain_code(&code) { return Err(Error::Invalid(format!("gachamod doesn't know where {code} comes from"))); }
        let name = crate::xxmi::game_for_code(&code).and_then(crate::games::def).map(|g| g.name).unwrap_or(code.as_str()).to_string();
        let dir = importer_dir(root, &code);
        if !importer_installed(root, &code) {
            let repo = package_repo(&code).ok_or_else(|| Error::Invalid(format!("gachamod doesn't know where {code} comes from")))?;
            progress(SetupProgress { step: format!("Asking GitHub for {code}, {name}'s mod loader"), done: 0, total: None, overall: None });
            let rel = latest(http, repo).await?;
            let lc = code.to_ascii_lowercase();
            let a = pick(&rel, |n| n.starts_with(&lc) && n.ends_with(".zip")).or_else(|| pick(&rel, |n| n.ends_with(".zip")))
                .ok_or_else(|| Error::Invalid(format!("{code}'s latest release has no zip. Try again later")))?;
            let zip = fetch(http, work, a, &format!("Downloading {code} for {name}"), progress).await?;
            progress(SetupProgress { step: format!("Setting up {code} for {name}"), done: 0, total: None, overall: None });
            unpack(zip, work.join(&lc), dir.clone(), true, Some(core_ini(&code))).await?;
            next(IMPORTER_MB);
        }
        std::fs::create_dir_all(dir.join("Mods"))?;
        for f in LIBS {
            let to = dir.join(f);
            if !to.is_file() && libs.join(f).is_file() { copy_over(&libs.join(f), &to)?; }
        }
    }
    progress(SetupProgress { step: "Writing XXMI Launcher's settings".into(), done: 0, total: None, overall: None });
    write_config(root, targets)?;
    // an antivirus can take a DLL a moment after it lands, with no error: said now, not when the game starts without mods
    match gone(root, &libs, targets) { Some(p) => Err(std::io::Error::from_raw_os_error(crate::error::VIRUS)).at(p), None => Ok(()) }
}

/// The first of the files that load mods that isn't where the install just put it.
fn gone(root: &Path, libs: &Path, targets: &[Target]) -> Option<PathBuf> {
    let exe = root.join("Resources").join("Bin").join(EXE_NAME);
    let dirs = std::iter::once(libs.to_path_buf()).chain(targets.iter().map(|t| importer_dir(root, &t.code.to_ascii_uppercase())));
    std::iter::once(exe).chain(dirs.flat_map(|d| LIBS.map(|f| d.join(f)))).find(|p| !p.is_file())
}

/// Before a start: the first of the loader's own files that is gone, as an antivirus takes them any time later. A game's copy of one that XXMI
/// still has is put back. None too for an XXMI Launcher that keeps them another way.
pub fn lost_file(custom: Option<&str>, code: &str) -> Option<PathBuf> {
    let root = xxmi::find_root(custom)?;
    let libs = root.join("Resources").join("Packages").join("XXMI");
    // (one that is open may be replacing them right now)
    if !LIBS_PACKAGE.iter().any(|f| libs.join(f).is_file()) || crate::launch::process_running(EXE_NAME) { return None; }
    let dlls = LIBS_PACKAGE.iter().filter(|f| f.ends_with(".dll")).map(|f| libs.join(f));
    if let Some(gone) = dlls.into_iter().find(|f| !f.is_file()) { return Some(gone); }
    let cfg = xxmi::importer_config(custom, code).unwrap_or_default();
    // the player loads another DLL than XXMI's
    if cfg["Importer"]["xxmi_dll_inject_mode"] == "SKIP" { return None; }
    let (dir, own) = (importer_dir(&root, code), cfg["Migoto"]["unsafe_mode"] == true);
    if !dir.is_dir() { return None; }
    LIBS.iter().map(|f| (libs.join(f), dir.join(f))).find(|(from, to)| !to.is_file() && (own || copy_over(from, to).is_err() || !to.is_file())).map(|(_, to)| to)
}

async fn fetch(http: &reqwest::Client, work: &Path, a: &Asset, step: &str, progress: &mut (dyn FnMut(SetupProgress) + Send)) -> Result<PathBuf> {
    let step = step.to_string();
    // a connection that drops is tried again for minutes: the step says so, or the bar only looks stuck
    let tell = std::sync::Mutex::new(progress);
    let say = |step: String, done: u64, total: Option<u64>| {
        if let Ok(mut f) = tell.lock() { f(SetupProgress { step, done, total, overall: None }); }
    };
    let got = crate::download::download_noting(http, &a.browser_download_url, &work.join("dl"), &a.name, None, None,
        |done, total| { say(step.clone(), done, total); true },
        |note| if note.contains("Trying again") { say(note, 0, None) }).await?;
    Ok(got.path)
}

/// Unpack `zip` into `dest`, through `tmp`. A zip with one folder at its top unpacks that folder's contents. With
/// `keep`, files `dest` has already stay as they are. `last` is the file that says this part is installed: it goes in
/// after everything else, so an install cut short (a full drive, the PC turned off) counts as missing and is done again.
async fn unpack(zip: PathBuf, tmp: PathBuf, dest: PathBuf, keep: bool, last: Option<PathBuf>) -> Result<()> {
    tokio::task::spawn_blocking(move || -> Result<()> {
        let _ = std::fs::remove_dir_all(&tmp);
        crate::archive::extract(&zip, &tmp)?;
        let mut top = tmp.clone();
        loop {
            let items: Vec<PathBuf> = std::fs::read_dir(&top)?.flatten().map(|e| e.path()).collect();
            match items.as_slice() { [one] if one.is_dir() => top = one.clone(), _ => break }
        }
        merge_last(&top, &dest, keep, last.as_deref())?;
        let _ = std::fs::remove_dir_all(&tmp);
        Ok(())
    }).await.map_err(|e| Error::Invalid(e.to_string()))?
}

/// Files an unpack never replaces, whatever `keep` says: XXMI's settings and a loader's d3dx.ini and saved values.
fn users_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == CONFIG_FILE.to_ascii_lowercase() || n == "d3dx.ini" || n == "d3dx_user.ini"
}

/// `merge`, with `last` (a path inside `from`) moved in after the rest.
fn merge_last(from: &Path, to: &Path, keep: bool, last: Option<&Path>) -> Result<()> {
    let Some(last) = last.filter(|l| from.join(l).is_file()) else { return merge(from, to, keep) };
    let mut held = from.as_os_str().to_owned();
    held.push(".last");
    let held = PathBuf::from(held);
    std::fs::rename(from.join(last), &held).at(from)?;
    merge(from, to, keep)?;
    let dst = to.join(last);
    if keep && dst.exists() { return Ok(()); }
    if std::fs::rename(&held, &dst).is_err() { copy_over(&held, &dst)?; }
    Ok(())
}

/// Move the unpacked files of `from` into `to`. Without `keep`, a file there is replaced in one step (a rename over
/// it), never deleted first, so a file in use stays as it was. A Mods folder keeps every file it has.
fn merge(from: &Path, to: &Path, keep: bool) -> Result<()> {
    std::fs::create_dir_all(to).at(to)?;
    for e in std::fs::read_dir(from).at(from)?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if src.is_dir() { merge(&src, &dst, keep || name == "mods")?; continue; }
        if dst.exists() && (keep || users_file(&name)) { continue; }
        if std::fs::rename(&src, &dst).is_err() { copy_over(&src, &dst)?; }
    }
    Ok(())
}

/// Copy `from` to `to` through a file beside `to` that is then renamed over it, so `to` is never left half written.
fn copy_over(from: &Path, to: &Path) -> Result<()> {
    let mut tmp = to.as_os_str().to_owned();
    tmp.push(".gachamod-tmp");
    let tmp = PathBuf::from(tmp);
    if let Err(e) = std::fs::copy(from, &tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e).at(to);
    }
    if let Err(e) = crate::ini::rename_retry(&tmp, to) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// The config XXMI starts from: the importers turned on, the first one active, and each game's folder when known and
/// not set yet. A config that's there already keeps everything else (xxmi::write_paths).
pub fn write_config(root: &Path, targets: &[Target]) -> Result<()> {
    let path = root.join(CONFIG_FILE);
    if !path.is_file() {
        xxmi::write_atomic(&path, serde_json::to_string_pretty(&json!({ "Launcher": {}, "Importers": {} }))?.as_bytes())?;
    }
    if targets.is_empty() { return Ok(()); }
    let text = std::fs::read_to_string(&path).at(&path)?;
    let cfg: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(Value::Null);
    let mut enabled: Vec<String> = cfg["Launcher"]["enabled_importers"].as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let codes: Vec<String> = targets.iter().map(|t| t.code.to_ascii_uppercase()).collect();
    for c in &codes { if !enabled.iter().any(|e| e.eq_ignore_ascii_case(c)) { enabled.push(c.clone()); } }
    let active = cfg["Launcher"]["active_importer"].as_str().unwrap_or("");
    let mut sets: Vec<(Vec<&str>, Value)> = vec![(vec!["Launcher", "enabled_importers"], json!(enabled))];
    if active.is_empty() || active.eq_ignore_ascii_case("XXMI") { sets.push((vec!["Launcher", "active_importer"], json!(codes[0]))); }
    // detection reads the importers XXMI's settings list: each one is listed with XXMI's own default folder, also when
    // its game's folder isn't known
    let folders: Vec<String> = codes.iter().map(|c| format!("{c}/")).collect();
    for (code, folder) in codes.iter().zip(&folders) {
        if !cfg["Importers"][code.as_str()]["Importer"]["importer_folder"].is_string() { sets.push((vec!["Importers", code.as_str(), "Importer", "importer_folder"], json!(folder))); }
    }
    for (t, code) in targets.iter().zip(&codes) {
        let Some(dir) = &t.game_dir else { continue };
        let set = cfg["Importers"][code.as_str()]["Importer"]["game_folder"].as_str().is_some_and(|s| !s.trim().is_empty() && crate::wine::from_config(s, root).is_some_and(|p| p.is_dir()));
        // XXMI reads this as a Windows program: on Linux the folder is written the way its prefix sees it
        if !set { sets.push((vec!["Importers", code.as_str(), "Importer", "game_folder"], json!(crate::wine::for_config(dir, root)))); }
    }
    xxmi::write_paths(&path, &sets)
}

/// What a loader folder keeps when it's uninstalled: the mods and the values they saved (toggles, colours).
const KEEP: [&str; 2] = ["mods", "d3dx_user.ini"];

/// The folders, files and shortcuts an uninstall sends to the Recycle Bin, and the Mods folders it leaves.
#[derive(Debug, Default, PartialEq)]
pub struct Removal { pub recycle: Vec<PathBuf>, pub kept: Vec<PathBuf> }

/// The importer codes XXMI knows of at `root`, each with its folder.
fn importers(root: &Path) -> Vec<(String, PathBuf)> {
    let mut codes: Vec<String> = std::fs::read_to_string(root.join(CONFIG_FILE)).ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|c| c["Importers"].as_object().map(|m| m.keys().cloned().collect()))
        .unwrap_or_default();
    for g in crate::games::GAMES.iter().filter(|g| g.xxmi) {
        if !codes.iter().any(|c| c.eq_ignore_ascii_case(g.importer)) { codes.push(g.importer.to_string()); }
    }
    codes.into_iter().filter(|c| plain_code(c) && package_repo(c).is_some()).map(|c| { let d = importer_dir(root, &c); (c, d) }).collect()
}

/// What XXMI Launcher keeps in its own folder besides the loaders (docs/research.md, "XXMI Launcher"). Uninstalling
/// everything takes these from there and nothing else, so files of the user's that sit beside XXMI stay.
fn xxmi_own(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(n.as_str(), "resources" | "themes" | "backups" | "locale") || n.starts_with("xxmi launcher")
}

/// A folder that is a mod loader's (it has d3dx.ini or Core) and holds no game, so emptying it can't take a game's files.
fn loader_folder(dir: &Path) -> bool {
    (dir.join("d3dx.ini").is_file() || dir.join("Core").is_dir())
        && !crate::games::GAMES.iter().any(|g| g.exe_names.iter().any(|e| dir.join(e).is_file()))
}

/// What uninstalling takes (pure, for tests). With `codes` empty: XXMI Launcher and every loader, so XXMI's own files
/// and everything in each loader folder except its Mods folders and d3dx_user.ini. Otherwise only those loaders' files,
/// the same way.
pub fn plan_removal(root: &Path, codes: &[String]) -> Removal {
    let all = codes.is_empty();
    let mut r = Removal::default();
    let mut loader_dirs: Vec<String> = Vec::new();
    for (code, dir) in importers(root) {
        if !all && !codes.iter().any(|c| c.eq_ignore_ascii_case(&code)) { continue; }
        loader_dirs.push(low(&dir));
        if !loader_folder(&dir) { continue; }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if name == "mods" { r.kept.push(e.path()); }
            // "Mods (old)" and the like are the user's too
            else if !(KEEP.contains(&name.as_str()) || name.starts_with("mods")) { r.recycle.push(e.path()); }
        }
    }
    if all {
        for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let p = e.path();
            if xxmi_own(&e.file_name().to_string_lossy()) && !loader_dirs.contains(&low(&p)) { r.recycle.push(p); }
        }
    }
    r.recycle.sort();
    r.kept.sort();
    r
}

/// Shortcuts on the desktop and in the Start menu that start something in `root` (XXMI makes one per game).
fn shortcuts_into(root: &Path) -> Vec<PathBuf> {
    let Some(home) = crate::sandbox::env_dir("USERPROFILE") else { return Vec::new() };
    let mut dirs = vec![home.join("Desktop"), home.join("OneDrive").join("Desktop")];
    if let Some(a) = crate::sandbox::env_dir("APPDATA") { dirs.push(a.join(r"Microsoft\Windows\Start Menu\Programs")); }
    // with the backslash after it, so a shortcut into "XXMI Launcher 2" next to it doesn't count
    let inside = format!("{}\\", low(root));
    let want: Vec<u16> = inside.encode_utf16().collect();
    let ansi = inside.into_bytes();
    let mut out = Vec::new();
    for d in dirs {
        for e in walkdir::WalkDir::new(&d).max_depth(2).into_iter().flatten() {
            let p = e.path();
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) { continue; }
            let Ok(bytes) = std::fs::read(p) else { continue };
            if bytes.len() > 64 * 1024 { continue; }
            let lower: Vec<u8> = bytes.iter().map(|b| b.to_ascii_lowercase()).collect();
            let wide: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).map(|u| if u < 128 { (u as u8).to_ascii_lowercase() as u16 } else { u }).collect();
            let has = |hay: &[u8], n: &[u8]| !n.is_empty() && hay.windows(n.len()).any(|w| w == n);
            let has16 = |hay: &[u16], n: &[u16]| !n.is_empty() && hay.windows(n.len()).any(|w| w == n);
            // the path is stored as UTF-16 at either byte offset, or as ANSI
            let odd: Vec<u16> = bytes.get(1..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).map(|u| if u < 128 { (u as u8).to_ascii_lowercase() as u16 } else { u }).collect();
            if has(&lower, &ansi) || has16(&wide, &want) || has16(&odd, &want) { out.push(p.to_path_buf()); }
        }
    }
    out
}

/// Uninstall mod loaders through XXMI's folder: `codes` empty removes XXMI Launcher and every loader. Files go to the
/// Recycle Bin; each loader's Mods folder and d3dx_user.ini stay where they are, so installing again picks them up.
/// Returns the Mods folders left. Refuses while XXMI Launcher or one of the games runs.
pub fn uninstall(custom: Option<&str>, codes: &[String]) -> Result<Vec<PathBuf>> {
    let root = xxmi::find_root(custom).ok_or_else(|| Error::NotSetUp("XXMI Launcher isn't installed".into()))?;
    if crate::launch::process_running(EXE_NAME) {
        return Err(Error::Conflict("Close XXMI Launcher first. It rewrites the settings when it closes".into()));
    }
    for g in crate::games::GAMES.iter().filter(|g| g.xxmi) {
        let hit = codes.is_empty() || codes.iter().any(|c| c.eq_ignore_ascii_case(g.importer));
        if hit && crate::launch::running(g.id) {
            return Err(Error::Conflict(format!("Close {} first. It has the mod loader's files open", g.name)));
        }
    }
    let mut r = plan_removal(&root, codes);
    if codes.is_empty() { r.recycle.extend(shortcuts_into(&root)); }
    crate::progress::aside(0.0, 0.9, || crate::recycle::to_recycle_bin(&r.recycle))?;
    if !codes.is_empty() { forget_in_config(&root, codes)?; }
    crate::logs::info(format!("Uninstalled {}: {} items to the Recycle Bin", if codes.is_empty() { "XXMI Launcher".to_string() } else { codes.join(", ") }, r.recycle.len()));
    Ok(r.kept)
}

/// Take `codes` out of XXMI's enabled loaders, so it doesn't count them as installed.
fn forget_in_config(root: &Path, codes: &[String]) -> Result<()> {
    let path = root.join(CONFIG_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(()) };
    let cfg: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(Value::Null);
    let gone = |c: &str| codes.iter().any(|x| x.eq_ignore_ascii_case(c));
    let enabled: Vec<String> = cfg["Launcher"]["enabled_importers"].as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|c| !gone(c)).collect()).unwrap_or_default();
    let mut sets: Vec<(Vec<&str>, Value)> = vec![(vec!["Launcher", "enabled_importers"], json!(enabled.clone()))];
    if cfg["Launcher"]["active_importer"].as_str().is_some_and(gone) {
        sets.push((vec!["Launcher", "active_importer"], json!(enabled.first().cloned().unwrap_or_else(|| "XXMI".into()))));
    }
    let up: Vec<String> = codes.iter().map(|c| c.to_ascii_uppercase()).collect();
    for c in &up {
        if cfg["Packages"]["packages"][c.as_str()]["deployed_version"].is_string() {
            sets.push((vec!["Packages", "packages", c.as_str(), "deployed_version"], json!("")));
        }
    }
    xxmi::write_paths(&path, &sets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstalling_keeps_mods_and_saved_values() {
        let root = tmp("remove");
        for code in ["ZZMI", "GIMI"] {
            let d = root.join(code);
            std::fs::create_dir_all(d.join("Mods").join("Ellen")).unwrap();
            std::fs::create_dir_all(d.join("Core").join(code)).unwrap();
            std::fs::write(d.join("d3dx.ini"), "x").unwrap();
            std::fs::write(d.join("d3dx_user.ini"), "saved").unwrap();
            std::fs::write(d.join("d3d11.dll"), "MZ").unwrap();
        }
        std::fs::create_dir_all(root.join("Resources").join("Bin")).unwrap();
        std::fs::write(root.join(CONFIG_FILE), "{}").unwrap();
        // one loader: only its files, nothing of XXMI's own
        let one = plan_removal(&root, &["zzmi".into()]);
        assert_eq!(one.kept, vec![root.join("ZZMI").join("Mods")]);
        assert_eq!(one.recycle, vec![root.join("ZZMI").join("Core"), root.join("ZZMI").join("d3d11.dll"), root.join("ZZMI").join("d3dx.ini")]);
        // everything: XXMI's own files too, but every Mods folder and d3dx_user.ini stays
        let all = plan_removal(&root, &[]);
        assert_eq!(all.kept, vec![root.join("GIMI").join("Mods"), root.join("ZZMI").join("Mods")]);
        assert!(all.recycle.contains(&root.join("Resources")) && all.recycle.contains(&root.join(CONFIG_FILE)));
        assert!(!all.recycle.iter().any(|p| p.ends_with("Mods") || p.ends_with("d3dx_user.ini") || p == &root.join("ZZMI")));
    }

    /// 58 of the 65 MB were 20 % of the bar, which then jumped to 75 %.
    #[test]
    fn the_bar_goes_by_the_megabytes() {
        const MB: u64 = 1_000_000;
        let mut bar = Bar::of(true, true, 1);
        let (mut seen, mut loaded) = (vec![0.0], 0.0);
        for mb in [LAUNCHER_MB, LIBS_MB, IMPORTER_MB] {
            seen.push(bar.at(0, None));
            for n in 1..=(mb as u64 * 4) {
                let at = bar.at(n * MB / 4, Some(mb as u64 * MB));
                assert!((at - (loaded + n as f64 / 4.0) / 66.0).abs() < 0.06, "{at} at {} MB", loaded + n as f64 / 4.0);
                seen.push(at);
            }
            // a small second file of the same part starts at nothing again
            seen.push(bar.at(1, Some(567)));
            bar.through(mb);
            loaded += mb;
        }
        seen.push(bar.at(0, None));
        assert!(seen.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 0.03), "{seen:?}");
        assert!((0.95..1.0).contains(seen.last().unwrap()));
        // nothing to load: only the settings are left
        assert_eq!(Bar::of(false, false, 0).at(0, None), 0.0);
    }

    #[test]
    fn a_file_an_antivirus_took_is_named_before_the_start() {
        let root = tmp("lost");
        let (at, libs, dir) = (root.to_string_lossy().into_owned(), root.join("Resources").join("Packages").join("XXMI"), root.join("ZZMI"));
        write_config(&root, &[Target { code: "ZZMI".into(), game_dir: None }]).unwrap();
        for d in [&libs, &dir] { std::fs::create_dir_all(d).unwrap(); }
        let lost = || lost_file(Some(&at), "ZZMI");
        assert_eq!(lost(), None, "an XXMI Launcher that keeps them another way");
        for f in LIBS_PACKAGE { std::fs::write(libs.join(f), f).unwrap(); }
        // the game's copies come back from XXMI's own
        assert_eq!(lost(), None);
        for f in LIBS { assert_eq!(std::fs::read_to_string(dir.join(f)).unwrap(), f); }
        // a DLL the player put there for XXMI's Unsafe Mode isn't gachamod's to replace
        let set = |key: [&str; 2], v: Value| xxmi::set_importer_config(Some(&at), "ZZMI", &json!({ key[0]: { key[1]: v } })).unwrap();
        std::fs::remove_file(dir.join("d3d11.dll")).unwrap();
        set(["Migoto", "unsafe_mode"], json!(true));
        assert_eq!(lost(), Some(dir.join("d3d11.dll")));
        set(["Importer", "xxmi_dll_inject_mode"], json!("SKIP"));
        assert_eq!(lost(), None, "another DLL loads the mods");
        for f in ["3dmloader.dll", "d3d11.dll"] {
            std::fs::remove_file(libs.join(f)).unwrap();
            assert_eq!(lost(), Some(libs.join(f)));
            std::fs::write(libs.join(f), f).unwrap();
        }
        std::fs::remove_file(libs.join("Manifest.json")).unwrap();
        assert_eq!(lost(), None, "no antivirus takes that one");
    }

    #[test]
    fn a_removed_loader_leaves_the_config() {
        let root = tmp("forget");
        std::fs::write(root.join(CONFIG_FILE), "{\n    \"Launcher\": {\n        \"active_importer\": \"ZZMI\",\n        \"enabled_importers\": [\n            \"ZZMI\",\n            \"GIMI\"\n        ]\n    },\n    \"Packages\": {\n        \"packages\": {\n            \"ZZMI\": {\n                \"deployed_version\": \"2.1.0\"\n            }\n        }\n    }\n}\n").unwrap();
        forget_in_config(&root, &["ZZMI".into()]).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap()).unwrap();
        assert_eq!(v["Launcher"]["enabled_importers"], json!(["GIMI"]));
        assert_eq!(v["Launcher"]["active_importer"], json!("GIMI"));
        assert_eq!(v["Packages"]["packages"]["ZZMI"]["deployed_version"], json!(""));
    }

    /// A folder of the test's own, gone when the test ends.
    struct Tmp(PathBuf);
    impl std::ops::Deref for Tmp { type Target = PathBuf; fn deref(&self) -> &PathBuf { &self.0 } }
    impl Drop for Tmp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    fn tmp(name: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("gm-xxmi-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }

    /// XXMI goes into the sandbox and out again. Its files go to the sandbox's own bin with the shortcuts on the sandbox's
    /// desktop, and a folder picked on the PC is never where it goes.
    #[test]
    fn a_sandbox_copy_keeps_xxmi_to_itself() {
        let sandbox = tmp("sandbox");
        crate::sandbox::make_fresh(&sandbox, &["zzz".into()], crate::sandbox::Has::Games).unwrap();
        crate::sandbox::with_root(&sandbox, || {
            let real = tmp("real-xxmi");
            std::fs::write(real.join(CONFIG_FILE), "{}").unwrap();
            let root = root_for(Some(&real.to_string_lossy())).unwrap();
            assert_eq!(root, sandbox.join("XXMI Launcher"));
            // what `run` leaves
            let loader = root.join("ZZMI");
            for f in [root.join("Resources").join("Bin").join(EXE_NAME), loader.join("d3dx.ini"), loader.join(core_ini("ZZMI")), loader.join("Mods").join("Ellen").join("mod.ini")] {
                std::fs::create_dir_all(f.parent().unwrap()).unwrap();
                std::fs::write(f, "x").unwrap();
            }
            let game = crate::games::discover(None).remove(0).game_dir;
            write_config(&root, &[Target { code: "ZZMI".into(), game_dir: game.clone() }]).unwrap();
            assert!(ready(None, &["ZZMI"]));
            let found = crate::games::discover(None).remove(0);
            assert_eq!((found.via_xxmi, found.importer_dir, found.game_dir), (true, Some(loader.clone()), game));
            let lnk = crate::sandbox::env_dir("USERPROFILE").unwrap().join("Desktop").join("ZZZ.lnk");
            std::fs::write(&lnk, root.join("Resources").to_string_lossy().as_bytes()).unwrap();
            assert_eq!(shortcuts_into(&root), std::slice::from_ref(&lnk));
            assert_eq!(uninstall(None, &[]).unwrap(), [loader.join("Mods")]);
            assert!(!lnk.exists() && !root.join("Resources").exists() && loader.join("Mods").join("Ellen").join("mod.ini").is_file());
            assert!(walkdir::WalkDir::new(sandbox.join("Recycle Bin")).into_iter().flatten().any(|e| e.file_name() == EXE_NAME));
        });
    }

    #[test]
    fn config_from_nothing_turns_importers_on() {
        let root = tmp("fresh");
        let game = root.join("ZZZ Game");
        std::fs::create_dir_all(&game).unwrap();
        write_config(&root, &[Target { code: "ZZMI".into(), game_dir: Some(game.clone()) }]).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap()).unwrap();
        assert_eq!(v["Launcher"]["enabled_importers"], json!(["ZZMI"]));
        assert_eq!(v["Launcher"]["active_importer"], json!("ZZMI"));
        // the folder as XXMI reads it: the path itself on Windows, a Z:\ path on Linux
        assert_eq!(v["Importers"]["ZZMI"]["Importer"]["game_folder"], json!(crate::wine::for_config(&game, &root)));
    }

    #[test]
    fn config_keeps_what_xxmi_had() {
        let root = tmp("keep");
        let mine = root.join("Genshin");
        std::fs::create_dir_all(&mine).unwrap();
        let text = format!("{{\n    \"Launcher\": {{\n        \"active_importer\": \"GIMI\",\n        \"enabled_importers\": [\n            \"GIMI\"\n        ],\n        \"auto_update\": true\n    }},\n    \"Importers\": {{\n        \"GIMI\": {{\n            \"Importer\": {{\n                \"game_folder\": {}\n            }}\n        }}\n    }}\n}}\n", json!(mine.to_string_lossy()));
        std::fs::write(root.join(CONFIG_FILE), &text).unwrap();
        write_config(&root, &[
            Target { code: "GIMI".into(), game_dir: Some(root.join("elsewhere")) },
            Target { code: "ZZMI".into(), game_dir: None },
        ]).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap()).unwrap();
        assert_eq!(v["Launcher"]["enabled_importers"], json!(["GIMI", "ZZMI"]));
        assert_eq!(v["Launcher"]["active_importer"], json!("GIMI"));
        assert_eq!(v["Launcher"]["auto_update"], json!(true));
        assert_eq!(v["Importers"]["GIMI"]["Importer"]["game_folder"], json!(mine.to_string_lossy()));
    }

    #[test]
    fn a_loader_without_a_known_game_folder_is_listed() {
        let root = tmp("no-game");
        write_config(&root, &[Target { code: "ZZMI".into(), game_dir: None }]).unwrap();
        std::fs::create_dir_all(root.join("ZZMI")).unwrap();
        std::fs::write(root.join("ZZMI").join("d3dx.ini"), "x").unwrap();
        let cfg: Value = serde_json::from_str(&std::fs::read_to_string(root.join(CONFIG_FILE)).unwrap()).unwrap();
        let st = xxmi::status_from(&root, &cfg);
        assert_eq!(st.importers.len(), 1);
        assert_eq!(st.importers[0].importer_dir.as_deref().map(PathBuf::from), Some(root.join("ZZMI")));
    }

    /// Each package's own files, as its release has them (WWMI has no main.ini).
    #[test]
    fn an_install_cut_short_counts_as_missing() {
        for (code, core) in [("ZZMI", "main.ini"), ("WWMI", "WuWa-Model-Importer.ini")] {
            let root = tmp(&format!("half-{code}"));
            let (from, to) = (root.join("from"), root.join(code));
            for f in [format!("Core/{code}/{core}"), format!("Core/{code}/help.ini"), "d3dx.ini".into(), "ShaderFixes/help.ini".into()] {
                let p = from.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, "new").unwrap();
            }
            // a file sits where the ShaderFixes folder goes: the move stops there, after Core
            std::fs::create_dir_all(&to).unwrap();
            std::fs::write(to.join("ShaderFixes"), "in the way").unwrap();
            assert!(merge_last(&from, &to, true, Some(&core_ini(code))).is_err());
            assert!(!importer_installed(&root, code), "{code} is only half there");
            // the next try, from a fresh unpack, finishes it
            std::fs::remove_file(to.join("ShaderFixes")).unwrap();
            let p = from.join(core_ini(code));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "new").unwrap();
            merge_last(&from, &to, true, Some(&core_ini(code))).unwrap();
            assert!(importer_installed(&root, code), "{code} is installed");
        }
    }

    #[test]
    fn a_file_an_antivirus_took_is_named() {
        let root = tmp("gone");
        let libs = root.join("Resources").join("Packages").join("XXMI");
        let targets = [Target { code: "ZZMI".into(), game_dir: None }];
        for d in [&libs, &root.join("ZZMI")] {
            std::fs::create_dir_all(d).unwrap();
            for f in LIBS { std::fs::write(d.join(f), "MZ").unwrap(); }
        }
        std::fs::create_dir_all(root.join("Resources").join("Bin")).unwrap();
        std::fs::write(root.join("Resources").join("Bin").join(EXE_NAME), "MZ").unwrap();
        assert_eq!(gone(&root, &libs, &targets), None);
        std::fs::remove_file(root.join("ZZMI").join("d3d11.dll")).unwrap();
        assert_eq!(gone(&root, &libs, &targets), Some(root.join("ZZMI").join("d3d11.dll")));
    }

    /// The links of github.com/<repo>/releases/expanded_assets/<tag>.
    #[test]
    fn the_release_page_lists_the_same_files() {
        let html = r#"<a href="/SpectrumQT/XXMI-Launcher/releases/download/v2.5.0/XXMI-Launcher-Installer-Online-v2.5.0.msi" rel="nofollow">
            <a href="/SpectrumQT/XXMI-Launcher/releases/download/v2.5.0/XXMI-Launcher-Portable-v2.5.0.zip" rel="nofollow">
            <a href="/SpectrumQT/XXMI-Launcher/archive/refs/tags/v2.5.0.zip" rel="nofollow">"#;
        let rel = Release { assets: page_assets(html) };
        assert_eq!(rel.assets.len(), 2, "not the source code");
        let a = pick(&rel, |n| n.contains("portable") && n.ends_with(".zip")).unwrap();
        assert_eq!(a.browser_download_url, "https://github.com/SpectrumQT/XXMI-Launcher/releases/download/v2.5.0/XXMI-Launcher-Portable-v2.5.0.zip");
    }

    #[test]
    fn merge_keeps_files_when_asked() {
        let root = tmp("merge");
        let (from, to) = (root.join("from"), root.join("to"));
        std::fs::create_dir_all(from.join("Core")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(from.join("d3dx.ini"), "new").unwrap();
        std::fs::write(from.join("Core").join("main.ini"), "core").unwrap();
        std::fs::write(to.join("d3dx.ini"), "mine").unwrap();
        merge(&from, &to, true).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("d3dx.ini")).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(to.join("Core").join("main.ini")).unwrap(), "core");
    }

    #[test]
    fn replacing_files_keeps_the_users() {
        let root = tmp("replace");
        let (from, to) = (root.join("from"), root.join("to"));
        for (f, text) in [("d3d11.dll", "new"), (CONFIG_FILE, "{}"), ("d3dx.ini", "new"), ("Mods/a.ini", "new"), ("Mods/b.ini", "new")] {
            let p = from.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        for f in ["d3d11.dll", CONFIG_FILE, "d3dx.ini", "Mods/a.ini"] {
            let p = to.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "mine").unwrap();
        }
        merge(&from, &to, false).unwrap();
        let read = |f: &str| std::fs::read_to_string(to.join(f)).unwrap();
        assert_eq!(read("d3d11.dll"), "new", "a loader file is replaced");
        assert_eq!((read(CONFIG_FILE), read("d3dx.ini"), read("Mods/a.ini")), ("mine".into(), "mine".into(), "mine".into()));
        assert_eq!(read("Mods/b.ini"), "new", "new files still come");
        assert!(!std::fs::read_dir(&to).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".gachamod-tmp")));
    }

    #[test]
    fn copies_are_whole_or_absent() {
        let root = tmp("copy");
        std::fs::write(root.join("a.dll"), "MZ").unwrap();
        copy_over(&root.join("a.dll"), &root.join("b.dll")).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("b.dll")).unwrap(), "MZ");
        assert!(copy_over(&root.join("missing.dll"), &root.join("c.dll")).is_err());
        assert!(!root.join("c.dll").exists() && !root.join("c.dll.gachamod-tmp").exists());
    }

    #[test]
    fn uninstalling_takes_only_xxmis_own() {
        let root = tmp("only-own");
        // beside XXMI: a user's folder and file, which stay
        std::fs::create_dir_all(root.join("My Games").join("Mods")).unwrap();
        std::fs::write(root.join("notes.txt"), "mine").unwrap();
        std::fs::create_dir_all(root.join("Resources").join("Bin")).unwrap();
        std::fs::create_dir_all(root.join("Themes")).unwrap();
        // GIMI's folder set to XXMI's own folder, and SRMI's to a game folder
        let game = root.join("Star Rail");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("StarRail.exe"), "MZ").unwrap();
        std::fs::write(game.join("d3dx.ini"), "x").unwrap();
        let cfg = json!({ "Importers": {
            "GIMI": { "Importer": { "importer_folder": "." } },
            "SRMI": { "Importer": { "importer_folder": game.to_string_lossy() } },
        } });
        std::fs::write(root.join(CONFIG_FILE), cfg.to_string()).unwrap();
        // ZZMI with a Mods folder kept under another name
        let zz = root.join("ZZMI");
        std::fs::create_dir_all(zz.join("Mods (old)")).unwrap();
        std::fs::create_dir_all(zz.join("Mods")).unwrap();
        std::fs::write(zz.join("d3dx.ini"), "x").unwrap();
        assert_eq!(importer_dir(&root, "GIMI"), root.join("GIMI"), "XXMI's own folder is never a loader's");
        let all = plan_removal(&root, &[]);
        for p in [root.join("My Games"), root.join("notes.txt"), game.join("StarRail.exe"), game.join("d3dx.ini"), zz.join("Mods (old)"), zz.join("Mods")] {
            assert!(!all.recycle.contains(&p), "{} stays", p.display());
        }
        assert!(all.recycle.contains(&root.join("Resources")) && all.recycle.contains(&root.join("Themes")));
        assert!(all.recycle.contains(&root.join(CONFIG_FILE)) && all.recycle.contains(&zz.join("d3dx.ini")));
        assert!(plan_removal(&root, &["SRMI".into()]).recycle.is_empty(), "a game's folder is never emptied");
    }

    #[test]
    fn odd_importer_codes_name_no_folder() {
        assert!(plain_code("ZZMI") && plain_code("EFMI"));
        for c in ["", "..", "../x", "ZZ MI", "C:", "a\\b"] { assert!(!plain_code(c), "{c}"); }
    }
}
