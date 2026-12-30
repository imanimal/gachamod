//! Turning an archive or a folder into mods in the library: extract to staging, find the mod folders inside, place
//! them under Mods, write sidecars. Owner: ONLINE area (docs/spec.md, "Installing").

mod addon;
mod game_files;
mod kind;
pub(crate) use kind::what_it_is;
mod mod_files;
mod outside;
mod parts;
#[cfg(test)]
mod combined_tests;
#[cfg(test)]
mod tree_tests;
mod update;
pub use update::finish_half_done;
pub(crate) use update::{half_done, underway};

use crate::error::{Error, Result};
use crate::library::Own;
use crate::model::{ModEntry, ModSource, Sidecar, DISABLED_PREFIX};
pub use addon::{loose_fixes, move_in, LooseFix, MovedIn};
pub(crate) use parts::keep_part_states;
use parts::{bundle_groups, combine, dir_of, folders_of, group_versions, plural_parts, BundleGroup};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// What the app knows about a download before it is installed (from GameBanana, or nothing for a local file).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct InstallMeta {
    pub name: Option<String>,
    pub character: Option<String>,
    /// GameBanana category name, used to guess the character when `character` is empty.
    pub category: Option<String>,
    pub source: Option<ModSource>,
    pub version: Option<String>,
    pub nsfw: bool,
    /// Remote preview image, saved as preview.<ext> in the mod folder when the mod has no image of its own.
    pub preview_url: Option<String>,
    /// Update in place: the library id of the mod this replaces (its folder, sidecar id, enabled state and saved
    /// variables are kept; the old files go to the trash as "replaced").
    pub replaces: Option<String>,
    /// Mods the page says this one needs, or links to as the one it changes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<NeededMod>,
    /// The mod that these files of the same page go over: what can't go into it stands beside it as its sub-mod.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goes_with: Option<String>,
    /// The page has another file that can be the mod itself (more than an ini or two).
    pub others: bool,
    /// What the page says, as plain text (its first few thousand letters): a mod you have that is named there is the one a fix
    /// is for.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub says: String,
    /// The page says to put the files into another mod's folder.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub into_other: bool,
    /// The player was told that these files are in Mods already, and wants them once more.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// Passwords the page gives for its archives.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub passwords: Vec<String>,
    /// What the mod's notes say once it is in: the page a library came from, when that is another mod's or a tool's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// It is a library other mods call, under this namespace (`ini::norm_ns`): one that gachamod fetched for `needed_by`, or that
    /// `as_library` found it to be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    /// The mod that needs it, by name, for the message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needed_by: Option<String>,
    /// Its files go somewhere else than Mods: `outside.rs` found that out, never the caller.
    #[serde(skip)]
    pub goes: Option<crate::model::Goes>,
    /// Settings from a shared .gmod link list, one per mod to make from this file. They pick the archive's
    /// folders (no question), and set each mod's id, name, folder, on/off state, options and key edits.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub setups: Vec<ModSetup>,
}

/// A GameBanana mod that another one goes with.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct NeededMod {
    pub id: u64,
    pub name: String,
    /// In the page's list of requirements, not just linked in its text.
    pub required: bool,
}

/// A button beside the line that says why a file didn't go in Mods.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "do")]
pub enum NextStep {
    /// From an older gachamod, which asked before it put files in the game's folder. Installing it again does that now.
    GameFolder,
    /// Pick the game's folder.
    PickGame,
    /// Open the page of what it needs.
    Open { url: String, name: String },
    /// Turn ReShade on.
    ReShade,
    /// Mods, Problems: a fixer was downloaded, and gachamod's own fixes are there.
    Problems,
    /// Open the page of the mod they belong to.
    GetMod { id: u64, name: String },
    /// Install the file in the game it is for.
    OtherGame { game: String },
}

/// How a shared mod was set up on the PC it came from (see `InstallMeta::setups`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModSetup {
    /// Its id, name, character, tags, notes, favourite and nsfw flag. Source and version come from the download.
    pub sidecar: Sidecar,
    /// Where it lived under Mods, without DISABLED prefixes ("Ellen Joe/Coca Cola").
    pub rel_path: String,
    pub enabled: bool,
    /// The archive folder it was (`Sidecar::variant`), when known.
    pub variant: Option<String>,
    /// Its .ini files (paths inside the mod folder), to find the archive folder when `variant` is unknown.
    pub inis: Vec<String>,
    pub vars: Vec<crate::ini::VarValue>,
    pub keys: Vec<crate::keys::KeyChange>,
    /// Its keys work only while the character is on screen (gachamod's fix).
    pub on_screen: bool,
    /// Its parts, on or off (library::parts). They also say which of an archive's folders it is made of.
    pub parts: Vec<crate::library::ModPart>,
    /// The sender's own picture for it, taken out of the .gmod file (pack.rs).
    pub picture: Option<String>,
    /// The profile that was here already and that the player picked for it (`profiles::arrived`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<i64>,
    /// With `profile`: ids of the same character's mods that came with it and stay on next to it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<String>,
}

/// A mod folder found inside an extracted archive.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// Stable key for the UI's choice (the path inside staging, forward slashes; empty for the staging folder itself).
    pub key: String,
    pub label: String,
    pub ini_count: u32,
    pub size: u64,
    /// An image found in the folder, as an absolute path.
    pub preview: Option<String>,
    /// A mod you have: marked for adults, and its GameBanana page, for whether the picture shows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nsfw: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u64>,
    /// Folders with the same number are versions of the same thing, so only one of them can show. The author's main one comes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    pub installed: Vec<ModEntry>,
    /// Several candidates and no choice yet: the UI asks, then calls again with `choose`.
    pub needs_choice: Option<Vec<Candidate>>,
    /// The choice is between looks of the same files, so taking all of them is no answer.
    #[serde(default)]
    pub looks: bool,
    /// The choice is which installed mod the files go into, or none (a mod of its own).
    #[serde(default)]
    pub home: bool,
    /// It was sent as an update and is none (`update::only_a_part`), so it went in beside that mod.
    #[serde(default)]
    pub beside: bool,
    pub notes: Vec<String>,
    /// The file was a bundle of separate mods, each installed on its own (not variants of one mod).
    #[serde(default)]
    pub bundle: bool,
    /// A folder outside the mod's own that got files (ShaderFixes, Mods/BufferValues), for a button that shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_fixes: Option<String>,
    /// Nothing in it is a mod for the game's loader, so nothing went in: what it is, for the Downloads row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elsewhere: Option<String>,
    /// What gachamod can do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<NextStep>,
    /// The file only had textures or model files for a mod you have, and they replaced that mod's files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_in: Option<ModEntry>,
    /// Nothing went in: `replaced_in` is a mod with the same files.
    #[serde(default)]
    pub here: bool,
    /// The backup that takes the files out of that mod again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<String>,
}

/// What an install is doing, for the Downloads list: the step ("Unpacking Lucia-Velvet v1.0.zip (3 of 18)"), how far
/// along (`done` of `total`, 0 total when unknown), and for a bundle the mods found in it and how many are in place.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub step: String,
    pub done: u32,
    pub total: u32,
    pub mods: Vec<String>,
    pub placed: u32,
}

type Reporter = (InstallProgress, Box<dyn Fn(&InstallProgress)>, std::time::Instant);
thread_local! {
    static PROGRESS: std::cell::RefCell<Option<Reporter>> = const { std::cell::RefCell::new(None) };
}

/// Run `work` with `report` told about each step that staging and placing take on this thread, starting from
/// `start`. A step that starts something (a new archive, a new mod) is told right away, byte counts at most every
/// 200 ms.
pub fn with_progress<T>(start: InstallProgress, report: impl Fn(&InstallProgress) + 'static, work: impl FnOnce() -> T) -> T {
    /// Drops the reporter even when `work` panics, so a pooled thread doesn't keep it.
    struct Clear;
    impl Drop for Clear { fn drop(&mut self) { let _ = PROGRESS.try_with(|p| if let Ok(mut b) = p.try_borrow_mut() { b.take(); }); } }
    let back = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(1)).unwrap_or_else(std::time::Instant::now);
    PROGRESS.with(|p| *p.borrow_mut() = Some((start, Box::new(report), back)));
    let _clear = Clear;
    work()
}

fn progress(now: bool, change: impl FnOnce(&mut InstallProgress)) {
    PROGRESS.with(|p| {
        let mut b = p.borrow_mut();
        let Some((state, report, last)) = b.as_mut() else { return };
        change(state);
        if now || last.elapsed() >= std::time::Duration::from_millis(200) { *last = std::time::Instant::now(); report(state); }
    });
}

/// "1.4 GB", "820 MB". From 1,000 MB on it's GB, so nothing reads "1022 MB" (ui/kit.tsx formatBytes does the same).
pub(crate) fn size_text(b: u64) -> String {
    let mb = b as f64 / 1_048_576.0;
    if mb >= 999.5 { format!("{:.1} GB", mb / 1024.0) } else { format!("{} MB", mb.round() as u64) }
}

/// Extract `a`, with the step saying `what` and how much is out so far. When it wants a password, `passwords` (from the
/// mod's page) are tried in turn.
fn extract_shown(a: &Path, dest: &Path, what: &str, passwords: &[String]) -> Result<Vec<String>> {
    progress(true, |p| p.step = what.to_string());
    let go = |password: Option<&str>| {
        let mut bytes = 0u64;
        crate::archive::extract_with(a, dest, password, &mut |n| {
            bytes += n;
            progress(false, |p| p.step = format!("{what}, {} out so far", size_text(bytes)));
        })
    };
    let mut r = go(None);
    for p in passwords {
        if !matches!(&r, Err(e) if crate::archive::is_locked(e)) { break; }
        let _ = fs::remove_dir_all(dest);
        r = go(Some(p));
    }
    match r {
        Err(e) if crate::archive::is_locked(&e) && !passwords.is_empty() => Err(Error::Archive(format!(
            "This archive has a password, and gachamod couldn't open it with the one on the mod's page ({}). Unpack it with 7-Zip, then drop the folder on gachamod", crate::ini::oxford(passwords, 3)))),
        r => r,
    }
}

/// The file the runner saves a remote preview to, inside the staging folder (any image extension).
pub const PREVIEW_STEM: &str = ".gachamod-preview";

const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];
const ARCHIVE_EXT: &[&str] = &["zip", "7z", "rar"];
/// Folder names that say nothing about the mod, so a wrapper folder's own name is kept instead.
const GENERIC: &[&str] = &["mod", "mods", "files", "file", "main", "content", "data", "folder", "new folder", "extracted", "download"];

/// A file called just ".ini" is an ini too: the loader reads it.
fn ext_of(p: &Path) -> String { name_of(p).rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default() }
fn name_of(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

fn skipped(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(), "desktop.ini" | ".git" | "shaderfixes" | "shadercache" | "__macosx")
}

fn is_mod_ini(p: &Path) -> bool {
    let n = name_of(p);
    // the loader's own inis make a copy of the loader, not a mod
    ext_of(p) == "ini" && !["desktop.ini", "d3dx.ini", "d3dx_user.ini"].iter().any(|x| n.eq_ignore_ascii_case(x)) && p.is_file()
}

fn is_image(p: &Path) -> bool { IMAGE_EXT.contains(&ext_of(p).as_str()) && p.is_file() }

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort_by_key(|p| name_of(p).to_lowercase());
    v
}

fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    entries(dir).into_iter().filter(|p| p.is_dir() && !skipped(&name_of(p))).collect()
}

fn holds_ini(dir: &Path) -> bool { entries(dir).iter().any(|p| is_mod_ini(p)) }

/// The folder itself holds a `.pak` set (paks.rs).
fn holds_pak(dir: &Path) -> bool { entries(dir).iter().any(|p| crate::paks::makes_mod(&name_of(p)) && p.is_file()) }

fn is_mod_dir(dir: &Path) -> bool { dir.join(crate::model::SIDECAR_FILE).is_file() || holds_ini(dir) || holds_pak(dir) || crate::paks::code::holds(dir) }

/// Something in there is a mod for this game's way of loading them.
fn has_mod(game: &str, staging: &Path) -> bool {
    if crate::games::def(game).is_some_and(|g| g.paks()) { all_files(staging).iter().any(|f| crate::paks::makes_mod(&name_of(f)) || name_of(f) == crate::model::SIDECAR_FILE) || crate::paks::code::parts(staging).iter().any(|p| p.code) } else { kind::has_mod(staging) }
}

/// True when an ini in `inner` (or a folder or two below it) loads a file through `..` that is in `outer` but not in
/// `inner`. Archives like `RoxyOveralls/{resources/Roxy.ini, toggles/, textures/}` keep the ini one folder down and
/// load `../toggles/Menu.dds`: the mod is the outer folder, not the one with the ini.
pub(crate) fn reaches_out(inner: &Path, outer: &Path) -> bool {
    outside_files(inner).iter().any(|p| p.starts_with(outer))
}

/// Files outside `inner` that its inis (in it or a folder or two below) load through `..`, and that exist.
fn outside_files(inner: &Path) -> Vec<PathBuf> {
    let norm = |p: PathBuf| -> PathBuf {
        let mut out = PathBuf::new();
        for c in p.components() {
            match c { std::path::Component::ParentDir => { out.pop(); } std::path::Component::CurDir => {} c => out.push(c) }
        }
        out
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for e in walkdir::WalkDir::new(inner).max_depth(3).into_iter().flatten().filter(|e| e.file_type().is_file() && is_mod_ini(e.path())) {
        // a real mod ini is at most a few MB; a huge one (a packed archive bomb) is never read into memory
        if e.metadata().map_or(true, |m| m.len() > crate::ini::FULL_MAX) { continue; }
        let Ok(bytes) = fs::read(e.path()) else { continue };
        let base = e.path().parent().unwrap_or(inner).to_path_buf();
        for line in String::from_utf8_lossy(&bytes).lines() {
            let l = line.trim();
            if l.starts_with(';') || l.starts_with('[') { continue; }
            let Some((_, v)) = l.split_once('=') else { continue };
            let v = v.trim().trim_matches('"');
            if !v.contains("..") || Path::new(v).is_absolute() || !seen.insert((base.clone(), v.to_string())) { continue; }
            let Some(p) = crate::ini::find_ci(&base, v).map(norm) else { continue };
            if !p.starts_with(inner) && !out.contains(&p) { out.push(p); }
        }
    }
    out
}

/// `shared_beside` for the picked parts: an archive of a character, a weapon and icons that share one `textures` folder.
fn shared_folders(staging: &Path, chosen: &[Candidate]) -> Vec<PathBuf> {
    shared_beside(&chosen.iter().map(|c| staging.join(&c.key)).collect::<Vec<_>>())
}

/// Folders beside the parts that no part is but the parts load files from (`../textures/Body.dds`). Only folders
/// without inis, so a variant that wasn't picked never comes along.
pub(crate) fn shared_beside(parts: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for src in parts {
        let Some(parent) = src.parent() else { continue };
        for f in outside_files(src) {
            let Some(first) = f.strip_prefix(parent).ok().and_then(|r| r.components().next()) else { continue };
            let sib = parent.join(first);
            if !sib.is_dir() || out.contains(&sib) || parts.iter().any(|p| p.starts_with(&sib) || sib.starts_with(p)) || leads_to_ini(&sib) { continue; }
            out.push(sib);
        }
    }
    out
}

/// True when an ini file is somewhere below `dir` (skipped folders left out).
fn leads_to_ini(dir: &Path) -> bool { is_mod_dir(dir) || child_dirs(dir).iter().any(|c| leads_to_ini(c)) }

/// A picture in the folder itself: preview.* first, then the first root-level image that no ini loads and that isn't
/// named like a texture (previews.rs). The runner's own preview file is left out.
fn own_image(dir: &Path) -> Option<PathBuf> {
    let names: Vec<String> = entries(dir).into_iter().filter(|p| is_image(p)).map(|p| name_of(&p)).filter(|n| !n.starts_with(PREVIEW_STEM)).collect();
    if let Some(p) = names.iter().find(|n| crate::previews::is_preview_name(n)) { return Some(dir.join(p)); }
    crate::previews::root_picture(dir, &names, |_| false).map(|n| dir.join(n))
}

/// The folder has a preview.* picture of its own.
fn has_preview_file(dir: &Path) -> bool {
    entries(dir).iter().any(|p| p.is_file() && crate::previews::is_preview_name(&name_of(p)))
}

fn tree_facts(dir: &Path) -> (u32, u64) {
    let (mut inis, mut size) = (0u32, 0u64);
    for e in walkdir::WalkDir::new(dir).into_iter().flatten() {
        if !e.file_type().is_file() { continue; }
        size += e.metadata().map(|m| m.len()).unwrap_or(0);
        if is_mod_ini(e.path()) { inis += 1; }
    }
    (inis, size)
}

fn rel_key(staging: &Path, dir: &Path) -> String {
    dir.strip_prefix(staging).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")).unwrap_or_default()
}

fn walk(staging: &Path, dir: &Path, label: Option<String>, inherited_preview: Option<PathBuf>, out: &mut Vec<Candidate>) {
    let own_name = if dir == staging { None } else { Some(crate::library::display_folder(&name_of(dir)).to_string()) };
    if is_mod_dir(dir) {
        let (ini_count, size) = tree_facts(dir);
        let label = label.or(own_name).unwrap_or_else(|| "Mod".into());
        let preview = own_image(dir).or(inherited_preview).map(|p| p.to_string_lossy().into_owned());
        out.push(Candidate { key: rel_key(staging, dir), label, ini_count, size, preview, ..Default::default() });
        return;
    }
    let kids: Vec<PathBuf> = child_dirs(dir).into_iter().filter(|c| leads_to_ini(c)).collect();
    if kids.len() == 1 && reaches_out(&kids[0], dir) {
        // the ini loads files from folders beside its own: this whole folder is the mod
        let (ini_count, size) = tree_facts(dir);
        let label = label.or(own_name).unwrap_or_else(|| "Mod".into());
        let preview = own_image(dir).or(inherited_preview).map(|p| p.to_string_lossy().into_owned());
        out.push(Candidate { key: rel_key(staging, dir), label, ini_count, size, preview, ..Default::default() });
    } else if kids.len() == 1 {
        // a wrapper folder: the mod is the one folder inside; keep the outer name when the inner one says nothing
        let inner = &kids[0];
        let inner_name = crate::library::display_folder(&name_of(inner)).to_string();
        let outer = label.or(own_name);
        let generic = GENERIC.contains(&inner_name.to_ascii_lowercase().as_str()) || outer.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(&inner_name));
        let next = if generic { outer } else { None };
        walk(staging, inner, next, own_image(dir).or(inherited_preview), out);
    } else {
        // a group: a character folder, or variants side by side
        for k in kids { walk(staging, &k, None, None, out); }
    }
}

/// Mod folders inside a staging folder (rules in docs/spec.md, "Finding mods").
pub fn find_roots(staging: &Path) -> Result<Vec<Candidate>> {
    if !staging.is_dir() { return Err(Error::Invalid("The unpacked files are gone. Try the install again".into())); }
    let mut out = Vec::new();
    walk(staging, staging, None, None, &mut out);
    Ok(out)
}

// ── staging ──

pub fn staging_root(data_dir: &Path) -> PathBuf { data_dir.join("staging") }

/// True when `p` is strictly inside `root` once links and `..` are resolved: never `root` itself, a folder above it
/// or anything a link inside it points to. `p`'s own last part isn't resolved, so a link there counts as inside.
pub fn strictly_inside(root: &Path, p: &Path) -> bool {
    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) { return false; }
    let (Some(parent), Some(name)) = (p.parent(), p.file_name()) else { return false };
    let (Ok(root), Ok(parent)) = (fs::canonicalize(root), fs::canonicalize(parent)) else { return false };
    let full = parent.join(name);
    full.starts_with(&root) && full != root
}

/// Remove `p`, a scratch folder or file gachamod made under `root` (staging, the downloads cache). Anything not
/// strictly inside `root` is refused. A link is removed itself, never what it points to. Missing is fine.
pub fn remove_scratch(root: &Path, p: &Path) -> std::io::Result<()> {
    let m = match fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if !strictly_inside(root, p) {
        crate::logs::warn(format!("didn't remove {}: it isn't inside {}", p.display(), root.display()));
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "not inside gachamod's own folder"));
    }
    if m.file_type().is_symlink() { return fs::remove_dir(p).or_else(|_| fs::remove_file(p)); }
    if m.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }
}

fn new_staging(data_dir: &Path) -> Result<PathBuf> {
    let root = staging_root(data_dir);
    fs::create_dir_all(&root)?;
    for _ in 0..8 {
        let id = &crate::library::new_id()[..12];
        let p = root.join(format!("{}-{id}", crate::db::now()));
        if !p.exists() { fs::create_dir_all(&p)?; return Ok(p); }
    }
    Err(Error::Conflict("Couldn't make a folder to unpack into. Try again".into()))
}

/// Extract an archive (zip, 7z, rar) into a fresh staging folder under `<data>/staging/` and return it. Archives
/// inside it are unpacked too, a few levels deep (see `unpack_nested`).
fn stage(data_dir: &Path, archive: &Path, passwords: &[String]) -> Result<PathBuf> {
    let dir = new_staging(data_dir)?;
    match stage_into(archive, &dir, passwords) {
        Ok(()) => Ok(dir),
        Err(e) => { let _ = fs::remove_dir_all(&dir); Err(e) }
    }
}

fn stage_into(archive: &Path, dir: &Path, passwords: &[String]) -> Result<()> {
    extract_shown(archive, dir, &format!("Unpacking {}", name_of(archive)), passwords)?;
    unpack_nested(dir, passwords);
    Ok(())
}

/// How many levels of archives inside archives are unpacked (the dropped archive is the first).
pub const NESTED_DEPTH: usize = 5;
/// At most this many inner archives are unpacked from one drop.
const NESTED_MAX: usize = 400;
/// What staging learned while unpacking inner archives: the folders that were archives (so each can become its own
/// mod) and the archives that couldn't be opened. Read and removed by `place`.
const NESTED_FILE: &str = ".gachamod-nested.json";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Nested {
    /// Folders inside staging (forward slashes) that each came from an inner archive.
    origins: Vec<String>,
    /// Inner archives that couldn't be opened, by name.
    broken: Vec<String>,
    /// And why, for each.
    #[serde(default)]
    why: Vec<String>,
}

