//! Mods for games on Unreal Engine (`GameDef::paks`: Silver Palace, Neverness to Everness): sets of `.pak`, `.utoc` and
//! `.ucas` files the game loads when it starts. Owner: LIBRARY area.
//!
//! The game knows nothing of DISABLED folders, so its mods live in a Mods folder of gachamod's own, like every other
//! game's, and `sync` keeps the game's folder in step with it: the sets of the mods that are on are linked there (a hard
//! link takes no space; on another drive it is a copy), the rest are taken out. No file of the game changes.
//! - Silver Palace: the folder belongs to a plugin the game looks for (`Mods\SpLocalContent`), so no loader runs.
//! - Neverness to Everness: the folder the player's mod loader reads (`loader`), `~mods` or Aurora Launcher's. The game
//!   turns mods away without a loader (sigcheck.rs).
//! - Either game can have a switcher, a program in the game that takes mods while it runs, from a folder of its own (`switches`):
//!   Silverium (silverium.rs) and Anomaly (anomaly.rs).
//! What is wrong with a mod's files, and which of its sets are versions of one thing: checks.rs.
//!
//! gachamod only ever removes what it put there: `LIST` in that folder names each file with its size and time,
//! and a file that no longer matches was put there by somebody else and stays. The list also says whose library the files are
//! from: once that is gone (a new gachamod, another PC, another drive), the ones in the game can be the last copies, so they
//! count as the player's (`own_list`). A gachamod that was uninstalled in between is a new one too (`library`).

use crate::db::{Db, Shared};
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod anomaly;
pub(crate) mod checks;
pub mod code;
pub mod sigcheck;
pub mod silverium;
mod tool;

/// The plugin the game loads mods for, under its `Mods` folder.
const PLUGIN: &str = "SpLocalContent";
/// Where the plugin keeps its paks, from the plugin's folder.
const PAKS: [&str; 3] = ["Content", "Paks", "WindowsClient"];
/// What gachamod put in the game's folder.
const LIST: &str = "gachamod.json";
/// In gachamod's own folder, for the uninstaller (src-setup leave.rs): where those lists are, a line each, and the note it leaves
/// when it was there. Change them together, and src-tauri/windows/hooks.nsh for the note.
const LISTS: &str = "in-game-mods.txt";
const UNINSTALLED: &str = "uninstalled";
const TMP: &str = "gachamod-tmp";
/// How long changes must stay quiet before the game's folder follows.
const QUIET: Duration = Duration::from_millis(400);
/// How long a switcher that is there gets to answer. Drawing a character again takes it seconds, with a big mod more.
const ANSWERS: Duration = Duration::from_secs(20);
/// A change the game didn't hear of goes round again this soon, and the player is told after so many times.
const AGAIN: Duration = Duration::from_secs(3);
const TELL_AFTER: u32 = 3;

fn ext(name: &str) -> String { name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default() }

/// A file of a set.
pub(crate) fn is_part(name: &str) -> bool { matches!(ext(name).as_str(), "pak" | "utoc" | "ucas" | "sig") }

/// A file that makes its folder a mod. The `.ucas` holds the data, but only the other two are ever read.
pub(crate) fn makes_mod(name: &str) -> bool { matches!(ext(name).as_str(), "pak" | "utoc") }

/// "Munin_98_P.pak.disabled", the way Aurora Launcher turns a set off, or ".pak.llc", the way it leaves one out of a start
/// without mods: the name it has when it is on.
pub(crate) fn off_name(name: &str) -> Option<&str> {
    [".disabled", ".llc"].iter().find_map(|end| {
        let cut = name.len().checked_sub(end.len())?;
        (name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(end) && is_part(&name[..cut])).then(|| &name[..cut])
    })
}

/// A mod in a folder of another manager's, or of the game's: `at` is its folder, or for a set that lies there by itself the
/// set's own path without an ending.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lying { pub at: PathBuf, pub rel: String, pub on: bool }

/// The mods in `root`: every folder that holds sets is one, and so is every set lying in `root` itself.
pub(crate) fn lying_in(root: &Path) -> Vec<Lying> {
    let mut found: BTreeMap<PathBuf, bool> = BTreeMap::new();
    for f in walkdir::WalkDir::new(root).max_depth(8).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let name = f.file_name().to_string_lossy().into_owned();
        // off for one start only is on
        let off = name.to_ascii_lowercase().ends_with(".disabled");
        let own = off_name(&name).unwrap_or(&name);
        if !makes_mod(own) { continue; }
        let Some(dir) = f.path().parent() else { continue };
        let at = if dir == root { root.join(own).with_extension("") } else { dir.to_path_buf() };
        // a set is off when its .pak is: the .utoc beside it keeps its name
        let on = found.entry(at).or_insert(true);
        *on &= !off;
    }
    found.into_iter().map(|(at, on)| Lying { rel: rel_name(root, &at), at, on }).collect()
}

/// Copy a set that lies by itself (`Lying::at` without an ending) into a folder of its own.
pub(crate) fn copy_set(stem: &Path, to: &Path) -> Result<()> {
    let own = stem.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(stem.parent().unwrap_or(stem))?.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let on = off_name(&name).unwrap_or(&name);
        if is_part(on) && Path::new(on).file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == own) { std::fs::copy(f.path(), to.join(on))?; }
    }
    Ok(())
}

/// Mods in the game's folder for them that are in the library now: their files count as gachamod's, which takes them out
/// when the mod goes off. `at`: a mod's folder, or the path of a set that lies by itself, without an ending. Nothing for one
/// from anywhere else. Says which files those are, for `give_back`.
pub(crate) fn adopt_from(lib: &Library, game: &str, at: &Path) -> Vec<String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((list, dir)) = list_for(game, at) else { return Vec::new() };
    let Ok(mut placed) = own_list(&list, lib) else { return Vec::new() };
    let own = at.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let files: Vec<PathBuf> = if at.is_dir() { walkdir::WalkDir::new(at).max_depth(8).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect() }
        else { std::fs::read_dir(at.parent().unwrap_or(at)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == own)).collect() };
    // the game doesn't load a set that is off (`lying_in`), so it isn't in the way of its copy
    let off = |f: &Path| ["pak", "utoc"].iter().any(|e| f.with_extension(format!("{e}.disabled")).is_file());
    let mut taken = Vec::new();
    for f in files.iter().filter(|f| is_part(&f.to_string_lossy()) && !off(f)) {
        let Ok(m) = std::fs::metadata(f) else { continue };
        let name = rel_name(&dir, f);
        placed.others.remove(&name);
        placed.files.insert(name, stamp(&m));
        taken.push(f.to_string_lossy().into_owned());
    }
    let _ = save(&list, &placed);
    taken
}

/// Before the copy of a mod that lay in the game's folder goes (an import is taken back): the files `adopt_from` named lie there
/// again and are the player's. An error leaves the game's folder as it is, and then the copy has to stay.
pub(crate) fn give_back(game: &str, copy: &Path, lay: &[String]) -> Result<()> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut back: Vec<PathBuf> = Vec::new();
    let gone = gone_from(copy, lay);
    // the copy got other files since (an update of the mod): it's all there is
    if copy.is_dir() && gone.len() < lay.iter().filter(|f| !Path::new(f).exists()).count() { return Err(std::io::Error::from(std::io::ErrorKind::NotFound).into()); }
    for (at, now) in gone {
        if let Err(e) = at.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| put(&now, &at)) {
            for b in &back { let _ = std::fs::remove_file(b); }
            return Err(e.into());
        }
        back.push(at);
    }
    for at in lay.iter().map(Path::new) {
        let Some((list, dir)) = list_for(game, at) else { code::forget(at); continue };
        let mut placed: Placed = crate::xxmi::read_own(&list)?;
        if placed.files.remove(&rel_name(&dir, at)).is_some() { save(&list, &placed)?; }
    }
    Ok(())
}

/// After a moved folder went back: the files `tidy` had given another name or place have their own again.
pub(crate) fn as_it_lay(dir: &Path, lay: &[String]) {
    for (at, now) in gone_from(dir, lay) {
        if at.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::rename(&now, &at)).is_ok() {
            // only when nothing is left in it
            if let Some(d) = now.parent() { let _ = std::fs::remove_dir(d); }
        }
    }
}

/// The files of `lay` that aren't there, each with the file in `dir` it is now: the one of its name, on, with the most of its
/// path.
fn gone_from(dir: &Path, lay: &[String]) -> Vec<(PathBuf, PathBuf)> {
    let files: Vec<PathBuf> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect();
    lay.iter().map(PathBuf::from).filter(|at| !at.exists()).filter_map(|at| {
        let name = at.file_name()?.to_string_lossy().into_owned();
        let on = at.with_file_name(off_name(&name).unwrap_or(&name));
        let plain = |c: std::path::Component| crate::library::display_folder(&c.as_os_str().to_string_lossy()).to_lowercase();
        let alike = |f: &PathBuf| f.components().rev().zip(on.components().rev()).take_while(|(a, b)| plain(*a) == plain(*b)).count();
        let now = files.iter().max_by_key(|f| alike(f)).filter(|f| alike(f) > 0)?.clone();
        Some((at, now))
    }).collect()
}

/// The list that names a file in one of the folders the game gets mods from, and the folder its names begin in.
fn list_for(game: &str, at: &Path) -> Option<(PathBuf, PathBuf)> {
    let named = |d: &Path, n: &str| d.file_name().is_some_and(|x| x.eq_ignore_ascii_case(n));
    at.ancestors().skip(1).find_map(|d| {
        let home = if game != "sp" { Some(d).filter(|d| is_loader_dir(d)) }
            else if named(d, silverium::MODS) { Some(d) }
            else { d.ancestors().nth(PAKS.len()).filter(|p| named(p, PLUGIN) && PAKS.iter().rev().zip(d.ancestors()).all(|(p, d)| named(d, p))) };
        Some((home?.join(LIST), d.to_path_buf()))
    })
}

