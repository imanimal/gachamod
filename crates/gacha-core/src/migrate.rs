//! Moving from other mod managers: their mods kept outside the Mods folder, their presets, and what they know about
//! mods that gachamod can't read from the mod folders alone. Owner: MODTOOLS area (docs/spec.md, "Moving from other
//! managers"). Per-mod files inside Mods are managers.rs; IMM's own folders are imm.rs.
//!
//! Each reader below looks at one manager's files for one game and returns a `Source`: mods outside Mods, presets
//! (lists of references to mods), option values and details. Detection only reads (SQLite files open read-only).
//! The import places the outside mods in Mods, rescans, then turns presets into profiles.
//!
//! Links: managers like XX Mod Manager, ZZZ ModManager, Peaky and uyujkk's manager keep every mod in a folder of
//! their own and put a junction in Mods for each mod that is on. gachamod already sees those. With `Mode::Copy`
//! (the default) the links stay as they are and are adopted, so the other manager keeps working, and only the mods
//! it has off (which gachamod can't see) are copied in as turned-off folders. With `Mode::Move` the link itself is
//! removed (never what it points to) and the real folder moves into its place, and the off mods move in too: the
//! other manager's folder is left empty. Undo puts moved folders back (and the links), and sends copies to the
//! app's trash.

use crate::db::{Db, Shared};
use crate::error::{Error, Result};
use crate::ini::VarValue;
use crate::managers::SidecarBack;
use crate::model::{ModEntry, ModSource, Sidecar, DISABLED_PREFIX};
use crate::{games, launch, library, profiles};
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub use settings::{game_folders, Setting, SettingsBack};

mod loaders;
mod readers;
mod same;
mod settings;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod pak_tests;
#[cfg(test)]
mod loader_tests;

// ── what the UI sees ──

/// Another manager found for a game.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherManager {
    /// "jasm", "xxmm", "peaky" ... (pass it back to `import`).
    pub id: String,
    pub name: String,
    /// Its settings file or folder.
    pub place: String,
    /// Its own folder of mods outside Mods, when it has one.
    pub library: Option<String>,
    /// Its mods gachamod already sees in Mods.
    pub inside: u32,
    /// Its mods outside Mods that gachamod can't see.
    pub outside: u32,
    /// Disk space a copy of those takes.
    pub outside_bytes: u64,
    pub presets: u32,
    /// Its mods in Mods it knows more about than gachamod: a name, whose it is, the author, its page. Only counted when it has
    /// nothing else to bring in: they come along with its mods and presets anyway.
    #[serde(default)]
    pub details: u32,
    /// What it is set to that gachamod has a place for and the player hasn't set here (settings.rs).
    #[serde(default)]
    pub settings: Vec<Setting>,
    /// Arguments it starts the game with. They come over only when the player says so (`MigrateOptions::args`).
    #[serde(default)]
    pub args: Option<String>,
    /// What the player has in there that stays behind, since gachamod has no place for it: names the page puts into words
    /// ("commands", "ownCharacters").
    #[serde(default)]
    pub left: Vec<String>,
    /// No manager: a loader's folder, or a Mods folder without one, that somebody filled by hand. `name` is the end of its path.
    #[serde(default)]
    pub folder: bool,
    /// It is open right now (import refuses until it closes).
    pub running: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Copy the outside mods in; the other manager keeps working.
    #[default]
    Copy,
    /// Move them in and replace its links with the real folders; its folder is left empty.
    Move,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MigrateOptions {
    pub mode: Mode,
    /// A folder or file the user picked (SkinSelectImpact's program folder, Fairy's Secret Folder's backup file).
    pub picked: Option<String>,
    /// Its launch arguments come along: the player saw them and ticked it.
    pub args: bool,
    /// The language on screen, so one that changes nothing isn't saved.
    pub lang: Option<String>,
}

/// A folder the import placed in Mods.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Placed {
    /// The library id after the rescan ("" when the scan didn't list it).
    pub id: String,
    /// The other mods in the same folder (a mod whose variants are folders of their own).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<String>,
    /// With `others`: each one's path inside the folder, `id`'s first, as it came ("Night", not "DISABLED Night").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<PathBuf>,
    /// Where it was placed.
    pub at: String,
    /// Where it came from.
    pub from: String,
    pub moved: bool,
    /// The other manager's link it replaced (move only).
    pub link: Option<String>,
    /// `.pak` mods: files that aren't as they lay where it came from, by the path they had there. Of a moved folder, the ones
    /// that got another name or place in it. Of a copy, the ones in the game's folder that go in and out with it now.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lay: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MigrateUndo {
    pub game: String,
    pub manager: String,
    /// The manager's name, for notes ("Integrated Mod Manager").
    pub manager_name: String,
    pub placed: Vec<Placed>,
    pub profiles: Vec<i64>,
    pub sidecars: Vec<SidecarBack>,
    /// Mods the import turned off to match the other manager, and the sub-mods that went off with them, as they were.
    pub turned_off: Vec<crate::model::ModState>,
    /// Mods that got the other manager's option values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub valued: Vec<String>,
    /// Folders without a mod of their own that the mods load files from, copied along: (the copy, the manager's own).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<(String, String)>,
    /// Pictures given to mods that were here, from the manager's copy of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    /// Mods that were here already, so the manager's copies of them stayed out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub same: Vec<String>,
    /// The settings that came along, as they were.
    #[serde(skip_serializing_if = "SettingsBack::is_empty")]
    pub settings: SettingsBack,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrateResult {
    pub manager: String,
    /// Ids of the mods placed in Mods.
    pub added: Vec<String>,
    /// Names of the profiles made from presets.
    pub profiles: Vec<String>,
    pub notes: Vec<String>,
    pub undo: MigrateUndo,
    /// Mods the presets name that aren't on this PC but have a GameBanana page: the downloads that would bring them
    /// in, each already a member of its profiles. Nothing is queued until the player says so (`queue`).
    #[serde(default)]
    pub downloads: Vec<crate::queue::QueueRequest>,
    /// The settings that came along. The ones with a `key` are for the window to keep (`undo.settings.window`).
    #[serde(default)]
    pub settings: Vec<Setting>,
}

// ── what readers find ──

#[derive(Debug, Clone, PartialEq)]
enum Ref {
    /// An absolute folder (in Mods or in the manager's folder).
    Path(PathBuf),
    /// A path from Mods ("Ellen Joe/Coca Cola"); DISABLED prefixes don't matter.
    Rel(String),
    /// A mod folder's name.
    Name(String),
    /// The manager's own id for a mod (`Source::ids`).
    Id(String),
}

#[derive(Debug, Clone, Default)]
struct Entry {
    refs: Vec<Ref>,
    values: Vec<VarValue>,
    /// The mod's GameBanana page, when the manager knew it: a mod that isn't here can be downloaded.
    gb: Option<u64>,
    /// Where the manager kept it under Mods ("Ellen Joe/Bunny"), for a download to land in the same place.
    rel: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Preset {
    name: String,
    entries: Vec<Entry>,
    /// What the player wrote about it.
    about: Option<String>,
    /// The keys that switch to it, in gachamod's words ("Ctrl+Alt+1").
    hotkey: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Meta {
    name: Option<String>, notes: Option<String>, tags: Vec<String>, author: Option<String>, gb_id: Option<u64>, favorite: bool,
    /// Text naming the character, matched against the roster when the mod has none yet.
    character: Option<String>,
    nsfw: bool,
    /// The player typed the name and the notes there themself: in a mod that just came in they win over what its files say.
    own: bool,
}

#[derive(Debug, Clone, Default)]
struct Outside {
    /// The mod's folder, or an archive of it (managers that keep mods packed: it is unpacked in place of a copy).
    dir: PathBuf,
    /// Where it goes in Mods (its path inside the manager's folder).
    rel: String,
    /// On in the other manager.
    on: bool,
    /// Where it already shows in Mods: the manager's link (or its place under one), or its copy.
    shown: Option<PathBuf>,
    /// The link it shows through: to the mod, or to a folder above it (a character, or every mod).
    link: Option<PathBuf>,
    /// A picture the manager keeps outside the mod, copied in as `preview.<ext>` when the mod has none.
    preview: Option<PathBuf>,
}

struct Source {
    id: String,
    name: String,
    exes: &'static [&'static str],
    place: PathBuf,
    library: Option<PathBuf>,
    outside: Vec<Outside>,
    /// Mods of this manager inside Mods (besides shown outside ones).
    inside: u32,
    presets: Vec<Preset>,
    /// The manager's mod ids (lowercased) -> folder.
    ids: HashMap<String, PathBuf>,
    values: Vec<(Vec<Ref>, Vec<VarValue>)>,
    meta: Vec<(Vec<Ref>, Meta)>,
    /// Mods it has off without renaming them (3DMigoto still loads them).
    off: Vec<Vec<Ref>>,
    notes: Vec<String>,
    /// Pictures the player gave mods that are in Mods, kept somewhere else.
    pictures: Vec<(Vec<Ref>, PathBuf)>,
    takes: Vec<settings::Take>,
    left: Vec<&'static str>,
}

impl Source {
    fn new(id: &'static str, name: &'static str, exes: &'static [&'static str], place: &Path) -> Self {
        Source {
            id: id.into(), name: name.into(), exes, place: place.to_path_buf(), library: None, outside: Vec::new(), inside: 0, presets: Vec::new(),
            ids: HashMap::new(), values: Vec::new(), meta: Vec::new(), off: Vec::new(), notes: Vec::new(),
            pictures: Vec::new(), takes: Vec::new(), left: Vec::new(),
        }
    }
    /// A folder somebody filled by hand (loaders.rs).
    fn folder(&self) -> bool { self.id.starts_with(loaders::ID) }
    fn found(&self) -> bool {
        if self.folder() { return self.outside.iter().any(|o| o.shown.is_none()); }
        self.inside > 0 || !self.outside.is_empty() || !self.presets.is_empty() || !self.meta.is_empty() || !self.off.is_empty() || !self.values.is_empty() || !self.takes.is_empty()
    }
    fn running(&self) -> bool { self.exes.iter().any(|e| launch::process_running(e)) }
}

/// Where readers look. Real runs fill it from the environment; tests point it at temp folders.
struct Env {
    game: String,
    mods: PathBuf,
    roaming: Option<PathBuf>,
    local: Option<PathBuf>,
    home: Option<PathBuf>,
    /// Folders a portable program may sit in (Desktop, Downloads, Documents, next to the game ...).
    search: Vec<PathBuf>,
    picked: Option<PathBuf>,
    /// For a game with `.pak` mods: what in its folder is this library's.
    library: crate::paks::Library,
    /// What the look for loaders without a manager goes by (loaders.rs).
    known: loaders::Known,
}

/// A user folder other managers keep their files in: `APPDATA`, `LOCALAPPDATA` or `USERPROFILE`. In a sandbox copy
/// it is the sandbox's stand-in (sandbox.rs), so detection never reads the real ones.
pub(crate) fn profile_dir(var: &str) -> Option<PathBuf> { crate::sandbox::env_dir(var) }

impl Env {
    /// `look`: only to see what there is, so a game whose loader gachamod can still install has an empty `mods`.
    fn real(db: &Db, game: &str, picked: Option<&str>, look: bool) -> Result<Env> {
        let mods = match games::mods_dir(db, game) { Err(Error::NotSetUp(_)) if look && games::def(game).is_some_and(|g| g.xxmi) => PathBuf::new(), m => m? };
        let var = profile_dir;
        let home = var("USERPROFILE");
        let local = var("LOCALAPPDATA");
        let mut search: Vec<PathBuf> = Vec::new();
        if let Some(h) = &home { for d in ["Desktop", "Downloads", "Documents"] { search.push(h.join(d)); } }
        if let Some(l) = &local { search.push(l.clone()); }
        if let Ok(g) = games::game_dir(db, game) { if let Some(p) = g.parent() { search.push(p.to_path_buf()); } search.push(g); }
        if let Ok(i) = games::importer_dir(db, game) { if let Some(p) = i.parent() { search.push(p.to_path_buf()); } }
        let picked = picked.map(str::trim).filter(|p| !p.is_empty()).map(PathBuf::from);
        let known = loaders::Known::of(db, picked.as_deref())?;
        Ok(Env { game: game.to_string(), mods, roaming: var("APPDATA"), local, home, search, picked, known,
            library: if games::def(game).is_some_and(|g| g.paks()) { crate::paks::library(db, game)? } else { Default::default() } })
    }
}

// ── small helpers ──

const MAX_JSON: u64 = 16 * 1024 * 1024;

fn read_json(p: &Path) -> Option<Value> {
    if fs::metadata(p).ok()?.len() > MAX_JSON { return None; }
    let text = crate::ini::decode(&fs::read(p).ok()?);
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// A JSON object's entries in the file's order (serde_json's own map sorts its keys): the order a manager kept
/// presets in, for objects keyed by preset name or id.
#[derive(Debug, Default)]
struct InOrder(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for InOrder {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Entries;
        impl<'de> serde::de::Visitor<'de> for Entries {
            type Value = InOrder;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("a JSON object") }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> std::result::Result<InOrder, A::Error> {
                let mut v = Vec::new();
                while let Some(e) = m.next_entry::<String, Value>()? { v.push(e); }
                Ok(InOrder(v))
            }
        }
        d.deserialize_map(Entries)
    }
}

/// A JSON file read as `T` (InOrder, or a struct holding one).
fn read_as<T: serde::de::DeserializeOwned>(p: &Path) -> Option<T> {
    if fs::metadata(p).ok()?.len() > MAX_JSON { return None; }
    let text = crate::ini::decode(&fs::read(p).ok()?);
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// A string field (any case of the key). A field holding JSON text (electron-store, JASM's settings) stays a string.
fn text(v: &Value, keys: &[&str]) -> Option<String> {
    let o = v.as_object()?;
    keys.iter().find_map(|k| o.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).and_then(|(_, x)| match x {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }))
}

fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object()?.iter().find(|(n, _)| n.eq_ignore_ascii_case(key)).map(|(_, x)| x)
}

/// A value that may be JSON written into a string (localStorage, JASM's LocalSettings.json).
fn unwrap_json(v: &Value) -> Value {
    match v { Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null), x => x.clone() }
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|s| match s {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }).collect()).unwrap_or_default()
}

/// A path as a comparable key: no `\\?\`, backslashes, no trailing slash, lowercase.
fn pkey(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    let s = s.strip_prefix("\\\\?\\UNC\\").map(|r| format!("\\\\{r}")).unwrap_or_else(|| s.strip_prefix("\\\\?\\").unwrap_or(&s).to_string());
    s.trim_end_matches('\\').to_lowercase()
}

fn canon_key(p: &Path) -> String { pkey(&fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())) }

fn same_dir(a: &Path, b: &Path) -> bool { canon_key(a) == canon_key(b) }

/// `p` is `root` or inside it.
fn under(p: &str, root: &str) -> bool { p == root || p.strip_prefix(root).is_some_and(|r| r.starts_with('\\')) }

fn is_link(p: &Path) -> bool { fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) }

fn is_real_dir(p: &Path) -> bool { fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) }

fn real_subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| is_real_dir(p) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
    v.sort();
    v
}

fn files_with_ext(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext))).collect();
    v.sort();
    v
}

fn stem(p: &Path) -> String { p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }

fn name_of(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

fn dir_size(dir: &Path) -> u64 {
    walkdir::WalkDir::new(dir).follow_links(false).into_iter().flatten()
        .filter(|e| e.file_type().is_file()).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()
}

/// A path from Mods with DISABLED prefixes taken off and lowercased, for matching.
fn norm_rel(rel: &str) -> String {
    rel.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty() && *p != ".")
        .map(|p| library::display_folder(p).to_lowercase()).collect::<Vec<_>>().join("/")
}

/// Joined to a folder it stays in there: no path of its own, on this PC or another one.
fn is_folder_name(n: &str) -> bool { !n.contains(['/', '\\', ':']) && n != ".." }

/// A path with a turned-off part ("Ellen/DISABLED_Bunny").
fn off_rel(rel: &str) -> bool { rel.split(['/', '\\']).any(library::is_disabled_name) }

/// The part of `p` below the folder with the key `base` ("Character/Ellen/Bunny"), without DISABLED prefixes; just the
/// folder's name when it isn't in there.
fn rel_below(p: &str, base: &str) -> Option<String> {
    let parts: Vec<&str> = p.split(['/', '\\']).filter(|x| !x.is_empty()).map(library::display_folder).collect();
    let above = base.split('\\').filter(|x| !x.is_empty()).count();
    let from = if under(&pkey(Path::new(p)), base) && parts.len() > above { above } else { parts.len().checked_sub(1)? };
    Some(parts[from..].join("/"))
}

fn open_ro(p: &Path) -> Option<Connection> {
    if !p.is_file() { return None; }
    Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()
}

/// "key = value" lines from d3dx_user.ini, as JASM keeps them ("mod.ini\swapvar" -> "1"), as option values.
fn values_from_pairs(v: Option<&Value>) -> Vec<VarValue> {
    let Some(o) = v.and_then(|x| x.as_object()) else { return Vec::new() };
    o.iter().filter_map(|(k, val)| {
        let value = match val { Value::String(s) => s.trim().to_string(), Value::Number(n) => n.to_string(), _ => return None };
        let k = k.trim().trim_start_matches(['\\', '/']).replace('/', "\\");
        let (ini, var) = k.rsplit_once('\\')?;
        let var = var.trim().trim_start_matches('$');
        (!ini.is_empty() && !var.is_empty() && !value.is_empty()).then(|| VarValue { ini: ini.replace('\\', "/"), var: var.to_string(), value })
    }).collect()
}

fn gb_id_in(url: Option<&str>) -> Option<u64> { url.and_then(crate::managers::gb_mod_id) }

/// Mod folders in a manager's own folder: (folder, path inside it), by the rules of "Finding mods".
fn library_mods(lib: &Path) -> Vec<(PathBuf, String)> {
    library::mod_dirs(lib).into_iter().filter(|(d, rel)| !rel.is_empty() && !is_link(d)).collect()
}

fn outside_from(lib: &Path, on: bool) -> Vec<Outside> {
    library_mods(lib).into_iter().map(|(dir, rel)| Outside { dir, rel, on, ..Default::default() }).collect()
}

/// `outside_from` for a manager whose mods are the folders `depth` levels down in `lib`: one with its variants in folders of
/// their own is one mod, with everything that lies beside them.
fn outside_at(lib: &Path, depth: usize, game: &str) -> Vec<Outside> {
    let m = crate::aliases::Matcher::new(game, &[]);
    let mut whole: HashMap<String, bool> = HashMap::new();
    let mut out: Vec<Outside> = Vec::new();
    for o in outside_from(lib, false) {
        let parts: Vec<&str> = o.rel.split('/').collect();
        if parts.len() > depth {
            let top = parts[..depth].join("/");
            let dir = parts[..depth].iter().fold(lib.to_path_buf(), |d, p| d.join(p));
            if *whole.entry(top.clone()).or_insert_with(|| library::holds_parts(lib, &dir, &m)) {
                if !out.iter().any(|x| x.rel == top) { out.push(Outside { dir, rel: top, ..Default::default() }); }
                continue;
            }
        }
        out.push(o);
    }
    out
}

/// Links in Mods (a few levels down, never followed) that point outside it: (link, where it points).
fn links_in(mods: &Path) -> Vec<(PathBuf, PathBuf)> {
    let root = canon_key(mods);
    let mut out = Vec::new();
    let mut stack = vec![(mods.to_path_buf(), 0u32)];
    while let Some((dir, depth)) = stack.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                let Ok(t) = fs::canonicalize(&p) else { continue };
                if t.is_dir() && !under(&pkey(&t), &root) { out.push((p, t)); }
            } else if ft.is_dir() && depth < 3 {
                stack.push((p, depth + 1));
            }
        }
    }
    out.sort();
    out
}

/// Mark the outside mods that a link in Mods already shows.
fn mark_links(src: &mut Source, links: &[(PathBuf, PathBuf)]) {
    for o in src.outside.iter_mut().filter(|o| o.shown.is_none()) {
        let Ok(real) = fs::canonicalize(&o.dir) else { continue };
        let Some((l, rest)) = links.iter().find_map(|(l, t)| real.strip_prefix(t).ok().map(|r| (l, r))) else { continue };
        o.shown = Some(if rest.as_os_str().is_empty() { l.clone() } else { l.join(rest) });
        o.link = Some(l.clone());
        o.on = true;
    }
}

// ── readers ──

/// JASM and JASM+: `%LOCALAPPDATA%\JASM\ApplicationData_<Game>` (old Genshin: `ApplicationData`), presets in
/// `Presets\<name>.json`, option values in each mod's `.JASM_ModConfig.json` `Preferences`.
fn jasm(env: &Env) -> Vec<Source> {
    let suffix = match env.game.as_str() { "gi" => "Genshin", "hsr" => "Honkai", "ww" => "WuWa", "zzz" => "ZZZ", "ef" => "Endfield", _ => return Vec::new() };
    let Some(root) = env.local.as_ref().map(|l| l.join("JASM")) else { return Vec::new() };
    let mut dir = root.join(format!("ApplicationData_{suffix}"));
    if !dir.is_dir() && env.game == "gi" { dir = root.join("ApplicationData"); }
    if !dir.is_dir() { return Vec::new(); }
    let mut s = Source::new("jasm", "JASM", &["JASM - Just Another Skin Manager.exe", "JASM - Auto Updater.exe"], &dir);
    // the Mods folder its presets' paths start with
    let mut base = pkey(&env.mods);
    if let Some(opts) = read_json(&dir.join("LocalSettings.json")).and_then(|v| get(&v, "ModManagerOptions").map(unwrap_json)) {
        if let Some(m) = text(&opts, &["ModsFolderPath"]) {
            if !same_dir(Path::new(&m), &env.mods) { s.notes.push(format!("JASM uses another Mods folder: {m}")); }
            base = pkey(Path::new(&m));
        }
    }
    let mut seen = HashSet::new();
    for (d, _, around) in library::mods_around(&env.mods, None) {
        // JASM's file is in the mod's folder, also when gachamod found the variants in it one by one before
        let d = around.map_or(d, |(whole, _)| whole);
        let Some(cfg) = Some(&d).filter(|d| seen.insert(pkey(d))).and_then(|d| read_json(&d.join(".JASM_ModConfig.json"))) else { continue };
        s.inside += 1;
        if let Some(id) = text(&cfg, &["Id"]) { s.ids.insert(id.to_lowercase(), d.clone()); }
        let vals = values_from_pairs(get(&cfg, "Preferences"));
        if !vals.is_empty() { s.values.push((vec![Ref::Path(d.clone())], vals)); }
    }
    // in JASM's order (each file's Index), files without one after the rest by name
    let mut found: Vec<(i64, Preset)> = Vec::new();
    for f in files_with_ext(&dir.join("Presets"), "json") {
        let Some(v) = read_json(&f) else { continue };
        let entries = get(&v, "Mods").and_then(|m| m.as_array()).map(|a| a.iter().map(|m| {
            let mut refs = Vec::new();
            let mut rel = None;
            if let Some(id) = text(m, &["ModId"]) { refs.push(Ref::Id(id)); }
            if let Some(p) = text(m, &["FullPath"]) {
                refs.push(Ref::Path(PathBuf::from(&p)));
                refs.push(Ref::Name(name_of(Path::new(&p))));
                rel = rel_below(&p, &base);
            }
            // SourceUrl: a mod that is gone since the preset was saved can be downloaded into its profile
            Entry { refs, values: values_from_pairs(get(m, "Preferences")), gb: gb_id_in(text(m, &["SourceUrl"]).as_deref()), rel }
        }).filter(|e| !e.refs.is_empty()).collect()).unwrap_or_default();
        let index = get(&v, "Index").and_then(Value::as_i64).unwrap_or(i64::MAX);
        found.push((index, Preset { name: stem(&f), entries, ..Default::default() }));
    }
    found.sort_by_key(|(i, _)| *i);
    s.presets = found.into_iter().map(|(_, p)| p).collect();
    settings::jasm(&mut s, &dir);
    vec![s]
}

