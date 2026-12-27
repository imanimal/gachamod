//! What an uninstall takes out of gachamod's data folder and out of the games, and what stays.
//!
//! Silver Palace's and Neverness to Everness' mods lie in gachamod's own data folder (gacha-core paks.rs `make_home`), so
//! "delete gachamod's data" never takes those Mods folders. The ones that are on also lie in the games' folders, with a list
//! of them beside (`LIST`). They stay unless the player says otherwise: `take_out`, which only takes a mod whose own copy
//! stays. A list that stays is no danger to a mod: `leave_note` makes the next gachamod a new one, and a list from another
//! gachamod only counts for the files its library has too (gacha-core paks.rs `own_list`).
//!
//! The lists lie where any program can write and setup may run as administrator, so only files of a mod in one of the
//! folders the two games load mods from are ever touched, and that folder is held meanwhile (gacha-trust `hold_folder`).
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::UNIX_EPOCH;

/// gacha-core paks.rs: its list in a game's folder, where it writes down the lists' paths, and the note that gachamod was
/// uninstalled since. Change them together, and hooks.nsh for the last one.
const LIST: &str = "gachamod.json";
const LISTS: &str = "in-game-mods.txt";
pub const UNINSTALLED: &str = "uninstalled";
/// gacha-core reshade.rs: its folder in the data, and the file in there that XXMI loads. files.nsh knows both too.
const RESHADE: &str = "graphics";
const RESHADE_FILE: &str = "d3d11_reshade.dll";
const PLUGIN: [&str; 5] = ["Mods", "SpLocalContent", "Content", "Paks", "WindowsClient"];
const PLUGIN_FILE: &str = "SpLocalContent.uplugin";

/// A Mods folder in gachamod's own data.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OwnMods {
    /// The game's name, as its folder has it.
    pub game: String,
    pub path: PathBuf,
}

// ── gachamod's data ──

/// Something is in it, or nobody can say.
fn holds_something(dir: &Path) -> bool {
    match std::fs::read_dir(dir) { Ok(mut d) => d.next().is_some(), Err(e) => e.kind() != io::ErrorKind::NotFound }
}

/// The Mods folders in gachamod's data that have something in them: `<game>\Mods`, and another folder in there that was
/// picked for a game's mods.
pub fn own_mods(data: &[PathBuf]) -> Vec<OwnMods> {
    let mut out: Vec<OwnMods> = data.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| OwnMods { game: e.file_name().to_string_lossy().into_owned(), path: e.path().join("Mods") }).filter(|m| holds_something(&m.path)).collect();
    for (place, list) in lists(data) {
        let picked = list.by.mods;
        if data.iter().any(|d| within(&picked, d) && !within(d, &picked)) && !out.iter().any(|m| within(&picked, &m.path)) && picked.is_dir() && holds_something(&picked) {
            out.push(OwnMods { game: place.game().1.into(), path: picked });
        }
    }
    out
}

/// The folder with ReShade, when XXMI loads it from there: XXMI starts no game while a file on its "Inject Libraries" list is
/// missing, and only the player can take one off (the list is signed).
pub fn reshade_for_xxmi(data: &[PathBuf]) -> Option<PathBuf> {
    data.iter().find_map(|d| {
        let dir = d.join(RESHADE);
        if !std::fs::read_dir(&dir).ok()?.flatten().any(|e| e.path().join(RESHADE_FILE).is_file()) { return None; }
        // an XXMI that isn't in its usual place can't be asked, so the folder stays
        let settings = std::fs::read_to_string(d.parent()?.join("XXMI Launcher").join("XXMI Launcher Config.json"));
        settings.map_or(true, |t| t.contains(RESHADE_FILE)).then_some(dir)
    })
}

/// What "delete gachamod's data" takes: everything in the data folders but those mods and that ReShade.
pub fn goes(data: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let stay: Vec<PathBuf> = own_mods(data).into_iter().map(|m| m.path).chain(reshade_for_xxmi(data)).collect();
    let mut out = Vec::new();
    for d in data.iter().filter(|d| d.exists()) {
        if !stay.iter().any(|s| within(s, d)) { out.push(d.clone()); continue; }
        for e in std::fs::read_dir(d)? { let p = e?.path(); if !stay.iter().any(|s| within(s, &p)) { out.push(p); } }
    }
    Ok(out)
}

/// `p` is `dir` or lies in it, however either is written.
fn within(p: &Path, dir: &Path) -> bool {
    let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    parts(p).starts_with(&parts(dir))
}

/// Tell the next gachamod with this data that it was uninstalled in between.
pub fn leave_note(data: &[PathBuf]) {
    let Some(d) = data.first().filter(|d| d.is_dir()) else { return };
    let _ = OpenOptions::new().write(true).create_new(true).open(d.join(UNINSTALLED));
}

// ── the games ──

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Stamp { len: u64, time: u64 }

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Library { mods: PathBuf }