impl Nested {
    /// Nothing in the download could be installed, and these stayed shut: which, why and what to do.
    fn shut(&self) -> Option<Error> {
        Some(Error::Invalid(match self.broken.as_slice() {
            [] => return None,
            [one] => format!("Couldn't open {one}, which is inside the download: {}", self.why.first().map_or(NOT_OPENED, String::as_str)),
            many => format!("No mod found inside, and gachamod couldn't open {}. Unpack the download with 7-Zip, then drop the folder on gachamod", crate::ini::oxford(many, 4)),
        }))
    }
}
const NOT_OPENED: &str = "Unpack the download with 7-Zip, then drop the folder on gachamod";

fn read_nested(staging: &Path) -> Nested {
    fs::read(staging.join(NESTED_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The second and later volumes of a split rar (`x.part2.rar`): UnRAR reads them through the first one.
fn later_volume(p: &Path) -> bool {
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    stem.rsplit_once(".part").is_some_and(|(_, n)| n.parse::<u32>().is_ok_and(|n| n > 1))
}

/// An archive under another name, which its author asks to rename: "mod.txt", "picture.jpg".
fn in_disguise(p: &Path) -> bool { ["txt", "jpg", "jpeg", "png", "gif", "mp4", "pdf"].contains(&ext_of(p).as_str()) && crate::archive::detect(p).is_ok() }

/// Unpack every archive found in `dir` that isn't inside a mod folder (a mod may carry a spare zip of its own), each
/// into a folder named after it beside it, and again for archives those held, up to `NESTED_DEPTH` levels in all.
/// A bundle of mods (a zip of zips, or a folder of rars) becomes one staging tree. An inner archive that won't open
/// is left as it is and noted.
fn unpack_nested(dir: &Path, passwords: &[String]) {
    let mut nested = read_nested(dir);
    let mut done = 0;
    for _ in 1..NESTED_DEPTH {
        if is_mod_dir(dir) { break; }
        // by name whatever the case, the order Windows lists a folder in: Linux lists it in no order at all
        let found: Vec<PathBuf> = walkdir::WalkDir::new(dir)
            .sort_by(|a, b| a.file_name().to_ascii_lowercase().cmp(&b.file_name().to_ascii_lowercase()))
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_type().is_dir() || (!skipped(&name_of(e.path())) && !is_mod_dir(e.path())))
            .flatten()
            .filter(|e| e.file_type().is_file() && (ARCHIVE_EXT.contains(&ext_of(e.path()).as_str()) || in_disguise(e.path())) && !later_volume(e.path()))
            .filter(|e| !nested.broken.contains(&rel_key(dir, e.path())))
            .map(|e| e.into_path()).collect();
        if found.is_empty() { break; }
        let n = found.len();
        for (k, a) in found.into_iter().enumerate() {
            if done >= NESTED_MAX { break; }
            done += 1;
            progress(true, |p| { p.done = k as u32; p.total = n as u32; });
            let parent = a.parent().unwrap_or(dir);
            let stem = a.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "inner".into());
            let stem = stem.rsplit_once(".part1").map(|(s, _)| s.to_string()).unwrap_or(stem);
            let target = unique_child(parent, &sanitize_name(&stem));
            match extract_shown(&a, &target, &format!("Unpacking {} ({} of {n})", name_of(&a), k + 1), passwords) {
                Ok(_) => {
                    nested.origins.push(rel_key(dir, &target));
                    let _ = fs::remove_file(&a);
                    // the other volumes of a split rar were read through the first one
                    let lower = name_of(&a).to_ascii_lowercase();
                    if let Some((base, _)) = lower.rsplit_once(".part1") {
                        for v in entries(parent) {
                            let n = name_of(&v).to_ascii_lowercase();
                            if v.is_file() && n.starts_with(&format!("{base}.part")) && n.ends_with(".rar") { let _ = fs::remove_file(v); }
                        }
                    }
                }
                Err(e) => {
                    let _ = fs::remove_dir_all(&target);
                    nested.broken.push(rel_key(dir, &a));
                    // its raw part goes to the log only
                    crate::logs::warn(format!("couldn't open {} inside a download: {e}", name_of(&a)));
                    nested.why.push(e.parts().map_or_else(|| e.to_string(), |p| p.0));
                }
            }
        }
        if done >= NESTED_MAX { break; }
    }
    if !nested.origins.is_empty() || !nested.broken.is_empty() {
        if let Ok(b) = serde_json::to_vec(&nested) { let _ = fs::write(dir.join(NESTED_FILE), b); }
    }
}

/// Stage an archive, or copy a folder (never move the user's own folder) into a fresh staging folder. Archives in a
/// copied folder are unpacked as for an archive.
pub fn stage_any(data_dir: &Path, path: &Path) -> Result<PathBuf> { stage_with(data_dir, path, &[]) }

/// `stage_any` for a download whose page may give the archive's password (`InstallMeta::passwords`).
pub fn stage_with(data_dir: &Path, path: &Path, passwords: &[String]) -> Result<PathBuf> {
    if !path.exists() { return Err(Error::Invalid(format!("\"{}\" isn't there anymore. Drop it on gachamod again from where it is now", name_of(path)))); }
    if !path.is_dir() {
        if !loose(path) { return stage(data_dir, path, passwords); }
        // a preset, a settings file or a sound package dropped by itself
        let dir = new_staging(data_dir)?;
        return match fs::copy(path, dir.join(name_of(path))) { Ok(_) => Ok(dir), Err(e) => { let _ = fs::remove_dir_all(&dir); Err(e.into()) } };
    }
    // a folder that holds gachamod's own data would copy its copy into itself until the drive is full
    let root = staging_root(data_dir);
    fs::create_dir_all(&root)?;
    if let (Ok(src), Ok(root)) = (fs::canonicalize(path), fs::canonicalize(&root)) {
        if root.starts_with(&src) { return Err(Error::Invalid(HOLDS_DATA.into())); }
    }
    let (_, bytes) = tree_size(path, crate::archive::MAX_FILES, crate::archive::MAX_BYTES)
        .ok_or_else(|| Error::Invalid(TOO_MUCH.into()))?;
    crate::platform::ensure_room(&root, bytes)?;
    let dir = new_staging(data_dir)?;
    let target = dir.join(sanitize_name(&name_of(path)));
    progress(true, |p| p.step = format!("Copying {}", name_of(path)));
    match copy_dir(path, &target, bytes, |a, b| fs::copy(a, b)) {
        Ok(()) => { unpack_nested(&dir, passwords); Ok(dir) }
        Err(e) => { let _ = fs::remove_dir_all(&dir); Err(e) }
    }
}

/// A file that is a mod by itself, without an archive around it.
fn loose(path: &Path) -> bool { ["ini", "fx", "pck", "acb", "awb", "usm"].contains(&ext_of(path).as_str()) && crate::archive::detect(path).is_err() }

const HOLDS_DATA: &str = "That folder holds gachamod's own data, so it can't be installed as a mod. Drop the mod's own folder";
const TOO_MUCH: &str = "That folder has more than 200,000 files or 128 GB, too much for one mod. Drop the mod's own folder";

/// Files and bytes in a folder (links not followed), or None once it passes either limit.
fn tree_size(dir: &Path, max_files: usize, max_bytes: u64) -> Option<(usize, u64)> {
    let (mut files, mut bytes) = (0usize, 0u64);
    for e in walkdir::WalkDir::new(dir).into_iter().flatten() {
        if !e.file_type().is_file() { continue; }
        files += 1;
        bytes = bytes.saturating_add(e.metadata().map(|m| m.len()).unwrap_or(0));
        if files > max_files || bytes > max_bytes { return None; }
    }
    Some((files, bytes))
}

/// Remove staging folders older than a day (left by a crash or an unanswered choice), and stray files. Folders in
/// `keep` (a queued install will still use them) stay.
pub fn clean_staging(data_dir: &Path, keep: &[PathBuf]) {
    let day = std::time::Duration::from_secs(86_400);
    let root = staging_root(data_dir);
    let keep: Vec<PathBuf> = keep.iter().filter_map(|k| fs::canonicalize(k).ok()).collect();
    for e in fs::read_dir(&root).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > day);
        let kept = fs::canonicalize(e.path()).is_ok_and(|p| keep.contains(&p));
        if old && !kept { let _ = remove_scratch(&root, &e.path()); }
    }
}

// ── names and moves ──

/// A folder name Windows accepts: no <>:"/\|?* or control characters, no trailing dots or spaces, not a reserved
/// device name (CON, PRN, AUX, NUL, COM1-9, LPT1-9), at most 80 characters. Never empty.
pub fn sanitize_name(name: &str) -> String {
    let s: String = name.chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control()).collect();
    let s: String = s.trim().chars().take(80).collect();
    let mut s = crate::platform::fit_name(&s).trim_end_matches(['.', ' ']).trim_start().to_string();
    let stem = s.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0');
    if reserved { s.push('_'); }
    if s.is_empty() { "Mod".into() } else { s }
}

/// `parent/name`, or `parent/name (2)` and so on when a folder of that name is there in any case, on or off.
pub fn unique_child(parent: &Path, name: &str) -> PathBuf {
    let taken: Vec<String> = fs::read_dir(parent).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
    let clash = |n: &str| {
        let l = n.to_lowercase();
        let shown = crate::library::display_folder(&l);
        taken.iter().any(|t| *t == l || crate::library::display_folder(t) == shown)
    };
    if !clash(name) { return parent.join(name); }
    (2..1000).map(|i| format!("{name} ({i})")).find(|n| !clash(n)).map(|n| parent.join(n)).unwrap_or_else(|| parent.join(format!("{name} ({})", crate::db::now())))
}

/// `bytes`: what `from` holds. One big mod can take many seconds, so a job's bar moves with them.
fn copy_dir(from: &Path, to: &Path, bytes: u64, copy: fn(&Path, &Path) -> std::io::Result<u64>) -> Result<()> {
    fs::create_dir_all(to)?;
    let mut done = 0;
    for e in walkdir::WalkDir::new(from).min_depth(1) {
        let e = e.map_err(|e| Error::Io(e.into()))?;
        let Ok(rel) = e.path().strip_prefix(from) else { continue };
        let t = to.join(rel);
        if e.file_type().is_dir() { fs::create_dir_all(&t)?; }
        else if e.file_type().is_file() {
            if let Some(p) = t.parent() { fs::create_dir_all(p)?; }
            done += copy(e.path(), &t)?;
            crate::progress::step(done as usize, bytes as usize);
        }
    }
    Ok(())
}

/// What a folder holds for a move to check its copy against: files, bytes, and whether a link is inside.
fn move_facts(dir: &Path) -> Result<(usize, u64, bool)> {
    let (mut files, mut bytes, mut link) = (0usize, 0u64, false);
    for e in walkdir::WalkDir::new(dir).min_depth(1) {
        let e = e.map_err(|e| Error::Io(e.into()))?;
        if e.path_is_symlink() { link = true; }
        else if e.file_type().is_file() { files += 1; bytes = bytes.saturating_add(e.metadata().map_err(|e| Error::Io(e.into()))?.len()); }
    }
    Ok((files, bytes, link))
}

fn taken(to: &Path) -> Error {
    Error::Conflict(format!("A folder named \"{}\" is already there, so nothing was moved into it. Rename or delete that folder, then try again", name_of(to)))
}

/// Move a folder to `to`, which must be free: a rename, retried while Windows says the folder is busy, or across
/// drives a copy that is checked before the original is removed. Nothing at `to` is ever replaced or merged into (an
/// empty folder there is taken over), and a move that fails leaves `from` as it was.
pub fn move_dir(from: &Path, to: &Path) -> Result<()> {
    let m = fs::symlink_metadata(from)?;
    if !m.is_dir() && !m.file_type().is_symlink() { return Err(Error::Invalid(format!("\"{}\" isn't a folder", name_of(from)))); }
    // only the case changes ("mod" to "Mod"): the same folder, renamed in place
    let same = fs::symlink_metadata(to).is_ok() && matches!((fs::canonicalize(from), fs::canonicalize(to)), (Ok(a), Ok(b)) if a == b);
    if same && from.parent() == to.parent() { return fs::rename(from, to).map_err(Error::from); }
    match fs::symlink_metadata(to) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Ok(t) if t.is_dir() && !t.file_type().is_symlink() && fs::read_dir(to)?.next().is_none() => fs::remove_dir(to)?,
        Ok(_) => return Err(taken(to)),
        Err(e) => return Err(e.into()),
    }
    if let Some(p) = to.parent() { fs::create_dir_all(p)?; }
    let mut tries = 0;
    loop {
        match crate::platform::rename_new(from, to) {
            Ok(()) => return Ok(()),
            // ERROR_NOT_SAME_DEVICE: another drive
            Err(e) if e.raw_os_error() == Some(17) => return copy_across(from, to),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(taken(to)),
            // access denied or in use: often an antivirus scan or Explorer holding the folder for a moment
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => {
                tries += 1;
                if tries > 3 {
                    return Err(Error::Conflict(format!("Windows didn't let gachamod move \"{}\". Close any window or program using it, then try again", name_of(from))));
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

/// `move_dir` to another drive: copy into a new `to`, check that every file and byte came across and is written through
/// to the drive, and only then remove `from`. A copy that fails or comes up short is removed and `from` stays whole.
fn copy_across(from: &Path, to: &Path) -> Result<()> {
    let (files, bytes, link) = move_facts(from)?;
    if link || fs::symlink_metadata(from)?.file_type().is_symlink() {
        return Err(Error::Invalid(format!("\"{}\" holds a link to another folder, so gachamod can't move it to another drive. Move it in Explorer", name_of(from))));
    }
    crate::platform::ensure_room(to, bytes)?;
    // making `to` claims the name, so nothing else lands there while the files copy
    if let Err(e) = fs::create_dir(to) {
        return Err(if e.kind() == std::io::ErrorKind::AlreadyExists { taken(to) } else { e.into() });
    }
    let copied = crate::progress::part(0.0, 0.9, || copy_dir(from, to, bytes, crate::platform::copy_through)).and_then(|()| match move_facts(to)? {
        (f, b, _) if (f, b) == (files, bytes) => Ok(()),
        _ => Err(Error::Conflict(format!("The copy of \"{}\" on the other drive came out different, so the original was kept. Check that drive for errors, then try again", name_of(from)))),
    });
    if let Err(e) = copied {
        let _ = fs::remove_dir_all(to);
        return Err(e);
    }
    // the copy is whole: a file the original can't let go of (in use) leaves a spare copy behind, never a gap
    if let Err(e) = fs::remove_dir_all(from) { crate::logs::warn(format!("moved {} but couldn't remove all of it: {e}", from.display())); }
    Ok(())
}

// ── placing ──

fn preview_in(dir: &Path) -> Option<PathBuf> {
    entries(dir).into_iter().find(|p| p.is_file() && name_of(p).starts_with(PREVIEW_STEM))
}

/// Put the downloaded preview (GameBanana's first picture) into a mod folder as preview.<ext> unless the mod has a
/// preview.* of its own. Other images in the mod don't count: they are often textures.
fn give_preview(target: &Path, src: Option<&Path>) -> Option<String> {
    let src = src?;
    if !src.is_file() { return None; }
    let inside = src.parent() == Some(target);
    let result = if !has_preview_file(target) {
        let name = format!("preview.{}", { let e = ext_of(src); if e.is_empty() { "jpg".into() } else { e } });
        let dst = target.join(&name);
        // never over a file of the mod's own
        let ok = if inside { crate::platform::rename_new(src, &dst).is_ok() }
            else { fs::symlink_metadata(&dst).is_err() && fs::copy(src, &dst).is_ok() };
        ok.then_some(name)
    } else { None };
    if inside && src.exists() { let _ = fs::remove_file(src); }
    result
}

/// A ModEntry built from what was placed, for when the library can't register it yet.
fn entry_for(game: &str, mods_dir: &Path, dir: &Path, sc: &Sidecar) -> ModEntry {
    let folder = name_of(dir);
    let rel = dir.strip_prefix(mods_dir).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")).unwrap_or_else(|_| folder.clone());
    let group = rel.rsplit_once('/').map(|(g, _)| g.to_string());
    let (ini_count, size) = tree_facts(dir);
    ModEntry {
        id: sc.id.clone(), game: game.into(), name: sc.name.clone(), enabled: !crate::library::is_disabled_name(&folder), folder,
        rel_path: rel, path: dir.to_string_lossy().into_owned(), character: sc.character.clone(), group, source: sc.source.clone(),
        version: sc.version.clone(), installed_at: sc.installed_at, size_bytes: size, ini_count,
        preview: sc.preview.as_ref().map(|p| if p.contains("://") { p.clone() } else { dir.join(p).to_string_lossy().into_owned() }),
        tags: sc.tags.clone(), notes: sc.notes.clone(), favorite: sc.favorite, nsfw: sc.nsfw, ..Default::default()
    }
}

/// Place chosen candidates from `staging` into the game's Mods folder and register them. `choose` holds candidate
/// keys; empty means "all when there is one, else ask" (returns `needs_choice`). The staging folder is removed in
/// every outcome except `needs_choice`.
pub fn place(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, choose: &[String]) -> Result<InstallOutcome> {
    place_as(db, data_dir, game, staging, meta, choose, false)
}

/// `place` with every candidate picked when there are several. Only looks of the same files still ask (`looks`).
pub fn place_all(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta) -> Result<InstallOutcome> {
    place_as(db, data_dir, game, staging, meta, &[], true)
}

fn place_as(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, choose: &[String], every: bool) -> Result<InstallOutcome> {
    // everything in `staging` is moved out and the rest removed, so it must be gachamod's own
    let root = staging_root(data_dir);
    if !strictly_inside(&root, staging) || fs::symlink_metadata(staging).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(Error::Invalid(NOT_STAGING.into()));
    }
    // one install places at a time, so two never pick the same free folder name
    let _one = PLACING.lock().unwrap_or_else(|e| e.into_inner());
    let _busy = crate::progress::hold();
    let _hold = crate::watch::hold(game);
    update::take_up(db, game);
    // files with a fixed place go in on the first call only: a second one answers a choice from the same files
    let unreal = crate::games::def(game).is_some_and(|g| g.paks());
    let library = if unreal { None } else { as_library(db, game, staging, meta)? };
    let meta = library.as_ref().unwrap_or(meta);
    // what the player set in the game is in the old copy before the new one takes its place
    if let (true, Some(id)) = (unreal, &meta.replaces) { crate::paks::fetch_settings(&*lock(db)?, game, std::slice::from_ref(id)); }
    let r = if unreal { place_paks(db, data_dir, game, staging, meta, choose, every) }
        else if choose.is_empty() { place_first(db, data_dir, game, staging, meta, every) }
        else if choose[0] == addon::ALONE { lock(db).and_then(|d| addon::remember(&d, game, meta, addon::ALONE)).and_then(|()| place_inner(db, data_dir, game, staging, meta, &[], false)) }
        else if choose[0].starts_with(addon::HOME) { addon::put_answer(db, game, staging, meta, &meta.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "The fix".into()), &choose[0]) }
        else if has_mod(game, staging) { place_inner(db, data_dir, game, staging, meta, choose, false) }
        else if outside::sort_of(game, staging).is_some() { not_a_mod(db, data_dir, game, staging, meta, &meta.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "the mod".into()), choose) }
        else {
            let name = meta.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "the mod".into());
            mod_files::place(db, game, staging, meta, &name, choose, None).and_then(|o| o.ok_or_else(|| Error::Invalid(addon::HOME_GONE.into())))
        };
    if !matches!(&r, Ok(o) if o.needs_choice.is_some()) { let _ = remove_scratch(&root, staging); }
    // an update that stopped partway goes back, or on when the old copy is out already
    if r.is_err() { update::take_up(db, game); }
    if let (true, Ok(o)) = (unreal, &r) { crate::paks::code::brought(&*lock(db)?, &o.installed)?; }
    r
}

/// The folder in Mods that libraries go into.
const LIBRARIES: &str = "Libraries";

/// How a library other mods call (`QuickFacts::library`) goes in: as itself, whatever page it came from. Authors put one beside their mod,
/// and with that mod's name and character it couldn't be found, and went off when the mod came on. None for everything else.
fn as_library(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta) -> Result<Option<InstallMeta>> {
    if !meta.setups.is_empty() || meta.goes.is_some() { return Ok(None); }
    let facts = crate::ini::quick_facts(staging);
    if facts.library(|_| true).is_none() { return Ok(None); }
    let mods = { let d = lock(db)?; crate::library::list(&d, game)? };
    let Some(space) = facts.library(|n| meta.library.as_deref() == Some(n) || crate::library::called(&mods, n, "")) else { return Ok(None) };
    let (key, name) = (crate::ini::norm_ns(space), crate::ini::library_name(space));
    let mut m = InstallMeta { character: None, category: Some(LIBRARIES.into()), goes_with: None, needs: Vec::new(), into_other: false, library: Some(key.clone()), ..meta.clone() };
    // one gachamod fetched says itself whether the page is the library's own
    let own = if meta.library.is_some() || meta.source.is_none() { true } else { crate::libraries::own_page(meta.name.as_deref().unwrap_or_default(), space) || meta.character.as_deref().is_none_or(|c| c.trim().is_empty()) };
    if !own || m.name.as_deref().is_none_or(|n| n.trim().is_empty()) { m.name = Some(name); }
    if !own {
        m.notes = meta.source.as_ref().map(|s| s.url.clone()).filter(|u| !u.is_empty());
        (m.source, m.version, m.nsfw) = (None, None, false);
    }
    if m.source.is_none() {
        // the page's picture is of the mod
        m.preview_url = None;
        if let Some(p) = preview_in(staging) { let _ = fs::remove_file(p); }
    }
    // two that declare one namespace break every mod that calls it, so another copy takes the place of the one that is here
    if m.replaces.is_none() {
        let here = mods.iter().find(|o| o.library.is_some() && crate::ini::quick_facts(Path::new(&o.path)).spaces.iter().any(|s| crate::ini::norm_ns(s) == key));
        if let Some(o) = here {
            if m.source.is_none() { m.name = Some(o.name.clone()); }
            let roots = find_roots(staging)?;
            let same = match roots.as_slice() { [one] => { let d = lock(db)?; same_files(&d, game, &dir_of(staging, &one.key), &o.name)? } _ => None };
            if same.is_none() { m.replaces = Some(o.id.clone()); }
        }
    }
    Ok(Some(m))
}

