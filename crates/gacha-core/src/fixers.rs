//! Fixers for mods a game update broke, from GameBanana or GitHub. Each file goes to
//! `<data>/fixers/<game>/<tool name>/<file name>/` (archives are extracted there) and is listed in
//! `<data>/fixers/<game>/fixers.json`. When a mod needs more than the hash swap gachamod does itself, gachamod
//! downloads the fixer the fix data names and runs it on that mod, as its readme says to (from inside the mod's
//! folder), with a backup of the mod first, once the player said yes to it (consent.rs). Its code and data are never
//! copied into gachamod. Owner: FIXES area.

use crate::download::{download, safe_file_name};
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

mod consent;
pub use consent::{allow, question, Question};
use consent::{clear, Cleared};

/// A downloaded fixer file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct FixerFile {
    pub tool_id: u64,
    pub file_id: u64,
    /// The tool's name on GameBanana ("7.2 Odette and Vesna Fix").
    pub tool: String,
    /// The file's name on GameBanana ("version_72_fix.exe").
    pub file: String,
    /// The folder it was saved in.
    pub dir: String,
    /// What Explorer shows: the one program in the folder (an .exe, else a .bat or .py), or the folder itself.
    pub main: String,
    pub at: i64,
    /// The link the fix data gives for the tool, for one that comes from GitHub.
    pub source: String,
    /// It opens a window of its own and works through the whole Mods folder there, so it runs once for every mod
    /// that needs it. Worked out when listed, not saved.
    #[serde(skip_deserializing)]
    pub window: bool,
    /// Bytes the fixer takes on disk. Measured when listed, not saved.
    #[serde(skip_deserializing)]
    pub size: u64,
}

/// One file of a GameBanana tool to download.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FixerRequest {
    pub tool_id: u64,
    pub file_id: u64,
    pub tool: String,
    pub file: String,
    pub url: String,
    /// The MD5 GameBanana lists for the file, checked when given.
    pub md5: Option<String>,
    pub source: String,
}

const LIST: &str = "fixers.json";

fn root(data_dir: &Path, game: &str) -> Result<PathBuf> {
    // a game id is one plain folder name (extension games included)
    if game.is_empty() || game.len() > 40 || !game.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(Error::Invalid(format!("Unknown game \"{game}\"")));
    }
    Ok(data_dir.join("fixers").join(game))
}

/// A folder name from a name on GameBanana, kept short so the paths inside stay under Windows' limit.
fn folder_name(name: &str, fallback: &str) -> String {
    let s: String = safe_file_name(name).chars().take(60).collect();
    let s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() || s == "download.bin" { fallback.into() } else { s }
}

/// The fixers downloaded for a game, oldest first. Ones whose files were deleted since are left out.
pub fn list(data_dir: &Path, game: &str) -> Result<Vec<FixerFile>> {
    let path = root(data_dir, game)?.join(LIST);
    let all: Vec<FixerFile> = crate::xxmi::read_own(&path)?;
    Ok(all.into_iter().filter(|f| Path::new(&f.main).exists()).map(|mut f| { f.window = is_window_exe(Path::new(&f.main)); f.size = dir_size(Path::new(&f.dir)); f }).collect())
}

/// Bytes in a folder.
fn dir_size(dir: &Path) -> u64 {
    walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()
}

/// Delete a downloaded fixer: its folder and its line in the list. The next time a mod needs it, it is downloaded
/// again, and asks again before it runs. Only a folder of its own inside the game's fixers folder is deleted. An id that
/// matches nothing is an error, so nobody is told something was deleted when it wasn't.
pub fn remove(data_dir: &Path, game: &str, file_id: u64) -> Result<()> {
    let base = root(data_dir, game)?;
    let path = base.join(LIST);
    let mut all: Vec<FixerFile> = crate::xxmi::read_own(&path)?;
    let Some(at) = all.iter().position(|f| same_id(f.file_id, file_id)) else {
        return Err(Error::Invalid("That fixer isn't downloaded any more".into()));
    };
    let gone = all.remove(at);
    let dir = PathBuf::from(&gone.dir);
    if own_folder(&base, &dir) { std::fs::remove_dir_all(&dir)?; }
    if let Some(up) = dir.parent().filter(|p| own_folder(&base, p)) { let _ = std::fs::remove_dir(up); }
    save_list(&path, &all)?;
    consent::forget(data_dir, &gone)
}

/// Write the list whole or not at all.
fn save_list(path: &Path, all: &[FixerFile]) -> Result<()> {
    crate::xxmi::write_atomic(path, serde_json::to_string_pretty(all).map_err(|e| Error::Invalid(e.to_string()))?.as_bytes())
}

/// `dir` is a folder below `base` (the game's fixers folder) by plain names only, with no `..`, and still below it
/// once links on the way there are followed. Only such a folder is ever deleted. A link at `dir` itself is fine:
/// deleting it takes the link away, not what it points at.
fn own_folder(base: &Path, dir: &Path) -> bool {
    use std::path::Component;
    let Ok(rest) = dir.strip_prefix(base) else { return false };
    if rest.as_os_str().is_empty() || !rest.components().all(|c| matches!(c, Component::Normal(_))) { return false; }
    let (Some(parent), Ok(real_base)) = (dir.parent(), std::fs::canonicalize(base)) else { return false };
    std::fs::symlink_metadata(dir).is_ok() && std::fs::canonicalize(parent).is_ok_and(|p| p.starts_with(&real_base))
}

/// Two file ids that are the same once a JavaScript number has rounded one of them: the screen only ever holds the
/// ids as doubles, and a link's id uses all 64 bits.
fn same_id(a: u64, b: u64) -> bool { a == b || (a as f64) == (b as f64) }

/// The same fixer: the same GameBanana tool, or the same link in the fix data.
fn same_fixer(a: &FixerFile, b: &FixerFile) -> bool {
    (a.tool_id != 0 && a.tool_id == b.tool_id) || (!a.source.is_empty() && a.source == b.source)
}

/// List a downloaded fixer. Older versions of the same fixer are deleted, so there is one copy of each: the newest.
fn remember(data_dir: &Path, game: &str, entry: &FixerFile) -> Result<()> {
    let mut all = list(data_dir, game)?;
    let base = root(data_dir, game)?;
    for old in all.iter().filter(|f| f.file_id != entry.file_id && same_fixer(f, entry) && f.dir != entry.dir) {
        let dir = PathBuf::from(&old.dir);
        if own_folder(&base, &dir) { let _ = std::fs::remove_dir_all(&dir); }
        if let Some(up) = dir.parent().filter(|p| own_folder(&base, p)) { let _ = std::fs::remove_dir(up); }
    }
    all.retain(|f| f.file_id != entry.file_id && !same_fixer(f, entry));
    all.push(entry.clone());
    save_list(&base.join(LIST), &all)
}

/// Only GameBanana's own https download link for this very file (`/dl/<file_id>`), so a tool page can't hand over a
/// link to some other upload under its file's name.
fn from_gamebanana(url: &str, file_id: u64) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some_and(|h| h == "gamebanana.com" || h.ends_with(".gamebanana.com"))
            && u.path().trim_end_matches('/').strip_prefix("/dl/").and_then(|id| id.parse::<u64>().ok()).is_some_and(|id| same_id(id, file_id))
    })
}

/// Download one file of a GameBanana tool and keep it in the fixers folder. Downloading a file again replaces it.
pub async fn fetch(http: &reqwest::Client, data_dir: &Path, game: &str, req: FixerRequest) -> Result<FixerFile> {
    if !from_gamebanana(&req.url, req.file_id) { return Err(Error::Invalid("Fixers are only downloaded from GameBanana".into())); }
    fetch_from(http, data_dir, game, req).await
}

async fn fetch_from(http: &reqwest::Client, data_dir: &Path, game: &str, req: FixerRequest) -> Result<FixerFile> {
    let base = root(data_dir, game)?;
    // one folder per link: a part left by another file of the same name (an older release) is never carried on from
    let tmp = base.join(format!(".downloading-{:x}", link_id(&req.url)));
    let got = download(http, &req.url, &tmp, &req.file, None, |_, _| true).await?;
    if let Some(want) = req.md5.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
        if !got.md5.eq_ignore_ascii_case(want) {
            let _ = tokio::fs::remove_dir_all(&tmp).await;
            return Err(Error::Invalid("The download came out different from GameBanana's copy. Try again".into()));
        }
    }
    let (data, game) = (data_dir.to_path_buf(), game.to_string());
    let placed = tokio::task::spawn_blocking(move || place(&data, &game, &req, &got.path))
        .await
        .unwrap_or_else(|e| Err(Error::Invalid(e.to_string())));
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    placed
}