/// The parts of gacha-core's `Placed` that count here.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Placed { by: Library, files: BTreeMap<String, Stamp>, made: Vec<String> }

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind { Plugin, Silverium, Loader }

/// One of the folders the two games load mods from.
#[derive(Debug, Clone)]
struct Place { kind: Kind, dir: PathBuf }

impl Place {
    /// `dir` when it is one, by the names on the way to it. Only on a drive of this PC.
    fn at(dir: PathBuf) -> Option<Place> {
        if !local(&dir) { return None; }
        let ends = |names: &[&str]| { let own: Vec<_> = dir.components().rev().take(names.len()).collect(); own.len() == names.len() && own.iter().zip(names.iter().rev()).all(|(c, n)| c.as_os_str().eq_ignore_ascii_case(n)) };
        let kind = if ends(&PLUGIN) { Kind::Plugin } else if ends(&["Binaries", "Win64", "SilveriumMods"]) { Kind::Silverium }
            else if ends(&["Content", "Paks", "~mods"]) || ends(&["Content", "Paks", "AuroraMods"]) { Kind::Loader } else { return None };
        Some(Place { kind, dir })
    }
    /// The one a list belongs to: beside it, and the plugin's lies further in.
    fn of_list(list: &Path) -> Option<Place> {
        if !list.file_name()?.eq_ignore_ascii_case(LIST) { return None; }
        let home = list.parent()?;
        Place::at(home.to_path_buf()).or_else(|| Place::at(PLUGIN[2..].iter().fold(home.to_path_buf(), |d, p| d.join(p))))
    }
    /// Where its list is.
    fn home(&self) -> &Path { self.dir.ancestors().nth(if self.kind == Kind::Plugin { 3 } else { 0 }).unwrap_or(&self.dir) }
    /// The game's project folder, which the names of what gachamod made begin in.
    fn root(&self) -> &Path { self.dir.ancestors().nth(if self.kind == Kind::Plugin { PLUGIN.len() } else { 3 }).unwrap_or(&self.dir) }
    /// Its id and its name.
    fn game(&self) -> (&'static str, &'static str) { if self.kind == Kind::Loader { ("nte", "Neverness to Everness") } else { ("sp", "Silver Palace") } }
    fn list(&self) -> Option<Placed> { serde_json::from_slice(&std::fs::read(self.home().join(LIST)).ok()?).ok() }
}

/// A plain path on a drive of this PC: nothing on another computer is ever asked for.
pub(crate) fn local(p: &Path) -> bool {
    matches!(p.components().next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::Disk(_))) && p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir))
}

/// gachamod's lists in the games' folders, each once, by the folder's real path.
fn lists(data: &[PathBuf]) -> Vec<(Place, Placed)> {
    let told = data.first().and_then(|d| std::fs::read_to_string(d.join(LISTS)).ok()).unwrap_or_default();
    let mut seen = BTreeSet::new();
    told.lines().filter_map(|l| Place::of_list(Path::new(l.trim()))).filter_map(|p| Place::at(gacha_trust::hold_folder(&p.dir).ok()?.0))
        .filter(|p| seen.insert(p.dir.to_string_lossy().to_lowercase())).filter_map(|p| { let list = p.list()?; Some((p, list)) }).collect()
}

fn stamp(m: &std::fs::Metadata) -> Stamp {
    Stamp { len: m.len(), time: m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64) }
}
fn ext(name: &str) -> String { name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default() }
fn is_part(name: &str) -> bool { matches!(ext(name).as_str(), "pak" | "utoc" | "ucas" | "sig") }

/// The files of mods below `dir`, by name, size and time. Not in the folders in `without`, and no link to another folder.
fn copies(dir: &Path, without: &[PathBuf], depth: usize, out: &mut BTreeSet<(String, u64, u64)>) {
    if depth == 0 || without.iter().any(|w| within(dir, w)) { return; }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let name = e.file_name().to_string_lossy().to_lowercase();
        if kind.is_dir() { copies(&e.path(), without, depth - 1, out); }
        else if let (true, true, Ok(m)) = (kind.is_file(), is_part(&name), e.metadata()) { let s = stamp(&m); out.insert((name, s.len, s.time)); }
    }
}