/// Held while mods are placed (here and by .gmod imports), so two never move folders into Mods at once.
pub(crate) static PLACING: std::sync::Mutex<()> = std::sync::Mutex::new(());

const NOT_STAGING: &str = "The unpacked files aren't in gachamod's staging folder, so nothing was installed. Try the install again";

/// A folder whose files have one fixed place outside a mod's own folder: the loader's ShaderFixes, or
/// Mods/BufferValues, where shared fixes like LeoTools' FixDash.ini go.
struct FixedPlace { folder: &'static str, in_mods: bool, one: &'static str, many: &'static str }
const FIXED_PLACES: &[FixedPlace] = &[
    FixedPlace { folder: "ShaderFixes", in_mods: false, one: "shader fix", many: "shader fixes" },
    FixedPlace { folder: "BufferValues", in_mods: true, one: "BufferValues file", many: "BufferValues files" },
];

/// Loader files a mod can't replace from inside Mods. gachamod never swaps them itself.
const LOADER_FILES: &[&str] = &["d3d11.dll", "d3dx.ini", "d3dx_user.ini", "d3dcompiler_47.dll", "nvapi64.dll"];

/// Files for making a mod rather than playing it: Blender scenes, 3D models and image editor projects. Mod pages
/// often list them as a separate download ("enhanced_xingqiu_blend.7z").
const EDITING_EXT: &[&str] = &["blend", "blend1", "blend2", "fbx", "obj", "mtl", "dae", "glb", "gltf", "pmx", "fmt", "psd", "psb", "xcf", "kra", "pdn", "clip", "afphoto", "afdesign", "spp", "sbs", "sbsar", "ztl", "ma", "mb", "max"];

/// What a file that gachamod picked itself turned out to be, once unpacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// The queue stays with this file.
    Mod,
    /// An update or add-on over the files of a mod that isn't here yet: the queue installs the page's next file first.
    AddOn,
    /// A Blender file, textures or a readme alone: the queue takes the page's next file instead.
    Nothing,
}

pub fn holds(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta) -> Holds {
    if !holds_a_mod(game, staging) {
        // on a character's page such a file is an extra (a ReShade preset to go with the skin), and the skin comes first
        // the Unreal games have no other place for one (`place_paks`)
        let elsewhere = meta.character.is_none() && !crate::games::def(game).is_some_and(|g| g.paks()) && outside::sort_of(game, staging).is_some();
        return if elsewhere { Holds::Mod } else { Holds::Nothing };
    }
    // a library on a mod's page goes in after the mod
    let beside = meta.library.is_none() && matches!(as_library(db, game, staging, meta), Ok(Some(l)) if l.source.is_none());
    if beside || addon::is_waiting(db, game, staging, meta) { Holds::AddOn } else { Holds::Mod }
}

/// The files go over the main file of their own page, and that mod isn't here.
pub fn over_its_main(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta) -> bool {
    let Some(page) = meta.source.as_ref().map(|s| s.mod_id).filter(|i| *i > 0) else { return false };
    let Ok(mods) = lock(db).and_then(|d| crate::library::list(&d, game)) else { return false };
    if meta.replaces.is_some() || mods.iter().any(|m| m.source.as_ref().is_some_and(|s| s.mod_id == page)) { return false; }
    if kind::has_mod(staging) { return addon::waits_for_main(&mods, staging, meta); }
    kind::kind_of(staging) == Some(kind::Kind::ModFiles) && !mod_files::has_home(&mods, staging, meta)
}

/// Unpacked files that hold something to install: a mod's .ini, or shader fixes and other files with a fixed place.
fn holds_a_mod(game: &str, staging: &Path) -> bool {
    if crate::games::def(game).is_some_and(|g| g.paks()) { return all_files(staging).iter().any(|f| { let n = name_of(f); crate::paks::makes_mod(crate::paks::off_name(&n).unwrap_or(&n)) }) || crate::paks::code::may_be(staging) || outside::only_settings(game, staging); }
    kind::has_mod(staging) || (!kind::is_loader_copy(staging) && (all_files(staging).iter().any(|f| is_shader_name(&name_of(f)))
        || FIXED_PLACES.iter().any(|p| !fixed_files(staging, p.folder).0.is_empty())))
}

/// What the inis in there match by `hash = `, in small letters.
fn hashes_in(staging: &Path) -> std::collections::HashSet<String> {
    let texts = all_files(staging).into_iter().filter(|f| is_mod_ini(f)).filter_map(|f| crate::ini::read_text(&f, crate::ini::FULL_MAX).ok());
    texts.flat_map(|t| t.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim().eq_ignore_ascii_case("hash")).map(|(_, v)| v.trim().to_ascii_lowercase()).collect::<Vec<_>>()).collect()
}

/// The first `place` call: files with a fixed place go there, then the mods. When nothing in it is a mod for the loader,
/// textures go into the mod they belong to, and for the rest the outcome says what it is (`elsewhere`).
fn place_first(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, every: bool) -> Result<InstallOutcome> {
    let name = meta.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "the mod".into());
    let mut notes = Vec::new();
    let mut shown = None;
    // before anything else: its ShaderFixes and libraries are the loader's, not the mod's
    let own_loader = kind::drop_loader(staging);
    kind::drop_mac_files(staging);
    // a file from somewhere else than a page of this game
    if meta.source.is_none() && meta.replaces.is_none() && meta.setups.is_empty() {
        if let (Some(g), Some(here)) = (crate::live::who::other_game(game, &hashes_in(staging)), crate::games::def(game)) {
            let line = format!("This mod is for {}, so it does nothing in {}", g.name, here.name);
            return Ok(InstallOutcome { notes: vec![line.clone()], elsewhere: Some(line), next: Some(NextStep::OtherGame { game: g.id.into() }), ..Default::default() });
        }
    }
    // copies of libraries the loader ships (ORFix in a BufferValues folder): a second copy breaks the mods using it
    let libs = loader_libs(db, game);
    let copies = library_copies(&libs, staging);
    if !copies.is_empty() {
        let live = all_files(staging).into_iter().filter(|f| is_mod_ini(f) && !crate::library::is_off_ini(&name_of(f)));
        let only = live.into_iter().all(|f| copies.iter().any(|(c, _)| *c == f)) && !all_files(staging).iter().any(|f| is_shader_name(&name_of(f)));
        if only { return Ok(InstallOutcome { notes: vec![already_has(&copies)], ..Default::default() }); }
    }
    for p in FIXED_PLACES {
        let (mut files, folders) = fixed_files(staging, p.folder);
        // a shared folder isn't a mod, so a library copy there is left out rather than turned off
        let before = files.len();
        files.retain(|(f, _)| !copies.iter().any(|(c, _)| c == f));
        if files.len() < before {
            let out: Vec<(PathBuf, String)> = copies.iter().filter(|(c, _)| folders.iter().any(|d| c.starts_with(d))).cloned().collect();
            notes.push(left_out(&out));
            if files.is_empty() { for f in &folders { let _ = fs::remove_dir_all(f); } }
        }
        if files.is_empty() { continue; }
        let (note, dir) = add_fixed(db, game, &name, p, &files)?;
        notes.push(note);
        shown.get_or_insert(dir);
        for f in folders { let _ = fs::remove_dir_all(f); }
    }
    if !kind::has_mod(staging) {
        let loose: Vec<(PathBuf, String)> = all_files(staging).into_iter().filter(|f| is_shader_name(&name_of(f))).map(|f| { let n = name_of(&f); (f, n) }).collect();
        if !loose.is_empty() {
            let (note, dir) = add_fixed(db, game, &name, &FIXED_PLACES[0], &loose)?;
            notes.push(note);
            shown.get_or_insert(dir);
            for (f, _) in &loose { let _ = fs::remove_file(f); }
        }
        // nothing but a readme or pictures is left once the shared files are in
        let rest = all_files(staging).into_iter().any(|f| !is_side_file(staging, &f));
        if shown.is_some() && !rest { return Ok(InstallOutcome { notes, shader_fixes: shown, ..Default::default() }); }
        if let Some(e) = read_nested(staging).shut() { return Err(e); }
        if let Some(own) = &own_loader {
            notes.push(if own.is_empty() { "This is a copy of the mod loader itself, not a mod. gachamod uses the loader you have, so nothing was installed".into() }
                else { format!("This is a copy of the mod loader with the author's own shaders in it ({}), not a mod. gachamod uses the loader you have, so nothing was installed", crate::ini::oxford(own, 3)) });
            return Ok(InstallOutcome { elsewhere: notes.last().cloned(), notes, shader_fixes: shown, ..Default::default() });
        }
        let mut o = not_a_mod(db, data_dir, game, staging, meta, &name, &[])?;
        o.notes.splice(0..0, notes);
        o.shader_fixes = shown;
        return Ok(o);
    }
    if meta.setups.is_empty() {
        if let Some(mut o) = addon::place(db, game, staging, meta, &name)? {
            o.notes.splice(0..0, notes);
            o.shader_fixes = shown;
            return Ok(o);
        }
    }
    match own_loader.as_deref() {
        None => {}
        Some([]) => notes.push("Left out the mod loader that came with it. You already have one".into()),
        Some(own) => notes.push(format!("Left out the mod loader that came with it, and the shaders the author added to it: {}. You already have a loader", crate::ini::oxford(own, 3))),
    }
    let mut o = place_inner(db, data_dir, game, staging, meta, &[], every)?;
    say_needed(db, game, meta, &mut o)?;
    // with a choice to make, the notes ride along for the call that answers it (the queue adds them to its outcome)
    o.notes.extend(notes);
    o.shader_fixes = shown;
    Ok(o)
}

/// A mod the page lists as needed, that isn't here.
fn say_needed(db: &crate::db::Shared, game: &str, meta: &InstallMeta, o: &mut InstallOutcome) -> Result<()> {
    if o.installed.is_empty() || !meta.needs.iter().any(|n| n.required) { return Ok(()); }
    let have = { let d = lock(db)?; crate::library::list(&d, game)? };
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let there = |n: &NeededMod| have.iter().any(|m| m.source.as_ref().is_some_and(|s| s.mod_id == n.id) || (plain(&n.name).len() > 4 && plain(&m.name).contains(&plain(&n.name))));
    if let Some(n) = meta.needs.iter().find(|n| n.required && !n.name.is_empty() && !n.name.to_lowercase().contains("optional") && !there(n)) {
        o.notes.push(format!("The mod also needs {}, which you don't have", n.name));
        o.next = Some(NextStep::GetMod { id: n.id, name: n.name.clone() });
    }
    Ok(())
}

/// The same for a game that loads `.pak` sets by itself: those and programs that run in the game (paks/code.rs) go in, and what else came along
/// stays beside them. Also when a choice was made: the files may have been unpacked again since.
fn place_paks(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, choose: &[String], every: bool) -> Result<InstallOutcome> {
    kind::drop_mac_files(staging);
    if let Some(o) = outside::place_settings(db, data_dir, game, staging, meta, choose)? { return Ok(o); }
    // the mods of a pack in folders stay apart: a program in one of them would make one mod of everything
    let pack = if meta.source.is_none() { crate::pack::folders::mods_in(staging) } else { Vec::new() };
    let about = if pack.is_empty() { crate::paks::tidy(staging) } else { pack.iter().for_each(|d| { crate::paks::tidy(d); }); Default::default() };
    let shaped = if pack.is_empty() { crate::paks::code::shape(staging, meta.name.as_deref().or(about.name.as_deref()).unwrap_or_default())? } else {
        let mut all = crate::paks::code::Shaped::default();
        for d in &pack { all.notes.extend(crate::paks::code::shape(d, &name_of(d))?.notes); }
        all
    };
    let name = |g: &str| crate::games::def(g).map_or("the game", |g| g.name);
    if shaped.left.is_some() || !has_mod(game, staging) {
        if let Some(e) = read_nested(staging).shut() { return Err(e); }
        let programs = crate::paks::code::tools(staging);
        let line = if let Some(l) = shaped.left { l }
            else if !programs.is_empty() { format!("This isn't a mod but a program to start yourself: {}. The mod's page says how to use it", crate::ini::oxford(&programs, 2)) }
            else { format!("There's no mod for {} inside. The mod's page says where the files go", name(game)) };
        return Ok(InstallOutcome { notes: vec![line.clone()], elsewhere: Some(line), ..Default::default() });
    }
    let mut meta = meta.clone();
    // the author's own name for it says more than the archive's file name, and GameBanana's more than both
    if about.name.is_some() && (meta.source.is_none() || meta.name.as_deref().is_none_or(|n| n.trim().is_empty())) { meta.name = about.name; }
    if meta.version.as_deref().is_none_or(|v| v.trim().is_empty()) { meta.version = about.version; }
    if meta.character.as_deref().is_none_or(|c| c.trim().is_empty()) {
        // the files say who it dresses, whatever the mod is called
        let chars = { let d = lock(db)?; crate::library::matcher(&d, game)? };
        meta.character = crate::paks::hero_of(&crate::library::Listing::whole(staging), &|n| chars.exact(n)).or(meta.character);
    }
    // a shared mod says which of the archive's folders it is, so those stay as they are
    if meta.setups.is_empty() { crate::paks::checks::part_versions(staging); }
    let mut o = place_inner(db, data_dir, game, staging, &meta, choose, every)?;
    say_needed(db, game, &meta, &mut o)?;
    o.notes.extend(shaped.notes);
    Ok(o)
}

/// Files with no mod for the loader among them: what belongs somewhere else goes there (outside.rs), textures and shaders go into the
/// mod they were made for, and anything else stays out of Mods, where it would do nothing.
fn not_a_mod(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, name: &str, choose: &[String]) -> Result<InstallOutcome> {
    use kind::Kind;
    let (root, reshade_on) = { let d = lock(db)?; (crate::placed::root(&d, game), crate::reshade::reshade_on(&d, game)) };
    match outside::arrange(game, root.as_deref(), staging, name, choose, reshade_on)? {
        None => {}
        Some(outside::Arranged::Not(line, next)) => return Ok(InstallOutcome { notes: vec![line.clone()], elsewhere: Some(line), next, ..Default::default() }),
        Some(outside::Arranged::Versions(c)) => return Ok(InstallOutcome { needs_choice: Some(c), looks: true, ..Default::default() }),
        Some(outside::Arranged::Mod { goes, notes, next }) => {
            let mut o = place_inner(db, data_dir, game, staging, &InstallMeta { goes: Some(goes), ..meta.clone() }, &[], true)?;
            say_needed(db, game, meta, &mut o)?;
            o.notes.extend(notes);
            o.next = o.next.or(next);
            return Ok(o);
        }
    }
    let Some(k) = kind::kind_of(staging) else {
        return Err(Error::Invalid("Nothing inside goes in the Mods folder (it has no .ini file). The mod's download page says where the files go".into()));
    };
    let mut next = None;
    let files = |of: &dyn Fn(&Path) -> bool| -> String {
        let mut v: Vec<String> = all_files(staging).iter().filter(|f| of(f)).map(|f| name_of(f)).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup();
        crate::ini::oxford(&v, 2)
    };
    let line = match k {
        Kind::ModFiles => {
            if let Some(o) = mod_files::place(db, game, staging, meta, name, &[], None)? { return Ok(o); }
            let have = { let d = lock(db)?; crate::library::list(&d, game)? };
            let there = |id: u64| have.iter().any(|m| m.source.as_ref().is_some_and(|s| s.mod_id == id));
            match meta.needs.iter().find(|n| !there(n.id)) {
                Some(n) => {
                    next = Some(NextStep::GetMod { id: n.id, name: n.name.clone() });
                    if n.name.is_empty() { "These files go into another mod, which you don't have. Once that one is in, this follows by itself".into() }
                    else { format!("These files go into {}, a mod you don't have. Once that one is in, this follows by itself", n.name) }
                }
                None => "These files replace files of another mod, and none of your mods has files with these names. The mod's page says which one they are for".into(),
            }
        }
        Kind::GameFiles => {
            if let Some(p) = game_files::program_in(staging) { game_files::has_program(&p) }
            else if game == "ww" && all_files(staging).iter().any(|f| ext_of(f) == "pak") { "Wuthering Waves hasn't loaded .pak mods since version 1.2. The mod's page may have another file that works".into() }
            else { k.line().unwrap_or_default() }
        }
        Kind::ReShade if all_files(staging).iter().any(|f| ext_of(f).starts_with("addon")) => "This is an add-on for ReShade, a program that runs inside the game. gachamod's ReShade is the build for online games, which doesn't load add-ons".into(),
        Kind::Program if fixes_mods(staging) => {
            next = Some(NextStep::Problems);
            "This program repairs mods after a game update. gachamod doesn't run programs from downloads, but has fixes of that kind in Mods, Problems".into()
        }
        Kind::Pictures if all_files(staging).iter().any(|f| { let n = name_of(f).to_lowercase(); n.starts_with("background-image") || n == "custom-tkinter-theme.json" }) => "This is a look for XXMI Launcher's own window, nothing for the game".into(),
        Kind::Text => match link_in(staging) {
            Some((url, host)) => { let line = format!("Only a text file inside. The mod itself is on {host}. Download it there, then drop the file on gachamod"); next = Some(NextStep::Open { url, name: host }); line }
            None => k.line().unwrap_or_default(),
        },
        Kind::GameSettings => format!("This is a settings file for the game itself ({}), not a mod. The mod's page says where it goes", files(&|f| is_mod_ini(f))),
        Kind::LoaderFiles => format!("Inside is {}, part of the mod loader, so nothing was installed. gachamod leaves your loader as it is. If mods don't show in the game, the mod's page says what to change", files(&|f| LOADER_FILES.contains(&name_of(f).to_ascii_lowercase().as_str()))),
        k => k.line().unwrap_or_default(),
    };
    Ok(InstallOutcome { notes: vec![line.clone()], elsewhere: Some(line), next, ..Default::default() })
}

/// A fixer, by its name: "RabbitFXFixer.exe", "source_star_rail_update_mods_for_V34.py".
fn fixes_mods(staging: &Path) -> bool {
    all_files(staging).iter().any(|f| { let n = name_of(f).to_lowercase().replace(['-', ' '], "_"); ["exe", "py", "bat"].contains(&ext_of(f).as_str()) && ["fix", "update_mod", "repair", "hash"].iter().any(|w| n.contains(w)) })
}

/// The one address in the download's texts, and its site.
fn link_in(staging: &Path) -> Option<(String, String)> {
    let mut found: Vec<String> = Vec::new();
    for f in all_files(staging).iter().filter(|f| ["txt", "md", "url", "html", "htm"].contains(&ext_of(f).as_str())) {
        let Ok(text) = crate::ini::read_text(f, 1 << 20) else { continue };
        for (at, _) in text.match_indices("https://") {
            let url: String = text[at..].chars().take_while(|c| !c.is_whitespace() && !c.is_control() && !"\"'<>()[]{}|`".contains(*c)).collect();
            let url = url.trim_end_matches(['.', ',', ';', ':', '!', '?']).to_string();
            if !found.contains(&url) { found.push(url); }
        }
    }
    let [one] = found.as_slice() else { return None };
    let host = reqwest::Url::parse(one).ok()?.host_str()?.trim_start_matches("www.").to_string();
    Some((one.clone(), host))
}

/// The game's loader, to tell copies of the libraries it ships (`Core\GIMI\Libraries\ORFix`). None without one.
fn loader_libs(db: &crate::db::Shared, game: &str) -> Option<crate::ini::LintCtx> {
    let importer = crate::games::importer_dir(&*lock(db).ok()?, game).ok()?;
    Some(crate::ini::LintCtx::new(Some(importer), None, false))
}

/// The live inis under `dir` that are copies of a library the loader ships, with the library's name. A second copy
/// loads beside the loader's and breaks every mod that uses it.
fn library_copies(libs: &Option<crate::ini::LintCtx>, dir: &Path) -> Vec<(PathBuf, String)> {
    let Some(ctx) = libs else { return Vec::new() };
    let inis: Vec<PathBuf> = all_files(dir).into_iter().filter(|f| is_mod_ini(f) && !crate::library::is_off_ini(&name_of(f))).collect();
    // the first look at a new file costs milliseconds (virus scanners read it too), so the many of a pack are read side by
    // side here, and what reads them after this finds them known
    let folders: std::collections::BTreeSet<&Path> = inis.iter().filter_map(|f| f.parent()).collect();
    crate::ini::spread(&folders.into_iter().collect::<Vec<_>>(), |d| { crate::ini::quick_facts(d); });
    inis.into_iter().filter_map(|f| ctx.shipped_copy(&f).map(|lib| (f, lib))).collect()
}

/// The libraries in `copies` by name, once each.
fn lib_names(copies: &[(PathBuf, String)]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (_, n) in copies { if !names.contains(n) { names.push(n.clone()); } }
    names
}

fn already_has(copies: &[(PathBuf, String)]) -> String {
    format!("The mod loader already has {}, so there was nothing to install", crate::ini::oxford(&lib_names(copies), 4))
}

fn left_out(copies: &[(PathBuf, String)]) -> String {
    let names = lib_names(copies);
    let list = crate::ini::oxford(&names, 4);
    if names.len() == 1 { format!("Left out the copy of {list} that came with it. The mod loader already has one") }
    else { format!("Left out the copies of {list} that came with it. The mod loader already has them") }
}

