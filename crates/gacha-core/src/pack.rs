//! `.gmod` files: mods, how they are set up and profiles, in one file to share or to move to another PC. A zip
//! with `gachamod.json` (Manifest) at the root. Owner: MODTOOLS area (docs/spec.md, ".gmod").
//!
//! Format 2 is mostly a link list. A mod from GameBanana is stored as its link plus how it was set up (its folder,
//! on or off, picked options, key edits, name, tags and notes), so a file with a whole library is a few KB and the
//! other PC downloads the mods itself (`resolve` picks the files, the queue installs them, and install.rs puts the
//! settings back through `InstallMeta::setups`). A mod with no link can carry its files under `mods/<n>/`, and an
//! export can put every mod's files in for a full copy. One file can hold several games, each with its profiles.
//! Format 1 files (one game, always with files) still open.

pub mod code;
pub mod folders;
mod resolve;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trip;

pub use resolve::resolve;

use crate::db::{Db, Shared};
use crate::error::{Error, IoAt, Result};
use crate::ini::{self, VarValue};
use crate::install::{InstallMeta, ModSetup};
use crate::keys::KeyChange;
use crate::library;
use crate::model::{ModEntry, ModSource, Profile, Sidecar, SIDECAR_FILE};
use crate::profiles::{self, ProfileSnapshot, SnapshotMod, SnapshotVar};
use crate::queue::QueueRequest;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Shared packs save as .gmod. Files from before the rename end in .gachamod and still open.
pub const EXTENSION: &str = "gmod";
pub const OLD_EXTENSION: &str = "gachamod";
pub const MANIFEST: &str = "gachamod.json";
pub const FORMAT: u32 = 2;
/// Where the pictures of a file's linked mods wait for their downloads, in the data folder.
pub(crate) const OWN_PICTURES: &str = "cache/packs/own";
/// Mods with no link whose files add up to this much or less go in by default (a file that still fits in a chat
/// message on most apps).
pub const SMALL_FILES: u64 = 20 * 1024 * 1024;
/// A picture of the player's (a profile's banner or icon, a mod's own preview) bigger than this stays out of the file.
const BANNER_MAX: u64 = 2 * 1024 * 1024;

fn is_false(b: &bool) -> bool { !*b }
fn yes() -> bool { true }

/// `gachamod.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Manifest {
    pub format: u32,
    pub app_version: String,
    pub created_at: i64,
    /// "mods" (a selection), "profile" (one profile and its mods), "game" (a game's mods and profiles) or "all"
    /// (every game's).
    pub kind: String,
    pub title: String,
    /// Format 2: each game with its mods and profiles.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub games: Vec<GamePart>,
    /// Format 1 (one game). Read into `games`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub game: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<PackedMod>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<PackedProfile>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GamePart {
    pub game: String,
    pub mods: Vec<PackedMod>,
    pub profiles: Vec<PackedProfile>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackedMod {
    /// The folder inside the pack with the mod's files ("mods/0"), or empty when only its link is stored.
    pub dir: String,
    /// Where it lived under Mods, without the DISABLED prefix ("Ellen Joe/Coca Cola").
    pub rel_path: String,
    /// On where it came from. A file that doesn't say means on.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Its id (profiles in the file point to it), name, character, link, tags, notes and which archive folder it was.
    pub sidecar: Sidecar,
    pub vars: Vec<VarValue>,
    /// Key edits to make again on a downloaded copy. Empty when the files are inside: they carry their edits.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyChange>,
    /// gachamod made its keys work only while the character is on screen.
    #[serde(skip_serializing_if = "is_false")]
    pub on_screen: bool,
    /// Its .ini files, to find it in an archive that holds several mods.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inis: Vec<String>,
    /// Its parts, on or off, for a downloaded copy. Empty when the files are inside: their folders say it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<library::ModPart>,
    /// The player's own picture for a mod that goes as a link ("media/own-0.jpg").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// The mod folder's size on the PC it came from.
    pub size: u64,
    pub files: u32,
}

