//! What gachamod may touch beside an Unreal game's exe for program mods (paks/code.rs), and the list of what it put there.
//!
//! gachamod often runs as administrator, and any program can write into its data folder. So the list lies beside the game's exe itself:
//! whoever can write there can already do to that folder what the list could ask for. A file is gachamod's as long as it holds
//! what the list says it held, and only these kinds of names, straight below `Binaries\Win64`, are ever written or taken out.
//! The uninstaller compiles this same file (src-setup main.rs), so both go by one rule. Only std, serde and sha2 in here.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// The list, beside the game's exe.
pub const LIST: &str = "gachamod-programs.json";
/// gachamod's own line for Ultimate ASI Loader that starts UE4SS (paks/code/place.rs).
pub const STARTER: &str = "gachamod-ue4ss.cxx";
/// In gachamod's data folder: the folders that have such a list, a line each. Only a hint where to look.
pub const PLACES: &str = "programs/in-game.txt";
/// What the game runs.
const CODE: &[&str] = &["asi", "dll", "lua"];
/// What such a program or script reads and writes.
const DATA: &[&str] = &["ini", "cfg", "conf", "json", "toml", "yaml", "yml", "xml", "txt", "csv", "tsv", "dat", "bin", "lang", "ttf", "otf", "png", "jpg", "dds"];
/// Folders beside the exe that are the game's, its anti-cheat's or another app's.
const NOT_IN: &[&str] = &["anticheatexpert", "silveriummods", "everlight", "d3d12", "d3d12_optiscaler"];
/// Files that are another part of gachamod's or tell a loader what else to load.
const NOT_NAMED: &[&str] = &["global.ini", "winmm.ini", "version.ini", "dsound.ini", "reshade.ini", "reshade64.dll", "optiscaler.ini", "silveriumruntime.asi",
    "silveriumruntime.json", "universalsigbypasser.asi", "everlight.asi", LIST];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub sha256: String,
    /// A program or script. The rest is settings the mod may have written into since.
    pub code: bool,
    /// The mod it is from. Empty for a part of the loader.
    pub of: String,
    /// Where it is in that mod's folder.
    pub home: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    /// By the path from `Binaries\Win64`, with "/".
    pub files: BTreeMap<String, Item>,
    /// Folders gachamod made there, outermost first.
    pub dirs: Vec<String>,
    /// Files that lay there before a mod of the same name came.
    pub before: Vec<String>,
}

fn ext(name: &str) -> String { name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default() }
pub fn is_code(rel: &str) -> bool { CODE.contains(&ext(rel).as_str()) }

/// A name Windows takes as it is written.
fn plain(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().to_ascii_lowercase();
    let device = ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")));
    !part.is_empty() && part.len() <= 120 && !device && !part.ends_with(['.', ' ']) && !part.starts_with(' ') && !part.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
}
fn good_dir(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts.len() <= 8 && parts.iter().all(|p| plain(p)) && !NOT_IN.contains(&parts[0].to_ascii_lowercase().as_str())
}
/// A file gachamod may put beside a game's exe, or take out again.
pub fn good(rel: &str) -> bool {
    if rel == STARTER { return true; }
    let name = rel.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
    good_dir(rel) && name.len() > ext(&name).len() + 1 && (CODE.contains(&ext(&name).as_str()) || DATA.contains(&ext(&name).as_str())) && !NOT_NAMED.contains(&name.as_str())
}

/// Really a game's `Binaries\Win64`, not a link with that name to somewhere else.
pub fn good_folder(win: &Path) -> bool {
    let ends = |p: &Path| { let mut up = p.components().rev().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()); up.next().as_deref() == Some("win64") && up.next().as_deref() == Some("binaries") };
    win.is_absolute() && !win.components().any(|c| matches!(c, Component::ParentDir)) && ends(win) && std::fs::canonicalize(win).is_ok_and(|p| ends(&p) && p.is_dir())
}
/// No folder on the way there is a link.
fn straight(win: &Path, rel: &str) -> bool {
    let mut at = win.to_path_buf();
    let all: Vec<&str> = rel.split('/').collect();
    all[..all.len() - 1].iter().all(|p| { at.push(p); std::fs::symlink_metadata(&at).map_or(true, |m| m.is_dir() && !m.file_type().is_symlink()) })
}