/// The mods in a game that can come out: gachamod put them there, they are as they were, and every file of the mod is in the
/// library too. `going`: folders that are about to go, so a copy in there doesn't count.
fn can_go(place: &Place, list: &Placed, going: &[PathBuf]) -> Vec<String> {
    let here: Vec<(&String, &Stamp)> = list.files.iter().filter(|(n, _)| is_part(n) && !n.contains(['/', '\\', ':'])).collect();
    if here.is_empty() || !local(&list.by.mods) { return Vec::new(); }
    // by their real paths: a library that leads into the game's folder has no copy, it's the same file
    let real = |p: &Path| gacha_trust::hold_folder(p).map(|(at, _)| at);
    let Ok(library) = real(&list.by.mods) else { return Vec::new() };
    let mut have = BTreeSet::new();
    let without: Vec<PathBuf> = going.iter().map(|p| real(p).unwrap_or_else(|_| p.clone())).chain([place.dir.clone()]).collect();
    copies(&library, &without, 16, &mut have);
    let mut sets: BTreeMap<String, Vec<(&String, &Stamp)>> = BTreeMap::new();
    for (n, s) in here { sets.entry(n.rsplit_once('.').map_or("", |(stem, _)| stem).to_lowercase()).or_default().push((n, s)); }
    let copied = |n: &str, s: &Stamp| {
        let name = n.to_lowercase();
        // two mods of one name: the second got a number in front
        let bare = name.split_once('_').filter(|(d, _)| d.bytes().all(|b| b.is_ascii_digit())).map(|(_, r)| r.to_string());
        [Some(name), bare].into_iter().flatten().any(|n| have.contains(&(n, s.len, s.time)))
    };
    let now = |n: &str| std::fs::symlink_metadata(place.dir.join(n)).ok();
    let same = |m: &std::fs::Metadata, was: &Stamp| { let now = stamp(m); m.is_file() && now.len == was.len && (now.time == was.time || was.time == 0) };
    sets.into_values().filter(|set| {
        // the empty .pak a mod came without is gachamod's own (its time is 0). It goes with the rest
        set.iter().any(|(_, s)| s.time != 0) && set.iter().all(|(n, s)| (s.time == 0 && ext(n) == "pak" || copied(n, s)) && now(n).is_none_or(|m| same(&m, s)))
    }).flatten().filter(|(n, _)| now(n).is_some()).map(|(n, _)| n.clone()).collect()
}

/// The games that have mods in them which can come out, by id.
pub fn in_games(data: &[PathBuf], going: &[PathBuf]) -> Vec<&'static str> {
    let found: BTreeSet<&str> = lists(data).into_iter().filter(|(p, l)| !can_go(p, l, going).is_empty()).map(|(p, _)| p.game().0).collect();
    ["sp", "nte"].into_iter().filter(|g| found.contains(g)).collect()
}

/// A place, held so that nobody can put another folder there, and its files opened for deleting.
struct Open { place: Place, _held: File, files: Vec<(PathBuf, File)>, list: Placed }

fn open(data: &[PathBuf], going: &[PathBuf]) -> Result<Vec<Open>, String> {
    const DELETE: u32 = 0x0001_0000;
    const SHARE_ALL: u32 = 7;
    const NOT_THROUGH_A_LINK: u32 = 0x0020_0000;
    let mut out = Vec::new();
    for (p, _) in lists(data) {
        let shut = |_: io::Error| format!("{} is open, or the game's folder can't be changed. Close the game and try again, or leave the mods in.", p.game().1);
        let Ok((dir, held)) = gacha_trust::hold_folder(&p.dir) else { continue };
        let Some((place, list)) = Place::at(dir).and_then(|p| { let l = p.list()?; Some((p, l)) }) else { continue };
        let files = can_go(&place, &list, going).into_iter().map(|n| {
            let at = place.dir.join(n);
            let f = OpenOptions::new().access_mode(DELETE).share_mode(SHARE_ALL).custom_flags(NOT_THROUGH_A_LINK).open(&at)?;
            Ok((at, f))
        }).collect::<io::Result<Vec<_>>>().map_err(shut)?;
        if !files.is_empty() { out.push(Open { place, _held: held, files, list }); }
    }
    Ok(out)
}

/// Whether `take_out` can work now. Nothing is changed.
pub fn can_take_out(data: &[PathBuf], going: &[PathBuf]) -> Result<(), String> { open(data, going).map(|_| ()) }

/// Take the mods that are on out of the games, all of them or none, and what gachamod made there for them.
pub fn take_out(data: &[PathBuf], going: &[PathBuf]) -> Result<(), String> {
    for Open { place, _held, files, list } in open(data, going)? {
        for (at, f) in files {
            drop(f);
            std::fs::remove_file(&at).map_err(|e| format!("Couldn't delete {}: {e}", at.display()))?;
        }
        // what is still on it has no copy, so it's the player's from here on
        let _ = std::fs::remove_file(place.home().join(LIST));
        let made = |p: &Path| p.strip_prefix(place.root()).is_ok_and(|rel| { let rel = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"); list.made.iter().any(|m| m.eq_ignore_ascii_case(&rel)) });
        let own = place.home().join(PLUGIN_FILE);
        if place.kind == Kind::Plugin && made(&own) && !holds_something(&place.dir) { let _ = std::fs::remove_file(&own); }
        drop(_held);
        // only when nothing is left in it
        for d in place.dir.ancestors().take_while(|d| *d != place.root()).filter(|d| made(d)) { let _ = std::fs::remove_dir(d); }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