impl PackedMod {
    fn name(&self) -> String {
        if self.sidecar.name.trim().is_empty() { self.rel_path.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("Mod").to_string() } else { self.sidecar.name.clone() }
    }
    fn inside(&self) -> bool { !self.dir.trim().is_empty() }
    /// Its GameBanana link, when it has one.
    fn link(&self) -> Option<&ModSource> { self.sidecar.source.as_ref().filter(|s| s.mod_id > 0) }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackedProfile {
    pub name: String,
    /// "icon:<name>", "char:<name>", or "img:" and a path inside the pack ("img:media/icon-0.png").
    pub icon: Option<String>,
    pub color: Option<String>,
    /// A path inside the pack ("media/banner-0.jpg") or a remote URL.
    pub banner: Option<String>,
    pub description: Option<String>,
    /// Its in-game hotkey. Only in a file with a whole library: a friend didn't ask for a profile's keys.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    /// It was the game's profile in use when the file was made.
    pub active: bool,
    /// Its mods by their id in the file, on or off. Empty in format 1 files: every mod of the file, as packed.
    pub mods: Vec<SnapshotMod>,
    pub vars: Vec<SnapshotVar>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExportRequest {
    pub game: String,
    /// Mods to pack (scope "mods").
    pub mod_ids: Vec<String>,
    /// The profile to pack (scope "profile").
    pub profile_id: Option<i64>,
    /// "mods", "profile", "game" (every mod and profile of `game`) or "all" (every game). Empty: "profile" when
    /// `profile_id` is set, else "mods".
    pub scope: String,
    /// What goes in: "links" (links and settings only), "unlinked" (links, plus the files of mods that have no link)
    /// or "files" (every mod's files). Empty means "files", as format 1 did.
    /// "zip" and "folder" make no .gmod file but one for anybody (folders.rs).
    pub files: String,
    /// The manager a .zip or folder is for, an id of data/folders. Empty: any of them, or none.
    pub to: String,
    /// Picked options and key edits.
    pub include_vars: bool,
    /// Which of the mods go in: "on", "off" or empty for all of them.
    pub only: String,
    /// Leave the profiles out (scopes "game" and "all").
    pub skip_profiles: bool,
    /// Leave out the player's own notes, tags and favourite marks.
    pub skip_notes: bool,
    /// Mods to leave out, by id.
    pub leave: Vec<String>,
    pub title: Option<String>,
    /// Full path of the file to write (the UI asks with a save dialog).
    pub dest: String,
}

impl ExportRequest {
    fn scope(&self) -> &str {
        match self.scope.as_str() {
            "" if self.profile_id.is_some() => "profile",
            "" => "mods",
            s => s,
        }
    }
    fn files(&self) -> &str { if self.files.is_empty() { "files" } else { self.files.as_str() } }
}

/// A mod an export could take, for the list in the export window.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanMod {
    pub id: String,
    pub game: String,
    pub name: String,
    pub character: Option<String>,
    pub size: u64,
    pub enabled: bool,
    pub nsfw: bool,
    pub preview: Option<String>,
    /// Its GameBanana mod, None when it has no link.
    pub gb_mod_id: Option<u64>,
}

/// What an export would hold, for the export window.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPlan {
    /// A title to start with: the profile's name, the one mod's name, "<game> mods" ...
    pub title: String,
    pub games: Vec<String>,
    pub mods: u32,
    /// Mods with a GameBanana link, and those without one.
    pub linked: u32,
    pub unlinked: u32,
    pub unlinked_size: u64,
    pub total_size: u64,
    pub profiles: u32,
    /// Mods on and off, and profiles, before `only` and `skip_profiles` leave any out, so the window offers only
    /// choices that change something.
    pub all_on: u32,
    pub all_off: u32,
    pub all_profiles: u32,
    /// Mods with a note, tags or a favourite mark of the player's.
    pub noted: u32,
    /// The mods to choose from: those `only` lets through, also the ones `leave` takes out.
    pub list: Vec<PlanMod>,
    /// The "files" choice the window starts on.
    pub suggested: String,
    /// Names of mods without a link (up to 30), so the window can say which.
    pub unlinked_names: Vec<String>,
    /// One "Name by Author: https://gamebanana.com/mods/1" line per linked mod, for "Copy links".
    pub links: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub size: u64,
    pub mods: u32,
    /// Mods stored as links, and with their files.
    pub links: u32,
    pub inside: u32,
    pub profiles: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackPreviewMod {
    /// Its place in the file across all games (ImportOptions::only).
    pub index: u32,
    pub game: String,
    pub name: String,
    pub character: Option<String>,
    pub rel_path: String,
    /// What its files in there unpack to. 0 for a download: the file only knows how big the sender's folder was, and GameBanana how much
    /// there is to download.
    pub size: u64,
    pub enabled: bool,
    /// The id of the same mod already in the library (same id, or same GameBanana mod), if any.
    pub existing: Option<String>,
    pub preview: Option<String>,
    /// "inside" (its files are in the file), "download" (from GameBanana) or "missing" (only its name is).
    pub how: String,
    pub gb_mod_id: Option<u64>,
    /// The file of that page it was.
    pub file_id: Option<u64>,
    /// Its GameBanana page.
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewProfile {
    pub game: String,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub description: Option<String>,
    pub active: bool,
    /// How many mods it turns on.
    pub mods: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewGame {
    pub game: String,
    pub name: String,
    /// Set up here, so its mods can come in.
    pub ready: bool,
    /// Why not, when it isn't.
    pub note: Option<String>,
    pub mods: u32,
    pub profiles: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackPreview {
    pub path: String,
    pub manifest_ok: bool,
    pub format: u32,
    /// The first game that is set up (or the first game).
    pub game: String,
    pub kind: String,
    pub title: String,
    pub created_at: i64,
    pub mods: Vec<PackPreviewMod>,
    /// The first profile (the one a "profile" file is about).
    pub profile: Option<PreviewProfile>,
    pub profiles: Vec<PreviewProfile>,
    pub games: Vec<PreviewGame>,
    /// Bytes of mod files inside the file.
    pub total_size: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportOptions {
    /// Indexes of `PackPreview.mods` to bring in (empty means all).
    pub only: Vec<u32>,
    /// "skip", "replace" or "keep_both" for mods already in the library.
    pub on_existing: String,
    pub into: Destination,
    /// And switch to that profile (of the file's: the one that was in use when it was made). Without it nothing that is
    /// on here changes, unless `into` is the profile in use.
    pub switch: bool,
}

/// Where a file's mods go.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Destination {
    /// "file" (its own profiles, made new), "new" (one new profile called `name`), "profile" (`id`, one that is here) or
    /// "none" (no profile: turned off).
    pub kind: String,
    pub id: Option<i64>,
    pub name: String,
}

/// What an import into a profile that is here turns off in it (`goes_off`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoesOff {
    /// The mods, by name.
    pub mods: Vec<String>,
    /// Some of them only if a mod that still has to download changes the same parts, which nobody can tell yet.
    pub up_to: bool,
}

/// What `undo` needs to take an import back, one per game.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackUndo {
    pub game: String,
    pub at: i64,
    /// The mods it brought, by id, the ones that were still to download too.
    pub mods: Vec<String>,
    /// Mods whose copy it replaced, and the options the ones here had.
    pub replaced: Vec<String>,
    pub vars: HashMap<String, Vec<VarValue>>,
    /// The picked profile as it was.
    pub profile: Option<ProfileSnapshot>,
    /// Profiles it made.
    pub made: Vec<i64>,
    /// The profile that was in use, when it switched to another.
    pub was: Option<i64>,
    /// A new PC's empty profile that made room.
    pub starter: Option<ProfileSnapshot>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub added: Vec<String>,
    pub replaced: Vec<String>,
    pub skipped: u32,
    /// The profile switched to.
    pub profile_id: Option<i64>,
    /// Every profile made.
    #[serde(default)]
    pub profiles: Vec<i64>,
    /// Mods put in the download queue.
    #[serde(default)]
    pub queued: u32,
    /// Mods the file only names (no link, no files).
    #[serde(default)]
    pub missing: Vec<String>,
    pub notes: Vec<String>,
    /// The player stopped it. The mods in `added` and `replaced` are in, whole.
    #[serde(default)]
    pub stopped: bool,
    /// New mods that were on where they came from. They came in off, and the window offers to turn them on.
    #[serde(default)]
    pub on: Vec<String>,
    /// The profile the mods went into, when it isn't in use: the picked one, or the file's that was in use there.
    #[serde(default)]
    pub offer: Option<i64>,
    /// Mods of the picked profile that went off in it, by name.
    #[serde(default)]
    pub turned_off: Vec<String>,
    #[serde(default)]
    pub undo: Vec<PackUndo>,
    /// Downloads for the queue. The app resolves and queues them; they never reach the UI.
    #[serde(skip)]
    pub downloads: Vec<QueueRequest>,
}

// ── helpers ──

#[track_caller]
fn lock(db: &Shared) -> crate::db::Guard<'_> { db.lock().unwrap_or_else(|e| e.into_inner()) }

/// The player pressed Cancel while a file is written or read. Tests run side by side, so there each thread has its own.
#[cfg(not(test))]
fn stop_flag<T>(f: impl FnOnce(&AtomicBool) -> T) -> T { static STOP: AtomicBool = AtomicBool::new(false); f(&STOP) }
#[cfg(test)]
fn stop_flag<T>(f: impl FnOnce(&AtomicBool) -> T) -> T { thread_local! { static STOP: AtomicBool = const { AtomicBool::new(false) }; } STOP.with(f) }
/// Stop the export or import running now. An export leaves no file, an import the mods that are in already.
pub fn stop() { stop_flag(|s| s.store(true, Ordering::SeqCst)); }
fn stopped() -> bool { stop_flag(|s| s.load(Ordering::SeqCst)) }
/// A new export or import: what was cancelled before is done with.
fn go() { stop_flag(|s| s.store(false, Ordering::SeqCst)); }

/// The app's data folder: where the database file lives (a temp folder for an in-memory database).
pub(crate) fn data_dir_of(db: &Db) -> PathBuf {
    db.conn.path().filter(|p| !p.is_empty()).and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
        // a database in memory is a test's. Each run has a folder of its own: in a shared one the backups of every run
        // before it are read again and again
        .unwrap_or_else(|| std::env::temp_dir().join(format!("gachamod-test-data-{}", std::process::id())))
}

/// Calls the progress callback at most every 100 ms (and always at the end). `one`: the bytes of the mod worked on, done
/// and in all, which move the job's bar through its share.
struct Throttle<'a> { cb: &'a dyn Fn(u64, u64), done: u64, total: u64, last: Option<Instant>, one: (u64, u64) }

impl<'a> Throttle<'a> {
    fn new(cb: &'a dyn Fn(u64, u64), total: u64) -> Self { Throttle { cb, done: 0, total, last: None, one: (0, 0) } }
    fn add(&mut self, n: u64) {
        self.done += n;
        self.one.0 += n;
        crate::progress::step(self.one.0 as usize, self.one.1 as usize);
        // in tests every time: a fast PC is through their small mods within 100 ms, and nothing could be stopped halfway
        if cfg!(test) || self.last.is_none_or(|t| t.elapsed() >= Duration::from_millis(100)) {
            self.last = Some(Instant::now());
            (self.cb)(self.done.min(self.total), self.total);
        }
    }
    fn finish(&mut self) { (self.cb)(self.total, self.total); }
}

/// Copy a stream, reporting progress as it goes.
fn copy_with(from: &mut dyn Read, to: &mut dyn Write, t: &mut Throttle) -> io::Result<u64> {
    let mut buf = vec![0u8; 256 * 1024];
    let mut n = 0u64;
    loop {
        if stopped() { return Err(io::Error::other("stopped")); }
        let r = match from.read(&mut buf) {
            Ok(0) => return Ok(n),
            Ok(r) => r,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        to.write_all(&buf[..r])?;
        n += r as u64;
        t.add(r as u64);
    }
}

/// Files never worth packing.
fn junk(name: &str, is_dir: bool) -> bool {
    let l = name.to_ascii_lowercase();
    if is_dir { return l == "shadercache" || l == ".git"; }
    l == "desktop.ini" || l == "thumbs.db" || l.ends_with(".bak") || l.starts_with(SIDECAR_FILE) || l == crate::paks::code::SHIPPED
}

/// Already compressed: stored as is, since deflating them again only costs time.
fn stored(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".gif", ".zip", ".7z", ".rar", ".mp4"].iter().any(|e| l.ends_with(e))
}

/// Every file of a mod folder to pack: (absolute path, path inside the mod with forward slashes, size). Shaders
/// gachamod compiled ahead stay out: whoever gets the mod has their own made.
fn mod_files(dir: &Path) -> Vec<(PathBuf, String, u64)> {
    let mut out: Vec<(PathBuf, String, u64)> = walkdir::WalkDir::new(dir).follow_links(false).into_iter()
        .filter_entry(|e| e.depth() == 0 || !junk(&e.file_name().to_string_lossy(), e.file_type().is_dir()))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && !crate::shaders::is_copy(e.path()))
        .filter_map(|e| {
            let rel = e.path().strip_prefix(dir).ok()?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            Some((e.path().to_path_buf(), rel, size))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// "Ellen Joe/DISABLED Coca Cola" -> "Ellen Joe/Coca Cola".
fn clean_rel(rel: &str) -> String {
    rel.replace('\\', "/").split('/').filter(|s| !s.is_empty()).map(library::display_folder).collect::<Vec<_>>().join("/")
}

/// A name Windows accepts as a folder name.
fn safe_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    let t = crate::platform::fit_name(cleaned.trim()).trim_end_matches(['.', ' ']).to_string();
    if t.is_empty() || t == "." || t == ".." { "Mod".into() } else { t }
}

/// A local file behind a profile banner (a plain path or an asset URL), when there is one.
fn local_banner(banner: &str) -> Option<PathBuf> {
    let b = banner.trim();
    let path = if let Some(rest) = b.strip_prefix("asset://localhost/").or_else(|| b.strip_prefix("http://asset.localhost/")).or_else(|| b.strip_prefix("https://asset.localhost/")) {
        percent_decode(rest)
    } else if b.starts_with("http://") || b.starts_with("https://") || b.starts_with("data:") {
        return None;
    } else { b.to_string() };
    let p = PathBuf::from(path);
    p.is_file().then_some(p)
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) { out.push((h * 16 + l) as u8); i += 3; continue; }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn ext_of(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn is_image(name: &str) -> bool { matches!(ext_of(name).as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") }

fn is_web(url: &str) -> bool { url.starts_with("https://") || url.starts_with("http://") }

/// A picture on GameBanana's image host, the only web picture a pack may name: any other host would learn who
/// opened the file and when.
fn gb_image(url: &str) -> bool { url.starts_with("https://images.gamebanana.com/") }

fn game_name(game: &str) -> String { crate::games::def(game).map(|g| g.name.to_string()).unwrap_or_else(|| game.to_string()) }

fn linked(m: &ModEntry) -> bool { m.source.as_ref().is_some_and(|s| s.mod_id > 0) }

// ── what to export ──

/// One game's share of an export, read from the database.
struct Picked { game: String, mods: Vec<ModEntry>, vars: HashMap<String, Vec<VarValue>>, profiles: Vec<(Profile, ProfileSnapshot)> }

/// The mods and profiles an export takes, per game. Values and profile rows are read here (with the database);
/// files are read later without it.
fn pick(db: &Db, req: &ExportRequest, with_vars: bool) -> Result<(String, Vec<Picked>)> {
    let scope = req.scope();
    let vars_of = |game: &str, mods: &[ModEntry]| -> HashMap<String, Vec<VarValue>> {
        if !with_vars { return HashMap::new(); }
        let importer = crate::games::importer_dir(db, game).ok();
        crate::progress::each(mods).map(|m| {
            let mut v = library::saved_vars(db, game, &m.id).unwrap_or_default();
            if v.is_empty() && m.loaded() {
                if let Some(imp) = &importer { v = ini::user_vars(imp, &m.rel_path).unwrap_or_default(); }
            }
            (m.id.clone(), v)
        }).filter(|(_, v)| !v.is_empty()).collect()
    };
    // a profile's rows for the exported mods; the one in use holds what is on and the values right now
    let profile_rows = |p: &Profile, mods: &[ModEntry], vars: &HashMap<String, Vec<VarValue>>| -> Result<ProfileSnapshot> {
        let ids: HashSet<&str> = mods.iter().map(|m| m.id.as_str()).collect();
        let mut snap = profiles::snapshot(db, p.id)?;
        if p.active {
            snap.mods = mods.iter().map(|m| SnapshotMod { mod_id: m.id.clone(), enabled: m.enabled }).collect();
            snap.vars = vars.iter().flat_map(|(id, vs)| vs.iter().map(move |v| SnapshotVar { mod_id: id.clone(), ini: v.ini.clone(), var: v.var.clone(), value: v.value.clone() })).collect();
        } else {
            snap.mods.retain(|m| ids.contains(m.mod_id.as_str()));
            if with_vars { snap.vars.retain(|v| ids.contains(v.mod_id.as_str())); } else { snap.vars.clear(); }
        }
        snap.vars.sort_by(|a, b| (&a.mod_id, &a.ini, &a.var).cmp(&(&b.mod_id, &b.ini, &b.var)));
        Ok(snap)
    };
    let whole_game = |game: &str| -> Result<Picked> {
        let mods = library::list(db, game)?;
        let vars = vars_of(game, &mods);
        let mut out = Vec::new();
        for p in profiles::list(db, game)? {
            let snap = profile_rows(&p, &mods, &vars)?;
            out.push((p, snap));
        }
        Ok(Picked { game: game.to_string(), mods, vars, profiles: out })
    };
    let parts = match scope {
        "mods" => {
            let mods = req.mod_ids.iter().map(|id| library::get(db, &req.game, id)).collect::<Result<Vec<_>>>()?;
            let vars = vars_of(&req.game, &mods);
            vec![Picked { game: req.game.clone(), mods, vars, profiles: Vec::new() }]
        }
        "profile" => {
            let pid = req.profile_id.ok_or_else(|| Error::Invalid("Pick a profile to export".into()))?;
            let p = profiles::get(db, pid)?;
            let ids = if req.mod_ids.is_empty() { profiles::members(db, pid)? } else { req.mod_ids.clone() };
            let mods = ids.iter().filter_map(|id| library::get(db, &p.game, id).ok()).collect::<Vec<_>>();
            let vars = vars_of(&p.game, &mods);
            let mut snap = profile_rows(&p, &mods, &vars)?;
            // a profile file turns on exactly its mods
            snap.mods = mods.iter().map(|m| SnapshotMod { mod_id: m.id.clone(), enabled: true }).collect();
            vec![Picked { game: p.game.clone(), mods, vars, profiles: vec![(p, snap)] }]
        }
        "game" => vec![whole_game(&req.game)?],
        "all" => {
            let mut v = Vec::new();
            for g in crate::progress::each(crate::games::GAMES.iter()) {
                if crate::games::paths(db, g.id).ok().and_then(|p| p.mods_dir).is_none() { continue; }
                let part = whole_game(g.id)?;
                if !part.mods.is_empty() { v.push(part); }
            }
            v
        }
        other => return Err(Error::Invalid(format!("\"{other}\" isn't something gachamod can export"))),
    };
    Ok((scope.to_string(), parts))
}

/// What the export window counts before `only` and `skip_profiles` leave things out: mods on, mods off, profiles.
type Counts = (u32, u32, u32);

/// Keep only these mods, in the profiles too.
fn keep_mods(p: &mut Picked, keep: impl Fn(&ModEntry) -> bool) {
    p.mods.retain(keep);
    let ids: HashSet<String> = p.mods.iter().map(|m| m.id.clone()).collect();
    p.vars.retain(|id, _| ids.contains(id));
    for (_, snap) in &mut p.profiles {
        snap.mods.retain(|m| ids.contains(&m.mod_id));
        snap.vars.retain(|v| ids.contains(&v.mod_id));
    }
}

/// Take out the mods the player left out by hand, after `narrow`.
fn leave_out(req: &ExportRequest, parts: &mut Vec<Picked>) {
    if req.leave.is_empty() { return; }
    for p in parts.iter_mut() { keep_mods(p, |m| !req.leave.contains(&m.id)); }
    if parts.len() > 1 { parts.retain(|p| !p.mods.is_empty()); }
}

/// Leave out the mods and profiles the request doesn't want. A profile file keeps its mods: they are on in it.
fn narrow(req: &ExportRequest, scope: &str, parts: Vec<Picked>) -> (Vec<Picked>, Counts) {
    let mut counts = (0, 0, 0);
    for p in &parts {
        let on = p.mods.iter().filter(|m| m.enabled).count() as u32;
        counts.0 += on;
        counts.1 += p.mods.len() as u32 - on;
        counts.2 += p.profiles.len() as u32;
    }
    if scope == "profile" { return (parts, counts); }
    let keep = |m: &ModEntry| match req.only.as_str() { "on" => m.enabled, "off" => !m.enabled, _ => true };
    let multi = scope == "all";
    let mut out = Vec::new();
    for mut p in parts {
        if !req.only.is_empty() { keep_mods(&mut p, keep); }
        if req.skip_profiles { p.profiles.clear(); }
        if multi && p.mods.is_empty() { continue; }
        out.push(p);
    }
    (out, counts)
}

fn default_title(scope: &str, parts: &[Picked]) -> String {
    let first = parts.first();
    let short = first.and_then(|p| crate::games::def(&p.game)).map(|g| g.short).unwrap_or("Game");
    match scope {
        "profile" => first.and_then(|p| p.profiles.first()).map(|(p, _)| p.name.clone()).unwrap_or_else(|| "Profile".into()),
        "all" => "All my mods".into(),
        "game" if parts.iter().any(|p| !p.profiles.is_empty()) => format!("{short} mods and profiles"),
        "game" => format!("{short} mods"),
        _ => match first.map(|p| p.mods.as_slice()) {
            Some([one]) => one.name.clone(),
            _ => format!("{short} mods"),
        },
    }
}

/// What an export would hold and how big the choices make it.
pub fn plan(db: &Db, req: &ExportRequest) -> Result<ExportPlan> {
    let (scope, parts) = pick(db, req, false)?;
    let (mut parts, (all_on, all_off, all_profiles)) = narrow(req, &scope, parts);
    let list = parts.iter().flat_map(|p| &p.mods).map(|m| PlanMod {
        id: m.id.clone(), game: m.game.clone(), name: m.name.clone(), character: m.character.clone(), size: m.size_bytes, enabled: m.enabled, nsfw: m.nsfw,
        preview: m.thumb.clone().or_else(|| m.preview.clone()), gb_mod_id: m.source.as_ref().map(|s| s.mod_id).filter(|&i| i > 0),
    }).collect();
    leave_out(req, &mut parts);
    let mut p = ExportPlan { title: default_title(&scope, &parts), all_on, all_off, all_profiles, list, ..Default::default() };
    let mut links = Vec::new();
    for part in &parts {
        p.games.push(part.game.clone());
        p.profiles += part.profiles.len() as u32;
        for m in &part.mods {
            p.mods += 1;
            if m.favorite || !m.tags.is_empty() || m.notes.as_deref().is_some_and(|n| !n.trim().is_empty()) { p.noted += 1; }
            p.total_size += m.size_bytes;
            if linked(m) {
                p.linked += 1;
                let url = m.source.as_ref().map(|s| if s.url.is_empty() { format!("https://gamebanana.com/mods/{}", s.mod_id) } else { s.url.clone() }).unwrap_or_default();
                let by = m.source.as_ref().and_then(|s| s.submitter.as_deref()).filter(|b| !b.trim().is_empty()).map(|b| format!(" by {b}")).unwrap_or_default();
                links.push(format!("{}{by}: {url}", m.name));
            } else {
                p.unlinked += 1;
                p.unlinked_size += m.size_bytes;
                if p.unlinked_names.len() < 30 { p.unlinked_names.push(m.name.clone()); }
            }
        }
    }
    p.links = links.join("\n");
    p.suggested = if p.linked == 0 || p.unlinked_size <= SMALL_FILES { "unlinked".into() } else { "links".into() };
    Ok(p)
}

// ── export ──

fn sidecar_of(m: &ModEntry) -> Sidecar {
    let mut s = library::read_sidecar(Path::new(&m.path)).unwrap_or_else(|| library::from_row(m));
    if s.id.is_empty() { s.id = m.id.clone(); }
    if s.name.is_empty() { s.name = m.name.clone(); }
    if s.format == 0 { s.format = 1; }
    // a character guessed from the folder isn't in the sidecar, and the other PC may use other folders
    if s.character.as_deref().is_none_or(|c| c.trim().is_empty()) { s.character = m.character.clone(); }
    s
}

/// Put a picture of the player's in the pack, and say under which name. None when it is gone or too big.
fn into_media(media: &mut Vec<(PathBuf, String)>, kind: &str, file: &Path) -> Option<String> {
    if !is_image(&file.to_string_lossy()) || !fs::metadata(file).is_ok_and(|m| m.is_file() && m.len() <= BANNER_MAX) { return None; }
    let name = format!("media/{kind}-{}.{}", media.len(), ext_of(&file.to_string_lossy()));
    media.push((file.to_path_buf(), name.clone()));
    Some(name)
}

/// A mod's files to put in the pack.
struct Embed { dir: String, files: Vec<(PathBuf, String, u64)> }

pub fn export(db: &Shared, req: &ExportRequest, progress: &dyn Fn(u64, u64)) -> Result<ExportResult> {
    let dest = PathBuf::from(req.dest.trim());
    if req.dest.trim().is_empty() { return Err(Error::Invalid("Pick where to save the file".into())); }
    let mode = req.files();
    if matches!(mode, "zip" | "folder") { return folders::export(db, req, progress); }
    if !matches!(mode, "links" | "unlinked" | "files") { return Err(Error::Invalid(format!("\"{mode}\" isn't a way gachamod can save mods"))); }
    go();
    let cancelled = |e: Error| if stopped() { Error::Cancelled } else { e };
    let Contents { manifest, embeds, media, res, read } = collect(db, req, mode)?;
    let (path, size) = crate::progress::part(read, 1.0, || write_pack(&dest, &manifest, &embeds, &media, progress)).map_err(cancelled)?;
    Ok(ExportResult { path, size, ..res })
}

/// What goes into a file or a share code: the list, the files to put beside it, and the counts. `read`: how much of the
/// progress bar the reading took.
struct Contents { manifest: Manifest, embeds: Vec<Embed>, media: Vec<(PathBuf, String)>, res: ExportResult, read: f64 }

fn collect(db: &Shared, req: &ExportRequest, mode: &str) -> Result<Contents> {
    // the rows, holding the database only for that
    let (scope, parts) = crate::progress::aside(0.0, 0.1, || pick(&lock(db), req, req.include_vars))?;
    let (mut parts, _) = narrow(req, &scope, parts);
    leave_out(req, &mut parts);
    let thumbs = data_dir_of(&lock(db)).join("cache").join("thumbs");
    if parts.iter().all(|p| p.mods.is_empty() && p.profiles.is_empty()) {
        return Err(Error::Invalid("There are no mods to export. Pick at least one".into()));
    }
    let title = req.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| default_title(&scope, &parts));
    let mut manifest = Manifest { format: FORMAT, app_version: crate::APP_VERSION.into(), created_at: crate::db::now(), kind: scope.clone(), title, ..Default::default() };
    let mut embeds: Vec<Embed> = Vec::new();
    let mut media: Vec<(PathBuf, String)> = Vec::new();
    let mut n = 0usize;
    let mut res = ExportResult::default();
    // reading the mods is all there is to a file of links, and a small part of one with their files
    let read = if mode == "links" { 1.0 } else { 0.2 };
    let (all, mut done) = (parts.iter().map(|p| p.mods.len()).sum(), 0);
    crate::progress::aside(0.1, read, || -> Result<()> { for part in parts {
        let mut gp = GamePart { game: part.game.clone(), ..Default::default() };
        for m in &part.mods {
            crate::progress::step(done, all);
            done += 1;
            if stopped() { return Err(Error::Cancelled); }
            let dir = PathBuf::from(&m.path);
            if !dir.is_dir() { return Err(Error::Invalid(format!("{}'s folder isn't there any more. Rescan, then try again", m.name))); }
            let mut sidecar = sidecar_of(m);
            if req.skip_notes { (sidecar.notes, sidecar.tags, sidecar.favorite) = (None, Vec::new(), false); }
            let inside = match mode { "files" => true, "unlinked" => !linked(m), _ => false };
            let mut pm = PackedMod {
                // a profile file's mods come in on, whatever they are here right now
                rel_path: clean_rel(&m.rel_path), enabled: m.enabled || scope == "profile", vars: part.vars.get(&m.id).cloned().unwrap_or_default(),
                size: m.size_bytes, files: m.file_count, ..Default::default()
            };
            if inside {
                let files = mod_files(&dir);
                pm.dir = format!("mods/{n}");
                pm.size = files.iter().map(|f| f.2).sum();
                pm.files = files.len() as u32;
                embeds.push(Embed { dir: pm.dir.clone(), files });
                n += 1;
                res.inside += 1;
            } else {
                // only the link: what the other PC needs to set up a fresh download like this one
                if req.include_vars { (pm.keys, pm.on_screen) = crate::keys::shared_changes(&dir); }
                pm.inis = crate::install::ini_set(&dir);
                pm.parts = library::parts_in(&dir);
                if sidecar.preview.as_deref().is_some_and(|p| !is_web(p)) { sidecar.preview = None; }
                // the player's own picture, small: a file of links stays small enough for a chat
                if let Some(own) = sidecar.custom_preview.take().filter(|p| library::preview_ext(p).is_some()).and_then(|p| crate::archive::safe_relative(&p)).map(|p| dir.join(p)) {
                    let own = crate::previews::thumb_now(&thumbs, &own.to_string_lossy()).unwrap_or(own);
                    pm.picture = into_media(&mut media, "own", &own).unwrap_or_default();
                }
                sidecar.preview_backups.clear();
                if linked(m) { res.links += 1; }
            }
            pm.sidecar = sidecar;
            gp.mods.push(pm);
        }
        for (p, snap) in part.profiles {
            let mut pp = PackedProfile {
                name: p.name.clone(), icon: p.icon.clone(), color: p.color.clone(), banner: p.banner.clone(), description: p.description.clone(),
                hotkey: p.hotkey.clone().filter(|_| scope != "profile"), active: p.active, mods: snap.mods, vars: snap.vars,
            };
            if let Some(local) = p.banner.as_deref().and_then(local_banner) { pp.banner = into_media(&mut media, "banner", &local); }
            if let Some(face) = p.icon.as_deref().and_then(|i| i.strip_prefix("img:")) {
                pp.icon = into_media(&mut media, "icon", Path::new(face)).map(|n| format!("img:{n}"));
            }
            res.profiles += 1;
            gp.profiles.push(pp);
        }
        res.mods += gp.mods.len() as u32;
        manifest.games.push(gp);
    } Ok(()) })?;
    Ok(Contents { manifest, embeds, media, res, read })
}

fn zip_error(e: zip::result::ZipError) -> Error { Error::Archive(format!("Couldn't write the file ({e})")) }

/// How a file goes into a zip.
fn packed(name: &str, size: u64) -> zip::write::SimpleFileOptions {
    let o = zip::write::SimpleFileOptions::default().large_file(size >= 0xF000_0000);
    if stored(name) { o.compression_method(zip::CompressionMethod::Stored) } else { o.compression_method(zip::CompressionMethod::Deflated).compression_level(Some(6)) }
}

/// Write a mod's file into a pack. The lines that let a mod switch in game stay here: on another PC it would never show with them.
fn send(abs: &Path, name: &str, size: u64, to: &mut dyn Write, t: &mut Throttle) -> Result<()> {
    if name.to_ascii_lowercase().contains(".ini") && size < 64 * 1024 * 1024 {
        if let Some(ini) = crate::live::plain(&fs::read(abs).at(abs)?) { to.write_all(&ini).at(abs)?; t.add(size); return Ok(()); }
    }
    copy_with(&mut File::open(abs).at(abs)?, to, t).at(abs)?;
    Ok(())
}

/// Write the zip: the manifest first, then each packed mod's files under its folder with its sidecar, then the
/// media. Goes to "<dest>.part" and is renamed when complete. Returns the path and size.
fn write_pack(dest: &Path, manifest: &Manifest, embeds: &[Embed], media: &[(PathBuf, String)], progress: &dyn Fn(u64, u64)) -> Result<(String, u64)> {
    let sidecars: HashMap<&str, &Sidecar> = manifest.games.iter().flat_map(|g| &g.mods).filter(|m| m.inside()).map(|m| (m.dir.as_str(), &m.sidecar)).collect();
    let total: u64 = embeds.iter().flat_map(|e| &e.files).map(|f| f.2).sum::<u64>() + media.iter().filter_map(|m| fs::metadata(&m.0).ok()).map(|m| m.len()).sum::<u64>();
    if let Some(parent) = dest.parent() { if !parent.as_os_str().is_empty() { fs::create_dir_all(parent)?; } }
    crate::platform::ensure_room(dest, total)?;
    // a file of the user's that happens to be called "<dest>.part" is never written over
    let (part, file) = new_part(dest)?;
    let result = (|| -> Result<()> {
        let mut z = zip::ZipWriter::new(BufWriter::with_capacity(1 << 20, file));
        z.start_file(MANIFEST, packed(MANIFEST, 0)).map_err(zip_error)?;
        z.write_all(serde_json::to_string_pretty(manifest)?.as_bytes())?;
        let mut t = Throttle::new(progress, total);
        for e in crate::progress::each(embeds) {
            t.one = (0, e.files.iter().map(|f| f.2).sum());
            if let Some(sc) = sidecars.get(e.dir.as_str()) {
                z.start_file(format!("{}/{SIDECAR_FILE}", e.dir), packed(SIDECAR_FILE, 0)).map_err(zip_error)?;
                z.write_all(serde_json::to_string_pretty(sc)?.as_bytes())?;
            }
            for (abs, rel, size) in &e.files {
                z.start_file(format!("{}/{rel}", e.dir), packed(rel, *size)).map_err(zip_error)?;
                send(abs, rel, *size, &mut z, &mut t)?;
            }
        }
        for (abs, name) in media {
            z.start_file(name.as_str(), packed(name, 0)).map_err(zip_error)?;
            copy_with(&mut File::open(abs)?, &mut z, &mut t)?;
        }
        let mut w = z.finish().map_err(zip_error)?;
        w.flush()?;
        drop(w);
        t.finish();
        Ok(())
    })();
    let placed = result.and_then(|_| ini::rename_retry(&part, dest));
    if placed.is_err() { let _ = fs::remove_file(&part); }
    crate::leftovers::untrack(&part);
    placed?;
    let size = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    Ok((dest.to_string_lossy().into_owned(), size))
}

/// A new, empty "<dest>.part" (or "<dest>.<id>.part" when that name is taken), opened for writing.
fn new_part(dest: &Path) -> Result<(PathBuf, File)> {
    for k in 0..4 {
        let mut part = dest.as_os_str().to_owned();
        if k > 0 { part.push(format!(".{}", &library::new_id()[..8])); }
        part.push(".part");
        let part = PathBuf::from(part);
        match fs::OpenOptions::new().write(true).create_new(true).open(&part) {
            Ok(f) => { crate::leftovers::track(&part); return Ok((part, f)); }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(Error::Conflict("Couldn't make a file to write into. Try again".into()))
}

// ── reading packs ──

fn open_zip(path: &Path) -> Result<zip::ZipArchive<File>> {
    let f = File::open(path).map_err(|e| if e.kind() == io::ErrorKind::NotFound { Error::Invalid("That file isn't there any more".into()) } else { e.into() })?;
    zip::ZipArchive::new(f).map_err(|_| {
        // the list of what is in a zip sits at its end: a file that starts like one was cut off on its way
        let cut = File::open(path).is_ok_and(|mut f| { let mut b = [0u8; 2]; f.read_exact(&mut b).is_ok() && &b == b"PK" });
        Error::Archive(if cut { "This .gmod file isn't complete. Download it again, or ask for it again" } else { "This isn't a .gmod file" }.into())
    })
}

/// Read and check `gachamod.json`. Format 1's one game comes back as `games[0]`.
fn read_manifest(z: &mut zip::ZipArchive<File>) -> Result<Manifest> {
    let mut text = String::new();
    {
        let mut f = z.by_name(MANIFEST).map_err(|_| Error::Archive("This isn't a .gmod file: it has no gachamod.json inside".into()))?;
        // the size in the zip is the sender's word: the read stops one byte past the limit whatever it says
        const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
        let too_big = || Error::Archive("This .gmod file's list of mods is too large to read".into());
        if f.size() > MAX_MANIFEST { return Err(too_big()); }
        (&mut f).take(MAX_MANIFEST + 1).read_to_string(&mut text).map_err(|_| Error::Archive("This .gmod file is damaged. Ask for it again".into()))?;
        if text.len() as u64 > MAX_MANIFEST { return Err(too_big()); }
    }
    let mut m: Manifest = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| Error::Archive("This .gmod file's list of mods is damaged".into()))?;
    if m.format == 0 { return Err(Error::Archive("This .gmod file's list of mods is damaged".into())); }
    if m.format > FORMAT {
        return Err(Error::Invalid(format!("This file was made by a newer gachamod (pack format {}). Update gachamod, then open it again", m.format)));
    }
    if m.games.is_empty() && !m.game.is_empty() {
        let profiles = m.profile.take().map(|p| vec![PackedProfile { active: true, ..p }]).unwrap_or_default();
        m.games.push(GamePart { game: std::mem::take(&mut m.game), mods: std::mem::take(&mut m.mods), profiles });
    }
    if m.games.is_empty() { return Err(Error::Archive("This .gmod file has nothing in it".into())); }
    // a GameBanana mod's link is rebuilt from its id, so "Open on GameBanana" opens the page it names
    for s in m.games.iter_mut().flat_map(|g| g.mods.iter_mut()).filter_map(|pm| pm.sidecar.source.as_mut()).filter(|s| s.mod_id > 0) {
        s.url = gb_page(s.mod_id);
    }
    Ok(m)
}

fn gb_page(mod_id: u64) -> String { format!("https://gamebanana.com/mods/{mod_id}") }

/// The game must be known and have a Mods folder.
fn check_game(db: &Db, game: &str) -> Result<()> {
    if crate::games::def(game).is_none() {
        return Err(Error::Invalid(format!("This .gmod file is for a game this version of gachamod doesn't know (\"{game}\"). Update gachamod, then open it again")));
    }
    if crate::games::paths(db, game)?.mods_dir.is_none() {
        return Err(Error::NotSetUp(format!("This .gmod file is for {}, which isn't set up yet. Set it up in Settings, then open the file again", game_name(game))));
    }
    Ok(())
}

fn mods_or_empty(db: &Db, game: &str) -> Vec<ModEntry> { library::list(db, game).unwrap_or_default() }

/// The library mod each packed mod is a copy of: the same id, else the same file of the same GameBanana mod, else the
/// same GameBanana mod (unless both sides know which archive folder they are and those differ). Each library mod
/// matches one packed mod at most, and the surest matches are made first: of a page's two mods, the one that is here
/// is never taken for the other.
fn find_existing<'a>(mods: &[PackedMod], library: &'a [ModEntry]) -> Vec<Option<&'a ModEntry>> {
    let mut out: Vec<Option<&ModEntry>> = vec![None; mods.len()];
    let mut used: HashSet<&str> = HashSet::new();
    let by_id: HashMap<&str, &ModEntry> = library.iter().map(|m| (m.id.as_str(), m)).collect();
    for (pm, hit) in mods.iter().zip(&mut out) {
        if let Some(m) = by_id.get(pm.sidecar.id.as_str()).copied().filter(|m| used.insert(&m.id)) { *hit = Some(m); }
    }
    for same_file in [true, false] {
        for (pm, hit) in mods.iter().zip(&mut out).filter(|(_, h)| h.is_none()) {
            let Some(src) = pm.link() else { continue };
            *hit = library.iter().filter(|m| !used.contains(m.id.as_str()))
                .filter(|m| m.source.as_ref().is_some_and(|s| s.mod_id == src.mod_id && s.site == src.site && (!same_file || s.file_id.is_some() && s.file_id == src.file_id)))
                .find(|m| match (pm.sidecar.variant.as_deref(), library::read_sidecar(Path::new(&m.path)).and_then(|s| s.variant)) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                });
            if let Some(m) = hit { used.insert(&m.id); }
        }
    }
    out
}

/// The zip's folder prefix for a packed mod ("mods/0/"), checked to stay inside the pack.
fn dir_prefix(pm: &PackedMod) -> Option<String> {
    if !pm.inside() { return None; }
    let p = crate::archive::safe_relative(&pm.dir)?;
    let s = p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
    (!s.is_empty()).then(|| format!("{s}/"))
}

/// The entry to show as a packed mod's preview, or a remote URL.
enum PreviewSrc { Entry(usize, String), Url(String) }

/// The files right inside each folder of the pack, by folder ("mods/0/"), so finding a mod's preview doesn't walk
/// every entry once per mod.
type Folders<'a> = HashMap<&'a str, Vec<&'a (usize, String)>>;

fn folders(names: &[(usize, String)]) -> Folders<'_> {
    let mut out: Folders = HashMap::new();
    for e in names {
        if let Some(k) = e.1.rfind('/').filter(|&k| k + 1 < e.1.len()) { out.entry(&e.1[..=k]).or_default().push(e); }
    }
    out
}

/// What the files under each folder of the pack say they unpack to ("mods/0/" -> bytes), nested folders included.
fn folder_sizes<'a>(z: &mut zip::ZipArchive<File>, names: &'a [(usize, String)]) -> HashMap<&'a str, u64> {
    let mut out: HashMap<&str, u64> = HashMap::new();
    for (i, n) in crate::progress::each(names) {
        let Ok(size) = z.by_index_raw(*i).map(|f| f.size()) else { continue };
        for (k, _) in n.match_indices('/') {
            let s = out.entry(&n[..=k]).or_default();
            *s = s.saturating_add(size);
        }
    }
    out
}