/// Move a downloaded file into its folder (extracting an archive) and list it.
pub fn place(data_dir: &Path, game: &str, req: &FixerRequest, downloaded: &Path) -> Result<FixerFile> {
    let file = safe_file_name(&req.file);
    let stem = Path::new(&file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let base = root(data_dir, game)?;
    let dir = base.join(folder_name(&req.tool, "Fixer")).join(folder_name(&stem, "Files"));
    // unpacked in a folder of its own first: a copy that worked stays until the new one is whole. Named after the
    // folder it's for, beside the tools' folders, so it never shares a name with another fixer's folder.
    let id = link_id(&dir.to_string_lossy());
    let (new, old) = (base.join(format!(".placing-{id:x}")), base.join(format!(".replaced-{id:x}")));
    for stale in [&new, &old] { if own_folder(&base, stale) { std::fs::remove_dir_all(stale)?; } }
    std::fs::create_dir_all(&new)?;
    let filled = if crate::archive::detect(downloaded).is_ok() {
        let r = crate::archive::extract(downloaded, &new).map(|_| ());
        let _ = std::fs::remove_file(downloaded);
        r
    } else {
        let to = new.join(&file);
        std::fs::rename(downloaded, &to).or_else(|_| std::fs::copy(downloaded, &to).map(|_| { let _ = std::fs::remove_file(downloaded); })).map_err(Error::from)
    };
    if let Err(e) = filled { let _ = std::fs::remove_dir_all(&new); return Err(e); }
    if let Err(e) = swap_in(&new, &dir, &old) { let _ = std::fs::remove_dir_all(&new); return Err(e); }
    let entry = FixerFile {
        tool_id: req.tool_id, file_id: req.file_id, tool: req.tool.clone(), file: req.file.clone(),
        dir: dir.to_string_lossy().into_owned(), main: main_of(&dir).to_string_lossy().into_owned(), at: crate::db::now(),
        source: req.source.clone(), window: false, size: dir_size(&dir),
    };
    remember(data_dir, game, &entry)?;
    Ok(entry)
}

/// Put the unpacked folder `new` where `dir` is. A copy already there is moved aside to `old` first and deleted only
/// once the new one is in place, so a copy in use (the fixer still running) stays whole and the error says so.
fn swap_in(new: &Path, dir: &Path, old: &Path) -> Result<()> {
    if let Some(up) = dir.parent() { std::fs::create_dir_all(up)?; }
    if std::fs::symlink_metadata(dir).is_err() { return crate::ini::rename_retry(new, dir); }
    crate::ini::rename_retry(dir, old)?;
    if let Err(e) = crate::ini::rename_retry(new, dir) {
        let _ = std::fs::rename(old, dir);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(old);
    Ok(())
}

/// The program to point at: the only .exe, else the only .bat or .cmd, else the only .py. Two of a kind (or none)
/// means the folder.
fn main_of(dir: &Path) -> PathBuf {
    match programs(dir).as_slice() {
        [one] => one.clone(),
        _ => dir.to_path_buf(),
    }
}

/// The programs of the first kind a folder has: its .exe files, else .bat or .cmd, else .py. Empty when it has none.
fn programs(dir: &Path) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = walkdir::WalkDir::new(dir).max_depth(4).into_iter().flatten()
        .filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect();
    let ext = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    for kinds in [&["exe"][..], &["bat", "cmd"][..], &["py", "pyw"][..]] {
        let found: Vec<PathBuf> = files.iter().filter(|p| kinds.contains(&ext(p).as_str())).cloned().collect();
        if !found.is_empty() { return found; }
    }
    Vec::new()
}

/// A file in the fixers folder, which can be a program. Only a fix starts those, so the window can't open one.
pub fn is_fixer_file(data_dir: &Path, path: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    path.is_file() && matches!((real(path), real(&data_dir.join("fixers"))), (Some(p), Some(all)) if p.starts_with(&all))
}

/// Why a fixer can't start: main_of gave its folder, which has several programs of one kind, or none gachamod can run.
fn no_start(main: &Path, tool: &str) -> Error {
    Error::Invalid(if programs(main).is_empty() { format!("{tool} has no program gachamod can run (.exe, .bat, or .py). Open the tool's folder to run it yourself") }
        else { format!("{tool} has more than one program in it, so gachamod can't tell which to run") })
}

// ── fixers that live on GitHub ──

#[derive(Deserialize)]
struct Release { assets: Vec<Asset> }
#[derive(Deserialize)]
struct Asset { id: u64, name: String, browser_download_url: String }

/// A number that stays the same for the same link (for a script file, which has no id of its own).
fn link_id(s: &str) -> u64 {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(s.as_bytes());
    u64::from_le_bytes(h[..8].try_into().unwrap_or_default())
}

/// Wuwa Mod Fixer. Beside the program with a window, its releases have one for the command line (`WUWA_CLI`), which takes the
/// mod's folder as an argument and asks nothing. Without arguments it only prints an error.
const WUWA: &str = "https://github.com/Moonholder/Wuwa_Mod_Fixer";
const WUWA_CLI: &str = "wuwa-mod-cli";

/// The Windows program of a release: an .exe, else a zip that names Windows, else any zip. One for the command line only for
/// a fixer whose arguments gachamod knows (`arguments`): `cli`.
fn windows_asset(assets: &[Asset], cli: bool) -> Option<&Asset> {
    let n = |a: &Asset| a.name.to_ascii_lowercase();
    let not_other = |a: &&Asset| !["linux", "mac", "darwin", "arm64"].iter().any(|o| n(a).contains(o));
    let exe = |want: bool| assets.iter().filter(not_other).find(|a| n(a).ends_with(".exe") && n(a).split(['-', '_', '.']).any(|w| w == "cli") == want);
    exe(cli).or_else(|| exe(!cli))
        .or_else(|| assets.iter().filter(not_other).find(|a| n(a).ends_with(".zip") && n(a).contains("win")))
        .or_else(|| assets.iter().filter(not_other).find(|a| n(a).ends_with(".zip")))
}

/// Download a fixer from GitHub: the newest release's Windows program for a repository link, or the file itself
/// for a link to one file (`github.com/<owner>/<repo>/blob/<branch>/<path>`). A copy already downloaded is used
/// when it's the newest.
pub async fn fetch_github(http: &reqwest::Client, data_dir: &Path, game: &str, source: &str, tool: &str) -> Result<FixerFile> {
    let u = url::Url::parse(source).map_err(|_| Error::Invalid(format!("\"{source}\" isn't a link")))?;
    if u.scheme() != "https" || u.host_str() != Some("github.com") { return Err(Error::Invalid("Only GitHub links are read here".into())); }
    let parts: Vec<&str> = u.path_segments().map(|s| s.filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    let [owner, repo, rest @ ..] = parts.as_slice() else { return Err(Error::Invalid(format!("\"{source}\" isn't a GitHub project"))) };
    let (url, file, id) = if rest.first() == Some(&"blob") && rest.len() >= 3 {
        let raw = format!("https://raw.githubusercontent.com/{owner}/{repo}/{}", rest[1..].join("/"));
        (raw, rest.last().copied().unwrap_or("fix.py").to_string(), link_id(source))
    } else {
        let r = http.get(format!("https://api.github.com/repos/{owner}/{repo}/releases/latest"))
            .header("Accept", "application/vnd.github+json").send().await.map_err(|e| Error::unreachable("GitHub", e.without_url()))?;
        if r.status().as_u16() == 403 || r.status().as_u16() == 429 {
            return Err(Error::RateLimited { site: "GitHub".into(), wait: "an hour" });
        }
        if !r.status().is_success() { return Err(Error::Site { site: "GitHub".into(), status: r.status().as_u16(), message: format!("{tool}'s newest release didn't come") }); }
        let rel: Release = r.json().await.map_err(|e| Error::Decode(e.to_string()))?;
        let a = windows_asset(&rel.assets, source == WUWA).ok_or_else(|| Error::Invalid(format!("{tool}'s newest release has no Windows program")))?;
        (a.browser_download_url.clone(), a.name.clone(), a.id)
    };
    if let Some(f) = list(data_dir, game)?.into_iter().find(|f| f.file_id == id && f.source == source) { return Ok(f); }
    fetch_from(http, data_dir, game, FixerRequest { tool_id: 0, file_id: id, tool: tool.into(), file, url, md5: None, source: source.into() }).await
}

// ── running a fixer on a mod ──

/// What running a fixer on one mod did.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixerRun {
    pub mod_id: String,
    pub name: String,
    /// Copies of what it changed: restoring it undoes the run. None when it changed nothing.
    pub backup: Option<crate::backups::Backup>,
    /// Files it changed, added or removed.
    pub changed: usize,
    /// It was still running at the time limit and was stopped.
    pub stopped: bool,
    /// The end of what it printed.
    pub output: String,
    /// Not one of the mods the run was for: a fixer with a window of its own went through the whole Mods folder and
    /// changed this one too. `backup` undoes that.
    pub other: bool,
    /// The mod is excluded from automatic fixes, so gachamod put back the files the fixer changed in it. No backup.
    pub put_back: bool,
    /// Files the fixer changed that gachamod had no copy of, so Undo can't put them back (another mod's files other
    /// than its inis).
    pub unsaved: usize,
}

/// A console fixer that's still running after this waits for a key press nobody can give it.
const CONSOLE_LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
/// Most a console fixer may print before it's stopped.
const OUTPUT_LIMIT: u64 = 32 * 1024 * 1024;
/// How long a fixer with its own window is watched for.
const WINDOW_LIMIT: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// A window fixer is done once the Mods folder has stayed the same this long after it changed something.
const QUIET: std::time::Duration = std::time::Duration::from_secs(6);

static STOP_WAITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Stop watching a fixer's window now and go by what it has changed so far.
pub fn stop_waiting() { STOP_WAITING.store(true, std::sync::atomic::Ordering::Relaxed); }

type Snapshot = std::collections::BTreeMap<String, (u64, Option<std::time::SystemTime>)>;

fn snapshot(dir: &Path) -> Snapshot {
    walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).filter_map(|e| {
        let rel = e.path().strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/");
        let m = e.metadata().ok()?;
        Some((rel, (m.len(), m.modified().ok())))
    }).collect()
}