fn read_list(list: &Path) -> Placed { std::fs::read(list).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// Whose mods a list names: the data of one gachamod, and the Mods folder they are in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Library { id: String, mods: PathBuf }

pub(crate) fn library(db: &Db, game: &str) -> Result<Library> {
    const ID: &str = "paks.library";
    // after an uninstall the games' folders were the player's, who may have thrown their own copy away since
    let note = crate::pack::data_dir_of(db).join(UNINSTALLED);
    let known = if note.is_file() { None } else { db.setting(ID)? };
    let id = match known { Some(id) => id, None => { let id = crate::library::new_id(); db.set_setting(ID, &id)?; let _ = std::fs::remove_file(note); id } };
    Ok(Library { id, mods: crate::games::paths(db, game)?.mods_dir.unwrap_or_default().into() })
}

/// A list as this library may use it. In one from another, only the files this library has too are its own: the others can be
/// the last copies, so nothing takes them out but the player. An error when the list can't be read now.
fn own_list(list: &Path, lib: &Library) -> Result<Placed> {
    let placed: Placed = crate::xxmi::read_own(list)?;
    if placed.by == *lib { return Ok(placed); }
    // another Mods folder was picked: what is in the one before still has its copy there
    let before = Some(&placed.by).filter(|b| b.id == lib.id).map(|b| &b.mods);
    let here: BTreeSet<(String, u64, u64)> = [Some(&lib.mods), before].into_iter().flatten().filter(|_| !(placed.files.is_empty() && placed.others.is_empty()))
        .flat_map(|d| walkdir::WalkDir::new(d).into_iter().flatten()).filter(|e| e.file_type().is_file() && is_part(&e.file_name().to_string_lossy()))
        .filter_map(|e| { let s = stamp(&e.metadata().ok()?); Some((e.file_name().to_string_lossy().to_lowercase(), s.len, s.time)) }).collect();
    let all: BTreeMap<String, Stamp> = placed.files.into_iter().chain(placed.others).collect();
    let has = |n: &str| all.get(n).is_some_and(|s| {
        let name = n.rsplit('/').next().unwrap_or(n).to_lowercase();
        // `lay_out` can have put a number in front
        let bare = name.split_once('_').filter(|(d, _)| d.bytes().all(|b| b.is_ascii_digit())).map(|(_, r)| r.to_string());
        [Some(name), bare].into_iter().flatten().any(|n| here.contains(&(n, s.len, s.time)))
    });
    // gachamod's own empty .pak goes with its .utoc
    let (files, others) = all.iter().map(|(n, s)| (n.clone(), s.clone())).partition(|(n, s)| has(n) || (s.time == 0 && n.strip_suffix(".pak").is_some_and(|stem| has(&format!("{stem}.utoc")))));
    Ok(Placed { files, others, off: placed.off, made: placed.made, by: lib.clone() })
}

/// The mods in the game's own mod folder that aren't this library's. The ones another gachamod left in Silverium's too: they lie
/// there by themselves, while Silverium's app keeps each of its own in a folder.
pub(crate) fn by_hand(lib: &Library, game_dir: &Path) -> Vec<Lying> {
    let live = Place::silverium(game_dir);
    let left = not_ours(&live, lib).into_iter().filter(|l| !l.at.is_dir());
    not_ours(&Place::plugin(game_dir), lib).into_iter().chain(left).collect()
}

/// The mods in one of the folders a loader reads ("~mods") that aren't this library's.
pub(crate) fn by_hand_in(lib: &Library, game_dir: &Path, folder: &str) -> Vec<Lying> { not_ours(&Place::folder(game_dir, folder), lib) }

fn not_ours(place: &Place, lib: &Library) -> Vec<Lying> {
    let Ok(placed) = own_list(&place.home.join(LIST), lib) else { return Vec::new() };
    let ours = |l: &Lying| {
        let at = rel_name(&place.dir, &l.at);
        placed.files.keys().any(|k| makes_mod(k) && (k.rsplit_once('.').is_some_and(|(stem, _)| stem == at) || k.rsplit_once('/').is_some_and(|(dir, _)| dir == at)))
    };
    lying_in(&place.dir).into_iter().filter(|l| !ours(l)).collect()
}

// ── what is in a set ──

/// What one `.pak` or `.utoc` holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contents {
    /// The game's files it replaces or adds, as the game names them ("SilverPalace/Content/...").
    pub files: Vec<String>,
    /// What tells two sets apart that change the same thing: the ids of a `.utoc`'s chunks, a `.pak`'s paths.
    pub ids: Vec<String>,
    /// Which id is which of the files, by its own name ("SK_Body.uasset").
    pub names: Vec<(String, String)>,
    /// The version of a `.utoc`'s format. 0: it couldn't be read.
    pub version: u8,
    /// How long the `.ucas` has to be for all that the `.utoc` points to.
    pub reach: u64,
    /// What the set's own list of its files says (`checks::inside`).
    pub inside: checks::Inside,
}

struct Bytes<'a> { b: &'a [u8], at: usize }

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn u32(&mut self) -> Option<u32> { self.take(4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) }
    fn u64(&mut self) -> Option<u64> { Some(self.u32()? as u64 | (self.u32()? as u64) << 32) }
    /// Unreal's text: a length, then that many bytes, or UTF-16 when the length is negative. It ends in a zero.
    fn text(&mut self) -> Option<String> {
        let n = self.u32()? as i32;
        let s = if n < 0 {
            let b = self.take(n.unsigned_abs() as usize * 2)?;
            String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
        } else { String::from_utf8_lossy(self.take(n as usize)?).into_owned() };
        Some(s.trim_end_matches('\0').to_string())
    }
}

fn part_of(f: &mut std::fs::File, at: u64, len: u64, size: u64) -> Option<Vec<u8>> {
    // the numbers come from the file, so they are checked against its size before anything is made room for
    if at.checked_add(len)? > size { return None; }
    let mut b = vec![0u8; usize::try_from(len).ok()?];
    f.seek(SeekFrom::Start(at)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(b)
}

/// Both sorts name their files from a mount point ("../../../SilverPalace/Content/").
fn full_name(mount: &str, rel: &str) -> String {
    let all = format!("{mount}/{rel}");
    all.split('/').filter(|p| !p.is_empty() && *p != "..").collect::<Vec<_>>().join("/")
}

pub(crate) const NONE: u32 = u32::MAX;
/// The chunk that describes the set itself.
pub(crate) const SET_HEADER: u8 = 6;

/// An IoStore table of contents, version 3 (the first with a directory) and up.
fn read_utoc(path: &Path) -> Option<Contents> {
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let head = part_of(&mut f, 0, 144, size)?;
    if &head[..16] != b"-==--==--==--==-" { return None; }
    let version = head[16];
    let mut h = Bytes { b: &head, at: 20 };
    let [head_len, chunks, blocks, block_len, methods, method_len, block_size, dir_len, parts] = {
        let mut v = [0u64; 9];
        for x in &mut v { *x = h.u32()? as u64; }
        v
    };
    let (flags, seeds, loose) = (head[80], u32::from_le_bytes(head[84..88].try_into().ok()?) as u64, u32::from_le_bytes(head[96..100].try_into().ok()?) as u64);
    let lists = part_of(&mut f, head_len, chunks * 22, size)?;
    let (chunk_ids, places) = lists.split_at(chunks as usize * 12);
    let id = |i: usize| -> String { chunk_ids[i * 12..][..12].iter().map(|b| format!("{b:02x}")).collect() };
    let ids = (0..chunks as usize).filter(|i| chunk_ids[i * 12 + 11] != SET_HEADER).map(id).collect();
    let mut at = head_len + chunks * 22 + if version >= 4 { seeds * 4 } else { 0 } + if version >= 5 { loose * 4 } else { 0 };
    // where each piece of the data is: 5 bytes for the place, 3 for its length, 3 for its length unpacked, 1 for how it's packed
    let pieces = if block_len == 12 { part_of(&mut f, at, blocks * 12, size)? } else { return None };
    let number = |b: &[u8]| b.iter().rev().fold(0u64, |n, x| n << 8 | *x as u64);
    // more than one .ucas: each has a part, and which isn't looked at
    let reach = if parts > 1 { 0 } else { pieces.chunks_exact(12).map(|p| number(&p[..5]) + number(&p[5..8])).max().unwrap_or(0) };
    at += blocks * block_len + methods * method_len;
    // signed: two signatures and a hash for every block
    if flags & 4 != 0 {
        let n = u32::from_le_bytes(part_of(&mut f, at, 4, size)?.try_into().ok()?) as u64;
        at += 4 + n * 2 + blocks * 20;
    }
    // an encrypted one keeps its ids readable, and only its names are lost
    let names = part_of(&mut f, at, dir_len, size)?;
    let names = if dir_len == 0 || flags & 2 != 0 { Vec::new() } else { directory(&names).unwrap_or_default() };
    // the chunk that says what each file of the set brings along. Unreal never packs that one
    let header = (0..chunks as usize).find(|i| chunk_ids[i * 12 + 11] == SET_HEADER).filter(|_| flags & 2 == 0 && parts <= 1).and_then(|i| {
        let place = &places[i * 10..][..10];
        let big = |b: &[u8]| b.iter().fold(0u64, |n, x| n << 8 | *x as u64);
        let piece = pieces.chunks_exact(12).nth(usize::try_from(big(&place[..5]).checked_div(block_size)?).ok()?).filter(|p| p[11] == 0)?;
        let mut data = std::fs::File::open(path.with_extension("ucas")).ok()?;
        let len = data.metadata().ok()?.len();
        part_of(&mut data, number(&piece[..5]), big(&place[5..]), len)
    });
    let by_id: Vec<(String, &str)> = names.iter().filter(|(_, i)| (*i as u64) < chunks).map(|(n, i)| (id(*i as usize), n.as_str())).collect();
    let inside = header.and_then(|h| checks::inside(&h, &by_id)).unwrap_or_default();
    let short = |n: &str| n.rsplit('/').next().unwrap_or(n).to_string();
    let named = by_id.iter().map(|(id, n)| (id.clone(), short(n))).collect();
    Some(Contents { files: names.iter().map(|(n, _)| n.clone()).collect(), ids, names: named, version, reach, inside })
}

/// The names in a `.utoc`, each with the number of its chunk: folders and files as linked lists of numbers into one table of texts.
fn directory(b: &[u8]) -> Option<Vec<(String, u32)>> {
    let mut r = Bytes { b, at: 0 };
    let mount = r.text()?;
    let table = |r: &mut Bytes, width: usize| -> Option<Vec<Vec<u32>>> {
        let n = r.u32()? as usize;
        if n.checked_mul(width * 4)? > r.b.len() - r.at { return None; }
        (0..n).map(|_| (0..width).map(|_| r.u32()).collect()).collect()
    };
    let (dirs, files) = (table(&mut r, 4)?, table(&mut r, 3)?);
    let n = r.u32()? as usize;
    if n > r.b.len() { return None; }
    let names: Vec<String> = (0..n).map(|_| r.text()).collect::<Option<_>>()?;
    let name = |i: u32| names.get(i as usize).map(String::as_str).unwrap_or_default();
    let mut out = Vec::new();
    // each folder and file is in the lists once: a damaged table that goes round in circles ends here
    let (mut dirs_left, mut files_left) = (dirs.len(), files.len());
    let mut open = vec![(0u32, String::new())];
    while let Some((i, at)) = open.pop() {
        let Some(d) = dirs.get(i as usize) else { continue };
        if dirs_left == 0 { break; }
        dirs_left -= 1;
        let here = if d[0] == NONE { at.clone() } else { format!("{at}/{}", name(d[0])) };
        let mut f = d[3];
        while let Some(e) = files.get(f as usize) {
            if files_left == 0 { break; }
            files_left -= 1;
            out.push((full_name(&mount, &format!("{here}/{}", name(e[0]))), e[2]));
            f = e[1];
        }
        if d[2] != NONE { open.push((d[2], at)); }
        if d[1] != NONE { open.push((d[1], here)); }
    }
    Some(out)
}

const PAK_MAGIC: u32 = 0x5A6F_12E1;
/// The end of a `.pak` of version 10 to 12, the ones with a directory.
const PAK_END: u64 = 221;

fn read_pak(path: &Path) -> Option<Contents> {
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let end = part_of(&mut f, size.checked_sub(PAK_END)?, PAK_END, size)?;
    let mut e = Bytes { b: &end, at: 17 };
    let (magic, version, at, len) = (e.u32()?, e.u32()?, e.u64()?, e.u64()?);
    // 12 has the same parts, its names as UTF-8
    if magic != PAK_MAGIC || !(10..=12).contains(&version) || end[16] != 0 { return None; }
    let index = part_of(&mut f, at, len, size)?;
    let mut r = Bytes { b: &index, at: 0 };
    let mount = r.text()?;
    r.take(12)?;
    if r.u32()? != 0 { r.take(36)?; }
    if r.u32()? == 0 { return Some(Contents::default()); }
    let (at, len) = (r.u64()?, r.u64()?);
    let dir = part_of(&mut f, at, len, size)?;
    let mut r = Bytes { b: &dir, at: 0 };
    let mut files = Vec::new();
    for _ in 0..r.u32()? {
        let folder = r.text()?;
        for _ in 0..r.u32()? {
            files.push(full_name(&mount, &format!("{folder}/{}", r.text()?)));
            r.u32()?;
        }
    }
    let ids = files.iter().map(|f| f.to_ascii_lowercase()).collect();
    let names = files.iter().map(|f| (f.to_ascii_lowercase(), f.rsplit('/').next().unwrap_or(f).to_string())).collect();
    Some(Contents { files, ids, names, ..Default::default() })
}

type Known = HashMap<PathBuf, (u64, SystemTime, Arc<Contents>)>;

/// What a `.pak` or `.utoc` holds, read once for as long as its size and time stay. Empty for one that can't be read.
pub(crate) fn contents(path: &Path, len: u64, time: SystemTime) -> Arc<Contents> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    let known = KNOWN.get_or_init(Default::default);
    if let Some((l, t, c)) = known.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
        if *l == len && *t == time { return c.clone(); }
    }
    let c = Arc::new(if ext(&path.to_string_lossy()) == "utoc" { read_utoc(path) } else { read_pak(path) }.unwrap_or_default());
    known.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), (len, time, c.clone()));
    c
}