/// Turn off (rename DISABLED_) the inis in `dir` that are copies of a library the loader ships, the loader's own settings,
/// and the inis a merged ini was built from (`turn_off_merge_sources`). Returns the renames, as paths inside `dir`, for a backup the mod's
/// details can undo.
fn turn_off_extras(libs: &Option<crate::ini::LintCtx>, dir: &Path, notes: &mut Vec<String>) -> Vec<(String, String)> {
    let mut renamed = Vec::new();
    let copies = library_copies(libs, dir);
    let mut off: Vec<(PathBuf, String)> = Vec::new();
    for (f, lib) in copies {
        if let Some(r) = rename_off(dir, &f) { renamed.push(r); off.push((f, lib)); }
    }
    if !off.is_empty() {
        let names = lib_names(&off);
        let list = crate::ini::oxford(&names, 4);
        notes.push(if names.len() == 1 { format!("Turned off the copy of {list} inside. The mod loader already has one") }
            else { format!("Turned off the copies of {list} inside. The mod loader already has them") });
    }
    // a d3dx.ini the author packed with the mod loads like any ini in Mods, and changes the loader's own settings
    let settings: Vec<PathBuf> = all_files(dir).into_iter().filter(|f| ["d3dx.ini", "d3dx_user.ini"].contains(&name_of(f).to_ascii_lowercase().as_str())).collect();
    for f in settings {
        if let Some(r) = rename_off(dir, &f) { notes.push(format!("Turned off {} inside. That file belongs to the mod loader, which already has one", name_of(&f))); renamed.push(r); }
    }
    renamed.extend(turn_off_merge_sources(dir, notes));
    renamed
}

/// Rename the ini `abs` in `dir` to DISABLED_<name> (DISABLED2_ and on when that is taken). Returns (old, new) as
/// paths inside `dir`.
fn rename_off(dir: &Path, abs: &Path) -> Option<(String, String)> {
    let (parent, name) = (abs.parent()?, name_of(abs));
    let mut to = parent.join(format!("DISABLED_{name}"));
    let mut n = 2;
    while to.exists() { to = parent.join(format!("DISABLED{n}_{name}")); n += 1; }
    fs::rename(abs, &to).ok()?;
    Some((rel_key(dir, abs), rel_key(dir, &to)))
}

/// Turn off the inis a merged ini was built from (crate::ini::merged_with_sources) when the author left them on. They
/// would draw over the merged ini, and its key couldn't switch between them. Returns a note for each merged ini.
fn turn_off_merge_sources(dir: &Path, notes: &mut Vec<String>) -> Vec<(String, String)> {
    let mut renamed = Vec::new();
    for (merged, sources) in crate::ini::merged_with_sources(dir) {
        let mut off: Vec<String> = Vec::new();
        for rel in &sources {
            if let Some(r) = rename_off(dir, &dir.join(rel)) { off.push(r.0.clone()); renamed.push(r); }
        }
        let merged = merged.rsplit('/').next().unwrap_or(&merged).to_string();
        match off.as_slice() {
            [] => {}
            [one] => notes.push(format!("Turned off {one}, which {merged} already includes, so they don't draw over each other")),
            many => notes.push(format!("Turned off {} variant inis that {merged} already switches between, so they don't draw over each other", many.len())),
        }
    }
    renamed
}

/// In the order Windows lists them: Linux and drives formatted as exFAT give them as they come.
fn all_files(dir: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(dir).sort_by_key(|e| e.file_name().to_string_lossy().to_uppercase()).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect()
}

/// A file that comes with a mod but isn't part of it: a readme, a picture, gachamod's own staging notes.
fn is_side_file(staging: &Path, f: &Path) -> bool {
    let n = name_of(f).to_ascii_lowercase();
    let in_skipped = rel_key(staging, f).split('/').any(skipped);
    let doc = ["txt", "md", "pdf", "url", "html", "htm", "rtf", "docx"].contains(&ext_of(f).as_str()) && !is_shader_name(&n);
    in_skipped || n.starts_with(".gachamod") || IMAGE_EXT.contains(&ext_of(f).as_str()) || doc
}

/// A shader replacement file the loader reads from ShaderFixes: `001acf466fe5dd61-ps_replace.txt` and the like.
fn is_shader_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let Some((hash, rest)) = n.split_once('-') else { return false };
    hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit())
        && ["vs", "ps", "cs", "gs", "hs", "ds"].iter().any(|k| rest.starts_with(k))
        && [".txt", ".bin", ".hlsl"].iter().any(|e| rest.ends_with(e))
}

/// Files inside folders named `folder` anywhere in the archive, as (file, path inside that folder), and the folders.
fn fixed_files(staging: &Path, folder: &str) -> (Vec<(PathBuf, String)>, Vec<PathBuf>) {
    let mut folders: Vec<PathBuf> = Vec::new();
    let files = all_files(staging).into_iter().filter_map(|f| {
        let rel = rel_key(staging, &f);
        let parts: Vec<&str> = rel.split('/').collect();
        let i = parts.iter().position(|p| p.eq_ignore_ascii_case(folder))?;
        if i + 1 >= parts.len() { return None; }
        let top = staging.join(parts[..=i].join("/"));
        if !folders.contains(&top) { folders.push(top); }
        Some((f, parts[i + 1..].join("/")))
    }).collect();
    (files, folders)
}

/// Copy files into a fixed place. Files there that would change are backed up first, and the backup lists the new
/// ones as created, so restoring it takes the whole install back out. Returns the note for the toast and the folder.
fn add_fixed(db: &crate::db::Shared, game: &str, name: &str, place: &FixedPlace, files: &[(PathBuf, String)]) -> Result<(String, String)> {
    let d = lock(db)?;
    let dir = if place.in_mods { crate::games::mods_dir(&d, game)? } else { crate::games::importer_dir(&d, game)? }.join(place.folder);
    fs::create_dir_all(&dir)?;
    let same = |src: &Path, dst: &Path| {
        let len = |p: &Path| fs::metadata(p).ok().map(|m| m.len());
        len(src).is_some() && len(src) == len(dst) && fs::read(dst).ok().is_some_and(|b| fs::read(src).ok().is_some_and(|a| a == b))
    };
    let todo: Vec<&(PathBuf, String)> = files.iter().filter(|(src, rel)| !same(src, &dir.join(rel))).collect();
    if !todo.is_empty() {
        let rels: Vec<String> = todo.iter().map(|(_, r)| r.clone()).collect();
        crate::backups::take(&d, game, &place.folder.to_ascii_lowercase(), &dir, &rels, &format!("Added {name}'s {}", place.many))?;
    }
    drop(d);
    for (src, rel) in &todo {
        let dst = crate::backups::inside(&dir, rel)?;
        if let Some(p) = dst.parent() { fs::create_dir_all(p)?; }
        copy_over(src, &dst)?;
    }
    // a shader comes as a .txt and a .bin of the same hash: count it once
    let count: std::collections::HashSet<String> = files.iter().map(|(_, rel)| {
        let f = rel.rsplit('/').next().unwrap_or(rel).to_ascii_lowercase();
        if is_shader_name(&f) { f[..16].to_string() } else { f }
    }).collect();
    let what = if count.len() == 1 { format!("1 {}", place.one) } else { format!("{} {}", count.len(), place.many) };
    let note = if todo.is_empty() && count.len() == 1 { format!("The {} was already in the {} folder", place.one, place.folder) }
        else if todo.is_empty() { format!("The {what} were already in the {} folder", place.folder) }
        else { format!("Added {what} to the {} folder. Restart the game to load them", place.folder) };
    Ok((note, dir.to_string_lossy().into_owned()))
}

/// Copy `src` over `dst` without a half-written `dst` at any moment: into a temporary file beside it, then renamed
/// over it. The temporary file is removed when anything fails.
fn copy_over(src: &Path, dst: &Path) -> Result<()> {
    let tmp = dst.with_file_name(format!(".{}.gachamod-{}", name_of(dst), &crate::library::new_id()[..8]));
    let done = fs::copy(src, &tmp).and_then(|_| fs::OpenOptions::new().write(true).open(&tmp)?.sync_all()).and_then(|()| fs::rename(&tmp, dst));
    if done.is_err() { let _ = fs::remove_file(&tmp); }
    done.map_err(Error::from)
}

/// Copy each file of `plan` (path inside `dir`, file) over the one there. Never half done: when one fails, everything that
/// changed since `backup` goes back.
fn copy_all(db: &crate::db::Shared, dir: &Path, plan: &[(String, PathBuf)], backup: crate::backups::Backup) -> Result<()> {
    let done = plan.iter().try_for_each(|(rel, src)| {
        let to = crate::backups::inside(dir, rel)?;
        if let Some(p) = to.parent() { fs::create_dir_all(p)?; }
        copy_over(src, &to)
    });
    if done.is_err() { crate::backups::take_back(&*lock(db)?, backup, dir); }
    done
}

#[track_caller]
fn lock(db: &crate::db::Shared) -> Result<crate::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()))
}

/// The live .ini files of a mod folder, as lowercase paths inside it, sorted (to tell an archive's folders apart).
pub fn ini_set(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = crate::ini::mod_inis(dir).into_iter().map(|(_, rel)| rel.replace('\\', "/").to_ascii_lowercase()).collect();
    v.sort();
    v.dedup();
    v
}

/// Pairs (candidate, setup) for shared settings: the same archive folder, else the same .ini files (or mostly the
/// same), else the only candidate with the only setup.
fn match_setups(staging: &Path, cands: &[Candidate], setups: &[ModSetup]) -> Vec<(usize, usize)> {
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let free_c = |pairs: &[(usize, usize)], c: usize| !pairs.iter().any(|p| p.0 == c);
    for (si, s) in setups.iter().enumerate() {
        let Some(v) = s.variant.as_deref() else { continue };
        if let Some(ci) = cands.iter().position(|c| c.key == v).filter(|&ci| free_c(&pairs, ci)) { pairs.push((ci, si)); }
    }
    let sets: Vec<Vec<String>> = cands.iter().map(|c| ini_set(&if c.key.is_empty() { staging.to_path_buf() } else { staging.join(&c.key) })).collect();
    for (si, s) in setups.iter().enumerate() {
        if pairs.iter().any(|p| p.1 == si) || s.inis.is_empty() { continue; }
        let want: Vec<String> = { let mut w: Vec<String> = s.inis.iter().map(|i| i.replace('\\', "/").to_ascii_lowercase()).collect(); w.sort(); w.dedup(); w };
        let score = |have: &[String]| {
            let common = want.iter().filter(|w| have.contains(w)).count() as f64;
            common / (want.len() + have.len()) as f64 * 2.0
        };
        let best = (0..cands.len()).filter(|&ci| free_c(&pairs, ci))
            .map(|ci| (ci, score(&sets[ci])))
            .filter(|&(_, sc)| sc >= 0.5)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((ci, _)) = best { pairs.push((ci, si)); }
    }
    if pairs.is_empty() && cands.len() == 1 && setups.len() == 1 { pairs.push((0, 0)); }
    pairs.sort_unstable();
    pairs
}

/// Where a shared mod goes: the sender's folder under Mods (made safe for this PC), with the DISABLED prefix when
/// it is off. A name that is taken gets " (2)", one too long for the game here is cut.
fn shared_target(mods_dir: &Path, group: &str, name: &str, s: &ModSetup, src: &Path, on: bool) -> PathBuf {
    let parts: Vec<String> = crate::archive::safe_relative(&s.rel_path)
        .map(|p| p.components().map(|c| sanitize_name(crate::library::display_folder(&c.as_os_str().to_string_lossy()))).collect())
        .unwrap_or_default();
    let (folder, parent) = match parts.split_last() {
        Some((last, groups)) => (last.clone(), groups.iter().fold(mods_dir.to_path_buf(), |p, g| p.join(g))),
        None => (sanitize_name(name), mods_dir.join(group)),
    };
    let free = unique_child(&parent, &fitting(&parent, &folder, src));
    if on { free } else { parent.join(format!("{DISABLED_PREFIX}{}", name_of(&free))) }
}

/// Which ini of this copy the sender means: the same path, else the one whose path ends the same. Another manager may have
/// left a folder around the files there that isn't one of the mod's ("character_0fdea/mod.ini" for "mod.ini").
pub(crate) fn ini_here(theirs: &str, here: &[String]) -> Option<String> {
    let t = theirs.replace('\\', "/").to_ascii_lowercase();
    if here.contains(&t) { return Some(theirs.to_string()); }
    let ends = |long: &str, short: &str| long.strip_suffix(short).is_some_and(|r| r.ends_with('/'));
    let around: Vec<&String> = here.iter().filter(|h| ends(h, &t)).collect();
    here.iter().filter(|h| ends(&t, h)).max_by_key(|h| h.len()).or(if let [one] = around.as_slice() { Some(*one) } else { None }).cloned()
}

/// A shared mod's picture, options and key edits, once it is in place. Never fails the install.
fn apply_setup(db: &crate::db::Shared, game: &str, entry: &ModEntry, s: &ModSetup, notes: &mut Vec<String>) {
    let Ok(d) = lock(db) else { return };
    let here = crate::library::parts_in(Path::new(&entry.path));
    let without: Vec<String> = s.parts.iter().filter(|p| !here.iter().any(|h| h.name.eq_ignore_ascii_case(&p.name))).map(|p| p.name.clone()).collect();
    if !without.is_empty() { notes.push(format!("{} came without {}, which the sender had put in it", entry.name, crate::ini::oxford(&without, 4))); }
    // only one pack.rs took out itself: the file goes away after
    let taken_out = crate::pack::data_dir_of(&d).join(crate::pack::OWN_PICTURES);
    if let Some(p) = s.picture.as_ref().filter(|p| strictly_inside(&taken_out, Path::new(p))) {
        if let Err(e) = crate::library::set_preview_file(&d, game, &entry.id, Path::new(p)) { crate::logs::warn(format!("the sender's picture of {} didn't go in: {e}", entry.name)); }
        let _ = fs::remove_file(p);
    }
    let inis = ini_set(Path::new(&entry.path));
    let mut keys = s.keys.clone();
    for k in &mut keys {
        let (crate::keys::KeyChange::Set { ini, .. } | crate::keys::KeyChange::Off { ini, .. }) = k;
        if let Some(at) = ini_here(ini, &inis) { *ini = at; }
    }
    let mut vars = s.vars.clone();
    for v in &mut vars { if let Some(at) = ini_here(&v.ini, &inis) { v.ini = at; } }
    if let Err(e) = crate::profiles::rename_inis(&d, game, &entry.id, |ini| ini_here(ini, &inis)) { crate::logs::warn(format!("{}'s options in the profiles kept their old paths: {e}", entry.name)); }
    if !keys.is_empty() || s.on_screen {
        match crate::keys::apply_shared(&d, game, &entry.id, &keys, s.on_screen, &format!("Shared key settings on {}", entry.name)) {
            Ok((_, note)) => notes.extend(note),
            Err(e) => notes.push(format!("Couldn't make {}'s key changes: {e}", entry.name)),
        }
    }
    if !vars.is_empty() {
        if let Err(e) = crate::library::stash_vars(&d, game, &entry.id, &vars) { notes.push(format!("Couldn't keep {}'s options: {e}", entry.name)); }
    }
}

/// The folder name for a mod in `parent`, cut short when its longest file would end up past 259 characters: gachamod can
/// write such a path, but the game's loader can't open it, and the texture would be missing without a word.
pub(crate) fn fitting(parent: &Path, name: &str, src: &Path) -> String {
    let long = |s: &str| s.encode_utf16().count();
    let longest = all_files(src).iter().map(|f| long(&rel_key(src, f))).max().unwrap_or(0);
    // the prefix of a mod that is off, a " (2)" and the two separators
    let room = 259usize.saturating_sub(long(&parent.to_string_lossy()) + longest + DISABLED_PREFIX.len() + 6);
    if long(name) <= room { return name.to_string(); }
    let mut out = String::new();
    for c in name.chars() { if long(&out) + c.len_utf16() > room.max(8) { break; } out.push(c); }
    out.trim_end_matches([' ', '.', '-']).to_string()
}

/// Install each group of a bundle as its own mod. One that fails is noted and the rest still go in.
fn place_bundle(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, groups: Vec<BundleGroup>) -> Result<InstallOutcome> {
    let mut out = InstallOutcome { bundle: true, ..Default::default() };
    let mut first_err = None;
    let n = groups.len() as u32;
    progress(true, |p| { p.mods = groups.iter().map(|g| g.name.clone()).collect(); p.placed = 0; p.done = 0; p.total = n; });
    for (k, g) in groups.into_iter().enumerate() {
        let k = k as u32;
        progress(true, |p| { p.step = format!("Installing {} ({} of {n})", g.name, k + 1); p.placed = k; p.done = k; });
        let m = InstallMeta { name: Some(g.name.clone()), character: g.character, nsfw: meta.nsfw, source: g.source.or_else(|| meta.source.clone()), ..Default::default() };
        match place_inner(db, data_dir, game, staging, &m, &g.keys, false) {
            Ok(o) => { out.installed.extend(o.installed); out.notes.extend(o.notes); progress(true, |p| { p.placed = k + 1; p.done = k + 1; }); }
            Err(e) => {
                out.notes.push(format!("Couldn't install {}: {e}", g.name));
                first_err.get_or_insert(e);
            }
        }
    }
    match first_err {
        Some(e) if out.installed.is_empty() => Err(e),
        _ => Ok(out),
    }
}

/// The archive folders an update installs without asking: the one the installed copy came from, or the folders its
/// parts are named after. None when the archive no longer has all of them, so the user picks.
fn same_parts(d: &crate::db::Db, game: &str, id: &str, all: &[Candidate]) -> Option<Vec<String>> {
    let old = crate::library::get(d, game, id).ok()?;
    if let Some(v) = crate::library::read_sidecar(Path::new(&old.path)).and_then(|s| s.variant) {
        return all.iter().any(|c| c.key == v).then(|| vec![v]);
    }
    let here = crate::library::pieces(Path::new(&old.path));
    if here.len() > 1 || here.iter().any(|p| p.from != crate::library::CameFrom::Mod) { return update::wanted(Path::new(&old.path), &here, all); }
    let parts = crate::library::parts_in(Path::new(&old.path));
    if parts.is_empty() { return None; }
    let keys: Vec<String> = all.iter()
        .filter(|c| parts.iter().any(|p| sanitize_name(&c.label).eq_ignore_ascii_case(&p.name)))
        .map(|c| c.key.clone()).collect();
    let every = parts.iter().all(|p| all.iter().any(|c| sanitize_name(&c.label).eq_ignore_ascii_case(&p.name)));
    (every && keys.len() == parts.len()).then_some(keys)
}