fn find_preview(pm: &PackedMod, folders: &Folders) -> Option<PreviewSrc> {
    if let Some(k) = pm.picture.rfind('/').filter(|_| pm.picture.starts_with("media/")) {
        if let Some((i, n)) = folders.get(&pm.picture[..=k]).and_then(|v| v.iter().find(|e| e.1 == pm.picture)) { return Some(PreviewSrc::Entry(*i, n.clone())); }
    }
    if let Some(p) = pm.sidecar.preview.as_deref() { if gb_image(p) { return Some(PreviewSrc::Url(p.to_string())); } }
    let prefix = dir_prefix(pm)?;
    let root: &[&(usize, String)] = folders.get(prefix.as_str()).map(|v| v.as_slice()).unwrap_or(&[]);
    let file = |(_, n): &&(usize, String)| n[prefix.len()..].to_string();
    let pick = root.iter().find(|e| { let f = file(e).to_ascii_lowercase(); f.starts_with("preview.") && is_image(&f) })
        .or_else(|| pm.sidecar.preview.as_deref().and_then(|p| root.iter().find(|e| file(e).eq_ignore_ascii_case(p))))
        .or_else(|| root.iter().find(|e| is_image(&file(e))));
    pick.map(|(i, n)| PreviewSrc::Entry(*i, n.clone()))
}