/// The character these files dress, by the game's own name for it: ".../CharRes/Hero/Munin/Default/..." is Munin. None
/// for files of several.
pub(crate) fn hero<'a>(files: impl Iterator<Item = &'a String>) -> Option<String> {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for f in files {
        let mut parts = f.split('/').skip_while(|p| !p.eq_ignore_ascii_case("CharRes")).skip(1);
        if !parts.next().is_some_and(|p| p.eq_ignore_ascii_case("Hero")) { continue; }
        if let Some(n) = parts.next() { *seen.entry(n).or_default() += 1; }
    }
    most(seen.into_iter().map(|(n, c)| (n.to_string(), c)))
}

/// The one that has nearly all of them.
fn most(seen: impl Iterator<Item = (String, usize)>) -> Option<String> {
    let seen: Vec<_> = seen.collect();
    let all: usize = seen.iter().map(|(_, n)| n).sum();
    seen.into_iter().find(|(_, n)| n * 10 >= all * 9).map(|(n, _)| n)
}

/// The character a mod's files dress, for its folder that was read already. `known` says who a name in the game's paths is:
/// a game without Silver Palace's folders names the character somewhere on the way.
pub(crate) fn hero_of(here: &crate::library::Listing, known: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut sets = Vec::new();
    here.files(10, &|_| true, &mut |_, _, s| if makes_mod(&s.name) { sets.push(contents(&s.path, s.len, s.time)); });
    let files = || sets.iter().flat_map(|c| &c.files);
    if let Some(h) = hero(files()) { return known(&h); }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for f in files() {
        // the file's own name isn't a folder
        let dirs = f.rsplit_once('/').map_or("", |(d, _)| d);
        // "025_hathor", and "025_hathor_1" for another outfit
        let who = |d: &str| known(d).or_else(|| {
            let bare = d.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix('_').filter(|b| b.len() < d.len() - 1)?;
            known(bare).or_else(|| known(bare.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('_')))
        });
        if let Some(n) = dirs.split('/').find_map(who) { *seen.entry(n).or_default() += 1; }
    }
    most(seen.into_iter())
}

fn sets_in(dir: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(dir).max_depth(10).into_iter()
        .filter_entry(|e| e.depth() == 0 || !crate::library::is_disabled_name(&e.file_name().to_string_lossy()))
        .flatten().filter(|e| e.file_type().is_file() && is_part(&e.file_name().to_string_lossy())).map(|e| e.into_path()).collect()
}

pub(crate) fn holds_set(dir: &Path) -> bool { sets_in(dir).iter().any(|f| makes_mod(&f.to_string_lossy())) }

/// What an archive says of its mod in Aurora Launcher's `mod.json`.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct About { pub name: Option<String>, pub version: Option<String> }

/// Bring an unpacked archive into the shape of a mod's folder: a set Aurora Launcher had turned off is on again, and one
/// packed with the game's folders around it ("Mods/SpLocalContent/Content/Paks/WindowsClient", "HT/Content/Paks/~mods") sits
/// where they began, with what lay on the way there. No file is deleted: the folder can be the only one there is.
pub(crate) fn tidy(staging: &Path) -> About {
    let mut about = About::default();
    let mut sets: BTreeSet<PathBuf> = BTreeSet::new();
    for e in walkdir::WalkDir::new(staging).max_depth(12).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(on) = off_name(&name) {
            let to = e.path().with_file_name(on);
            if !to.exists() { let _ = std::fs::rename(e.path(), to); }
        }
        if is_part(off_name(&name).unwrap_or(&name)) { if let Some(d) = e.path().parent() { sets.insert(d.to_path_buf()); } }
        if name.eq_ignore_ascii_case("mod.json") && about == About::default() {
            let v: serde_json::Value = std::fs::read(e.path()).ok().filter(|b| b.len() < 1 << 20).and_then(|b| serde_json::from_str(crate::ini::decode(&b).trim()).ok()).unwrap_or_default();
            // "Name" for Aurora Launcher, "name" for NTEMM
            let text = |k: &str| v.get(k).or_else(|| v.get(k.to_lowercase())).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty() && s.len() < 120).map(str::to_string);
            about = About { name: text("Name"), version: text("Version") };
        }
    }
    for d in sets {
        let Ok(rel) = d.strip_prefix(staging) else { continue };
        let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
        // "~mods" and Aurora's folder mean the game's also without the way there
        if !parts.iter().any(|p| matches!(p.as_str(), "paks" | "~mods" | "auroramods")) { continue; }
        let Some(first) = parts.iter().position(|p| matches!(p.as_str(), "mods" | "silver palace" | "silverpalace" | "splocalcontent" | "content" | "paks" | "neverness to everness" | "client" | "windowsnoeditor" | "ht" | "~mods" | "auroramods")) else { continue };
        // folders of the mod's own below the game's stay ("~mods/Bunny" and "~mods/Bunny/Hat")
        let last = parts.iter().rposition(|p| matches!(p.as_str(), "paks" | "windowsclient" | "~mods" | "auroramods")).unwrap_or(first);
        let base = rel.components().take(first).fold(staging.to_path_buf(), |p, c| p.join(c));
        let to = rel.components().skip(last + 1).fold(base.clone(), |p, c| p.join(c));
        let _ = std::fs::create_dir_all(&to);
        let up = |from: &Path, to: &Path, dirs: bool| for f in std::fs::read_dir(from).into_iter().flatten().flatten().filter(|f| dirs || f.path().is_file()) {
            let at = to.join(f.file_name());
            if !at.exists() { let _ = std::fs::rename(f.path(), at); }
        };
        up(&d, &to, true);
        let top = rel.components().take(first + 1).fold(staging.to_path_buf(), |p, c| p.join(c));
        for on_the_way in d.ancestors().skip(1).take_while(|a| a.starts_with(&top)) { up(on_the_way, &base, false); }
        for e in walkdir::WalkDir::new(&top).contents_first(true).into_iter().flatten().filter(|e| e.file_type().is_dir()) { let _ = std::fs::remove_dir(e.path()); }
    }
    about
}

/// The file that says what gachamod's own Mods folder is for, and that it may be made again.
pub(crate) const HOME_NOTE: &str = "About this folder.txt";

/// The folder gachamod keeps this game's mods in, made when it isn't there yet.
pub(crate) fn make_home(db: &Db, g: &crate::games::GameDef) -> Option<PathBuf> {
    let home = crate::pack::data_dir_of(db).join(g.name);
    let mods = home.join("Mods");
    std::fs::create_dir_all(&mods).ok()?;
    let note = home.join(HOME_NOTE);
    if !note.is_file() {
        let _ = std::fs::write(note, format!("gachamod keeps your {} mods in the Mods folder here. The ones that are on are also in the game's own folder, where the game looks for them when it starts.\r\n", g.name));
    }
    Some(mods)
}

/// A set with the game's own scripts in it. They are copies of the ones the game had when the mod was made, so after a
/// game update the mod brings the old ones back.
pub(crate) fn has_scripts<'a>(mut files: impl Iterator<Item = &'a String>) -> bool { files.any(|f| ext(f) == "luac") }

// ── the game's folder ──

/// The plugin's folder in a game folder.
pub fn plugin_dir(game_dir: &Path) -> PathBuf { game_dir.join("Mods").join(PLUGIN) }

/// Aurora Launcher's folder for mods, in `Content\Paks`.
pub(crate) const AURORA: &str = "AuroraMods";
/// The one every other loader reads.
pub(crate) const TILDE_MODS: &str = "~mods";

/// One of the folders a loader reads, by where it is.
fn is_loader_dir(d: &Path) -> bool {
    let named = |d: &Path, n: &str| d.file_name().is_some_and(|x| x.eq_ignore_ascii_case(n));
    (named(d, TILDE_MODS) || named(d, AURORA)) && d.parent().is_some_and(|p| named(p, "Paks"))
}

/// The mod loader a game that turns mods away without one has.
#[derive(Debug, Clone, PartialEq)]
pub enum Loader {
    /// Aurora Launcher, which puts itself into the game only when the game is started from there.
    Aurora,
    /// A program file beside the game's exe that comes along with every start, by its name.
    InGame(String),
}

/// What can be seen of a loader in the game's project folder. One that is started by hand from somewhere else can't.
pub fn loader(game_dir: &Path) -> Option<Loader> {
    let win = silverium::beside_exe(game_dir);
    let mut files: Vec<String> = [win.clone(), win.join("plugins")].iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| ext(n) == "asi").collect();
    files.sort();
    // AyakaNTEBypasser.asi, UniversalSigBypasser.asi
    if let Some(n) = files.iter().find(|n| { let n = n.to_lowercase(); n.contains("bypass") || n.contains("greendamn") }) { return Some(Loader::InGame(n[..n.len() - 4].to_string())); }
    game_dir.join("Content").join("Paks").join(AURORA).is_dir().then_some(Loader::Aurora)
}

/// The name of the loader seen in a game's folder, for a game that needs one. gachamod's own counts while it is wanted, also
/// when it is out of the game after a start without mods.
pub(crate) fn loader_name(db: &Db, g: &crate::games::GameDef, game_dir: &Path) -> Option<String> {
    if g.id != "nte" { return None; }
    if switches(db, g.id) { return Some("Anomaly".into()); }
    if sigcheck::on(db, g.id) { return Some(sigcheck::NAME.into()); }
    loader(&g.project_in(game_dir)?).map(|l| match l { Loader::Aurora => "Aurora Launcher".into(), Loader::InGame(n) => n })
}

/// Where the game looks for mods.
pub fn target(game_dir: &Path) -> PathBuf { PAKS.iter().fold(plugin_dir(game_dir), |d, p| d.join(p)) }

/// What a file looked like when gachamod put it there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Stamp { len: u64, time: u64 }

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Placed {
    /// Whose the files are.
    by: Library,
    files: BTreeMap<String, Stamp>,
    /// What another library put there: the player's.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    others: BTreeMap<String, Stamp>,
    /// The `.pak`s of mods that are off and lie here all the same (`Job::lay`).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    off: BTreeSet<String>,
    /// The plugin's own file and the folders gachamod made, from the game folder, outermost first.
    made: Vec<String>,
}

fn stamp(m: &std::fs::Metadata) -> Stamp {
    let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
    Stamp { len: m.len(), time: t }
}

#[derive(Debug, Clone, PartialEq)]
enum Source {
    File(PathBuf),
    /// The empty `.pak` an IoStore set needs beside it, for a mod that came without one.
    Empty,
    /// The `.sig` of this `.pak` (None: the empty one), see `signature`.
    Sig(Option<PathBuf>),
}

/// What a sync did.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Synced {
    pub added: u32,
    pub removed: u32,
    /// Files the running game holds, still to be taken out.
    pub busy: u32,
    /// The mods were switched in the running game too, or what kept one from it. None: it doesn't switch there.
    pub live: Option<std::result::Result<(), Kept>>,
    /// The switcher in the running game was busy, so the game may not have this yet: it has to be tried again.
    #[serde(skip)]
    pub missed: bool,
    /// Which mods are on changed, without a file coming or going, and no running game heard of it.
    #[serde(skip)]
    turned: bool,
    /// Programs of mods came or are to go (code.rs) while the game runs, which only notices at its next start.
    #[serde(skip)]
    pub next_start: bool,
}

/// What kept a mod from switching in the running game.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Kept {
    /// In the switcher's own words.
    Failed(String),
    /// It can't load these while the game runs: sets by name, and mods by name from `Job::run` on.
    AtStart(Vec<String>),
    /// The mods are in, and a character still looks as before.
    Undrawn,
    /// The player reloaded the world in Anomaly's window: changes wait until they do it again.
    World,
}
impl From<String> for Kept { fn from(s: String) -> Self { Kept::Failed(s) } }
impl From<&str> for Kept { fn from(s: &str) -> Self { Kept::Failed(s.into()) } }

