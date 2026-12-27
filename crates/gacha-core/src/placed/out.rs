//! What gachamod put outside Mods for a game, and taking it out again. The uninstaller compiles this same file (src-setup
//! main.rs), so it only uses std and serde.
//!
//! The list lies where any program can write, and gachamod or setup may run as administrator. So whatever it says, only files that
//! no program is (`runs`) are touched, inside a folder that holds the game's exe or in gachamod's own `graphics`, by their real paths.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

/// In gachamod's data folder: a list for each game, `<game>.json`.
pub const FOLDER: &str = "placed";
/// Where the presets and effects of ReShade lie in the data folder (gacha-core reshade.rs).
const GRAPHICS: &str = "graphics";
/// The game's own file while a mod's is in its place, beside it.
const ORIGINAL: &str = ".gachamod-original";
/// A file while it is written, beside its place.
const TMP: &str = ".gachamod-tmp";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct List {
    /// The game's folder these files are in.
    pub root: PathBuf,
    pub files: Vec<Item>,
    /// Folders gachamod made.
    pub made: Vec<Made>,
    pub settings: Vec<Settings>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub path: PathBuf,
    pub len: u64,
    pub time: u64,
    /// What it was made from: the same again needs no new copy.
    pub key: String,
    /// The game's own file was there, and lies beside it under `ORIGINAL`.
    pub original: bool,
    /// The mod it is from (its id) and its path in there, for a file that a loader writes the player's choices into.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<(String, String)>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Made { pub path: PathBuf, #[serde(skip_serializing_if = "Option::is_none")] pub of: Option<(String, String)> }
/// The lines a settings file of the game got from mods.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub path: PathBuf,
    /// The game had no such file.
    pub made: bool,
    pub lines: Vec<Line>,
    /// Sections it didn't have.
    pub sections: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Line { pub section: String, pub ours: String, #[serde(skip_serializing_if = "Option::is_none")] pub was: Option<String> }

// tests let gachamod stop dead at each of these
#[cfg(test)]
thread_local! { pub static STOP_AT: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
pub fn step() {
    #[cfg(test)]
    STOP_AT.with(|s| match s.get() { Some(0) => { s.set(None); panic!("stopped here") } n => s.set(n.map(|n| n - 1)) });
}

pub fn stamp(m: &fs::Metadata) -> (u64, u64) { (m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)) }
fn beside(p: &Path, end: &str) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push(end); p.with_file_name(n) }
pub fn original_of(p: &Path) -> PathBuf { beside(p, ORIGINAL) }
pub fn tmp_of(p: &Path) -> PathBuf { beside(p, TMP) }

/// A file Windows, a game or a loader would run, by its name.
pub fn runs(name: &str) -> bool {
    const RUNS: &[&str] = &["dll", "asi", "exe", "com", "scr", "sys", "ocx", "cpl", "drv", "msi", "msix", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lua", "luac",
        "py", "pyw", "pyc", "pyd", "jar", "ahk", "reg", "lnk", "url", "inf", "so", "dylib", "bin", "dat", "addon", "addon32", "addon64", "manifest", "config"];
    name.rsplit_once('.').is_none_or(|(_, e)| RUNS.contains(&e.to_ascii_lowercase().as_str()))
}

fn plain(p: &Path) -> bool { p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir)) }
/// The real path of a file or folder that may not be there (yet): of the nearest folder that is.
fn real(p: &Path) -> Option<PathBuf> {
    let there = p.ancestors().find(|a| a.exists())?;
    Some(fs::canonicalize(there).ok()?.join(p.strip_prefix(there).ok()?))
}
/// `root` is the folder of a game: one with the exe of one of them near its top.
fn is_game(root: &Path) -> bool {
    const EXES: &[&str] = &["GenshinImpact.exe", "YuanShen.exe", "StarRail.exe", "ZenlessZoneZero.exe", "ZenlessZoneZeroBeta.exe", "Wuthering Waves.exe", "BH3.exe", "Endfield.exe",
        "PGR.exe", "client/pc/P5X.exe", "P5X.exe", "GF2_Exilium.exe", "dwrg.exe", "StellaSora.exe", "ActionTaimanin.exe", "SilverPalaceClient.exe"];
    EXES.iter().any(|e| root.join(e).is_file())
}
/// gachamod may write or take out this file.
pub fn may_touch(data: &Path, root: &Path, path: &Path) -> bool {
    if !plain(path) || runs(&path.file_name().unwrap_or_default().to_string_lossy()) { return false; }
    let Some(at) = real(path) else { return false };
    let inside = |dir: &Path| fs::canonicalize(dir).is_ok_and(|d| at.starts_with(&d) && at != d);
    inside(&data.join(GRAPHICS)) || (plain(root) && is_game(root) && inside(root))
}

fn writable(p: &Path) {
    if let Ok(m) = fs::metadata(p) {
        let mut own = m.permissions();
        if own.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            own.set_readonly(false);
            let _ = fs::set_permissions(p, own);
        }
    }
}
/// The file is as gachamod left it.
pub fn unchanged(i: &Item) -> bool { fs::symlink_metadata(&i.path).is_ok_and(|m| m.is_file() && stamp(&m) == (i.len, i.time)) }