fn entry_names(z: &mut zip::ZipArchive<File>) -> Vec<(usize, String)> {
    crate::progress::each(0..z.len()).filter_map(|i| z.by_index_raw(i).ok().filter(|f| f.is_file()).map(|f| (i, f.name().replace('\\', "/")))).collect()
}

/// A short id for a pack file (its path, size and time), for its preview cache folder.
fn pack_key(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let meta = fs::metadata(path).ok();
    let mut h = Sha256::new();
    h.update(path.to_string_lossy().as_bytes());
    h.update(meta.as_ref().map(|m| m.len()).unwrap_or(0).to_le_bytes());
    let t = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    h.update(t.to_le_bytes());
    hex::encode(&h.finalize()[..8])
}

/// The most a pack's previews may take on disk when it is opened. Mods past it show without a picture.
const PREVIEW_BUDGET: u64 = 256 * 1024 * 1024;

fn preview_of(z: &mut zip::ZipArchive<File>, pm: &PackedMod, folders: &Folders, cache: &Path, budget: &mut u64) -> Option<String> {
    match find_preview(pm, folders)? {
        PreviewSrc::Url(u) => Some(u),
        PreviewSrc::Entry(i, name) => {
            if !is_image(&name) { return None; }
            // named after the entry, so mods that share a folder share one picture
            let out = cache.join(format!("e{i}.{}", ext_of(&name)));
            if !out.is_file() {
                let f = z.by_index(i).ok()?;
                if f.size() > *budget { return None; }
                let max = PICTURE_MAX.min(*budget);
                *budget -= save_capped(f, &out, max).ok()?;
            }
            Some(out.to_string_lossy().into_owned())
        }
    }
}