/// What switches mods in the running game: `paks/silverium.rs`, `paks/anomaly.rs`, and a stand-in in the tests.
pub(crate) trait Swap {
    /// The `.pak` files in use, with / and in small letters.
    fn mounted(&self) -> std::result::Result<Vec<String>, Kept>;
    fn add(&self, pak: &Path) -> std::result::Result<(), Kept>;
    fn drop(&self, pak: &Path) -> std::result::Result<(), Kept>;
    /// The same for one whose files stay where they are: it may wait for `show`, so the game hears of a whole change at once.
    fn rest(&self, pak: &Path) -> std::result::Result<(), Kept> { self.drop(pak) }
    /// Draw what changed again.
    fn show(&self) -> std::result::Result<(), Kept>;
    /// The version of the program in the game.
    fn version(&self) -> String { String::new() }
    /// Whether it said no to this set while this game ran. None: it doesn't keep that.
    fn wont(&self, _pak: &Path) -> Option<bool> { None }
}

/// One of the places the game can get mods from.
struct Place {
    game_dir: PathBuf,
    /// Where the list of gachamod's own files is.
    home: PathBuf,
    dir: PathBuf,
    /// The game needs the plugin's own file there.
    plugin: bool,
    /// The game only takes a `.pak` with a `.sig` and a name that ends in "_P" (Neverness).
    signed: bool,
}
impl Place {
    /// The plugin's folder: the game loads it by itself.
    fn plugin(game_dir: &Path) -> Self { Place { game_dir: game_dir.into(), home: plugin_dir(game_dir), dir: target(game_dir), plugin: true, signed: false } }
    /// Silverium's: only its program in the game loads it.
    fn silverium(game_dir: &Path) -> Self { let dir = silverium::mods_dir(game_dir); Place { game_dir: game_dir.into(), home: dir.clone(), dir, plugin: false, signed: false } }
    /// Anomaly's, in gachamod's own data: nothing of it in the game's folder.
    fn anomaly(data_dir: &Path) -> Self { let dir = anomaly::mods_dir(data_dir); Place { game_dir: data_dir.into(), home: dir.clone(), dir, plugin: false, signed: false } }
    /// A folder in `Content\Paks` that a loader reads.
    fn folder(game_dir: &Path, name: &str) -> Self { let dir = game_dir.join("Content").join("Paks").join(name); Place { game_dir: game_dir.into(), home: dir.clone(), dir, plugin: false, signed: name == TILDE_MODS } }
}

/// Mods with whether they are on.
type Lay = Vec<(PathBuf, bool)>;
fn all_on(mods: &[PathBuf]) -> Lay { mods.iter().map(|m| (m.clone(), true)).collect() }

/// The files to have in the game's folder for these mods (their folders), by name. Two sets of one name get a number in
/// front, since the end of the name is the order the game loads them in ("_99_P"). `signed`: each gets a `.sig` of its own, also a mod
/// that brings one, which is mostly a copy of some other file's.
/// Also the `.pak`s of the mods that are off. A set has the same name whether it's on or off, as long as the mods come in the same order.
fn lay_out(mods: &Lay, signed: bool) -> (BTreeMap<String, Source>, BTreeSet<String>) {
    let mut out: BTreeMap<String, Source> = BTreeMap::new();
    let (mut taken, mut off): (BTreeSet<String>, BTreeSet<String>) = Default::default();
    // a mod inside another one: its files are there once, and on when either says so
    let any_off = mods.iter().any(|(_, on)| !on);
    let on: BTreeSet<PathBuf> = if any_off { mods.iter().filter(|(_, on)| *on).flat_map(|(d, _)| sets_in(d)).map(|f| f.with_extension("")).collect() } else { BTreeSet::new() };
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    for (dir, _) in mods {
        let mut sets: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        for f in sets_in(dir) { sets.entry(f.with_extension("")).or_default().push(f); }
        // of several versions of one thing only one goes in: the game would show the last by name
        for left in checks::left_out(dir, sets.keys()) { sets.remove(&left); }
        for (stem, files) in sets {
            if any_off && !seen.insert(stem.clone()) { continue; }
            let has = |x: &str| files.iter().any(|f| ext(&f.to_string_lossy()) == x);
            if !has("pak") && !has("utoc") { continue; }
            let mut own = no_tank(stem.file_name().unwrap_or_default().to_string_lossy().into_owned(), &stem);
            if signed && !own.to_lowercase().ends_with("_p") { own.push_str("_P"); }
            let mut name = own.clone();
            for n in 2.. {
                if taken.insert(name.to_lowercase()) { break; }
                name = format!("{n}_{own}");
            }
            if any_off && !on.contains(&stem) { off.insert(format!("{name}.pak")); }
            if !has("pak") { out.insert(format!("{name}.pak"), Source::Empty); }
            if signed { out.insert(format!("{name}.sig"), Source::Sig(files.iter().find(|f| ext(&f.to_string_lossy()) == "pak").cloned())); }
            for f in files.into_iter().filter(|f| !signed || ext(&f.to_string_lossy()) != "sig") { out.insert(format!("{name}.{}", ext(&f.to_string_lossy())), Source::File(f)); }
        }
    }
    (out, off)
}

/// Anomaly leaves every file out that has "tank" or "panzer" in its name, a tank top too, and says nothing. A mod that is no vehicle gets
/// a name without those letters in a row.
fn no_tank(name: String, set: &Path) -> String {
    let lower = name.to_ascii_lowercase();
    let Some(at) = ["tank", "panzer"].iter().find_map(|w| lower.find(w)) else { return name };
    if checks::is_vehicle(set) { return name; }
    no_tank(format!("{}_{}", &name[..at + 2], &name[at + 2..]), set)
}

/// How a `.sig` of this game begins, from one of its own: the kind of file, its version, and the studio's signature, which can't be made and
/// which the mod loader keeps the game from reading. None: the game has no such files, so its mods need none.
fn signature_head(paks: &Path) -> Option<Vec<u8>> {
    let own = std::fs::read_dir(paks).ok()?.flatten().map(|e| e.path()).filter(|p| ext(&p.to_string_lossy()) == "sig").min_by_key(|p| p.metadata().map_or(u64::MAX, |m| m.len()))?;
    let b = std::fs::read(own).ok()?;
    let len = u32::from_le_bytes(b.get(8..12)?.try_into().ok()?) as usize;
    (b[..4] == 0x7383_2DAA_u32.to_le_bytes()).then(|| b.get(..12 + len).map(<[u8]>::to_vec)).flatten()
}
const SIGNED_BLOCK: u64 = 64 * 1024;
fn signature_len(head: usize, pak: u64) -> u64 { head as u64 + 4 + 4 * pak.div_ceil(SIGNED_BLOCK) }
/// The `.sig` of a `.pak`: that beginning, then a checksum for every 64 KB. The game leaves out a `.pak` without one.
fn signature(head: &[u8], pak: Option<&Path>) -> std::io::Result<Vec<u8>> {
    let mut from: Box<dyn std::io::Read> = match pak { Some(p) => Box::new(std::fs::File::open(p)?), None => Box::new(std::io::Cursor::new(empty_pak())) };
    let (mut sums, mut block) = (Vec::new(), Vec::with_capacity(SIGNED_BLOCK as usize));
    loop {
        block.clear();
        if std::io::Read::read_to_end(&mut std::io::Read::take(&mut from, SIGNED_BLOCK), &mut block)? == 0 { break; }
        sums.push(crc32fast::hash(&block));
    }
    let mut out = head.to_vec();
    out.extend((sums.len() as u32).to_le_bytes());
    for s in sums { out.extend(s.to_le_bytes()); }
    Ok(out)
}

/// Make the folder and note each one that wasn't there.
fn make_dirs(game_dir: &Path, dir: &Path, made: &mut Vec<String>) -> Result<()> {
    let rel = dir.strip_prefix(game_dir).unwrap_or(dir);
    let mut at = game_dir.to_path_buf();
    for p in rel.components() {
        at.push(p);
        if at.is_dir() { continue; }
        std::fs::create_dir(&at)?;
        made.push(rel_name(game_dir, &at));
    }
    Ok(())
}

fn rel_name(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// Link `from` to `to`, or copy it when they are on different drives. The copy keeps the file's time.
fn put(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::hard_link(from, to).is_ok() { return Ok(()); }
    let tmp = to.with_file_name(format!("{}.{TMP}", to.file_name().unwrap_or_default().to_string_lossy()));
    let done = std::fs::copy(from, &tmp).and_then(|_| {
        let time = std::fs::metadata(from)?.modified()?;
        std::fs::File::options().write(true).open(&tmp)?.set_modified(time)?;
        std::fs::rename(&tmp, to)
    });
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    done
}

/// Bring the game's folder in step: exactly these mods' files, and everything somebody else put there.
#[cfg(test)]
fn apply(game_dir: &Path, mods: &[PathBuf]) -> Result<Synced> { apply_in(&Place::plugin(game_dir), &Library::default(), mods, None) }

/// One at a time in the game's folders and their lists.
static ONE: Mutex<()> = Mutex::new(());

/// The same for either place. `swap`: the running game takes the change too.
#[cfg(test)]
fn apply_in(place: &Place, lib: &Library, mods: &[PathBuf], swap: Option<&dyn Swap>) -> Result<Synced> { apply_lay(place, lib, &all_on(mods), swap) }
fn apply_lay(place: &Place, lib: &Library, mods: &Lay, swap: Option<&dyn Swap>) -> Result<Synced> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (game_dir, dir) = (place.game_dir.as_path(), place.dir.clone());
    let list = place.home.join(LIST);
    let mut placed = own_list(&list, lib)?;
    let mut want: BTreeMap<String, (Source, Stamp)> = BTreeMap::new();
    let head = if place.signed && !mods.is_empty() { signature_head(&game_dir.join("Content").join("Paks")) } else { None };
    let (from, off) = lay_out(mods, head.is_some());
    for (name, from) in from {
        let s = match &from {
            Source::Sig(pak) => {
                let of = match pak { Some(p) => match std::fs::metadata(p) { Ok(m) => stamp(&m), Err(_) => continue }, None => Stamp { len: empty_pak().len() as u64, time: 0 } };
                Stamp { len: signature_len(head.as_ref().map_or(0, Vec::len), of.len), time: of.time }
            }
            Source::File(p) => match std::fs::metadata(p) { Ok(m) => stamp(&m), Err(_) => continue },
            Source::Empty => Stamp { len: empty_pak().len() as u64, time: 0 },
        };
        want.insert(name, (from, s));
    }
    let want_names: BTreeSet<String> = want.keys().cloned().collect();
    let mut done = Synced::default();
    if want.is_empty() && !list.is_file() { done.live = swap.map(|_| Ok(())); return Ok(done); }
    // a mod the game uses is dropped there before its files go
    let mounted = swap.map(|s| s.mounted());
    // without its list nobody knows what the game has, and nothing is switched on a guess
    let lost = mounted.as_ref().and_then(|m| m.as_ref().err().cloned());
    let swap = swap.filter(|_| lost.is_none());
    let used = |name: &str| mounted.as_ref().is_some_and(|m| m.as_ref().is_ok_and(|m| m.contains(&dir.join(name).to_string_lossy().replace('\\', "/").to_lowercase())));
    let (mut trouble, mut switched, mut dropped) = (None, 0, BTreeSet::new());

    let on_disk = |name: &str| std::fs::symlink_metadata(dir.join(name)).ok().map(|m| stamp(&m));
    // an empty .pak has the time it was written, which nobody knows beforehand: its size says enough
    let same = |a: &Stamp, b: &Stamp| a.len == b.len && (a.time == b.time || a.time == 0 || b.time == 0);
    placed.others.retain(|name, was| on_disk(name).is_some_and(|now| same(&now, was)));
    for (name, was) in std::mem::take(&mut placed.files) {
        let Some(now) = on_disk(&name) else { continue };
        // the library's file is this one (a hard link), so what is written into it is here at once
        let (ours, current) = (same(&now, &was), want.get(&name).is_some_and(|(_, s)| same(s, &now)));
        if !ours && !current { continue; }
        if ours && current { placed.files.insert(name, was); continue; }
        // any file of a set changes the whole set
        let pak = Path::new(&name).with_extension("pak").to_string_lossy().into_owned();
        if let Some(s) = swap.filter(|_| used(&pak) && !dropped.contains(&pak)) {
            match s.drop(&dir.join(&pak)) { Ok(()) => switched += 1, Err(e) => { trouble.get_or_insert(e); } }
            dropped.insert(pak);
        }
        if current { placed.files.insert(name, now); continue; }
        match std::fs::remove_file(dir.join(&name)) {
            Ok(()) => done.removed += 1,
            Err(_) => { done.busy += 1; placed.files.insert(name, was); }
        }
    }

    // a file of somebody else's under the name one of ours would get: the same mod, put there by hand
    let new: Vec<(String, Source, Stamp)> = want.into_iter().filter(|(n, _)| !placed.files.contains_key(n) && on_disk(n).is_none()).map(|(n, (f, s))| (n, f, s)).collect();
    if !new.is_empty() {
        make_dirs(game_dir, &dir, &mut placed.made)?;
        let own = place.home.join(format!("{PLUGIN}.uplugin"));
        if place.plugin && !own.is_file() {
            std::fs::write(&own, plugin_file())?;
            placed.made.push(rel_name(game_dir, &own));
        }
        for (name, _, s) in &new { placed.files.insert(name.clone(), s.clone()); }
        // before the files: if gachamod is closed halfway, the next sync still knows they are its own
        save(&list, &placed)?;
        // the .pak last: a switcher that watches the folder takes a set once it sees that
        let (paks, rest): (Vec<_>, Vec<_>) = new.iter().partition(|(n, _, _)| ext(n) == "pak");
        for (name, from, _) in rest.into_iter().chain(paks) {
            let to = dir.join(name);
            match from {
                Source::File(p) => put(p, &to),
                Source::Empty => std::fs::write(&to, empty_pak()),
                // with the time of its .pak, so another version of that gets a new one
                Source::Sig(pak) => signature(head.as_deref().unwrap_or_default(), pak.as_deref()).and_then(|b| std::fs::write(&to, b)).and_then(|()| match pak {
                    Some(p) => std::fs::File::options().write(true).open(&to)?.set_modified(std::fs::metadata(p)?.modified()?),
                    None => Ok(()),
                }),
            }?;
            done.added += 1;
        }
    }
    if let Some(s) = swap {
        // what is off is written down before the game hears of it (anomaly.rs `write_settings`)
        if !off.is_empty() || !placed.off.is_empty() { placed.off = off.clone(); save(&list, &placed)?; }
        for name in placed.files.keys().filter(|n| ext(n) == "pak" && want_names.contains(*n)) {
            let done = if off.contains(name) { if !used(name) || dropped.contains(name) { continue; } s.rest(&dir.join(name)) }
                else if dropped.contains(name) || !used(name) { s.add(&dir.join(name)) } else { continue };
            match done { Ok(()) => switched += 1, Err(e) => { trouble.get_or_insert(e); } }
        }
        if switched > 0 { if let Err(e) = s.show() { trouble.get_or_insert(e); } }
        done.live = Some(trouble.map_or(Ok(()), Err));
    }
    if let Some(e) = lost { done.live = Some(Err(e)); }
    done.turned = swap.is_none() && placed.off != off;
    placed.off = off;
    if placed.files.is_empty() {
        let _ = std::fs::remove_file(&list);
        // folders with something in them stay, whoever it is from
        for m in placed.made.iter().rev() {
            let p = game_dir.join(m);
            if p == place.home.join(format!("{PLUGIN}.uplugin")) { let others = std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()); if !others { let _ = std::fs::remove_file(&p); } }
            else { let _ = std::fs::remove_dir(&p); }
        }
        placed.made.retain(|m| game_dir.join(m).exists());
        if !placed.made.is_empty() || !placed.others.is_empty() { save(&list, &placed)?; }
    } else { save(&list, &placed)?; }
    Ok(done)
}