/// XX Mod Manager: Electron `config.json` with `modSourcePath` (its folder), `modTargetPath` (Mods) and `presetPath`
/// (`<name>.json` with `modIds`, the `id` in each mod's mod.json, or folder names). Its other setups, one a game for people
/// with several, are `config\<name>\config.json`. A preset's name is its file's, whatever `name` in it says, and it can take
/// in others' mods (`experimentalFeatureConfig.inheritPresets`, their ids).
fn xxmm(env: &Env) -> Vec<Source> {
    let Some(roaming) = &env.roaming else { return Vec::new() };
    let mut out: Option<Source> = None;
    let mut read: HashSet<String> = HashSet::new();
    for home in ["xx-mod-manager", "XX Mod Manager"].map(|app| roaming.join(app)) {
        for dir in std::iter::once(home.clone()).chain(real_subdirs(&home.join("config"))) {
            let cfg = dir.join("config.json");
            let Some(v) = read_json(&cfg) else { continue };
            if !text(&v, &["modTargetPath"]).is_some_and(|t| same_dir(Path::new(&t), &env.mods)) { continue; }
            if out.is_none() {
                let mut s = Source::new("xxmm", "XX Mod Manager", &["XX Mod Manager.exe"], &cfg);
                settings::xxmm(&mut s, &v);
                out = Some(s);
            }
            let Some(s) = out.as_mut() else { continue };
            if let Some(src) = text(&v, &["modSourcePath"]).map(PathBuf::from).filter(|p| p.is_dir() && read.insert(canon_key(p))) {
                for d in real_subdirs(&src) {
                    if let Some(id) = read_json(&d.join("mod.json")).and_then(|m| text(&m, &["id"])) { s.ids.insert(id.to_lowercase(), d.clone()); }
                }
                s.outside.extend(outside_from(&src, false));
                s.library.get_or_insert(src);
            }
            let Some(pdir) = text(&v, &["presetPath"]).map(PathBuf::from).filter(|p| read.insert(canon_key(p))) else { continue };
            // (name, id, its mods, the presets it takes in)
            let all: Vec<(String, Option<String>, Vec<String>, Vec<String>)> = files_with_ext(&pdir, "json").iter().filter_map(|f| {
                let p = read_json(f)?;
                let mods = if p.is_array() { strings(Some(&p)) } else { strings(get(&p, "modIds")) };
                let takes = get(&p, "experimentalFeatureConfig").filter(|_| get(&p, "useExperimentalFeature") == Some(&Value::Bool(true))).map(|c| strings(get(c, "inheritPresets"))).unwrap_or_default();
                Some((stem(f), text(&p, &["id"]), mods, takes))
            }).collect();
            for (i, (name, _, mods, takes)) in all.iter().enumerate() {
                let (mut mods, mut takes, mut seen) = (mods.clone(), takes.clone(), HashSet::from([i]));
                while let Some(id) = takes.pop() {
                    let Some(at) = all.iter().position(|p| p.1.as_deref() == Some(id.as_str())).filter(|at| seen.insert(*at)) else { continue };
                    for m in &all[at].2 { if !mods.contains(m) { mods.push(m.clone()); } }
                    takes.extend(all[at].3.iter().cloned());
                }
                // the same name in another setup of this game
                let name = if s.presets.iter().any(|p| p.name.eq_ignore_ascii_case(name)) { format!("{name} ({})", name_of(&dir)) } else { name.clone() };
                s.presets.push(Preset { name, entries: mods.into_iter().map(|i| Entry { refs: vec![Ref::Id(i.clone()), Ref::Name(i)], ..Default::default() }).collect(), ..Default::default() });
            }
        }
    }
    out.into_iter().collect()
}

/// ZZZ ModManager keeps its paths in localStorage; its presets are `<Mods>\..\presets\<name>.json`, arrays of folder
/// names. Its folder of mods is found from its links in Mods (see `linked`).
fn zzmm(env: &Env) -> Vec<Source> {
    if env.game != "zzz" { return Vec::new(); }
    let Some(dir) = env.mods.parent().map(|p| p.join("presets")) else { return Vec::new() };
    let mut s = Source::new("zzmm", "ZZZ ModManager", &["ZZZModManager.exe"], &dir);
    for f in files_with_ext(&dir, "json") {
        let Some(v @ Value::Array(_)) = read_json(&f) else { continue };
        s.presets.push(Preset { name: stem(&f), entries: strings(Some(&v)).into_iter().map(|n| Entry { refs: vec![Ref::Name(n)], ..Default::default() }).collect(), ..Default::default() });
    }
    if s.presets.is_empty() { return Vec::new(); }
    vec![s]
}

/// PeakyModManager v3: `%APPDATA%\peakymodmanager-v3\config.json` (`libraryPath`, `targetPath`). Presets live in
/// localStorage; its "Back up presets" file `<library>\Presets_Backup_<date>.json` ({name: [folder names]}) is read.
fn peaky(env: &Env) -> Vec<Source> {
    let Some(cfg) = env.roaming.as_ref().map(|r| r.join("peakymodmanager-v3").join("config.json")) else { return Vec::new() };
    let Some(v) = read_json(&cfg) else { return Vec::new() };
    match text(&v, &["targetPath"]) {
        Some(t) if !same_dir(Path::new(&t), &env.mods) => return Vec::new(),
        None if env.game != "zzz" => return Vec::new(),
        _ => {}
    }
    let mut s = Source::new("peaky", "Peaky Mod Manager", &["peakymodmanager-v3.exe"], &cfg);
    if let Some(lib) = text(&v, &["libraryPath"]).map(PathBuf::from).filter(|p| p.is_dir()) {
        let backup = fs::read_dir(&lib).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.is_file() && name_of(p).to_ascii_lowercase().starts_with("presets_backup_")).max();
        // in the file's order, which is the order Peaky listed them in
        if let Some(InOrder(obj)) = backup.and_then(|b| read_as::<InOrder>(&b)) {
            for (name, mods) in obj {
                s.presets.push(Preset { name, entries: strings(Some(&mods)).into_iter().map(|n| Entry { refs: vec![Ref::Name(n)], ..Default::default() }).collect(), ..Default::default() });
            }
        }
        s.outside = outside_from(&lib, false);
        s.library = Some(lib);
    }
    vec![s]
}

/// WZMM (ZZZ): `%APPDATA%\wzmm\settings.json` `xxmiPath` (the ZZMI folder). Off mods are moved to
/// `<ZZMI>\dismods\`; groups `%APPDATA%\wzmm\groups\<id>.json` {name, mods: [folder names]}.
fn wzmm(env: &Env) -> Vec<Source> {
    if env.game != "zzz" { return Vec::new(); }
    let Some(dir) = env.roaming.as_ref().map(|r| r.join("wzmm")) else { return Vec::new() };
    if !dir.is_dir() { return Vec::new(); }
    let cfg = read_json(&dir.join("settings.json")).unwrap_or_default();
    let zzmi = text(&cfg, &["xxmiPath"]).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\XXMI\\ZZMI"));
    let mut s = Source::new("wzmm", "WZMM", &["WZMM.exe"], &dir);
    settings::wzmm(&mut s, &cfg);
    if same_dir(&zzmi.join("Mods"), &env.mods) {
        let dis = zzmi.join("dismods");
        if dis.is_dir() { s.outside = outside_from(&dis, false); s.library = Some(dis); }
        if zzmi.join("modvars").is_dir() { s.notes.push("WZMM's other variants in modvars stay where they are".into()); }
    }
    for f in files_with_ext(&dir.join("groups"), "json") {
        let Some(v) = read_json(&f) else { continue };
        // every folder in Mods is one mod to it, a character's too
        let refs = |n: String| match is_folder_name(&n) { true => vec![Ref::Name(n.clone()), Ref::Path(env.mods.join(n))], false => vec![Ref::Name(n)] };
        s.presets.push(Preset { name: text(&v, &["name"]).unwrap_or_else(|| stem(&f)), entries: strings(get(&v, "mods")).into_iter().map(|n| Entry { refs: refs(n), ..Default::default() }).collect(), ..Default::default() });
    }
    vec![s]
}

/// GMM (GenshinModManager): SQLite `%APPDATA%\GenshinModManager\app_data.sqlite` and `app_data_<game>.sqlite`;
/// `settings.mods_folder_path` says which Mods folder a file is for.
fn gmm(env: &Env) -> Vec<Source> {
    let Some(dir) = env.roaming.as_ref().map(|r| r.join("GenshinModManager")) else { return Vec::new() };
    let mut out = Vec::new();
    for f in files_with_ext(&dir, "sqlite") {
        if !name_of(&f).to_ascii_lowercase().starts_with("app_data") { continue; }
        let Some(c) = open_ro(&f) else { continue };
        let mods: Option<String> = c.query_row("SELECT value FROM settings WHERE key = 'mods_folder_path'", [], |r| r.get(0)).ok();
        if !mods.is_some_and(|m| same_dir(Path::new(&m), &env.mods)) { continue; }
        let mut s = Source::new("gmm", "GMM", &["GMM.exe"], &f);
        // its character, but for its groups of the rest ("characters-other")
        const ASSETS: [&str; 2] = [
            "SELECT a.folder_name, a.name, a.description, a.author, a.category_tag, e.name FROM assets a LEFT JOIN entities e ON e.id = a.entity_id AND e.slug NOT LIKE '%-other'",
            "SELECT folder_name, name, description, author, category_tag, NULL FROM assets",
        ];
        if let Some(mut st) = ASSETS.iter().find_map(|q| c.prepare(q).ok()) {
            let rows = st.query_map([], |r| { let t = |i| r.get::<_, Option<String>>(i); Ok((r.get::<_, String>(0)?, t(1)?, t(2)?, t(3)?, t(4)?, t(5)?)) });
            for (folder, name, desc, author, tag, character) in rows.into_iter().flatten().flatten() {
                s.inside += 1;
                let clean = |x: Option<String>| x.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
                s.meta.push((vec![Ref::Rel(folder)], Meta { name: clean(name), notes: clean(desc), author: clean(author), tags: clean(tag).into_iter().collect(), character: clean(character), ..Default::default() }));
            }
        }
        if let Ok(mut st) = c.prepare("SELECT p.name, a.folder_name FROM presets p JOIN preset_assets pa ON pa.preset_id = p.id JOIN assets a ON a.id = pa.asset_id WHERE pa.is_enabled = 1 ORDER BY p.id") {
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
            add_rows(&mut s.presets, rows.into_iter().flatten().flatten().map(|(p, f)| (p, vec![Ref::Rel(f)])));
            // presets with nothing on still count
            if let Ok(mut all) = c.prepare("SELECT name FROM presets ORDER BY id") {
                for n in all.query_map([], |r| r.get::<_, String>(0)).into_iter().flatten().flatten() {
                    if !s.presets.iter().any(|p| p.name == n) { s.presets.push(Preset { name: n, entries: Vec::new(), ..Default::default() }); }
                }
            }
        }
        out.push(s);
    }
    out
}

/// Rows of (preset name, refs) grouped into presets in their order.
fn add_rows(presets: &mut Vec<Preset>, rows: impl Iterator<Item = (String, Vec<Ref>)>) {
    for (name, refs) in rows {
        match presets.iter_mut().find(|p| p.name == name) {
            Some(p) => p.entries.push(Entry { refs, ..Default::default() }),
            None => presets.push(Preset { name, entries: vec![Entry { refs, ..Default::default() }], ..Default::default() }),
        }
    }
}

/// GIMM (Genshin): electron-store `%APPDATA%\gimm\config.json`, `modFolder` (its collection) and `gimiFolder`
/// (Mods). A mod is on when a copy with the same folder name is in Mods.
fn gimm(env: &Env) -> Vec<Source> {
    let Some(cfg) = env.roaming.as_ref().map(|r| r.join("gimm").join("config.json")) else { return Vec::new() };
    let Some(v) = read_json(&cfg) else { return Vec::new() };
    if !text(&v, &["gimiFolder"]).is_some_and(|g| same_dir(Path::new(&g), &env.mods)) { return Vec::new(); }
    let mut s = Source::new("gimm", "GIMM", &["GIMM.exe"], &cfg);
    if let Some(lib) = text(&v, &["modFolder"]).map(PathBuf::from).filter(|p| p.is_dir()) {
        for d in real_subdirs(&lib) {
            let name = name_of(&d);
            let copy = env.mods.join(&name);
            let shown = copy.is_dir().then_some(copy);
            s.outside.push(Outside { rel: name, on: shown.is_some(), shown, dir: d, ..Default::default() });
        }
        s.library = Some(lib);
    }
    vec![s]
}

/// HoyoModManagerGo: SQLite `%LOCALAPPDATA%\HoyoModManagerGo\cache\hmm.db` (mod, playlist,
/// playlist_mod_cross_ref). Its store `<root>\<Genshin|StarRail|ZZZ|WuWa>\<character>\<folder>`; the root is in its
/// rosedb settings under `root_mod_dir`. Mods that are on are copied to `<Mods>\<id>_<folder>`.
fn hoyomm(env: &Env) -> Vec<Source> {
    let folder = match env.game.as_str() { "gi" => "Genshin", "hsr" => "StarRail", "zzz" => "ZZZ", "ww" => "WuWa", _ => return Vec::new() };
    let Some(cache) = env.local.as_ref().map(|l| l.join("HoyoModManagerGo").join("cache")) else { return Vec::new() };
    let db = cache.join("hmm.db");
    let Some(c) = open_ro(&db) else { return Vec::new() };
    let Some(store) = rosedb_path(&cache.join("rosedb_basic"), "root_mod_dir").map(|r| r.join(folder)).filter(|p| p.is_dir()) else { return Vec::new() };
    let mut s = Source::new("hoyomm", "HoyoModManagerGo", &["skin-mod-manager.exe"], &db);
    if let Ok(mut st) = c.prepare("SELECT id, fname, char_name, gb_id FROM mod") {
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<i64>>(3)?)));
        for (id, fname, ch, gb) in rows.into_iter().flatten().flatten() {
            let ch = ch.unwrap_or_default();
            let dir = store.join(&ch).join(&fname);
            if !dir.is_dir() { continue; }
            let copy = env.mods.join(format!("{id}_{fname}"));
            let shown = copy.is_dir().then_some(copy);
            s.ids.insert(id.to_string(), dir.clone());
            // the copies in Mods are named "<id>_<folder>": the folder name is the mod's
            s.meta.push((vec![Ref::Id(id.to_string())], Meta { name: Some(fname.clone()), character: Some(ch.clone()).filter(|c| !c.is_empty()), gb_id: gb.filter(|&g| g > 0).map(|g| g as u64), ..Default::default() }));
            let rel = if ch.is_empty() { fname } else { format!("{ch}/{fname}") };
            s.outside.push(Outside { rel, on: shown.is_some(), shown, dir, ..Default::default() });
        }
    }
    if let Ok(mut st) = c.prepare("SELECT p.playlist_name, x.mod_id FROM playlist p JOIN playlist_mod_cross_ref x ON x.playlist_id = p.id ORDER BY p.id") {
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)));
        let rows: Vec<(String, i64)> = rows.into_iter().flatten().flatten().filter(|(_, m)| s.ids.contains_key(&m.to_string())).collect();
        add_rows(&mut s.presets, rows.into_iter().map(|(p, m)| (p, vec![Ref::Id(m.to_string())])));
    }
    s.library = Some(store);
    vec![s]
}

/// A path saved after `key` in a rosedb data folder (the last one written wins).
fn rosedb_path(dir: &Path, key: &str) -> Option<PathBuf> {
    let mut found = None;
    for f in fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()) {
        if fs::metadata(&f).map(|m| m.len()).unwrap_or(0) > 64 * 1024 * 1024 { continue; }
        let Ok(bytes) = fs::read(&f) else { continue };
        let k = key.as_bytes();
        let mut i = 0;
        while let Some(at) = bytes[i..].windows(k.len()).position(|w| w == k).map(|p| p + i) {
            i = at + k.len();
            // the value follows within a few bytes: a drive letter, a colon and a slash
            let tail = &bytes[i..bytes.len().min(i + 4096)];
            let Some(start) = tail.windows(3).position(|w| w[0].is_ascii_alphabetic() && w[1] == b':' && (w[2] == b'\\' || w[2] == b'/')).filter(|&s| s < 24) else { continue };
            let end = tail[start..].iter().position(|&b| b < 0x20 || b == b'"').map_or(tail.len(), |e| start + e);
            if let Ok(s) = std::str::from_utf8(&tail[start..end]) { found = Some(PathBuf::from(s.trim_end_matches(['\\', '/']))); }
        }
    }
    found
}

/// SkinSelectImpact: a portable program. `Data\App_Settings.json` (`GS_Mods_Path`, `SR_`, `WW_`, `ZZ_`, `AE_`) says
/// which Mods folder; `Data\<prefix>_Presets.json` holds presets whose items name `FolderName` (the character
/// folder) and `SubFolderName` (the mod) under `Mods\SkinSelectImpact`.
fn ssi(env: &Env) -> Vec<Source> {
    let prefix = match env.game.as_str() { "gi" => "GS", "hsr" => "SR", "ww" => "WW", "zzz" => "ZZ", "ef" => "AE", _ => return Vec::new() };
    let mut homes: Vec<PathBuf> = Vec::new();
    if let Some(p) = &env.picked {
        let p = if p.is_file() { p.parent().map(Path::to_path_buf).unwrap_or_default() } else { p.clone() };
        let p = if name_of(&p).eq_ignore_ascii_case("Data") { p.parent().map(Path::to_path_buf).unwrap_or_default() } else { p };
        homes.push(p);
    }
    // the usual spots, two folders down at most
    for base in &env.search {
        for a in real_subdirs(base) {
            if a.join("Data").join("App_Settings.json").is_file() { homes.push(a.clone()); continue; }
            if !name_of(&a).to_ascii_lowercase().contains("skin") { continue; }
            for b in real_subdirs(&a) { if b.join("Data").join("App_Settings.json").is_file() { homes.push(b); } }
        }
        if base.join("Data").join("App_Settings.json").is_file() { homes.push(base.clone()); }
    }
    let mut seen = HashSet::new();
    for home in homes {
        if !seen.insert(canon_key(&home)) { continue; }
        let data = home.join("Data");
        let Some(cfg) = read_json(&data.join("App_Settings.json")) else { continue };
        let key = format!("{prefix}_Mods_Path");
        if !text(&cfg, &[key.as_str()]).is_some_and(|m| same_dir(Path::new(&m), &env.mods)) { continue; }
        let mut s = Source::new("ssi", "SkinSelectImpact", &["SkinSelectImpact.exe"], &home);
        s.inside = library::mod_dirs(&env.mods.join("SkinSelectImpact")).len() as u32;
        if let Some(v) = read_json(&data.join(format!("{prefix}_Presets.json"))) { s.presets = ssi_presets(&v); }
        return vec![s];
    }
    Vec::new()
}