/// The biggest picture taken out of a pack (a mod's preview, a profile's banner).
const PICTURE_MAX: u64 = 32 * 1024 * 1024;

/// Save a zip entry to `out`, whole or not at all: it goes to a temporary file first, and one bigger than `max` (by
/// what the zip says or what comes out) is dropped. Returns the bytes written.
fn save_capped(mut f: zip::read::ZipFile<'_, File>, out: &Path, max: u64) -> Result<u64> {
    if f.size() > max { return Err(Error::Archive("The picture is too big".into())); }
    if let Some(dir) = out.parent() { fs::create_dir_all(dir)?; }
    let tmp = out.with_file_name(format!(".{}.{}.part", out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), &library::new_id()[..8]));
    let done = (|| -> Result<u64> {
        let mut w = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let n = io::copy(&mut (&mut f).take(max + 1), &mut w)?;
        if n > max { return Err(Error::Archive("The picture is too big".into())); }
        drop(w);
        ini::rename_retry(&tmp, out)?;
        Ok(n)
    })();
    if done.is_err() { let _ = fs::remove_file(&tmp); }
    done
}

/// How many mods a profile in the file turns on.
fn profile_count(pp: &PackedProfile, part: &GamePart) -> u32 {
    if pp.mods.is_empty() { part.mods.iter().filter(|m| m.enabled).count() as u32 } else { pp.mods.iter().filter(|m| m.enabled).count() as u32 }
}

pub fn inspect(db: &Db, path: &Path) -> Result<PackPreview> {
    let mut z = open_zip(path)?;
    let manifest = read_manifest(&mut z)?;
    let names = crate::progress::aside(0.0, 0.2, || entry_names(&mut z));
    let folders = folders(&names);
    let sizes = crate::progress::aside(0.2, 0.4, || folder_sizes(&mut z, &names));
    let mut budget = PREVIEW_BUDGET;
    let cache = data_dir_of(db).join("cache").join("packs").join(pack_key(path));
    let mut out = PackPreview {
        path: path.to_string_lossy().into_owned(), manifest_ok: true, format: manifest.format, kind: manifest.kind.clone(),
        title: manifest.title.clone(), created_at: manifest.created_at, ..Default::default()
    };
    let mut first_error = None;
    let mut n = 0usize;
    // the mods, whose pictures come out of the file
    let all = manifest.games.iter().map(|g| g.mods.len()).sum();
    crate::progress::part(0.4, 1.0, || for part in &manifest.games {
        let ready = check_game(db, &part.game);
        let library = if ready.is_ok() { mods_or_empty(db, &part.game) } else { Vec::new() };
        let here = find_existing(&part.mods, &library);
        out.games.push(PreviewGame {
            game: part.game.clone(), name: game_name(&part.game), ready: ready.is_ok(), note: ready.as_ref().err().map(|e| e.parts().map_or_else(|| e.to_string(), |(brief, _)| brief)),
            mods: part.mods.len() as u32, profiles: part.profiles.len() as u32,
        });
        if let Err(e) = ready { if first_error.is_none() { first_error = Some(e); } }
        for (pm, existing) in part.mods.iter().zip(here) {
            crate::progress::count(n, all);
            let how = if pm.inside() { "inside" } else if pm.link().is_some() { "download" } else { "missing" };
            // a mod in the file shows what its files unpack to, not the size the manifest gives
            let size = if pm.inside() { dir_prefix(pm).and_then(|p| sizes.get(p.as_str()).copied()).unwrap_or(0) } else { 0 };
            out.total_size = out.total_size.saturating_add(size);
            out.mods.push(PackPreviewMod {
                index: n as u32, game: part.game.clone(), name: pm.name(), character: pm.sidecar.character.clone(), rel_path: pm.rel_path.clone(),
                size, enabled: pm.enabled, existing: existing.map(|m| m.id.clone()),
                preview: preview_of(&mut z, pm, &folders, &cache, &mut budget), how: how.into(),
                gb_mod_id: pm.link().map(|s| s.mod_id), file_id: pm.link().and_then(|s| s.file_id), url: pm.link().map(|s| if s.url.is_empty() { format!("https://gamebanana.com/mods/{}", s.mod_id) } else { s.url.clone() }),
            });
            n += 1;
        }
        for pp in &part.profiles {
            out.profiles.push(PreviewProfile {
                game: part.game.clone(), name: pp.name.clone(), icon: pp.icon.clone(), color: pp.color.clone(), description: pp.description.clone(),
                active: pp.active, mods: profile_count(pp, part),
            });
        }
        crate::progress::count(n, all);
    });
    // nothing in the file can come in here: say why, as for a one-game file
    if !out.games.iter().any(|g| g.ready) {
        if let Some(e) = first_error { return Err(e); }
    }
    out.game = out.games.iter().find(|g| g.ready).or(out.games.first()).map(|g| g.game.clone()).unwrap_or_default();
    out.profile = out.profiles.first().cloned();
    Ok(out)
}

// ── import ──

/// Move a folder to a free `to`: never over or into anything there, and across drives the original goes only once
/// the copy is checked (install::move_dir).
pub(crate) fn move_dir(from: &Path, to: &Path) -> Result<()> { crate::install::move_dir(from, to) }

/// `parent/name`, or `parent/name (2)` and so on when that name (on or off) is taken.
fn free_name(parent: &Path, name: &str) -> String {
    let taken = |n: &str| parent.join(n).exists() || parent.join(format!("{}{n}", crate::model::DISABLED_PREFIX)).exists();
    if !taken(name) { return name.to_string(); }
    (2..1000).map(|i| format!("{name} ({i})")).find(|n| !taken(n)).unwrap_or_else(|| format!("{name} ({})", library::new_id()))
}

struct Ctx<'a> { db: &'a Shared, game: &'a str, mods_dir: PathBuf, data_dir: PathBuf, staging: PathBuf }

enum Outcome { Added(String), Replaced(String), Skipped }