fn save(list: &Path, placed: &Placed) -> Result<()> {
    let text = serde_json::to_vec_pretty(placed)?;
    if std::fs::read(list).is_ok_and(|b| b == text) { return Ok(()); }
    crate::xxmi::write_atomic(list, &text)
}

/// The plugin's own file, which the game needs to look in its folder.
fn plugin_file() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "FileVersion": 3, "Version": 1, "VersionName": "1.0", "FriendlyName": "Local Content", "Description": "Made by gachamod for the mods it turns on",
        "CanContainContent": true, "EnabledByDefault": true, "Installed": false,
    })).unwrap_or_default()
}

/// A `.pak` with nothing in it (version 11). Unreal mounts a `.utoc` only through the `.pak` of the same name.
pub(crate) fn empty_pak() -> Vec<u8> {
    const NO_HASHES: [u8; 20] = [0x05, 0xfe, 0x40, 0x57, 0x53, 0x16, 0x6f, 0x12, 0x55, 0x59, 0xe7, 0xc9, 0xac, 0x55, 0x86, 0x54, 0xf1, 0x07, 0xc7, 0xe9];
    const NO_FOLDERS: [u8; 20] = [0x90, 0x69, 0xca, 0x78, 0xe7, 0x45, 0x0a, 0x28, 0x51, 0x73, 0x43, 0x1b, 0x3e, 0x52, 0xc5, 0xc2, 0x52, 0x99, 0xe4, 0x73];
    const INDEX: [u8; 20] = [0xac, 0xe8, 0x57, 0xfc, 0x06, 0x8a, 0x79, 0x1c, 0xa3, 0x24, 0xa9, 0x9e, 0x38, 0x4f, 0x06, 0x29, 0xd1, 0x8c, 0x6c, 0x4d];
    let mut b = Vec::with_capacity(347);
    b.extend(10u32.to_le_bytes());
    b.extend(b"../../../\0");
    b.extend([0; 12]);
    for (at, len, hash) in [(0x72u64, 8u64, NO_HASHES), (0x7a, 4, NO_FOLDERS)] {
        b.extend(1u32.to_le_bytes());
        b.extend(at.to_le_bytes());
        b.extend(len.to_le_bytes());
        b.extend(hash);
    }
    // no entries, then the two empty lists the numbers above point to, then the end's encryption key
    b.extend([0; 8 + 12 + 17]);
    b.extend(PAK_MAGIC.to_le_bytes());
    b.extend(11u32.to_le_bytes());
    b.extend(0u64.to_le_bytes());
    b.extend(0x72u64.to_le_bytes());
    b.extend(INDEX);
    b.extend([0; 160]);
    b
}

/// The folder with the game's own exe, where it looks for the files it loads itself. None while the game isn't found.
pub fn exe_dir(db: &Db, game: &str) -> Result<Option<PathBuf>> {
    let Some(g) = crate::games::def(game).filter(|g| g.paks()) else { return Ok(None) };
    Ok(crate::games::paths(db, game)?.game_dir.and_then(|d| g.project_in(Path::new(&d))).map(|d| silverium::beside_exe(&d)).filter(|d| d.is_dir()))
}

/// What a sync needs from the database, so it can be let go before any file moves. None when there is nothing to do.
/// `switches`: mods switch in the running game (`switches`). `own_loader`: gachamod's mod loader is wanted and nothing else does its part.
pub struct Job { game: String, data_dir: PathBuf, top: PathBuf, game_dir: PathBuf, library: Library, missing: bool, with_mods: bool, mods: Vec<PathBuf>, named: Vec<Named>, rest: Vec<Named>, switches: bool, own_loader: bool, chinese: bool, code: code::Wants }

/// A mod that is on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named { id: String, name: String, #[serde(skip)] at: PathBuf }

/// When the game's own exe was last changed, which is its last update.
fn updated(g: &crate::games::GameDef, top: &Path, game_dir: &Path) -> Option<i64> {
    let win = silverium::beside_exe(game_dir);
    g.process_names.iter().map(|e| win.join(e)).chain(g.exe_names.iter().rev().map(|e| top.join(e)))
        .find_map(|e| e.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64)
}

/// Anomaly's folder with the mods, when they are links there. From a library on another drive they are copies.
pub(crate) fn linked(data_dir: &Path) -> Option<PathBuf> {
    let dir = anomaly::mods_dir(data_dir);
    one_drive(&read_list(&dir.join(LIST)).by.mods, data_dir).then_some(dir)
}

fn one_drive(a: &Path, b: &Path) -> bool {
    let drive = |p: &Path| p.components().next().map(|c| c.as_os_str().to_ascii_lowercase());
    drive(a) == drive(b)
}

/// The setting that keeps for which version of the game Anomaly didn't work (`updated`). Until the next update it stays out, and mods load as
/// they do without it.
const UNFIT: &str = "nte.anomalyUnfit";
fn unfit(db: &Db, g: &crate::games::GameDef, updated: Option<i64>) -> bool { g.id == "nte" && db.setting(UNFIT).ok().flatten().is_some_and(|t| t == updated.unwrap_or(0).to_string()) }

/// Mods of this game switch while it runs: its switcher is on and works with this version of the game.
pub fn switches(db: &Db, game: &str) -> bool {
    if silverium::on(db, game) { return true; }
    if !anomaly::on(db, game) { return false; }
    let Some(g) = crate::games::def(game) else { return false };
    let top = crate::games::paths(db, game).ok().and_then(|p| p.game_dir).map(PathBuf::from);
    !unfit(db, g, top.and_then(|t| updated(g, &t, &g.project_in(&t)?)))
}
/// gachamod's own mod loader does the work.
pub fn own_loader(db: &Db, game: &str) -> bool { sigcheck::on(db, game) && !switches(db, game) }

/// `with_mods`: false for a start without mods, which empties the game's folder until the next change or start.
pub fn job(db: &Db, game: &str, with_mods: bool) -> Result<Option<Job>> {
    if !crate::games::def(game).is_some_and(|g| g.paks()) { return Ok(None); }
    let Some(g) = crate::games::def(game) else { return Ok(None) };
    // the project's folder in the game's: "Silver Palace\SilverPalace"
    let paths = crate::games::paths(db, game)?;
    let missing = crate::games::mods_missing(&paths);
    let Some(top) = paths.game_dir.map(PathBuf::from) else { return Ok(None) };
    let Some(game_dir) = g.project_in(&top) else { return Ok(None) };
    checks::note_game(&game_dir, updated(g, &top, &game_dir));
    let (data_dir, library, switches) = (crate::pack::data_dir_of(db), library(db, game)?, switches(db, game));
    let all = crate::library::list(db, game)?;
    // a mod that only brings a program needs no loader for `.pak` mods
    let own_loader = own_loader(db, game) && with_mods && all.iter().any(|m| m.loaded() && !m.code_only);
    let code = code::Wants::new(db, game, &top, &game_dir, &all, with_mods, own_loader);
    let (on, off): (Vec<_>, Vec<_>) = if with_mods { all.into_iter().filter(|m| !m.code_only).partition(|m| m.loaded()) } else { Default::default() };
    let names = |l: Vec<crate::model::ModEntry>| -> Vec<Named> { l.into_iter().map(|m| Named { id: m.id, name: m.name, at: m.path.into() }).collect() };
    // Anomaly draws one mod again when only that one goes on or off, and all of them, or none, when a file comes or goes. So with it the mods
    // that are off lie there too. As links, which take no room: from another drive they would be copies
    let ready = game == "nte" && switches && one_drive(&library.mods, &data_dir);
    let (named, rest) = (names(on), if ready { names(off) } else { Vec::new() });
    let chinese = db.setting("ui.lang")?.is_some_and(|l| l.contains("zh"));
    Ok(Some(Job { game: game.into(), data_dir, top, game_dir, library, missing, with_mods, mods: named.iter().map(|m| m.at.clone()).collect(), named, rest, switches, own_loader, chinese, code }))
}