/// SkinSelectImpact's presets: `[{"Name": "Main team", "Mods": ["<character's folder>/<mod's folder>"], "ModsDisplay": ...}]`
/// (8.2, folders without "DISABLED "). Else preset items anywhere in the file: objects with `SubFolderName`, named by
/// their own preset field or by the object holding them.
fn ssi_presets(v: &Value) -> Vec<Preset> {
    const NAME: &[&str] = &["Preset", "PresetName", "Name", "Nombre", "Title"];
    fn item(o: &Value) -> Option<Ref> {
        let sub = text(o, &["SubFolderName"])?;
        let off = ["State", "IsActive", "Enabled"].iter().any(|k| get(o, k).is_some_and(|x| x == &Value::Bool(false) || x.as_str().is_some_and(|s| s.eq_ignore_ascii_case("false"))));
        if off { return None; }
        Some(match text(o, &["FolderName"]) { Some(f) => Ref::Rel(format!("SkinSelectImpact/{f}/{sub}")), None => Ref::Name(sub) })
    }
    fn walk(v: &Value, name: Option<&str>, out: &mut Vec<(String, Vec<Ref>)>) {
        match v {
            Value::Array(a) => for x in a { walk(x, name, out); },
            Value::Object(o) => {
                if get(v, "SubFolderName").is_some() {
                    let own = text(v, &["Preset", "PresetName"]).or_else(|| name.map(str::to_string)).or_else(|| text(v, &["Name", "Nombre"]));
                    if let (Some(n), Some(r)) = (own, item(v)) { out.push((n, vec![r])); }
                    return;
                }
                let here = text(v, NAME);
                let n = here.as_deref().or(name);
                for (k, x) in o {
                    // {"Preset A": [...]}: the key names the preset
                    let key_name = (n.is_none() && x.is_array()).then_some(k.as_str());
                    walk(x, n.or(key_name), out);
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<Preset> = v.as_array().into_iter().flatten().filter_map(|p| {
        let mods = strings(get(p, "Mods"));
        let entries: Vec<Entry> = mods.iter().filter(|m| m.contains(['/', '\\'])).map(|m| Entry { refs: vec![Ref::Rel(format!("SkinSelectImpact/{m}"))], ..Default::default() }).collect();
        (!entries.is_empty()).then_some(Preset { name: text(p, NAME)?, entries, ..Default::default() })
    }).collect();
    let mut rows = Vec::new();
    walk(v, None, &mut rows);
    add_rows(&mut out, rows.into_iter());
    out
}

/// EMMM v2: SQLite `%APPDATA%\com.reynalivan.emmm\app.db`; `games.mods_path`, `collections` and `collection_mods`
/// (`mod_path` from Mods when it was saved, `mod_id` to where the mod is now in `mods`). Each game has a hidden collection
/// it works on (`collection_runtime_state.draft_collection_id`), and a collection can have a whole object off.
fn emmm(env: &Env) -> Vec<Source> {
    let Some(db) = env.roaming.as_ref().map(|r| r.join("com.reynalivan.emmm").join("app.db")) else { return Vec::new() };
    let Some(c) = open_ro(&db) else { return Vec::new() };
    let Ok(mut st) = c.prepare("SELECT id, mods_path FROM games") else { return Vec::new() };
    let games: Vec<(rusqlite::types::Value, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).into_iter().flatten().flatten().collect();
    let Some((gid, _)) = games.into_iter().find(|(_, p)| same_dir(Path::new(p), &env.mods)) else { return Vec::new() };
    let mut s = Source::new("emmm", "EMMM", &["EMMM.exe"], &db);
    const COLLECTIONS: [&str; 2] = [
        "SELECT c.id, c.name, m.folder_path, cm.mod_path FROM collections c JOIN collection_mods cm ON cm.collection_id = c.id LEFT JOIN mods m ON m.id = cm.mod_id \
         WHERE c.game_id = ?1 AND c.id NOT IN (SELECT draft_collection_id FROM collection_runtime_state WHERE draft_collection_id IS NOT NULL) \
         AND NOT EXISTS (SELECT 1 FROM collection_objects o WHERE o.collection_id = c.id AND o.object_ref_key = cm.object_ref_key AND o.is_enabled = 0) ORDER BY c.name, c.id",
        "SELECT c.id, c.name, NULL, m.mod_path FROM collections c JOIN collection_mods m ON m.collection_id = c.id WHERE c.game_id = ?1 ORDER BY c.name, c.id",
    ];
    // two can have one name: one for its safe mode and one for the other
    let mut found: Vec<(rusqlite::types::Value, Preset)> = Vec::new();
    if let Some(mut st) = COLLECTIONS.iter().find_map(|q| c.prepare(q).ok()) {
        let rows = st.query_map([&gid], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)));
        for (id, name, now, then) in rows.into_iter().flatten().flatten() {
            let entry = Entry { refs: now.into_iter().chain([then]).map(|p| if Path::new(&p).is_absolute() { Ref::Path(p.into()) } else { Ref::Rel(p) }).collect(), ..Default::default() };
            match found.iter_mut().find(|(x, _)| *x == id) { Some((_, p)) => p.entries.push(entry), None => found.push((id, Preset { name, entries: vec![entry], ..Default::default() })) }
        }
    }
    s.presets.extend(found.into_iter().map(|(_, p)| p));
    vec![s]
}

/// Fairy's Secret Folder keeps profiles in WebView2 storage; its Settings > Backup file is read when the user picks
/// it: `keys.mod_profiles` (JSON text: [{name, tab, enabledModRelativePaths}], paths from `Mods\<tab's folder>`) and
/// `keys.favoriteMods`.
fn fairy(env: &Env) -> Vec<Source> {
    if env.game != "zzz" { return Vec::new(); }
    let Some(file) = env.picked.as_ref().filter(|p| p.is_file()) else { return Vec::new() };
    let Some(v) = read_json(file) else { return Vec::new() };
    let Some(keys) = get(&v, "keys") else { return Vec::new() };
    let tab_dir = |t: &str| match t { "npcs" => "NPCs", "bangboos" => "Bangboos", "weapons" => "Weapons", "ui" => "UI", "enemies" => "Enemies", _ => "Playable Characters" };
    let mut s = Source::new("fairy", "Fairy's Secret Folder", &["zzzmodmanager-tauri.exe", "ZZZ Mod Hub.exe"], file);
    if let Some(Value::Array(list)) = get(keys, "mod_profiles").map(unwrap_json) {
        for p in &list {
            let Some(name) = text(p, &["name"]) else { continue };
            let base = tab_dir(&text(p, &["tab"]).unwrap_or_default());
            let entries = strings(get(p, "enabledModRelativePaths")).into_iter().map(|r| {
                let leaf = r.rsplit(['/', '\\']).next().unwrap_or(&r).to_string();
                Entry { refs: vec![Ref::Rel(format!("{base}/{r}")), Ref::Rel(r), Ref::Name(leaf)], ..Default::default() }
            }).collect();
            s.presets.push(Preset { name, entries, ..Default::default() });
        }
    }
    for n in strings(get(keys, "favoriteMods").map(unwrap_json).as_ref()) {
        s.meta.push((vec![Ref::Name(n)], Meta { favorite: true, ..Default::default() }));
    }
    settings::fairy(&mut s, keys);
    vec![s]
}

/// WuWa Mod Manager: `<Mods>\presets.json` {presets: {id: {name, enabled_mods: [mod.json ids]}}}.
fn wuwamoma(env: &Env) -> Vec<Source> {
    let file = env.mods.join("presets.json");
    let Some(v) = read_json(&file) else { return Vec::new() };
    let Some(presets) = get(&v, "presets").and_then(|p| p.as_object()) else { return Vec::new() };
    let mut s = Source::new("wuwamoma", "WuWa Mod Manager", &["WuwaMoMa.exe", "wuwa_mod_manager.exe"], &file);
    for d in real_subdirs(&env.mods) {
        if let Some(id) = read_json(&d.join("mod.json")).and_then(|m| text(&m, &["id"])) { s.inside += 1; s.ids.insert(id.to_lowercase(), d); }
    }
    // in the file's order
    #[derive(Deserialize)]
    struct File { #[serde(alias = "Presets")] presets: InOrder }
    let ordered = read_as::<File>(&file).map(|f| f.presets.0).unwrap_or_else(|| presets.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    for (_, p) in &ordered {
        let Some(name) = text(p, &["name"]) else { continue };
        s.presets.push(Preset { name, entries: strings(get(p, "enabled_mods")).into_iter().map(|i| Entry { refs: vec![Ref::Id(i)], ..Default::default() }).collect(), ..Default::default() });
    }
    vec![s]
}

/// GB Mod Manager: `%USERPROFILE%\.gb-mod-manager\store.json` `mods` {<id>: {id (the mod's on GameBanana), name, gameId,
/// fileId, installPath, enabled}}. Its off switch only flips `enabled`, so those mods still load; gachamod turns them off for
/// real. An older version kept every game's mods in `%APPDATA%\GB Mod Manager\mods` with links in Mods: those come in for
/// their own game only.
fn gbmm(env: &Env) -> Vec<Source> {
    let game_id = match env.game.as_str() { "gi" => 8552, "hsr" => 18366, "zzz" => 19567, "ww" => 20357, "ef" => 21842, _ => 0 };
    let Some(file) = env.home.as_ref().map(|h| h.join(".gb-mod-manager").join("store.json")) else { return Vec::new() };
    let Some(v) = read_json(&file) else { return Vec::new() };
    let Some(mods) = get(&v, "mods").and_then(|m| m.as_object()) else { return Vec::new() };
    let root = canon_key(&env.mods);
    let mut s = Source::new("gbmm", "GB Mod Manager", &["GB Mod Manager.exe", "gb-mod-manager.exe"], &file);
    let number = |m: &Value, k: &str| text(m, &[k]).and_then(|n| n.parse::<u64>().ok()).filter(|n| *n > 0);
    for m in mods.values() {
        let Some(p) = text(m, &["installPath"]).map(PathBuf::from).filter(|p| p.is_dir()) else { continue };
        let inside = under(&canon_key(&p), &root);
        if !inside && number(m, "gameId") != Some(game_id) { continue; }
        // `gbId` is only there when the player set it; a mod it downloaded (it has a file's id) goes by its own
        let gb = number(m, "gbId").or_else(|| gb_id_in(text(m, &["profileUrl"]).as_deref())).or_else(|| number(m, "id").filter(|_| number(m, "fileId").is_some()));
        s.meta.push((vec![Ref::Path(p.clone())], Meta { name: text(m, &["name"]), gb_id: gb, ..Default::default() }));
        if get(m, "enabled") == Some(&Value::Bool(false)) { s.off.push(vec![Ref::Path(p.clone())]); }
        if inside { s.inside += 1; continue; }
        s.library = p.parent().map(Path::to_path_buf);
        s.outside.push(Outside { rel: name_of(&p), dir: p, ..Default::default() });
    }
    vec![s]
}

/// Integrated Mod Manager's presets (`config<CODE>.json` `presets`: [{name, data: ["Character\\Mod"]}]) and what
/// its `data` knows about each mod (GameBanana page, tags, note). Its mods move with imm.rs; these refs find them
/// before and after that move, and after IMM's own "stop using IMM" put them back in Mods (that also leaves each
/// preset as `Mods\Presets\<name>.txt`, one "Character\Mod" a line, read when the config has none by that name).
/// A preset's mod that is gone but has a GameBanana page can be downloaded into its profile.
///
/// IMM's store can be in a folder of the player's own ("Source Dir", which IMM advises for a drive that can't have links):
/// then Mods has only its links, imm.rs finds nothing to move, and its mods come in here like any other manager's.
fn imm_presets(env: &Env) -> Vec<Source> {
    let code = match env.game.as_str() { "ww" => "WW", "zzz" => "ZZ", "gi" => "GI", "hsr" => "SR", "ef" => "EF", _ => return Vec::new() };
    let config = env.local.as_ref().map(|l| l.join("Integrated Mod Manager (IMM)")).and_then(|dir| {
        let want = format!("config{code}.json").to_ascii_lowercase();
        fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).find(|p| name_of(p).to_ascii_lowercase() == want)
    });
    let v = config.as_deref().and_then(read_json).unwrap_or(Value::Null);
    let txt_dir = env.mods.join("Presets");
    // IMM's lines name a mod by "Character\Mod"; a Presets folder of other text files isn't IMM's
    let txts: Vec<PathBuf> = files_with_ext(&txt_dir, "txt").into_iter()
        .filter(|f| fs::read(f).is_ok_and(|b| b.len() < 1 << 20 && crate::ini::decode(&b).lines().any(|l| l.contains('\\'))))
        .collect();
    let Some(place) = config.clone().or_else(|| txts.first().map(|_| txt_dir.clone())) else { return Vec::new() };
    let mut s = Source::new("imm", "Integrated Mod Manager", &[crate::imm::PROCESS], &place);
    let own = get(&v, "custom").is_some_and(|c| c.as_bool().unwrap_or(c.as_i64().unwrap_or(0) != 0));
    let here = text(&v, &["targetDir"]).is_none_or(|t| same_dir(Path::new(&t), &env.mods));
    if let Some(dir) = text(&v, &["sourceDir"]).map(PathBuf::from).filter(|d| own && here && !same_dir(d, &env.mods)) {
        s.library = crate::imm::STORES.iter().map(|n| dir.join(n)).find(|d| is_real_dir(d));
        if let Some(store) = &s.library { s.outside = outside_at(store, 2, &env.game).into_iter().filter(|o| !crate::imm::imm_own(o.rel.split(['/', '\\']).next().unwrap_or_default())).collect(); }
    }
    let store = s.library.clone();
    let data = get(&v, "data").and_then(Value::as_object);
    let key = |k: &str| k.split(['/', '\\']).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
    let refs = |k: &str| store.iter().map(|d| Ref::Path(k.split('/').fold(d.clone(), |d, p| d.join(p)))).chain([Ref::Rel(k.to_string()), Ref::Rel(format!("{}/{k}", crate::imm::STORE))]).collect::<Vec<_>>();
    // what IMM knew about each mod, by "character/mod" lowercased
    let mut known: HashMap<String, (Option<u64>, Meta)> = HashMap::new();
    for (k, d) in data.into_iter().flatten() {
        let k = key(k);
        let gb = gb_id_in(text(d, &["source"]).as_deref());
        let (tags, favorite, nsfw) = crate::imm::tags(strings(get(d, "tags")));
        let meta = Meta { notes: text(d, &["note"]).map(|n| n.chars().take(2000).collect()), tags, gb_id: gb, favorite, nsfw, ..Default::default() };
        if meta.gb_id.is_some() || meta.notes.is_some() || !meta.tags.is_empty() || favorite || nsfw { s.meta.push((refs(&k), meta.clone())); }
        if store.is_some() {
            let vals: Vec<VarValue> = crate::imm::config_values(get(d, "vars")).into_iter().map(|(ini, var, value)| VarValue { ini, var, value }).collect();
            if !vals.is_empty() { s.values.push((refs(&k), vals)); }
        }
        known.insert(k.to_lowercase(), (gb, meta));
    }
    let entry = |k: &str| {
        let k = key(k);
        let gb = known.get(&k.to_lowercase()).and_then(|(g, _)| *g);
        Entry { refs: refs(&k), gb, rel: Some(k), ..Default::default() }
    };
    for p in get(&v, "presets").and_then(|p| p.as_array()).into_iter().flatten() {
        let Some(name) = text(p, &["name"]) else { continue };
        let hotkey = text(p, &["hotkey"]).and_then(|h| crate::imm::imm_hotkey(&h));
        s.presets.push(Preset { name, entries: strings(get(p, "data")).iter().map(|k| entry(k)).collect(), hotkey, ..Default::default() });
    }
    if let Some(dir) = config.as_deref().and_then(Path::parent) { settings::imm(&mut s, dir, &env.game, &v); }
    for f in txts {
        let name = stem(&f);
        if name.is_empty() || s.presets.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) { continue; }
        let Ok(bytes) = fs::read(&f) else { continue };
        let entries: Vec<Entry> = crate::ini::decode(&bytes).lines().map(str::trim).filter(|l| !l.is_empty()).map(entry).collect();
        if !entries.is_empty() { s.presets.push(Preset { name, entries, ..Default::default() }); }
    }
    vec![s]
}

/// Links in Mods to folders no reader claimed: another manager's folder (ZZZ ModManager, uyujkk's Integrated Mod
/// Manager, or one gachamod doesn't know). Targets are grouped by the folder above them; groups that share the
/// folder above that are one folder (`<library>\<character>\<mod>`). A lone link to a folder of mods is the player's
/// own: they all show already, and the folder above can hold another game's mods. A drive, a folder that holds Mods
/// and the ones everything lands in (Downloads, Documents) are never a library.
fn linked(env: &Env, sources: &mut Vec<Source>, links: &[(PathBuf, PathBuf)]) {
    let claimed: Vec<String> = sources.iter().filter_map(|s| s.library.as_deref()).map(canon_key).collect();
    let mods = canon_key(&env.mods);
    let shared: Vec<String> = env.search.iter().chain(&env.home).chain(&env.roaming).chain(&env.local).map(|p| canon_key(p)).collect();
    let too_wide = |p: &Path| { let k = pkey(p); p.parent().is_none() || under(&mods, &k) || shared.contains(&k) };
    let targets: Vec<&PathBuf> = links.iter().map(|(_, t)| t).filter(|t| !claimed.iter().any(|c| under(&pkey(t), c))).collect();
    let mut parents: Vec<PathBuf> = Vec::new();
    for t in &targets {
        let Some(p) = t.parent().map(Path::to_path_buf) else { continue };
        if too_wide(&p) || parents.iter().any(|x| pkey(x) == pkey(&p)) { continue; }
        let lone = !targets.iter().any(|x| x != t && x.parent() == t.parent());
        if lone && !crate::imm::looks_like_mod(t) && crate::managers::read(t).is_none() && library::mod_dirs(t).len() > 1 { continue; }
        parents.push(p);
    }
    // folders whose parents are the same: their parent is the library
    let mut libs: Vec<PathBuf> = Vec::new();
    for p in &parents {
        let gp = p.parent().map(Path::to_path_buf).filter(|g| !too_wide(g));
        let siblings = gp.as_ref().map_or(0, |g| parents.iter().filter(|x| x.parent().is_some_and(|xp| pkey(xp) == pkey(g))).count());
        let lib = if siblings >= 2 { gp.unwrap_or_else(|| p.clone()) } else { p.clone() };
        if !libs.iter().any(|l| pkey(l) == pkey(&lib)) { libs.push(lib); }
    }
    // a folder inside another one is part of it
    let keys: Vec<String> = libs.iter().map(|l| pkey(l)).collect();
    libs.retain(|l| { let k = pkey(l); !keys.iter().any(|o| *o != k && under(&k, o)) });
    for lib in libs {
        // its mods are as deep in its folder as the ones its links show
        let depth = targets.iter().filter_map(|t| t.strip_prefix(&lib).ok()).map(|r| r.components().count()).max().unwrap_or(1).max(1);
        // ZZZ ModManager's presets came without its folder
        if let Some(z) = sources.iter_mut().find(|s| s.id == "zzmm" && s.library.is_none()) {
            z.outside = outside_at(&lib, depth, &env.game);
            z.library = Some(lib);
            continue;
        }
        // one row for all of them: `import` finds a manager by its id
        if let Some(s) = sources.iter_mut().find(|s| s.id == "linked") { s.outside.extend(outside_at(&lib, depth, &env.game)); continue; }
        let mut s = Source::new("linked", "Another mod manager", &[], &lib);
        s.outside = outside_at(&lib, depth, &env.game);
        s.library = Some(lib);
        sources.push(s);
    }
}

/// Every manager found for the game, read only. Extra readers go in this list (JASM's own format reader is `jasm`).
fn read_all(env: &Env) -> Vec<Source> {
    const READERS: &[fn(&Env) -> Vec<Source>] = &[
        jasm, xxmm, zzmm, peaky, wzmm, gmm, gimm, hoyomm, ssi, emmm, fairy, wuwamoma, gbmm, imm_presets,
        readers::moddeck, readers::eous, readers::butler, readers::nahida, readers::d3dxsm, readers::acgcag, readers::off_folders, settings::hestia,
    ];
    // managers of .pak mods, for the games that load those (paks.rs); the rest know only 3DMigoto's
    const PAK_READERS: &[fn(&Env) -> Vec<Source>] = &[readers::aurora, readers::by_hand, readers::silverium, readers::spmm];
    let readers = match games::def(&env.game).filter(|g| g.paks()) {
        None => READERS,
        // the last two are for Silver Palace alone
        Some(g) if g.id != "sp" => &PAK_READERS[..2],
        Some(_) => PAK_READERS,
    };
    let mut sources: Vec<Source> = crate::progress::each(readers).flat_map(|r| r(env)).collect();
    let links = links_in(&env.mods);
    linked(env, &mut sources, &links);
    let root = canon_key(&env.mods);
    for s in &mut sources {
        mark_links(s, &links);
        // a manager's folder can be Mods itself, or one above it: those mods are here already
        let all = s.outside.len();
        s.outside.retain(|o| o.shown.is_some() || !under(&canon_key(&o.dir), &root));
        s.inside += (all - s.outside.len()) as u32;
    }
    sources.retain(Source::found);
    // first, so the presets of a manager that used one of them find its mods here
    let mut all = loaders::read(env, &sources);
    all.retain(Source::found);
    all.extend(sources);
    all
}

fn summary(s: &Source) -> OtherManager {
    let hidden: Vec<&Outside> = s.outside.iter().filter(|o| o.shown.is_none()).collect();
    OtherManager {
        id: s.id.clone(), name: s.name.clone(), place: s.place.to_string_lossy().into_owned(),
        library: s.library.as_ref().map(|l| l.to_string_lossy().into_owned()),
        inside: s.inside + (s.outside.len() - hidden.len()) as u32,
        outside: hidden.len() as u32,
        outside_bytes: crate::progress::each(&hidden).map(|o| dir_size(&o.dir)).sum(),
        presets: s.presets.len() as u32,
        details: 0,
        settings: s.takes.iter().filter(|t| !matches!(t, settings::Take::Args(_))).map(settings::Take::shown).collect(),
        args: s.takes.iter().find_map(|t| match t { settings::Take::Args(a) => Some(a.clone()), _ => None }),
        left: s.left.iter().map(|l| l.to_string()).collect(),
        folder: s.folder(),
        running: s.running(),
        notes: s.notes.clone(),
    }
}

#[track_caller]
fn lock(db: &Shared) -> Result<crate::db::Guard<'_>> {
    db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))
}

// ── what earlier imports brought in ──

/// What earlier imports made, per game and manager, so a second "Bring in" doesn't make the same profiles or copy
/// the same folders again: preset names (trimmed, lowercased) -> the profile made, and copied folders (`canon_key`)
/// -> the mod the copy became. Kept in the setting `migrate.done`; an entry whose profile or mod is gone counts as
/// not brought in.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Done {
    presets: HashMap<String, i64>,
    copied: HashMap<String, String>,
    /// What it knew about the mods in Mods came over: anything the player empties since stays empty.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    detailed: bool,
    /// Its settings came over: what the player changes back since stays that way.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    settled: bool,
}

const DONE: &str = "migrate.done";

fn done_all(db: &Db) -> HashMap<String, Done> { db.setting_json(DONE).ok().flatten().unwrap_or_default() }

fn done_key(game: &str, manager: &str) -> String { format!("{game}/{manager}") }

fn preset_key(name: &str) -> String { name.trim().to_lowercase() }

/// Leave out what an earlier import brought in and is still there: presets whose profile exists, folders whose
/// copy is still in the library (it shows in Mods, like a link would), and settings that are set here.
fn skip_done(db: &Db, game: &str, sources: &mut [Source]) {
    let all = done_all(db);
    for s in sources.iter_mut() {
        let d = all.get(&done_key(game, &s.id));
        s.takes = settings::open(db, game, std::mem::take(&mut s.takes), d.is_some_and(|d| d.settled));
        let Some(d) = d else { continue };
        s.presets.retain(|p| !d.presets.get(&preset_key(&p.name)).is_some_and(|id| profiles::get(db, *id).is_ok_and(|x| x.game == game)));
        for o in s.outside.iter_mut().filter(|o| o.shown.is_none()) {
            let Some(id) = d.copied.get(&canon_key(&o.dir)) else { continue };
            if let Ok(e) = library::get(db, game, id) { o.shown = Some(PathBuf::from(e.path)); }
        }
    }
}

/// Note what an import made (see `Done`).
fn note_done(db: &Db, game: &str, manager: &str, presets: &[(String, i64)], copies: &[(String, String)]) {
    let mut all = done_all(db);
    let d = all.entry(done_key(game, manager)).or_default();
    d.detailed = true;
    for (name, id) in presets { d.presets.insert(name.clone(), *id); }
    for (from, id) in copies { d.copied.insert(from.clone(), id.clone()); }
    if let Err(e) = db.set_setting_json(DONE, &all) { crate::logs::warn(format!("couldn't note what was brought in: {e}")); }
}

/// Note profiles another module made from a manager's presets (imm.rs's move), so "Bring in" doesn't make them twice.
pub(crate) fn note_presets_done(db: &Db, game: &str, manager: &str, made: &[(String, i64)]) {
    let made: Vec<(String, i64)> = made.iter().map(|(n, id)| (preset_key(n), *id)).collect();
    note_done(db, game, manager, &made, &[]);
}

/// Note that a manager's settings came over (see `Done`).
fn note_settled(db: &Db, game: &str, manager: &str) {
    let mut all = done_all(db);
    all.entry(done_key(game, manager)).or_default().settled = true;
    if let Err(e) = db.set_setting_json(DONE, &all) { crate::logs::warn(format!("couldn't note what was brought in: {e}")); }
}