/// Place one packed mod whose files are in the pack, turned off: only a profile the player switches to, or the player,
/// turns it on, so the one in use never gets somebody else's mods. Errors are about this mod only.
#[allow(clippy::too_many_arguments)]
fn import_one(ctx: &Ctx, z: &mut zip::ZipArchive<File>, names: &[(usize, String)], n: usize, pm: &PackedMod, existing: Option<&ModEntry>,
    mode: &str, notes: &mut Vec<String>, t: &mut Throttle) -> Result<Outcome> {
    if existing.is_some() && !matches!(mode, "replace" | "keep_both") { return Ok(Outcome::Skipped); }
    let prefix = dir_prefix(pm).ok_or_else(|| Error::Archive("the mod's folder points outside the .gmod file".into()))?;
    let display = pm.name();

    // 1. extract to staging, never more files or bytes than the pack says it holds and the drive has room for
    let stage = ctx.staging.join(n.to_string());
    let mine: Vec<&(usize, String)> = names.iter().filter(|(_, nm)| nm.starts_with(&prefix)).collect();
    let claimed = mine.iter().filter_map(|(i, _)| z.by_index_raw(*i).ok().map(|f| f.size())).fold(0u64, u64::saturating_add);
    if mine.len() > crate::archive::MAX_FILES || claimed > crate::archive::MAX_BYTES { return Err(Error::Archive(crate::archive::TOO_BIG.into())); }
    crate::platform::ensure_room(&ctx.staging, claimed)?;
    t.one = (0, claimed);
    fs::create_dir_all(&stage)?;
    let damaged = || Error::Archive("the .gmod file is damaged. Ask for it again".into());
    let mut refused: Vec<String> = Vec::new();
    crate::progress::part(0.0, 0.5, || -> Result<()> { for (i, name) in mine {
        let rest = &name[prefix.len()..];
        let Some(rel) = crate::archive::safe_relative(rest) else { refused.push(rest.to_string()); continue };
        if crate::archive::safe_relative(name).is_none() { refused.push(rest.to_string()); continue; }
        // .url, .lnk, .scf and .library-ms files can make Windows contact a network share when the folder opens
        if crate::archive::shell_link(&rel) { continue; }
        let target = stage.join(&rel);
        if let Some(p) = target.parent() { fs::create_dir_all(p)?; }
        let mut f = z.by_index(*i).map_err(|_| damaged())?;
        let claim = f.size();
        let mut out = File::create(&target)?;
        let got = copy_with(&mut (&mut f).take(claim.saturating_add(1)), &mut out, t)
            // what isn't Windows' word about the drive is the unpacking's about the file
            .map_err(|e| if e.raw_os_error().is_none() { damaged() } else { e.into() })?;
        if got > claim { return Err(damaged()); }
    } Ok(()) })?;
    if !refused.is_empty() {
        notes.push(format!("Left out {} from {display}, which pointed outside the mod folder", crate::ini::oxford(&refused, 8)));
    }
    // files from an older gachamod still have the lines that let the mod switch in game on the PC they came from
    for (abs, _) in ini::mod_inis_off_too(&stage) {
        if let Some(plain) = crate::live::plain(&fs::read(&abs)?) { fs::write(&abs, plain)?; }
    }

    let unreal = crate::games::def(ctx.game).is_some_and(|g| g.paks());
    if unreal { crate::paks::code::shape(&stage, &display)?; }

    // 2. its sidecar
    let mut sidecar = pm.sidecar.clone();
    // the player's profiles know the copy it replaces by its id
    if let (Some(old), "replace") = (existing, mode) { sidecar.id = old.id.clone(); }
    if sidecar.id.trim().is_empty() || (existing.is_some() && mode == "keep_both") { sidecar.id = library::new_id(); }
    if sidecar.name.trim().is_empty() { sidecar.name = display.clone(); }
    if sidecar.preview.as_deref().is_some_and(|p| is_web(p) && !gb_image(p)) { sidecar.preview = None; }
    if sidecar.installed_at == 0 { sidecar.installed_at = crate::db::now(); }
    library::write_sidecar(&stage, &sidecar)?;

    // 3. where it goes
    let rel = crate::archive::safe_relative(&clean_rel(&pm.rel_path)).map(|p| p.components().map(|c| safe_name(&c.as_os_str().to_string_lossy())).collect::<Vec<_>>())
        .filter(|v| !v.is_empty()).unwrap_or_else(|| vec![safe_name(&display)]);
    let (base, groups) = rel.split_last().map(|(b, g)| (b.clone(), g.to_vec())).unwrap_or_else(|| (safe_name(&display), Vec::new()));
    let mut parent = ctx.mods_dir.clone();
    for g in &groups { parent.push(g); }

    // 4. when replacing, the new copy goes in beside the old one first (off, under a name of its own), and the old
    // copy goes to the trash only once the new one is on the same drive
    fs::create_dir_all(&parent)?;
    let mut replaced = false;
    let mut beside = None;
    if let (Some(old), "replace") = (existing, mode) {
        let next = parent.join(format!("{}gachamod import {}", crate::model::DISABLED_PREFIX, &library::new_id()[..8]));
        crate::progress::part(0.5, 0.9, || move_dir(&stage, &next))?;
        let removed = { let db = lock(ctx.db); crate::progress::aside(0.9, 0.9, || library::remove(&db, &ctx.data_dir, ctx.game, std::slice::from_ref(&old.id), "replaced")) };
        if let Err(e) = removed {
            // the old copy stays as it was; the new one leaves Mods again
            if move_dir(&next, &stage).is_err() { notes.push(format!("The new copy of {display} is in the folder \"{}\"", next.display())); }
            return Err(e);
        }
        replaced = true;
        beside = Some(next);
    }

    // 5. move it in, under a name the game's loader can still open every file with
    let from = beside.as_deref().unwrap_or(&stage);
    let free = free_name(&parent, &crate::install::fitting(&parent, &base, from));
    let target = parent.join(format!("{}{free}", crate::model::DISABLED_PREFIX));
    let target = match crate::progress::part(0.5, 0.9, || move_dir(from, &target)) {
        Ok(()) => target,
        // the new copy is already in the Mods folder: it stays where it is rather than being lost
        Err(_) if beside.is_some() => {
            let next = beside.clone().unwrap_or_default();
            let name = next.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            notes.push(format!("Windows didn't let gachamod rename the new copy of {display}, so it is in the folder \"{name}\""));
            next
        }
        Err(e) => return Err(e),
    };

    // 6. register it
    let id = {
        let db = lock(ctx.db);
        match library::add_folder(&db, ctx.game, &target, Some(sidecar.clone())) {
            Ok(m) => { if unreal { crate::paks::code::brought(&db, std::slice::from_ref(&m))?; } m.id }
            // the next scan picks it up through its sidecar
            Err(Error::Todo(_)) => sidecar.id.clone(),
            Err(e) => { notes.push(format!("{display} is in the Mods folder but couldn't be added to the list ({e}). Rescan to see it")); sidecar.id.clone() }
        }
    };

    // 7. its saved option values, which the game gets when it goes on
    if !pm.vars.is_empty() {
        let db = lock(ctx.db);
        if let Err(e) = library::stash_vars(&db, ctx.game, &id, &pm.vars) { notes.push(format!("Couldn't keep {display}'s options: {e}")); }
    }
    Ok(if replaced { Outcome::Replaced(id) } else { Outcome::Added(id) })
}

/// The download for a linked mod, carrying how to set it up.
fn link_request(game: &str, pm: &PackedMod, setup: ModSetup, replaces: Option<String>) -> Option<QueueRequest> {
    let src = pm.link()?.clone();
    let file_id = src.file_id.unwrap_or(0);
    let sc = &pm.sidecar;
    Some(QueueRequest {
        game: game.to_string(), gb_mod_id: src.mod_id, file_id,
        url: if file_id > 0 { format!("https://gamebanana.com/dl/{file_id}") } else { String::new() },
        file_name: src.file_name.clone().unwrap_or_default(), size: 0, md5: None,
        meta: InstallMeta {
            name: Some(pm.name()), character: sc.character.clone(), category: None, source: Some(src), version: sc.version.clone(), nsfw: sc.nsfw,
            preview_url: sc.preview.clone().filter(|p| gb_image(p)), replaces, setups: vec![setup], ..Default::default()
        },
        ..Default::default()
    })
}

/// Downloads of the same file become one request with a setup per mod (an archive with several mods).
fn add_request(list: &mut Vec<QueueRequest>, req: QueueRequest) {
    let same = list.iter_mut().find(|r| r.game == req.game && r.gb_mod_id == req.gb_mod_id && r.file_id == req.file_id);
    match same {
        Some(r) => {
            r.meta.setups.extend(req.meta.setups);
            if r.meta.replaces.is_none() { r.meta.replaces = req.meta.replaces; }
        }
        None => list.push(req),
    }
}

pub fn import(db: &Shared, path: &Path, opts: &ImportOptions, progress: &dyn Fn(u64, u64)) -> Result<ImportResult> {
    go();
    let mut z = open_zip(path)?;
    let manifest = read_manifest(&mut z)?;
    // a profile deleted while the window was open: said before anything comes in
    if opts.into.kind == "profile" { profiles::get(&lock(db), opts.into.id.unwrap_or(0))?; }
    let data_dir = data_dir_of(&lock(db));
    let root = crate::install::staging_root(&data_dir);
    let staging = root.join(format!("pack-{}", library::new_id()));
    // one job moves mods into Mods at a time (installs wait for this import, and it for them)
    let _one = crate::install::PLACING.lock().unwrap_or_else(|e| e.into_inner());
    let _busy = crate::progress::hold();
    let _holds: Vec<_> = manifest.games.iter().map(|g| crate::watch::hold(&g.game)).collect();
    let r = import_all(db, &mut z, &manifest, opts, &data_dir, &staging, progress);
    let _ = crate::install::remove_scratch(&root, &staging);
    r
}