impl Job {
    /// `apply_in`, unless the Mods folder isn't there: its drive isn't plugged in, or it's gone for good and the game has the last
    /// copies.
    fn fill(&self, place: &Place, mods: &Lay, swap: Option<&dyn Swap>) -> Result<Synced> {
        if !self.missing { return apply_lay(place, &self.library, mods, swap); }
        if self.with_mods || own_list(&place.home.join(LIST), &self.library)?.files.is_empty() { return Ok(Synced::default()); }
        Err(crate::games::mods_gone(&self.game, &self.library.mods))
    }
    /// Write down where the lists are, before the first file goes in: `here` for the mods that are on, `there` while a list is left
    /// in it. A line stays: its drive may just not be plugged in.
    fn tell_the_uninstaller(&self, here: &Place, there: &[Place]) {
        let at = self.data_dir.join(LISTS);
        let told = std::fs::read_to_string(&at).unwrap_or_default();
        let new: Vec<String> = [(here, !self.mods.is_empty())].into_iter().chain(there.iter().map(|p| (p, false))).filter(|(p, _)| p.game_dir == self.game_dir).map(|(p, soon)| (p.home.join(LIST), soon)).filter(|(l, soon)| *soon || l.is_file()).map(|(l, _)| l.to_string_lossy().into_owned())
            .filter(|l| !told.lines().any(|t| t.eq_ignore_ascii_case(l))).collect();
        if !new.is_empty() { let _ = crate::xxmi::write_atomic(&at, told.lines().map(str::to_string).chain(new).collect::<Vec<_>>().join("\r\n").as_bytes()); }
    }
    /// The mods for the game's folder. With the ones that are off (`rest`), in an order that going on or off doesn't change.
    fn lay(&self) -> Lay {
        if self.rest.is_empty() { return all_on(&self.mods); }
        let mut all: Vec<(&Named, bool)> = self.named.iter().map(|m| (m, true)).chain(self.rest.iter().map(|m| (m, false))).collect();
        all.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        all.into_iter().map(|(m, on)| (m.at.clone(), on)).collect()
    }
    /// The files of the mods that are on, by the names they have there.
    fn files_on(&self) -> BTreeMap<String, Source> {
        let (mut from, off) = lay_out(&self.lay(), false);
        from.retain(|n, _| !off.contains(&Path::new(n).with_extension("pak").to_string_lossy().into_owned()));
        from
    }
    /// Where the mods go, and the other places they could be in.
    fn places(&self) -> (Place, Vec<Place>) {
        if self.game != "nte" {
            let (own, live) = (Place::plugin(&self.game_dir), Place::silverium(&self.game_dir));
            return if self.switches { (live, vec![own]) } else { (own, vec![live]) };
        }
        let (tilde, aurora, live) = (Place::folder(&self.game_dir, TILDE_MODS), Place::folder(&self.game_dir, AURORA), Place::anomaly(&self.data_dir));
        if self.switches { (live, vec![tilde, aurora]) } else if loader(&self.game_dir) == Some(Loader::Aurora) { (aurora, vec![tilde, live]) } else { (tilde, vec![aurora, live]) }
    }
    /// The mods and, with them, the programs some of them bring (code.rs).
    pub fn run(&self) -> Result<Synced> {
        // gachamod's loader is only in the game while a mod is, and none of them does the same. What stops it from going in is said at the start
        let mut held = if self.game != "nte" { 0 } else if !self.own_loader || self.mods.is_empty() || self.code.unlocks() { sigcheck::take_out(&self.data_dir) } else {
            self.code.hand_over();
            if let Err(e) = sigcheck::place(&self.data_dir, &self.top, &self.game_dir) { crate::logs::info(format!("The mod loader isn't in the game: {e}")); }
            0
        };
        let (here, others) = self.places();
        self.tell_the_uninstaller(&here, &others);
        // never in two of them: the game would load each mod twice
        let mut left = Synced::default();
        for p in &others { let s = self.fill(p, &Lay::new(), None)?; left.removed += s.removed; left.busy += s.busy; }
        // before the look at what is beside the exe, where its loader would count as somebody's
        if !self.switches { held += self.switcher_out(); }
        let running = self.pids();
        let pids = if self.switches { running.clone() } else { Vec::new() };
        let game = self.connect(&pids, ANSWERS);
        let mut done = self.fill(&here, &self.lay(), game.as_deref().ok())?;
        // for a start that isn't gachamod's, and for a game that starts right now: it reads this when it gets that far
        if self.game == "nte" && self.switches && matches!(game, Err(tool::Away::NotThere)) { anomaly::settle(&self.data_dir, &self.game_dir)?; }
        match &game {
            Err(tool::Away::Busy) => done.missed = true,
            Err(tool::Away::NotThere) if !pids.is_empty() && (done.added + done.removed > 0 || done.turned) => done.live = Some(Err("it isn't in the running game".into())),
            _ => {}
        }
        // it took too long over this one: whether it did it shows the next time
        if matches!(&done.live, Some(Err(Kept::Failed(w))) if w == tool::NO_ANSWER) { (done.live, done.missed) = (None, true); }
        if let Some(Err(Kept::AtStart(sets))) = &mut done.live { *sets = self.whose(sets); }
        let code = self.code.clone().while_running(!running.is_empty());
        let put = code::plan(&code).apply(&code)?;
        // the game only looks at programs when it starts
        let next_start = !running.is_empty() && put.added + put.busy > 0;
        Ok(Synced { added: done.added + put.added, removed: done.removed + left.removed + put.removed, busy: done.busy + left.busy + held + put.busy, next_start, ..done })
    }
    /// The switcher in the running game.
    fn connect(&self, pids: &[u32], patience: Duration) -> std::result::Result<Box<dyn Swap>, tool::Away> {
        if self.game == "nte" { anomaly::connect(pids, &self.data_dir, &self.game_dir, patience).map(|g| Box::new(g) as _) } else { silverium::connect(pids, patience).map(|g| Box::new(g) as _) }
    }
    /// Put the switcher into the game, or out of it. How much of it the running game still holds.
    fn switcher_in(&self) -> Result<()> {
        if self.game != "nte" { return silverium::place(&self.data_dir, &self.game_dir); }
        sigcheck::take_out(&self.data_dir);
        anomaly::place(&self.data_dir, &self.game_dir, self.chinese)
    }
    fn switcher_out(&self) -> u32 { if self.game == "nte" { anomaly::take_out(&self.data_dir) } else { silverium::take_out(&self.game_dir) } }
    /// The names of the mods these sets are from.
    fn whose(&self, sets: &[String]) -> Vec<String> {
        let from = self.files_on();
        let mut names: Vec<String> = sets.iter().map(|s| self.owner(&from, s).map_or_else(|| s.clone(), |m| m.name.clone())).collect();
        names.dedup();
        names
    }
    fn owner(&self, from: &BTreeMap<String, Source>, set: &str) -> Option<&Named> {
        ["pak", "utoc"].iter().find_map(|e| match from.get(&format!("{set}.{e}")) { Some(Source::File(f)) => self.named.iter().find(|m| f.starts_with(&m.at)), _ => None })
    }
    /// The mods that are on and that the running game doesn't have: the ones it won't take, and the ones on their way in.
    fn not_in(&self, game: &dyn Swap) -> (Vec<Named>, Vec<Named>) {
        // looked at before the list, so a change that ends in between isn't taken for a refusal
        let under_way = matches!(ONE.try_lock(), Err(std::sync::TryLockError::WouldBlock));
        let Ok(mounted) = game.mounted() else { return Default::default() };
        let (dir, from) = (self.places().0.dir, self.files_on());
        let (mut out, mut coming): (Vec<Named>, Vec<Named>) = Default::default();
        for set in from.keys().filter_map(|n| n.strip_suffix(".pak")) {
            let pak = dir.join(format!("{set}.pak"));
            if mounted.contains(&pak.to_string_lossy().replace('\\', "/").to_lowercase()) { continue; }
            let to = if game.wont(&pak).unwrap_or(!under_way) { &mut out } else { &mut coming };
            if let Some(m) = self.owner(&from, set).filter(|m| !to.contains(m)) { to.push(m.clone()); }
        }
        coming.retain(|m| !out.contains(m));
        (out, coming)
    }
    fn pids(&self) -> Vec<u32> { crate::launch::game_pids(&crate::launch::processes(), &self.game) }
}

/// Games that still hold files of mods that are off by now: those go once the game is closed.
static HELD: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Bring the game's folder in step now (before a start). Nothing for games with another way to load mods.
pub fn sync(db: &Shared, game: &str, with_mods: bool) -> Result<Synced> {
    let job = { let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?; job(&d, game, with_mods)? };
    let Some(job) = job else { return Ok(Synced::default()) };
    let done = job.run()?;
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if done.busy > 0 { held.insert(game.to_string()); } else { held.remove(game); }
    Ok(done)
}

fn plain_job(db: &Shared, game: &str) -> Result<Option<Job>> {
    let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
    job(&d, game, false)
}

/// Right before a start: the switcher's files in the game's folder, or out of it for a start without mods. What keeps them there until
/// the game runs, when it is on.
pub fn before_start(db: &Shared, game: &str, with_mods: bool) -> Result<Option<Keeper>> {
    let job = { let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?; job(&d, game, with_mods)? };
    let Some(j) = job else { return Ok(None) };
    if j.own_loader && !j.mods.is_empty() && !j.code.unlocks() {
        sigcheck::forget(&j.top, &j.game_dir);
        sigcheck::place(&j.data_dir, &j.top, &j.game_dir)?;
    }
    if !j.switches { return Ok(None); }
    if !with_mods { j.switcher_out(); return Ok(None); }
    j.switcher_in()?;
    Ok(Some(Keeper { job: j, said: AtomicBool::new(false) }))
}

/// The settings of these mods with a program that the player changed in the game come into the library, before the mods leave it (code.rs).
pub(crate) fn fetch_settings(db: &Db, game: &str, leaving: &[String]) { if let Ok(Some(j)) = job(db, game, false) { code::home(&j.code.clone().while_running(!j.pids().is_empty()), leaving); } }

/// What keeps the programs of mods in the game's folder until it runs. None when none is in it.
pub fn code_keeper(db: &Shared, game: &str, with_mods: bool) -> Option<code::Keeper> {
    if !with_mods { return None; }
    let j = job(&*db.lock().ok()?, game, true).ok().flatten()?;
    code::Keeper::new(j.code)
}

/// Keeps the switcher's files in place while the launcher gets the game going: it can clean up files it doesn't know before it starts the
/// game. Without them the game would run without any mod.
pub struct Keeper { job: Job, said: AtomicBool }
impl Keeper {
    pub fn look(&self) {
        let j = &self.job;
        if if j.game == "nte" { anomaly::whole(&j.game_dir, j.chinese) } else { silverium::whole(&j.game_dir) } { return; }
        let back = j.switcher_in();
        if !self.said.swap(true, Ordering::Relaxed) { crate::logs::info(format!("The switcher's files were gone from the game's folder before it started. Put back: {}", back.is_ok())); }
    }
}

/// How a start with a switcher went.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameUp {
    /// The mods are in the game.
    Yes,
    /// The game runs without them: the switcher isn't in it, or it doesn't know this version of the game.
    Without,
    /// The game closed again at once.
    Closed,
    /// It never ran.
    NoGame,
}