fn place_inner(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, choose: &[String], every: bool) -> Result<InstallOutcome> {
    if let Some(old) = meta.replaces.as_deref().and_then(|id| crate::library::get(&*lock(db).ok()?, game, id).ok()).filter(|o| update::only_a_part(o, staging, meta)) {
        let mut o = place_inner(db, data_dir, game, staging, &InstallMeta { replaces: None, ..meta.clone() }, choose, every)?;
        if !o.installed.is_empty() {
            o.beside = true;
            o.notes.insert(0, format!("{} stays as it was, because this file has none of the mod's parts", old.name));
            crate::library::no_update(&*lock(db)?, game, &old.id)?;
        }
        return Ok(o);
    }
    update::forget_marks(staging);
    let all = find_roots(staging)?;
    // a folder that only holds a copy of a library the loader ships (ORFix beside the mod) isn't installed
    let libs = loader_libs(db, game);
    let mut skipped_libs: Vec<(PathBuf, String)> = Vec::new();
    let mut lib_dirs: Vec<PathBuf> = Vec::new();
    let all: Vec<Candidate> = all.into_iter().filter(|c| {
        let dir = if c.key.is_empty() { staging.to_path_buf() } else { staging.join(&c.key) };
        let copies = library_copies(&libs, &dir);
        let live = all_files(&dir).into_iter().filter(|f| is_mod_ini(f) && !crate::library::is_off_ini(&name_of(f))).count();
        let only = !copies.is_empty() && copies.len() == live;
        if only { skipped_libs.extend(copies); lib_dirs.push(dir); }
        !only
    }).collect();
    if all.is_empty() && !skipped_libs.is_empty() {
        return Ok(InstallOutcome { notes: vec![already_has(&skipped_libs)], ..Default::default() });
    }
    let lib_note = (!skipped_libs.is_empty()).then(|| left_out(&skipped_libs));
    let all = if meta.setups.is_empty() && all.len() > 1 && crate::games::def(game).is_some_and(|g| g.paks()) { group_versions(staging, all) } else { all };
    let nested = read_nested(staging);
    if all.is_empty() {
        return Err(nested.shut().unwrap_or_else(|| Error::Invalid("Nothing inside goes in the Mods folder (it has no .ini file). The mod's download page says where the files go".into())));
    }
    // a file from this PC once more
    if let (None, false, true, true, [one]) = (&meta.source, meta.again, choose.is_empty(), meta.replaces.is_none() && meta.setups.is_empty(), all.as_slice()) {
        let d = lock(db)?;
        if let Some(m) = same_files(&d, game, &dir_of(staging, &one.key), meta.name.as_deref().unwrap_or_default())? {
            return Ok(InstallOutcome { notes: vec![format!("{} is in Mods already, with the same files", m.name)], replaced_in: Some(m), here: true, ..Default::default() });
        }
    }
    // an update keeps the parts already installed, without asking, while the archive still has them
    let kept = match meta.replaces.as_deref() {
        Some(id) if choose.is_empty() && meta.setups.is_empty() && all.len() > 1 => { let d = lock(db)?; same_parts(&d, game, id, &all) }
        _ => None,
    };
    let choose = kept.as_deref().unwrap_or(choose);
    // a bundle of separate mods installs each on its own, without asking. One mod can come from a pack too, whose text says more of it
    if choose.is_empty() && meta.setups.is_empty() && meta.replaces.is_none() && (all.len() > 1 || meta.source.is_none()) {
        let groups = { let d = lock(db)?; bundle_groups(&d, game, staging, &all, &nested, meta) };
        if let Some(groups) = groups {
            let mut o = place_bundle(db, data_dir, game, staging, meta, groups)?;
            for b in &nested.broken { o.notes.push(format!("Couldn't open {b}, so it was left out")); }
            o.notes.extend(lib_note);
            return Ok(o);
        }
    }
    // a shared mod made of several of the archive's folders takes the same ones again
    let same = match meta.setups.as_slice() {
        [one] if choose.is_empty() && all.len() > 1 => folders_of(&all, &one.parts),
        _ => None,
    };
    let choose = same.as_deref().unwrap_or(choose);
    let in_archive = all.len();
    let found = all.clone();
    // shared settings pick the archive's folders themselves; when some can't be found the user picks
    let pairs = if meta.setups.is_empty() { Vec::new() } else { match_setups(staging, &all, &meta.setups) };
    let paired = !pairs.is_empty() && (pairs.len() == meta.setups.len() || pairs.len() == all.len());
    let mut keys = Vec::new();
    if choose.is_empty() && !paired && all.len() > 1 {
        if !every { return Ok(InstallOutcome { needs_choice: Some(all), ..Default::default() }); }
        keys.extend(all.iter().map(|c| c.key.clone()));
    }
    let choose = if keys.is_empty() { choose } else { &keys };
    let (chosen, setup_of): (Vec<Candidate>, Vec<Option<&ModSetup>>) = if choose.is_empty() {
        if paired { pairs.iter().map(|&(c, s)| (all[c].clone(), Some(&meta.setups[s]))).unzip() }
        else { let s = meta.setups.first(); (all, vec![s]) }
    } else {
        let picked: Vec<usize> = (0..all.len()).filter(|&i| choose.contains(&all[i].key)).collect();
        if picked.is_empty() { return Err(Error::Invalid("The picked folders aren't in this archive anymore. Try the install again".into())); }
        // matched pairs first, then the setups left over go to the other picked folders in order
        let mut left: Vec<&ModSetup> = (0..meta.setups.len()).filter(|s| !pairs.iter().any(|p| p.1 == *s && picked.contains(&p.0))).map(|s| &meta.setups[s]).collect();
        left.reverse();
        picked.iter().map(|&c| {
            let s = pairs.iter().find(|p| p.0 == c).map(|p| &meta.setups[p.1]).or_else(|| left.pop());
            (all[c].clone(), s)
        }).unzip()
    };

    // the folder around the parts may come along whole, and a second copy of a library must not
    for d in &lib_dirs { let _ = fs::remove_dir_all(d); }
    let base_name = meta.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| chosen[0].label.clone());
    // a bundle's own steps name each mod; a single mod says it is moving in
    progress(true, |p| if p.mods.is_empty() { p.step = format!("Moving {base_name} into the Mods folder"); p.total = 0; });
    let (mods_dir, character, old, mut removed, parent) = {
        let d = lock(db)?;
        let mods_dir = crate::games::mods_dir(&d, game)?;
        let character = meta.character.clone().filter(|c| !c.trim().is_empty()).or_else(|| {
            if meta.library.is_some() { return None; }
            let hints: Vec<&str> = [meta.category.as_deref(), Some(base_name.as_str())].into_iter().flatten().collect();
            crate::library::infer_character(&d, game, &hints)
        });
        let old = meta.replaces.as_deref().and_then(|id| crate::library::get(&d, game, id).ok());
        // the same GameBanana mod was removed before: the new copy takes its place (id, details, options, profiles)
        let removed = match (&old, meta.source.as_ref()) {
            (None, Some(src)) if src.mod_id > 0 => crate::library::removed_by_gb(&d, game, src.mod_id).unwrap_or_default(),
            _ => Vec::new(),
        };
        let parent = meta.goes_with.as_deref().and_then(|id| crate::library::get(&d, game, id).ok()).map(|m| m.root().to_string());
        (mods_dir, character, old, removed, parent)
    };
    let group = sanitize_name(character.as_deref().or(meta.category.as_deref()).filter(|g| !g.trim().is_empty()).unwrap_or("Other"));
    let mut notes: Vec<String> = lib_note.into_iter().collect();
    // several picked folders without shared settings become the parts of one mod; so does one picked folder that
    // loads files from a folder beside it, so that folder comes along
    // (one shared mod: they are its parts, as in the sender's library)
    let one = match meta.setups.as_slice() { [one] => Some(one), _ => None };
    let combined = (chosen.len() > 1 || !shared_folders(staging, &chosen).is_empty()) && (one.is_some() || setup_of.iter().all(|s| s.is_none()));
    // what the player made of the copy this replaces, read before that one goes
    let mut of_old = old.as_ref().map(|o| Own::of(Path::new(&o.path), o)).transpose()?;
    let here = old.as_ref().map(|o| crate::library::pieces(Path::new(&o.path))).unwrap_or_default();
    // its parts: the ones the player turned on or off stay that way
    let was = one.map(|s| s.parts.clone()).or_else(|| Some(match &old { Some(o) => update::states(Path::new(&o.path), &here), None => removed.first()?.own.parts.clone() })).unwrap_or_default();
    let (chosen, setup_of) = if combined {
        let (c, off) = combine(staging, &found, &chosen, &was)?;
        if off > 0 { notes.push(turned_off(off, &base_name)); }
        (vec![c], vec![one])
    } else { (chosen, setup_of) };
    let preview_src = preview_in(staging);
    let picture = |c: &Candidate| Picture { file: preview_src.clone().filter(|_| !c.key.is_empty()), url: meta.preview_url.clone() };
    let mut installed = Vec::new();
    // how the copy this replaces was: a skin that showed in the game goes off with its old files
    let mut before = None;
    // what somebody's fix put into the old version doesn't come along
    let mut fixes: Vec<String> = Vec::new();
    let mut half = None;
    // (id, the profiles it goes on in, `ModSetup::beside`)
    let mut picked: Vec<(String, Vec<i64>, &Vec<String>)> = Vec::new();
    let several = chosen.len() > 1;

    for (i, cand) in chosen.iter().enumerate() {
        let setup = setup_of.get(i).copied().flatten();
        let src = if cand.key.is_empty() { staging.to_path_buf() } else { staging.join(&cand.key) };
        let name = match setup.map(|s| s.sidecar.name.trim()).filter(|n| !n.is_empty()) {
            Some(n) => n.to_string(),
            None if several => format!("{base_name} - {}", cand.label),
            None => base_name.clone(),
        };
        let mut sidecar = Sidecar {
            format: 1, id: String::new(), name: name.clone(), character: character.clone(), source: meta.source.clone(),
            version: meta.version.clone().filter(|v| !v.is_empty()), installed_at: crate::db::now(), nsfw: meta.nsfw,
            variant: (in_archive > 1 && !combined).then(|| cand.key.clone()), goes: meta.goes, parent: parent.clone(), notes: meta.notes.clone(), ..Default::default()
        };
        // shared settings: the sender's id (so their profiles find it), details and folder
        if let Some(s) = setup {
            let sc = &s.sidecar;
            sidecar.id = sc.id.clone();
            if sc.character.as_deref().is_some_and(|c| !c.trim().is_empty()) { sidecar.character = sc.character.clone(); }
            sidecar.tags = sc.tags.clone();
            sidecar.notes = sc.notes.clone();
            sidecar.favorite = sc.favorite;
            sidecar.nsfw = meta.nsfw || sc.nsfw;
            sidecar.no_auto_fix = sc.no_auto_fix;
            sidecar.versions = sc.versions.clone();
            sidecar.outfit = sc.outfit.clone();
            sidecar.parent = sc.parent.clone();
            sidecar.off_with_parent = sc.off_with_parent;
            if !combined { keep_part_states(&src, &s.parts); }
        }

        // in a profile the player picked for it: on once it is in, where the character's other skins make room
        let goes_on = match setup.and_then(|s| Some((s, s.profile?))) {
            Some((s, p)) => crate::profiles::waiting_for(&*lock(db)?, game, p, &s.sidecar.id)?,
            None => Vec::new(),
        };

        // an update replaces the first candidate in place: same folder, id, name, tags and on/off state
        let mut target = None;
        let mut src = src;
        let mut beside = false;
        let mut renamed = Vec::new();
        if let (0, Some(o)) = (i, old.as_ref()) {
            if setup.is_none() { keep_part_states(&src, &was); }
            if !sidecar.no_auto_fix && !o.no_auto_fix { renamed = turn_off_extras(&libs, &src, &mut notes); }
            // what the player added to the mod goes into the new copy too. A shared copy replaces all of it, as asked
            let plan = if setup.is_none() { update::plan(o, here.clone(), &src, cand, combined, &base_name) } else { None };
            // the new files go next to the old mod first (off, so the game doesn't load them): the old copy only
            // leaves once the new one is on its drive
            let (mut now, next) = update::begin(db, game, &mods_dir, o)?;
            let shot = preview_in(&src).map(|p| name_of(&p));
            let built = match &plan {
                Some(p) => {
                    let mark = crate::library::PartMark { own: true, variant: sidecar.variant.clone(), source: sidecar.source.clone() };
                    let b = update::build(Path::new(&o.path), p, &src, &next, mark)?;
                    for (from, to) in &mut renamed { (*from, *to) = (b.place_of(from), b.place_of(to)); }
                    // the page's picture shows the whole
                    if let Some(f) = shot.filter(|_| p.is_part()) { crate::platform::rename_new(&next.join(b.place_of(&f)), &next.join(&f))?; }
                    b
                }
                None => { move_dir(&src, &next)?; update::Built::default() }
            };
            src = next;
            beside = true;
            crate::paks::code::carry(Path::new(&o.path), &src);
            cut("next to the old copy");
            // whole with its details before the old copy leaves, so whatever happens then, this is the mod
            let mut new = Sidecar { id: o.id.clone(), ..sidecar.clone() };
            if plan.as_ref().is_some_and(update::Plan::is_part) { new.variant = None; }
            match (setup, &of_old) {
                // replacing with a shared copy takes the sender's details, but keeps this PC's id
                (Some(s), _) => {
                    new.nsfw |= o.nsfw;
                    new.no_auto_fix |= o.no_auto_fix;
                    if s.sidecar.character.as_deref().is_none_or(|c| c.trim().is_empty()) && o.character.is_some() { new.character = o.character.clone(); }
                }
                (None, Some(own)) => own.details(&mut new),
                (None, None) => {}
            }
            picture(cand).show(&src, &mut new);
            crate::library::write_sidecar(&src, &new)?;
            (now.renamed, now.stays) = (renamed.clone(), built.stays.clone());
            update::note(db, game, &now)?;
            fixes = crate::backups::fixes_in(&*lock(db)?, game, &o.id, &built.stays);
            cut("ready");
            let removed = { let d = lock(db)?; crate::library::remove(&d, data_dir, game, std::slice::from_ref(&o.id), "replaced") };
            match removed {
                Ok(c) if !Path::new(&o.path).exists() => {
                    cut("old copy gone");
                    target = Some(PathBuf::from(&o.path));
                    before = Some(c.states.was);
                    if let Some(p) = &plan { notes.extend(p.say()); }
                    if built.off > 0 { notes.push(turned_off(built.off, &new.name)); }
                    if let Some(own) = &mut of_old { own.stays = built.stays; }
                    sidecar = new;
                    half = Some(now);
                }
                _ => {
                    update::done(db, game, &now);
                    notes.push(format!("Couldn't move the old copy of {} to the trash, so both copies are there now", o.name));
                }
            }
        }
        // a removed copy of this GameBanana mod comes back: its id (so its kept options and profile places fit
        // again) and all the player made of it
        let back = if target.is_some() || removed.is_empty() || setup.is_some() { None } else {
            // of a page with an outfit and its weapon in two files, each takes back its own
            let at = removed.iter().position(|r| r.name.eq_ignore_ascii_case(&name)).or_else(|| removed.iter().position(|r| !r.files().is_some_and(|f| other_part(f, &src))));
            at.map(|at| removed.remove(at))
        };
        if let Some(r) = &back {
            sidecar.id = r.mod_id.clone();
            keep_part_states(&src, &r.own.parts);
            if let Some(files) = r.files() { crate::paks::code::carry(files, &src); }
        }
        let players = back.as_ref().map(|r| &r.own).or(of_old.as_ref().filter(|_| target.is_some() && setup.is_none()));
        if let Some(own) = players {
            own.details(&mut sidecar);
            own.options(&*lock(db)?, game, &sidecar.id, &src)?;
        }
        // library copies and the variants a merged ini already has go in turned off, with a backup once the mod is in.
        // A mod excluded from automatic fixes goes in as the author shipped it, updates included.
        if !beside && !sidecar.no_auto_fix { renamed = turn_off_extras(&libs, &src, &mut notes); }
        let target = match (target, setup) {
            (Some(t), _) => t,
            // on only when the profile in use lists it, also one picked while it downloaded: somebody else's mod never
            // changes what is on by itself
            (None, Some(s)) => {
                let d = lock(db)?;
                let on = s.profile.is_none() && crate::profiles::wants(&d, game, &s.sidecar.id)?;
                if on && crate::library::get(&d, game, &s.sidecar.id).is_err() { crate::live::forget_place(&d, game, &s.sidecar.id); }
                shared_target(&mods_dir, &group, &name, s, &src, on)
            }
            // a new mod comes in off. With "Turn on new mods" (the default) the UI turns it on right after, with the
            // one-skin rule and an Undo (src/screens/library/afterInstall.ts)
            (None, None) => {
                let parent = mods_dir.join(&group);
                let folder = fitting(&parent, &sanitize_name(&name), &src);
                // a library shows nothing, and what calls it is broken until it is on
                if meta.library.is_some() { unique_child(&parent, &folder) } else { unique_child(&parent, &format!("{DISABLED_PREFIX}{folder}")) }
            }
        };

        let entry = settle_in(db, game, &mods_dir, &src, &target, beside, &mut sidecar, picture(cand), players, &renamed, &mut notes)?;
        if let Some(r) = &back {
            let d = lock(db)?;
            let _ = crate::library::drop_removed(&d, r);
            notes.push(format!("{} came back with the settings", entry.name));
        }
        if let Some(s) = setup {
            apply_setup(db, game, &entry, s, &mut notes);
            if !goes_on.is_empty() { picked.push((entry.id.clone(), goes_on, &s.beside)); }
        }
        installed.push(entry);
    }
    all_placed(db, game, &mut installed, before.as_ref(), &mut notes)?;
    if let Some(h) = &half { update::done(db, game, h); }
    for (id, profiles, beside) in &picked {
        let d = lock(db)?;
        if let Err(e) = crate::profiles::arrived(&d, profiles, id, beside) { notes.push(format!("Couldn't turn on the mods: {e}")); }
    }
    if !picked.is_empty() { read_again(&*lock(db)?, game, &mut installed); }
    crate::devtools::mark_behind(game);
    for b in &nested.broken { notes.push(format!("Couldn't open {b}, so it was left out")); }
    if !fixes.is_empty() { notes.push(format!("This update took out {}, which had gone into the mod. Install it again if you still want it", crate::ini::oxford(&fixes, 3))); }
    Ok(InstallOutcome { installed, needs_choice: None, notes, ..Default::default() })
}

/// Both draw meshes, and none in common: another piece of what the page offers, not another version.
fn other_part(was: &Path, now: &Path) -> bool {
    let (a, b) = (crate::ini::quick_facts(was), crate::ini::quick_facts(now));
    !a.draws.is_empty() && !b.draws.is_empty() && !a.draws.iter().any(|(h, _)| b.draws.iter().any(|(x, _)| x == h)) && !a.active.iter().any(|h| b.active.contains(h))
}

/// The mod of this name that has exactly the files in `dir`, each as its author made it: what gachamod wrote into the inis since doesn't
/// count, nor which of them are off.
fn same_files(d: &crate::db::Db, game: &str, dir: &Path, name: &str) -> Result<Option<ModEntry>> {
    let files = |root: &Path| -> std::collections::BTreeMap<String, PathBuf> {
        all_files(root).into_iter().filter(|f| !is_side_file(root, f))
            .map(|f| (rel_key(root, &f).split('/').map(crate::library::display_folder).collect::<Vec<_>>().join("/").to_lowercase(), f)).collect()
    };
    let new = files(dir);
    let same = |m: &ModEntry| {
        let root = Path::new(&m.path);
        let old = files(root);
        !new.is_empty() && old.len() == new.len() && new.iter().all(|(rel, f)| old.get(rel).is_some_and(|o| {
            if !is_mod_ini(f) { return f.metadata().ok().zip(o.metadata().ok()).is_some_and(|(a, b)| a.len() == b.len()); }
            let (Ok(a), Ok(b)) = (fs::read(f), fs::read(o)) else { return false };
            let b = crate::live::plain(&b).unwrap_or(b);
            a == b || crate::originals::author(d, game, &m.id, &rel_key(root, o), &b).is_some_and(|b| a == b)
        }))
    };
    Ok(crate::library::list(d, game)?.into_iter().find(|m| m.source.is_none() && m.name.eq_ignore_ascii_case(name.trim()) && same(m)))
}

fn turned_off(n: usize, name: &str) -> String { format!("Turned off {} of {name} that change the same things as another part. Switch parts in the mod's details", plural_parts(n)) }

/// The page's picture of a mod: the file that came with the download, or its address when that didn't come.
#[derive(Default)]
struct Picture { file: Option<PathBuf>, url: Option<String> }

impl Picture {
    /// Show the mod in `dir` with it, unless that has a preview.* of its own.
    fn show(&self, dir: &Path, sidecar: &mut Sidecar) {
        if let Some(p) = give_preview(dir, self.file.clone().or_else(|| preview_in(dir)).as_deref()) { sidecar.preview = Some(p); }
        // the picture didn't download: show GameBanana's link until the mod has a preview.* of its own
        if sidecar.preview.is_none() && !has_preview_file(dir) { sidecar.preview = self.url.clone().filter(|u| u.starts_with("https://")); }
    }
}

/// The last steps of one mod: its folder `src` becomes `target` and a mod of the library, with the picture and the keys of the
/// copy it replaces (`own`). `beside`: it is in Mods already, next to where that copy was.
#[allow(clippy::too_many_arguments)]
fn settle_in(db: &crate::db::Shared, game: &str, mods_dir: &Path, src: &Path, target: &Path, beside: bool, sidecar: &mut Sidecar, picture: Picture, own: Option<&Own>, renamed: &[(String, String)], notes: &mut Vec<String>) -> Result<ModEntry> {
    let target = match move_dir(src, target) {
        Ok(()) => target,
        // the update is already in the Mods folder: it stays where it is rather than being lost
        Err(_) if beside => {
            notes.push(format!("Windows didn't let gachamod rename the new copy of {}, so it is in the folder \"{}\"", sidecar.name, name_of(src)));
            src
        }
        Err(e) => return Err(e),
    };
    cut("in place");
    picture.show(target, sidecar);
    let mut entry = {
        let d = lock(db)?;
        match crate::library::add_folder(&d, game, target, Some(sidecar.clone())) {
            Ok(e) => e,
            Err(_) => {
                if sidecar.id.is_empty() { sidecar.id = crate::library::new_id(); }
                crate::library::write_sidecar(target, sidecar)?;
                entry_for(game, mods_dir, target, sidecar)
            }
        }
    };
    cut("listed");
    if let Some(own) = own { entry = own.files(&*lock(db)?, game, entry, notes); }
    if !renamed.is_empty() {
        let label = match renamed { [(one, _)] => format!("Turned off {one} while installing"), many => format!("Turned off {} inis while installing", many.len()) };
        let d = lock(db)?;
        if let Err(e) = crate::backups::take_renamed(&d, game, &entry.id, Path::new(&entry.path), renamed, &label) {
            notes.push(format!("Couldn't keep a backup of the inis turned off in {}: {e}", entry.name));
        }
    }
    Ok(entry)
}

/// The last steps of all the mods that went in together. `was`: how the one an update replaced was.
fn all_placed(db: &crate::db::Shared, game: &str, installed: &mut [ModEntry], was: Option<&crate::model::ModStates>, notes: &mut Vec<String>) -> Result<()> {
    // before the lines for switching in game go in, and before anything turns it on: a mod for an older version of the game
    // is never seen broken when its fix is known
    crate::fixes::at_install(db, game, installed, notes);
    crate::keys::after_install(db, game, installed, notes);
    // an update of a live skin brings an ini without the gate, and with "every character" on a new mod joins its
    // character in the menus
    let joined = { let d = lock(db)?; crate::live::settle(&d, game) };
    if let Some(was) = was {
        if let Err(e) = crate::library::put(&*lock(db)?, game, was) { crate::logs::warn(format!("{game}: couldn't turn an updated mod back on: {e}")); }
    }
    if joined || was.is_some() { read_again(&*lock(db)?, game, installed); }
    Ok(())
}

fn read_again(d: &crate::db::Db, game: &str, installed: &mut [ModEntry]) {
    for e in installed { if let Ok(now) = crate::library::get(d, game, &e.id) { *e = now; } }
}