/// (changed or removed files, created files)
fn diff(before: &Snapshot, after: &Snapshot) -> (Vec<String>, Vec<String>) {
    let changed = before.iter().filter(|(rel, meta)| after.get(*rel) != Some(*meta)).map(|(rel, _)| rel.clone()).collect();
    let created = after.keys().filter(|r| !before.contains_key(*r)).cloned().collect();
    (changed, created)
}

/// An .exe built for its own window (not a console).
fn is_window_exe(p: &Path) -> bool {
    use std::io::Read;
    // the headers sit in the first few KB: reading only those keeps a 300 MB one-file build from being loaded whole
    let Ok(f) = std::fs::File::open(p) else { return false };
    let mut b = Vec::with_capacity(8192);
    if f.take(8192).read_to_end(&mut b).is_err() { return false; }
    let at = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
    let Some(pe) = at(0x3c) else { return false };
    if b.get(pe..pe + 4) != Some(b"PE\0\0") { return false; }
    b.get(pe + 24 + 68..pe + 24 + 70).is_some_and(|s| u16::from_le_bytes([s[0], s[1]]) == 2)
}

/// Python to run a .py fixer with: the py launcher, else a python.exe on PATH. The python.exe in WindowsApps is
/// Microsoft Store Python when that is installed and a placeholder that only opens the Store when it isn't, so it
/// counts only when it answers `--version`.
fn find_python() -> Option<(PathBuf, Vec<&'static str>)> {
    let path = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    if let Some(p) = dirs.iter().map(|d| d.join("py.exe")).find(|p| p.is_file()) { return Some((p, vec!["-3"])); }
    let store = |d: &PathBuf| d.to_string_lossy().to_ascii_lowercase().contains("windowsapps");
    if let Some(p) = dirs.iter().filter(|d| !store(d)).map(|d| d.join("python.exe")).find(|p| p.is_file()) { return Some((p, vec![])); }
    dirs.iter().filter(|d| store(d)).map(|d| d.join("python.exe")).find(|p| std::fs::symlink_metadata(p).is_ok() && answers_version(p)).map(|p| (p, vec![]))
}