/// What the loader of a running game says about the mods, for launch/loaded.rs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum InGame { Yes, No, /** The loader doesn't know this version of the game. */ OldLoader }
/// One run of a game that loads its mods by itself: `switches` with its switcher, else with gachamod's mod loader or none.
pub(crate) struct Look { job: Job, staged: bool, pub switches: bool, own_loader: bool }
impl Look {
    pub fn at(db: &Shared, game: &str) -> Option<Look> {
        let job = plain_job(db, game).ok().flatten()?;
        let there = read_list(&job.places().0.home.join(LIST));
        let staged = there.files.keys().any(|n| ext(n) == "pak" && !there.off.contains(n));
        let own_loader = own_loader(&*db.lock().ok()?, game);
        Some(Look { switches: job.switches, own_loader, job, staged })
    }
    /// How long its switcher gets after the game came up. Neverness shows notes of Anomaly's to accept first.
    pub fn patience(&self) -> Duration { Duration::from_secs(if self.job.game == "nte" { 180 } else { 150 }) }
    /// None: nothing says it (yet). `here`: Play started the game, so what the mod loader wrote is about this run.
    pub fn mods_in(&self, pids: &[u32], up: Duration, here: bool) -> Option<InGame> {
        if self.switches { return if self.job.has_mods(pids, self.staged) { Some(InGame::Yes) } else { (up >= self.patience()).then_some(InGame::No) }; }
        if !self.own_loader || !here { return None; }
        sigcheck::says(&self.job.top, &self.job.game_dir).map(|knows| if knows { InGame::Yes } else { InGame::OldLoader })
    }
}
/// A game that Play started has its mods, or came up without them. Neverness looks at what it didn't take one by one then, and says it, or
/// does without Anomaly the next time.
pub(crate) fn came_up(db: &Shared, game: &str, mods_in: bool) { if game == "nte" { if mods_in { later(game); } else { without_switcher(db, game); } } }
impl Job {
    /// The mods are in the running game, as far as its switcher takes them.
    fn has_mods(&self, pids: &[u32], staged: bool) -> bool {
        if self.game == "nte" { return anomaly::connect(pids, &self.data_dir, &self.game_dir, Duration::ZERO).is_ok_and(|g| !staged || g.works()); }
        silverium::connect(pids, Duration::ZERO).is_ok_and(|g| !staged || g.mounted().is_ok_and(|m| !m.is_empty()))
    }
}

/// Anomaly didn't go into the game or didn't work there: until the game's next update mods load as they do without it. False where it isn't
/// what switches.
pub fn without_switcher(db: &Shared, game: &str) -> bool {
    let Ok(d) = db.lock() else { return false };
    if game != "nte" || !switches(&d, game) { return false; }
    let Some(g) = crate::games::def(game) else { return false };
    let top = crate::games::paths(&d, game).ok().and_then(|p| p.game_dir).map(PathBuf::from);
    d.set_setting(UNFIT, &top.and_then(|t| updated(g, &t, &g.project_in(&t)?)).unwrap_or(0).to_string()).is_ok()
}

/// Set up the mod loader for a game that needs one, or take it out: only after the player's yes. Its files
/// have to be on this PC (`sigcheck::get`). From then on they are in the game's folder while a mod is on (`Job::run`).
pub fn set_loader(db: &Shared, game: &str, on: bool) -> Result<()> {
    let Some(j) = plain_job(db, game)?.filter(|_| game == "nte") else { return Err(Error::NotSetUp("Pick the game folder first in Settings, Games".into())) };
    if !j.pids().is_empty() { return Err(Error::Invalid("Close the game first, then turn this on or off".into())); }
    if on { sigcheck::place(&j.data_dir, &j.top, &j.game_dir)?; } else { sigcheck::take_out(&j.data_dir); }
    { let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?; d.set_setting(sigcheck::SETTING, if on { "1" } else { "0" })?; }
    sync(db, game, true)?;
    Ok(())
}

/// Before a reset: loaders and switchers off and out of the games, while gachamod still knows where they are.
pub fn leave_games(db: &Shared) -> Result<u32> {
    let is_on = |f: fn(&Db, &str) -> bool, g: &str| db.lock().is_ok_and(|d| f(&d, g));
    if is_on(silverium::on, "sp") { set_switcher(db, "sp", false)?; }
    if is_on(anomaly::on, "nte") { set_switcher(db, "nte", false)?; }
    if is_on(sigcheck::on, "nte") { set_loader(db, "nte", false)?; }
    // and the mods themselves
    let mut busy = 0;
    for g in crate::games::all().iter().filter(|g| g.paks()) { busy += sync(db, g.id, false)?.busy; }
    let data = { let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?; crate::pack::data_dir_of(&d) };
    Ok(code::leave(db, &data) + sigcheck::take_out(&data) + anomaly::take_out(&data) + busy as u32)
}
/// Everything of gachamod's out of one game: its loader and the mods. How many files are still held.
pub fn leave_game(db: &Shared, game: &str) -> Result<u32> {
    let is_on = |f: fn(&Db, &str) -> bool| db.lock().is_ok_and(|d| f(&d, game));
    if is_on(silverium::on) || is_on(anomaly::on) { set_switcher(db, game, false)?; }
    if game == "nte" && is_on(sigcheck::on) { set_loader(db, game, false)?; }
    Ok(sync(db, game, false)?.busy as u32)
}

/// Look at a start with gachamod's loader until it said something, and say what the player should know. Waits long for the game:
/// its launcher may update it first.
pub fn loader_came_up(db: &Shared, game: &str) -> Option<&'static str> {
    let j = plain_job(db, game).ok().flatten().filter(|j| loader(&j.game_dir).is_some())?;
    let t0 = std::time::Instant::now();
    if !runs_within(&j, Duration::from_secs(900)) { return None; }
    let up = watch(Duration::from_secs(60), Duration::from_millis(1500), &|| (!j.pids().is_empty(), sigcheck::says(&j.top, &j.game_dir) == Some(true)));
    let says = sigcheck::says(&j.top, &j.game_dir);
    crate::logs::info(format!("{game} with the mod loader: {up:?}, it says {says:?}"));
    if up != CameUp::Yes && crate::launch::stop::stopped_since(game, t0) { return None; }
    sigcheck::line(says)
}

/// Look at a start with mods that have a script until UE4SS said how it went, and say what the player should know. Nothing when none is in the
/// game. It looks for its places in the game for up to two minutes, and its log is a new one with every start.
pub fn scripts_came_up(db: &Shared, game: &str) -> Option<&'static str> {
    let j = plain_job(db, game).ok().flatten()?;
    let win = silverium::beside_exe(&j.game_dir);
    if !code::has_scripts(&win) { return None; }
    let (t0, since) = (std::time::Instant::now(), SystemTime::now());
    if !runs_within(&j, Duration::from_secs(900)) { return None; }
    let up = watch(Duration::from_secs(180), Duration::from_secs(2), &|| (!j.pids().is_empty(), code::log_says(&win, since).is_some()));
    let says = code::log_says(&win, since);
    crate::logs::info(format!("{game} with UE4SS: {up:?}, it says {says:?}"));
    if crate::launch::stop::stopped_since(game, t0) { return None; }
    code::line(up, says)
}

fn runs_within(j: &Job, wait: Duration) -> bool {
    let t0 = std::time::Instant::now();
    while j.pids().is_empty() { if t0.elapsed() > wait || crate::launch::stop::stopped_since(&j.game, t0) { return false; } std::thread::sleep(Duration::from_secs(3)); }
    true
}

/// `look`: the game runs, the mods are in it.
fn watch(wait: Duration, every: Duration, look: &dyn Fn() -> (bool, bool)) -> CameUp {
    let (t0, mut seen) = (std::time::Instant::now(), false);
    loop {
        match look() {
            (_, true) => return CameUp::Yes,
            (false, _) if seen => return CameUp::Closed,
            (runs, _) => seen |= runs,
        }
        if t0.elapsed() >= wait { return if seen { CameUp::Without } else { CameUp::NoGame }; }
        std::thread::sleep(every);
    }
}

/// What a running game says about who is on screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Seen {
    /// What the player moves, as its switcher says it: "player_051_female_C", "SPCharacter (Firtho)". Empty: nobody (a film, a menu).
    pub moves: String,
    /// The game's own names of the characters whose models it draws right now ("051_female", "Firtho"), wherever that is: in the world, a fight,
    /// a film, a character's page. The most prominent first. None: this switcher can't say.
    pub drawn: Option<Vec<String>>,
}
/// `played`: the character the player moves, or moved until they got into a car. `here`: everybody on screen.
#[derive(Clone)]
struct OnScreen { seen: Seen, played: Option<String>, here: Vec<String>, at: std::time::Instant }
static PLAYS: Mutex<BTreeMap<String, OnScreen>> = Mutex::new(BTreeMap::new());
/// An answer counts for this long: the menu over the game asks every second while it shows.
const PLAYS_FOR: Duration = Duration::from_secs(4);

/// Whether this game's switcher can say who is on screen. In Silver Palace only gachamod's build of Silverium's runtime does.
pub fn tells_who(game: &str) -> bool { matches!(game, "nte" | "sp") }

/// Ask the running game who is on screen. True when that is news. Never while a change goes in: Anomaly has one line for both, and the
/// change goes first.
pub fn ask_who_plays(db: &Shared, game: &str) -> bool {
    if !tells_who(game) || !switches_live(game) { return false; }
    let home = db.lock().ok().and_then(|d| { let g = crate::games::def(game)?; g.project_in(&PathBuf::from(crate::games::paths(&d, game).ok()?.game_dir?)) });
    let pids = crate::launch::game_pids(&crate::launch::processes(), game);
    let (Some(home), Some(&pid)) = (home, pids.first()) else { return false };
    let Ok(line) = ONE.try_lock() else { return false };
    let seen = if game == "sp" {
        // Silverium has a line for every question, so this one holds up no change
        drop(line);
        silverium::who_plays(&pids)
    } else {
        let seen = anomaly::who_is_here(pid, &silverium::beside_exe(&home));
        drop(line);
        seen
    };
    // without an answer the last one still counts, until it is too old
    seen.is_some_and(|s| note_who(db, game, s))
}
/// The game's own name of a character, as in `Seen::drawn`, to the one gachamod uses.
fn character_of(m: &crate::aliases::Matcher, game: &str, name: &str) -> Option<String> {
    if game != "nte" { return m.exact(name); }
    let (n, name) = name.split_once('_').unwrap_or((name, ""));
    m.by_id(n).or_else(|| m.exact(name))
}
/// Keep what the game said. `PLAYS` is never held while this waits for the database: whoever reads it (`plays`) has the database locked,
/// and on 2026-12-25 the two waited for each other until gachamod was closed.
fn note_who(db: &Shared, game: &str, seen: Seen) -> bool {
    let was = PLAYS.lock().unwrap_or_else(|e| e.into_inner()).get(game).filter(|w| w.at.elapsed() < PLAYS_FOR).cloned();
    let (played, here) = match &was {
        Some(w) if w.seen == seen => (w.played.clone(), w.here.clone()),
        _ => {
            let Some(m) = db.lock().ok().and_then(|d| crate::library::matcher(&d, game).ok()) else { return false };
            // in a car it's still the one who got in
            let played = if seen.moves.to_ascii_lowercase().contains("vehicle") { was.as_ref().and_then(|w| w.played.clone()) }
                else if game == "sp" { silverium::heroes_in(&seen.moves).find_map(|n| m.exact(n)) }
                else { anomaly::character_in(&seen.moves).and_then(|(n, name)| character_of(&m, game, &format!("{n}_{name}"))) };
            (played.clone(), who_is_here(&m, game, &seen, played, was.as_ref().map(|w| w.here.as_slice()).unwrap_or_default()))
        }
    };
    let news = was.as_ref().is_none_or(|w| w.here != here);
    // the next run of the game shows by this whether a name is missing in the table
    if was.is_none_or(|w| w.seen != seen && (w.here != here || w.seen.moves != seen.moves)) {
        let drawn = seen.drawn.as_ref().map(|d| if d.is_empty() { "nobody".into() } else { d.join(", ") }).unwrap_or_else(|| "it can't say".into());
        crate::logs::info(format!("{game}: on screen: {}. The player moves {}, drawn: {drawn}", if here.is_empty() { "nobody gachamod knows".into() } else { here.join(", ") }, if seen.moves.is_empty() { "nobody" } else { &seen.moves }));
    }
    PLAYS.lock().unwrap_or_else(|e| e.into_inner()).insert(game.into(), OnScreen { seen, played, here, at: std::time::Instant::now() });
    news
}
/// Everybody on screen, the played one first and the others in the order they had, so nobody jumps around while they stay.
fn who_is_here(m: &crate::aliases::Matcher, game: &str, seen: &Seen, played: Option<String>, was: &[String]) -> Vec<String> {
    let in_car = seen.moves.to_ascii_lowercase().contains("vehicle");
    let Some(drawn) = &seen.drawn else { return played.into_iter().collect() };
    let mut now: Vec<String> = Vec::new();
    for c in drawn.iter().filter_map(|n| character_of(m, game, n)) { if !now.contains(&c) { now.push(c); } }
    let mut here: Vec<String> = Vec::new();
    // behind the wheel, or seen through their own eyes: nobody is drawn, and it's still them
    if let Some(p) = played.filter(|p| in_car || now.is_empty() || now.contains(p)) { here.push(p); }
    here.extend(was.iter().filter(|c| now.contains(c) && !here.contains(c)).cloned().collect::<Vec<_>>());
    here.extend(now.into_iter().filter(|c| !here.contains(c)).collect::<Vec<_>>());
    here
}
/// Who is on screen, as the game said in the last seconds. None: it wasn't asked, or can't say.
pub(crate) fn plays(game: &str) -> Option<Vec<String>> {
    if !tells_who(game) { return None; }
    PLAYS.lock().unwrap_or_else(|e| e.into_inner()).get(game).filter(|p| p.at.elapsed() < PLAYS_FOR).map(|p| p.here.clone())
}