fn import_all(db: &Shared, z: &mut zip::ZipArchive<File>, manifest: &Manifest, opts: &ImportOptions, data_dir: &Path, staging: &Path, progress: &dyn Fn(u64, u64)) -> Result<ImportResult> {
    let names = crate::progress::aside(0.0, 0.05, || entry_names(z));
    let count: usize = manifest.games.iter().map(|g| g.mods.len()).sum();
    let chosen: HashSet<usize> = if opts.only.is_empty() { (0..count).collect() } else { opts.only.iter().map(|&i| i as usize).filter(|&i| i < count).collect() };
    let all_mods: Vec<&PackedMod> = manifest.games.iter().flat_map(|g| &g.mods).collect();
    let sizes = crate::progress::aside(0.05, 0.1, || folder_sizes(z, &names));
    let total: u64 = chosen.iter().filter_map(|&i| dir_prefix(all_mods[i])).filter_map(|p| sizes.get(p.as_str()).copied()).fold(0u64, u64::saturating_add);
    let mode = if opts.on_existing.is_empty() { "skip" } else { opts.on_existing.as_str() };
    // the whole pack against the limits, before anything comes out: mods may share or overlap their files, so each
    // mod passing them alone isn't enough. When copies already here are skipped, `total` counts them too, so free
    // space is left to each mod's own check
    if total > crate::archive::MAX_BYTES { return Err(Error::Archive("This .gmod file unpacks to more than 128 GB, too much to import".into())); }
    if mode != "skip" { crate::platform::ensure_room(staging.ancestors().find(|p| p.exists()).unwrap_or(staging), total)?; }
    let mut t = Throttle::new(progress, total);
    let mut res = ImportResult::default();
    let (mut base, mut before) = (0usize, 0);
    crate::progress::part(0.1, 1.0, || -> Result<()> { for part in &manifest.games {
        let here: Vec<usize> = (0..part.mods.len()).filter(|k| chosen.contains(&(base + k))).collect();
        let ready = check_game(&lock(db), &part.game);
        if let Err(e) = ready {
            if !here.is_empty() || (opts.into.kind == "file" && !part.profiles.is_empty()) { res.notes.push(format!("Left out {}: {e}", game_name(&part.game))); }
            base += part.mods.len();
            before += here.len();
            crate::progress::count(before, chosen.len());
            continue;
        }
        crate::progress::share(before, here.len(), chosen.len(), || -> Result<()> {
            let (mods_dir, library_mods, starter, picked, in_use) = {
                let d = lock(db);
                let mods = mods_or_empty(&d, &part.game);
                let starter = if mods.is_empty() { profiles::untouched(&d, &part.game)? } else { None };
                let picked = opts.into.id.filter(|_| opts.into.kind == "profile").and_then(|id| profiles::snapshot(&d, id).ok()).filter(|s| s.profile.game == part.game);
                let in_use = profiles::active_id(&d, &part.game)?;
                (crate::games::mods_dir(&d, &part.game)?, mods, starter, picked, in_use)
            };
            let mut undo = PackUndo { game: part.game.clone(), at: crate::db::now(), profile: picked.clone(), ..Default::default() };
            let ctx = Ctx { db, game: &part.game, mods_dir, data_dir: data_dir.to_path_buf(), staging: staging.join(&part.game) };
            let known: HashSet<&str> = library_mods.iter().map(|m| m.id.as_str()).collect();
            let matches = find_existing(&part.mods, &library_mods);
            if mode == "replace" {
                let d = lock(db);
                for e in here.iter().filter_map(|&k| matches[k]) { if let Ok(v) = library::saved_vars(&d, &part.game, &e.id) { undo.vars.insert(e.id.clone(), v); } }
            }
            // replaced mods that were on here, which go on again
            let mut back_on: Vec<String> = Vec::new();
            // why mods didn't come in, with the ones that share a reason named together
            let mut failed: Vec<(String, Vec<String>)> = Vec::new();
            // a packed mod's id on this PC, by its place in the game's list
            let mut local: HashMap<usize, String> = HashMap::new();
            let mut taken: HashSet<String> = HashSet::new();
            let mut downloads: Vec<QueueRequest> = Vec::new();
            // the ids those will have
            let mut coming: Vec<String> = Vec::new();
            let mut changed = false;
            crate::progress::part(0.0, 0.8, || for &k in crate::progress::each(&here) {
                if stopped() { break; }
                let pm = &part.mods[k];
                let n = base + k;
                let name = pm.name();
                let existing = matches[k];
                if pm.inside() {
                    match import_one(&ctx, z, &names, n, pm, existing, mode, &mut res.notes, &mut t) {
                        Ok(Outcome::Added(id)) => { if pm.enabled && picked.is_none() { res.on.push(id.clone()); } undo.mods.push(id.clone()); local.insert(k, id.clone()); res.added.push(id); changed = true; }
                        Ok(Outcome::Replaced(id)) => { if existing.is_some_and(|e| e.enabled) { back_on.push(id.clone()); } undo.replaced.push(id.clone()); local.insert(k, id.clone()); res.replaced.push(id); changed = true; }
                        Ok(Outcome::Skipped) => { if let Some(e) = existing { local.insert(k, e.id.clone()); } res.skipped += 1; }
                        Err(_) if stopped() => {}
                        Err(e) => match failed.iter_mut().find(|f| f.0 == e.to_string()) {
                            Some(f) => f.1.push(name),
                            None => failed.push((e.to_string(), vec![name])),
                        },
                    }
                    let _ = crate::install::remove_scratch(staging, &ctx.staging.join(n.to_string()));
                    continue;
                }
                if pm.link().is_none() {
                    match existing {
                        Some(e) => { local.insert(k, e.id.clone()); res.skipped += 1; }
                        None => res.missing.push(name),
                    }
                    continue;
                }
                // a link: download it, set up the way it was
                let (id, replaces) = match (existing, mode) {
                    (Some(e), "replace") => (e.id.clone(), Some(e.id.clone())),
                    (Some(_), "keep_both") => (library::new_id(), None),
                    (Some(e), _) => { local.insert(k, e.id.clone()); res.skipped += 1; continue; }
                    (None, _) => {
                        let mine = pm.sidecar.id.trim();
                        let free = !mine.is_empty() && !known.contains(mine) && !taken.contains(mine) && mine.len() <= 64 && mine.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                        (if free { mine.to_string() } else { library::new_id() }, None)
                    }
                };
                taken.insert(id.clone());
                coming.push(id.clone());
                if replaces.is_some() { undo.replaced.push(id.clone()); }
                local.insert(k, id.clone());
                let picture = (!pm.picture.is_empty()).then(|| out_of_media(z, &names, &pm.picture, &data_dir.join(OWN_PICTURES))).flatten();
                let setup = ModSetup {
                    sidecar: Sidecar { id, ..pm.sidecar.clone() }, rel_path: pm.rel_path.clone(), enabled: pm.enabled, parts: pm.parts.clone(), picture,
                    variant: pm.sidecar.variant.clone(), inis: pm.inis.clone(), vars: pm.vars.clone(), keys: pm.keys.clone(), on_screen: pm.on_screen, profile: picked.as_ref().map(|s| s.profile.id), beside: Vec::new(),
                };
                if let Some(req) = link_request(&part.game, pm, setup, replaces) { add_request(&mut downloads, req); }
            });
            // one the file only names can't be picked in the window: the copy that is here takes its place in the profiles
            for (k, _) in part.mods.iter().enumerate().filter(|(_, pm)| !pm.inside() && pm.link().is_none()) {
                if let Some(e) = matches[k] { local.entry(k).or_insert_with(|| e.id.clone()); }
            }
            for (why, names) in failed { res.notes.push(format!("Couldn't import {}: {why}", ini::oxford(&names, 4))); }
            let _ = fs::remove_dir(&ctx.staging);
            res.stopped = stopped();
            // the ones that didn't come aren't in any profile
            if res.stopped { local.retain(|_, id| !coming.contains(id)); } else { undo.mods.extend(coming.iter().filter(|id| !undo.replaced.contains(id)).cloned()); }
            if let Some(p) = &picked {
                // mods of one character that were on together there stay on together here
                let on: Vec<(String, &String)> = local.iter().filter(|(k, _)| part.mods[**k].enabled).filter_map(|(k, id)| Some((part.mods[*k].sidecar.character.as_deref()?.to_lowercase(), id))).collect();
                for s in downloads.iter_mut().flat_map(|r| &mut r.meta.setups) {
                    // a new copy of one that is on in it already takes that one's place, and nothing goes off for it
                    if p.mods.iter().any(|m| m.enabled && m.mod_id == s.sidecar.id) { s.profile = None; continue; }
                    let who = s.sidecar.character.as_deref().unwrap_or_default().to_lowercase();
                    s.beside = on.iter().filter(|(c, id)| *c == who && **id != s.sidecar.id).map(|(_, id)| id.to_string()).collect();
                }
            }

            // sub-mods go with their parent by the id it has here
            let ids: HashMap<&str, &String> = local.iter().map(|(k, id)| (part.mods[*k].sidecar.id.as_str(), id)).collect();
            let parent = |p: &str| ids.get(p).map(|id| id.to_string()).or_else(|| known.contains(p).then(|| p.to_string()));
            for s in downloads.iter_mut().flat_map(|r| &mut r.meta.setups) { s.sidecar.parent = s.sidecar.parent.as_deref().and_then(parent); }
            for (k, id) in &local {
                let Some(p) = part.mods[*k].sidecar.parent.as_deref().filter(|_| part.mods[*k].inside() && (res.added.contains(id) || res.replaced.contains(id))) else { continue };
                if parent(p).as_deref() == Some(p) { continue; }
                let db = lock(db);
                let Ok(m) = library::get(&db, &part.game, id) else { continue };
                let Some(sc) = library::read_sidecar(Path::new(&m.path)) else { continue };
                if let Err(e) = library::add_folder(&db, &part.game, Path::new(&m.path), Some(Sidecar { parent: parent(p), ..sc })) { crate::logs::warn(format!("{} kept the wrong parent: {e}", m.name)); }
            }

            let mut switched = false;
            let new: Vec<PackedProfile>;
            let making = match opts.into.kind.as_str() {
                "file" => &part.profiles,
                "new" if !local.is_empty() => { new = vec![PackedProfile { name: opts.into.name.clone(), active: true, ..Default::default() }]; &new }
                _ => { new = Vec::new(); &new }
            };
            if !res.stopped && !making.is_empty() {
                let one = manifest.kind == "profile" || making.len() == 1;
                let empty = starter.and_then(|id| profiles::snapshot(&lock(db), id).ok());
                for pp in making {
                    match make_profile(db, z, &names, part, pp, &local, data_dir, starter) {
                        Ok((id, made)) => {
                            if made { res.profiles.push(id); undo.made.push(id); }
                            if (one || pp.active) && !switched && !opts.switch { res.offer.get_or_insert(id); }
                            if (one || pp.active) && !switched && opts.switch {
                                match crate::progress::aside(0.8, 0.95, || profiles::activate(&lock(db), id)) {
                                    Ok(_) => { res.profile_id.get_or_insert(id); switched = true; undo.was = in_use; }
                                    Err(e) => res.notes.push(format!("Couldn't switch to {}: {e}", pp.name)),
                                }
                            }
                        }
                        Err(e) => res.notes.push(format!("Couldn't make the profile {}: {e}", pp.name)),
                    }
                }
                // a whole library on a new PC: the empty profile that waited there makes room for the sender's
                if let (Some(old), "game" | "all") = (starter, manifest.kind.as_str()) {
                    let d = lock(db);
                    profiles::give_way(&d, old, &undo.made)?;
                    if profiles::get(&d, old).is_err() { undo.starter = empty; }
                }
            }
            if !back_on.is_empty() && !switched {
                match crate::progress::aside(0.8, 0.95, || library::set_enabled_with(&lock(db), &part.game, &back_on, true, Some(false))) {
                    Ok(c) => res.notes.extend(c.notes.into_iter().filter(|n| n.starts_with("Couldn't"))),
                    Err(e) => res.notes.push(format!("Couldn't turn on the mods: {e}")),
                }
            }
            if changed {
                crate::progress::aside(0.95, 1.0, || crate::live::settle(&lock(db), &part.game));
                crate::devtools::mark_changed(&part.game);
            }
            // once the mods stand in in-game switching, as when the player turns them on
            if let Some(s) = &picked {
                let p = &s.profile;
                let mut mine: Vec<(&usize, &String)> = local.iter().collect();
                mine.sort();
                let fresh = |id: &String| !known.contains(id.as_str());
                // the player's own copy never goes off because the sender's was
                let mods: Vec<SnapshotMod> = mine.iter().map(|(k, id)| SnapshotMod { mod_id: id.to_string(), enabled: part.mods[**k].enabled }).filter(|m| m.enabled || fresh(&m.mod_id)).collect();
                let vars: Vec<SnapshotVar> = mine.iter().filter(|(_, id)| fresh(id))
                    .flat_map(|(k, id)| part.mods[**k].vars.iter().map(move |v| SnapshotVar { mod_id: id.to_string(), ini: v.ini.clone(), var: v.var.clone(), value: v.value.clone() })).collect();
                match crate::progress::aside(0.95, 1.0, || profiles::put_in(&lock(db), p.id, &mods, &vars, None)) {
                    Ok((off, notes)) => { res.turned_off.extend(library_mods.iter().filter(|m| off.contains(&m.id)).map(|m| m.name.clone())); res.notes.extend(notes); }
                    Err(e) => res.notes.push(format!("Couldn't turn on the mods: {e}")),
                }
                if !p.active && opts.switch && !res.stopped {
                    match crate::progress::aside(0.95, 1.0, || profiles::activate(&lock(db), p.id)) {
                        Ok(_) => { res.profile_id.get_or_insert(p.id); undo.was = in_use; }
                        Err(e) => res.notes.push(format!("Couldn't switch to {}: {e}", p.name)),
                    }
                } else if !p.active { res.offer.get_or_insert(p.id); }
            }
            res.undo.push(undo);
            if !res.stopped { res.downloads.extend(downloads); }
            Ok(())
        })?;
        if res.stopped { break; }
        base += part.mods.len();
        before += here.len();
    } Ok(()) })?;
    if !res.stopped { t.finish(); }
    Ok(res)
}