// tests let gachamod stop dead at each of these
#[cfg(test)]
thread_local! { pub static STOP_AT: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
fn step() {
    #[cfg(test)]
    STOP_AT.with(|s| match s.get() { Some(0) => { s.set(None); panic!("stopped here") } n => s.set(n.map(|n| n - 1)) });
}

pub fn sha(b: &[u8]) -> String { Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }
pub fn sha_of(p: &Path) -> Option<String> { std::fs::read(p).ok().map(|b| sha(&b)) }

pub fn read(win: &Path) -> List {
    let at = win.join(LIST);
    if !std::fs::metadata(&at).is_ok_and(|m| m.len() < 8 << 20) { return List::default(); }
    std::fs::read(at).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
/// Save it, or take it out when nothing is on it.
pub fn save(win: &Path, l: &List) -> std::io::Result<()> {
    step();
    let at = win.join(LIST);
    if l.files.is_empty() && l.dirs.is_empty() { return match std::fs::remove_file(&at) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }; }
    let b = serde_json::to_vec_pretty(l).map_err(std::io::Error::other)?;
    if std::fs::read(&at).is_ok_and(|was| was == b) { return Ok(()); }
    let tmp = win.join(format!("{LIST}.tmp"));
    std::fs::write(&tmp, b)?;
    std::fs::rename(&tmp, &at).inspect_err(|_| { let _ = std::fs::remove_file(&tmp); })
}

/// What became of a file on the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Took { Out, /** Somebody else's by now: it stays, and comes off the list. */ Theirs, /** The running game holds it. */ Held }

/// Still what gachamod put there. Settings are, unless another program took the place of the one they belong to.
pub fn ours(win: &Path, l: &List, rel: &str) -> bool {
    let Some(i) = l.files.get(rel) else { return false };
    let same = |rel: &str, i: &Item| sha_of(&win.join(rel)).as_deref() == Some(&i.sha256);
    if i.code { return same(rel, i); }
    win.join(rel).is_file() && !l.files.iter().any(|(r, p)| p.code && p.of == i.of && win.join(r).exists() && !same(r, p))
}
/// Take one file out.
pub fn take(win: &Path, l: &List, rel: &str) -> Took {
    let at = win.join(rel);
    if !good(rel) || !good_folder(win) || !straight(win, rel) { return Took::Theirs; }
    match std::fs::symlink_metadata(&at) { Err(_) => return Took::Out, Ok(m) if !m.is_file() => return Took::Theirs, _ => {} }
    if !ours(win, l, rel) { return Took::Theirs; }
    step();
    match std::fs::remove_file(&at) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Took::Held, _ => Took::Out }
}
/// Write one file: only over nothing or over gachamod's own. The folders on the way are noted as made.
pub fn put(win: &Path, l: &mut List, rel: &str, b: &[u8]) -> std::io::Result<()> {
    let no = |t: &str| Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("{rel}: {t}")));
    if !good(rel) || !good_folder(win) || !straight(win, rel) { return no("not a file gachamod puts there"); }
    let at = win.join(rel);
    if std::fs::symlink_metadata(&at).is_ok() && !ours(win, l, rel) && sha_of(&at) != Some(sha(b)) { return no("somebody else's file is there"); }
    let dirs: Vec<&str> = rel.split('/').collect();
    for n in 1..dirs.len() {
        let d = dirs[..n].join("/");
        if win.join(&d).is_dir() { continue; }
        // on the list first, as with the files
        if !l.dirs.contains(&d) { l.dirs.push(d.clone()); save(win, l)?; }
        std::fs::create_dir(win.join(&d))?;
    }
    step();
    let tmp = at.with_file_name(format!("{}.gachamod-tmp", at.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, &at)).inspect_err(|_| { let _ = std::fs::remove_file(&tmp); })
}
/// Folders gachamod made go once nothing is in them.
pub fn tidy(win: &Path, l: &mut List) {
    l.dirs.sort();
    let all = std::mem::take(&mut l.dirs);
    let mut left: Vec<String> = all.into_iter().rev().filter(|d| good_dir(d) && straight(win, &format!("{d}/x")) && std::fs::remove_dir(win.join(d)).is_err() && win.join(d).is_dir()).collect();
    left.reverse();
    // one that holds only somebody else's files isn't gachamod's to look after anymore
    if !l.files.is_empty() { l.dirs = left; }
}
/// Everything gachamod put into this folder, out. How many files the running game still holds.
pub fn clear(win: &Path) -> u32 {
    if !good_folder(win) { return 0; }
    let mut l = read(win);
    if l == List::default() { return 0; }
    let whole = l.clone();
    l.files.retain(|rel, _| take(win, &whole, rel) == Took::Held);
    tidy(win, &mut l);
    let _ = save(win, &l);
    l.files.len() as u32
}
/// The folders noted in gachamod's data folder.
pub fn places(data: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(data.join(PLACES)).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect()
}