/// How a game's switcher stands, for Settings and the menu over the game.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitcherStatus {
    pub on: bool,
    /// The player turned it on, and it didn't work with this version of the game (`without_switcher`), so it is off for now.
    pub unfit: bool,
    /// The game runs.
    pub running: bool,
    /// Its version in the running game, once it can switch mods there.
    pub live: Option<String>,
    /// Another mod loader in the game's folder.
    pub other: Option<String>,
    /// The mods that are on and that the running game won't take.
    pub out: Vec<Named>,
    /// The mods that are on and that the running game is still loading.
    pub coming: Vec<Named>,
    /// Neverness gets the plugin that can draw every character again (anomaly.rs `OWN`).
    pub draws_all: bool,
    /// Silver Palace gets the runtime that says who is played (silverium.rs `OWN`).
    pub tells_who: bool,
}

/// An empty answer for games without one.
pub fn switcher_status(db: &Shared, game: &str) -> Result<SwitcherStatus> {
    let (j, wanted) = { let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?; (job(&d, game, true)?, anomaly::on(&d, game)) };
    let Some(j) = j else { return Ok(SwitcherStatus::default()) };
    let (pids, nte) = (j.pids(), j.game == "nte");
    let live = j.switches.then(|| j.connect(&pids, Duration::from_secs(3)).ok()).flatten();
    // gachamod's own loader makes room for it
    let other = if nte { anomaly::other(&j.game_dir).filter(|n| !(j.own_loader && n == sigcheck::NAME)) } else { silverium::other(&j.game_dir) };
    let (out, coming) = live.as_deref().map(|g| j.not_in(g)).unwrap_or_default();
    Ok(SwitcherStatus { draws_all: nte && anomaly::draws_all_soon(&j.data_dir), tells_who: !nte && silverium::tells_who_soon(&j.data_dir), on: j.switches, unfit: wanted && !j.switches, running: !pids.is_empty(), out, coming, live: live.map(|g| g.version()), other })
}

/// Turn it on or off: its files into the game's folder or out, and the mods to where the game then looks for them. The files
/// have to be on this PC (`silverium::get`, `anomaly::get`).
pub fn set_switcher(db: &Shared, game: &str, on: bool) -> Result<SwitcherStatus> {
    let Some(j) = plain_job(db, game)? else { return Err(Error::NotSetUp("Pick the game folder first in Settings, Games".into())) };
    if !j.pids().is_empty() { return Err(Error::Invalid("Close the game first, then turn this on or off".into())); }
    if on {
        // Silverium comes with a loader of the same name as the one for programs, and one is enough for both
        if game == "sp" { code::loader_out(&silverium::beside_exe(&j.game_dir), "winmm.dll", true); }
        j.switcher_in()?;
    }
    {
        let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
        d.set_setting(&if game == "nte" { anomaly::SETTING.to_string() } else { silverium::setting(game) }, if on { "1" } else { "0" })?;
        d.clear_setting(UNFIT)?;
    }
    sync(db, game, true)?;
    switcher_status(db, game)
}

/// A change to this game's mods shows in the running game by itself, so it isn't waiting for the next start.
pub(crate) fn switches_live(game: &str) -> bool { match game { "sp" => silverium::live(), "nte" => anomaly::live(), _ => false } }

/// What to say when the running game didn't take a change, and whether that waits for its next start.
fn kept_line(game: &str, why: &Kept) -> (String, bool) {
    match why {
        Kept::Failed(_) if game == "nte" => ("Anomaly couldn't switch a mod in the running game. The change shows the next time the game starts".into(), true),
        Kept::Failed(_) => ("Silverium couldn't switch a mod in the running game. It shows the next time the game starts".into(), true),
        Kept::AtStart(mods) => (format!("The game can't load this while it runs: {}. It only works with switching skins turned off (Settings, In game)", mods.join(", ")), false),
        Kept::Undrawn => ("Anomaly couldn't redraw a character while the game runs. Start the game again to see the change".into(), true),
        Kept::World => ("You reloaded the world in Anomaly, so changes wait. To see them, press Insert in the game, then Reload world in Mod Manager".into(), true),
    }
}

/// Changes of a game's mods on their way into the running game, for whoever waits until they show (`shown`).
#[derive(Default)]
struct Turn {
    /// How many changes there were, and how many of them the game has.
    asked: u64,
    has: u64,
    /// When the game began with the ones under way, and what they take. None: nobody can say.
    since: Option<(Instant, Option<Duration>)>,
    /// What went wrong with the last ones.
    said: Option<String>,
}
static TURNS: Mutex<BTreeMap<String, Turn>> = Mutex::new(BTreeMap::new());
static TURNED: Condvar = Condvar::new();
type Tell = Box<dyn Fn(&str, bool, Option<Duration>) + Send + Sync>;
static TELL: OnceLock<Tell> = OnceLock::new();

fn turn<T>(game: &str, f: impl FnOnce(&mut Turn) -> T) -> T {
    let out = f(TURNS.lock().unwrap_or_else(|e| e.into_inner()).entry(game.to_string()).or_default());
    TURNED.notify_all();
    out
}
/// The running game begins to load and drop mods now, which `takes` that long. Said once a change without a time, and again with one.
fn under_way(game: &str, takes: Option<Duration>) {
    let new = turn(game, |t| { let new = t.since.is_none() || takes.is_some(); if new { t.since = Some((Instant::now(), takes)); } new });
    if let Some(tell) = TELL.get().filter(|_| new) { tell(game, true, takes); }
}
/// The game has the changes up to `upto`, or won't take them: `said` tells the player.
fn over(game: &str, upto: u64, said: Option<String>) {
    let was = turn(game, |t| { t.has = t.has.max(upto); t.said = said; t.since.take().is_some() });
    if let Some(tell) = TELL.get().filter(|_| was) { tell(game, false, None); }
}
/// How far a change is that takes `takes`, 0 to 1. One that takes longer slows down and never says it is done.
fn way_along(gone: Duration, takes: Duration) -> f64 {
    let x = gone.as_secs_f64() / takes.as_secs_f64().max(0.1);
    if x < 0.9 { x } else { 0.99 - 0.09 * (-(x - 0.9) * 2.0).exp() }
}
/// Wait until the running game shows every change to its mods so far, and say what went wrong with them. How far it is goes to this
/// thread's job (progress.rs). At once for a game that doesn't switch while it runs, and never longer than `patience`.
pub fn shown(game: &str, patience: Duration) -> Option<String> {
    let begun = Instant::now();
    let mut turns = TURNS.lock().unwrap_or_else(|e| e.into_inner());
    let want = turns.get(game).map_or(0, |t| t.asked);
    loop {
        let t = turns.get(game)?;
        if t.has >= want { return t.said.clone(); }
        if !switches_live(game) || begun.elapsed() >= patience { return None; }
        let far = t.since.and_then(|(at, takes)| Some(way_along(at.elapsed(), takes?)));
        drop(turns);
        if let Some(far) = far { crate::progress::step((far * 1000.0) as usize, 1000); }
        turns = TURNED.wait_timeout(TURNS.lock().unwrap_or_else(|e| e.into_inner()), Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
    }
}

static WORKER: Mutex<Option<Sender<String>>> = Mutex::new(None);

/// The library changed: bring the game's folder in step soon, on a thread of its own.
pub fn later(game: &str) {
    if !crate::games::def(game).is_some_and(|g| g.paks()) { return; }
    turn(game, |t| t.asked += 1);
    if let Some(tx) = WORKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { let _ = tx.send(game.to_string()); }
}

/// Start the thread that keeps the games' folders in step, beginning with how things are now. `failed` gets what went
/// wrong, once for as long as it stays the same. `switching` hears when a running game begins to load a change (true, and how long that
/// takes when it is known) and when it has it (false).
pub fn start(db: Shared, failed: impl Fn(&str, &Error) + Send + 'static, switching: impl Fn(&str, bool, Option<Duration>) + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(switching));
    let (tx, rx) = channel::<String>();
    {
        let mut w = WORKER.lock().unwrap_or_else(|e| e.into_inner());
        if w.is_some() { return; }
        *w = Some(tx);
    }
    let _ = std::thread::Builder::new().name("paks".into()).spawn(move || {
        let mut told: BTreeMap<String, String> = BTreeMap::new();
        // games whose switcher was busy, and how often in a row: the change goes round until the game has it
        let mut missed: BTreeMap<String, u32> = BTreeMap::new();
        let mut games: BTreeSet<String> = crate::games::GAMES.iter().filter(|g| g.paks()).map(|g| g.id.to_string()).collect();
        loop {
            // nobody changed anything: only files the game held
            let mut again = false;
            loop {
                // files the game held can go once it is closed, so those games come round again
                let wait = if !games.is_empty() { QUIET } else if missed.is_empty() { Duration::from_secs(20) } else { AGAIN };
                match rx.recv_timeout(wait) {
                    Ok(g) => { games.insert(g); }
                    Err(RecvTimeoutError::Timeout) if games.is_empty() && !missed.is_empty() => { games = missed.keys().cloned().collect(); again = true; break; }
                    Err(RecvTimeoutError::Timeout) if games.is_empty() => {
                        let held = HELD.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        if !held.is_empty() { games = held; again = true; break; }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            for g in std::mem::take(&mut games) {
                let upto = turn(&g, |t| t.asked);
                let went = sync(&db, &g, true);
                if went.as_ref().is_ok_and(|d| d.missed) {
                    let times = missed.entry(g.clone()).or_default();
                    *times += 1;
                    if *times == 1 { crate::logs::info(format!("{g} was busy, so the change goes in again")); }
                    if *times == TELL_AFTER {
                        crate::logs::warn(format!("{g} doesn't answer"));
                        crate::devtools::waits_for_start(&g, true);
                        let line = kept_line(&g, &Kept::Failed(String::new())).0;
                        over(&g, upto, Some(line.clone()));
                        failed(&g, &Error::Invalid(line));
                    }
                    continue;
                }
                missed.remove(&g);
                over(&g, upto, match &went { Ok(d) => d.live.as_ref().and_then(|l| l.as_ref().err()).map(|why| kept_line(&g, why).0), Err(e) => Some(e.to_string()) });
                match went {
                    Ok(done) if done.next_start && !matches!(done.live, Some(Err(_))) => { told.remove(&g); crate::devtools::waits_for_start(&g, true); }
                    Ok(done) => match done.live {
                        Some(Err(why)) => {
                            crate::logs::warn(format!("a mod didn't switch in {g}: {why:?}"));
                            let (line, waits) = kept_line(&g, &why);
                            crate::devtools::waits_for_start(&g, waits);
                            if !again { failed(&g, &Error::Invalid(line)); }
                        }
                        live => { told.remove(&g); if live.is_some() { crate::devtools::waits_for_start(&g, false); } }
                    },
                    Err(e) => {
                        let text = e.to_string();
                        if told.insert(g.clone(), text.clone()).is_some_and(|was| was == text) { continue; }
                        crate::logs::warn(format!("couldn't bring {g}'s mods into the game's folder: {text}"));
                        failed(&g, &e);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests;