/// What an import with these choices would turn off in the picked profile: its mods that are on for the same characters
/// and change the same parts (`profiles::go_off`, the rule the import goes by). The inis inside the file are read for it.
pub fn goes_off(db: &Shared, path: &Path, opts: &ImportOptions) -> Result<GoesOff> {
    let Some(id) = opts.into.id.filter(|_| opts.into.kind == "profile") else { return Ok(GoesOff::default()) };
    let mut z = open_zip(path)?;
    let manifest = read_manifest(&mut z)?;
    let (p, here, on, data_dir) = {
        let d = lock(db);
        let p = profiles::get(&d, id)?;
        let on: HashSet<String> = profiles::members(&d, id)?.into_iter().collect();
        (p.clone(), mods_or_empty(&d, &p.game), on, data_dir_of(&d))
    };
    let Some(at) = manifest.games.iter().position(|g| g.game == p.game) else { return Ok(GoesOff::default()) };
    let base: usize = manifest.games[..at].iter().map(|g| g.mods.len()).sum();
    let part = &manifest.games[at];
    let matches = find_existing(&part.mods, &here);
    let coming: Vec<usize> = (0..part.mods.len()).filter(|k| part.mods[*k].enabled && (opts.only.is_empty() || opts.only.contains(&((base + k) as u32)))).collect();
    let sent: HashSet<&str> = coming.iter().map(|&k| part.mods[k].sidecar.id.as_str()).collect();
    let mut going: Vec<ModEntry> = Vec::new();
    // the inside ones, by their place in `going`
    let mut inside: Vec<(usize, String)> = Vec::new();
    for &k in &coming {
        let pm = &part.mods[k];
        let mine = matches[k];
        let linked = pm.link().is_some();
        if let Some(e) = mine.filter(|_| !matches!(opts.on_existing.as_str(), "replace" | "keep_both") || !pm.inside() && !linked) { going.push(e.clone()); continue; }
        if !pm.inside() && !linked { continue; }
        let id = mine.filter(|_| opts.on_existing == "replace").map_or_else(|| format!("new {k}"), |e| e.id.clone());
        let parent = pm.sidecar.parent.clone().filter(|q| sent.contains(q.as_str()) || here.iter().any(|m| m.id == *q));
        if let Some(prefix) = dir_prefix(pm) { inside.push((going.len(), prefix)); }
        going.push(ModEntry { id, game: p.game.clone(), name: pm.name(), character: pm.sidecar.character.clone(), parent, ..Default::default() });
    }
    if going.iter().all(|m| on.contains(&m.id)) { return Ok(GoesOff::default()); }
    let listed: HashSet<&str> = going.iter().map(|m| m.id.as_str()).collect();
    let others: Vec<ModEntry> = here.iter().filter(|m| on.contains(&m.id) && !listed.contains(m.id.as_str())).cloned().collect();
    // a parent that is off comes on with its sub-mod
    let parents: Vec<ModEntry> = going.iter().filter_map(|m| m.parent.as_deref()).filter(|q| !on.contains(*q)).filter_map(|q| here.iter().find(|m| m.id == q)).cloned().collect();
    let root = crate::install::staging_root(&data_dir);
    let look = root.join(format!("look-{}", library::new_id()));
    let names = entry_names(&mut z);
    for (g, prefix) in inside {
        let who = going[g].character.as_deref().unwrap_or_default();
        if !others.iter().any(|o| o.character.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(who))) { continue; }
        let dir = look.join(g.to_string());
        fs::create_dir_all(&dir)?;
        for (i, name) in names.iter().filter(|(_, n)| n.starts_with(&prefix) && library::is_ini(n.rsplit('/').next().unwrap_or_default())) {
            let Some(rel) = crate::archive::safe_relative(&name[prefix.len()..]) else { continue };
            if let Ok(f) = z.by_index(*i) { let _ = save_capped(f, &dir.join(rel), INI_MAX); }
        }
        going[g].path = dir.to_string_lossy().into_owned();
    }
    going.extend(parents);
    let r = profiles::go_off(&lock(db), &p.game, &going, &others);
    let _ = crate::install::remove_scratch(&root, &look);
    let (sure, maybe) = r?;
    let name = |id: &String| here.iter().find(|m| m.id == *id).map(|m| m.name.clone());
    Ok(GoesOff { mods: sure.iter().chain(&maybe).filter_map(name).collect(), up_to: !maybe.is_empty() })
}

/// The biggest ini `goes_off` takes out of a file to read.
const INI_MAX: u64 = 32 * 1024 * 1024;

/// Take an import back in one step: the mods it brought go to the trash, the ones whose download came in since too, the
/// copies it replaced come back, and its profiles go. The one in use and the picked one are as they were. The caller drops
/// the downloads still on their way first. Returns notes.
pub fn undo(db: &Shared, parts: &[PackUndo]) -> Result<Vec<String>> {
    let _one = crate::install::PLACING.lock().unwrap_or_else(|e| e.into_inner());
    let _busy = crate::progress::hold();
    let mut notes = Vec::new();
    for u in parts {
        let _hold = crate::watch::hold(&u.game);
        let d = lock(db);
        let there = |id: i64| profiles::get(&d, id);
        if let Some(s) = u.starter.as_ref().filter(|s| there(s.profile.id).is_err()) { profiles::restore(&d, s)?; }
        if let Some(p) = u.was.and_then(|id| there(id).ok()).filter(|p| !p.active) { profiles::activate(&d, p.id)?; }
        for p in u.made.iter().filter_map(|&id| there(id).ok()) {
            if let Err(e) = profiles::delete(&d, p.id) { notes.push(e.to_string()); }
        }
        // one the file brought had its name until now
        if let Some(s) = u.starter.as_ref().filter(|s| there(s.profile.id).is_ok_and(|p| p.name != s.profile.name)) {
            profiles::update(&d, s.profile.id, &crate::model::ProfilePatch { name: Some(s.profile.name.clone()), ..Default::default() })?;
        }
        // newest first: the import's is the oldest since it ran
        let mut old: HashMap<String, i64> = HashMap::new();
        for r in library::trash_list(&d, &u.game)? {
            if r.reason == "replaced" && r.removed_at >= u.at && u.replaced.contains(&r.mod_id) { old.insert(r.mod_id, r.id); }
        }
        let gone: Vec<String> = library::list(&d, &u.game)?.into_iter().map(|m| m.id).filter(|id| u.mods.contains(id) || old.contains_key(id)).collect();
        // the options the sender's copy got go with it, or the player's own would come back with them: the game drops lines
        // of a folder that isn't there
        if let Some(imp) = crate::games::importer_dir(&d, &u.game).ok().filter(|_| !crate::launch::running(&u.game)) {
            for m in old.keys().filter_map(|id| library::get(&d, &u.game, id).ok()) { let _ = ini::move_user_vars(&imp, &m.rel_path, &format!("gachamod undone/{}", m.id)); }
        }
        if !gone.is_empty() { notes.extend(library::remove(&d, &data_dir_of(&d), &u.game, &gone, "removed")?.notes); }
        for (mod_id, id) in &old {
            let back = library::drop_kept(&d, &u.game, mod_id).and_then(|_| library::trash_restore(&d, *id))
                .and_then(|_| library::stash_vars(&d, &u.game, mod_id, u.vars.get(mod_id).map(Vec::as_slice).unwrap_or_default()));
            if let Err(e) = back { notes.push(e.to_string()); }
        }
        if let Some(s) = &u.profile { profiles::back_to(&d, s, &u.mods)?; }
        crate::devtools::mark_changed(&u.game);
    }
    Ok(notes)
}

/// Take a picture out of the pack's media folder into `dir`, under a name of its own. Returns its path.
fn out_of_media(z: &mut zip::ZipArchive<File>, names: &[(usize, String)], name: &str, dir: &Path) -> Option<String> {
    let (i, n) = names.iter().find(|(_, n)| n == name && n.starts_with("media/") && is_image(n) && crate::archive::safe_relative(n).is_some())?;
    let out = dir.join(format!("{}.{}", library::new_id(), ext_of(n)));
    save_capped(z.by_index(*i).ok()?, &out, PICTURE_MAX).ok()?;
    Some(out.to_string_lossy().into_owned())
}

/// Make one of the file's profiles from its rows, pointed at the ids its mods have here. Its pictures come out of the
/// file. One this file made before (the same name and mods) is used again, unless it is `starter`. True when it is new.
#[allow(clippy::too_many_arguments)]
fn make_profile(db: &Shared, z: &mut zip::ZipArchive<File>, names: &[(usize, String)], part: &GamePart, pp: &PackedProfile, local: &HashMap<usize, String>, data_dir: &Path, starter: Option<i64>) -> Result<(i64, bool)> {
    let (mods, vars): (Vec<SnapshotMod>, Vec<SnapshotVar>) = if pp.mods.is_empty() {
        // format 1: every mod of the file, as packed
        let mods = part.mods.iter().enumerate().filter_map(|(k, pm)| local.get(&k).map(|id| SnapshotMod { mod_id: id.clone(), enabled: pm.enabled })).collect();
        let vars = part.mods.iter().enumerate().filter_map(|(k, pm)| local.get(&k).map(|id| (id, pm)))
            .flat_map(|(id, pm)| pm.vars.iter().map(move |v| SnapshotVar { mod_id: id.clone(), ini: v.ini.clone(), var: v.var.clone(), value: v.value.clone() })).collect();
        (mods, vars)
    } else {
        let by_id: HashMap<&str, usize> = part.mods.iter().enumerate().map(|(k, pm)| (pm.sidecar.id.as_str(), k)).collect();
        let here = |id: &str| by_id.get(id).and_then(|k| local.get(k)).cloned();
        let mods = pp.mods.iter().filter_map(|m| here(&m.mod_id).map(|id| SnapshotMod { mod_id: id, enabled: m.enabled })).collect();
        let vars = pp.vars.iter().filter_map(|v| here(&v.mod_id).map(|id| SnapshotVar { mod_id: id, ..v.clone() })).collect();
        (mods, vars)
    };
    let now = crate::db::now();
    let base = if pp.name.trim().is_empty() { "Imported".to_string() } else { pp.name.trim().to_string() };
    if let Some(id) = profiles::same_as(&lock(db), &part.game, &base, &mods, starter)? { return Ok((id, false)); }
    let media = data_dir.join("media");
    let banner = match pp.banner.as_deref() {
        Some(b) if gb_image(b) => Some(b.to_string()),
        Some(b) => out_of_media(z, names, b, &media.join("banners")),
        None => None,
    };
    let icon = match pp.icon.as_deref().map(|i| (i, i.trim().strip_prefix("img:"))) {
        Some((_, Some(file))) => out_of_media(z, names, file, &media.join("icons")).map(|p| format!("img:{p}")),
        Some((i, None)) => Some(i.to_string()),
        None => None,
    };
    let hotkey = pp.hotkey.clone().filter(|h| crate::hotkeys::normalize(h).is_ok_and(|h| profiles::hotkey_free(&lock(db), &part.game, &h)));
    let snap = ProfileSnapshot {
        profile: Profile {
            id: 0, game: part.game.clone(), name: base, icon, color: pp.color.clone(), banner, description: pp.description.clone(),
            active: false, mod_count: 0, created_at: now, updated_at: now, hotkey, hidden: false,
        },
        mods, vars, sort: None,
    };
    let made = profiles::restore(&lock(db), &snap);
    // pictures taken out for a profile that didn't come in aren't left behind
    if made.is_err() {
        let icon = snap.profile.icon.as_deref().and_then(|i| i.strip_prefix("img:"));
        for p in snap.profile.banner.as_deref().filter(|b| !is_web(b)).into_iter().chain(icon) { let _ = fs::remove_file(p); }
    }
    Ok((made?.id, true))
}