/// Forget what an undone import made.
fn forget_done(db: &Db, u: &MigrateUndo) {
    let mut all = done_all(db);
    let Some(d) = all.get_mut(&done_key(&u.game, &u.manager)) else { return };
    d.presets.retain(|_, id| !u.profiles.contains(id));
    d.copied.retain(|_, id| !u.same.contains(id) && !u.placed.iter().any(|p| !p.moved && &p.id == id));
    d.detailed = false;
    if !u.settings.is_empty() { d.settled = false; }
    if d.presets.is_empty() && d.copied.is_empty() { all.remove(&done_key(&u.game, &u.manager)); }
    if let Err(e) = db.set_setting_json(DONE, &all) { crate::logs::warn(format!("couldn't note an undone import: {e}")); }
}

/// The other managers that left mods, presets or details for this game. Reads only.
pub fn detect(db: &Shared, game: &str, picked: Option<&str>) -> Result<Vec<OtherManager>> {
    let env = { let d = lock(db)?; Env::real(&d, game, picked, true)? };
    let mut all = crate::progress::part(0.0, 0.5, || read_all(&env));
    skip_done(&*lock(db)?, game, &mut all);
    // the managers' own are told once there is a Mods folder to hold them against
    let ready = !env.mods.as_os_str().is_empty();
    all.retain(|s| s.found() && (ready || s.folder()));
    if !ready && all.is_empty() { games::mods_dir(&*lock(db)?, game)?; }
    let details = { let d = lock(db)?; all.iter().map(|s| count_details(&d, &env, s)).collect::<Result<Vec<u32>>>()? };
    // measuring the mods they keep outside is the other half
    Ok(crate::progress::aside(0.5, 1.0, || crate::progress::each(&all).zip(details).map(|(s, details)| OtherManager { details, ..summary(s) }).collect()))
}

/// How many mods here a manager with nothing else to bring in would fill something in for.
fn count_details(db: &Db, env: &Env, s: &Source) -> Result<u32> {
    let game = env.game.as_str();
    if s.meta.is_empty() || !s.presets.is_empty() || s.outside.iter().any(|o| o.shown.is_none()) || done_all(db).get(&done_key(game, &s.id)).is_some_and(|d| d.detailed) { return Ok(0); }
    let (list, m) = (library::list(db, game)?, library::matcher(db, game)?);
    let r = Resolver::new(&env.mods, &list, &[], s, &library::character_names(db, game)?);
    let news: HashSet<String> = details_for(&r, s).into_iter().filter(|(id, meta, first)| {
        list.iter().find(|e| e.id == *id).is_some_and(|e| library::read_sidecar(Path::new(&e.path)).is_some_and(|sc| filled(&sc, e, meta, *first, false, &m) != sc))
    }).map(|(id, ..)| id).collect();
    Ok(news.len() as u32)
}

/// What the manager kept in its own files, by mod here. Variants that are mods of their own here each get it, the mod's name
/// and page only the first one: the others are told apart by theirs, and an update is offered once.
fn details_for<'a>(r: &Resolver, s: &'a Source) -> Vec<(String, &'a Meta, bool)> {
    s.meta.iter().flat_map(|(refs, meta)| r.find_all(refs).into_iter().enumerate().map(move |(n, (id, _))| (id, meta, n == 0))).collect()
}

/// A mod's details with what the manager knows where gachamod knows nothing. `new`: the mod just came in, so what is
/// there is from its files, and what the player typed in the manager wins over that (`Meta::own`).
fn filled(sc: &Sidecar, e: &ModEntry, meta: &Meta, first: bool, new: bool, m: &crate::aliases::Matcher) -> Sidecar {
    let mut sc = sc.clone();
    let typed = new && meta.own;
    if let Some(n) = meta.name.as_ref().filter(|_| first) { if typed || sc.name.trim().is_empty() || sc.name == library::display_folder(&e.folder) { sc.name = n.chars().take(200).collect(); } }
    if sc.notes.is_none() || (typed && meta.notes.is_some()) { sc.notes = meta.notes.clone(); }
    if sc.tags.is_empty() { sc.tags = meta.tags.clone(); }
    if meta.favorite { sc.favorite = true; }
    if meta.nsfw { sc.nsfw = true; }
    if sc.character.as_deref().is_none_or(|c| c.trim().is_empty()) {
        if let Some(found) = meta.character.as_deref().map(str::trim).filter(|c| !c.is_empty()).and_then(|c| m.exact(c).or_else(|| m.best(&[c]))) {
            sc.character = Some(found);
        }
    }
    match (&mut sc.source, meta.gb_id.filter(|_| first)) {
        (None, Some(id)) => sc.source = Some(ModSource { site: "gamebanana".into(), mod_id: id, url: format!("https://gamebanana.com/mods/{id}"), submitter: meta.author.clone(), ..Default::default() }),
        (Some(s), _) if s.submitter.is_none() && meta.author.is_some() => s.submitter = meta.author.clone(),
        _ => {}
    }
    sc
}

/// Bring one manager's mods and presets into gachamod (see the module comment for what happens to its links).
pub fn import(db: &Shared, game: &str, manager: &str, opts: &MigrateOptions) -> Result<MigrateResult> {
    let env = { let d = lock(db)?; Env::real(&d, game, opts.picked.as_deref(), false)? };
    let mut all = crate::progress::aside(0.0, 0.05, || read_all(&env));
    skip_done(&*lock(db)?, game, &mut all);
    let mut src = all.into_iter().find(|s| s.id == manager)
        .ok_or_else(|| Error::Invalid("That manager has nothing for this game anymore. Look again".into()))?;
    // a sandbox copy (sandbox.rs) only reads a folder picked outside it, and a loader without a manager keeps what it has
    let mode = if src.folder() || src.outside.iter().any(|o| !crate::sandbox::allows(&o.dir)) { Mode::Copy } else { opts.mode };
    if mode == Mode::Copy {
        // copying fills the drive: refuse before the first folder rather than stop halfway
        let need: u64 = crate::progress::aside(0.05, 0.1, || crate::progress::each(&src.outside).filter(|o| o.shown.is_none()).map(|o| dir_size(&o.dir)).sum());
        if let Some(free) = crate::platform::free_space(&env.mods).filter(|&f| need > 0 && need + need / 20 + crate::platform::SPARE_BYTES > f) {
            return Err(Error::Invalid(format!(
                "Not enough free space: copying {}'s mods takes {} and the drive with the Mods folder has {} free. Move them instead, or free some space",
                src.name, size_text(need), size_text(free))));
        }
    }
    if src.running() {
        return Err(Error::Conflict(format!("Close {} first. It could change the mod folders while gachamod reads them", src.name)));
    }
    if launch::running(game) {
        return Err(Error::Conflict("Close the game first. Mods can't move while it has them open".into()));
    }
    let takes = std::mem::take(&mut src.takes);
    let mut out = crate::progress::part(0.1, 1.0, || run(db, &env, src, mode))?;
    take_settings(&*lock(db)?, game, takes, opts, &mut out);
    Ok(out)
}

/// The settings, after the mods: with nothing else to bring in, the message is about them.
fn take_settings(d: &Db, game: &str, takes: Vec<settings::Take>, opts: &MigrateOptions, out: &mut MigrateResult) {
    if takes.is_empty() { return; }
    settings::apply(d, game, takes, opts, out);
    if out.settings.is_empty() { return; }
    note_settled(d, game, &out.undo.manager);
    let nothing = format!("Nothing new to bring in from {}", out.manager);
    if let Some(head) = out.notes.first_mut().filter(|h| **h == nothing) { *head = format!("Brought in settings from {}", out.manager); }
}

// ── the import ──

/// "1.4 GB", "820 MB".
fn size_text(b: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = b as f64 / MB;
    if mb >= 999.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{} MB", mb.ceil() as u64) }
}