/// Take one file out and put the game's own back. False when something holds it. One that changed since is the game's by now (an update
/// of it): that one stays, and the older one that lay beside it isn't needed.
pub fn drop_item(data: &Path, root: &Path, i: &Item) -> bool {
    if !may_touch(data, root, &i.path) { return true; }
    // gachamod stopped while it wrote this one
    let _ = fs::remove_file(tmp_of(&i.path));
    let own = original_of(&i.path);
    if i.path.exists() && !unchanged(i) {
        if i.original && own.is_file() { writable(&own); let _ = fs::remove_file(own); }
        return true;
    }
    writable(&i.path);
    if i.path.exists() && fs::remove_file(&i.path).is_err() { return false; }
    step();
    !(i.original && own.is_file()) || fs::rename(&own, &i.path).is_ok()
}

pub fn read(list: &Path) -> Option<List> { serde_json::from_slice(&fs::read(list).ok()?).ok() }

/// Take everything on a list out. How many files something still holds; those stay on the list.
pub fn take_out(data: &Path, list: &mut List) -> usize {
    let root = list.root.clone();
    list.files.retain(|i| !drop_item(data, &root, i));
    list.settings.retain(|s| !undo_settings(data, &root, s));
    drop_folders(data, list, |_| true);
    list.files.len() + list.settings.len()
}
/// Folders gachamod made that nothing is left in.
pub fn drop_folders(data: &Path, list: &mut List, which: impl Fn(&Made) -> bool) {
    let root = list.root.clone();
    list.made.sort_by_key(|m| std::cmp::Reverse(m.path.components().count()));
    list.made.retain(|m| !which(m) || (may_touch(data, &root, &m.path.join("x.ini")) && m.path.is_dir() && fs::remove_dir(&m.path).is_err()));
}

/// Take every game's files out (the uninstaller). The names of the games one is held in.
pub fn take_out_all(data: &Path) -> Vec<String> {
    let mut held = Vec::new();
    for f in fs::read_dir(data.join(FOLDER)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
        let Some(mut list) = read(&f) else { continue };
        if take_out(data, &mut list) == 0 { let _ = fs::remove_file(f); }
        else {
            if let Ok(b) = serde_json::to_vec_pretty(&list) { let _ = fs::write(&f, b); }
            held.push(f.file_stem().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    held
}

// ── settings files ──

/// The text of a settings file, and whether it was UTF-16, as Unreal writes one with other letters in it.
pub fn text_of(b: &[u8]) -> (String, bool) {
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) { return (String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()), true); }
    (String::from_utf8_lossy(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b)).into_owned(), false)
}
pub fn bytes_of(text: &str, wide: bool) -> Vec<u8> {
    if !wide { return text.as_bytes().to_vec(); }
    [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}
fn section(l: &str) -> Option<&str> { l.trim().strip_prefix('[')?.strip_suffix(']') }
/// The lines of `text` in section `name`: from the one after its header up to the next header. None without that section.
pub fn within(lines: &[String], name: &str) -> Option<(usize, usize)> {
    let at = lines.iter().position(|l| section(l).is_some_and(|s| s.eq_ignore_ascii_case(name)))? + 1;
    Some((at, lines[at..].iter().position(|l| section(l).is_some()).map_or(lines.len(), |n| at + n)))
}
pub fn split(text: &str) -> (Vec<String>, &'static str) { (text.lines().map(str::to_string).collect(), if text.contains("\r\n") || text.is_empty() { "\r\n" } else { "\n" }) }
pub fn join(lines: &[String], nl: &str) -> String { lines.iter().flat_map(|l| [l.as_str(), nl]).collect() }

/// The text as it was before gachamod's lines went in. One that somebody changed since stays as they made it.
pub fn without(text: &str, s: &Settings) -> String {
    let (mut lines, nl) = split(text);
    for l in s.lines.iter().rev() {
        let Some((from, to)) = within(&lines, &l.section) else { continue };
        let Some(at) = lines[from..to].iter().position(|x| x.trim() == l.ours.trim()).map(|n| from + n) else { continue };
        match &l.was { Some(w) => lines[at] = w.clone(), None => { lines.remove(at); } }
    }
    for name in &s.sections {
        let Some((from, to)) = within(&lines, name) else { continue };
        if lines[from..to].iter().any(|l| !l.trim().is_empty()) { continue; }
        // with the empty line that went in above it
        let start = if from >= 2 && lines[from - 2].trim().is_empty() { from - 2 } else { from - 1 };
        lines.drain(start..to);
    }
    join(&lines, nl)
}
/// Write a settings file that may be read-only, which some players set so that the game leaves it alone.
pub fn write_settings(path: &Path, b: &[u8]) -> bool {
    let locked = fs::metadata(path).is_ok_and(|m| m.permissions().readonly());
    writable(path);
    let tmp = tmp_of(path);
    let ok = fs::write(&tmp, b).and_then(|()| { step(); fs::rename(&tmp, path) }).is_ok();
    if !ok { let _ = fs::remove_file(tmp); }
    if locked { if let Ok(m) = fs::metadata(path) { let mut p = m.permissions(); p.set_readonly(true); let _ = fs::set_permissions(path, p); } }
    ok
}
/// False when it couldn't be written.
fn undo_settings(data: &Path, root: &Path, s: &Settings) -> bool {
    if !may_touch(data, root, &s.path) { return true; }
    let _ = fs::remove_file(tmp_of(&s.path));
    let Ok(b) = fs::read(&s.path) else { return !s.path.exists() };
    let (text, wide) = text_of(&b);
    let was = without(&text, s);
    if s.made && was.trim().is_empty() { writable(&s.path); return fs::remove_file(&s.path).is_ok(); }
    was == text || write_settings(&s.path, &bytes_of(&was, wide))
}