/// `python.exe --version` ran and succeeded within a few seconds. The Store's placeholder fails it without opening
/// anything.
fn answers_version(python: &Path) -> bool {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(python);
    cmd.arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let Ok(mut child) = cmd.spawn() else { return false };
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(5) {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) => return false,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

struct Ran { window: bool, stopped: bool, output: String }

/// What a fixer is started with. Nearly all take nothing and work on the folder they run in. Wuwa Mod Fixer's command line
/// takes that folder. Its newest kind of texture fix needs loader files 1.3.3 (its readme), so with older or unknown ones it
/// gets the switch for the older kind.
fn arguments(fixer: &FixerFile, dir: &Path, loader: Option<[u32; 3]>) -> Vec<std::ffi::OsString> {
    let name = Path::new(&fixer.main).file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if fixer.source != WUWA || !name.starts_with(WUWA_CLI) { return Vec::new(); }
    let mut out = vec!["--path".into(), dir.into()];
    if loader.is_none_or(|v| v < [1, 3, 3]) { out.push("--no-dhash".into()); }
    out
}

/// A folder reached through a folder named Mods. Fix All Character Mods and others refuse to work anywhere else, and a player's
/// Mods folder can have any name. The link goes when this is dropped; what it leads to stays.
struct UnderMods { dir: PathBuf, link: Option<PathBuf> }

impl UnderMods {
    fn of(dir: &Path, data_dir: &Path) -> UnderMods {
        let as_is = UnderMods { dir: dir.to_path_buf(), link: None };
        if dir.to_string_lossy().contains("Mods") { return as_is; }
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let up = data_dir.join("fixers").join(format!(".run-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let link = up.join("Mods");
        if std::fs::create_dir_all(&up).is_err() { return as_is; }
        if link_to(&link, dir) { UnderMods { dir: link.clone(), link: Some(link) } } else { let _ = std::fs::remove_dir(&up); as_is }
    }
}

impl Drop for UnderMods {
    fn drop(&mut self) {
        // remove_dir takes a link away, never what it points at
        if let Some(l) = &self.link { let _ = std::fs::remove_dir(l); if let Some(up) = l.parent() { let _ = std::fs::remove_dir(up); } }
    }
}

/// Make `link` lead to the folder `to`. A junction on Windows, which needs no administrator.
#[cfg(windows)]
fn link_to(link: &Path, to: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("cmd");
    // the paths come from variables: a mod's folder can have an & or a % in its name
    c.env("GACHAMOD_LINK", link).env("GACHAMOD_TO", to).raw_arg("/D /V:OFF /S /C \"mklink /J \"%GACHAMOD_LINK%\" \"%GACHAMOD_TO%\"\"");
    c.creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success())
}
#[cfg(not(windows))]
fn link_to(link: &Path, to: &Path) -> bool { std::os::unix::fs::symlink(to, link).is_ok() }

/// Start a fixer in `cwd` with `args` and wait for it. A console program runs hidden: its questions get the folder and then
/// Enter.
fn launch(fixer: &mut Cleared, cwd: &Path, args: &[std::ffi::OsString], tool: &str) -> Result<Ran> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let main = &fixer.main.clone();
    let ext = main.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let window = ext == "exe" && is_window_exe(main);
    // the retry copy sits in the mod's folder, among files that came from the mod
    let in_mod = main.parent() == Some(cwd);
    let mut cmd = match ext.as_str() {
        "exe" => Command::new(main),
        "bat" | "cmd" => {
            let mut c = Command::new("cmd");
            // the path holds names strangers picked (the fixer's, the mod's), and cmd would act on an & or %TEMP% in it:
            // read from a variable it's only a path
            c.env("GACHAMOD_FIXER", main);
            #[cfg(windows)]
            { use std::os::windows::process::CommandExt; c.raw_arg("/D /V:OFF /S /C \"\"%GACHAMOD_FIXER%\"\""); }
            // cwd is the mod's folder: without this cmd looks there first for every program the script calls
            c.env("NoDefaultCurrentDirectoryInExePath", "1");
            c
        }
        "py" | "pyw" => {
            let (py, args) = find_python().ok_or_else(|| Error::Invalid("gachamod couldn't find Python. Install it from python.org, then try again".into()))?;
            let mut c = Command::new(py);
            c.args(args).arg(main);
            // keeps the script's folder (the mod's) off sys.path, so a module the mod ships isn't imported; Python
            // before 3.11 ignores it, and run_on_mod doesn't retry in a mod that ships Python files
            if in_mod { c.env("PYTHONSAFEPATH", "1"); }
            c
        }
        _ => return Err(no_start(main, tool)),
    };
    cmd.args(args).current_dir(cwd);
    // what it prints goes to a file, which Python writes in the PC's old code page: a mod's name in another script would
    // stop it halfway
    cmd.env("PYTHONUTF8", "1");
    // Python (a .bat can start it too) leaves no __pycache__ in the fixer's folder: new programs there ask the player again
    cmd.env("PYTHONDONTWRITEBYTECODE", "1");
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let log = std::env::temp_dir().join(format!("gachamod-fixer-{}-{}.log", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    if !window {
        let f = std::fs::File::create(&log)?;
        cmd.stdin(Stdio::piped()).stdout(Stdio::from(f.try_clone()?)).stderr(Stdio::from(f));
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    }
    let mut child = fixer.start(&mut cmd, tool)?;
    if let Some(mut input) = child.stdin.take() {
        let answers = format!("{}\n{}", cwd.display(), "\n".repeat(30));
        // dropping it at the end closes the input, so a question after these gets "end of input"
        std::thread::spawn(move || { let _ = input.write_all(answers.as_bytes()); });
    }
    let limit = if window { WINDOW_LIMIT } else { CONSOLE_LIMIT };
    let start = std::time::Instant::now();
    let stopped = loop {
        if child.try_wait()?.is_some() { break false; }
        // one stuck printing in a loop would fill the drive: it's stopped like one past the time limit
        let flooding = !window && std::fs::metadata(&log).is_ok_and(|m| m.len() > OUTPUT_LIMIT);
        if start.elapsed() > limit || flooding {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("taskkill").args(["/PID", &child.id().to_string(), "/T", "/F"]).creation_flags(0x0800_0000).output();
            }
            let _ = child.kill();
            let _ = child.wait();
            break true;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    };
    let output = read_end(&log, 8 * 1024);
    let _ = std::fs::remove_file(&log);
    let tail: String = output.chars().rev().take(2000).collect::<Vec<_>>().into_iter().rev().collect();
    Ok(Ran { window, stopped, output: tail.trim().to_string() })
}

/// The last `max` bytes of a file as text, without reading the rest.
fn read_end(path: &Path, max: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if f.seek(SeekFrom::Start(len.saturating_sub(max))).is_err() { return String::new(); }
    let mut b = Vec::new();
    let _ = f.take(max).read_to_end(&mut b);
    String::from_utf8_lossy(&b).into_owned()
}

/// Remove a file, waiting a moment for a program that is still closing to let go of it.
fn remove_soon(path: &Path) {
    for _ in 0..10 {
        if std::fs::remove_file(path).is_ok() || !path.exists() { return; }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

#[track_caller]
fn lock(shared: &crate::db::Shared) -> Result<crate::db::Guard<'_>> {
    shared.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()))
}

fn gone() -> Error { Error::Invalid("That fixer isn't downloaded any more. Try again".into()) }

fn fixer_of(data_dir: &Path, game: &str, file_id: u64) -> Result<FixerFile> {
    list(data_dir, game)?.into_iter().find(|f| same_id(f.file_id, file_id)).ok_or_else(gone)
}

/// The name of a fixer's file in what players say about it (votes.rs).
fn name_of(game: &str, f: &FixerFile) -> Option<String> { Some(format!("{}@{}", crate::fixes::fixer_name(game, &f.source, f.tool_id)?, f.file_id)) }

/// A mod with every file copied, ready for a fixer.
struct Readied { m: crate::model::ModEntry, dir: PathBuf, before: Snapshot, backup: crate::backups::Backup }

fn ready(shared: &crate::db::Shared, game: &str, mod_id: &str, tool: &str) -> Result<Readied> {
    let m = crate::library::get(&*lock(shared)?, game, mod_id)?;
    let dir = PathBuf::from(&m.path);
    if !dir.is_dir() { return Err(Error::Invalid(format!("{}'s folder isn't there any more", m.name))); }
    let before = snapshot(&dir);
    let files: Vec<String> = before.keys().cloned().collect();
    let db = lock(shared)?;
    // listing trims a backup that an earlier run of this mod never finished (the app was closed while it ran)
    let _ = crate::backups::list(&db, Some(game), Some(mod_id));
    let backup = crate::backups::take_open(&db, game, mod_id, &dir, &files, &format!("Ran {tool} on {}", m.name))?;
    drop(db);
    Ok(Readied { m, dir, before, backup })
}

/// Measure what the fixer did to a mod: the backup keeps only what changed, and the run is remembered.
fn settle(shared: &crate::db::Shared, game: &str, r: Readied, after: &Snapshot, fixer: &FixerFile, stopped: bool, output: &str) -> Result<FixerRun> {
    let (tool, name) = (fixer.tool.as_str(), name_of(game, fixer));
    let (touched, created) = diff(&r.before, after);
    // a fixer that saves every file again changes their times, not their bytes: keep copies of the ones it changed
    let copies = crate::backups::folder(&*lock(shared)?, &r.backup.id);
    let changed = crate::backups::differing(&copies, &r.dir, &touched);
    let n = changed.len() + created.len();
    let backup = { let db = lock(shared)?; crate::backups::keep_only(&db, r.backup, &changed, &created)?.map(|b| crate::backups::known_as(&db, b, name.clone())) };
    if backup.is_some() && r.m.loaded() { crate::devtools::mark_changed(game); }
    let _ = crate::fixes::note_attempt(&*lock(shared)?, game, &r.m.id, tool, n);
    if backup.is_none() { let _ = crate::fixlog::note_nothing(&*lock(shared)?, game, &r.m.id, &r.m.name, tool, name.as_deref()); }
    crate::logs::info(format!("Ran {tool} on {}: {n} files changed{}", r.m.name, if stopped { ", stopped at the time limit" } else { "" }));
    Ok(FixerRun { mod_id: r.m.id.clone(), name: r.m.name.clone(), backup, changed: n, stopped, output: output.into(), ..Default::default() })
}

/// A run that ended in an error: the fixer may have changed files before it stopped, so the backup keeps the copies
/// of those (Undo still works) and is dropped only when nothing changed.
fn trim(shared: &crate::db::Shared, backup: crate::backups::Backup, dir: &Path, before: &Snapshot) {
    let (touched, created) = diff(before, &snapshot(dir));
    let Ok(db) = lock(shared) else { return };
    let changed = crate::backups::differing(&crate::backups::folder(&db, &backup.id), dir, &touched);
    let _ = crate::backups::keep_only(&db, backup, &changed, &created);
}

/// Another mod a fixer with a window of its own may change while it goes through the whole Mods folder, with a copy
/// of its inis taken first (every file of one excluded from automatic fixes, so all of it can be put back).
struct Guarded { m: crate::model::ModEntry, dir: PathBuf, before: Snapshot, backup: crate::backups::Backup }

fn is_ini(rel: &str) -> bool { rel.to_ascii_lowercase().ends_with(".ini") }

/// A file Windows, cmd or Python would load or run when a program starts next to it: programs, scripts, DLLs and
/// Python modules.
fn runnable(rel: &str) -> bool {
    const KINDS: [&str; 17] = [".py", ".pyc", ".pyd", ".pyw", ".dll", ".exe", ".com", ".bat", ".cmd", ".ps1", ".vbs", ".vbe", ".js", ".jse", ".wsf", ".wsh", ".msc"];
    let rel = rel.to_ascii_lowercase();
    KINDS.iter().any(|k| rel.ends_with(k))
}

/// Copy the other mods of the game (every one not in `skip`) before a fixer that works through the whole Mods folder.
/// A mod whose copy fails is left out and logged: the run goes on for the rest.
fn guard_others(shared: &crate::db::Shared, game: &str, mods: Vec<crate::model::ModEntry>, skip: &[&str], tool: &str) -> Vec<Guarded> {
    let mut out = Vec::new();
    for m in mods.into_iter().filter(|m| !skip.contains(&m.id.as_str())) {
        let dir = PathBuf::from(&m.path);
        if !dir.is_dir() { continue; }
        let before = snapshot(&dir);
        let files: Vec<String> = before.keys().filter(|r| m.no_auto_fix || is_ini(r)).cloned().collect();
        let taken = lock(shared).and_then(|db| crate::backups::take_open(&db, game, &m.id, &dir, &files, &format!("Ran {tool} on {}", m.name)));
        match taken {
            Ok(backup) => out.push(Guarded { m, dir, before, backup }),
            Err(e) => crate::logs::warn(format!("couldn't copy {} before running {tool}: {e}", m.name)),
        }
    }
    out
}

/// What the fixer did to one of the other mods: the backup keeps what changed, and a mod excluded from automatic fixes
/// gets its files put back. None when the fixer left it alone.
fn settle_other(shared: &crate::db::Shared, game: &str, g: Guarded, tool: &str) -> Result<Option<FixerRun>> {
    let after = snapshot(&g.dir);
    let (touched, created) = diff(&g.before, &after);
    let (saved, unsaved): (Vec<String>, Vec<String>) = touched.into_iter().partition(|r| g.backup.files.contains(r));
    let copies = crate::backups::folder(&*lock(shared)?, &g.backup.id);
    let changed = crate::backups::differing(&copies, &g.dir, &saved);
    let backup = crate::backups::keep_only(&*lock(shared)?, g.backup, &changed, &created)?;
    let n = changed.len() + created.len() + unsaved.len();
    if n == 0 { return Ok(None); }
    let mut run = FixerRun { mod_id: g.m.id.clone(), name: g.m.name.clone(), changed: n, other: true, unsaved: unsaved.len(), ..Default::default() };
    if g.m.no_auto_fix {
        if let Some(b) = &backup {
            let put = crate::backups::restore(&*lock(shared)?, &b.id);
            match put {
                Ok(_) => {
                    crate::logs::info(format!("{tool} changed {} files in {}, which is excluded from automatic fixes: put them back", n, g.m.name));
                    run.put_back = true;
                    return Ok(Some(run));
                }
                Err(e) => crate::logs::warn(format!("couldn't put back {} after {tool} changed it: {e}", g.m.name)),
            }
        }
    }
    if backup.is_some() && g.m.loaded() { crate::devtools::mark_changed(game); }
    crate::logs::info(format!("{tool} also changed {n} files in {}{}", g.m.name, if unsaved.is_empty() { String::new() } else { format!(", {} without a copy", unsaved.len()) }));
    run.backup = backup;
    Ok(Some(run))
}

/// Open a fixer that has its own window and watch what it does. Nobody has to close it: it is done when it has
/// changed files under `watch` (the Mods folder) and they have then stayed the same for a few seconds, when its
/// window is closed, when the player says to stop waiting, or after ten minutes. The window is left open.
fn launch_window(fixer: &mut Cleared, cwd: &Path, tool: &str, watch: &Path) -> Result<()> {
    use std::sync::atomic::Ordering;
    // Windows reports changes under the folder; only when it can't watch it is the folder listed again each time
    let events = watch_changes(watch);
    let mut cmd = std::process::Command::new(&fixer.main);
    let mut child = fixer.start(cmd.current_dir(cwd), tool)?;
    STOP_WAITING.store(false, Ordering::Relaxed);
    let start = std::time::Instant::now();
    let mut last = if events.is_none() { Some(snapshot(watch)) } else { None };
    let mut changed_at: Option<std::time::Instant> = None;
    loop {
        let changed = match &events {
            Some((_, rx)) => match rx.recv_timeout(std::time::Duration::from_millis(500)) {
                Ok(()) => { while rx.try_recv().is_ok() {} true }
                Err(_) => false,
            },
            None => {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let now = snapshot(watch);
                let changed = last.as_ref() != Some(&now);
                last = Some(now);
                changed
            }
        };
        if child.try_wait().ok().flatten().is_some() || STOP_WAITING.swap(false, Ordering::Relaxed) { break; }
        if changed { changed_at = Some(std::time::Instant::now()); }
        else if changed_at.is_some_and(|t| t.elapsed() >= QUIET) { break; }
        if start.elapsed() > WINDOW_LIMIT { break; }
    }
    Ok(())
}

/// A watcher on `dir` and everything under it that sends a message for each change that could alter a file. A
/// failed or overflowed watch counts as a change too, so a fixer rewriting thousands of files isn't missed.
fn watch_changes(dir: &Path) -> Option<(notify::RecommendedWatcher, std::sync::mpsc::Receiver<()>)> {
    use notify::Watcher;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut w = notify::recommended_watcher(move |r: notify::Result<notify::Event>| {
        let counts = match &r {
            Ok(ev) => ev.need_rescan() || crate::watch::counts(&ev.kind, || !ev.paths.is_empty() && ev.paths.iter().all(|p| p.is_dir())),
            Err(_) => true,
        };
        if counts { let _ = tx.send(()); }
    }).ok()?;
    w.watch(dir, notify::RecursiveMode::Recursive).ok()?;
    Some((w, rx))
}

/// Run a downloaded fixer (`file_id`) on one mod the way fixers' readmes say: from inside the mod's folder. Every
/// file is copied first, and the backup keeps the ones that changed (restoring it undoes the run).
/// A fixer that changes nothing from its own folder gets one more try as a copy placed in the mod's folder. One the
/// player hasn't said yes to is refused (`Error::AskFirst`) before anything is copied.
pub fn run_on_mod(shared: &crate::db::Shared, data_dir: &Path, game: &str, file_id: u64, mod_id: &str) -> Result<FixerRun> {
    let fixer = fixer_of(data_dir, game, file_id)?;
    crate::fixes::may_run(game, &fixer.tool, fixer.tool_id, &fixer.source)?;
    if fixer.window {
        // started on this one mod, so it runs even when the mod is excluded from automatic fixes
        let runs = run_on_mods(shared, data_dir, game, file_id, &[mod_id.to_string()], Some(mod_id))?;
        return runs.into_iter().find(|r| r.mod_id == mod_id).ok_or_else(|| Error::Invalid("That mod isn't there any more".into()));
    }
    let mut cleared = clear(data_dir, &fixer)?;
    let r = ready(shared, game, mod_id, &fixer.tool)?;
    let loader = { let root = lock(shared)?.setting("xxmi.root")?; crate::xxmi::loader_version(root.as_deref().filter(|s| !s.is_empty())) };
    let place = UnderMods::of(&r.dir, data_dir);
    let args = arguments(&fixer, &place.dir, loader);
    let mut ran = match launch(&mut cleared, &place.dir, &args, &fixer.tool) {
        Ok(ran) => ran,
        Err(e) => { trim(shared, r.backup, &r.dir, &r.before); return Err(e); }
    };
    let mut after = snapshot(&r.dir);
    let alone = walkdir::WalkDir::new(&fixer.dir).into_iter().flatten().filter(|e| e.file_type().is_file()).count() == 1;
    // a copy run from inside the mod would load the mod's own DLLs, Python modules or scripts, so a mod that ships
    // any of those only gets the normal run
    if after == r.before && args.is_empty() && !ran.window && alone && !r.before.keys().any(|k| runnable(k)) {
        if let Some(name) = cleared.main.file_name() {
            let copy = r.dir.join(name);
            if !copy.exists() {
                let again = cleared.copy_into(&r.dir).and_then(|mut c| launch(&mut c, &r.dir, &[], &fixer.tool));
                remove_soon(&copy);
                if let Ok(x) = again { ran = x; }
                after = snapshot(&r.dir);
            }
        }
    }
    settle(shared, game, r, &after, &fixer, ran.stopped, &ran.output)
}

/// Run a fixer once for several mods. This is for a fixer with a window of its own: it works through the whole Mods
/// folder there, so opening it again for each mod would only show the same window again. Every mod is copied first,
/// the fixer opens once, and each mod gets its own result and its own backup of what changed in it. The window
/// doesn't have to be closed (`launch_window`).
///
/// Mods excluded from automatic fixes are left out, except `by_hand`: the one mod the player started this fix on.
/// Since the window can change any mod in the folder, every other mod's inis are copied too (every file of an excluded
/// one): what the fixer changed in them gets a backup of its own (`other` runs), and an excluded mod's files are put
/// back once the run is done. Refused like `run_on_mod` when the player hasn't said yes to the fixer.
pub fn run_on_mods(shared: &crate::db::Shared, data_dir: &Path, game: &str, file_id: u64, mod_ids: &[String], by_hand: Option<&str>) -> Result<Vec<FixerRun>> {
    let fixer = fixer_of(data_dir, game, file_id)?;
    crate::fixes::may_run(game, &fixer.tool, fixer.tool_id, &fixer.source)?;
    let all = crate::library::list(&*lock(shared)?, game)?;
    let excluded = |id: &str| by_hand != Some(id) && all.iter().any(|m| m.id == id && m.no_auto_fix);
    let wanted: Vec<&String> = mod_ids.iter().filter(|id| !excluded(id)).collect();
    if wanted.is_empty() && !mod_ids.is_empty() {
        return Err(Error::Invalid("Those mods are excluded from automatic fixes".into()));
    }
    let mut cleared = clear(data_dir, &fixer)?;
    let mut readied: Vec<Readied> = Vec::new();
    let mut first_error = None;
    for id in wanted {
        // a mod that is gone (or whose backup failed) doesn't stop the others
        match ready(shared, game, id, &fixer.tool) {
            Ok(r) => readied.push(r),
            Err(e) => { first_error.get_or_insert(e); }
        }
    }
    // none could be readied: say why the first one couldn't
    let Some(first) = readied.first() else {
        return Err(first_error.unwrap_or_else(|| Error::Invalid("None of those mods are there any more".into())));
    };
    let first_dir = first.dir.clone();
    // the window goes through the whole Mods folder: the other mods are copied too
    let guarded = if fixer.window {
        // trims backups an earlier run never finished, once for the whole game
        let _ = crate::backups::list(&*lock(shared)?, Some(game), None);
        let ready_ids: Vec<&str> = readied.iter().map(|r| r.m.id.as_str()).collect();
        guard_others(shared, game, all, &ready_ids, &fixer.tool)
    } else { Vec::new() };
    let started = if fixer.window {
        let watch = crate::games::mods_dir(&*lock(shared)?, game).unwrap_or_else(|_| first_dir.clone());
        launch_window(&mut cleared, &first_dir, &fixer.tool, &watch).map(|()| (false, String::new()))
    } else {
        launch(&mut cleared, &first_dir, &[], &fixer.tool).map(|ran| (ran.stopped, ran.output))
    };
    let (stopped, output) = match started {
        Ok(x) => x,
        Err(e) => {
            for r in readied { trim(shared, r.backup, &r.dir, &r.before); }
            // an excluded mod the fixer reached before it stopped still gets its files back
            for g in guarded { let _ = settle_other(shared, game, g, &fixer.tool); }
            return Err(e);
        }
    };
    let mut out = Vec::new();
    for r in readied {
        let after = snapshot(&r.dir);
        let (mod_id, name) = (r.m.id.clone(), r.m.name.clone());
        match settle(shared, game, r, &after, &fixer, stopped, &output) {
            Ok(run) => out.push(run),
            // one mod whose backup couldn't be finished doesn't hide what the fixer did to the others
            Err(e) if mod_ids.len() > 1 => out.push(FixerRun { mod_id, name, stopped, output: e.to_string(), ..Default::default() }),
            Err(e) => return Err(e),
        }
    }
    for g in guarded {
        let name = g.m.name.clone();
        match settle_other(shared, game, g, &fixer.tool) {
            Ok(Some(run)) => out.push(run),
            Ok(None) => {}
            Err(e) => crate::logs::warn(format!("couldn't finish the copy of {name} after running {}: {e}", fixer.tool)),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_window_fixer_watch_sees_a_file_change_deep_in_the_folder() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("a/b")).unwrap();
        let (_w, rx) = watch_changes(d.path()).unwrap();
        std::fs::write(d.path().join("a/b/merged.ini"), "x").unwrap();
        assert!(rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok());
    }

    #[test]
    fn a_run_is_measured_by_what_changed() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::write(p.join("a.ini"), "hash = 1").unwrap();
        std::fs::write(p.join("t.dds"), "DDS").unwrap();
        let before = snapshot(p);
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(p.join("a.ini"), "hash = 22").unwrap();
        std::fs::write(p.join("t.dds"), "DDS2").unwrap();
        std::fs::write(p.join("DISABLED_a.ini"), "hash = 1").unwrap();
        let (changed, created) = diff(&before, &snapshot(p));
        assert_eq!(changed, vec!["a.ini".to_string(), "t.dds".to_string()]);
        assert_eq!(created, vec!["DISABLED_a.ini".to_string()]);
        assert_eq!(diff(&before, &before), (vec![], vec![]));
    }

    #[cfg(windows)]
    #[test]
    fn a_console_fixer_runs_hidden_in_the_mod_folder() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("fix.bat");
        // asks for the folder, writes in the folder it runs in, then waits for a key
        std::fs::write(&dl, "@echo off\r\nset /p where=Mod folder: \r\necho fixed> fixed.txt\r\necho %where%> where.txt\r\npause\r\n").unwrap();
        let fixer = place(d.path(), "zzz", &req("fix.bat", 1), &dl).unwrap();
        allow(d.path(), "zzz", 1, &question(d.path(), "zzz", 1).unwrap().unwrap().print).unwrap();
        let m = d.path().join("Ellen");
        std::fs::create_dir_all(&m).unwrap();
        let r = launch(&mut clear(d.path(), &fixer).unwrap(), &m, &[], "Fix").unwrap();
        assert!(!r.stopped && !r.window);
        assert_eq!(std::fs::read_to_string(m.join("fixed.txt")).unwrap().trim(), "fixed");
        assert_eq!(std::fs::read_to_string(m.join("where.txt")).unwrap().trim(), m.display().to_string());
    }

    #[test]
    fn release_programs_for_windows() {
        let a = |id, name: &str| Asset { id, name: name.into(), browser_download_url: String::new() };
        let id = |l: &[Asset], cli| windows_asset(l, cli).map(|a| a.id);
        assert_eq!(id(&[a(1, "fixer-linux.zip"), a(2, "fixer.exe")], false), Some(2));
        assert_eq!(id(&[a(1, "src.zip"), a(2, "fixer-windows.zip")], false), Some(2));
        assert_eq!(id(&[a(1, "fixer-macos.zip")], false), None);
        // Wuwa Mod Fixer's release lists its command line first
        let wuwa = [a(1, "update.json"), a(2, "wuwa-mod-cli_v4.0.1.exe"), a(3, "Wuwa_Mod_Fixer_v4.0.1.exe")];
        assert_eq!((id(&wuwa, true), id(&wuwa, false)), (Some(2), Some(3)));
        assert_eq!(id(&wuwa[2..], true), Some(3), "a release without it: the window");
        assert_eq!(link_id("https://github.com/a/b"), link_id("https://github.com/a/b"));
    }

    #[test]
    fn only_wuwa_mod_fixer_gets_arguments() {
        let f = |source: &str, main: &str| FixerFile { source: source.into(), main: main.into(), ..Default::default() };
        let args = |f: &FixerFile, loader| arguments(f, Path::new("D:/Mods/Zani"), loader).iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let cli = f(WUWA, "C:/x/wuwa-mod-cli_v4.0.1.exe");
        assert_eq!(args(&cli, Some([1, 4, 6])), ["--path", "D:/Mods/Zani"]);
        for old in [Some([1, 3, 2]), None] { assert_eq!(args(&cli, old), ["--path", "D:/Mods/Zani", "--no-dhash"]); }
        assert!(args(&f(WUWA, "C:/x/Wuwa_Mod_Fixer_v4.0.1.exe"), Some([1, 4, 6])).is_empty(), "the one with a window");
        assert!(args(&f("", "C:/x/wuwa-mod-cli.exe"), None).is_empty(), "a file of that name from somewhere else");
    }

    #[test]
    fn a_mod_outside_mods_is_reached_through_a_folder_named_mods() {
        let d = tempfile::tempdir().unwrap();
        let ellen = d.path().join("zzz skins").join("Ellen & 100%");
        std::fs::create_dir_all(&ellen).unwrap();
        std::fs::write(ellen.join("mod.ini"), "x").unwrap();
        let at = UnderMods::of(&ellen, d.path());
        assert!(at.dir != ellen && at.dir.ends_with("Mods"));
        std::fs::write(at.dir.join("new.txt"), "from the fixer").unwrap();
        let up = at.dir.parent().unwrap().to_path_buf();
        drop(at);
        assert!(!up.exists(), "the link goes");
        assert_eq!(std::fs::read_to_string(ellen.join("new.txt")).unwrap(), "from the fixer");
        assert!(ellen.join("mod.ini").is_file(), "the mod stays");
        let inside = d.path().join("Mods").join("Ellen");
        std::fs::create_dir_all(&inside).unwrap();
        assert_eq!(UnderMods::of(&inside, d.path()).dir, inside);
    }

    #[test]
    fn console_and_window_programs() {
        let d = tempfile::tempdir().unwrap();
        let mk = |sub: u16| {
            let mut b = vec![0u8; 512];
            b[0] = b'M'; b[1] = b'Z';
            b[0x3c..0x40].copy_from_slice(&128u32.to_le_bytes());
            b[128..132].copy_from_slice(b"PE\0\0");
            b[128 + 24 + 68..128 + 24 + 70].copy_from_slice(&sub.to_le_bytes());
            b
        };
        std::fs::write(d.path().join("gui.exe"), mk(2)).unwrap();
        std::fs::write(d.path().join("cli.exe"), mk(3)).unwrap();
        assert!(is_window_exe(&d.path().join("gui.exe")));
        assert!(!is_window_exe(&d.path().join("cli.exe")));
    }

    fn req(file: &str, id: u64) -> FixerRequest {
        FixerRequest { tool_id: 24821, file_id: id, tool: "7.2 Odette and Vesna Fix".into(), file: file.into(), url: String::new(), md5: None, source: String::new() }
    }

    #[test]
    fn files_a_copied_fixer_could_load_count_as_runnable() {
        for f in ["argparse.py", "json/__init__.py", "Version.DLL", "x.exe.local/a.dll", "python.BAT", "run.ps1", "struct.pyc"] {
            assert!(runnable(f), "{f}");
        }
        for f in ["mod.ini", "body.buf", "diffuse.dds", "readme.txt"] {
            assert!(!runnable(f), "{f}");
        }
    }

    #[test]
    fn only_gamebanana_links() {
        assert!(from_gamebanana("https://gamebanana.com/dl/1879008", 1879008));
        assert!(!from_gamebanana("https://gamebanana.com/dl/1879009", 1879008));
        assert!(!from_gamebanana("https://files.gamebanana.com/tools/x.zip", 1));
        assert!(!from_gamebanana("http://gamebanana.com/dl/1", 1));
        assert!(!from_gamebanana("https://gamebanana.com.evil.test/dl/1", 1));
        assert!(!from_gamebanana("https://example.com/gamebanana.com/dl/1", 1));
    }

    #[test]
    fn a_program_is_kept_as_it_is_and_listed() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("version_72_fix.exe");
        std::fs::write(&dl, b"MZ not really").unwrap();
        let f = place(d.path(), "gi", &req("version_72_fix.exe", 1), &dl).unwrap();
        assert!(f.main.ends_with("version_72_fix.exe"));
        assert!(Path::new(&f.main).is_file());
        assert!(f.dir.contains("7.2 Odette and Vesna Fix"));
        assert_eq!(list(d.path(), "gi").unwrap(), vec![f.clone()]);
        // downloading it again replaces it
        std::fs::write(&dl, b"MZ again").unwrap();
        place(d.path(), "gi", &req("version_72_fix.exe", 1), &dl).unwrap();
        assert_eq!(list(d.path(), "gi").unwrap().len(), 1);
        // deleted by hand: no longer listed
        std::fs::remove_dir_all(&f.dir).unwrap();
        assert!(list(d.path(), "gi").unwrap().is_empty());
    }

    #[test]
    fn a_fixer_can_be_removed() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("fix.exe");
        std::fs::write(&dl, b"MZ not really").unwrap();
        let f = place(d.path(), "gi", &req("fix.exe", 7), &dl).unwrap();
        assert_eq!(f.size, 13);
        assert!(remove(d.path(), "gi", 99).is_err(), "an id that matches nothing is not a delete");
        assert_eq!(list(d.path(), "gi").unwrap().len(), 1);
        remove(d.path(), "gi", 7).unwrap();
        assert!(list(d.path(), "gi").unwrap().is_empty());
        assert!(!Path::new(&f.dir).exists());
        assert!(!Path::new(&f.dir).parent().unwrap().exists(), "the tool's folder goes too");
    }

    #[test]
    fn an_id_rounded_by_javascript_still_matches() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("fix.py");
        std::fs::write(&dl, b"print()").unwrap();
        let big = 0xF123_4567_89AB_CDEFu64;
        let f = place(d.path(), "gi", &req("fix.py", big), &dl).unwrap();
        let rounded = (big as f64) as u64;
        assert_ne!(rounded, big, "the id doesn't survive a JavaScript number");
        assert!(fixer_of(d.path(), "gi", rounded).is_ok());
        remove(d.path(), "gi", rounded).unwrap();
        assert!(list(d.path(), "gi").unwrap().is_empty());
        assert!(!Path::new(&f.dir).exists());
    }

    #[test]
    fn a_newer_version_replaces_the_old_install() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("fixer-v3.2.exe");
        std::fs::write(&dl, b"MZ old").unwrap();
        let old = place(d.path(), "zzz", &req("fixer-v3.2.exe", 1), &dl).unwrap();
        let dl = d.path().join("fixer-v3.3.exe");
        std::fs::write(&dl, b"MZ new").unwrap();
        let new = place(d.path(), "zzz", &req("fixer-v3.3.exe", 2), &dl).unwrap();
        assert!(!Path::new(&old.dir).exists(), "the old version's folder is deleted");
        assert!(Path::new(&new.main).is_file());
        let all = list(d.path(), "zzz").unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].file_id, 2);
    }

    #[test]
    fn an_archive_is_extracted_and_its_program_found() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("fix.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&dl).unwrap());
        let opt = zip::write::SimpleFileOptions::default();
        z.start_file("Fixer/readme.txt", opt).unwrap();
        z.write_all(b"put it in Mods").unwrap();
        z.start_file("Fixer/fix.exe", opt).unwrap();
        z.write_all(b"MZ").unwrap();
        z.start_file("Fixer/src/fix.py", opt).unwrap();
        z.write_all(b"print()").unwrap();
        z.finish().unwrap();
        let f = place(d.path(), "zzz", &req("fix.zip", 2), &dl).unwrap();
        assert!(f.main.replace('\\', "/").ends_with("Fixer/fix.exe"));
        assert!(!dl.exists());
    }

    #[test]
    fn two_programs_point_at_the_folder() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.exe"), b"").unwrap();
        std::fs::write(d.path().join("b.exe"), b"").unwrap();
        assert_eq!(main_of(d.path()), d.path());
        let e = no_start(d.path(), "Fix").to_string();
        assert!(e.contains("more than one program"), "{e}");
    }

    #[test]
    fn a_folder_without_a_program_says_so() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("fix.ps1"), b"").unwrap();
        assert_eq!(main_of(d.path()), d.path());
        let e = no_start(d.path(), "Fix").to_string();
        assert!(e.contains("has no program gachamod can run"), "{e}");
    }

    #[test]
    fn the_window_cant_open_a_file_in_the_fixers_folder() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("fix.exe");
        std::fs::write(&dl, b"MZ not really").unwrap();
        let f = place(d.path(), "gi", &req("fix.exe", 1), &dl).unwrap();
        let mine = d.path().join("notes.txt");
        std::fs::write(&mine, "mine").unwrap();
        assert!(is_fixer_file(d.path(), Path::new(&f.main)));
        assert!(is_fixer_file(d.path(), &Path::new(&f.dir).join("..").join("fix").join("fix.exe")), "a roundabout path is the same file");
        assert!(!is_fixer_file(d.path(), Path::new(&f.dir)), "the folder opens in File Explorer");
        assert!(!is_fixer_file(d.path(), &mine));
    }

    #[test]
    fn only_folders_inside_the_fixers_folder_are_deleted() {
        let d = tempfile::tempdir().unwrap();
        let base = root(d.path(), "gi").unwrap();
        std::fs::create_dir_all(base.join("Tool").join("fix")).unwrap();
        let victim = d.path().join("victim");
        std::fs::create_dir_all(&victim).unwrap();
        std::fs::write(victim.join("keep.txt"), "mine").unwrap();
        assert!(own_folder(&base, &base.join("Tool").join("fix")));
        assert!(!own_folder(&base, &base), "never the fixers folder itself");
        assert!(!own_folder(&base, &base.join("Tool").join("..").join("..").join("..").join("victim")));
        assert!(!own_folder(&base, &victim));
        assert!(!own_folder(&base, &base.join("gone")), "nothing there, nothing to delete");
        // a list that names a folder outside (edited by hand, or broken) deletes nothing
        let entry = FixerFile { file_id: 5, dir: base.join("Tool").join("..").join("..").join("..").join("victim").to_string_lossy().into_owned(), ..Default::default() };
        std::fs::write(base.join(LIST), serde_json::to_string(&vec![entry]).unwrap()).unwrap();
        remove(d.path(), "gi", 5).unwrap();
        assert_eq!(std::fs::read_to_string(victim.join("keep.txt")).unwrap(), "mine");
        assert!(!base.join(format!("{LIST}.gachamod-tmp")).exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_link_out_of_the_fixers_folder_is_not_followed() {
        let d = tempfile::tempdir().unwrap();
        let base = root(d.path(), "gi").unwrap();
        std::fs::create_dir_all(&base).unwrap();
        let outside = d.path().join("outside");
        std::fs::create_dir_all(outside.join("fix")).unwrap();
        std::fs::write(outside.join("fix").join("keep.txt"), "mine").unwrap();
        let link = base.join("Tool");
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&outside).output().unwrap();
        assert!(made.status.success());
        assert!(!own_folder(&base, &link.join("fix")), "a folder reached through a link out isn't ours");
        assert!(own_folder(&base, &link), "the link itself is");
        let entry = FixerFile { file_id: 6, dir: link.join("fix").to_string_lossy().into_owned(), ..Default::default() };
        std::fs::write(base.join(LIST), serde_json::to_string(&vec![entry]).unwrap()).unwrap();
        remove(d.path(), "gi", 6).unwrap();
        assert_eq!(std::fs::read_to_string(outside.join("fix").join("keep.txt")).unwrap(), "mine");
        let _ = std::fs::remove_dir(&link);
    }

    #[test]
    fn a_new_copy_never_takes_another_fixers_folder() {
        let d = tempfile::tempdir().unwrap();
        // "fix.new.exe" lives in a folder named "fix.new", which the unpacking of "fix.exe" used to clear
        let dl = d.path().join("fix.new.exe");
        std::fs::write(&dl, b"MZ one").unwrap();
        let mut a = req("fix.new.exe", 1);
        a.tool_id = 1;
        let first = place(d.path(), "gi", &a, &dl).unwrap();
        let dl = d.path().join("fix.exe");
        std::fs::write(&dl, b"MZ two").unwrap();
        let mut b = req("fix.exe", 2);
        b.tool_id = 2;
        let second = place(d.path(), "gi", &b, &dl).unwrap();
        assert!(Path::new(&first.main).is_file() && Path::new(&second.main).is_file());
        assert_eq!(list(d.path(), "gi").unwrap().len(), 2);
        // placing again swaps the copy in and leaves nothing beside it
        std::fs::write(&dl, b"MZ three").unwrap();
        place(d.path(), "gi", &b, &dl).unwrap();
        assert_eq!(std::fs::read(&second.main).unwrap(), b"MZ three");
        let base = root(d.path(), "gi").unwrap();
        let left: Vec<String> = std::fs::read_dir(&base).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with('.')).collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn only_the_end_of_a_fixers_output_is_read() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("out.log");
        std::fs::write(&p, format!("{}the end", "x".repeat(100_000))).unwrap();
        let end = read_end(&p, 64);
        assert_eq!(end.len(), 64);
        assert!(end.ends_with("the end"));
        assert_eq!(read_end(&d.path().join("none.log"), 64), "");
    }

    #[test]
    fn a_whole_folder_fixer_is_backed_up_and_excluded_mods_put_back() {
        use std::sync::{Arc, Mutex};
        let d = tempfile::tempdir().unwrap();
        let mods = d.path().join("Mods");
        for (m, ini) in [("Ellen", "hash = 1"), ("Mine", "hash = 2"), ("Calm", "hash = 3")] {
            std::fs::create_dir_all(mods.join(m)).unwrap();
            std::fs::write(mods.join(m).join("mod.ini"), format!("[TextureOverrideA]\n{ini}\n")).unwrap();
            std::fs::write(mods.join(m).join("body.buf"), "BUF").unwrap();
        }
        let db = crate::db::Db::open(&d.path().join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = Arc::new(Mutex::new(db));
        let all = crate::library::scan(&shared, "zzz").unwrap();
        let id = |name: &str| all.iter().find(|m| m.folder == name).unwrap().id.clone();
        let patch = crate::library::MetaPatch { no_auto_fix: Some(true), ..Default::default() };
        crate::library::update_meta(&shared.lock().unwrap(), "zzz", &id("Mine"), &patch).unwrap();
        let all = crate::library::list(&shared.lock().unwrap(), "zzz").unwrap();
        assert!(all.iter().any(|m| m.folder == "Mine" && m.no_auto_fix));

        let guarded = guard_others(&shared, "zzz", all, &[], "Fix");
        assert_eq!(guarded.len(), 3);
        // the fixer goes through every folder: an ini and a buffer in two mods, and a new file in the excluded one
        std::fs::write(mods.join("Ellen/mod.ini"), "[TextureOverrideA]\nhash = 11\n").unwrap();
        std::fs::write(mods.join("Ellen/body.buf"), "BUF2").unwrap();
        std::fs::write(mods.join("Mine/mod.ini"), "[TextureOverrideA]\nhash = 22\n").unwrap();
        std::fs::write(mods.join("Mine/body.buf"), "BUF2").unwrap();
        std::fs::write(mods.join("Mine/new.ini"), "x").unwrap();
        let runs: Vec<FixerRun> = guarded.into_iter().filter_map(|g| settle_other(&shared, "zzz", g, "Fix").unwrap()).collect();
        assert_eq!(runs.len(), 2, "the mod the fixer left alone has no result");

        let ellen = runs.iter().find(|r| r.name == "Ellen").unwrap();
        assert!(ellen.other && !ellen.put_back);
        assert_eq!((ellen.changed, ellen.unsaved), (2, 1), "only the ini had a copy");
        let b = ellen.backup.clone().unwrap();
        assert_eq!(b.files, vec!["mod.ini".to_string()]);
        crate::backups::restore(&shared.lock().unwrap(), &b.id).unwrap();
        assert_eq!(std::fs::read_to_string(mods.join("Ellen/mod.ini")).unwrap(), "[TextureOverrideA]\nhash = 1\n");

        let mine = runs.iter().find(|r| r.name == "Mine").unwrap();
        assert!(mine.put_back && mine.backup.is_none() && mine.unsaved == 0);
        assert_eq!(std::fs::read_to_string(mods.join("Mine/mod.ini")).unwrap(), "[TextureOverrideA]\nhash = 2\n");
        assert_eq!(std::fs::read_to_string(mods.join("Mine/body.buf")).unwrap(), "BUF");
        assert!(!mods.join("Mine/new.ini").exists());
        // its page lists the run as undone, with Redo
        let listed = crate::backups::list(&shared.lock().unwrap(), Some("zzz"), Some(&id("Mine"))).unwrap();
        assert!(listed.iter().any(|b| b.fix && b.undone));
    }

    #[test]
    fn a_game_id_is_one_folder() {
        let d = tempfile::tempdir().unwrap();
        assert!(list(d.path(), "../x").is_err());
        assert!(list(d.path(), "").is_err());
        assert!(list(d.path(), "zzz").unwrap().is_empty());
    }
}