/// The download for a preset's mod that isn't on this PC: its GameBanana page, placed where the manager kept it
/// ("Ellen Joe/Bunny"), off, under the id its profiles already list.
fn download_for(game: &str, gb: u64, id: &str, rel: Option<&str>) -> crate::queue::QueueRequest {
    let rel = rel.unwrap_or_default().trim_matches('/');
    let (group, leaf) = match rel.rsplit_once('/') { Some((g, l)) => (Some(g), l), None => (None, rel) };
    // IMM names a folder after its archive at times ("bunny_v2.zip")
    let lower = leaf.to_ascii_lowercase();
    let name = [".zip", ".7z", ".rar"].iter().find(|x| lower.ends_with(*x)).map_or(leaf, |x| &leaf[..leaf.len() - x.len()]).trim().to_string();
    let rel_path = match (group, name.is_empty()) { (_, true) => String::new(), (Some(g), _) => format!("{g}/{name}"), (None, _) => name.clone() };
    let source = ModSource { site: "gamebanana".into(), mod_id: gb, url: format!("https://gamebanana.com/mods/{gb}"), ..Default::default() };
    crate::queue::QueueRequest {
        game: game.into(),
        gb_mod_id: gb,
        meta: crate::install::InstallMeta {
            name: (!name.is_empty()).then(|| name.clone()),
            // a category is a hint for the character, not always one ("UI", "Other")
            category: group.and_then(|g| g.rsplit('/').next()).map(str::to_string),
            source: Some(source),
            setups: vec![crate::install::ModSetup {
                sidecar: Sidecar { format: 1, id: id.into(), name, ..Default::default() },
                rel_path, enabled: false, ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A free folder name in `parent` for `leaf`, on or off.
fn free_leaf(parent: &Path, leaf: &str) -> String {
    let taken = |n: &str| { let a = parent.join(n); let b = parent.join(format!("{DISABLED_PREFIX}{n}")); a.exists() || b.exists() || is_link(&a) || is_link(&b) };
    if !taken(leaf) { return leaf.to_string(); }
    (2..1000).map(|i| format!("{leaf} ({i})")).find(|n| !taken(n)).unwrap_or_else(|| format!("{leaf} ({})", library::new_id()))
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    // one big mod can take many seconds, so the bar moves with its bytes
    let (all, mut done) = (dir_size(from), 0u64);
    for e in walkdir::WalkDir::new(from).follow_links(false).min_depth(1) {
        let e = e.map_err(|e| Error::Io(e.into()))?;
        let Ok(rel) = e.path().strip_prefix(from) else { continue };
        let target = to.join(rel);
        if e.file_type().is_dir() { fs::create_dir_all(&target)?; } else if e.file_type().is_file() {
            done += fs::copy(e.path(), &target)?;
            crate::progress::step(done as usize, all as usize);
        }
    }
    Ok(())
}

/// Unpack a manager's archive of one mod into `to`. When everything sits in one folder with no ini beside it, that
/// folder's contents go up a level, so the mod folder is `to` itself.
fn unpack(archive: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    crate::archive::extract(archive, to)?;
    loop {
        let items: Vec<PathBuf> = fs::read_dir(to)?.flatten().map(|e| e.path()).collect();
        let [only] = items.as_slice() else { return Ok(()) };
        if !is_real_dir(only) { return Ok(()); }
        let tmp = to.with_file_name(format!("{}.unpack-{}", name_of(to), library::new_id()));
        fs::rename(only, &tmp)?;
        fs::remove_dir(to)?;
        fs::rename(&tmp, to)?;
    }
}

/// Copy a picture the manager kept for a mod into its folder as `preview.<ext>`, unless the mod has a preview.
fn add_preview(pic: &Path, dir: &Path) {
    let has = fs::read_dir(dir).into_iter().flatten().flatten()
        .any(|e| name_of(&e.path()).to_ascii_lowercase().starts_with("preview"));
    if has || !pic.is_file() { return; }
    let ext = pic.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).filter(|x| ["png", "jpg", "jpeg", "webp", "gif"].contains(&x.as_str())).unwrap_or_else(|| "png".into());
    let _ = fs::copy(pic, dir.join(format!("preview.{ext}")));
}

/// Remove a link itself, never what it points to.
fn remove_link(p: &Path) -> std::io::Result<()> { fs::remove_dir(p).or_else(|_| fs::remove_file(p)) }

/// A directory link: a symlink when Windows allows it, else a junction (what the other managers make).
pub(crate) fn make_link(target: &Path, link: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if std::os::windows::fs::symlink_dir(target, link).is_ok() { return true; }
        // cmd parses the line itself: each path goes in double quotes (no Windows name holds one), so & ^ | < > in a
        // mod's folder name stay text. %VAR% still expands inside quotes, so such a path gets no link at all.
        let (link, target) = (link.display().to_string(), target.display().to_string());
        if link.contains(['%', '"']) || target.contains(['%', '"']) { return false; }
        std::process::Command::new("cmd").raw_arg(format!("/C mklink /J \"{link}\" \"{target}\"")).creation_flags(0x0800_0000)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
    }
    #[cfg(not(windows))]
    { std::os::unix::fs::symlink(target, link).is_ok() }
}

/// The library's mods, matched by the references presets and readers use.
struct Resolver<'a> {
    root: String,
    by_rel: HashMap<String, String>,
    by_leaf: HashMap<String, String>,
    /// (path from Mods as it is, id), in the list's order.
    rels: Vec<(String, String)>,
    /// (path key, id): every mod's folder, where its link points, and where a placed folder came from.
    by_path: Vec<(String, String)>,
    ids: &'a HashMap<String, PathBuf>,
    /// The manager's own folder of mods.
    library: Option<&'a Path>,
    /// The names of the game's characters, by `norm_rel`.
    characters: HashSet<String>,
}

impl<'a> Resolver<'a> {
    fn new(mods: &Path, list: &[ModEntry], placed: &[Placed], src: &'a Source, characters: &[String]) -> Self {
        let mut r = Resolver {
            root: canon_key(mods), by_rel: HashMap::new(), by_leaf: HashMap::new(), rels: Vec::new(), by_path: Vec::new(),
            ids: &src.ids, library: src.library.as_deref(), characters: characters.iter().map(|c| norm_rel(c)).collect(),
        };
        for e in list {
            r.by_rel.entry(norm_rel(&e.rel_path)).or_insert_with(|| e.id.clone());
            r.by_leaf.entry(norm_rel(&e.folder)).or_insert_with(|| e.id.clone());
            r.rels.push((e.rel_path.clone(), e.id.clone()));
            let p = Path::new(&e.path);
            r.by_path.push((pkey(p), e.id.clone()));
            if is_link(p) { r.by_path.push((canon_key(p), e.id.clone())); }
        }
        for pl in placed.iter().filter(|p| !p.id.is_empty()) {
            for (i, id) in std::iter::once(&pl.id).chain(&pl.others).enumerate() {
                let inside = pl.names.get(i).cloned().unwrap_or_default();
                r.by_path.push((pkey(&Path::new(&pl.from).join(inside)), id.clone()));
            }
        }
        r
    }

    fn path(&self, p: &Path) -> Option<String> {
        for k in [pkey(p), canon_key(p)] {
            if let Some((_, id)) = self.by_path.iter().find(|(x, _)| *x == k) { return Some(id.clone()); }
            if let Some(rel) = k.strip_prefix(&self.root).and_then(|r| r.strip_prefix('\\')) {
                if let Some(id) = self.by_rel.get(&norm_rel(rel)) { return Some(id.clone()); }
            }
            // a wrapper folder whose mod is the folder inside it: with several, one that isn't turned off in there
            if let Some((_, id)) = self.by_path.iter().filter(|(x, _)| under(x, &k)).min_by_key(|(x, _)| off_rel(&x[k.len()..])) { return Some(id.clone()); }
        }
        None
    }


    /// Every mod in the folder `refs` name, one that isn't turned off in there first, with the rest of its path below
    /// that folder: a mod of the manager's whose variants are folders of their own is several here.
    fn find_all(&self, refs: &[Ref]) -> Vec<(String, String)> {
        refs.iter().find_map(|r| match r {
            Ref::Path(p) => self.inside(p),
            Ref::Id(i) => self.inside(self.ids.get(&i.to_lowercase())?),
            Ref::Rel(rel) => self.at(rel),
            // the manager's own folder of that name first: Mods can hold another
            Ref::Name(name) => {
                let want = norm_rel(name);
                let own = self.library.filter(|_| is_folder_name(name)).and_then(|l| self.inside(&l.join(name)));
                own.or_else(|| exactly(self.by_leaf.get(&want)))
                    .or_else(|| self.around(|parts, top| (top..parts.len() - 1).find(|i| norm_rel(parts[*i]) == want).map(|i| i + 1)))
            }
        }).unwrap_or_default()
    }

    /// The mod at a path from Mods, or the ones in the folder there.
    fn at(&self, rel: &str) -> Option<Vec<(String, String)>> {
        let want = norm_rel(rel);
        let n = want.split('/').count();
        exactly(self.by_rel.get(&want)).or_else(|| self.around(|parts, top| (n > top && parts.len() > n && norm_rel(&parts[..n].join("/")) == want).then_some(n)))
    }

    /// The mods in a folder of Mods or of the manager's. Never all of Mods, for a manager that unpacked a mod right
    /// into it.
    fn inside(&self, p: &Path) -> Option<Vec<(String, String)>> {
        let Some(first) = self.path(p) else {
            // a folder that was turned on or off since has another name now
            return [pkey(p), canon_key(p)].iter().find_map(|k| self.at(k.strip_prefix(&self.root)?.strip_prefix('\\')?));
        };
        let mut all = vec![(first, String::new())];
        if canon_key(p) == self.root { return Some(all); }
        let dir = pkey(p);
        for (k, id) in self.by_path.iter().filter(|(k, _)| under(k, &dir)) {
            let below = k[dir.len()..].to_string();
            match all.iter_mut().find(|(x, _)| x == id) { Some(known) => if known.1.is_empty() { known.1 = below }, None => all.push((id.clone(), below)) }
        }
        Some(all)
    }

    /// The mods in a folder of Mods that is none itself: `depth` says how many parts of a mod's path lead to it, more
    /// than the number it gets (a folder at the top named like a character holds that character's mods). The highest
    /// up, when several folders fit.
    fn around(&self, depth: impl Fn(&[&str], usize) -> Option<usize>) -> Option<Vec<(String, String)>> {
        let fits: Vec<(usize, String, String, &String)> = self.rels.iter().filter_map(|(rel, id)| {
            let parts: Vec<&str> = rel.split(['/', '\\']).collect();
            let n = depth(&parts, usize::from(self.characters.contains(&norm_rel(parts[0]))))?;
            Some((n, norm_rel(&parts[..n].join("/")), parts[n..].join("/"), id))
        }).collect();
        let (_, folder, ..) = fits.iter().min_by_key(|f| f.0)?;
        let mut all: Vec<(String, String)> = fits.iter().filter(|f| f.1 == *folder).map(|(_, _, below, id)| (id.to_string(), below.clone())).collect();
        all.sort_by_key(|(_, below)| off_rel(below));
        Some(all)
    }
}

fn exactly(id: Option<&String>) -> Option<Vec<(String, String)>> { id.map(|id| vec![(id.clone(), String::new())]) }

/// The mods a preset has on, of the ones in a folder it names (`Resolver::find_all`). It only says the folder was on,
/// so what the player turned off in there stays off: a variant in a DISABLED folder, or one whose inis are turned off
/// (or in Hestia's box). Every variant off by its inis is the mod turned off that way since.
fn on_in_preset(found: Vec<(String, String)>, list: &[ModEntry]) -> Vec<String> {
    let on: Vec<String> = found.into_iter().filter(|(_, below)| !off_rel(below)).map(|(id, _)| id).collect();
    if on.len() < 2 { return on; }
    let by_ini = |id: &String| list.iter().any(|e| &e.id == id && library::only_off_inis(Path::new(&e.path)));
    let live: Vec<String> = on.iter().filter(|id| !by_ini(id)).cloned().collect();
    if live.is_empty() { on } else { live }
}

/// The mod an option value is for, among the ones in a folder it was kept with, and the value as that mod has it:
/// "day/mod.ini" is the variant Day's "mod.ini". None for a value of no variant.
fn variant_value(found: &[(String, String)], v: &VarValue) -> Option<(String, VarValue)> {
    let parts: Vec<&str> = v.ini.split('/').collect();
    found.iter().find_map(|(id, below)| {
        let folder = norm_rel(below);
        let n = folder.split('/').count();
        (!folder.is_empty() && parts.len() > n && norm_rel(&parts[..n].join("/")) == folder).then(|| (id.clone(), VarValue { ini: parts[n..].join("/"), ..v.clone() }))
    })
}

/// Option values a manager kept with a folder, by the mod in there each is for: its variant's, or else `main`'s.
fn values_by_mod(found: &[(String, String)], main: Option<&String>, vals: &[VarValue]) -> Vec<(String, Vec<VarValue>)> {
    let mut out: Vec<(String, Vec<VarValue>)> = Vec::new();
    for v in vals {
        let Some((id, v)) = variant_value(found, v).or_else(|| Some((main?.clone(), v.clone()))) else { continue };
        match out.iter_mut().find(|(x, _)| *x == id) { Some((_, l)) => l.push(v), None => out.push((id, vec![v])) }
    }
    out
}

fn run(db: &Shared, env: &Env, src: Source, mode: Mode) -> Result<MigrateResult> {
    let game = env.game.as_str();
    let m = library::matcher(&*lock(db)?, game)?;
    let mut out = MigrateResult { manager: src.name.clone(), ..Default::default() };
    out.undo.game = game.into();
    out.undo.manager = src.id.clone();
    // "Another mod manager" (a link to an unknown one) reads as "the other manager" in notes
    if src.id != "linked" { out.undo.manager_name = src.name.clone(); }
    let mut placed: Vec<Placed> = Vec::new();
    // folders that got a number since one of that name was there, and the name they had
    let mut numbered: HashMap<String, String> = HashMap::new();
    // a mod that shows in Mods already stays as it is (a move takes the linked ones along): only the others are counted
    let (todo, stay): (Vec<&Outside>, Vec<&Outside>) = src.outside.iter().partition(|o| o.shown.is_none() || (mode == Mode::Move && o.link.is_some()));
    let linked = stay.iter().filter(|o| o.link.is_some()).count() as u32;
    let (linked_left, copies_left) = match mode { Mode::Copy => (linked, 0), Mode::Move => (0, stay.len() as u32) };

    // folders the mods load files from and that hold no mod ("../Shared/Body.dds"), found before a move takes the mods
    let shared = crate::install::shared_beside(&todo.iter().map(|o| o.dir.clone()).collect::<Vec<_>>());

    // someone who switched managers has the older one's library full of mods that are here: those don't come in twice
    let known = if todo.iter().any(|o| o.shown.is_none()) { library::list(&*lock(db)?, game)? } else { Vec::new() };
    // (only what was here before counts: two of the manager's own that are alike are two here too)
    let mut dirs: Vec<PathBuf> = known.iter().map(|e| PathBuf::from(&e.path)).filter(|p| p.is_dir()).collect();
    // one whose variants are mods of their own here is one folder in a manager's library: the folder around them
    let mut around: HashMap<PathBuf, u32> = HashMap::new();
    for up in dirs.iter().filter_map(|p| p.parent()).filter(|u| pkey(u) != pkey(&env.mods)) { *around.entry(up.to_path_buf()).or_default() += 1; }
    dirs.extend(around.into_iter().filter(|(p, n)| *n > 1 && m.exact(library::display_folder(&name_of(p))).is_none()).map(|(p, _)| p));
    let here = crate::progress::aside(0.0, 0.0, || same::Here::new(&dirs));
    let mut twins: Vec<(PathBuf, PathBuf)> = Vec::new();
    // their pictures, when the manager keeps those outside the mod's folder
    let pictures: HashMap<&Path, &Path> = todo.iter().filter_map(|o| Some((o.dir.as_path(), o.preview.as_deref()?))).collect();
    // what is on in Mods now: a mod from a manager's own 3DMigoto that changes the same parts would clash with it
    let own_loader = (src.folder() || matches!(src.id.as_str(), "d3dxsm" | "acgcag")) && todo.iter().any(|o| o.on && o.shown.is_none());
    // a part -> the mod that changes it now
    let active: HashMap<String, String> = if own_loader {
        let on: Vec<&Path> = known.iter().filter(|e| e.enabled).map(|e| Path::new(&e.path)).collect();
        crate::ini::quick_facts_all(&on).into_iter().zip(known.iter().filter(|e| e.enabled)).flat_map(|(f, e)| f.active.into_iter().map(|h| (h.to_lowercase(), e.name.clone())).collect::<Vec<_>>()).collect()
    } else { HashMap::new() };
    let mut clashed: Vec<(String, String)> = Vec::new();

    // copying or moving the mods fills most of the bar, the rescan and the presets the rest
    let most = if todo.is_empty() { 0.0 } else { 0.7 };
    // a link to a folder of several mods goes once, then each of them moves to where it showed
    let mut gone: HashMap<&Path, bool> = HashMap::new();
    crate::progress::part(0.0, most, || for o in crate::progress::each(&todo) {
        match (&o.shown, &o.link) {
            (Some(_), None) => {}
            (Some(to), Some(link)) => {
                let removed = *gone.entry(link).or_insert_with(|| match remove_link(link) {
                    Ok(()) => true,
                    Err(e) => { out.notes.push(format!("Couldn't remove {}'s link {}: {}", src.name, name_of(link), crate::error::io_text(&e))); false }
                });
                if !removed { continue; }
                let above = to.parent().map_or(Ok(()), fs::create_dir_all).map_err(Error::from);
                match above.and_then(|_| crate::pack::move_dir(&o.dir, to)) {
                    Ok(()) => placed.push(Placed { at: to.to_string_lossy().into(), from: o.dir.to_string_lossy().into(), moved: true, link: Some(to.to_string_lossy().into()), ..Default::default() }),
                    Err(e) => {
                        let _ = make_link(&o.dir, to);
                        out.notes.push(format!("Couldn't move {}: {e}", name_of(&o.dir)));
                    }
                }
            }
            (None, _) => {
                if let Some(twin) = Some(&o.dir).filter(|d| d.is_dir()).and_then(|d| here.twin(d)) { twins.push((o.dir.clone(), twin.to_path_buf())); continue; }
                let on = o.on && (active.is_empty() || {
                    let rival = if o.dir.is_dir() { crate::ini::quick_facts(&o.dir).active.iter().find_map(|h| active.get(&h.to_lowercase())) } else { None };
                    if let Some(r) = rival { clashed.push((name_of(&o.dir), r.clone())); }
                    rival.is_none()
                });
                let parts: Vec<&str> = o.rel.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
                let Some((leaf, groups)) = parts.split_last() else { continue };
                let mut parent = env.mods.clone();
                for g in groups { parent.push(library::display_folder(g)); }
                let leaf = library::display_folder(leaf);
                let leaf = if leaf.is_empty() { name_of(&o.dir) } else { leaf.to_string() };
                if let Err(e) = fs::create_dir_all(&parent) { out.notes.push(format!("Couldn't make {}: {}", parent.display(), crate::error::io_text(&e))); continue; }
                let free = free_leaf(&parent, &leaf);
                let to = parent.join(if on { free.clone() } else { format!("{DISABLED_PREFIX}{free}") });
                if free != leaf { numbered.insert(to.to_string_lossy().into(), leaf.clone()); }
                // a program for the game (paks/code.rs) that lies by itself is copied into a folder of its own
                let program = crate::paks::code::is_program(&o.dir);
                // a packed mod is unpacked, never moved: the manager's archive stays where it is
                let packed = o.dir.is_file() && !program;
                // .pak files lying in a folder by themselves, not in one of their own
                let loose = !packed && !program && !o.dir.is_dir();
                // bringing a code mod into shape moves files around in it: the manager's own folder stays as it is
                let mode = if mode == Mode::Move && o.dir.is_dir() && games::def(&env.game).is_some_and(|g| g.paks()) && crate::paks::code::may_be(&o.dir) { Mode::Copy } else { mode };
                let done = match mode {
                    _ if program => crate::paks::code::copy_program(&o.dir, &to).inspect_err(|_| { let _ = fs::remove_dir_all(&to); }),
                    _ if loose => crate::paks::copy_set(&o.dir, &to).inspect_err(|_| { let _ = fs::remove_dir_all(&to); }),
                    _ if packed => unpack(&o.dir, &to).inspect_err(|_| { let _ = fs::remove_dir_all(&to); }),
                    Mode::Copy => copy_tree(&o.dir, &to).inspect_err(|_| { let _ = fs::remove_dir_all(&to); }),
                    Mode::Move => crate::pack::move_dir(&o.dir, &to),
                };
                match done {
                    // packed, so only now it shows that the mod is here
                    Ok(()) if (packed || program) && here.twin(&to).is_some() => {
                        if let Some(twin) = here.twin(&to) { twins.push((o.dir.clone(), twin.to_path_buf())); }
                        let _ = fs::remove_dir_all(&to);
                        if parent != env.mods { let _ = fs::remove_dir(&parent); }
                    }
                    Ok(()) => {
                        // sets another manager had turned off carry that in their names
                        let mut lay = Vec::new();
                        if games::def(&env.game).is_some_and(|g| g.paks()) {
                            let moved = mode == Mode::Move && !packed && !loose && !program;
                            let came: Vec<PathBuf> = if moved { walkdir::WalkDir::new(&to).into_iter().flatten().filter(|e| e.file_type().is_file()).filter_map(|e| Some(e.path().strip_prefix(&to).ok()?.to_path_buf())).collect() } else { Vec::new() };
                            crate::paks::tidy(&to);
                            if (loose || mode == Mode::Copy) && (o.on || loose && env.game == "sp") { lay = crate::paks::adopt_from(&env.library, &env.game, &o.dir); }
                            if program { if o.on { lay = crate::paks::code::lay_of(&o.dir); } } else { crate::paks::code::keep_shape(&to, &leaf); }
                            lay.extend(came.iter().filter(|f| !to.join(f).exists()).map(|f| o.dir.join(f).to_string_lossy().into_owned()));
                        }
                        if let Some(pic) = &o.preview { add_preview(pic, &to); }
                        // one mod of the manager's with its variants in folders of their own is one here too, like an
                        // install of it: the scan reads gachamod's file, empty so far, as that of a new mod
                        if library::holds_parts(&env.mods, &to, &m) { let _ = fs::write(to.join(crate::model::SIDECAR_FILE), b""); }
                        placed.push(Placed { at: to.to_string_lossy().into(), from: o.dir.to_string_lossy().into(), moved: mode == Mode::Move && !packed && !loose && !program, lay, ..Default::default() });
                    }
                    Err(e) => out.notes.push(format!("Couldn't {} {}: {e}", if packed { "unpack" } else if mode == Mode::Move { "move" } else { "copy" }, leaf)),
                }
            }
        }
    });

    // they come along beside the mods. Always copies: what the manager keeps may need them too
    crate::progress::aside(most, most, || for s in &shared {
        let Some(group) = placed.iter().find(|p| Path::new(&p.from).parent() == s.parent()).and_then(|p| Path::new(&p.at).parent()) else { continue };
        let to = group.join(name_of(s));
        // next to a single mod (the others couldn't be copied) the scan would take the whole group for that mod
        let alone = group != env.mods && real_subdirs(group).iter().filter(|d| !files_with_ext(d, "ini").is_empty()).count() == 1;
        if alone || to.exists() { continue; }
        match copy_tree(s, &to) {
            Ok(()) => out.undo.shared.push((to.to_string_lossy().into(), s.to_string_lossy().into())),
            Err(e) => { let _ = fs::remove_dir_all(&to); out.notes.push(format!("Couldn't copy {}: {e}", name_of(s))); }
        }
    });

    // the rescan adopts the new folders with what other managers left in them (managers.rs)
    match crate::progress::aside(most, 0.85, || library::scan(db, game)) {
        Ok(_) | Err(Error::Todo(_)) => {}
        Err(e) => {
            crate::logs::warn(format!("rescan after importing mods failed: {e}"));
            out.notes.push("The mods are in place, but the list didn't refresh. Press Rescan in Mods".into());
        }
    }
    let d = lock(db)?;
    let list = library::list(&d, game)?;
    for p in &mut placed {
        let at = pkey(Path::new(&p.at));
        let here: Vec<&ModEntry> = list.iter().filter(|e| under(&pkey(Path::new(&e.path)), &at)).collect();
        let Some((first, rest)) = here.split_first() else { continue };
        p.id = first.id.clone();
        p.others = rest.iter().map(|e| e.id.clone()).collect();
        if !rest.is_empty() { p.names = here.iter().map(|e| Path::new(&e.path).strip_prefix(&p.at).map(Path::to_path_buf).unwrap_or_default()).collect(); }
        if games::def(game).is_some_and(|g| g.paks()) { crate::paks::code::brought(&d, &here.iter().map(|e| (*e).clone()).collect::<Vec<_>>())?; }
        out.added.extend(here.iter().map(|e| e.id.clone()));
    }
    let mut r = Resolver::new(&env.mods, &list, &placed, &src, &library::character_names(&d, game)?);
    // a copy that stayed out is the mod that is here, to presets and details, by its folder and by its place in the manager's
    let rels: HashMap<&Path, &str> = todo.iter().map(|o| (o.dir.as_path(), o.rel.as_str())).collect();
    let twins: Vec<(PathBuf, &ModEntry)> = twins.into_iter().filter_map(|(from, at)| {
        let k = pkey(&at);
        let all: Vec<(String, &ModEntry)> = list.iter().map(|e| (pkey(Path::new(&e.path)), e)).filter(|(p, _)| under(p, &k)).collect();
        for (p, e) in &all {
            r.by_path.push((format!("{}{}", pkey(&from), &p[k.len()..]), e.id.clone()));
            if let Some(rel) = rels.get(from.as_path()) { r.by_rel.entry(norm_rel(&format!("{rel}{}", &p[k.len()..]))).or_insert_with(|| e.id.clone()); }
        }
        // its variants, when it is several here: the first stands for it
        Some((from, all.iter().find(|(p, _)| *p == k).or(all.first())?.1))
    }).collect();
    out.undo.same = twins.iter().map(|(_, e)| e.id.clone()).collect();
    // outside mods already showing in Mods (a link or the manager's copy) answer to their own folder too
    for o in &src.outside {
        let Some(shown) = &o.shown else { continue };
        let k = pkey(shown);
        for (at, e) in list.iter().map(|e| (pkey(Path::new(&e.path)), e)).filter(|(at, _)| under(at, &k)) { r.by_path.push((format!("{}{}", pkey(&o.dir), &at[k.len()..]), e.id.clone())); }
    }

    // what the manager's copy of a mod that is here knows, where the one here knows nothing
    for (from, e) in &twins {
        let dir = Path::new(&e.path);
        let Some(before) = library::read_sidecar(dir) else { continue };
        let f = crate::managers::read(from);
        let mut sc = before.clone();
        if let Some(f) = &f {
            crate::managers::merge(&mut sc, f, &m, library::display_folder(&e.folder), false);
            sc.preview = before.preview.clone();
            if sc.tags.is_empty() { sc.tags = f.tags.clone(); }
            if sc.notes.is_none() { sc.notes = f.notes.clone(); }
        }
        if sc != before {
            match library::write_sidecar(dir, &sc) {
                Ok(()) => out.undo.sidecars.push(SidecarBack { rel: e.rel_path.clone(), sidecar: before }),
                Err(err) => out.notes.push(format!("Couldn't update {}: {err}", e.name)),
            }
        }
        let picture = pictures.get(from.as_path()).map(|p| p.to_path_buf()).or_else(|| f.as_ref()?.preview.as_ref().filter(|p| !p.starts_with("http")).map(|p| from.join(p))).or_else(|| ["png", "jpg", "jpeg", "webp", "gif"].iter().map(|x| from.join(format!("preview.{x}"))).find(|p| p.is_file()));
        if let (None, Some(p)) = (&e.preview, picture) {
            let to = dir.join(format!("preview.{}", p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into())));
            if !to.exists() && fs::copy(&p, &to).is_ok() { out.undo.pictures.push(to.to_string_lossy().into()); }
        }
    }

    // two versions of a mod under one name: the one that came in says whose it is
    let (mut renamed, mut relabelled) = (0u32, false);
    for p in &placed {
        let Some(e) = list.iter().find(|e| e.id == p.id) else { continue };
        let plain = |n: &str| n.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        // named after its folder, which had to get a number: the name without it
        let plain_name = numbered.get(&p.at).filter(|_| e.name == library::display_folder(&e.folder));
        let name = plain_name.unwrap_or(&e.name);
        let clash = |x: &&ModEntry| plain(&x.name) == plain(name) && x.character == e.character && !out.added.contains(&x.id);
        // (one that showed in Mods as a link was here under its name)
        if p.link.is_some() { continue; }
        let another = list.iter().any(|x| clash(&x));
        if !another && plain_name.is_none() { continue; }
        let Some(before) = library::read_sidecar(Path::new(&e.path)) else { continue };
        let sc = Sidecar { name: if another { format!("{name} ({})", src.name).chars().take(200).collect() } else { name.clone() }, ..before.clone() };
        if library::write_sidecar(Path::new(&e.path), &sc).is_ok() {
            renamed += u32::from(another);
            relabelled = true;
            if p.moved { out.undo.sidecars.push(SidecarBack { rel: e.rel_path.clone(), sidecar: Sidecar { name: name.clone(), ..before } }); }
        }
    }

    // details the manager kept in its own files
    let details = details_for(&r, &src);
    // (one that showed in Mods as a link was here with the player's own words for it)
    let new: HashSet<&String> = placed.iter().filter(|p| p.link.is_none()).flat_map(|p| std::iter::once(&p.id).chain(&p.others)).collect();
    crate::progress::aside(0.85, 0.88, || for (id, meta, first) in crate::progress::each(&details) {
        let Some(e) = list.iter().find(|e| e.id == *id) else { continue };
        let dir = Path::new(&e.path);
        let Some(before) = library::read_sidecar(dir) else { continue };
        let sc = filled(&before, e, meta, *first, new.contains(id), &m);
        if sc == before { continue; }
        match library::write_sidecar(dir, &sc) {
            Ok(()) => out.undo.sidecars.push(SidecarBack { rel: e.rel_path.clone(), sidecar: before }),
            Err(err) => out.notes.push(format!("Couldn't update {}: {err}", e.name)),
        }
    });

    // pictures the player gave mods that are in Mods, kept in the manager's own folder
    for (refs, pic) in &src.pictures {
        let Some(e) = r.find_all(refs).first().and_then(|(id, _)| list.iter().find(|e| &e.id == id && e.preview.is_none())) else { continue };
        let Some(ext) = library::preview_ext(&name_of(pic)) else { continue };
        let to = Path::new(&e.path).join(format!("preview.{ext}"));
        if fs::metadata(pic).is_ok_and(|m| m.is_file() && m.len() <= 32 << 20) && !to.exists() && fs::copy(pic, &to).is_ok() { out.undo.pictures.push(to.to_string_lossy().into()); }
    }

    // option values the manager kept for mods that are off (JASM), and a loader for the ones that came in from it
    for (refs, vals) in &src.values {
        let found = r.find_all(refs);
        for (id, vals) in values_by_mod(&found, found.first().map(|f| &f.0), vals) {
            let Some(e) = list.iter().find(|e| e.id == id) else { continue };
            if (e.loaded() && !new.contains(&e.id)) || !library::saved_vars(&d, game, &e.id).unwrap_or_default().is_empty() { continue; }
            match library::stash_vars(&d, game, &e.id, &vals) {
                Ok(()) => out.undo.valued.push(e.id.clone()),
                Err(err) => out.notes.push(format!("Couldn't keep {}'s options: {err}", e.name)),
            }
        }
    }

    // mods the manager had off without renaming them
    let off: Vec<String> = src.off.iter().flat_map(|refs| r.find_all(refs)).map(|(id, _)| id).filter(|id| list.iter().any(|e| &e.id == id && e.enabled)).collect();
    if !off.is_empty() {
        match crate::progress::aside(0.88, 0.91, || library::set_enabled(&d, game, &off, false)) {
            Ok(c) => {
                out.undo.turned_off = c.states.was.mods;
                out.notes.extend(c.notes);
            }
            Err(e) => out.notes.push(format!("Couldn't turn off the mods {} had off: {e}", src.name)),
        }
    }

    // presets become profiles. A mod that isn't here but has a GameBanana page gets an id now: its profiles list it,
    // and the download (if the player wants it) installs under that id, so it lands in them.
    let mut taken: HashSet<String> = profiles::list(&d, game)?.into_iter().map(|p| p.name.to_lowercase()).collect();
    let mut waiting: HashMap<u64, String> = HashMap::new();
    let mut made: Vec<(String, i64)> = Vec::new();
    crate::progress::aside(0.91, 0.95, || for p in crate::progress::each(&src.presets) {
        let mut on: Vec<String> = Vec::new();
        let mut vals: Vec<(String, Vec<VarValue>)> = Vec::new();
        let mut missing = 0;
        for en in &p.entries {
            let found = r.find_all(&en.refs);
            let ids = match (found.is_empty(), en.gb) {
                (false, _) => on_in_preset(found.clone(), &list),
                (true, Some(gb)) => vec![match waiting.get(&gb) {
                    Some(id) => id.clone(),
                    None => {
                        let id = library::new_id();
                        out.downloads.push(download_for(game, gb, &id, en.rel.as_deref()));
                        waiting.insert(gb, id.clone());
                        id
                    }
                }],
                (true, None) => { missing += 1; continue; }
            };
            for (id, vs) in values_by_mod(&found, ids.first(), &en.values) {
                match vals.iter_mut().find(|(x, _)| *x == id) { Some((_, l)) => l.extend(vs), None => vals.push((id, vs)) }
            }
            for id in ids { if !on.contains(&id) { on.push(id); } }
        }
        if missing == p.entries.len() && missing > 0 { out.notes.push(format!("Skipped the preset {}: none of the preset's mods are here", p.name)); continue; }
        let name = if taken.contains(&p.name.trim().to_lowercase()) { format!("{} ({})", p.name.trim(), src.name) } else { p.name.trim().to_string() };
        // the name it got (" (2)" when two presets share one), for the message and the next clash check
        let name = match make_profile(&d, game, &name, &on, &vals) {
            Ok((id, got)) => { out.undo.profiles.push(id); out.profiles.push(got.clone()); taken.insert(got.to_lowercase()); made.push((preset_key(&p.name), id)); dress(&d, game, id, p, &got, &mut out.notes); got }
            Err(e) => { out.notes.push(format!("Couldn't make the profile {name}: {e}")); continue; }
        };
        if missing > 0 { out.notes.push(format!("{name}: {missing} {} not found", if missing == 1 { "mod was" } else { "mods were" })); }
    });
    let copies: Vec<(String, String)> = placed.iter().filter(|p| !p.moved && !p.id.is_empty()).map(|p| (canon_key(Path::new(&p.from)), p.id.clone()))
        .chain(twins.iter().map(|(from, e)| (canon_key(from), e.id.clone()))).collect();
    let twins = twins.len() as u32;
    note_done(&d, game, &src.id, &made, &copies);
    drop(d);
    if !out.undo.sidecars.is_empty() || !out.undo.pictures.is_empty() || relabelled { let _ = crate::progress::aside(0.95, 1.0, || library::scan(db, game)); }

    if linked_left > 0 { out.notes.push(format!("{linked_left} {} still {} from {}'s folder, so it keeps working", plural(linked_left), if linked_left == 1 { "loads" } else { "load" }, src.name)); }
    if copies_left > 0 { out.notes.push(format!("{copies_left} {} {} a copy in {}'s folder too", plural(copies_left), if copies_left == 1 { "has" } else { "have" }, src.name)); }
    match twins {
        0 => {}
        1 => out.notes.push(format!("1 mod from {} was here already, so it didn't come in twice", src.name)),
        n => out.notes.push(format!("{n} mods from {} were here already, so they didn't come in twice", src.name)),
    }
    match renamed {
        0 => {}
        1 => out.notes.push(format!("1 mod from {0} is another version of one you have, so {0} is in the name", src.name)),
        n => out.notes.push(format!("{n} mods from {0} are other versions of ones you have, so {0} is in their names", src.name)),
    }
    match clashed.as_slice() {
        [] => {}
        [(one, rival)] => out.notes.push(format!("\"{one}\" came in off, since \"{rival}\" is on and changes the same parts")),
        all => {
            let shown: Vec<String> = all.iter().take(4).map(|(one, rival)| format!("{one} ({rival})")).collect();
            out.notes.push(format!("{} mods came in off. Mods that are on change the same parts, here in brackets: {}{}", all.len(), shown.join(", "), if all.len() > 4 { "…" } else { "" }));
        }
    }
    let n = out.added.len() as u32;
    let told = out.undo.sidecars.iter().map(|b| b.sidecar.id.as_str()).collect::<HashSet<_>>().len() as u32;
    let head = match (n, out.profiles.len()) {
        (0, 0) if told > 0 => format!("Brought in details for {told} {} from {}", plural(told), src.name),
        (0, 0) => format!("Nothing new to bring in from {}", src.name),
        (n, 0) => format!("Brought in {n} {} from {}", plural(n), src.name),
        (0, p) => format!("Made {p} {} from {}'s presets", if p == 1 { "profile" } else { "profiles" }, src.name),
        (n, p) => format!("Brought in {n} {} and {p} {} from {}", plural(n), if p == 1 { "profile" } else { "profiles" }, src.name),
    };
    out.notes.insert(0, head);
    out.undo.placed = placed;
    if n > 0 { crate::devtools::mark_changed(game); }
    Ok(out)
}

fn plural(n: u32) -> &'static str { if n == 1 { "mod" } else { "mods" } }

/// What the player wrote about a preset, and the keys that switch to it, for the profile made from it.
fn dress(db: &Db, game: &str, id: i64, p: &Preset, name: &str, notes: &mut Vec<String>) {
    if let Some(about) = &p.about {
        if let Err(e) = db.conn.execute("UPDATE profiles SET description = ?1 WHERE id = ?2", params![about, id]) { crate::logs::warn(format!("a preset's description didn't come along: {e}")); }
    }
    let Some(keys) = &p.hotkey else { return };
    if let Some(other) = profiles::list(db, game).ok().and_then(|l| l.into_iter().find(|o| o.id != id && o.hotkey.as_deref() == Some(keys))) {
        notes.push(format!("{name} has no hotkey: {keys} already switches to {}", other.name));
    } else if let Err(e) = crate::hotkeys::set_for_profile(db, id, Some(keys)) { notes.push(format!("Couldn't give {name} the hotkey {keys}: {e}")); }
}

/// A profile with exactly these mods on (and these option values), not active.
/// Returns its id and the name it got.
fn make_profile(db: &Db, game: &str, name: &str, on: &[String], vals: &[(String, Vec<VarValue>)]) -> Result<(i64, String)> {
    let p = profiles::create(db, game, name, None)?;
    let tx = db.conn.unchecked_transaction()?;
    tx.execute("UPDATE profile_mods SET enabled = 0 WHERE profile_id = ?1", [p.id])?;
    for id in on {
        tx.execute("INSERT INTO profile_mods (profile_id, mod_id, enabled) VALUES (?1, ?2, 1) ON CONFLICT(profile_id, mod_id) DO UPDATE SET enabled = 1", params![p.id, id])?;
    }
    for (id, vs) in vals {
        tx.execute("DELETE FROM profile_vars WHERE profile_id = ?1 AND mod_id = ?2", params![p.id, id])?;
        for v in vs {
            tx.execute("INSERT OR REPLACE INTO profile_vars (profile_id, mod_id, ini, var, value) VALUES (?1, ?2, ?3, ?4, ?5)", params![p.id, id, v.ini, v.var, v.value])?;
        }
    }
    tx.commit()?;
    Ok((p.id, p.name))
}

/// Where a folder the import placed is now. Turning mods on or off renames their folders or the one above them, and a
/// mod whose variants are folders of their own is listed as those.
fn placed_now(d: &Db, game: &str, p: &Placed) -> PathBuf {
    let listed: Vec<PathBuf> = std::iter::once(&p.id).chain(&p.others).filter_map(|id| library::get(d, game, id).ok()).map(|e| e.path.into()).collect();
    let at = norm_rel(&p.at);
    if let Some(dir) = listed.iter().find_map(|m| m.ancestors().find(|a| norm_rel(&a.to_string_lossy()) == at)) { return dir.to_path_buf(); }
    // moved to another folder since: a single mod still goes back
    match listed.as_slice() { [one] if p.others.is_empty() => one.clone(), _ => PathBuf::from(&p.at) }
}

/// Remove the copy of a shared folder, unless a mod still beside it loads files from it: its files that are the same as
/// the manager's, then the folders left empty.
fn remove_shared(copy: &Path, from: &Path) {
    let beside: Vec<PathBuf> = copy.parent().map(real_subdirs).unwrap_or_default().into_iter().filter(|d| pkey(d) != pkey(copy)).collect();
    if crate::install::shared_beside(&beside).iter().any(|s| pkey(s) == pkey(copy)) { return; }
    for e in walkdir::WalkDir::new(copy).contents_first(true).into_iter().flatten() {
        let Ok(rel) = e.path().strip_prefix(copy) else { continue };
        if e.file_type().is_dir() { let _ = fs::remove_dir(e.path()); }
        else if e.file_type().is_file() && crate::backups::same_bytes(e.path(), &from.join(rel)) { let _ = fs::remove_file(e.path()); }
    }
}

/// Take an import back: profiles deleted, details and on/off states put back, copies to the app's trash, moved
/// folders back where they came from (with the other manager's links).
pub fn undo(db: &Shared, data_dir: &Path, u: &MigrateUndo) -> Result<Vec<String>> {
    let game = u.game.as_str();
    games::require_def(game)?;
    if launch::running(game) { return Err(Error::Conflict("Close the game first. Mods can't move while it has them open".into())); }
    let mut notes = Vec::new();
    // the mods that go: copies to the trash, moved ones back where they came from
    let copied = || u.placed.iter().filter(|p| !p.moved && !p.id.is_empty());
    let moved: Vec<&Placed> = u.placed.iter().filter(|p| p.moved).collect();
    let (trashed, all) = (copied().count(), copied().count() + moved.len());
    {
        let d = lock(db)?;
        forget_done(&d, u);
        settings::undo(&d, game, &u.settings, &mut notes);
        for id in &u.profiles { let _ = crate::progress::aside(0.0, 0.0, || profiles::delete(&d, *id)); }
        // the newest first: a mod two of the manager's files told about is written twice
        for b in u.sidecars.iter().rev() {
            if let Ok(e) = library::get(&d, game, &b.sidecar.id) {
                if let Err(err) = library::write_sidecar(Path::new(&e.path), &b.sidecar) { notes.push(format!("Couldn't put back {}'s details: {err}", e.name)); }
            }
        }
        // as they were: switched on the usual way, each would turn the character's other mods off
        if !u.turned_off.is_empty() {
            let was = crate::model::ModStates { mods: u.turned_off.clone(), live_all: None };
            match crate::progress::aside(0.0, 0.1, || library::put(&d, game, &was)) {
                Ok(c) => notes.extend(c.notes),
                Err(e) => notes.push(format!("Couldn't turn some mods back on: {e}")),
            }
        }
        for p in &u.pictures { let _ = fs::remove_file(p); }
        for id in &u.valued { if library::get(&d, game, id).is_ok_and(|e| !e.loaded()) { let _ = library::stash_vars(&d, game, id, &[]); } }
        let mut copies: Vec<String> = Vec::new();
        for p in copied() {
            // what lay in the game's folder before lies there again before its copy goes
            match crate::paks::give_back(game, &placed_now(&d, game, p), &p.lay) {
                Ok(()) => copies.extend(std::iter::once(&p.id).chain(&p.others).cloned()),
                Err(e) => notes.push(format!("Couldn't move {} back: {e}", name_of(Path::new(&p.from)))),
            }
        }
        crate::progress::part(0.1, 0.8, || {
            if !copies.is_empty() {
                let removed = crate::progress::share(0, trashed, all, || library::remove(&d, data_dir, game, &copies, "removed"));
                if let Err(e) = removed { notes.push(format!("Couldn't remove some copies: {e}")); }
                // the folder that held several, when nothing is left in it
                for p in copied().filter(|p| !p.others.is_empty()) { let _ = fs::remove_dir(&p.at); }
            }
            crate::progress::share(trashed, moved.len(), all, || for p in crate::progress::each(&moved) {
                let now = placed_now(&d, game, p);
                let from = PathBuf::from(&p.from);
                if !now.is_dir() { notes.push(format!("Left {} where it is: it moved since the import", name_of(&now))); continue; }
                if from.exists() {
                    let manager = if u.manager_name.is_empty() { "the other manager" } else { u.manager_name.as_str() };
                    notes.push(format!("Left {} where it is: {manager}'s folder already has a folder with the same name", name_of(&now)));
                    continue;
                }
                if let Some(parent) = from.parent() { let _ = fs::create_dir_all(parent); }
                // variants turned on or off since get their own names back
                for (id, name) in std::iter::once(&p.id).chain(&p.others).zip(&p.names) {
                    let Ok(e) = library::get(&d, game, id) else { continue };
                    let was = now.join(name);
                    if Path::new(&e.path) != was && !was.exists() { let _ = fs::rename(&e.path, &was); }
                }
                match crate::pack::move_dir(&now, &from) {
                    Ok(()) => { crate::paks::as_it_lay(&from, &p.lay); if p.link.is_some() && !make_link(&from, &now) { notes.push(format!("Moved {} back, but couldn't link it into Mods again", name_of(&from))); } }
                    Err(e) => notes.push(format!("Couldn't move {} back: {e}", name_of(&now))),
                }
            });
        });
        let mods = games::mods_dir(&d, game).unwrap_or_default();
        for (copy, from) in u.shared.iter().filter(|(c, _)| crate::install::strictly_inside(&mods, Path::new(c))) { remove_shared(Path::new(copy), Path::new(from)); }
    }
    crate::progress::aside(0.8, 1.0, || library::scan(db, game))?;
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    pub(super) fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gachamod-migrate-{tag}-{}", library::new_id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A mod of its own: the same files under another name are the same mod to an import (same.rs).
    pub(super) fn mod_at(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        let tag: String = dir.to_string_lossy().chars().filter(|c| c.is_alphanumeric()).collect();
        fs::write(dir.join("mod.ini"), format!("[TextureOverride{tag}]\nhash = 12345678\n")).unwrap();
    }

    #[test]
    fn links_to_folders_named_like_commands() {
        let root = temp("amp");
        let target = root.join("Ellen&echo");
        mod_at(&target);
        let link = root.join("link&echo");
        assert!(make_link(&target, &link));
        assert!(link.join("mod.ini").is_file());
        let _ = remove_link(&link);
        let _ = fs::remove_dir_all(&root);
    }

    pub(super) fn setup(game: &str, root: &Path) -> (Shared, Env) {
        let mods = root.join("XXMI").join("Mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(root.join("XXMI").join("d3dx.ini"), "[Loader]\n").unwrap();
        let db = Db::memory().unwrap();
        games::save_paths(&db, game, &games::GamePaths { mods_dir: Some(mods.to_string_lossy().into()), ..Default::default() }).unwrap();
        let env = Env {
            game: game.into(), mods, roaming: Some(root.join("Roaming")), local: Some(root.join("Local")), home: Some(root.join("Home")),
            search: vec![root.join("Home").join("Desktop")], picked: None, library: Default::default(), known: Default::default(),
        };
        (Arc::new(Mutex::new(db)), env)
    }

    pub(super) fn json(p: &Path, v: Value) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }

    pub(super) fn find<'a>(all: &'a [Source], id: &str) -> &'a Source { all.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} not found")) }

    pub(super) fn profile_mods(db: &Shared, game: &str, name: &str) -> Vec<String> {
        let d = db.lock().unwrap();
        let p = profiles::list(&d, game).unwrap().into_iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no profile {name}"));
        let mut st = d.conn.prepare("SELECT m.rel_path FROM profile_mods pm JOIN mods m ON m.id = pm.mod_id WHERE pm.profile_id = ?1 AND pm.enabled = 1 ORDER BY m.rel_path").unwrap();
        st.query_map([p.id], |r| r.get::<_, String>(0)).unwrap().flatten().collect()
    }

    #[test]
    fn jasm_presets_and_values() {
        let root = temp("jasm");
        let (db, env) = setup("gi", &root);
        let a = env.mods.join("Character/Raiden/Kimono");
        let b = env.mods.join("Character/Hu Tao/DISABLED_Ghost");
        mod_at(&a);
        mod_at(&b);
        json(&a.join(".JASM_ModConfig.json"), serde_json::json!({"Id": "11111111-aaaa", "CustomName": "Kimono"}));
        json(&b.join(".JASM_ModConfig.json"), serde_json::json!({"Id": "22222222-bbbb", "Preferences": {"mod.ini\\swapvar": "2"}}));
        let app = root.join("Local/JASM/ApplicationData_Genshin");
        json(&app.join("LocalSettings.json"), serde_json::json!({"ModManagerOptions": serde_json::json!({"ModsFolderPath": env.mods}).to_string()}));
        json(&app.join("Presets/Battle.json"), serde_json::json!({"IsReadOnly": false, "Created": "2025-01-01T00:00:00", "Index": 0, "Mods": [
            {"ModId": "22222222-BBBB", "FullPath": b.join("gone"), "IsMissing": false, "Preferences": {"mod.ini\\swapvar": "1"}},
            {"ModId": "nope", "FullPath": a, "IsMissing": false}
        ]}));
        let all = read_all(&env);
        let s = find(&all, "jasm");
        assert_eq!((s.inside, s.presets.len(), s.values.len()), (2, 1, 1));
        assert!(s.notes.is_empty(), "{:?}", s.notes);

        let src = read_all(&env).into_iter().find(|s| s.id == "jasm").unwrap();
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(res.profiles, vec!["Battle"], "{:?}", res.notes);
        assert_eq!(profile_mods(&db, "gi", "Battle"), vec!["Character/Hu Tao/DISABLED_Ghost", "Character/Raiden/Kimono"]);
        let d = db.lock().unwrap();
        let ghost = library::list(&d, "gi").unwrap().into_iter().find(|e| e.rel_path.ends_with("Ghost")).unwrap();
        assert_eq!(library::saved_vars(&d, "gi", &ghost.id).unwrap()[0].value, "2");
        let pid = profiles::list(&d, "gi").unwrap().into_iter().find(|p| p.name == "Battle").unwrap().id;
        let v: String = d.conn.query_row("SELECT value FROM profile_vars WHERE profile_id = ?1 AND mod_id = ?2 AND var = 'swapvar'", params![pid, ghost.id], |r| r.get(0)).unwrap();
        assert_eq!(v, "1");
        drop(d);
        fs::remove_dir_all(&root).unwrap();
    }

    /// XX Mod Manager: one mod linked in, one only in its folder; a preset naming both; a clash with "Default".
    #[test]
    fn xxmm_copy_then_undo() {
        let root = temp("xxmm");
        let (db, env) = setup("zzz", &root);
        let lib = root.join("XXSource");
        mod_at(&lib.join("Ellen Maid"));
        mod_at(&lib.join("Jane Gym"));
        json(&lib.join("Ellen Maid/mod.json"), serde_json::json!({"id": "e1", "modName": "Ellen Maid", "character": "Ellen", "url": "https://gamebanana.com/mods/42"}));
        json(&lib.join("Jane Gym/mod.json"), serde_json::json!({"id": "j1", "modName": "Jane Gym"}));
        let linked = make_link(&lib.join("Ellen Maid"), &env.mods.join("Ellen Maid"));
        json(&root.join("Roaming/xx-mod-manager/config.json"), serde_json::json!({"modSourcePath": lib, "modTargetPath": env.mods, "presetPath": root.join("XXPresets")}));
        json(&root.join("XXPresets/Default.json"), serde_json::json!({"id": "p", "name": "Default", "modIds": ["e1", "j1"]}));
        {
            let d = db.lock().unwrap();
            profiles::list(&d, "zzz").unwrap();
        }
        let all = read_all(&env);
        let s = summary(find(&all, "xxmm"));
        assert_eq!(s.outside, if linked { 1 } else { 2 });
        assert_eq!(s.presets, 1);
        assert!(s.outside_bytes > 0);

        let src = read_all(&env).into_iter().find(|s| s.id == "xxmm").unwrap();
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert!(env.mods.join("DISABLED Jane Gym/mod.ini").is_file(), "{:?}", res.notes);
        assert!(lib.join("Jane Gym/mod.ini").is_file());
        assert_eq!(res.profiles, vec!["Default (XX Mod Manager)"]);
        let on = profile_mods(&db, "zzz", "Default (XX Mod Manager)");
        assert!(on.contains(&"DISABLED Jane Gym".to_string()), "{on:?}");
        if linked { assert!(on.contains(&"Ellen Maid".to_string()), "{on:?}"); }

        let data = root.join("data");
        undo(&db, &data, &res.undo).unwrap();
        assert!(!env.mods.join("DISABLED Jane Gym").exists());
        assert!(lib.join("Jane Gym/mod.ini").is_file());
        assert!(profiles::list(&db.lock().unwrap(), "zzz").unwrap().iter().all(|p| p.name != "Default (XX Mod Manager)"));
        fs::remove_dir_all(&root).unwrap();
    }

    /// JASM keeps each preset mod's page: one that is gone comes back as a download, a member of its profile.
    #[test]
    fn jasm_preset_mods_that_are_gone() {
        let root = temp("jasm-gone");
        let (db, env) = setup("zzz", &root);
        let here = env.mods.join("Character/Ellen/Bunny");
        mod_at(&here);
        let app = root.join("Local/JASM/ApplicationData_ZZZ");
        json(&app.join("LocalSettings.json"), serde_json::json!({"ModManagerOptions": serde_json::json!({"ModsFolderPath": env.mods, "UnloadedModsFolderPath": null}).to_string()}));
        let gone = env.mods.join("Character/Jane/DISABLED_Gym");
        json(&app.join("Presets/Team.json"), serde_json::json!({"IsReadOnly": false, "Created": "2025-01-01T00:00:00", "Index": 0, "Mods": [
            {"ModId": "a", "FullPath": here, "IsMissing": false, "CustomName": "Bunny", "SourceUrl": "https://gamebanana.com/mods/7", "Preferences": {}, "AddedAt": "2025-01-01T00:00:00"},
            {"ModId": "b", "FullPath": gone, "IsMissing": false, "CustomName": "Gym", "SourceUrl": "https://gamebanana.com/mods/42", "Preferences": {}, "AddedAt": "2025-01-01T00:00:00"}
        ]}));
        let src = read_all(&env).into_iter().find(|s| s.id == "jasm").unwrap();
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(res.profiles, vec!["Team"], "{:?}", res.notes);
        assert_eq!(res.downloads.len(), 1);
        let q = &res.downloads[0];
        assert_eq!((q.gb_mod_id, q.meta.category.as_deref(), q.meta.setups[0].rel_path.as_str()), (42, Some("Jane"), "Character/Jane/Gym"));
        assert_eq!(profile_mods(&db, "zzz", "Team"), vec!["Character/Ellen/Bunny"]);
        assert_eq!(rel_below("D:/Old/Mods/X", &pkey(&env.mods)).as_deref(), Some("X"));
        fs::remove_dir_all(&root).unwrap();
    }

    /// A link to a character's folder in the manager's library: presets find the right mod in it, Move brings in every
    /// mod it showed, and Undo takes them all back.
    #[test]
    fn move_through_a_link_to_a_folder_of_mods() {
        let root = temp("move-group");
        let (db, env) = setup("zzz", &root);
        let lib = root.join("PeakyLib");
        for m in ["Ellen/Bunny", "Ellen/Maid", "Jane/Gym"] { mod_at(&lib.join(m)); }
        if !make_link(&lib.join("Ellen"), &env.mods.join("Ellen")) { fs::remove_dir_all(&root).unwrap(); return; }
        json(&root.join("Roaming/peakymodmanager-v3/config.json"), serde_json::json!({"libraryPath": lib, "targetPath": env.mods}));
        json(&lib.join("Presets_Backup_2025-01-01-10-00-00.json"), serde_json::json!({"Maid": ["Maid"]}));
        let src = read_all(&env).into_iter().find(|s| s.id == "peaky").unwrap();
        let s = summary(&src);
        assert_eq!((s.inside, s.outside), (2, 1));
        let res = run(&db, &env, src, Mode::Move).unwrap();
        for m in ["Ellen/Bunny", "Ellen/Maid", "Jane/DISABLED Gym"] { assert!(env.mods.join(m).join("mod.ini").is_file(), "{m}: {:?}", res.notes); }
        assert!(!is_link(&env.mods.join("Ellen")));
        assert_eq!(profile_mods(&db, "zzz", "Maid"), vec!["Ellen/Maid"]);

        undo(&db, &root.join("data"), &res.undo).unwrap();
        for m in ["Ellen/Bunny", "Ellen/Maid", "Jane/Gym"] { assert!(lib.join(m).join("mod.ini").is_file(), "{m} not back"); }
        for m in ["Ellen/Bunny", "Ellen/Maid"] { assert!(env.mods.join(m).join("mod.ini").is_file(), "{m} doesn't load anymore"); }
        assert!(!env.mods.join("Jane/DISABLED Gym").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    /// Every file under `dir` by its path from there, gachamod's own details left out.
    fn files_in(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten()
            .filter(|e| e.file_type().is_file() && e.file_name() != crate::model::SIDECAR_FILE)
            .map(|e| e.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/")).collect();
        v.sort();
        v
    }

    /// One mod of the manager's with its variants in folders of their own comes in as one, and a folder of mods for two
    /// characters as two. Undo takes them back, after a move as the one folder it was, also when one was turned on since.
    #[test]
    fn undo_takes_back_every_variant() {
        for (mode, turn_on, inside) in [
            (Mode::Copy, false, ["Day", "Night"]), (Mode::Move, false, ["Day", "Night"]), (Mode::Move, true, ["Day", "Night"]),
            (Mode::Copy, false, ["Hu Tao", "Raiden Shogun"]), (Mode::Move, false, ["Hu Tao", "Raiden Shogun"]), (Mode::Move, true, ["Hu Tao", "Raiden Shogun"]),
        ] {
            let root = temp("variants");
            let (db, env) = setup("gi", &root);
            let lib = root.join("Collection");
            for m in inside { mod_at(&lib.join("Big Pack").join(m)); }
            fs::write(lib.join("Big Pack/readme.txt"), "x").unwrap();
            let was = files_in(&lib);
            json(&root.join("Roaming/gimm/config.json"), serde_json::json!({"modFolder": lib, "gimiFolder": env.mods}));
            let src = read_all(&env).into_iter().find(|s| s.id == "gimm").unwrap();
            let res = run(&db, &env, src, mode).unwrap();
            assert_eq!(res.added.len(), if inside[0] == "Day" { 1 } else { 2 }, "{:?}", res.notes);
            if turn_on { library::set_enabled(&db.lock().unwrap(), "gi", &res.added[..1], true).unwrap(); }
            // the window hands the undo back as JSON
            let u: MigrateUndo = serde_json::from_value(serde_json::to_value(&res.undo).unwrap()).unwrap();
            let notes = undo(&db, &root.join("data"), &u).unwrap();
            assert!(library::list(&db.lock().unwrap(), "gi").unwrap().is_empty());
            assert_eq!(files_in(&lib), was, "{mode:?} {notes:?}");
            assert!(files_in(&env.mods).iter().all(|f| mode == Mode::Copy && f.ends_with("readme.txt")), "{:?}", files_in(&env.mods));
            fs::remove_dir_all(&root).unwrap();
        }
    }

    /// What the manager knew about a mod reaches it with its variants in folders of their own: as one mod when it comes
    /// in, and each of them where they lie in Mods and were found one by one. The name and the page only go to the first
    /// then: the others are told apart by theirs, and an update is offered once. A preset that had it on has them all on.
    #[test]
    fn details_reach_every_variant() {
        for inside in [false, true] {
            let root = temp("variant-details");
            let (db, env) = setup("gi", &root);
            let lib = if inside { env.mods.join("acg") } else { root.join("acg") };
            for m in ["123/Day", "123/Night"] { mod_at(&lib.join(m)); }
            library::scan(&db, "gi").unwrap();
            let mut src = Source::new("acgcag", "ACGCAG", &[], &lib);
            if !inside { src.outside = vec![Outside { dir: lib.join("123"), rel: "Raiden Shogun/Festival".into(), on: true, ..Default::default() }]; }
            let meta = Meta { name: Some("Festival".into()), character: Some("Raiden Shogun".into()), gb_id: Some(77), nsfw: true, author: Some("A".into()), notes: Some("Night is darker".into()), tags: vec!["yukata".into()], ..Default::default() };
            src.meta = vec![(vec![Ref::Path(lib.join("123"))], meta)];
            src.presets = vec![Preset { name: "Rainy".into(), entries: vec![Entry { refs: vec![Ref::Path(lib.join("123"))], ..Default::default() }], ..Default::default() }];
            let res = run(&db, &env, src, Mode::Copy).unwrap();
            let mut got: Vec<ModEntry> = library::list(&db.lock().unwrap(), "gi").unwrap();
            got.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
            let pages: Vec<(&str, &str, Option<(u64, Option<&str>)>)> = got.iter().map(|e| (e.rel_path.as_str(), e.name.as_str(), e.source.as_ref().map(|s| (s.mod_id, s.submitter.as_deref())))).collect();
            let page = Some((77, Some("A")));
            let want = if inside { vec![("acg/123/Day", "Festival", page), ("acg/123/Night", "Night", None)] } else { vec![("Raiden Shogun/Festival", "Festival", page)] };
            assert_eq!(pages, want, "{:?}", res.notes);
            assert_eq!(profile_mods(&db, "gi", "Rainy"), want.iter().map(|w| w.0).collect::<Vec<_>>());
            for e in &got { assert!(e.nsfw && e.character.as_deref() == Some("Raiden Shogun") && e.tags == ["yukata"] && e.notes.as_deref() == Some("Night is darker"), "{e:?}"); }
            fs::remove_dir_all(&root).unwrap();
        }
    }

    /// JASM with one mod whose variants are folders of their own, and a preset that has it on: `make` fills the mod's
    /// folder. What the preset's profile has on, and the import's result.
    fn preset_of_a_pack(tag: &str, make: impl Fn(&Path)) -> (Vec<String>, MigrateResult) {
        let root = temp(tag);
        let (db, env) = setup("gi", &root);
        let pack = env.mods.join("Character/Raiden/Pack");
        make(&pack);
        let app = root.join("Local/JASM/ApplicationData_Genshin");
        json(&app.join("LocalSettings.json"), serde_json::json!({"ModManagerOptions": serde_json::json!({"ModsFolderPath": env.mods}).to_string()}));
        json(&app.join("Presets/Battle.json"), serde_json::json!({"IsReadOnly": false, "Created": "2025-01-01T00:00:00", "Index": 0,
            "Mods": [{"ModId": "11111111-AAAA", "FullPath": pack, "IsMissing": false, "Preferences": {"mod.ini\\swapvar": "1"}}]}));
        let res = run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "jasm").unwrap(), Mode::Copy).unwrap();
        let got = (profile_mods(&db, "gi", "Battle"), res);
        let d = db.lock().unwrap();
        // the preset's option values go to a variant it has on
        let valued: Option<String> = d.conn.query_row("SELECT m.rel_path FROM profile_vars v JOIN mods m ON m.id = v.mod_id", [], |r| r.get(0)).ok();
        assert_eq!(valued.as_ref(), got.0.first(), "{tag}");
        drop(d);
        fs::remove_dir_all(&root).unwrap();
        got
    }

    /// A preset only says the mod was on. The variants the player had off in the mod's folder stay off in its profile,
    /// whichever way they were turned off.
    #[test]
    fn a_preset_leaves_off_the_variants_that_were_off() {
        let on = ["Character/Raiden/Pack/Day"];
        assert_eq!(preset_of_a_pack("off-folder", |p| { mod_at(&p.join("Day")); mod_at(&p.join("DISABLED Night")); mod_at(&p.join("disabled_Old/Dusk")); }).0, on);
        // inis renamed by a manager that turns mods off that way, and Hestia's box
        let renamed = |dir: &Path, to: &str| { mod_at(dir); fs::rename(dir.join("mod.ini"), dir.join(to)).unwrap(); };
        for to in ["DISABLED_mod.ini", "mod.ini.disabled"] { assert_eq!(preset_of_a_pack("off-ini", |p| { mod_at(&p.join("Day")); renamed(&p.join("Night"), to); }).0, on, "{to}"); }
        assert_eq!(preset_of_a_pack("off-box", |p| { mod_at(&p.join("Day")); mod_at(&p.join("Night/DISABLED_BY_HESTIA")); }).0, on);
        // the whole mod is off that way now, and the preset turns it on
        assert_eq!(preset_of_a_pack("off-inis", |p| for m in ["Day", "Night"] { renamed(&p.join(m), "DISABLED_mod.ini") }).0.len(), 2);
        // nothing in it was on: the profile has nothing on from it, and nobody says the mod is missing
        let (none, res) = preset_of_a_pack("off-all", |p| for m in ["DISABLED Day", "DISABLED Night"] { mod_at(&p.join(m)) });
        assert!(none.is_empty() && res.profiles == ["Battle"] && res.notes == ["Made 1 profile from JASM's presets"], "{none:?} {:?}", res.notes);
    }

    /// A ModDeck scheme sets the characters it names and leaves the others as they are, so a mod of another character
    /// that is off by its inis isn't on in the profile either.
    #[test]
    fn a_moddeck_scheme_keeps_what_is_on_elsewhere() {
        let root = temp("moddeck-others");
        let (db, env) = setup("zzz", &root);
        for m in ["Ellen/DISABLED_Maid", "Jane/Gym", "Jane/Coat"] { mod_at(&env.mods.join(m)); }
        fs::rename(env.mods.join("Jane/Coat/mod.ini"), env.mods.join("Jane/Coat/DISABLED_mod.ini")).unwrap();
        let app = root.join("Roaming/ModDeck");
        json(&app.join("settings.json"), serde_json::json!({"games": {"zzz": {"modsPath": env.mods}}}));
        json(&app.join("presets/zzz/roster-presets.json"), serde_json::json!({"presets": [{"name": "Alt", "assignments": {"Ellen": {"mods": [{"modName": "Maid"}]}}}]}));
        run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "moddeck").unwrap(), Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "zzz", "Alt"), ["Ellen/DISABLED_Maid", "Jane/Gym"]);
        fs::remove_dir_all(&root).unwrap();
    }

    /// A name in a preset is the manager's own mod first. A folder in Mods named like a character holds that
    /// character's mods, so it is neither a mod that is gone from the manager since nor one it has details for.
    #[test]
    fn a_mod_named_like_a_character_is_not_all_of_theirs() {
        let root = temp("like-character");
        let (db, env) = setup("zzz", &root);
        let roster = ["Ellen Joe", "Jane Doe"].map(|n| library::CharacterRef { name: n.into(), ..Default::default() });
        library::characters_sync(&db.lock().unwrap(), "zzz", &roster).unwrap();
        for m in ["Ellen Joe/Maid", "Ellen Joe/Bunny", "Jane Doe/Gym"] { mod_at(&env.mods.join(m)); }
        let lib = root.join("Peaky");
        mod_at(&lib.join("Ellen Joe"));
        json(&root.join("Roaming/peakymodmanager-v3/config.json"), serde_json::json!({"libraryPath": lib, "targetPath": env.mods}));
        json(&lib.join("Presets_Backup_2026-12-01.json"), serde_json::json!({"Daily": ["Ellen Joe", "Jane Doe"], "Old": ["Jane Doe"]}));
        let res = run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "peaky").unwrap(), Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "zzz", "Daily"), ["DISABLED Ellen Joe (2)"], "{:?}", res.notes);
        assert!(res.notes.contains(&"Daily: 1 mod was not found".into()) && res.profiles == ["Daily"], "{:?}", res.notes);

        let mut src = Source::new("eous", "Eous Modify", &[], &root);
        src.meta = vec![(vec![Ref::Rel("Ellen Joe".into())], Meta { name: Some("My Ellens".into()), notes: Some("two".into()), ..Default::default() })];
        run(&db, &env, src, Mode::Copy).unwrap();
        for m in ["Maid", "Bunny"] { let sc = library::read_sidecar(&env.mods.join("Ellen Joe").join(m)).unwrap(); assert_eq!((sc.name.as_str(), sc.notes), (m, None)); }

        // WZMM only knows the folders in Mods, so there it is one mod of its own
        json(&root.join("Roaming/wzmm/settings.json"), serde_json::json!({"xxmiPath": env.mods.parent()}));
        json(&root.join("Roaming/wzmm/groups/group_1.json"), serde_json::json!({"id": "group_1", "name": "Both", "mods": ["Ellen Joe"]}));
        run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "wzmm").unwrap(), Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "zzz", "Both"), ["Ellen Joe/Bunny", "Ellen Joe/Maid"]);
        fs::remove_dir_all(&root).unwrap();
    }

    /// JASM keeps the path a mod had when the preset was saved, and renames its folder when it turns it off. With
    /// variants in it that is still the same mod, not another one of that name.
    #[test]
    fn a_mod_with_variants_that_was_turned_off_since() {
        let root = temp("off-since");
        let (db, env) = setup("gi", &root);
        for m in ["Character/Amber/Pack/Day", "Character/Raiden/DISABLED_Pack/Day", "Character/Raiden/DISABLED_Pack/DISABLED_Night"] { mod_at(&env.mods.join(m)); }
        let app = root.join("Local/JASM/ApplicationData_Genshin");
        json(&app.join("LocalSettings.json"), serde_json::json!({"ModManagerOptions": serde_json::json!({"ModsFolderPath": env.mods}).to_string()}));
        json(&app.join("Presets/Battle.json"), serde_json::json!({"Index": 0, "Mods": [{"ModId": "gone", "FullPath": env.mods.join("Character/Raiden/Pack")}]}));
        let res = run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "jasm").unwrap(), Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "gi", "Battle"), ["Character/Raiden/DISABLED_Pack/Day"], "{:?}", res.notes);
        fs::remove_dir_all(&root).unwrap();
    }

    /// JASM's file is in the folder around variants that gachamod found one by one before: a preset finds them by the id
    /// in it, and each gets its own of the options JASM kept.
    #[test]
    fn jasm_knows_variants_found_one_by_one_before() {
        let root = temp("jasm-before");
        let (db, env) = setup("gi", &root);
        let pack = env.mods.join("Character/Raiden/DISABLED_Pack");
        for m in ["Day", "Night"] { mod_at(&pack.join(m)); }
        library::scan(&db, "gi").unwrap();
        json(&pack.join(".JASM_ModConfig.json"), serde_json::json!({"Id": "33333333-cccc", "Preferences": {"day\\mod.ini\\swapvar": "1", "night\\mod.ini\\swapvar": "2"}}));
        let app = root.join("Local/JASM/ApplicationData_Genshin");
        json(&app.join("LocalSettings.json"), serde_json::json!({"ModManagerOptions": serde_json::json!({"ModsFolderPath": env.mods}).to_string()}));
        json(&app.join("Presets/Battle.json"), serde_json::json!({"Index": 0, "Mods": [{"ModId": "33333333-CCCC"}]}));
        let res = run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "jasm").unwrap(), Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "gi", "Battle").len(), 2, "{:?}", res.notes);
        let d = db.lock().unwrap();
        let kept: Vec<String> = library::list(&d, "gi").unwrap().iter().flat_map(|e| library::saved_vars(&d, "gi", &e.id).unwrap().into_iter().map(|v| format!("{} {}={}", e.name, v.ini, v.value))).collect();
        assert_eq!(kept, ["Day mod.ini=1", "Night mod.ini=2"]);
        drop(d);
        fs::remove_dir_all(&root).unwrap();
    }

    /// The option values a preset has for a mod with variants go to the variant each is of.
    #[test]
    fn option_values_go_to_their_variant() {
        let root = temp("variant-values");
        let (db, env) = setup("zzz", &root);
        for m in ["Ellen/Pack/Day", "Ellen/Pack/DISABLED_Night"] { mod_at(&env.mods.join(m)); }
        let app = root.join("Roaming/ModDeck");
        json(&app.join("settings.json"), serde_json::json!({"games": {"zzz": {"modsPath": env.mods}}}));
        json(&app.join("presets/zzz/roster-presets.json"), serde_json::json!({"presets": [{"name": "Alt", "assignments": {"Ellen": {"mods": [{"modName": "Pack", "presetId": "v1"}]}}}]}));
        json(&app.join("presets/zzz/Ellen/Pack.json"), serde_json::json!([{"id": "v1", "variables": {
            r"$\mods\ellen\pack\day\mod.ini\swapvar": "1", r"$\mods\ellen\pack\day\hat\hat.ini\hat": "0", r"$\mods\ellen\pack\night\mod.ini\swapvar": "2"}}]));
        let res = run(&db, &env, read_all(&env).into_iter().find(|s| s.id == "moddeck").unwrap(), Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "zzz", "Alt"), ["Ellen/Pack/Day"], "{:?}", res.notes);
        let d = db.lock().unwrap();
        let mut st = d.conn.prepare("SELECT m.rel_path, v.ini, v.var, v.value FROM profile_vars v JOIN mods m ON m.id = v.mod_id ORDER BY v.value").unwrap();
        let got: Vec<String> = st.query_map([], |r| Ok(format!("{}: {} {}={}", r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))).unwrap().flatten().collect();
        assert_eq!(got, ["Ellen/Pack/Day: hat/hat.ini hat=0", "Ellen/Pack/Day: mod.ini swapvar=1", "Ellen/Pack/DISABLED_Night: mod.ini swapvar=2"]);
        drop(st);
        drop(d);
        fs::remove_dir_all(&root).unwrap();
    }

    /// The same for a mod that shows through the manager's link: what was off in the manager's folder stays off in the
    /// profile. One the import copies in is one mod, with the part that was off still off.
    #[test]
    fn variants_that_were_off_outside_mods_stay_off_too() {
        for linked in [false, true] {
            let root = temp("off-outside");
            let (db, env) = setup("gi", &root);
            let lib = root.join("lib");
            for m in ["Pack/Day", "Pack/DISABLED Night"] { mod_at(&lib.join(m)); }
            if linked && !make_link(&lib.join("Pack"), &env.mods.join("Pack")) { fs::remove_dir_all(&root).unwrap(); return; }
            let mut src = Source::new("xxmm", "XX Mod Manager", &[], &lib);
            src.outside = vec![Outside { dir: lib.join("Pack"), rel: "Pack".into(), on: true, ..Default::default() }];
            src.ids = HashMap::from([("p1".to_string(), lib.join("Pack"))]);
            src.presets = vec![Preset { name: "Rainy".into(), entries: vec![Entry { refs: vec![Ref::Id("P1".into())], ..Default::default() }], ..Default::default() }];
            src.meta = vec![(vec![Ref::Id("p1".into())], Meta { name: Some("Festival".into()), ..Default::default() })];
            mark_links(&mut src, &links_in(&env.mods));
            let res = run(&db, &env, src, Mode::Copy).unwrap();
            let named = if linked { "Pack/Day" } else { "Pack" };
            assert_eq!(profile_mods(&db, "gi", "Rainy"), [named], "linked: {linked} {:?}", res.notes);
            // the mod's name goes to a variant that is on
            assert_eq!(library::read_sidecar(&env.mods.join(named)).unwrap().name, "Festival");
            assert!(env.mods.join("Pack/DISABLED Night/mod.ini").is_file());
            fs::remove_dir_all(&root).unwrap();
        }
    }

    /// Undo of an import that turned mods off leaves every mod as it was: the character's other skin stays on ("Keep
    /// both"), a sub-mod that went off with its mod is on again, and details and kept option values are the old ones.
    #[test]
    fn undo_leaves_every_mod_as_it_was() {
        let root = temp("undo-states");
        let (db, env) = setup("zzz", &root);
        for m in ["Ellen Joe/Maid", "Ellen Joe/Bunny", "Ellen Joe/Ears", "Ellen Joe/DISABLED Shark"] { mod_at(&env.mods.join(m)); }
        library::scan(&db, "zzz").unwrap();
        let id = |name: &str| library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().find(|m| m.name == name).unwrap().id;
        let (bunny, ears, shark) = (id("Bunny"), id("Ears"), id("Shark"));
        library::update_meta(&db.lock().unwrap(), "zzz", &ears, &library::MetaPatch { parent: Some(bunny.clone()), ..Default::default() }).unwrap();
        let state = || {
            let d = db.lock().unwrap();
            library::list(&d, "zzz").unwrap().into_iter().map(|e| (e.rel_path.clone(), e.enabled, library::read_sidecar(Path::new(&e.path)).unwrap(), library::saved_vars(&d, "zzz", &e.id).unwrap())).collect::<Vec<_>>()
        };
        let was = state();
        assert_eq!(was.iter().filter(|s| s.1).count(), 3);
        let bunny_dir = vec![Ref::Path(env.mods.join("Ellen Joe/Bunny"))];
        let mut src = Source::new("gbmm", "GB Mod Manager", &[], &root);
        src.off = vec![bunny_dir.clone()];
        src.meta = vec![(bunny_dir, Meta { notes: Some("From the other manager".into()), ..Default::default() })];
        src.values = vec![(vec![Ref::Name("Shark".into())], vec![VarValue { ini: "mod.ini".into(), var: "swapvar".into(), value: "2".into() }])];
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        let on: Vec<String> = library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|m| m.enabled).map(|m| m.name).collect();
        assert_eq!(on, ["Maid"], "{:?}", res.notes);
        assert_eq!(library::saved_vars(&db.lock().unwrap(), "zzz", &shark).unwrap().len(), 1);
        let left = undo(&db, &root.join("data"), &res.undo).unwrap();
        assert!(left.is_empty(), "{left:?}");
        assert_eq!(state(), was);
        fs::remove_dir_all(&root).unwrap();
    }

    /// A mod in Mods that the manager had off without renaming it, its variants in folders of their own: all of them go
    /// off, nothing beside them does, and a path that is Mods itself doesn't stand for every mod in it.
    #[test]
    fn a_mod_that_was_off_goes_off_with_its_variants() {
        let root = temp("variants-off");
        let (db, env) = setup("zzz", &root);
        for m in ["Pack/Day", "Pack/Night", "Zoe"] { mod_at(&env.mods.join(m)); }
        let on = || library::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().filter(|e| e.enabled).map(|e| e.name).collect::<Vec<_>>();
        let import = |dir: PathBuf| {
            let mut src = Source::new("gbmm", "GB Mod Manager", &[], &root);
            src.off = vec![vec![Ref::Path(dir)]];
            run(&db, &env, src, Mode::Copy).unwrap()
        };
        let res = import(env.mods.join("Pack"));
        assert_eq!(on(), ["Zoe"], "{:?}", res.notes);
        undo(&db, &root.join("data"), &res.undo).unwrap();
        assert_eq!(on().len(), 3);
        assert_eq!(import(env.mods.clone()).undo.turned_off.len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    /// Mods that load files from a folder beside them ("..\Shared\body.dds"), which is no mod itself: it comes along,
    /// and goes again with Undo. The manager's own stays where it is.
    #[test]
    fn a_folder_the_mods_share_comes_along() {
        for mode in [Mode::Copy, Mode::Move] {
            let root = temp("shared");
            let (db, env) = setup("zzz", &root);
            let lib = root.join("Lib");
            for m in ["Ellen/Bunny", "Ellen/Maid"] {
                fs::create_dir_all(lib.join(m)).unwrap();
                fs::write(lib.join(m).join("mod.ini"), "[ResourceA]\nfilename = ..\\Shared\\body.dds\n[TextureOverrideA]\nhash = 12345678\nps-t0 = ResourceA\n").unwrap();
            }
            for f in ["Shared/body.dds", "Shared/extra/hair.dds", "Unused/old.dds"] {
                fs::create_dir_all(lib.join("Ellen").join(f).parent().unwrap()).unwrap();
                fs::write(lib.join("Ellen").join(f), "dds").unwrap();
            }
            let was = files_in(&lib);
            json(&root.join("Roaming/peakymodmanager-v3/config.json"), serde_json::json!({"libraryPath": lib, "targetPath": env.mods}));
            let src = read_all(&env).into_iter().find(|s| s.id == "peaky").unwrap();
            let res = run(&db, &env, src, mode).unwrap();
            assert_eq!(res.added.len(), 2, "{:?}", res.notes);
            assert!(files_in(&env.mods.join("Ellen/Shared")) == ["body.dds", "extra/hair.dds"] && !env.mods.join("Ellen/Unused").exists());
            assert!(lib.join("Ellen/Shared/body.dds").is_file());
            let u: MigrateUndo = serde_json::from_value(serde_json::to_value(&res.undo).unwrap()).unwrap();
            undo(&db, &root.join("data"), &u).unwrap();
            assert_eq!((files_in(&lib), files_in(&env.mods)), (was, vec![]), "{mode:?}");
            assert!(!env.mods.join("Ellen/Shared").exists());
            fs::remove_dir_all(&root).unwrap();
        }
    }

    /// Copy leaves such a link alone, and a preset turns on the mod it names, not the first one in the folder.
    #[test]
    fn copy_beside_a_link_to_a_folder_of_mods() {
        let root = temp("copy-group");
        let (db, env) = setup("zzz", &root);
        let lib = root.join("XXSource");
        for m in ["Ellen/Bunny", "Ellen/Maid"] { mod_at(&lib.join(m)); }
        if !make_link(&lib.join("Ellen"), &env.mods.join("Ellen")) { fs::remove_dir_all(&root).unwrap(); return; }
        let mut src = Source::new("xxmm", "XX Mod Manager", &[], &lib);
        src.outside = outside_from(&lib, false);
        src.presets = vec![Preset { name: "Maid".into(), entries: vec![Entry { refs: vec![Ref::Path(lib.join("Ellen/Maid"))], ..Default::default() }], ..Default::default() }];
        mark_links(&mut src, &links_in(&env.mods));
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert!(res.added.is_empty() && is_link(&env.mods.join("Ellen")), "{:?}", res.notes);
        assert_eq!(profile_mods(&db, "zzz", "Maid"), vec!["Ellen/Maid"]);
        fs::remove_dir_all(&root).unwrap();
    }

    /// The player's own link to a folder of mods isn't another manager: what sits beside that folder (another game's
    /// mods, or Mods itself) is never brought in. Nor are the mods in Mods when a manager's folder is one above it.
    #[test]
    fn own_links_and_folders_above_mods() {
        let root = temp("own-links");
        let (_db, env) = setup("zzz", &root);
        for m in ["Drive/ZZZ/Bunny", "Drive/ZZZ/Maid", "Drive/GI/Kimono"] { mod_at(&root.join(m)); }
        mod_at(&env.mods.join("Plain"));
        if !make_link(&root.join("Drive/ZZZ"), &env.mods.join("All")) { fs::remove_dir_all(&root).unwrap(); return; }
        assert!(read_all(&env).is_empty());
        // one mod kept right beside Mods: the folder above it holds Mods
        let beside = env.mods.parent().unwrap().join("Swim");
        mod_at(&beside);
        assert!(make_link(&beside, &env.mods.join("Swim")));
        assert!(read_all(&env).is_empty());

        json(&root.join("Roaming/peakymodmanager-v3/config.json"), serde_json::json!({"libraryPath": env.mods.parent().unwrap(), "targetPath": env.mods}));
        let all = read_all(&env);
        let peaky = find(&all, "peaky");
        assert_eq!(summary(peaky).outside, 0, "{:?}", peaky.outside);
        fs::remove_dir_all(&root).unwrap();
    }

    /// Move: the link is replaced by the real folder, the off mod moves in off, Undo puts both back.
    #[test]
    fn move_replaces_links() {
        let root = temp("move");
        let (db, env) = setup("zzz", &root);
        let lib = root.join("PeakyLib");
        mod_at(&lib.join("Miyabi Snow"));
        mod_at(&lib.join("Burnice Swim"));
        if !make_link(&lib.join("Miyabi Snow"), &env.mods.join("Miyabi Snow")) { fs::remove_dir_all(&root).unwrap(); return; }
        json(&root.join("Roaming/peakymodmanager-v3/config.json"), serde_json::json!({"libraryPath": lib, "targetPath": env.mods}));
        json(&lib.join("Presets_Backup_2025-01-01-10-00-00.json"), serde_json::json!({"Old": ["Miyabi Snow"]}));
        json(&lib.join("Presets_Backup_2025-02-01-10-00-00.json"), serde_json::json!({"Swim": ["Burnice Swim", "Miyabi Snow"]}));
        let src = read_all(&env).into_iter().find(|s| s.id == "peaky").unwrap();
        assert_eq!(src.presets.len(), 1);
        let res = run(&db, &env, src, Mode::Move).unwrap();
        assert!(!is_link(&env.mods.join("Miyabi Snow")) && env.mods.join("Miyabi Snow/mod.ini").is_file(), "{:?}", res.notes);
        assert!(env.mods.join("DISABLED Burnice Swim/mod.ini").is_file());
        assert!(!lib.join("Burnice Swim").exists() && !lib.join("Miyabi Snow").exists());
        assert_eq!(profile_mods(&db, "zzz", "Swim"), vec!["DISABLED Burnice Swim", "Miyabi Snow"]);

        undo(&db, &root.join("data"), &res.undo).unwrap();
        assert!(lib.join("Burnice Swim/mod.ini").is_file() && lib.join("Miyabi Snow/mod.ini").is_file());
        assert!(is_link(&env.mods.join("Miyabi Snow")));
        assert!(!env.mods.join("DISABLED Burnice Swim").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn wzmm_dismods_and_groups() {
        let root = temp("wzmm");
        let (db, env) = setup("zzz", &root);
        let zzmi = env.mods.parent().unwrap().to_path_buf();
        mod_at(&env.mods.join("Ellen"));
        mod_at(&zzmi.join("dismods/Jane"));
        json(&root.join("Roaming/wzmm/settings.json"), serde_json::json!({"xxmiPath": zzmi}));
        json(&root.join("Roaming/wzmm/groups/group_1.json"), serde_json::json!({"id": "group_1", "name": "Both", "mods": ["Ellen", "Jane"], "createdAt": 1, "updatedAt": 2}));
        let src = read_all(&env).into_iter().find(|s| s.id == "wzmm").unwrap();
        assert_eq!(src.outside.len(), 1);
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(res.added.len(), 1, "{:?}", res.notes);
        assert_eq!(profile_mods(&db, "zzz", "Both"), vec!["DISABLED Jane", "Ellen"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn gmm_presets_and_details() {
        let root = temp("gmm");
        let (db, env) = setup("gi", &root);
        mod_at(&env.mods.join("raiden/DISABLED_kimono"));
        mod_at(&env.mods.join("hu-tao/ghost"));
        let file = root.join("Roaming/GenshinModManager/app_data.sqlite");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        {
            let c = Connection::open(&file).unwrap();
            c.execute_batch(&format!("
                CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
                CREATE TABLE assets (id INTEGER PRIMARY KEY AUTOINCREMENT, entity_id INTEGER NOT NULL, name TEXT NOT NULL, description TEXT, folder_name TEXT NOT NULL UNIQUE, image_filename TEXT, author TEXT, category_tag TEXT);
                CREATE TABLE presets (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE NOT NULL, is_favorite INTEGER NOT NULL DEFAULT 0);
                CREATE TABLE preset_assets (preset_id INTEGER NOT NULL, asset_id INTEGER NOT NULL, is_enabled INTEGER NOT NULL, PRIMARY KEY (preset_id, asset_id));
                INSERT INTO settings VALUES ('mods_folder_path', '{}');
                INSERT INTO assets (entity_id, name, description, folder_name, author, category_tag) VALUES (1, 'Summer Kimono', 'Blue', 'raiden/kimono', 'Someone', 'Outfit');
                INSERT INTO assets (entity_id, name, folder_name) VALUES (2, 'Ghost', 'hu-tao/ghost');
                INSERT INTO presets (name) VALUES ('Summer');
                INSERT INTO preset_assets VALUES (1, 1, 1), (1, 2, 0);
            ", env.mods.to_string_lossy().replace('\'', "''"))).unwrap();
        }
        let src = read_all(&env).into_iter().find(|s| s.id == "gmm").unwrap();
        assert_eq!((src.inside, src.presets.len()), (2, 1));
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "gi", "Summer"), vec!["raiden/DISABLED_kimono"], "{:?}", res.notes);
        let sc = library::read_sidecar(&env.mods.join("raiden/DISABLED_kimono")).unwrap();
        assert_eq!((sc.name.as_str(), sc.notes.as_deref(), sc.tags.clone()), ("Summer Kimono", Some("Blue"), vec!["Outfit".to_string()]));
        assert_eq!(res.undo.sidecars.len(), 2);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn gimm_copies_off_mods() {
        let root = temp("gimm");
        let (db, env) = setup("gi", &root);
        let lib = root.join("Mod_Collection");
        mod_at(&lib.join("Kimono"));
        mod_at(&lib.join("Ghost"));
        mod_at(&env.mods.join("Kimono"));
        json(&root.join("Roaming/gimm/config.json"), serde_json::json!({"modFolder": lib, "gimiFolder": env.mods}));
        let s = summary(find(&read_all(&env), "gimm"));
        assert_eq!((s.inside, s.outside), (1, 1));
        let src = read_all(&env).into_iter().find(|s| s.id == "gimm").unwrap();
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert!(env.mods.join("DISABLED Ghost/mod.ini").is_file(), "{:?}", res.notes);
        assert!(!env.mods.join("DISABLED Kimono").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn other_preset_files() {
        let root = temp("presets");
        let (db, env) = setup("ww", &root);
        // WuWa Mod Manager
        mod_at(&env.mods.join("Changli"));
        json(&env.mods.join("Changli/mod.json"), serde_json::json!({"id": "c-1", "author": "A", "category": "Resonator"}));
        mod_at(&env.mods.join("disabled Jinhsi"));
        json(&env.mods.join("disabled Jinhsi/mod.json"), serde_json::json!({"id": "j-1"}));
        json(&env.mods.join("presets.json"), serde_json::json!({"presets": {"u1": {"name": "Pair", "enabled_mods": ["c-1", "j-1"]}}}));
        // IMM
        json(&root.join("Local/Integrated Mod Manager (IMM)/configWW.json"), serde_json::json!({"data": {}, "presets": [{"name": "Solo", "data": ["Changli"], "hotkey": ""}]}));
        // SkinSelectImpact next to the Desktop
        let ssi_home = root.join("Home/Desktop/SkinSelectImpact v8");
        mod_at(&env.mods.join("SkinSelectImpact/Jinhsi/Dress"));
        json(&ssi_home.join("Data/App_Settings.json"), serde_json::json!({"WW_Mods_Path": env.mods, "GS_Mods_Path": ""}));
        json(&ssi_home.join("Data/WW_Presets.json"), serde_json::json!([{"Name": "Party", "Mods": [{"FolderName": "Jinhsi", "SubFolderName": "Dress", "State": true}]}]));
        // GB Mod Manager: Changli is off there
        json(&root.join("Home/.gb-mod-manager/store.json"), serde_json::json!({"mods": {"777": {"id": 777, "name": "Changli Coat", "gbId": 777, "installPath": env.mods.join("Changli"), "enabled": false}}, "gamePaths": {}}));

        let all = read_all(&env);
        assert_eq!(find(&all, "wuwamoma").presets.len(), 1);
        assert_eq!(find(&all, "imm").presets.len(), 1);
        assert_eq!(find(&all, "ssi").presets[0].entries[0].refs, vec![Ref::Rel("SkinSelectImpact/Jinhsi/Dress".into())]);
        assert_eq!(find(&all, "gbmm").off.len(), 1);

        for id in ["wuwamoma", "imm", "ssi", "gbmm"] {
            let src = read_all(&env).into_iter().find(|s| s.id == id).unwrap();
            run(&db, &env, src, Mode::Copy).unwrap();
        }
        assert_eq!(profile_mods(&db, "ww", "Pair").len(), 2);
        assert_eq!(profile_mods(&db, "ww", "Solo").len(), 1);
        assert_eq!(profile_mods(&db, "ww", "Party"), vec!["SkinSelectImpact/Jinhsi/Dress"]);
        assert!(env.mods.join("DISABLED Changli/mod.ini").is_file());
        let sc = library::read_sidecar(&env.mods.join("DISABLED Changli")).unwrap();
        assert_eq!(sc.source.map(|s| s.mod_id), Some(777));
        fs::remove_dir_all(&root).unwrap();
    }

    /// IMM's presets with its mods gone: the config's and Mods\Presets\*.txt both become profiles, a mod with a
    /// GameBanana page is offered as a download under the id its profile lists, and a second look skips them.
    #[test]
    fn imm_presets_downloads_and_done() {
        let root = temp("immpre");
        let (db, env) = setup("zzz", &root);
        // its variants in folders of their own
        for m in ["Lycaon/Suit/Day", "Lycaon/Suit/DISABLED Night"] { mod_at(&env.mods.join(m)); }
        json(&root.join("Local/Integrated Mod Manager (IMM)/configZZ.json"), serde_json::json!({
            "data": {r"Ellen\Maid": {"source": "https://gamebanana.com/mods/123456", "tags": ["Outfit"]}},
            "presets": [{"name": "Party", "data": [r"Ellen\Maid", r"Lycaon\Suit"]}]
        }));
        fs::create_dir_all(env.mods.join("Presets")).unwrap();
        fs::write(env.mods.join("Presets/Solo.txt"), "Lycaon\\Suit\r\nGone\\Mod\r\n").unwrap();
        fs::write(env.mods.join("Presets/party.txt"), "Lycaon\\Suit\r\n").unwrap();
        fs::write(env.mods.join("Presets/readme.txt"), "not a preset\n").unwrap();

        let src = read_all(&env).into_iter().find(|s| s.id == "imm").unwrap();
        let names: Vec<&str> = src.presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Party", "Solo"]);
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(res.profiles, vec!["Party", "Solo"], "{:?}", res.notes);
        assert!(res.notes.iter().any(|n| n == "Solo: 1 mod was not found"), "{:?}", res.notes);
        assert_eq!(profile_mods(&db, "zzz", "Solo"), ["Lycaon/Suit/Day"]);
        assert_eq!(res.downloads.len(), 1);
        let dl = &res.downloads[0];
        assert_eq!((dl.game.as_str(), dl.gb_mod_id), ("zzz", 123456));
        let id = dl.meta.setups[0].sidecar.id.clone();
        let d = db.lock().unwrap();
        let pid = profiles::list(&d, "zzz").unwrap().into_iter().find(|p| p.name == "Party").unwrap().id;
        let listed: i64 = d.conn.query_row("SELECT COUNT(*) FROM profile_mods WHERE profile_id = ?1 AND mod_id = ?2", params![pid, id], |r| r.get(0)).unwrap();
        assert_eq!(listed, 1);

        // the next look finds nothing new, and making the profiles again is skipped
        let mut again = read_all(&env);
        skip_done(&d, "zzz", &mut again);
        assert!(find(&again, "imm").presets.is_empty());
        drop(d);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fairy_backup_and_emmm() {
        let root = temp("fairy");
        let (db, env) = setup("zzz", &root);
        mod_at(&env.mods.join("Playable Characters/Ellen/Maid"));
        let backup = root.join("backup.json");
        let profiles_text = serde_json::json!([{"id": "profile_1", "name": "Maids", "tab": "playable_characters", "enabledModRelativePaths": ["Ellen/Maid"]}]).to_string();
        json(&backup, serde_json::json!({"schemaVersion": 1, "keys": {"mod_profiles": profiles_text, "favoriteMods": "[\"Maid\"]"}}));
        let mut env = env;
        env.picked = Some(backup);
        let src = read_all(&env).into_iter().find(|s| s.id == "fairy").unwrap();
        run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "zzz", "Maids"), vec!["Playable Characters/Ellen/Maid"]);
        assert!(library::read_sidecar(&env.mods.join("Playable Characters/Ellen/Maid")).unwrap().favorite);

        let file = root.join("Roaming/com.reynalivan.emmm/app.db");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let c = Connection::open(&file).unwrap();
        c.execute_batch(&format!("
            CREATE TABLE games (id TEXT PRIMARY KEY, mods_path TEXT);
            CREATE TABLE collections (id TEXT PRIMARY KEY, game_id TEXT, name TEXT);
            CREATE TABLE collection_mods (collection_id TEXT, mod_path TEXT);
            INSERT INTO games VALUES ('g1', '{}');
            INSERT INTO collections VALUES ('c1', 'g1', 'Maids');
            INSERT INTO collection_mods VALUES ('c1', 'Playable Characters/Ellen/Maid');
        ", env.mods.to_string_lossy().replace('\'', "''"))).unwrap();
        drop(c);
        let src = read_all(&env).into_iter().find(|s| s.id == "emmm").unwrap();
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(res.profiles, vec!["Maids (EMMM)"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn hoyomm_store_and_playlists() {
        let root = temp("hoyo");
        let (db, env) = setup("zzz", &root);
        let store = root.join("HMMStore");
        mod_at(&store.join("ZZZ/Ellen/Maid"));
        mod_at(&env.mods.join("3_Maid"));
        let cache = root.join("Local/HoyoModManagerGo/cache");
        fs::create_dir_all(cache.join("rosedb_basic")).unwrap();
        let mut seg = b"\x00\x01root_mod_dir\x10".to_vec();
        seg.extend_from_slice(store.to_string_lossy().as_bytes());
        seg.extend_from_slice(b"\x00\x00");
        fs::write(cache.join("rosedb_basic/000000001.SEG"), seg).unwrap();
        let c = Connection::open(cache.join("hmm.db")).unwrap();
        c.execute_batch("
            CREATE TABLE mod (id INTEGER PRIMARY KEY, fname TEXT, game INTEGER, char_name TEXT, char_id INTEGER, selected BOOLEAN, preview_images TEXT, gb_id INTEGER, mod_link TEXT, gb_file_name TEXT, gb_download_link TEXT);
            CREATE TABLE playlist (id INTEGER PRIMARY KEY, playlist_name TEXT, game INTEGER);
            CREATE TABLE playlist_mod_cross_ref (playlist_id INTEGER, mod_id INTEGER, PRIMARY KEY (playlist_id, mod_id));
            INSERT INTO mod (id, fname, game, char_name, gb_id) VALUES (3, 'Maid', 3, 'Ellen', 99);
            INSERT INTO playlist VALUES (1, 'Night', 3);
            INSERT INTO playlist_mod_cross_ref VALUES (1, 3);
        ").unwrap();
        drop(c);
        let s = summary(find(&read_all(&env), "hoyomm"));
        assert_eq!((s.inside, s.outside, s.presets), (1, 0, 1));
        let src = read_all(&env).into_iter().find(|s| s.id == "hoyomm").unwrap();
        run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(profile_mods(&db, "zzz", "Night"), vec!["3_Maid"]);
        fs::remove_dir_all(&root).unwrap();
    }

    /// A link to a folder no reader knows: that folder is offered as another manager's, with the presets ZZZ
    /// ModManager left beside Mods.
    #[test]
    fn unknown_links_and_zzmm() {
        let root = temp("linked");
        let (_db, env) = setup("zzz", &root);
        let lib = root.join("ModSource");
        mod_at(&lib.join("A"));
        mod_at(&lib.join("B"));
        if !make_link(&lib.join("A"), &env.mods.join("A")) { fs::remove_dir_all(&root).unwrap(); return; }
        let all = read_all(&env);
        assert!(all.iter().all(|s| s.id != "zzmm"));
        let s = summary(find(&all, "linked"));
        assert_eq!((s.inside, s.outside), (1, 1));
        json(&env.mods.parent().unwrap().join("presets/Duo.json"), serde_json::json!(["A", "B"]));
        let all = read_all(&env);
        assert!(all.iter().all(|s| s.id != "linked"));
        let z = find(&all, "zzmm");
        assert_eq!((z.presets.len(), z.outside.len()), (1, 2));
        fs::remove_dir_all(&root).unwrap();

        // the only mod that is on has its variants in folders of their own: one mod of that manager's, not a folder of mods
        let root = temp("linked-pack");
        let (_db, env) = setup("zzz", &root);
        let lib = root.join("ModSource");
        for m in ["Pack/Day", "Pack/Night", "B"] { mod_at(&lib.join(m)); }
        json(&lib.join("Pack/mod.json"), serde_json::json!({"character": "Ellen Joe", "imagePath": "", "keyswap": []}));
        assert!(make_link(&lib.join("Pack"), &env.mods.join("Pack")));
        let s = summary(find(&read_all(&env), "linked"));
        assert_eq!((s.inside, s.outside), (1, 1));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reads_values_and_paths() {
        let v = values_from_pairs(Some(&serde_json::json!({"b\\xixifu.ini\\$swapvar": "2", "bad": "1"})));
        assert_eq!(v, vec![VarValue { ini: "b/xixifu.ini".into(), var: "swapvar".into(), value: "2".into() }]);
        assert_eq!(norm_rel("Ellen/DISABLED_Maid"), "ellen/maid");
        assert_eq!(pkey(Path::new("\\\\?\\C:\\Mods\\")), "c:\\mods");
        assert!(under("c:\\mods\\a", "c:\\mods") && !under("c:\\modsx", "c:\\mods"));
    }

    /// Presets come in the manager's order, names that clash get the manager's name (and a number when even that is
    /// taken), the message names what each profile is really called, and missing mods are counted.
    #[test]
    fn preset_order_names_and_missing_mods() {
        let root = temp("order");
        let (db, env) = setup("zzz", &root);
        let lib = root.join("PeakyLib");
        mod_at(&lib.join("Miyabi Snow"));
        mod_at(&lib.join("Burnice Swim"));
        mod_at(&lib.join("雅 雪"));
        json(&root.join("Roaming/peakymodmanager-v3/config.json"), serde_json::json!({"libraryPath": lib, "targetPath": env.mods}));
        // written by hand: the order in the file is the order Peaky showed
        fs::write(lib.join("Presets_Backup_2025-02-01-10-00-00.json"), r#"{
            "Zeta": ["Miyabi Snow"],
            "Alpha": ["Burnice Swim", "Gone Mod"],
            "Nothing": ["Gone"],
            "夜": ["雅 雪", "miyabi snow"],
            "zeta": ["Burnice Swim"],
            "Duo": ["Miyabi Snow", "Burnice Swim"]
        }"#).unwrap();
        {
            let d = db.lock().unwrap();
            profiles::create(&d, "zzz", "Alpha", None).unwrap();
            profiles::create(&d, "zzz", "Duo", None).unwrap();
            profiles::create(&d, "zzz", "Duo (Peaky Mod Manager)", None).unwrap();
        }
        let src = read_all(&env).into_iter().find(|s| s.id == "peaky").unwrap();
        let names: Vec<&str> = src.presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Zeta", "Alpha", "Nothing", "夜", "zeta", "Duo"]);
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(res.profiles, vec!["Zeta", "Alpha (Peaky Mod Manager)", "夜", "zeta (Peaky Mod Manager)", "Duo (Peaky Mod Manager) (2)"], "{:?}", res.notes);
        assert!(res.notes.iter().any(|n| n == "Skipped the preset Nothing: none of the preset's mods are here"), "{:?}", res.notes);
        assert!(res.notes.iter().any(|n| n == "Alpha (Peaky Mod Manager): 1 mod was not found"), "{:?}", res.notes);
        assert_eq!(profile_mods(&db, "zzz", "夜"), vec!["DISABLED Miyabi Snow", "DISABLED 雅 雪"]);
        // the copies came in off, and the manager's folder still has everything
        assert!(env.mods.join("DISABLED 雅 雪/mod.ini").is_file() && lib.join("雅 雪/mod.ini").is_file());
        let order: Vec<String> = profiles::list(&db.lock().unwrap(), "zzz").unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(order[..4], ["Default", "Alpha", "Duo", "Duo (Peaky Mod Manager)"]);
        assert_eq!(order[4..], ["Zeta", "Alpha (Peaky Mod Manager)", "夜", "zeta (Peaky Mod Manager)", "Duo (Peaky Mod Manager) (2)"]);

        // Undo takes every profile and copy back out
        undo(&db, &root.join("data"), &res.undo).unwrap();
        assert_eq!(profiles::list(&db.lock().unwrap(), "zzz").unwrap().len(), 4);
        assert!(!env.mods.join("DISABLED 雅 雪").exists() && lib.join("雅 雪/mod.ini").is_file());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn jasm_and_wuwa_preset_order() {
        let root = temp("jasmorder");
        let (_db, env) = setup("ww", &root);
        let app = root.join("Local/JASM/ApplicationData_WuWa");
        json(&app.join("Presets/Boss.json"), serde_json::json!({"Index": 0, "Mods": []}));
        json(&app.join("Presets/Abyss.json"), serde_json::json!({"Index": 1, "Mods": []}));
        json(&app.join("Presets/Älteres.json"), serde_json::json!({"Mods": []}));
        let all = read_all(&env);
        let names: Vec<&str> = find(&all, "jasm").presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Boss", "Abyss", "Älteres"]);

        fs::write(env.mods.join("presets.json"), r#"{"presets": {"z9": {"name": "One", "enabled_mods": []}, "a1": {"name": "Two", "enabled_mods": []}}}"#).unwrap();
        let all = read_all(&env);
        let names: Vec<&str> = find(&all, "wuwamoma").presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["One", "Two"]);
        fs::remove_dir_all(&root).unwrap();
    }

    /// XX Mod Manager's older presets are plain arrays of folder names.
    #[test]
    fn xxmm_older_presets() {
        let root = temp("xxold");
        let (db, env) = setup("zzz", &root);
        let lib = root.join("XXSource");
        mod_at(&lib.join("Ellen Maid"));
        json(&root.join("Roaming/XX Mod Manager/config.json"), serde_json::json!({"modSourcePath": lib, "modTargetPath": env.mods, "presetPath": root.join("XXPresets")}));
        json(&root.join("XXPresets/Old.json"), serde_json::json!(["Ellen Maid"]));
        let src = read_all(&env).into_iter().find(|s| s.id == "xxmm").unwrap();
        let res = run(&db, &env, src, Mode::Copy).unwrap();
        assert_eq!(res.profiles, vec!["Old"], "{:?}", res.notes);
        assert_eq!(profile_mods(&db, "zzz", "Old"), vec!["DISABLED Ellen Maid"]);
        fs::remove_dir_all(&root).unwrap();
    }
}