/// What a test does at a moment of an update: stop it as a crash or a power cut would, or something of the app's meanwhile.
#[cfg(test)]
type Cut = Box<dyn Fn(&'static str)>;
#[cfg(test)]
thread_local! { static CUT: std::cell::RefCell<Option<Cut>> = const { std::cell::RefCell::new(None) }; }
#[cfg(test)]
fn cut(at: &'static str) { CUT.with(|c| if let Some(f) = &*c.borrow() { f(at) }); }
#[cfg(not(test))]
fn cut(_: &'static str) {}

/// Install archives or folders right away, without the queue (the app itself queues local installs so they get
/// progress and the variant picker; this is the same work in one call). Each path is staged and placed.
pub fn install_local(db: &crate::db::Shared, data_dir: &Path, game: &str, paths: &[PathBuf], choose: &[String]) -> Result<InstallOutcome> {
    let _hold = crate::watch::hold(game);
    let mut out = InstallOutcome::default();
    for p in paths {
        let staging = stage_any(data_dir, p)?;
        let stem = if p.is_dir() { name_of(p) } else { p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() };
        let meta = InstallMeta { name: Some(stem), ..Default::default() };
        let o = place(db, data_dir, game, &staging, &meta, choose)?;
        if o.needs_choice.is_some() {
            let _ = remove_scratch(&staging_root(data_dir), &staging);
            return Ok(InstallOutcome { needs_choice: o.needs_choice, installed: out.installed, notes: out.notes, ..Default::default() });
        }
        out.installed.extend(o.installed);
        out.notes.extend(o.notes);
        out.bundle |= o.bundle;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    pub(super) struct Tmp(pub(super) PathBuf);
    impl Tmp {
        pub(super) fn new(tag: &str) -> Tmp {
            let p = std::env::temp_dir().join(format!("gachamod-test-install-{tag}-{}-{}", std::process::id(), crate::library::new_id()));
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn file(&self, rel: &str, body: &str) {
            let p = self.0.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
    }
    impl Drop for Tmp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    fn keys(t: &Tmp) -> Vec<(String, String)> {
        find_roots(&t.0).unwrap().into_iter().map(|c| (c.key, c.label)).collect()
    }

    #[test]
    fn huge_inis_are_not_read_for_outside_files() {
        let t = Tmp::new("hugeini");
        t.file("Roxy/textures/a.dds", "d");
        t.file("Roxy/resources/small.ini", "[TextureOverrideA]\nfilename = ../textures/a.dds\n");
        assert_eq!(outside_files(&t.0.join("Roxy/resources")), [t.0.join("Roxy/textures/a.dds")]);
        fs::remove_file(t.0.join("Roxy/resources/small.ini")).unwrap();
        let big = t.0.join("Roxy/resources/big.ini");
        t.file("Roxy/resources/big.ini", "[TextureOverrideA]\nfilename = ../textures/a.dds\n");
        fs::OpenOptions::new().write(true).open(&big).unwrap().set_len(crate::ini::FULL_MAX + 1).unwrap();
        assert!(outside_files(&t.0.join("Roxy/resources")).is_empty());
    }

    #[test]
    fn plain_mod() {
        let t = Tmp::new("plain");
        t.file("Coca Cola/mod.ini", "[x]");
        t.file("Coca Cola/tex.dds", "d");
        let c = find_roots(&t.0).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].key.as_str(), c[0].label.as_str(), c[0].ini_count, c[0].size), ("Coca Cola", "Coca Cola", 1, 4));
    }

    #[test]
    fn ini_at_the_root() {
        let t = Tmp::new("root");
        t.file("mod.ini", "[x]");
        assert_eq!(keys(&t), [("".to_string(), "Mod".to_string())]);
    }

    #[test]
    fn wrapper_keeps_outer_name_for_generic_inner() {
        let t = Tmp::new("wrap");
        t.file("Ellen Bunny/mod/merged.ini", "[x]");
        t.file("Ellen Bunny/readme.txt", "hi");
        t.file("Ellen Bunny/preview.png", "img");
        let c = find_roots(&t.0).unwrap();
        assert_eq!((c[0].key.as_str(), c[0].label.as_str()), ("Ellen Bunny/mod", "Ellen Bunny"));
        assert!(c[0].preview.as_deref().unwrap().ends_with("preview.png"));
        // a meaningful inner name wins
        let t = Tmp::new("wrap2");
        t.file("Pack/Ellen Maid/merged.ini", "[x]");
        assert_eq!(keys(&t), [("Pack/Ellen Maid".to_string(), "Ellen Maid".to_string())]);
        // the same name twice keeps the outer
        let t = Tmp::new("wrap3");
        t.file("Maid/maid/a.ini", "[x]");
        assert_eq!(keys(&t)[0].1, "Maid");
    }

    #[test]
    fn variants_are_separate_candidates() {
        let t = Tmp::new("var");
        t.file("Ellen/Red/a.ini", "[x]");
        t.file("Ellen/Blue/a.ini", "[x]");
        t.file("Ellen/DISABLED Green/a.ini", "[x]");
        let k = keys(&t);
        assert_eq!(k.len(), 3);
        assert_eq!(k[0], ("Ellen/Blue".to_string(), "Blue".to_string()));
        assert_eq!(k[1].1, "Green");
    }

    #[test]
    fn sub_mods_belong_to_their_mod() {
        let t = Tmp::new("sub");
        t.file("Big/main.ini", "[x]");
        t.file("Big/Hair/hair.ini", "[x]");
        t.file("Big/Body/body.ini", "[x]");
        let c = find_roots(&t.0).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].ini_count, 3);
    }

    #[test]
    fn junk_is_not_a_mod() {
        let t = Tmp::new("junk");
        t.file("desktop.ini", "x");
        t.file("readme.txt", "x");
        t.file("ShaderFixes/x.ini", "x");
        t.file("Images/a.png", "x");
        assert!(keys(&t).is_empty());
        t.file("Real/real.ini", "[x]");
        assert_eq!(keys(&t), [("Real".to_string(), "Real".to_string())]);
    }

    #[test]
    fn shader_fixes_are_found() {
        let t = Tmp::new("shaders");
        t.file("README.txt", "x");
        t.file("ShaderFixes/001acf466fe5dd61-ps_replace.txt", "x");
        t.file("ShaderFixes/001acf466fe5dd61-ps_replace.bin", "x");
        let (files, folders) = fixed_files(&t.0, "ShaderFixes");
        let mut f: Vec<String> = files.into_iter().map(|(_, r)| r).collect();
        f.sort();
        assert_eq!(f, ["001acf466fe5dd61-ps_replace.bin", "001acf466fe5dd61-ps_replace.txt"]);
        assert_eq!(folders, [t.0.join("ShaderFixes")]);
        assert!(is_shader_name("075ae3614d1f9c46-vs_replace.txt"));
        assert!(!is_shader_name("readme.txt"));
        assert!(is_side_file(&t.0, &t.0.join("README.txt")));
        assert!(!is_side_file(&t.0, &t.0.join("tool.dll")));
    }

    #[test]
    fn nested_archive_is_unpacked() {
        let t = Tmp::new("nest");
        let inner = t.0.join("inner.zip");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&inner).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("Jane/jane.ini", o).unwrap();
            z.write_all(b"[x]").unwrap();
            z.finish().unwrap();
        }
        let outer = t.0.join("outer.zip");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&outer).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("readme.txt", o).unwrap();
            z.write_all(b"read me").unwrap();
            z.start_file("Jane Doe.zip", o).unwrap();
            z.write_all(&fs::read(&inner).unwrap()).unwrap();
            z.finish().unwrap();
        }
        let data = t.0.join("data");
        let staging = stage(&data, &outer, &[]).unwrap();
        let c = find_roots(&staging).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].key, "Jane Doe/Jane");
        assert!(!staging.join("Jane Doe.zip").exists());
    }

    fn zip_of(path: &Path, files: &[(&str, Vec<u8>)]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        for (n, b) in files { z.start_file(*n, o).unwrap(); z.write_all(b).unwrap(); }
        z.finish().unwrap();
    }

    #[test]
    fn archives_nest_a_few_levels_but_not_inside_mods() {
        let t = Tmp::new("deep");
        let l3 = t.0.join("l3.zip");
        zip_of(&l3, &[("Deep/deep.ini", b"[x]".to_vec()), ("Deep/spare.zip", b"PK not really".to_vec())]);
        let l2 = t.0.join("l2.zip");
        zip_of(&l2, &[("inner/Level3.zip", fs::read(&l3).unwrap()), ("Side/side.ini", b"[x]".to_vec())]);
        let l1 = t.0.join("l1.zip");
        zip_of(&l1, &[("Level2.zip", fs::read(&l2).unwrap()), ("broken.rar", b"nope".to_vec())]);
        let staging = stage(&t.0.join("data"), &l1, &[]).unwrap();
        let k: Vec<String> = find_roots(&staging).unwrap().into_iter().map(|c| c.key).collect();
        assert_eq!(k, ["Level2/inner/Level3/Deep", "Level2/Side"]);
        // a mod's own zip is its business
        assert!(staging.join("Level2/inner/Level3/Deep/spare.zip").is_file());
        let n = read_nested(&staging);
        assert_eq!(n.origins, ["Level2", "Level2/inner/Level3"]);
        assert_eq!(n.broken, ["broken.rar"]);
    }

    #[test]
    fn a_zip_of_mods_installs_each_on_its_own() {
        let t = Tmp::new("bundle");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let ellen = t.0.join("e.zip");
        zip_of(&ellen, &[("Red/a.ini", b"[x]".to_vec()), ("Blue/a.ini", b"[x]".to_vec())]);
        let jane = t.0.join("j.zip");
        zip_of(&jane, &[("JaneDoe Maid/j.ini", b"[x]".to_vec())]);
        let outer = t.0.join("pack.zip");
        zip_of(&outer, &[("pack/Ellen Bunny.zip", fs::read(&ellen).unwrap()), ("pack/Jane Maid.zip", fs::read(&jane).unwrap()), ("pack/readme.txt", b"hi".to_vec())]);
        let o = install_local(&db, &data, "zzz", std::slice::from_ref(&outer), &[]).unwrap();
        assert!(o.bundle && o.needs_choice.is_none());
        let names: Vec<(String, Option<String>)> = o.installed.iter().map(|m| (m.name.clone(), m.character.clone())).collect();
        // Ellen's two folders are the parts of one mod, named after its archive
        assert_eq!(names, [("Ellen Bunny".to_string(), Some("Ellen Joe".to_string())), ("JaneDoe Maid".to_string(), Some("Jane Doe".to_string()))]);
        assert!(mods.join("Ellen Joe/DISABLED Ellen Bunny").is_dir());
        assert!(mods.join("Jane Doe/DISABLED JaneDoe Maid/j.ini").is_file());

        // the steps name each inner archive and each mod as it goes in
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::<InstallProgress>::new()));
        let s2 = seen.clone();
        with_progress(InstallProgress::default(), move |p| s2.borrow_mut().push(p.clone()), || install_local(&db, &data, "zzz", std::slice::from_ref(&outer), &[]).unwrap());
        let seen = seen.borrow();
        assert!(seen.iter().any(|p| p.step == "Unpacking Ellen Bunny.zip (1 of 2)"));
        let last = seen.last().unwrap();
        assert_eq!((last.mods.len(), last.placed), (2, 2));
    }

    #[test]
    fn the_same_file_once_more_says_the_mod_is_here() {
        let t = Tmp::new("twice");
        let (mods, data) = (t.0.join("Mods"), t.0.join("data"));
        let db = test_db(&mods);
        let ini = b"[TextureOverrideCoat]\nhash = 0011aabb\nib = ResourceCoat\n[ResourceCoat]\nfilename = Coat.ib\n[KeySwap]\nkey = VK_F6\ntype = cycle\n$coat = 0,1\n".to_vec();
        let (z, z2) = (t.0.join("Coat.zip"), t.0.join("new/Coat.zip"));
        zip_of(&z, &[("Coat/coat.ini", ini.clone()), ("Coat/Coat.ib", b"xyz".to_vec()), ("readme.txt", b"hello".to_vec())]);
        fs::create_dir_all(z2.parent().unwrap()).unwrap();
        zip_of(&z2, &[("Coat/coat.ini", ini.clone()), ("Coat/Coat.ib", b"another".to_vec())]);
        let put = |z: &Path| install_local(&db, &data, "zzz", &[z.to_path_buf()], &[]).unwrap();
        let first = put(&z).installed.remove(0);
        // also with a key the player changed, and turned on
        let target: crate::keys::KeyTarget = serde_json::from_value(serde_json::json!({ "ini": "coat.ini", "section": "KeySwap", "field": "key", "index": 0 })).unwrap();
        crate::keys::rebind(&db.lock().unwrap(), "zzz", &first.id, &target, "VK_F8").unwrap();
        crate::library::set_enabled(&db.lock().unwrap(), "zzz", &[first.id.clone()], true).unwrap();
        // and with gachamod's lines for switching in the running game
        let at = Path::new(&crate::library::get(&db.lock().unwrap(), "zzz", &first.id).unwrap().path).join("coat.ini");
        fs::write(&at, crate::live::wrap(&fs::read_to_string(&at).unwrap(), 1, 1).unwrap().unwrap()).unwrap();
        let meta = InstallMeta { name: Some("Coat".into()), ..Default::default() };
        let o = place(&db, &data, "zzz", &stage_any(&data, &z).unwrap(), &meta, &[]).unwrap();
        assert!(o.here && o.installed.is_empty() && o.replaced_in.as_ref().is_some_and(|m| m.id == first.id), "{o:?}");
        assert_eq!(o.notes, ["Coat is in Mods already, with the same files"]);
        // when the player says so, or when the author changed something, it goes in
        let again = InstallMeta { again: true, ..meta.clone() };
        assert_eq!(place(&db, &data, "zzz", &stage_any(&data, &z).unwrap(), &again, &[]).unwrap().installed.len(), 1);
        assert_eq!(put(&z2).installed.len(), 1);
        assert_eq!(crate::library::list(&db.lock().unwrap(), "zzz").unwrap().len(), 3);
    }

    #[test]
    fn variants_of_one_mod_still_ask() {
        let t = Tmp::new("notbundle");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let z = t.0.join("v.zip");
        zip_of(&z, &[("Ellen/Red/a.ini", b"[x]".to_vec()), ("Ellen/Blue/a.ini", b"[x]".to_vec())]);
        let o = install_local(&db, &data, "zzz", std::slice::from_ref(&z), &[]).unwrap();
        assert!(!o.bundle);
        assert_eq!(o.needs_choice.unwrap().len(), 2);
    }

    #[test]
    fn names_are_safe_on_windows() {
        assert_eq!(sanitize_name("Ellen: Bunny?"), "Ellen Bunny");
        assert_eq!(sanitize_name("  dots... "), "dots");
        assert_eq!(sanitize_name("CON"), "CON_");
        assert_eq!(sanitize_name("com1.txt"), "com1.txt_");
        assert_eq!(sanitize_name("COM0"), "COM0");
        assert_eq!(sanitize_name("LPT9"), "LPT9_");
        assert_eq!(sanitize_name("a\u{7}b/c"), "abc");
        assert_eq!(sanitize_name("???"), "Mod");
        assert_eq!(sanitize_name(&"x".repeat(200)).len(), 80);
        assert_eq!(sanitize_name("Console"), "Console");
    }

    #[test]
    fn clashes_get_a_number() {
        let t = Tmp::new("clash");
        fs::create_dir_all(t.0.join("Coca Cola")).unwrap();
        fs::create_dir_all(t.0.join("DISABLED Pink")).unwrap();
        assert_eq!(name_of(&unique_child(&t.0, "coca cola")), "coca cola (2)");
        assert_eq!(name_of(&unique_child(&t.0, "Pink")), "Pink (2)");
        assert_eq!(name_of(&unique_child(&t.0, "Other")), "Other");
    }

    pub(super) fn test_db(mods: &Path) -> crate::db::Shared {
        // a saved Mods folder that isn't on disk is an error now, so the test makes it like setup would
        fs::create_dir_all(mods).unwrap();
        let db = crate::db::Db::memory().unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        std::sync::Arc::new(std::sync::Mutex::new(db))
    }

    #[test]
    fn files_without_an_ini_still_install() {
        let t = Tmp::new("noini");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let meta = InstallMeta { name: Some("Remover".into()), ..Default::default() };

        // shader fixes only: they go to the loader's ShaderFixes, nothing lands in Mods
        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("ShaderFixes")).unwrap();
        fs::write(staging.join("README.txt"), "x").unwrap();
        fs::write(staging.join("ShaderFixes/001acf466fe5dd61-ps_replace.txt"), "a").unwrap();
        fs::write(staging.join("ShaderFixes/001acf466fe5dd61-ps_replace.bin"), "b").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert!(o.installed.is_empty() && o.elsewhere.is_none());
        assert!(t.0.join("ShaderFixes/001acf466fe5dd61-ps_replace.bin").is_file());
        assert!(o.notes[0].starts_with("Added 1 shader fix"));

        // BufferValues files go to Mods/BufferValues
        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("Fix/BufferValues")).unwrap();
        fs::write(staging.join("Fix/BufferValues/FixDash.ini"), "[x]").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert!(mods.join("BufferValues/FixDash.ini").is_file());
        assert!(o.installed.is_empty());

        // the loader's own file: it stays out of Mods, and the line names it
        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("Tool")).unwrap();
        fs::write(staging.join("Tool/d3d11.dll"), "x").unwrap();
        fs::write(staging.join("Tool/readme.txt"), "x").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert!(o.installed.is_empty() && o.elsewhere.as_deref().is_some_and(|u| u.contains("d3d11.dll")));
    }

    #[test]
    fn a_blender_file_is_no_mod() {
        let t = Tmp::new("blend");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let meta = InstallMeta { name: Some("Enhanced Xingqiu".into()), ..Default::default() };

        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("Xingqiu/textures")).unwrap();
        fs::write(staging.join("Xingqiu/Xingqiu.blend"), "x").unwrap();
        fs::write(staging.join("Xingqiu/textures/body.png"), "x").unwrap();
        fs::write(staging.join("Xingqiu/readme.txt"), "x").unwrap();
        assert!(!holds_a_mod("zzz", &staging));
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert!(o.elsewhere.is_some_and(|l| l.contains("files for editing the mod")));
        assert!(fs::read_dir(&mods).unwrap().next().is_none(), "nothing lands in Mods");

        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("Xingqiu")).unwrap();
        fs::write(staging.join("Xingqiu/Xingqiu.blend"), "x").unwrap();
        fs::write(staging.join("Xingqiu/Xingqiu.ini"), "[TextureOverrideXingqiu]").unwrap();
        assert!(holds_a_mod("zzz", &staging), "a .blend next to an ini is still a mod");

        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("ShaderFixes")).unwrap();
        fs::write(staging.join("ShaderFixes/001acf466fe5dd61-ps_replace.txt"), "a").unwrap();
        assert!(holds_a_mod("zzz", &staging), "shader fixes have their own place");
    }

    #[test]
    fn place_one_and_variants() {
        let t = Tmp::new("place");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let meta = InstallMeta { name: Some("Coca Cola".into()), character: Some("Ellen Joe".into()), ..Default::default() };

        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("wrap/mod")).unwrap();
        fs::write(staging.join("wrap/mod/a.ini"), "[x]").unwrap();
        fs::write(staging.join(format!("{PREVIEW_STEM}.jpg")), "img").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert_eq!(o.installed.len(), 1);
        // a new mod comes in off
        let dir = mods.join("Ellen Joe/DISABLED Coca Cola");
        assert!(dir.join("a.ini").is_file());
        assert!(!o.installed[0].enabled);
        assert!(dir.join("preview.jpg").is_file());
        assert!(dir.join(crate::model::SIDECAR_FILE).is_file());
        assert!(!staging.exists());

        // two variants and an icon: asks first, keeps staging, then installs them as one mod with parts. Red draws
        // the same thing as Blue, so it starts off; the icon stays on
        let staging = new_staging(&data).unwrap();
        for (v, hash) in [("Red", "aaaa1111"), ("Blue", "aaaa1111"), ("Icon", "bbbb2222")] {
            fs::create_dir_all(staging.join(v)).unwrap();
            fs::write(staging.join(v).join("a.ini"), format!("[TextureOverride{v}]
hash = {hash}
this = Resource{v}
")).unwrap();
        }
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        let c = o.needs_choice.unwrap();
        assert_eq!(c.len(), 3);
        assert!(staging.exists());
        let keys: Vec<String> = c.iter().map(|c| c.key.clone()).collect();
        let o = place(&db, &data, "zzz", &staging, &meta, &keys).unwrap();
        assert_eq!(o.installed.len(), 1);
        let dir = mods.join("Ellen Joe/DISABLED Coca Cola (2)");
        assert!(dir.join("Blue/a.ini").is_file());
        assert!(dir.join("DISABLED Red/a.ini").is_file());
        assert!(dir.join("Icon/a.ini").is_file());
        assert_eq!(o.installed[0].ini_count, 2);
        assert_eq!(o.notes.len(), 1, "{:?}", o.notes);
        assert!(!staging.exists());

        // each part switches on and off from the library
        let d = db.lock().unwrap();
        let id = o.installed[0].id.clone();
        let parts = crate::library::parts(&d, "zzz", &id).unwrap();
        let names: Vec<(&str, bool)> = parts.iter().map(|p| (p.name.as_str(), p.enabled)).collect();
        assert_eq!(names, [("Blue", true), ("Icon", true), ("Red", false)]);
        let e = crate::library::set_part(&d, "zzz", &id, "DISABLED Red", true).unwrap();
        assert!(dir.join("Red/a.ini").is_file());
        assert_eq!(e.ini_count, 3);
        let e = crate::library::set_part(&d, "zzz", &id, "Icon", false).unwrap();
        assert!(dir.join("DISABLED Icon/a.ini").is_file());
        assert_eq!(e.ini_count, 2);
        assert!(!e.enabled);
    }

    #[test]
    fn parts_bring_the_folder_they_share() {
        let t = Tmp::new("shared");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let meta = InstallMeta { name: Some("Jack-O' Valentine".into()), character: Some("Ju Fufu".into()), ..Default::default() };
        // pack/{outfit, weapon, icons} each with an ini, and pack/textures that outfit and weapon load from
        let staging = new_staging(&data).unwrap();
        let pack = staging.join("pack");
        for (v, hash) in [("outfit", "aaaa1111"), ("weapon", "bbbb2222"), ("icons", "cccc3333")] {
            fs::create_dir_all(pack.join(v)).unwrap();
            let tex = if v == "icons" { String::new() } else { format!("[Resource{v}]\nfilename = ../textures/{v}.dds\n") };
            fs::write(pack.join(v).join("a.ini"), format!("[TextureOverride{v}]\nhash = {hash}\nps-t0 = Resource{v}\n{tex}")).unwrap();
        }
        fs::create_dir_all(pack.join("textures")).unwrap();
        for v in ["outfit", "weapon"] { fs::write(pack.join(format!("textures/{v}.dds")), "dds").unwrap(); }
        let keys: Vec<String> = find_roots(&staging).unwrap().into_iter().map(|c| c.key).collect();
        assert_eq!(keys.len(), 3, "{keys:?}");
        let o = place(&db, &data, "zzz", &staging, &meta, &keys).unwrap();
        assert_eq!(o.installed.len(), 1);
        let dir = PathBuf::from(&o.installed[0].path);
        assert!(dir.join("outfit/a.ini").is_file());
        assert!(dir.join("textures/outfit.dds").is_file(), "{:?}", fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
        assert!(dir.join("textures/weapon.dds").is_file());
        // the paths still reach the textures: nothing is missing
        assert!(crate::ini::lint_dir_for_test(&dir).iter().all(|p| p.kind != "missing_file"));

        // one part picked on its own still brings the folder it loads from
        let staging = new_staging(&data).unwrap();
        let pack = staging.join("pack");
        for v in ["outfit", "icons"] {
            fs::create_dir_all(pack.join(v)).unwrap();
            fs::write(pack.join(v).join("a.ini"), format!("[TextureOverride{v}]\nhash = 1234{v}\nps-t0 = ResourceT\n[ResourceT]\nfilename = ../textures/{v}.dds\n")).unwrap();
        }
        fs::create_dir_all(pack.join("textures")).unwrap();
        fs::write(pack.join("textures/outfit.dds"), "dds").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &["pack/outfit".to_string()]).unwrap();
        let dir = PathBuf::from(&o.installed[0].path);
        assert!(dir.join("textures/outfit.dds").is_file());
        assert!(!dir.join("icons").exists());
    }

    #[test]
    fn update_keeps_the_installed_parts() {
        let t = Tmp::new("updparts");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let meta = InstallMeta { name: Some("Coca Cola".into()), character: Some("Ellen Joe".into()), ..Default::default() };
        let stage = |names: &[&str]| {
            let s = new_staging(&data).unwrap();
            for (i, v) in names.iter().enumerate() {
                fs::create_dir_all(s.join(v)).unwrap();
                fs::write(s.join(v).join("a.ini"), format!("[TextureOverride{v}]\nhash = {i:08}\n")).unwrap();
            }
            s
        };
        let pick = |s: &Path, m: &InstallMeta, want: &[&str]| {
            let c = place(&db, &data, "zzz", s, m, &[]).unwrap().needs_choice.unwrap();
            let keys: Vec<String> = c.iter().filter(|c| want.contains(&c.label.as_str())).map(|c| c.key.clone()).collect();
            place(&db, &data, "zzz", s, m, &keys).unwrap().installed.remove(0)
        };

        // two of three parts as one mod: the update brings the same two, no question
        let one = pick(&stage(&["Red", "Blue", "Icon"]), &meta, &["Red", "Icon"]);
        let upd = InstallMeta { replaces: Some(one.id.clone()), ..meta.clone() };
        let o = place(&db, &data, "zzz", &stage(&["Red", "Blue", "Icon"]), &upd, &[]).unwrap();
        assert!(o.needs_choice.is_none());
        let names: Vec<String> = { let d = db.lock().unwrap(); crate::library::parts(&d, "zzz", &one.id).unwrap().into_iter().map(|p| p.name).collect() };
        assert_eq!(names, ["Icon", "Red"]);
        // a part gone from the archive: asks again
        let upd = InstallMeta { replaces: Some(one.id.clone()), ..meta.clone() };
        assert!(place(&db, &data, "zzz", &stage(&["Blue", "Icon", "Green"]), &upd, &[]).unwrap().needs_choice.is_some());

        // one picked folder: the update takes the same folder
        let single = pick(&stage(&["Red", "Blue"]), &meta, &["Blue"]);
        let upd = InstallMeta { replaces: Some(single.id.clone()), ..meta.clone() };
        let o = place(&db, &data, "zzz", &stage(&["Red", "Blue"]), &upd, &[]).unwrap();
        assert!(o.needs_choice.is_none());
        let sc = crate::library::read_sidecar(Path::new(&o.installed[0].path)).unwrap();
        assert_eq!(sc.variant.as_deref(), Some("Blue"));
    }

    /// An update of a mod that another manager kept as one, with its variants in folders of their own: it goes in once,
    /// in the place of all of them, and brings the same variants without a question.
    #[test]
    fn an_update_of_a_mod_another_manager_kept_goes_in_once() {
        let t = Tmp::new("updkept");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let ini = |v: &str| format!("[TextureOverride{v}]\nhash = 0011aabb\n");
        // the folder of the archive around them, as managers unpack it
        for (v, folder) in [("Day", "Day"), ("Night", "DISABLED_Night")] {
            let d = mods.join("Ellen Joe/Pack/Season pack v1").join(folder);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("a.ini"), ini(v)).unwrap();
        }
        fs::write(mods.join("Ellen Joe/Pack/mod.json"), r#"{"id":"x","location":"D:/x","modName":"Season pack","url":"https://gamebanana.com/mods/77","tags":["mine"]}"#).unwrap();
        let had = crate::library::scan(&db, "zzz").unwrap();
        assert_eq!((had.len(), had[0].name.as_str(), had[0].source.as_ref().map(|s| s.mod_id)), (1, "Season pack", Some(77)));

        let staged = new_staging(&data).unwrap();
        for v in ["Day", "Night", "Dusk"] {
            fs::create_dir_all(staged.join("Season pack v2").join(v)).unwrap();
            fs::write(staged.join("Season pack v2").join(v).join("a.ini"), ini(v)).unwrap();
        }
        let source = ModSource { site: "gamebanana".into(), mod_id: 77, file_id: Some(5), ..Default::default() };
        let meta = InstallMeta { name: Some("Season Pack [Updated]".into()), character: Some("Ellen Joe".into()), source: Some(source), replaces: Some(had[0].id.clone()), ..Default::default() };
        let o = place(&db, &data, "zzz", &staged, &meta, &[]).unwrap();
        assert!(o.needs_choice.is_none());
        let now = crate::library::scan(&db, "zzz").unwrap();
        assert_eq!(now.len(), 1);
        assert_eq!((&now[0].id, now[0].name.as_str(), &now[0].tags, now[0].enabled, now[0].rel_path.as_str()), (&had[0].id, "Season pack", &had[0].tags, true, "Ellen Joe/Pack"));
        assert_eq!(now[0].source.as_ref().and_then(|s| s.file_id), Some(5));
        let parts: Vec<(String, bool)> = crate::library::parts(&db.lock().unwrap(), "zzz", &now[0].id).unwrap().into_iter().map(|p| (p.name, p.enabled)).collect();
        assert_eq!(parts, [("Day".to_string(), true), ("Night".to_string(), false)]);
    }

    #[test]
    fn a_download_joins_every_character() {
        let t = Tmp::new("liveall");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let ini = "[TextureOverrideBody]\nhash = 0011aabb\nib = ResourceIB\ndrawindexed = auto\n";
        fs::create_dir_all(mods.join("Ellen Joe/Maid")).unwrap();
        fs::write(mods.join("Ellen Joe/Maid/mod.ini"), ini).unwrap();
        crate::library::scan(&db, "zzz").unwrap();
        crate::live::set_all(&db.lock().unwrap(), "zzz", true).unwrap();
        // a character with no mods yet, and one more skin for Ellen
        for (name, character) in [("Office", "Velina Airgid"), ("Bunny", "Ellen Joe")] {
            let staging = new_staging(&data).unwrap();
            fs::write(staging.join("mod.ini"), ini.replace("0011aabb", if name == "Office" { "22334455" } else { "0011aabb" })).unwrap();
            let meta = InstallMeta { name: Some(name.into()), character: Some(character.into()), ..Default::default() };
            place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        }
        let d = db.lock().unwrap();
        let info = crate::live::info(&d, "zzz").unwrap();
        let mut sizes: Vec<usize> = info.groups.iter().map(|g| g.mods.len()).collect();
        sizes.sort();
        assert_eq!(sizes, [1, 2]);
    }

    #[test]
    fn old_split_installs_are_combined() {
        let t = Tmp::new("merge");
        let mods = t.0.join("Mods");
        let db = test_db(&mods);
        let src = crate::model::ModSource { site: "gamebanana".into(), mod_id: 7, file_id: Some(9), ..Default::default() };
        // what an older version made: one mod per folder, the icon turned off by the one-skin rule
        for (folder, label, hash) in [("Yum - Main", "Main", "aaaa1111"), ("DISABLED Yum - Icon", "Icon", "bbbb2222")] {
            let dir = mods.join("Anby").join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("a.ini"), format!("[TextureOverride{label}]
hash = {hash}
")).unwrap();
            fs::write(dir.join("preview.jpg"), "img").unwrap();
            let sc = Sidecar { format: 1, name: format!("Yum - {label}"), source: Some(src.clone()), variant: Some(label.into()), preview: Some("preview.jpg".into()), ..Default::default() };
            let d = db.lock().unwrap();
            crate::library::add_folder(&d, "zzz", &dir, Some(sc)).unwrap();
        }
        let list = crate::library::scan(&db, "zzz").unwrap();
        assert_eq!(list.len(), 1, "{list:?}");
        let m = &list[0];
        assert_eq!(m.name, "Yum");
        assert!(m.enabled);
        assert_eq!(m.ini_count, 2);
        let top = mods.join("Anby/Yum");
        assert!(top.join("Main/a.ini").is_file());
        assert!(top.join("Icon/a.ini").is_file());
        assert!(top.join("preview.jpg").is_file());
        assert!(!top.join("Main").join(crate::model::SIDECAR_FILE).exists());
        // only once
        assert_eq!(crate::library::scan(&db, "zzz").unwrap().len(), 1);
    }

    // ── previews and reinstalls (the "Velina" case: a texture jpg was taken as the preview) ──

    fn gb_meta(gb: u64) -> InstallMeta {
        InstallMeta {
            name: Some("Velina Maid".into()), character: Some("Velina Airgid".into()),
            source: Some(crate::model::ModSource { site: "gamebanana".into(), mod_id: gb, url: format!("https://gamebanana.com/mods/{gb}"), ..Default::default() }),
            preview_url: Some("https://images.gamebanana.com/img/ss/mods/velina.jpg".into()),
            ..Default::default()
        }
    }

    /// A mod whose only images are textures: one the ini loads, one named like a texture, one in a Textures folder.
    fn velina_staging(data: &Path, downloaded: bool) -> PathBuf {
        let s = new_staging(data).unwrap();
        let m = s.join("Velina Maid");
        fs::create_dir_all(m.join("Textures")).unwrap();
        fs::write(m.join("Velina.ini"), "[TextureOverrideBody]\nhash = 0011aabb\n[ResourceBody]\nfilename = VelinaBody.jpg\n[ResourceHair]\nfilename = Textures\\Hair.png\n").unwrap();
        fs::write(m.join("VelinaBody.jpg"), "texture").unwrap();
        fs::write(m.join("Velina_Diffuse.png"), "texture").unwrap();
        fs::write(m.join("Textures/Hair.png"), "texture").unwrap();
        if downloaded { fs::write(s.join(format!("{PREVIEW_STEM}.jpg")), "gb picture").unwrap(); }
        s
    }

    #[test]
    fn gamebanana_picture_beats_textures() {
        let t = Tmp::new("velina");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);

        let staging = velina_staging(&data, true);
        assert_eq!(find_roots(&staging).unwrap()[0].preview, None, "a texture is never a candidate's preview");
        let o = place(&db, &data, "zzz", &staging, &gb_meta(900001), &[]).unwrap();
        let dir = mods.join("Velina Airgid/DISABLED Velina Maid");
        assert_eq!(fs::read_to_string(dir.join("preview.jpg")).unwrap(), "gb picture");
        assert!(o.installed[0].preview.as_deref().unwrap().ends_with("preview.jpg"));

        // the picture didn't download: GameBanana's link shows instead of a texture
        let staging = velina_staging(&data, false);
        let mut meta = gb_meta(900002);
        meta.name = Some("Velina Two".into());
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert_eq!(o.installed[0].preview.as_deref(), Some("https://images.gamebanana.com/img/ss/mods/velina.jpg"));

        // a local mod with only textures has no preview at all
        let staging = velina_staging(&data, false);
        let o = place(&db, &data, "zzz", &staging, &InstallMeta { name: Some("Velina Local".into()), ..Default::default() }, &[]).unwrap();
        assert_eq!(o.installed[0].preview, None);
        assert_eq!(crate::library::scan(&db, "zzz").unwrap().iter().find(|m| m.name == "Velina Local").unwrap().preview, None);
    }

    #[test]
    fn reinstall_brings_back_settings() {
        use crate::{ini, library, profiles};
        let t = Tmp::new("reinstall");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let first = place(&db, &data, "zzz", &velina_staging(&data, true), &gb_meta(900001), &[]).unwrap().installed.remove(0);
        let id = first.id.clone();
        let beach = {
            let d = db.lock().unwrap();
            // it comes in off; the user turns it on and sets an option
            let first = library::set_enabled(&d, "zzz", std::slice::from_ref(&id), true).unwrap().changed.remove(0);
            library::update_meta(&d, "zzz", &id, &library::MetaPatch {
                name: Some("My Velina".into()), tags: Some(vec!["maid".into()]), favorite: Some(true), ..Default::default()
            }).unwrap();
            ini::set_user_vars(&t.0, &first.rel_path, &[ini::VarValue { ini: "Velina.ini".into(), var: "swapvar".into(), value: "2".into() }]).unwrap();
            profiles::list(&d, "zzz").unwrap();
            let beach = profiles::create(&d, "zzz", "Beach", None).unwrap();
            library::remove(&d, &data, "zzz", std::slice::from_ref(&id), "removed").unwrap();
            // past Undo's time the files go at 0 days; the details move to the archive
            d.set_setting("trash.days", "0").unwrap();
            d.conn.execute("UPDATE trash SET removed_at = removed_at - 1000", []).unwrap();
            let a = library::archive_list(&d, Some("zzz")).unwrap();
            assert_eq!(a.len(), 1);
            assert!(a[0].key.starts_with('a') && a[0].files_until.is_none() && a[0].has_options && a[0].favorite);
            assert_eq!(a[0].tags, vec!["maid".to_string()]);
            assert!(a[0].preview.as_deref().is_some_and(|p| Path::new(p).is_file() && p.contains("archive")), "{:?}", a[0].preview);
            assert!(library::trash_list(&d, "zzz").unwrap().is_empty());
            beach
        };

        // the same GameBanana mod again: same id, its details, options and profile places
        let back = place(&db, &data, "zzz", &velina_staging(&data, true), &gb_meta(900001), &[]).unwrap().installed.remove(0);
        assert_eq!((back.id.as_str(), back.name.as_str(), back.favorite), (id.as_str(), "My Velina", true));
        assert_eq!(back.tags, vec!["maid".to_string()]);
        {
            let d = db.lock().unwrap();
            assert!(library::archive_list(&d, None).unwrap().is_empty());
            // it comes back off, and its options return when it is turned on
            assert!(!back.enabled);
            let on = library::set_enabled(&d, "zzz", std::slice::from_ref(&id), true).unwrap().changed.remove(0);
            assert_eq!(ini::user_vars(&t.0, &on.rel_path).unwrap()[0].value, "2");
            assert!(profiles::members(&d, beach.id).unwrap().contains(&id));

            // from the trash (files still there) by GameBanana id too
            d.set_setting("trash.days", "14").unwrap();
            library::remove(&d, &data, "zzz", std::slice::from_ref(&id), "removed").unwrap();
            let a = library::archive_list(&d, Some("zzz")).unwrap();
            assert!(a[0].key.starts_with('t') && a[0].files_until.is_some());
        }
        let again = place(&db, &data, "zzz", &velina_staging(&data, true), &gb_meta(900001), &[]).unwrap().installed.remove(0);
        assert_eq!(again.id, id);
        let d = db.lock().unwrap();
        assert!(library::archive_list(&d, Some("zzz")).unwrap().is_empty());
        assert!(!data.join("trash/zzz").read_dir().is_ok_and(|mut r| r.next().is_some()), "the old copy's files went");

        // forgetting drops the kept values and profile places
        library::remove(&d, &data, "zzz", std::slice::from_ref(&id), "removed").unwrap();
        let key = library::archive_list(&d, None).unwrap()[0].key.clone();
        assert_eq!(library::archive_forget(&d, &[key], false).unwrap(), 1);
        assert!(library::archive_list(&d, None).unwrap().is_empty());
        assert!(!profiles::snapshot(&d, beach.id).unwrap().mods.iter().any(|m| m.mod_id == id));
    }

    #[test]
    fn ini_one_folder_down_keeps_its_neighbours() {
        // RoxyOveralls/{resources/Roxy.ini, toggles/, textures/}: the ini loads ../toggles, so the mod is RoxyOveralls
        let t = Tmp::new("roxy");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        let staging = new_staging(&data).unwrap();
        let top = staging.join("RoxyOveralls");
        fs::create_dir_all(top.join("resources")).unwrap();
        fs::create_dir_all(top.join("toggles")).unwrap();
        fs::write(top.join("resources/Roxy.ini"), "[ResourceMenu]\nfilename = ../toggles/Menu.dds\n[CustomShaderMenu]\nvs = ..\\toggles\\draw_2d.hlsl\n").unwrap();
        fs::write(top.join("toggles/Menu.dds"), "dds").unwrap();
        fs::write(top.join("toggles/draw_2d.hlsl"), "hlsl").unwrap();
        let c = find_roots(&staging).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].key, "RoxyOveralls");
        let meta = InstallMeta { name: Some("Roxy - Overalls".into()), ..Default::default() };
        place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        let dir = mods.join("Other/DISABLED Roxy - Overalls");
        assert!(dir.join("resources/Roxy.ini").is_file());
        assert!(dir.join("toggles/Menu.dds").is_file());

        // a plain wrapper still unwraps
        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("Outer/Inner")).unwrap();
        fs::create_dir_all(staging.join("Outer/extra")).unwrap();
        fs::write(staging.join("Outer/Inner/a.ini"), "[ResourceA]\nfilename = a.dds\n").unwrap();
        assert_eq!(find_roots(&staging).unwrap()[0].key, "Outer/Inner");
    }

    #[test]
    fn local_folder_is_copied_not_moved() {
        let t = Tmp::new("local");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        t.file("mine/Burnice Swim/b.ini", "[x]");
        let o = install_local(&db, &data, "zzz", &[t.0.join("mine/Burnice Swim")], &[]).unwrap();
        assert_eq!(o.installed.len(), 1);
        assert!(t.0.join("mine/Burnice Swim/b.ini").is_file());
        assert!(mods.join("Other/DISABLED Burnice Swim/b.ini").is_file());
    }

    #[test]
    fn moves_never_replace_or_merge() {
        let t = Tmp::new("move");
        t.file("a/x.ini", "new");
        t.file("b/x.ini", "old");
        t.file("b/keep.dds", "keep");
        let e = move_dir(&t.0.join("a"), &t.0.join("b")).unwrap_err();
        assert!(e.to_string().contains("already there"), "{e}");
        assert_eq!(fs::read_to_string(t.0.join("b/x.ini")).unwrap(), "old");
        assert!(t.0.join("b/keep.dds").is_file() && t.0.join("a/x.ini").is_file());
        // a file in the way stays too
        t.file("c", "file");
        assert!(move_dir(&t.0.join("a"), &t.0.join("c")).is_err());
        assert_eq!(fs::read_to_string(t.0.join("c")).unwrap(), "file");
        // an empty folder is taken over, and a free name just works
        fs::create_dir_all(t.0.join("empty")).unwrap();
        move_dir(&t.0.join("a"), &t.0.join("empty")).unwrap();
        assert!(t.0.join("empty/x.ini").is_file() && !t.0.join("a").exists());
        move_dir(&t.0.join("empty"), &t.0.join("deep/er/d")).unwrap();
        assert!(t.0.join("deep/er/d/x.ini").is_file());
        // only the case changes
        move_dir(&t.0.join("deep/er/d"), &t.0.join("deep/er/D")).unwrap();
        assert!(t.0.join("deep/er/D/x.ini").is_file());
        assert!(fs::read_dir(t.0.join("deep/er")).unwrap().flatten().any(|e| e.file_name() == "D"));
        assert!(move_dir(&t.0.join("missing"), &t.0.join("z")).is_err());
    }

    #[test]
    fn a_copy_to_another_drive_is_checked_first() {
        let t = Tmp::new("across");
        t.file("src/a.ini", "[x]");
        t.file("src/sub/b.dds", "bytes");
        copy_across(&t.0.join("src"), &t.0.join("dst")).unwrap();
        assert!(!t.0.join("src").exists());
        assert_eq!(fs::read_to_string(t.0.join("dst/sub/b.dds")).unwrap(), "bytes");
        // a taken name stops it before anything is copied or removed
        t.file("src2/a.ini", "[y]");
        assert!(copy_across(&t.0.join("src2"), &t.0.join("dst")).is_err());
        assert!(t.0.join("src2/a.ini").is_file());
        assert_eq!(fs::read_to_string(t.0.join("dst/a.ini")).unwrap(), "[x]");
    }

    #[test]
    fn scratch_removal_stays_inside() {
        let t = Tmp::new("scratch");
        let root = t.0.join("data/staging");
        t.file("data/staging/1/a.txt", "x");
        t.file("data/keep.txt", "keep");
        t.file("outside/b.txt", "keep");
        assert!(strictly_inside(&root, &root.join("1")));
        assert!(!strictly_inside(&root, &root));
        assert!(!strictly_inside(&root, &t.0.join("data")));
        assert!(!strictly_inside(&root, &root.join("1/../..")));
        assert!(!strictly_inside(&root, &root.join("..").join("keep.txt")));
        assert!(remove_scratch(&root, &t.0.join("data")).is_err());
        assert!(remove_scratch(&root, &t.0.join("outside")).is_err());
        assert!(remove_scratch(&root, &root).is_err());
        assert!(t.0.join("data/keep.txt").is_file() && t.0.join("outside/b.txt").is_file());
        remove_scratch(&root, &root.join("1")).unwrap();
        assert!(!root.join("1").exists() && root.is_dir());
        remove_scratch(&root, &root.join("gone")).unwrap();
        // a junction inside staging is removed, never what it points to
        #[cfg(windows)]
        {
            let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(root.join("j")).arg(t.0.join("outside"))
                .output().is_ok_and(|o| o.status.success());
            if made {
                assert!(!strictly_inside(&root, &root.join("j").join("b.txt")));
                assert!(remove_scratch(&root, &root.join("j").join("b.txt")).is_err());
                remove_scratch(&root, &root.join("j")).unwrap();
                assert!(!root.join("j").exists());
                assert!(t.0.join("outside/b.txt").is_file());
            }
        }
    }

    #[test]
    fn place_takes_only_staging_folders() {
        let t = Tmp::new("notstaging");
        let mods = t.0.join("Mods");
        let data = t.0.join("data");
        let db = test_db(&mods);
        t.file("mine/Mod/a.ini", "[x]");
        let e = place(&db, &data, "zzz", &t.0.join("mine"), &InstallMeta::default(), &[]).unwrap_err();
        assert_eq!(e.to_string(), NOT_STAGING);
        assert!(t.0.join("mine/Mod/a.ini").is_file());
        fs::create_dir_all(staging_root(&data)).unwrap();
        assert!(place(&db, &data, "zzz", &staging_root(&data), &InstallMeta::default(), &[]).is_err());
        assert!(staging_root(&data).is_dir());
        // dropping a folder that holds gachamod's data is refused before anything is copied
        let e = stage_any(&data, &t.0).unwrap_err();
        assert_eq!(e.to_string(), HOLDS_DATA);
    }

    /// A database for a loader at `<root>/loader` that ships ORFix, with Mods inside it.
    pub(super) fn loader_db(root: &Path) -> (crate::db::Shared, PathBuf) {
        let loader = root.join("loader");
        fs::create_dir_all(loader.join(r"Core/ZZMI/Libraries/ORFix")).unwrap();
        fs::write(loader.join("d3dx.ini"), "[Loader]\n").unwrap();
        fs::write(loader.join(r"Core/ZZMI/Libraries/ORFix/ORFix.ini"), ORFIX_COPY).unwrap();
        let mods = loader.join("Mods");
        fs::create_dir_all(&mods).unwrap();
        let db = crate::db::Db::memory().unwrap();
        let paths = crate::games::GamePaths { importer_dir: Some(loader.to_string_lossy().into_owned()), mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() };
        crate::games::save_paths(&db, "zzz", &paths).unwrap();
        (std::sync::Arc::new(std::sync::Mutex::new(db)), mods)
    }

    const ORFIX_COPY: &str = "namespace = global\\ORFix\n[CommandListORFix]\nps-t0 = ResourceN\n";

    pub(super) fn backups_of(db: &crate::db::Shared, id: &str) -> Vec<crate::backups::Backup> {
        crate::backups::list(&db.lock().unwrap(), Some("zzz"), Some(id)).unwrap()
    }

    const GLOW: &str = "namespace = GlowFX\n[Constants]\nglobal $power = 1\n[CommandListSetParams]\nx = $power\n[ShaderRegexGlow]\nshader_model = ps_5_0\n";
    const COAT: &str = "namespace = Coat\n[TextureOverrideCoatBody]\nhash = 11112222\nib = ResourceBody\nrun = CommandList\\GlowFX\\SetParams\ndrawindexed = auto\n";

    fn lib_staging(data: &Path, files: &[(&str, &str)]) -> PathBuf {
        let s = new_staging(data).unwrap();
        for (f, text) in files { let p = s.join(f); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, text).unwrap(); }
        s
    }

    #[test]
    fn a_library_from_a_mods_page_goes_in_as_itself() {
        let t = Tmp::new("libself");
        let data = t.0.join("data");
        let (db, mods) = loader_db(&t.0);
        let src = |file| Some(ModSource { site: "gamebanana".into(), mod_id: 77, file_id: Some(file), url: "https://gamebanana.com/mods/77".into(), ..Default::default() });
        let meta = |file| InstallMeta { name: Some("Coat 1.1".into()), character: Some("Ellen Joe".into()), source: src(file), nsfw: true, preview_url: Some("https://x/y.jpg".into()), ..Default::default() };
        let coat = place(&db, &data, "zzz", &lib_staging(&data, &[("Coat/coat.ini", COAT)]), &meta(1), &[]).unwrap().installed.remove(0);
        assert_eq!(coat.character.as_deref(), Some("Ellen Joe"));
        assert_eq!(crate::ini::missing_libraries(&db.lock().unwrap(), "zzz", &coat.id).unwrap(), ["GlowFX"]);

        let put = || place(&db, &data, "zzz", &lib_staging(&data, &[("GlowFX/anything.ini", GLOW), (".gachamod-preview.jpg", "img")]), &meta(2), &[]).unwrap();
        let lib = put().installed.remove(0);
        assert_eq!((lib.name.as_str(), lib.character.as_deref(), lib.library.as_deref(), lib.enabled, lib.nsfw), ("GlowFX", None, Some("GlowFX"), true, false));
        assert_eq!((lib.source.is_none(), lib.notes.as_deref(), lib.preview.as_deref()), (true, Some("https://gamebanana.com/mods/77"), None));
        assert!(mods.join("Libraries/GlowFX").is_dir());
        assert!(crate::ini::missing_libraries(&db.lock().unwrap(), "zzz", &coat.id).unwrap().is_empty());

        // the mod comes on, and the library it needs stays on; a second copy never stands beside the first
        let d = db.lock().unwrap();
        crate::library::set_enabled(&d, "zzz", std::slice::from_ref(&coat.id), true).unwrap();
        assert!(crate::library::get(&d, "zzz", &lib.id).unwrap().enabled);
        drop(d);
        assert!(put().here, "the same files again");
        let newer = lib_staging(&data, &[("GlowFX/anything.ini", &GLOW.replace("= 1", "= 2"))]);
        let o = place(&db, &data, "zzz", &newer, &meta(3), &[]).unwrap();
        assert_eq!(o.installed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [lib.id.as_str()]);
        assert_eq!(crate::library::scan(&db, "zzz").unwrap().iter().filter(|m| m.library.is_some()).count(), 1);
    }

    #[test]
    fn a_skin_that_brings_its_own_library_stays_a_skin() {
        let t = Tmp::new("libskin");
        let data = t.0.join("data");
        let (db, _) = loader_db(&t.0);
        let meta = InstallMeta { name: Some("Coat".into()), character: Some("Ellen Joe".into()), ..Default::default() };
        let m = place_all(&db, &data, "zzz", &lib_staging(&data, &[("Coat/coat.ini", COAT), ("Coat/fx/glow.ini", GLOW)]), &meta).unwrap().installed.remove(0);
        assert_eq!((m.name.as_str(), m.character.as_deref(), m.library), ("Coat", Some("Ellen Joe"), None));
        // nobody calls this one, so nothing says it is a library
        let alone = place(&db, &data, "zzz", &lib_staging(&data, &[("Hud/hud.ini", "namespace = MyHud\n[CommandListDraw]\nx = 1\n[Present]\nrun = CommandListDraw\n")]), &InstallMeta { name: Some("Hud".into()), ..Default::default() }, &[]).unwrap().installed.remove(0);
        assert_eq!((alone.name.as_str(), alone.library), ("Hud", None));
        // "global\\" is no library's name by itself
        let uid = place(&db, &data, "zzz", &lib_staging(&data, &[("Uid/uid.ini", "namespace = global\\UidOff\n[Present]\nx = 1\n")]), &InstallMeta { name: Some("No UID".into()), ..Default::default() }, &[]).unwrap().installed.remove(0);
        assert_eq!((uid.name.as_str(), uid.library), ("No UID", None));
    }

    /// Endfield's skins draw in a callback, merged ones in the command lists of another ini. One that shares its namespace with a mod that
    /// calls into it was taken for a library of that mod's.
    #[test]
    fn a_skin_whose_drawing_isnt_seen_stays_a_skin() {
        let t = Tmp::new("libcallback");
        let data = t.0.join("data");
        let (db, _) = loader_db(&t.0);
        let add = |file: &str, text: &str, name: &str| place(&db, &data, "zzz", &lib_staging(&data, &[(file, text)]), &InstallMeta { name: Some(name.into()), character: Some("Ellen Joe".into()), ..Default::default() }, &[]).unwrap().installed.remove(0);
        add("Wardrobe/w.ini", "[TextureOverrideW]\nhash = 22223333\nib = ResourceW\nif $\\Cape\\on == 1\ndrawindexed = auto\nendif\n", "Wardrobe");
        const CAPE: &str = "namespace = Cape\n[Constants]\nglobal $on = 1\n[TextureOverrideBody]\nhash = 11112222\nCommandList\\EFMIv1\\Callback_Component_DrawCustom = ref CommandList_Draw\n[CommandList_Draw]\ndrawindexed = 3, 0, 0\n";
        let cape = add("Cape/cape.ini", &format!("{CAPE}[ResourceIB]\nfilename = Meshes/Index.buf\n[ResourcePosition]\nfilename = Meshes/Position.buf\n"), "Cape 2.0");
        assert_eq!((cape.name.as_str(), cape.character.as_deref(), cape.library), ("Cape 2.0", Some("Ellen Joe"), None));
        // without meshes it is what the other mod calls, and nothing else
        let bare = add("CapeFx/fx.ini", "namespace = Cape\n[Constants]\nglobal $on = 1\n", "Cape FX");
        assert_eq!(bare.library.as_deref(), Some("Cape"));
    }

    #[test]
    fn an_older_library_named_after_its_mod_gets_its_own_name() {
        let t = Tmp::new("libname");
        let (db, mods) = loader_db(&t.0);
        let side = |id: &str, file: u64| format!(r#"{{"format":1,"id":"{}","name":"Coat 1.1","character":"Ellen Joe","source":{{"site":"gamebanana","modId":77,"fileId":{file},"url":"https://gamebanana.com/mods/77"}},"installedAt":5,"preview":"preview.jpg"}}"#, id.repeat(32));
        for (dir, ini, id, file) in [("Coat 1.1", COAT, "a", 1), ("Coat 1.1 (2)", GLOW, "b", 2)] {
            let p = mods.join("Ellen Joe").join(dir);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("x.ini"), ini).unwrap();
            fs::write(p.join("preview.jpg"), "img").unwrap();
            fs::write(p.join(".gachamod.json"), side(id, file)).unwrap();
        }
        for _ in 0..2 {
            let all = crate::library::scan(&db, "zzz").unwrap();
            let get = |id: &str| all.iter().find(|m| m.id == id.repeat(32)).unwrap();
            assert_eq!((get("a").name.as_str(), get("a").character.as_deref(), get("a").library.is_none()), ("Coat 1.1", Some("Ellen Joe"), true));
            let l = get("b");
            assert_eq!((l.name.as_str(), l.character.as_deref(), l.library.as_deref(), l.source.is_none(), l.notes.as_deref()), ("GlowFX", None, Some("GlowFX"), true, Some("https://gamebanana.com/mods/77")));
        }
    }

    #[test]
    fn a_removed_outfit_does_not_come_back_as_its_shield() {
        let t = Tmp::new("pieces");
        let data = t.0.join("data");
        let (db, _) = loader_db(&t.0);
        let ini = |hash: &str| format!("[TextureOverrideX]\nhash = {hash}\nib = ResourceX\ndrawindexed = auto\n");
        let put = |name: &str, hash: &str, file| place(&db, &data, "zzz", &lib_staging(&data, &[("M/m.ini", &ini(hash)), ("M/X.ib", hash)]), &InstallMeta {
            name: Some(name.into()), character: Some("Ellen Joe".into()), source: Some(ModSource { site: "gamebanana".into(), mod_id: 88, file_id: Some(file), ..Default::default() }), ..Default::default() }, &[]).unwrap().installed.remove(0);
        let maid = put("Maid", "11112222", 1);
        crate::library::remove(&db.lock().unwrap(), &data, "zzz", std::slice::from_ref(&maid.id), "removed").unwrap();
        assert_ne!(put("Shield", "33334444", 2).id, maid.id);
        assert_eq!(put("Maid, new name", "11112222", 3).id, maid.id);
    }

    #[test]
    fn library_copies_never_load_twice() {
        let t = Tmp::new("libcopy");
        let data = t.0.join("data");
        let (db, mods) = loader_db(&t.0);
        let meta = InstallMeta { name: Some("Winter Furina".into()), again: true, ..Default::default() };

        // a copy in BufferValues (a shared folder, not a mod) is left out, the mod goes in
        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("BufferValues")).unwrap();
        fs::write(staging.join("BufferValues/ORFix.ini"), ORFIX_COPY).unwrap();
        fs::create_dir_all(staging.join("Furina")).unwrap();
        fs::write(staging.join("Furina/Furina.ini"), "[TextureOverrideFurina]\nhash = 11112222\n").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert_eq!(o.installed.len(), 1);
        assert!(!mods.join("BufferValues").exists(), "no second ORFix in Mods");
        assert!(o.notes.iter().any(|n| n == "Left out the copy of ORFix that came with it. The mod loader already has one"), "{:?}", o.notes);

        // a folder that is only a copy, beside the mod: left out too
        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("ORFix")).unwrap();
        fs::write(staging.join("ORFix/ORFix.ini"), ORFIX_COPY).unwrap();
        fs::create_dir_all(staging.join("Furina")).unwrap();
        fs::write(staging.join("Furina/Furina.ini"), "[TextureOverrideFurina]\nhash = 11112222\n").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert_eq!(o.installed.len(), 1);
        assert!(!Path::new(&o.installed[0].path).join("ORFix.ini").exists());
        assert!(o.notes.iter().any(|n| n.starts_with("Left out the copy of ORFix")), "{:?}", o.notes);

        // nothing but the copy: nothing to install, and it says why
        let staging = new_staging(&data).unwrap();
        fs::write(staging.join("ORFix.ini"), ORFIX_COPY).unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        assert!(o.installed.is_empty());
        assert_eq!(o.notes, ["The mod loader already has ORFix, so there was nothing to install"]);

        // a copy inside the mod's own folder: turned off, with a backup the mod's details can undo
        let staging = new_staging(&data).unwrap();
        fs::write(staging.join("Furina.ini"), "[TextureOverrideFurina]\nhash = 11112222\n").unwrap();
        fs::write(staging.join("ORFix.ini"), ORFIX_COPY).unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        let m = &o.installed[0];
        let dir = Path::new(&m.path);
        assert!(dir.join("DISABLED_ORFix.ini").is_file() && !dir.join("ORFix.ini").exists());
        assert!(o.notes.iter().any(|n| n == "Turned off the copy of ORFix inside. The mod loader already has one"), "{:?}", o.notes);
        let b = backups_of(&db, &m.id);
        assert_eq!(b.len(), 1);
        assert!(b[0].fix && b[0].label == "Turned off ORFix.ini while installing", "{:?}", b[0]);
        crate::backups::restore(&db.lock().unwrap(), &b[0].id).unwrap();
        assert!(dir.join("ORFix.ini").is_file() && !dir.join("DISABLED_ORFix.ini").exists(), "undo turns it back on");

        // excluded from automatic fixes: an update goes in as the author shipped it, and stays excluded
        let patch = crate::library::MetaPatch { no_auto_fix: Some(true), ..Default::default() };
        crate::library::update_meta(&db.lock().unwrap(), "zzz", &m.id, &patch).unwrap();
        let staging = new_staging(&data).unwrap();
        fs::write(staging.join("Furina.ini"), "[TextureOverrideFurina]\nhash = 11112222\n").unwrap();
        fs::write(staging.join("ORFix.ini"), ORFIX_COPY).unwrap();
        let update = InstallMeta { replaces: Some(m.id.clone()), ..meta.clone() };
        let before = backups_of(&db, &m.id).len();
        let o = place(&db, &data, "zzz", &staging, &update, &[]).unwrap();
        let u = &o.installed[0];
        assert_eq!(u.id, m.id);
        assert!(u.no_auto_fix);
        assert!(Path::new(&u.path).join("ORFix.ini").is_file());
        assert!(!o.notes.iter().any(|n| n.starts_with("Turned off")), "{:?}", o.notes);
        assert_eq!(backups_of(&db, &m.id).len(), before, "no new backup");
    }

    #[test]
    fn a_merged_ini_turns_off_its_variants() {
        let t = Tmp::new("mergesrc");
        let data = t.0.join("data");
        let (db, _) = loader_db(&t.0);
        let meta = InstallMeta { name: Some("Stelle Stockings".into()), ..Default::default() };
        let staging = new_staging(&data).unwrap();
        let root = staging.join("StelleStockings");
        let variant = "[TextureOverrideBody]\nhash = 78d10c03\nps-t0 = ResourceDiffuse\n[ResourceDiffuse]\nfilename = Diffuse.dds\n";
        for v in ["1 - Detailed", "2 - Ripped"] {
            fs::create_dir_all(root.join(v)).unwrap();
            fs::write(root.join(v).join("Stelle.ini"), variant).unwrap();
            fs::write(root.join(v).join("Diffuse.dds"), "x").unwrap();
        }
        fs::write(root.join("Merged.ini"), "[KeySwap]\nkey = 8\n$swapvar = 0,1\n[TextureOverrideBody]\nhash = 78d10c03\nrun = CommandListBody\n\
            [CommandListBody]\nif $swapvar == 0\nps-t0 = ResourceDiffuse.0\nelse if $swapvar == 1\nps-t0 = ResourceDiffuse.1\nendif\n\
            [ResourceDiffuse.0]\nfilename = .\\1 - Detailed\\Diffuse.dds\n[ResourceDiffuse.1]\nfilename = .\\2 - Ripped\\Diffuse.dds\n").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        let m = &o.installed[0];
        let dir = Path::new(&m.path);
        assert!(dir.join("Merged.ini").is_file());
        for v in ["1 - Detailed", "2 - Ripped"] {
            assert!(dir.join(v).join("DISABLED_Stelle.ini").is_file() && !dir.join(v).join("Stelle.ini").exists(), "{v}");
        }
        assert!(o.notes.iter().any(|n| n == "Turned off 2 variant inis that Merged.ini already switches between, so they don't draw over each other"), "{:?}", o.notes);
        let b = backups_of(&db, &m.id);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].label, "Turned off 2 inis while installing");
        crate::backups::restore(&db.lock().unwrap(), &b[0].id).unwrap();
        assert!(dir.join("1 - Detailed/Stelle.ini").is_file() && dir.join("2 - Ripped/Stelle.ini").is_file());

        // variants of the same part side by side, with no merged ini loading from them, are left alone
        let staging = new_staging(&data).unwrap();
        for v in ["A", "B"] {
            fs::create_dir_all(staging.join("Pack").join(v)).unwrap();
            fs::write(staging.join("Pack").join(v).join("Stelle.ini"), variant).unwrap();
            fs::write(staging.join("Pack").join(v).join("Diffuse.dds"), "x").unwrap();
        }
        fs::write(staging.join("Pack/Other.ini"), "[TextureOverrideBody]\nhash = 78d10c03\n").unwrap();
        let o = place(&db, &data, "zzz", &staging, &meta, &[]).unwrap();
        let dir = Path::new(&o.installed[0].path);
        assert!(dir.join("A/Stelle.ini").is_file() && dir.join("B/Stelle.ini").is_file());
        assert!(backups_of(&db, &o.installed[0].id).is_empty());
    }

    #[test]
    fn a_texture_from_the_same_page_goes_into_the_mod() {
        let t = Tmp::new("addtex");
        let data = t.0.join("data");
        let (db, _) = loader_db(&t.0);
        let src = |id| Some(crate::model::ModSource { site: "gamebanana".into(), mod_id: id, ..Default::default() });
        let staging = new_staging(&data).unwrap();
        fs::create_dir_all(staging.join("RoverF/Textures")).unwrap();
        fs::write(staging.join("RoverF/mod.ini"), "[TextureOverrideRover]\nhash = 11112222\n").unwrap();
        fs::write(staging.join("RoverF/Textures/Components-5 t=52c18227.dds"), "old").unwrap();
        let rover = place(&db, &data, "zzz", &staging, &InstallMeta { name: Some("Rover Alt".into()), source: src(544425), ..Default::default() }, &[]).unwrap();
        let rover = &rover.installed[0];

        let eye = InstallMeta { name: Some("Golden eye".into()), source: src(544425), ..Default::default() };
        let staging = new_staging(&data).unwrap();
        fs::write(staging.join("Components-5 t=52c18227.dds"), "new").unwrap();
        let o = place(&db, &data, "zzz", &staging, &eye, &[]).unwrap();
        assert!(o.installed.is_empty() && o.elsewhere.is_none());
        assert_eq!(o.replaced_in.as_ref().map(|m| m.id.as_str()), Some(rover.id.as_str()));
        assert_eq!(o.notes, ["Replaced Components-5 t=52c18227.dds in Rover Alt. Undo it in the mod's details"]);
        let file = Path::new(&rover.path).join("Textures/Components-5 t=52c18227.dds");
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        let b = backups_of(&db, &rover.id);
        assert_eq!(b.len(), 1);
        assert!(b[0].fix);
        crate::backups::restore(&db.lock().unwrap(), &b[0].id).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");

        // a mod excluded from automatic fixes keeps its files
        let patch = crate::library::MetaPatch { no_auto_fix: Some(true), ..Default::default() };
        crate::library::update_meta(&db.lock().unwrap(), "zzz", &rover.id, &patch).unwrap();
        let staging = new_staging(&data).unwrap();
        fs::write(staging.join("Components-5 t=52c18227.dds"), "new").unwrap();
        let o = place(&db, &data, "zzz", &staging, &eye, &[]).unwrap();
        assert!(o.replaced_in.is_none());
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");

        // a texture nothing you have is named like: nothing goes in, and it says so
        let staging = new_staging(&data).unwrap();
        fs::write(staging.join("Other t=00000000.dds"), "x").unwrap();
        let o = place(&db, &data, "zzz", &staging, &eye, &[]).unwrap();
        assert!(o.replaced_in.is_none() && o.installed.is_empty() && o.elsewhere.is_some());
    }

    #[test]
    fn fixed_files_are_swapped_whole() {
        let t = Tmp::new("over");
        t.file("src.txt", "new shader");
        t.file("dst.txt", "old");
        copy_over(&t.0.join("src.txt"), &t.0.join("dst.txt")).unwrap();
        assert_eq!(fs::read_to_string(t.0.join("dst.txt")).unwrap(), "new shader");
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 2);
        assert!(copy_over(&t.0.join("missing.txt"), &t.0.join("dst.txt")).is_err());
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 2);
    }
}
