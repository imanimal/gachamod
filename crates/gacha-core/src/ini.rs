//! Reading what is inside a mod: its .ini files' key bindings and variables, the hashes it overrides, files it
//! names that are missing, and the values 3DMigoto saved in d3dx_user.ini. Owner: MODTOOLS area
//! (docs/spec.md, "Mod internals").
//!
//! 3DMigoto's ini syntax is read leniently: anything that can't be understood is skipped, never a panic. Facts the
//! library scan needs (`quick_facts`) are cached per ini file by size and modified time, so a rescan of an unchanged
//! library reads nothing twice.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::library::{self, Kind, Listing};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

mod copies;

pub(crate) mod refused;

/// A saved variable value of one mod (d3dx_user.ini line `$\mods\<rel>\<ini>\<var> = <value>`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VarValue {
    /// The .ini's path inside the mod folder, forward slashes ("b/xixifu.ini").
    pub ini: String,
    /// Without the `$`.
    pub var: String,
    pub value: String,
}

/// One key binding from a `[Key...]` section.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyBinding {
    pub ini: String,
    pub section: String,
    /// As written ("VK_UP", "ctrl alt 1", "no_modifiers x"); `label` is a readable form ("Ctrl+Alt+1").
    pub key: String,
    pub label: String,
    /// The readable form of the `back` binding (cycle keys only), when there is one.
    pub back: Option<String>,
    /// "cycle", "toggle", "hold" or "activate".
    pub kind: String,
    /// Variables it changes, each with the values it steps through.
    pub vars: Vec<KeyVar>,
    pub condition: Option<String>,
    /// Every `key =` line as written (a section may bind a keyboard key and a pad button).
    pub keys: Vec<String>,
    /// Readable forms of `keys`, same order.
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyVar { pub var: String, pub values: Vec<String> }

/// A variable the mod declares in [Constants] (`global persist $swapvar = 0`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VarInfo {
    pub ini: String,
    pub var: String,
    pub persist: bool,
    pub default: Option<String>,
    /// From d3dx_user.ini, when saved.
    pub current: Option<String>,
    /// Values a key binding steps through, when one does (for a picker).
    pub values: Vec<String>,
    /// A readable name guessed from the var and the key section names ("Jacket", "Hat").
    pub label: String,
    /// "switch" when the only values are 0 and 1, else "list".
    pub kind: String,
    /// Names for some values, when the mod says what they are: a merged mod's swap value -> the variant it shows
    /// ("2" -> "Raiden Kimono").
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// "missing_file", "bad_ini", "no_ini", "no_key", "missing_section", "overlap", "global_trigger",
    /// "duplicate_library", "missing_library", "missing_orfix" (a Genshin character mod that sets textures by
    /// slot and never calls ORFix or NNFix), "old_copy" (copies.rs). What the loader refuses or drops (refused.rs): "undeclared", "open_if",
    /// "second_section", "bad_key", "old_loader".
    pub kind: String,
    pub detail: String,
    pub ini: Option<String>,
    /// "bad": part of the mod won't show or shows wrong in game. "warn": something may not work, or only in a
    /// corner case (another skin, a boss). "info": harmless, or gachamod couldn't check it.
    pub severity: String,
    /// A change gachamod can make that fixes it, when one was found.
    pub fix: Option<ProblemFix>,
    /// For "missing_file": the names of the missing files ("Body.dds"), so the app can check a download has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// A fix `lint` found for a problem. `apply_fix` makes it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProblemFix {
    /// "point": in `ini`, change the `filename = <from>` lines to `<to>`, a file with the same name that is in the
    /// mod (paths relative to the ini's folder, as 3DMigoto reads them).
    /// "keep": keep `ini` on and turn off the other `inis` by renaming them DISABLED_<name>.
    /// "off": turn off `ini` by renaming it DISABLED_<name> (a copy of a library the loader already has).
    /// "orfix": add the missing call (`run = CommandList\global\ORFix\ORFix`, or `\NNFix` for a part with no normal
    /// map) after the texture bindings of each part in `inis`, the mod's .ini files that need it.
    /// "copies": turn off `inis`, old copies of inis that load beside them, by renaming them DISABLED_<name>.
    /// "on": turn on the mod `mod_id`, a library this mod uses that is installed but off. `to` is the library's name.
    /// "find": search GameBanana for `to`, a library this mod uses that isn't installed.
    /// "page": open the mod's page, for an ini whose model files are all missing (an add-on installed on its own).
    /// "declare": declare the variables `ini` asks about. "endif": close the `if`s it leaves open. "rename": give its
    /// second sections names of their own (refused.rs).
    /// "key": in `ini`, the section `inis[0]` gets the key `to` for `from`, which the loader can't read. No `to`: the player picks one.
    /// "loader": open XXMI Launcher, which updates `to` (WWMI, EFMI) when it starts.
    /// "version": keep one of the sets `inis` on, versions of the same thing (`MetaPatch::pick`). `ini` is the one in the game now, `to` what they
    /// are: "outfit", "weapon", "vehicle" or the name of their folder.
    /// "allow": the question about the loaders programs need (paks/code.rs). "mine": the player knows this program. "first": this mod's goes into
    /// the game, not another's of the same name.
    /// "on", "find", "page", "loader", "version", "allow", "mine" and "first" aren't made by `apply_fix`: the app does them itself.
    pub kind: String,
    pub ini: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub inis: Vec<String>,
    #[serde(default)]
    pub mod_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictRef {
    pub mod_id: String,
    pub name: String,
    pub shared: u32,
    /// The shared parts by their section names in the mod's ini ("ZhuYuan.Body.IB"), at most 40.
    #[serde(default)]
    pub parts: Vec<String>,
    /// The hashes this mod shares with the one whose details are open (empty in a group: the group has them).
    #[serde(default)]
    pub hashes: Vec<String>,
}

/// Everything the mod detail drawer shows about a mod's insides.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInspect {
    pub mod_id: String,
    pub inis: Vec<String>,
    pub keys: Vec<KeyBinding>,
    pub vars: Vec<VarInfo>,
    pub hash_count: u32,
    pub conflicts: Vec<ConflictRef>,
    pub problems: Vec<Problem>,
    /// Text files a mod author left (readme.txt, instructions) with their first few KB.
    pub readmes: Vec<(String, String)>,
    /// Set when the mod is several mods merged into one by a merge script (merged.rs).
    #[serde(default)]
    pub merged: Option<crate::merged::MergedInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictGroup {
    /// The mods that override the same hashes (two or more, all enabled).
    pub mods: Vec<ConflictRef>,
    pub hashes: Vec<String>,
    pub character: Option<String>,
    /// The user said to ignore it (every pair of its mods is on the ignore list).
    #[serde(default)]
    pub ignored: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModProblems {
    pub mod_id: String,
    pub name: String,
    pub enabled: bool,
    /// Where the mod came from, so it can be downloaded again.
    pub source: Option<crate::model::ModSource>,
    pub problems: Vec<Problem>,
    /// How these fixes went for other players, by kind (`ProblemFix::kind`), where enough of them said so (votes.rs).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub votes: BTreeMap<String, crate::votes::Votes>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashHit { pub mod_id: String, pub name: String, pub ini: String, pub section: String, pub enabled: bool }

/// Which part of a buffer a section takes (`match_first_index`, `match_index_count`); None: any. Endfield keeps many
/// meshes in one buffer, so two mods can name the same hash and never take the same draw.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span { first: Option<u32>, count: Option<u32> }

impl Span {
    fn meets(self, o: Span) -> bool {
        let one = |a: Option<u32>, b: Option<u32>| a.zip(b).is_none_or(|(a, b)| a == b);
        one(self.first, o.first) && one(self.count, o.count)
    }
}

/// The hashes a mod's sections change something on, each with the parts they take.
pub type Spans = BTreeMap<String, BTreeSet<Span>>;

/// Whether two mods' sections for `hash` can take the same draw.
pub(crate) fn meet(a: &Spans, b: &Spans, hash: &str) -> bool {
    match (a.get(hash), b.get(hash)) {
        (Some(a), Some(b)) => a.iter().any(|x| b.iter().any(|y| x.meets(*y))),
        _ => true,
    }
}

/// The mods with sections for `hash` (`holders`), split into those that can take the same draws.
pub(crate) fn rival_groups(holders: Vec<usize>, hash: &str, spans: &[Spans]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for i in holders {
        let (near, far): (Vec<_>, Vec<_>) = out.into_iter().partition(|g| g.iter().any(|&j| meet(&spans[i], &spans[j], hash)));
        let mut joined = near.concat();
        joined.push(i);
        joined.sort_unstable();
        out = far;
        out.push(joined);
    }
    out
}

/// Cheap facts the library scan stores for each mod.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickFacts {
    pub ini_count: u32,
    pub has_keys: bool,
    pub hashes: Vec<String>,
    /// The hashes of sections that change something (not just `hash` and `match_*` lines). Conflicts count these.
    pub active: Vec<String>,
    /// `active`, with the parts of each buffer its sections take.
    #[serde(skip)]
    pub spans: Spans,
    /// The meshes it draws itself: hash and `match_first_index` ("" for the whole mesh), which tells the pieces of one
    /// mesh apart.
    #[serde(skip)]
    pub draws: Vec<(String, String)>,
    /// The hashes it only gives another texture.
    #[serde(skip)]
    pub swaps: Vec<String>,
    /// The mesh files (.ib, .vb, .buf) its inis load. A skin has two or more for each thing it draws.
    #[serde(skip)]
    pub meshes: u32,
    /// A hash fix of gachamod's is in it (fixes.rs).
    #[serde(skip)]
    pub fixed: bool,
    /// Its files are `.pak` sets (paks.rs): `active` holds what they replace, and any of it in common is a clash.
    #[serde(skip)]
    pub paks: bool,
    /// What those sets are for (`paks::checks::purpose`): two folders for the same are versions of each other.
    #[serde(skip)]
    pub main: Vec<String>,
    /// What they need from elsewhere (`paks::checks::leans`).
    #[serde(skip)]
    pub needs: Vec<String>,
    /// The namespaces its inis declare, as written, and the ones of others they call into (`norm_ns`).
    #[serde(skip)]
    pub spaces: Vec<String>,
    #[serde(skip)]
    pub calls: Vec<String>,
}

impl QuickFacts {
    /// The namespace this is a library for other mods under, when it is one: it declares one that is `used`, or a library's by name, and it
    /// draws no mesh and swaps no texture itself. (A skin that brings its own copy of RabbitFX draws.) Some skins draw in a way `draws`
    /// doesn't see (Endfield's callbacks, a command list in another ini): those are known by the meshes they load. One is no skin: a
    /// library draws its text on it.
    pub(crate) fn library(&self, used: impl Fn(&str) -> bool) -> Option<&str> {
        if self.paks || !self.draws.is_empty() || !self.swaps.is_empty() || self.meshes > 1 { return None; }
        // the name alone is enough for the well known ones. "global\\" is any author's, a mod that hides the UID too
        let by_name = |n: &str| LIBS.contains(&n.rsplit('\\').next().unwrap_or(n));
        let mine = |known: bool| self.spaces.iter().filter(|s| { let n = norm_ns(s); by_name(&n) == known && (known || used(&n)) && !loaders_own(&n) }).min_by_key(|s| s.len());
        mine(true).or_else(|| mine(false)).map(String::as_str)
    }
}

const LIBS: [&str; 7] = ["orfix", "rabbitfx", "slotfix", "healthbar", "texfx", "offsetfix", "skinfix"];

/// A namespace (`norm_ns`) that is a library's, whoever uses it.
pub(crate) fn known_library(ns: &str) -> bool { ns.contains("global\\") || LIBS.iter().any(|x| ns.contains(x)) }

/// A namespace (`norm_ns`) of the mod loader itself: "zzmi", "wwmiv1", "gimi\x".
fn loaders_own(ns: &str) -> bool {
    ["gimi", "srmi", "wwmi", "zzmi", "efmi", "himi"].iter().any(|c| ns.strip_prefix(c).is_some_and(|r| r.trim_start_matches('v').trim_start_matches(|c: char| c.is_ascii_digit()).is_empty() || r.starts_with('\\')))
}

// ── reading text ──

/// Text from bytes: UTF-8 with or without a BOM, UTF-16 LE or BE by BOM, anything else as lossy UTF-8.
pub(crate) fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) { return String::from_utf8_lossy(rest).into_owned(); }
    let utf16 = |rest: &[u8], le: bool| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) { return utf16(rest, true); }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) { return utf16(rest, false); }
    String::from_utf8_lossy(bytes).into_owned()
}

/// Read a text file no larger than `max` bytes. Err holds a sentence for a Problem.
pub(crate) fn read_text(path: &Path, max: u64) -> std::result::Result<String, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match std::fs::metadata(path) {
        Ok(m) if m.len() > max => return Err(format!("{name} is too large to read ({} MB)", m.len() / 1_048_576)),
        Err(e) => return Err(format!("Couldn't read {name}: {}", crate::error::io_text(&e))),
        _ => {}
    }
    std::fs::read(path).map(|b| decode(&b)).map_err(|e| format!("Couldn't read {name}: {}", crate::error::io_text(&e)))
}

// ── the ini parser ──

#[derive(Debug, Default)]
pub(crate) struct Line { pub(crate) lkey: String, pub(crate) value: Option<String> }

#[derive(Debug, Default)]
pub(crate) struct Sec { pub(crate) name: String, pub(crate) lower: String, pub(crate) lines: Vec<Line> }

impl Sec {
    pub(crate) fn get<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.lines.iter().filter(move |l| l.lkey == key).filter_map(|l| l.value.as_deref())
    }
    pub(crate) fn first<'a>(&'a self, key: &'a str) -> Option<&'a str> { self.get(key).next() }
}

#[derive(Debug, Default)]
pub(crate) struct Ini { pub(crate) sections: Vec<Sec> }

/// Parse 3DMigoto ini text. Section names are compared case-insensitively, `;` starts a comment line (`#` does not),
/// a line splits on its first `=`, lines before any section go to a section named "".
pub(crate) fn parse(text: &str) -> Ini {
    let mut ini = Ini { sections: vec![Sec::default()] };
    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with(';') || crate::live::is_list(line) { continue; }
        if let Some(rest) = line.strip_prefix('[') {
            let name = rest.find(']').map(|i| &rest[..i]).unwrap_or(rest).trim().to_string();
            ini.sections.push(Sec { lower: name.to_lowercase(), name, lines: Vec::new() });
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some((k, v)) => (k.trim(), Some(v.trim().to_string())),
            None => (line, None),
        };
        if let Some(sec) = ini.sections.last_mut() {
            sec.lines.push(Line { lkey: key.to_lowercase(), value });
        }
    }
    ini
}

/// A `hash =` value as 8 (or 16, for shaders) lowercase hex digits without 0x; None when it isn't one.
fn norm_hash(v: &str) -> Option<String> {
    let v = v.trim().trim_matches('"');
    let v = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")).unwrap_or(v).to_ascii_lowercase();
    if v.is_empty() || v.len() > 16 || !v.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
    Some(if v.len() < 8 { format!("{v:0>8}") } else { v })
}

fn is_override(lower: &str) -> bool { lower.starts_with("textureoverride") || lower.starts_with("shaderoverride") }

/// The cheap part of one ini that the scan needs. `hashes` is (section, hash, does something, the part it takes).
#[derive(Debug, Default)]
struct IniFacts { has_keys: bool, hashes: Vec<(String, String, bool, Span)>, namespace: Option<String>, calls: Vec<String>, draws: Vec<(String, String)>, swaps: Vec<String>, meshes: u32, fixed: bool }

/// An override that only names a hash (and how it matches) changes nothing in game. Some mods carry a block of them
/// for other characters, which would otherwise look like conflicts with every mod that has the same block.
fn does_something(s: &Sec) -> bool {
    s.lines.iter().any(|l| !(l.lkey == "hash" || l.lkey.starts_with("match_") || l.lkey == "filter_index" || l.lkey == "allow_duplicate_hash"))
}

/// What a section puts on screen itself: (draws a mesh, swaps a texture). A merged ini keeps both in command lists, so the
/// ones it runs count too. Only hiding a mesh (`handling = skip`, `ib = null`) isn't drawing it.
fn puts_on_screen<'a>(s: &'a Sec, lists: &HashMap<&'a str, &'a Sec>, seen: &mut HashSet<&'a str>) -> (bool, bool) {
    let digit_after = |k: &str, p: &str| k.strip_prefix(p).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    let (mut draws, mut swaps) = (false, false);
    for l in &s.lines {
        let Some(v) = l.value.as_deref().map(str::trim).filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("null")) else { continue };
        let k = l.lkey.as_str();
        if k == "ib" || digit_after(k, "vb") || matches!(k, "draw" | "drawindexed" | "drawinstanced" | "drawindexedinstanced") { draws = true; }
        else if k == "this" || digit_after(k, "ps-t") { swaps = true; }
        else if matches!(k, "run" | "pre run" | "post run") {
            let Some((&name, &list)) = lists.get_key_value(v.to_lowercase().as_str()) else { continue };
            if seen.insert(name) { let (d, t) = puts_on_screen(list, lists, seen); draws |= d; swaps |= t; }
        }
        if draws && swaps { break; }
    }
    (draws, swaps)
}

fn facts_of(ini: &Ini) -> IniFacts {
    let mut f = IniFacts { namespace: namespace_of(ini), calls: namespace_refs(ini, false).into_iter().map(|(ns, _)| norm_ns(&ns)).collect(), ..Default::default() };
    let lists: HashMap<&str, &Sec> = ini.sections.iter().filter(|s| s.lower.starts_with("commandlist")).map(|s| (s.lower.as_str(), s)).collect();
    for s in &ini.sections {
        if s.lower.starts_with("key") && s.first("key").is_some_and(|k| !k.is_empty()) { f.has_keys = true; }
        if s.lower.starts_with("resource") && s.first("filename").is_some_and(|n| [".ib", ".vb", ".buf"].iter().any(|x| n.trim().to_ascii_lowercase().ends_with(x))) { f.meshes += 1; }
        if is_override(&s.lower) {
            let live = does_something(s);
            // one that isn't a plain number ("> 100") can take any
            let number = |k| s.first(k).and_then(|v| v.trim().parse().ok());
            let span = Span { first: number("match_first_index"), count: number("match_index_count") };
            for h in s.get("hash").filter_map(norm_hash) { f.hashes.push((s.name.clone(), h, live, span)); }
        }
        // a shader is no mesh: many things on screen are drawn with the same one
        if s.lower.starts_with("textureoverride") {
            let Some(h) = s.get("hash").find_map(norm_hash) else { continue };
            match puts_on_screen(s, &lists, &mut HashSet::new()) {
                (true, _) => f.draws.push((h, s.first("match_first_index").unwrap_or("").trim().to_string())),
                (false, true) => f.swaps.push(h),
                _ => {}
            }
        }
    }
    f
}

/// The parts of a mod that change each hash: hash -> section names without "TextureOverride" ("ZhuYuan.Body.IB"). For `.pak` sets the files
/// they replace.
fn parts_by_hash(mod_dir: &Path) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (id, name) in crate::paks::checks::names_in(mod_dir) { out.entry(id).or_default().push(name); }
    for (path, _) in mod_inis(mod_dir) {
        let Some(f) = cached_facts(&path) else { continue };
        for (sec, h, live, _) in &f.hashes {
            if !live { continue; }
            let lower = sec.to_ascii_lowercase();
            let name = if lower.starts_with("textureoverride") { &sec["textureoverride".len()..] }
                else if lower.starts_with("shaderoverride") { &sec["shaderoverride".len()..] } else { sec.as_str() };
            let list = out.entry(h.clone()).or_default();
            let name = name.trim().to_string();
            if !list.contains(&name) { list.push(name); }
        }
    }
    out
}

/// Readable names for shared hashes: the section names `parts` gives them, the hash itself when it has none.
fn part_names(parts: &HashMap<String, Vec<String>>, hashes: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for h in hashes {
        // a hash is 8 letters, and the player looks for it. The id of a file in a .pak set says nothing to anybody
        let n = parts.get(h).and_then(|v| v.first()).map(|n| if h.len() > 16 { n.clone() } else { format!("{n} ({h})") }).unwrap_or_else(|| h.clone());
        if !names.contains(&n) { names.push(n); }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names.truncate(40);
    names
}

const QUICK_MAX: u64 = 2 * 1024 * 1024;
pub(crate) const FULL_MAX: u64 = 16 * 1024 * 1024;

type FactsCache = HashMap<PathBuf, (SystemTime, u64, Arc<IniFacts>)>;
static FACTS: LazyLock<Mutex<FactsCache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Facts for one ini file, cached by size and modified time. None for files too large or unreadable.
fn cached_facts(path: &Path) -> Option<Arc<IniFacts>> { facts_at(path, &std::fs::metadata(path).ok()?) }

fn facts_at(path: &Path, meta: &std::fs::Metadata) -> Option<Arc<IniFacts>> {
    facts_seen(path, meta.len(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH))
}

/// `cached_facts` for a file whose size and time are known already: its folder's list has them.
fn facts_seen(path: &Path, len: u64, mtime: SystemTime) -> Option<Arc<IniFacts>> {
    if len > QUICK_MAX { return None; }
    if let Ok(c) = FACTS.lock() {
        if let Some((t, n, f)) = c.get(path) { if *t == mtime && *n == len { return Some(f.clone()); } }
    }
    let text = std::fs::read(path).ok().map(|b| decode(&b))?;
    let f = Arc::new(IniFacts { fixed: text.contains(crate::fixes::MARK), ..facts_of(&parse(&text)) });
    if let Ok(mut c) = FACTS.lock() {
        // a mod turned off or renamed leaves its old paths behind: those go first (every 5000 new files past 20000),
        // then everything
        if c.len() >= 20_000 && c.len() % 5_000 == 0 && !c.contains_key(path) { c.retain(|p, _| p.is_file()); }
        if c.len() > 50_000 { c.clear(); }
        c.insert(path.to_path_buf(), (mtime, len, f.clone()));
    }
    Some(f)
}

/// The .ini files 3DMigoto would load from a mod folder: `*.ini` (not desktop.ini), skipping files and folders named
/// DISABLED* below the mod's own folder. (absolute path, path inside the mod with forward slashes), sorted.
pub(crate) fn mod_inis(dir: &Path) -> Vec<(PathBuf, String)> {
    ini_entries(dir).into_iter().map(|(e, rel)| (e.into_path(), rel)).collect()
}

/// `mod_inis` with the parts that are turned off (files and folders named DISABLED*).
pub(crate) fn mod_inis_off_too(dir: &Path) -> Vec<(PathBuf, String)> {
    inis_where(dir, |_, _| true).into_iter().map(|(e, rel)| (e.into_path(), rel)).collect()
}

fn ini_entries(dir: &Path) -> Vec<(walkdir::DirEntry, String)> { inis_where(dir, loads) }

fn inis_where(dir: &Path, goes: impl Fn(&str, bool) -> bool) -> Vec<(walkdir::DirEntry, String)> { files_where(dir, goes, library::is_ini) }

fn files_where(dir: &Path, goes: impl Fn(&str, bool) -> bool, want: impl Fn(&str) -> bool) -> Vec<(walkdir::DirEntry, String)> {
    let mut out: Vec<(walkdir::DirEntry, String)> = walkdir::WalkDir::new(dir).follow_links(false).max_depth(10).into_iter()
        .filter_entry(|e| e.depth() == 0 || goes(&e.file_name().to_string_lossy(), e.file_type().is_dir()))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && want(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            let rel = e.path().strip_prefix(dir).ok()?;
            let rel = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            Some((e, rel))
        })
        .collect();
    out.sort_by_key(|(_, r)| r.to_lowercase());
    out
}

/// 3DMigoto looks at this file or folder inside a mod.
fn loads(name: &str, dir: bool) -> bool {
    !(library::is_disabled_name(name) || (dir && (name.eq_ignore_ascii_case("ShaderCache") || name == ".git")))
}

/// Read a mod folder's .ini files (skipping DISABLED*.ini and anything under a DISABLED folder) for the scan.
pub fn quick_facts(mod_dir: &Path) -> QuickFacts {
    let all = files_where(mod_dir, loads, |n| library::is_ini(n) || crate::paks::makes_mod(n) || crate::paks::code::guard::is_code(n));
    let code: BTreeSet<String> = all.iter().filter_map(|(_, rel)| crate::paks::code::id_of(rel)).collect();
    let (sets, inis): (Vec<_>, Vec<_>) = all.into_iter().filter(|(e, _)| !crate::paks::code::guard::is_code(&e.file_name().to_string_lossy()))
        .partition(|(e, _)| crate::paks::makes_mod(&e.file_name().to_string_lossy()));
    let facts = add_up(inis.iter().map(|(e, _)| facts_at(e.path(), &e.metadata().ok()?)));
    with_sets(facts, code, sets.iter().filter_map(|(e, _)| { let m = e.metadata().ok()?; Some((e.path(), m.len(), m.modified().ok()?)) }))
}

/// The facts with what a mod's `.pak` sets replace. `code`: and the programs it brings (paks/code.rs), by their places.
fn with_sets<'a>(mut f: QuickFacts, code: BTreeSet<String>, sets: impl Iterator<Item = (&'a Path, u64, std::time::SystemTime)>) -> QuickFacts {
    let (mut main, mut needs) = (BTreeSet::new(), BTreeSet::new());
    let mut count: std::collections::HashSet<PathBuf> = code.iter().map(PathBuf::from).collect();
    // the same program twice is another version of it (library::parts::same_look)
    let swaps: Vec<String> = code.iter().cloned().collect();
    let mut ids = code;
    for (p, len, time) in sets {
        count.insert(p.with_extension(""));
        let c = crate::paks::contents(p, len, time);
        ids.extend(c.ids.iter().cloned());
        main.extend(crate::paks::checks::purpose(p, &c));
        needs.extend(c.inside.needs.iter().cloned());
    }
    needs.retain(|n: &String| !ids.iter().any(|i: &String| i.starts_with(n.as_str())));
    // an ini beside them is the mod's own settings file, which the game never sees as one of its mods' inis
    let spans = ids.iter().map(|i| (i.clone(), BTreeSet::from([Span::default()]))).collect();
    if !count.is_empty() { f = QuickFacts { ini_count: count.len() as u32, spans, active: ids.into_iter().collect(), main: main.into_iter().collect(), needs: needs.into_iter().collect(), swaps, paks: true, ..Default::default() }; }
    f
}

/// `quick_facts` of a folder that was read already.
pub(crate) fn quick_facts_in(here: &Listing) -> QuickFacts {
    let (mut inis, mut sets, mut code) = (Vec::new(), Vec::new(), BTreeSet::new());
    here.files(10, &|s| loads(&s.name, s.kind == Kind::Dir), &mut |rel, _, s| if library::is_ini(&s.name) { inis.push(s) } else if crate::paks::makes_mod(&s.name) { sets.push(s) } else { code.extend(crate::paks::code::id_of(&rel)) });
    with_sets(add_up(inis.into_iter().map(|s| facts_seen(&s.path, s.len, s.time))), code, sets.into_iter().map(|s| (s.path.as_path(), s.len, s.time)))
}

/// The facts of each ini of a mod (None: too large or unreadable, which still counts as an ini) as the mod's.
fn add_up(inis: impl Iterator<Item = Option<Arc<IniFacts>>>) -> QuickFacts {
    let (mut hashes, mut active) = (BTreeSet::new(), BTreeSet::new());
    let (mut draws, mut swaps) = (BTreeSet::new(), BTreeSet::new());
    let (mut ini_count, mut has_keys, mut fixed, mut meshes) = (0, false, false, 0);
    let mut spans = Spans::new();
    let (mut spaces, mut calls) = (BTreeSet::new(), BTreeSet::new());
    for f in inis {
        ini_count += 1;
        let Some(f) = f else { continue };
        spaces.extend(f.namespace.clone());
        calls.extend(f.calls.iter().cloned());
        has_keys |= f.has_keys;
        fixed |= f.fixed;
        meshes += f.meshes;
        hashes.extend(f.hashes.iter().map(|(_, h, ..)| h.clone()));
        for (_, h, _, span) in f.hashes.iter().filter(|(_, _, live, _)| *live) {
            active.insert(h.clone());
            spans.entry(h.clone()).or_default().insert(*span);
        }
        draws.extend(f.draws.iter().cloned());
        swaps.extend(f.swaps.iter().cloned());
    }
    for s in &spaces { calls.remove(&norm_ns(s)); }
    QuickFacts {
        ini_count, has_keys, hashes: hashes.into_iter().collect(), active: active.into_iter().collect(), spans,
        draws: draws.into_iter().collect(), swaps: swaps.into_iter().collect(), meshes, fixed, spaces: spaces.into_iter().collect(), calls: calls.into_iter().collect(), ..Default::default()
    }
}

/// `f` for every item, in order, on a few threads when there are many: reading a mod's folder takes a millisecond or
/// two, and some answers need every mod's.
pub(crate) fn spread<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, usize::from).min(8);
    if items.len() < 16 || threads < 2 { return items.iter().map(f).collect(); }
    let f = &f;
    std::thread::scope(|s| {
        let parts: Vec<_> = items.chunks(items.len().div_ceil(threads)).map(|c| s.spawn(move || c.iter().map(f).collect::<Vec<R>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

/// `spread` over things a player knows (mods), a few dozen at a time so a job says how far it is in between. All of
/// them about as many, so there is no short rest that would be read one by one.
pub(crate) fn spread_counted<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = Vec::with_capacity(items.len());
    for some in items.chunks(items.len().div_ceil(items.len().div_ceil(64).max(1)).max(1)) {
        crate::progress::count(out.len(), items.len());
        out.extend(spread(some, &f));
    }
    crate::progress::count(out.len(), items.len());
    out
}

/// `quick_facts` for many mods.
pub fn quick_facts_all(dirs: &[&Path]) -> Vec<QuickFacts> { spread_counted(dirs, |d| quick_facts(d)) }

// ── readable key names ──

fn vk_name(code: u32) -> Option<String> {
    Some(match code {
        0x01 => "Left click".into(), 0x02 => "Right click".into(), 0x04 => "Middle click".into(),
        0x05 => "Mouse 4".into(), 0x06 => "Mouse 5".into(),
        0x08 => "Backspace".into(), 0x09 => "Tab".into(), 0x0D => "Enter".into(), 0x10 => "Shift".into(), 0x11 => "Ctrl".into(),
        0x12 => "Alt".into(), 0x14 => "Caps Lock".into(), 0x1B => "Esc".into(), 0x20 => "Space".into(),
        0x21 => "Page Up".into(), 0x22 => "Page Down".into(), 0x23 => "End".into(), 0x24 => "Home".into(),
        0x25 => "Left".into(), 0x26 => "Up".into(), 0x27 => "Right".into(), 0x28 => "Down".into(),
        0x2D => "Ins".into(), 0x2E => "Del".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(code)?.to_string(),
        0x60..=0x69 => format!("Num {}", code - 0x60),
        0x6A => "Num *".into(), 0x6B => "Num +".into(), 0x6D => "Num -".into(), 0x6E => "Num .".into(), 0x6F => "Num /".into(),
        0x70..=0x87 => format!("F{}", code - 0x6F),
        0xBA => ";".into(), 0xBB => "=".into(), 0xBC => ",".into(), 0xBD => "-".into(), 0xBE => ".".into(), 0xBF => "/".into(),
        0xC0 => "`".into(), 0xDB => "[".into(), 0xDC => "\\".into(), 0xDD => "]".into(), 0xDE => "'".into(),
        0xA0 => "Left Shift".into(), 0xA1 => "Right Shift".into(), 0xA2 => "Left Ctrl".into(), 0xA3 => "Right Ctrl".into(),
        0xA4 => "Left Alt".into(), 0xA5 => "Right Alt".into(),
        // Windows' own gamepad key codes
        0xC3 => "Pad A".into(), 0xC4 => "Pad B".into(), 0xC5 => "Pad X".into(), 0xC6 => "Pad Y".into(),
        0xC7 => "Pad RB".into(), 0xC8 => "Pad LB".into(), 0xC9 => "Pad LT".into(), 0xCA => "Pad RT".into(),
        0xCB => "Pad Up".into(), 0xCC => "Pad Down".into(), 0xCD => "Pad Left".into(), 0xCE => "Pad Right".into(),
        0xCF => "Pad Start".into(), 0xD0 => "Pad Back".into(), 0xD1 => "Pad LS".into(), 0xD2 => "Pad RS".into(),
        _ => return None,
    })
}

/// "VK_UP" -> "Up", "NUMPAD1" -> "Num 1", "0x41" -> "A", "XB_LEFT_TRIGGER" -> "Pad LT", "x" -> "X".
fn key_label(token: &str) -> String {
    let t = token.trim();
    let up = t.to_ascii_uppercase();
    // controller buttons
    for (prefix, pad) in [("XB2_", "Pad 2 "), ("XB_", "Pad ")] {
        if let Some(b) = up.strip_prefix(prefix) {
            let name = match b {
                "LEFT_TRIGGER" => "LT", "RIGHT_TRIGGER" => "RT", "LEFT_SHOULDER" => "LB", "RIGHT_SHOULDER" => "RB",
                "LEFT_THUMB" => "LS", "RIGHT_THUMB" => "RS", "DPAD_UP" => "Up", "DPAD_DOWN" => "Down",
                "DPAD_LEFT" => "Left", "DPAD_RIGHT" => "Right", "START" => "Start", "BACK" => "Back", "GUIDE" => "Guide",
                other => return format!("{pad}{}", title_words(other)),
            };
            return format!("{pad}{name}");
        }
    }
    if let Some(hex) = up.strip_prefix("0X") {
        if let Ok(code) = u32::from_str_radix(hex, 16) {
            return vk_name(code).unwrap_or_else(|| format!("Key {t}"));
        }
    }
    let name = up.strip_prefix("VK_").unwrap_or(&up);
    if name.chars().count() == 1 { return name.to_string(); }
    if let Some(n) = name.strip_prefix("NUMPAD") { if n.len() == 1 { return format!("Num {n}"); } }
    if let Some(n) = name.strip_prefix('F') { if n.parse::<u32>().is_ok_and(|n| (1..=24).contains(&n)) { return name.to_string(); } }
    // punctuation is named as this keyboard prints it
    if let Some(printed) = crate::keys::printed(name) { return printed; }
    let fixed = match name {
        "UP" => "Up", "DOWN" => "Down", "LEFT" => "Left", "RIGHT" => "Right",
        "OEM_1" => ";", "OEM_2" => "/", "OEM_3" => "`", "OEM_4" => "[", "OEM_5" => "\\", "OEM_6" => "]", "OEM_7" => "'",
        "OEM_PLUS" => "=", "OEM_MINUS" => "-", "OEM_COMMA" => ",", "OEM_PERIOD" => ".",
        "MULTIPLY" => "Num *", "ADD" => "Num +", "SUBTRACT" => "Num -", "DIVIDE" => "Num /", "DECIMAL" => "Num .",
        "OEM_102" => "\\", "OEM_8" => "`", "PAUSE" => "Pause", "SCROLL" => "Scroll Lock", "NUMLOCK" => "Num Lock", "APPS" => "Menu key",
        "SNAPSHOT" => "Print Screen", "CLEAR" => "Clear",
        "SPACE" => "Space", "RETURN" | "ENTER" => "Enter", "BACK" | "BACKSPACE" => "Backspace", "TAB" => "Tab",
        "ESCAPE" | "ESC" => "Esc", "PRIOR" | "PAGEUP" => "Page Up", "NEXT" | "PAGEDOWN" => "Page Down",
        "HOME" => "Home", "END" => "End", "INSERT" => "Ins", "DELETE" => "Del", "CAPITAL" => "Caps Lock",
        "LBUTTON" => "Left click", "RBUTTON" => "Right click", "MBUTTON" => "Middle click",
        "XBUTTON1" => "Mouse 4", "XBUTTON2" => "Mouse 5",
        "LCONTROL" => "Left Ctrl", "RCONTROL" => "Right Ctrl", "LSHIFT" => "Left Shift", "RSHIFT" => "Right Shift",
        "LMENU" => "Left Alt", "RMENU" => "Right Alt", "CONTROL" => "Ctrl", "MENU" => "Alt", "SHIFT" => "Shift",
        "LCTRL" => "Left Ctrl", "RCTRL" => "Right Ctrl", "LALT" => "Left Alt", "RALT" => "Right Alt", "CTRL" => "Ctrl",
        "ALT" => "Alt", "LWIN" => "Left Win", "RWIN" => "Right Win",
        _ => return title_words(name),
    };
    fixed.to_string()
}

/// "SOME_NAME" -> "Some name".
fn title_words(s: &str) -> String {
    let words = s.split('_').filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect::<Vec<_>>().join(" ");
    let mut c = words.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
}

/// A binding as people read it: "ctrl alt VK_UP" -> "Ctrl+Alt+Up", "no_modifiers x" -> "X".
pub(crate) fn binding_label(binding: &str) -> String {
    let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
    let mut keys = Vec::new();
    for tok in binding.split_whitespace() {
        match tok.to_ascii_lowercase().as_str() {
            "ctrl" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            "windows" => win = true,
            t if t.starts_with("no_") => {}
            _ => keys.push(key_label(tok)),
        }
    }
    let mut parts: Vec<String> = Vec::new();
    if ctrl { parts.push("Ctrl".into()); }
    if alt { parts.push("Alt".into()); }
    if shift { parts.push("Shift".into()); }
    if win { parts.push("Win".into()); }
    parts.extend(keys);
    parts.join("+")
}

// ── numbers like 3DMigoto prints them (%.9g) ──

/// Format a value like C's `%.9g`: "1", "0.5", "-2", "1e+10".
pub(crate) fn format_g9(v: f64) -> String {
    if !v.is_finite() { return v.to_string(); }
    if v == 0.0 { return "0".into(); }
    let sci = format!("{v:.8e}");
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() }
    };
    if !(-4..9).contains(&exp) {
        format!("{}e{}{:02}", trim(mant), if exp < 0 { '-' } else { '+' }, exp.abs())
    } else {
        trim(&format!("{:.*}", (8 - exp).max(0) as usize, v))
    }
}

/// A value normalised for comparing and saving: numbers as %.9g, anything else trimmed as is.
pub(crate) fn norm_value(v: &str) -> String {
    let t = v.trim();
    t.parse::<f64>().map(format_g9).unwrap_or_else(|_| t.to_string())
}

// ── labels for variables ──

fn sentence(words: &[String]) -> String {
    let s = words.iter().filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect::<Vec<_>>().join(" ");
    let mut c = s.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
}

/// "swapvar" -> "Swap", "jacket_off" -> "Jacket off".
pub(crate) fn var_label(var: &str) -> String {
    let mut v = var.trim_start_matches('$').to_lowercase();
    if v.len() > 3 && v.ends_with("var") { v.truncate(v.len() - 3); }
    let words: Vec<String> = v.split(['_', '-', ' ']).map(String::from).collect();
    let s = sentence(&words);
    if s.is_empty() { var.to_string() } else { s }
}

/// "KeyJacket" -> "Jacket", "KeyToggleCoat" -> "Toggle coat", "Key_hat_2" -> "Hat 2".
pub(crate) fn section_label(section: &str) -> String {
    let rest = if section.len() >= 3 && section[..3].eq_ignore_ascii_case("key") { &section[3..] } else { section };
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for ch in rest.chars() {
        if matches!(ch, '_' | '-' | ' ' | '.') {
            if !cur.is_empty() { words.push(std::mem::take(&mut cur)); }
        } else {
            let boundary = prev.is_some_and(|p| (p.is_lowercase() && ch.is_uppercase()) || (p.is_alphabetic() != ch.is_alphabetic()));
            if boundary && !cur.is_empty() { words.push(std::mem::take(&mut cur)); }
            cur.push(ch);
        }
        prev = Some(ch);
    }
    if !cur.is_empty() { words.push(cur); }
    sentence(&words)
}

/// A name that says nothing about what the option does ("Swap", "1", "Swap 2").
pub(crate) fn generic_label(label: &str) -> bool {
    let l = label.to_lowercase();
    let base = l.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
    base.is_empty() || matches!(base, "swap" | "var" | "toggle" | "cycle" | "key" | "switch" | "change" | "option")
}

// ── d3dx_user.ini ──

static USER_INI_LOCK: Mutex<()> = Mutex::new(());

fn user_ini_path(importer_dir: &Path) -> PathBuf { importer_dir.join("d3dx_user.ini") }

/// Each importer folder's Mods folder as 3DMigoto names it in d3dx_user.ini: its path from the importer folder,
/// lowercased ("mods" in the usual layout). `games::importer_dir` notes it; "mods" until then.
static MODS_NAMES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn norm_dir(p: &Path) -> String { p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase() }

/// Note where a game's Mods folder is, so saved values use the name 3DMigoto gives it. A Mods folder outside the
/// importer folder keeps "mods" (3DMigoto loads the folders d3dx.ini includes, which sit beside it).
pub(crate) fn note_mods_dir(importer_dir: &Path, mods_dir: &Path) {
    let (imp, mods) = (norm_dir(importer_dir), norm_dir(mods_dir));
    let name = mods.strip_prefix(&format!("{imp}\\")).filter(|r| !r.is_empty()).unwrap_or("mods").to_string();
    if let Ok(mut m) = MODS_NAMES.lock() { m.insert(imp, name); }
}

/// The Mods folder's name under an importer folder, as noted (`note_mods_dir`).
fn mods_name(importer_dir: &Path) -> Option<String> {
    MODS_NAMES.lock().ok().and_then(|m| m.get(&norm_dir(importer_dir)).cloned())
}

/// The namespace 3DMigoto gives a mod folder: `<Mods folder>\<rel>`, lowercased with backslashes (`mods\<rel>` in
/// the usual layout).
fn mod_namespace(importer_dir: &Path, mod_rel: &str) -> String {
    let mods = mods_name(importer_dir).unwrap_or_else(|| "mods".into());
    let rel = mod_rel.replace('/', "\\");
    format!("{mods}\\{}", rel.trim_matches('\\').to_lowercase())
}

/// What a mod's inis keep between games (`global persist`), with the value it starts with, and the namespace each has in d3dx_user.ini.
/// Without the inis that name a namespace of their own: that name says nothing about the mod.
pub(crate) fn kept_options(importer_dir: &Path, mod_rel: &str, mod_dir: &Path) -> Vec<(VarValue, String)> {
    let ns = mod_namespace(importer_dir, mod_rel);
    let plain = |s: &str| !s.contains(|c: char| c.is_control() || c == '=' || c == ';');
    read_mod(mod_dir).into_iter().filter_map(|m| m.parsed.ok().filter(|i| namespace_of(i).is_none()).map(|i| (m.rel, i))).flat_map(|(rel, i)| {
        let full = format!("{ns}\\{}", rel.replace('/', "\\").to_lowercase());
        let fits = plain(&full);
        declared_vars(&i).into_iter().filter(move |(var, keeps, _)| *keeps && fits && var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .map(move |(var, _, start)| (VarValue { ini: rel.clone(), var, value: start.unwrap_or_else(|| "0".into()) }, full.clone())).collect::<Vec<_>>()
    }).collect()
}

/// The namespace d3dx_user.ini has for one ini of a mod.
pub(crate) fn option_space(importer_dir: &Path, mod_rel: &str, ini: &str) -> String {
    format!("{}\\{}", mod_namespace(importer_dir, mod_rel), ini.replace('/', "\\").trim_matches('\\').to_lowercase())
}

/// Another number whenever one of the mod's inis changed, came or went.
pub(crate) fn inis_stamp(mod_dir: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (e, rel) in ini_entries(mod_dir) { rel.hash(&mut h); if let Ok(m) = e.metadata() { m.len().hash(&mut h); m.modified().ok().hash(&mut h); } }
    h.finish()
}

/// How d3dx_user.ini's bytes became text, so they go back the same way and every line gachamod didn't change keeps
/// its bytes: UTF-8 with or without a BOM, UTF-16 by its BOM, or other bytes (an ANSI code page) one char each.
#[derive(Debug, Clone, Copy, PartialEq)]
enum UserEnc { Utf8, Utf8Bom, Utf16Le, Utf16Be, Bytes, BytesBom }

struct UserIni { enc: UserEnc, lines: Vec<String>, nl: &'static str, exact: bool }

impl UserIni {
    fn read(path: &Path) -> Result<Option<UserIni>> {
        Ok(crate::xxmi::read_there(path)?.map(|b| UserIni::from_bytes(&b)))
    }

    fn from_bytes(bytes: &[u8]) -> UserIni {
        let one_each = |b: &[u8]| b.iter().map(|&c| c as char).collect::<String>();
        let (enc, text) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            match std::str::from_utf8(rest) { Ok(t) => (UserEnc::Utf8Bom, t.to_string()), Err(_) => (UserEnc::BytesBom, one_each(rest)) }
        } else if bytes.starts_with(&[0xFF, 0xFE]) {
            (UserEnc::Utf16Le, decode(bytes))
        } else if bytes.starts_with(&[0xFE, 0xFF]) {
            (UserEnc::Utf16Be, decode(bytes))
        } else {
            match std::str::from_utf8(bytes) { Ok(t) => (UserEnc::Utf8, t.to_string()), Err(_) => (UserEnc::Bytes, one_each(bytes)) }
        };
        let nl = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
        let mut ini = UserIni { enc, lines: text.split_inclusive('\n').map(String::from).collect(), nl, exact: true };
        // only UTF-16 can fail to come back the same (an odd byte, half a character)
        if matches!(enc, UserEnc::Utf16Le | UserEnc::Utf16Be) { ini.exact = ini.bytes() == bytes; }
        ini
    }

    fn empty() -> UserIni { UserIni { enc: UserEnc::Utf8, lines: vec!["[Constants]\r\n".into()], nl: "\r\n", exact: true } }

    /// The file's bytes, in the encoding it was read in. A new character that a code page file can't hold in one
    /// byte goes in as UTF-8.
    fn bytes(&self) -> Vec<u8> {
        let text: String = self.lines.concat();
        let one_each = |t: &str| {
            let mut out = Vec::with_capacity(t.len());
            for c in t.chars() {
                if (c as u32) < 256 { out.push(c as u32 as u8) } else { out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()) }
            }
            out
        };
        match self.enc {
            UserEnc::Utf8 => text.into_bytes(),
            UserEnc::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
            UserEnc::Utf16Le => [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(|u| u.to_le_bytes())).collect(),
            UserEnc::Utf16Be => [0xFE, 0xFF].into_iter().chain(text.encode_utf16().flat_map(|u| u.to_be_bytes())).collect(),
            UserEnc::Bytes => one_each(&text),
            UserEnc::BytesBom => [&[0xEF, 0xBB, 0xBF][..], &one_each(&text)[..]].concat(),
        }
    }

    /// Insert lines at the end of the [Constants] section (made when missing).
    fn insert(&mut self, new: Vec<String>) {
        if new.is_empty() { return; }
        if let Some(last) = self.lines.last_mut() { if !last.ends_with('\n') { last.push_str(self.nl); } }
        let start = self.lines.iter().position(|l| l.trim().eq_ignore_ascii_case("[constants]"));
        let at = match start {
            Some(s) => {
                let end = self.lines[s + 1..].iter().position(|l| l.trim_start().starts_with('[')).map(|i| s + 1 + i).unwrap_or(self.lines.len());
                // after the section's last line that isn't blank
                let mut at = end;
                while at > s + 1 && self.lines[at - 1].trim().is_empty() { at -= 1; }
                at
            }
            None => { self.lines.push(format!("[Constants]{}", self.nl)); self.lines.len() }
        };
        let nl = self.nl;
        self.lines.splice(at..at, new.into_iter().map(|l| format!("{l}{nl}")));
    }
}

/// `$\<name> = <value>` -> (name lowercased, value), for the saved-variable lines.
fn var_line(line: &str) -> Option<(String, String)> {
    let t = line.trim();
    let rest = t.strip_prefix("$\\")?;
    let (name, value) = rest.split_once('=')?;
    Some((name.trim().to_lowercase(), value.trim().to_string()))
}


/// Rename with three retries 150 ms apart for files that are briefly in use (os error 5 or 32). Like `fs::rename` it
/// replaces a file at `to`, so a caller that must not overwrite one checks first.
pub(crate) fn rename_retry(from: &Path, to: &Path) -> Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && tries < 3 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            Err(e) => {
                if matches!(e.raw_os_error(), Some(5 | 32)) {
                    let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    return Err(Error::Conflict(format!("Windows wouldn't let gachamod change \"{name}\". Close the game or any program using it, then try again")));
                }
                return Err(e.into());
            }
        }
    }
}

/// Save d3dx_user.ini: a copy from before gachamod's first write, then `xxmi::write_atomic`. A file whose text can't
/// be written back as it was is left alone.
fn write_user_ini(path: &Path, ini: &UserIni) -> Result<()> {
    if !ini.exact { return Err(Error::Invalid("d3dx_user.ini has text gachamod can't keep exactly, so it left the file alone".into())); }
    crate::xxmi::backup_once(path)?;
    crate::xxmi::write_atomic(path, &ini.bytes())
}

/// A filename a mod's ini gives that doesn't hang off the mod's folder: rooted (`\x`, `\\host\share`, `\\?\`), with
/// a drive (`C:\x`, `C:x`) or a stream (`a.dds:x`).
pub(crate) fn rooted(rel: &str) -> bool { rel.starts_with(['\\', '/']) || rel.contains(':') }

/// Does `rel` (backslashes) exist under `base`? Windows is case-insensitive already; elsewhere compare names.
fn exists_ci(base: &Path, rel: &str) -> bool { find_ci(base, rel).is_some() }

/// The path `rel` names from `base`, matching each part in any case (3DMigoto runs on Windows). None when missing,
/// and None without touching the disk when `rel` is rooted, has a drive or names a network share (`\\host\share`
/// would make Windows connect to that host).
pub(crate) fn find_ci(base: &Path, rel: &str) -> Option<PathBuf> {
    if rooted(rel) { return None; }
    let direct = base.join(rel.replace('\\', "/"));
    if direct.exists() { return Some(direct); }
    // Windows has already looked in any case. An ini can name thousands of files that aren't there, and listing every
    // folder on the way for each took half a minute
    if cfg!(windows) { return None; }
    let mut cur = base.to_path_buf();
    for part in rel.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." { cur.pop(); continue; }
        let next = std::fs::read_dir(&cur).ok().and_then(|rd| rd.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part)))?;
        cur = next.path();
    }
    cur.exists().then_some(cur)
}

/// d3dx_user.ini's saved-value lines as (name lowercased, value), read once for many mods (`user_vars_in`).
#[derive(Debug, Default)]
pub struct UserVarLines(Vec<(String, String)>);

/// Read d3dx_user.ini's saved-value lines. Empty when the file isn't there.
pub fn read_user_vars(importer_dir: &Path) -> Result<UserVarLines> {
    let Some(ini) = UserIni::read(&user_ini_path(importer_dir))? else { return Ok(UserVarLines::default()) };
    Ok(UserVarLines(ini.lines.iter().filter_map(|l| var_line(l)).collect()))
}

/// The saved values for the mod folder at `mod_rel` among lines read with `read_user_vars`.
pub fn user_vars_in(lines: &UserVarLines, importer_dir: &Path, mod_rel: &str) -> Vec<VarValue> {
    if lines.0.is_empty() { return Vec::new(); }
    let prefix = format!("{}\\", mod_namespace(importer_dir, mod_rel));
    let mod_dir = importer_dir.join(mods_name(importer_dir).as_deref().unwrap_or("Mods")).join(mod_rel);
    let mut mod_exists = None;
    let mut out = Vec::new();
    for (name, value) in &lines.0 {
        let Some(rest) = name.strip_prefix(&prefix) else { continue };
        let Some((ini_path, var)) = rest.rsplit_once('\\') else { continue };
        if !ini_path.ends_with(".ini") || var.is_empty() { continue; }
        // "a" vs "a/b": a line for a nested mod also starts with the outer mod's prefix. Keep it only when the ini
        // is really in this mod (when the folder is there to check).
        if ini_path.contains('\\') && *mod_exists.get_or_insert_with(|| mod_dir.is_dir()) && !exists_ci(&mod_dir, ini_path) { continue; }
        out.push(VarValue { ini: ini_path.replace('\\', "/"), var: var.to_string(), value: value.clone() });
    }
    out
}

/// The saved values in d3dx_user.ini for the mod folder at `mod_rel` (path from Mods, forward slashes, as it is now).
pub fn user_vars(importer_dir: &Path, mod_rel: &str) -> Result<Vec<VarValue>> {
    Ok(user_vars_in(&read_user_vars(importer_dir)?, importer_dir, mod_rel))
}

/// What each option of a mod starts with, by its ini and name in small letters.
pub(crate) fn starts_of(mod_dir: &Path) -> HashMap<(String, String), String> {
    let mut starts = HashMap::new();
    for m in read_mod(mod_dir) {
        let Ok(ini) = &m.parsed else { continue };
        for (var, _, default) in declared_vars(ini) {
            if let Some(d) = default { starts.insert((m.rel.to_lowercase(), var.to_lowercase()), d); }
        }
    }
    starts
}

/// `waiting` without the values the player set again while they waited: the game saved something that is neither the
/// waiting value nor the one the mod starts with.
pub(crate) fn without_newer(importer_dir: &Path, mod_rel: &str, mod_dir: &Path, waiting: Vec<VarValue>) -> Vec<VarValue> {
    let saved = user_vars(importer_dir, mod_rel).unwrap_or_default();
    if saved.is_empty() { return waiting; }
    let starts = starts_of(mod_dir);
    waiting.into_iter().filter(|w| {
        let Some(s) = saved.iter().find(|s| s.ini.eq_ignore_ascii_case(&w.ini) && s.var.eq_ignore_ascii_case(&w.var)) else { return true };
        let start = starts.get(&(w.ini.to_lowercase(), w.var.to_lowercase()));
        norm_value(&s.value) == norm_value(&w.value) || start.is_none_or(|d| norm_value(&s.value) == *d)
    }).collect()
}

/// Write values for the mod folder at `mod_rel` into d3dx_user.ini (replacing that mod's lines for those vars).
/// Callers check the game is closed first.
pub fn set_user_vars(importer_dir: &Path, mod_rel: &str, values: &[VarValue]) -> Result<()> {
    set_user_vars_many(importer_dir, &[(mod_rel, values)])
}

/// `set_user_vars` for many mod folders at once: one read and at most one write of d3dx_user.ini.
/// Callers check the game is closed first.
pub fn set_user_vars_many(importer_dir: &Path, mods: &[(&str, &[VarValue])]) -> Result<()> {
    if mods.iter().all(|(_, values)| values.is_empty()) { return Ok(()); }
    let _guard = USER_INI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = user_ini_path(importer_dir);
    let mut ini = UserIni::read(&path)?.unwrap_or_else(UserIni::empty);
    let mut wanted: BTreeMap<String, String> = BTreeMap::new();
    for (mod_rel, values) in mods {
        if values.is_empty() { continue; }
        let ns = mod_namespace(importer_dir, mod_rel);
        for v in *values {
            let ini_rel = v.ini.replace('/', "\\").trim_matches('\\').to_lowercase();
            let var = v.var.trim().trim_start_matches('$').to_lowercase();
            if ini_rel.is_empty() || var.is_empty() { continue; }
            // one line per value: a name or value that would end the line or start another is dropped
            // (values from a shared .gmod file reach here as they were written)
            let value = norm_value(&v.value);
            if !var.chars().all(|c| c.is_alphanumeric() || c == '_') || ini_rel.contains(|c: char| c.is_control() || c == '=')
                || value.contains(char::is_control) { continue; }
            wanted.insert(format!("{ns}\\{ini_rel}\\{var}"), value);
        }
    }
    let mut done = HashSet::new();
    for line in ini.lines.iter_mut() {
        let Some((name, _)) = var_line(line) else { continue };
        if let Some(value) = wanted.get(&name) {
            let end = if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" };
            *line = format!("$\\{name} = {value}{end}");
            done.insert(name);
        }
    }
    let new: Vec<String> = wanted.iter().filter(|(n, _)| !done.contains(*n)).map(|(n, v)| format!("$\\{n} = {v}")).collect();
    ini.insert(new);
    if !path.exists() { if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; } }
    write_user_ini(&path, &ini)
}

/// One saved value by its full name (`gachamod\live\g3`), from d3dx_user.ini.
pub(crate) fn user_value(importer_dir: &Path, name: &str) -> Option<String> {
    let ini = UserIni::read(&user_ini_path(importer_dir)).ok().flatten()?;
    let name = name.to_lowercase();
    ini.lines.iter().filter_map(|l| var_line(l)).find(|(n, _)| *n == name).map(|(_, v)| v)
}

/// Write one saved value by its full name into d3dx_user.ini. Callers check the game is closed first.
pub(crate) fn set_user_value(importer_dir: &Path, name: &str, value: &str) -> Result<()> {
    if name.contains(|c: char| c.is_control() || c == '=') || value.contains(char::is_control) {
        return Err(Error::Invalid("That saved value has a line break in it, so gachamod didn't write it".into()));
    }
    let _guard = USER_INI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = user_ini_path(importer_dir);
    let mut ini = UserIni::read(&path)?.unwrap_or_else(UserIni::empty);
    let name = name.to_lowercase();
    let mut done = false;
    for line in ini.lines.iter_mut() {
        if var_line(line).is_some_and(|(n, _)| n == name) {
            let end = if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" };
            *line = format!("$\\{name} = {value}{end}");
            done = true;
        }
    }
    if !done { ini.insert(vec![format!("$\\{name} = {value}")]); }
    if !path.exists() { if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; } }
    write_user_ini(&path, &ini)
}

/// Saved values whose names start with `prefix` (lowercase, like `modmanageragl\`): (the rest of the name, value).
pub(crate) fn user_values(importer_dir: &Path, prefix: &str) -> Vec<(String, String)> {
    let Some(ini) = UserIni::read(&user_ini_path(importer_dir)).ok().flatten() else { return Vec::new() };
    let prefix = prefix.to_lowercase();
    ini.lines.iter().filter_map(|l| var_line(l)).filter_map(|(n, v)| Some((n.strip_prefix(&prefix)?.to_string(), v))).collect()
}

/// Move saved values from one mod path to another (a mod folder was renamed or moved), so they survive.
pub fn move_user_vars(importer_dir: &Path, from_rel: &str, to_rel: &str) -> Result<()> {
    if from_rel.trim_matches(['/', '\\']).is_empty() { return Ok(()); }
    move_user_prefix(importer_dir, &mod_namespace(importer_dir, from_rel), &mod_namespace(importer_dir, to_rel))
}

/// Move saved values from one namespace to another (`name_1` -> `name`), so they survive a rename.
pub(crate) fn move_user_prefix(importer_dir: &Path, from_ns: &str, to_ns: &str) -> Result<()> {
    let from = format!("{}\\", from_ns.trim_matches('\\').to_lowercase());
    let to = format!("{}\\", to_ns.trim_matches('\\').to_lowercase());
    if from == to || from == "\\" || to == "\\" { return Ok(()); }
    let _guard = USER_INI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = user_ini_path(importer_dir);
    let Some(mut ini) = UserIni::read(&path)? else { return Ok(()) };
    let mut moved: Vec<(usize, String)> = Vec::new();
    for (i, line) in ini.lines.iter().enumerate() {
        if let Some((name, _)) = var_line(line) {
            if let Some(rest) = name.strip_prefix(&from) { moved.push((i, format!("{to}{rest}"))); }
        }
    }
    if moved.is_empty() { return Ok(()); }
    let new_names: HashSet<&str> = moved.iter().map(|(_, n)| n.as_str()).collect();
    let moving: HashSet<usize> = moved.iter().map(|(i, _)| *i).collect();
    // lines already at the new path for the same variables would be duplicates: the moved ones win
    let stale: HashSet<usize> = ini.lines.iter().enumerate()
        .filter(|(i, l)| !moving.contains(i) && var_line(l).is_some_and(|(n, _)| new_names.contains(n.as_str())))
        .map(|(i, _)| i).collect();
    for (i, name) in &moved {
        let line = &ini.lines[*i];
        let value = var_line(line).map(|(_, v)| v).unwrap_or_default();
        let end = if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" };
        ini.lines[*i] = format!("$\\{name} = {value}{end}");
    }
    let mut i = 0;
    ini.lines.retain(|_| { let keep = !stale.contains(&i); i += 1; keep });
    write_user_ini(&path, &ini)
}

// ── a whole mod ──

/// One parsed ini of a mod, with the text (empty when it couldn't be read).
struct ModIni { rel: String, abs: PathBuf, parsed: std::result::Result<Ini, String>, text: String }

fn read_mod(dir: &Path) -> Vec<ModIni> {
    mod_inis(dir).into_iter().map(|(abs, rel)| {
        let (parsed, text) = match read_text(&abs, FULL_MAX) {
            Ok(t) => (Ok(parse(&t)), t),
            Err(e) => (Err(e), String::new()),
        };
        ModIni { rel, abs, parsed, text }
    }).collect()
}

fn problem(kind: &str, severity: &str, ini: Option<&str>, detail: String) -> Problem {
    Problem { kind: kind.into(), detail, ini: ini.map(String::from), severity: severity.into(), fix: None, files: Vec::new() }
}

fn severity_rank(s: &str) -> u8 { match s { "bad" => 0, "warn" => 1, _ => 2 } }

/// Any ini in the folder at all, on or turned off (DISABLED*.ini, *.ini.disabled, or under a DISABLED folder).
fn any_ini_file(dir: &Path) -> bool {
    walkdir::WalkDir::new(dir).follow_links(false).max_depth(10).into_iter().flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        e.file_type().is_file() && n != "desktop.ini" && (n.ends_with(".ini") || library::is_off_ini(&n))
    })
}

/// For each ini, the resource sections something that runs names (lowercased, "resourcefoo"). 3DMigoto loads a
/// resource's file the first time a command uses it, so a `[Resource]` section nothing names never loads and its file
/// isn't needed. The same goes for one named only in a `[CommandList]` nothing runs (exporters leave these for
/// buffers they didn't ship).
/// A plain `ResourceFoo` only reaches `[ResourceFoo]` in its own ini (a mod with a copy of its ini in `Hair/`
/// declares the body's files there without using them); `Resource\namespace\Foo` reaches into another ini, so those
/// count for every ini of the mod. An ini with a `namespace` may have its command lists run from other mods, so all
/// of them count.
fn used_resources(inis: &[ModIni]) -> Vec<HashSet<String>> {
    let split = |t: &str| t.split(|c: char| c.is_whitespace() || "=,()!&|<>+*/;\"".contains(c)).map(str::to_lowercase).collect::<Vec<_>>();
    let line_tokens = |l: &Line| match &l.value { Some(v) => split(&format!("{} {v}", l.lkey)), None => split(&l.lkey) };
    // `CommandList\ns\Run` from any ini of the mod runs [CommandListRun] wherever it is
    let mut shared_runs: HashSet<String> = HashSet::new();
    let mut shared: HashSet<String> = HashSet::new();
    for l in inis.iter().filter_map(|m| m.parsed.as_ref().ok()).flat_map(|ini| ini.sections.iter().flat_map(|s| &s.lines)) {
        for t in line_tokens(l) {
            let Some((head, last)) = t.rsplit_once('\\') else { continue };
            if head.starts_with("commandlist") { shared_runs.insert(format!("commandlist{last}")); }
            if head.starts_with("resource") { shared.insert(format!("resource{last}")); }
        }
    }
    inis.iter().map(|m| {
        let mut set = shared.clone();
        let Ok(ini) = &m.parsed else { return set };
        let by_name: HashMap<&str, &Sec> = ini.sections.iter().map(|s| (s.lower.as_str(), s)).collect();
        let named = namespace_of(ini).is_some();
        let mut todo: Vec<&Sec> = ini.sections.iter()
            .filter(|s| named || !s.lower.starts_with("commandlist") || shared_runs.contains(&s.lower)).collect();
        let mut seen: HashSet<&str> = todo.iter().map(|s| s.lower.as_str()).collect();
        while let Some(s) = todo.pop() {
            for l in &s.lines {
                let runs = l.lkey == "run" || l.lkey.ends_with(" run");
                for t in line_tokens(l) {
                    if t.contains('\\') { continue; }
                    if t.starts_with("resource") { set.insert(t); }
                    else if runs && t.starts_with("commandlist") {
                        if let Some((name, sec)) = by_name.get_key_value(t.as_str()) {
                            if seen.insert(name) { todo.push(sec); }
                        }
                    }
                }
            }
        }
        set
    }).collect()
}

/// Every file in the mod folder (DISABLED folders too) by lowercased name, read once per mod when a file is missing.
fn files_by_name(dir: &Path) -> HashMap<String, Vec<PathBuf>> {
    let mut out: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for e in walkdir::WalkDir::new(dir).follow_links(false).max_depth(10).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        out.entry(e.file_name().to_string_lossy().to_lowercase()).or_default().push(e.into_path());
    }
    out
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    const MAX: u64 = 256 * 1024 * 1024;
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    if ma.len() != mb.len() { return false; }
    ma.len() <= MAX && matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y)
}

/// The copy of a missing file to use instead: the only one, the one whose folder name is closest to the folder the
/// ini asks for ("./Regular/x.buf" finds "RegularRaiden/x.buf"), or the first when every copy is the same file.
/// None when it can't tell which one is meant.
fn pick_copy(wanted: &str, found: &[PathBuf]) -> Option<PathBuf> {
    if found.len() <= 1 { return found.first().cloned(); }
    let w = wanted.replace('\\', "/");
    let want_dir = w.rsplit_once('/').map(|(d, _)| d.rsplit('/').next().unwrap_or(d)).unwrap_or("").to_lowercase();
    if !want_dir.is_empty() && want_dir != "." && want_dir != ".." {
        let score = |p: &PathBuf| {
            let dir = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            dir.chars().zip(want_dir.chars()).take_while(|(a, b)| a == b).count()
        };
        let best = found.iter().map(score).max().unwrap_or(0);
        let top: Vec<&PathBuf> = found.iter().filter(|p| score(p) == best).collect();
        if best >= 3 && top.len() == 1 { return Some(top[0].clone()); }
    }
    found[1..].iter().all(|p| same_bytes(&found[0], p)).then(|| found[0].clone())
}

/// `target` as 3DMigoto reads it from an ini in `base`: "..\RegularRaiden\x.buf". `like` is the line it replaces,
/// whose slashes and leading ".\" are kept.
fn path_from(base: &Path, target: &Path, like: &str) -> Option<String> {
    let b: Vec<_> = base.components().collect();
    let t: Vec<_> = target.components().collect();
    let common = b.iter().zip(&t).take_while(|(x, y)| x == y).count();
    if common == 0 || common == t.len() { return None; }
    let mut parts: Vec<String> = vec!["..".to_string(); b.len() - common];
    parts.extend(t[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    let sep = if like.contains('/') && !like.contains('\\') { "/" } else { "\\" };
    let path = parts.join(sep);
    let dotted = like.starts_with(".\\") || like.starts_with("./");
    Some(if dotted && parts[0] != ".." { format!(".{sep}{path}") } else { path })
}

/// Lexically resolve `.` and `..` (the file may not exist).
pub(crate) fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => { out.pop(); }
            other => out.push(other),
        }
    }
    out
}

/// Inis that draw the same meshes, or swap the same textures, with no match_priority to say which wins. 3DMigoto runs both, so
/// the variants draw over each other. A section that only sets a variable or hides something puts nothing on screen, and
/// doesn't count. Returns groups of ini indexes, each with whether at least one of them draws without an `if` (inis that all
/// check a condition are built to take turns). Two forms of a character can share the index buffer and each have a body of their
/// own, so inis that give vertices to different meshes only aren't variants of one.
fn overlaps(inis: &[ModIni]) -> Vec<(Vec<usize>, bool)> {
    let mut looks: Vec<QuickFacts> = Vec::new();
    let mut bodies: Vec<HashSet<String>> = Vec::new();
    let mut plain: Vec<bool> = Vec::new();
    for m in inis {
        let mut look = QuickFacts::default();
        let mut body = HashSet::new();
        let mut uncond = false;
        if let Ok(ini) = &m.parsed {
            let has_if = |s: &Sec| s.lines.iter().any(|l| l.lkey == "if" || l.lkey.starts_with("if "));
            let by_name: HashMap<&str, &Sec> = ini.sections.iter().map(|s| (s.lower.as_str(), s)).collect();
            for s in ini.sections.iter().filter(|s| s.lower.starts_with("textureoverride")) {
                let Some(hash) = s.get("hash").find_map(norm_hash) else { continue };
                if s.first("vb0").is_some() || s.first("vb2").is_some() { body.insert(hash.clone()); }
                if s.first("match_priority").is_some() { continue; }
                match puts_on_screen(s, &by_name, &mut HashSet::new()) {
                    (true, _) => look.draws.push((hash, s.first("match_first_index").unwrap_or("").trim().to_string())),
                    (false, true) => look.swaps.push(hash),
                    _ => continue,
                }
                let runs_if = s.get("run").any(|r| by_name.get(r.trim().to_lowercase().as_str()).is_some_and(|c| has_if(c)));
                if !has_if(s) && !runs_if { uncond = true; }
            }
        }
        looks.push(look);
        bodies.push(body);
        plain.push(uncond);
    }
    let shared = |a: &QuickFacts, b: &QuickFacts| a.draws.iter().filter(|d| b.draws.contains(d)).count() + a.swaps.iter().filter(|h| b.swaps.contains(h)).count();
    let n = inis.len();
    let mut group: Vec<usize> = (0..n).collect();
    fn root(g: &mut [usize], i: usize) -> usize { let mut r = i; while g[r] != r { r = g[r]; } g[i] = r; r }
    for i in 0..n {
        for j in i + 1..n {
            let two_bodies = !bodies[i].is_empty() && !bodies[j].is_empty() && bodies[i].is_disjoint(&bodies[j]);
            if !two_bodies && shared(&looks[i], &looks[j]) >= 2 && library::same_look(&looks[i], &looks[j]) {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[b] = a;
            }
        }
    }
    let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n { let r = root(&mut group, i); by_root.entry(r).or_default().push(i); }
    by_root.into_values().filter(|g| g.len() > 1).map(|g| { let u = g.iter().any(|&i| plain[i]); (g, u) }).collect()
}

/// A path for comparing folders: lowercase, forward slashes, ending in one.
fn folder_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/").to_lowercase();
    if s.ends_with('/') { s } else { format!("{s}/") }
}

/// Merged inis and the inis they were built from: inis in folders below the merged one that it loads files from,
/// changing a part it also changes. A merge tool turns those off. When an author ships them on (a merged ini on top
/// and its variants in folders below, every one live), each variant draws over the merged ini and its key can't
/// switch them. Returns (merged, sources) as ini indexes.
fn merge_sources(inis: &[ModIni]) -> Vec<(usize, Vec<usize>)> {
    let hashes: Vec<HashSet<String>> = inis.iter().map(|m| match &m.parsed {
        Ok(ini) => ini.sections.iter().filter(|s| s.lower.starts_with("textureoverride")).flat_map(|s| s.get("hash")).filter_map(norm_hash).collect(),
        Err(_) => HashSet::new(),
    }).collect();
    let folder = |m: &ModIni| m.abs.parent().map(folder_key).unwrap_or_default();
    let mut out = Vec::new();
    for (a, m) in inis.iter().enumerate() {
        let (Ok(ini), Some(base)) = (&m.parsed, m.abs.parent()) else { continue };
        if hashes[a].is_empty() { continue; }
        let own = folder_key(base);
        // the folders below this ini that it loads files from
        let loads: Vec<String> = ini.sections.iter().filter(|s| s.lower.starts_with("resource")).flat_map(|s| s.get("filename"))
            .filter_map(|f| lexical(&base.join(f.trim().trim_matches('"').replace('\\', "/"))).parent().map(folder_key))
            .filter(|d| d != &own && d.starts_with(&own)).collect();
        if loads.is_empty() { continue; }
        let sources: Vec<usize> = inis.iter().enumerate().filter(|&(b, o)| {
            let f = folder(o);
            b != a && f != own && f.starts_with(&own) && loads.iter().any(|l| l.starts_with(&f)) && !hashes[a].is_disjoint(&hashes[b])
        }).map(|(b, _)| b).collect();
        if !sources.is_empty() { out.push((a, sources)); }
    }
    out
}

/// `merge_sources` for a folder, as paths inside it: (merged ini, the inis it was built from).
pub(crate) fn merged_with_sources(dir: &Path) -> Vec<(String, Vec<String>)> {
    let inis = read_mod(dir);
    merge_sources(&inis).into_iter().map(|(a, s)| (inis[a].rel.clone(), s.into_iter().map(|b| inis[b].rel.clone()).collect())).collect()
}

/// "a.ini, b.ini, and 2 more": names joined with an Oxford comma, the first `max` of them.
pub(crate) fn oxford<S: AsRef<str>>(names: &[S], max: usize) -> String {
    let max = max.max(1);
    let shown: Vec<&str> = names.iter().take(if names.len() > max { max - 1 } else { max }).map(|s| s.as_ref()).collect();
    let rest = names.len() - shown.len();
    let mut parts: Vec<String> = shown.iter().map(|s| s.to_string()).collect();
    if rest > 0 { parts.push(format!("{rest} more")); }
    match parts.as_slice() {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [init @ .., last] => format!("{}, and {last}", init.join(", ")),
    }
}

fn name_list(names: &[&str]) -> String { oxford(names, 3) }

/// The files of `gone` (as the ini writes them) without which a part of the mod isn't drawn: its vertex buffers (Position, Blend, Texcoord) and
/// its index buffer. An index buffer that is gone alone, where the ini leaves the drawing to the game (no `drawindexed`, or `auto`), is how
/// authors hide a part they don't want: 46 of 19,000 mods on GameBanana ship like that.
fn undrawn(ini: &Ini, gone: &[String]) -> HashSet<String> {
    let resource = |v: &str| v.split_whitespace().last().unwrap_or("").to_lowercase();
    let buffer = |f: &str| {
        let name = f.rsplit(['/', '\\']).next().unwrap_or(f).to_lowercase();
        name.ends_with(".buf") && !name.contains("remap") && ["position", "blend", "texcoord"].iter().any(|w| name.contains(w))
    };
    let vertex = gone.iter().any(|f| buffer(f));
    let draws = |s: &Sec| s.get("drawindexed").any(|d| !d.trim().eq_ignore_ascii_case("auto"));
    // WWMI binds the buffers in a command list its drawing sections run
    let shared = ini.sections.iter().any(draws);
    let drawn: HashSet<String> = ini.sections.iter().filter(|s| vertex || draws(s) || shared && s.lower.starts_with("commandlist") && s.get("drawindexed").next().is_none())
        .flat_map(|s| s.get("ib")).map(resource).collect();
    let index = |f: &str| ini.sections.iter().any(|s| drawn.contains(&s.lower) && s.get("filename").any(|n| n.trim().trim_matches('"').eq_ignore_ascii_case(f)));
    gone.iter().filter(|f| buffer(f) || index(f)).cloned().collect()
}

/// Missing files of one kind from one ini, as one problem: "x.ini needs 3 files from ./Covered that aren't in the
/// mod folder: a.dds, b.dds, and c.dds". The folder is said once when they all share it.
/// `genshin`: only there has a boss a player's character's model.
fn missing_group(ini: &str, files: &[String], gone: Gone, genshin: bool) -> String {
    let (tail_one, tail_many) = match gone {
        Gone::Part => (", so that part is missing in the game", ". Those parts are missing in the game"),
        Gone::Look => (", so that part can look wrong in game", ". Those parts can look wrong in game"),
        Gone::Remap if !genshin => (". Only another look of this character uses it, and the usual look is fine", ". Only another look of this character uses them, and the usual look is fine"),
        Gone::Remap => (". Only the remap for another model of the character (a skin, or the Raiden boss) uses it", ". Only the remap for another model of the character (a skin, or the Raiden boss) uses them"),
    };
    if let [f] = files { return format!("{ini} needs {f}, which isn't in the mod folder{tail_one}"); }
    let dir_of = |f: &str| f.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
    let first = dir_of(&files[0]);
    let same_dir = !first.is_empty() && files.iter().all(|f| dir_of(f) == first);
    let names: Vec<String> = files.iter().map(|f| if same_dir { f.rsplit('/').next().unwrap_or(f).to_string() } else { f.clone() }).collect();
    let from = if same_dir { format!(" from {first}") } else { String::new() };
    format!("{ini} needs {} files{from} that aren't in the mod folder: {}{tail_many}", files.len(), oxford(&names, 12))
}

/// What a missing file does to the mod: a part isn't drawn, a part may look wrong, or only another model's is touched.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gone { Part, Look, Remap }
impl Gone { fn severity(self) -> &'static str { if self == Gone::Part { "bad" } else { "warn" } } }

/// Sections of the mod's turned-off inis ("DISABLED_Extra.ini"), by lowercase name, with the file each is in.
fn off_ini_sections(dir: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let files = walkdir::WalkDir::new(dir).follow_links(false).max_depth(10).into_iter().flatten()
        .filter(|e| e.file_type().is_file() && library::is_off_ini(&e.file_name().to_string_lossy()));
    for e in files {
        let Ok(bytes) = std::fs::read(e.path()) else { continue };
        let rel = e.path().strip_prefix(dir).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
        for l in String::from_utf8_lossy(&bytes).lines() {
            if let Some(name) = l.trim().strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                map.entry(name.trim().to_lowercase()).or_insert_with(|| rel.clone());
            }
        }
    }
    map
}

/// Sections the importer defines for every mod (ZZMI's `Core/ZZMI/main.ini` has `[CommandListSkinTexture]`),
/// lowercased. Found from the mod folder up: the first folder with a d3dx.ini is the importer's. Read once per
/// importer.
fn importer_sections(dir: &Path) -> std::sync::Arc<HashSet<String>> {
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<HashSet<String>>>>> = OnceLock::new();
    let Some(root) = dir.ancestors().skip(1).find(|a| a.join("d3dx.ini").is_file()) else { return Arc::default() };
    let cache = CACHE.get_or_init(Default::default);
    if let Some(s) = cache.lock().ok().and_then(|c| c.get(root).cloned()) { return s; }
    let mut set = HashSet::new();
    let files = std::iter::once(root.join("d3dx.ini")).chain(
        walkdir::WalkDir::new(root.join("Core")).max_depth(3).into_iter().flatten()
            .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")))
            .map(|e| e.into_path()));
    for f in files {
        let Ok(bytes) = std::fs::read(&f) else { continue };
        for l in String::from_utf8_lossy(&bytes).lines() {
            let l = l.trim();
            if let Some(name) = l.strip_prefix('[').and_then(|r| r.strip_suffix(']')) { set.insert(name.trim().to_lowercase()); }
        }
    }
    let set = Arc::new(set);
    if let Ok(mut c) = cache.lock() { c.insert(root.to_path_buf(), set.clone()); }
    set
}

// ── shared libraries and global triggers (the checks XXMI Launcher runs on every start) ──

/// The `namespace =` line above the first section, as written.
pub(crate) fn namespace_of(ini: &Ini) -> Option<String> {
    ini.sections.first().filter(|s| s.name.is_empty())?.lines.iter().find(|l| l.lkey == "namespace")
        .and_then(|l| l.value.as_deref()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// A namespace for comparing: lowercase, backslashes, no slash at either end ("Global/ORFix" -> "global\orfix").
pub(crate) fn norm_ns(ns: &str) -> String { ns.trim().replace('/', "\\").trim_matches('\\').to_lowercase() }

/// A library ini the loader ships (`Core\GIMI\Libraries\ORFix\ORFix.ini`).
#[derive(Debug, Clone)]
struct LibIni { ns: String, name: String, folder: String }

/// What lint needs from outside the mod: the loader's folder (its shared libraries) and the Mods folder (namespaces
/// other mods define). Each is read once per check, and only when a mod needs it.
pub(crate) struct LintCtx {
    importer: Option<PathBuf>,
    mods: Option<PathBuf>,
    /// The game is Genshin, the only one with the ORFix call to check for.
    genshin: bool,
    /// Which game it is. Empty where nobody asks.
    game: String,
    /// Mods in the library that are off: (id, folder).
    off_mods: Vec<(String, PathBuf)>,
    libs: std::cell::OnceCell<Vec<LibIni>>,
    known: std::cell::OnceCell<HashSet<String>>,
    off: std::cell::OnceCell<HashMap<String, OffLib>>,
    loader_vars: std::cell::OnceCell<HashSet<String>>,
}

/// The variables the loader's own d3dx.ini declares, "$name" in small letters: every mod can ask about them.
pub(crate) fn loader_vars(db: &Db, game: &str) -> HashSet<String> { LintCtx::of_game(db, game).loader_vars().clone() }

/// A namespace that a mod which is off defines: the mod's id and the namespace's last part as written ("RabbitFX").
#[derive(Debug, Clone)]
struct OffLib { mod_id: String, name: String }

impl LintCtx {
    pub(crate) fn new(importer: Option<PathBuf>, mods: Option<PathBuf>, genshin: bool) -> Self {
        LintCtx { importer, mods, genshin, game: String::new(), off_mods: Vec::new(), libs: Default::default(), known: Default::default(), off: Default::default(), loader_vars: Default::default() }
    }

    /// Also look in these mods, which are off, for a library another mod needs: (id, folder).
    fn with_off(mut self, off_mods: Vec<(String, PathBuf)>) -> Self { self.off_mods = off_mods; self }

    /// Namespaces the mods that are off define, so a mod that needs one can say it's off rather than missing.
    fn off(&self) -> &HashMap<String, OffLib> {
        self.off.get_or_init(|| {
            let mut map: HashMap<String, OffLib> = HashMap::new();
            for (id, dir) in &self.off_mods {
                // off by its folder's name, or (another manager's way) by renaming every ini
                let mut inis: Vec<PathBuf> = mod_inis(dir).into_iter().map(|(abs, _)| abs).collect();
                if inis.is_empty() {
                    inis = walkdir::WalkDir::new(dir).follow_links(false).max_depth(10).into_iter().flatten()
                        .filter(|e| e.file_type().is_file() && library::is_off_ini(&e.file_name().to_string_lossy()))
                        .map(|e| e.into_path()).collect();
                }
                for abs in inis {
                    let Some(ns) = cached_facts(&abs).and_then(|f| f.namespace.clone()) else { continue };
                    let name = ns.trim().replace('/', "\\").trim_matches('\\').rsplit('\\').next().unwrap_or("").to_string();
                    map.entry(norm_ns(&ns)).or_insert(OffLib { mod_id: id.clone(), name });
                }
            }
            map
        })
    }

    /// From the mod folder up: the first folder with a d3dx.ini is the loader's, with Mods next to it. Genshin.
    #[cfg(test)]
    fn near(dir: &Path) -> Self {
        let root = dir.ancestors().skip(1).find(|a| a.join("d3dx.ini").is_file()).map(Path::to_path_buf);
        let mods = root.as_ref().map(|r| r.join("Mods"));
        Self::new(root, mods, true)
    }

    /// The game's loader and Mods folder from the library's settings.
    fn of_game(db: &Db, game: &str) -> Self {
        LintCtx { game: game.into(), ..Self::new(crate::games::importer_dir(db, game).ok(), crate::games::mods_dir(db, game).ok(), game == "gi") }
    }

    /// Libraries in `Core\<importer>\Libraries` (XXMI ships RabbitFX, ORFix, SlotFix and others there).
    fn libs(&self) -> &[LibIni] {
        self.libs.get_or_init(|| {
            let Some(root) = &self.importer else { return Vec::new() };
            let mut out = Vec::new();
            for core in std::fs::read_dir(root.join("Core")).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
                let libs = core.path().join("Libraries");
                if !libs.is_dir() { continue; }
                let folder = format!("Core\\{}\\Libraries", core.file_name().to_string_lossy());
                for (abs, rel) in mod_inis(&libs) {
                    let Some(ns) = cached_facts(&abs).and_then(|f| f.namespace.clone()) else { continue };
                    // one in several inis is named after its folder: "TexFx", not "Config"
                    let top = rel.split(['/', '\\']).next().unwrap_or(&rel);
                    let name = if top == rel { abs.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() } else { top.to_string() };
                    out.push(LibIni { ns: norm_ns(&ns), name, folder: folder.clone() });
                }
            }
            out
        })
    }

    /// Variables the loader's own d3dx.ini declares, which every mod can ask about (`$costume_mods`).
    fn loader_vars(&self) -> &HashSet<String> {
        self.loader_vars.get_or_init(|| {
            let main = self.importer.as_ref().and_then(|r| read_text(&r.join("d3dx.ini"), FULL_MAX).ok()).map(|t| parse(&t)).unwrap_or_default();
            declared_vars(&main).into_iter().map(|(n, ..)| format!("${}", n.to_lowercase())).chain(std::iter::once("$costume_mods".to_string())).collect()
        })
    }

    /// The version the installed WWMI or EFMI gives itself ("1.22"), which it holds against the one a mod asks for.
    fn pack_version(&self, pack: &str) -> Option<String> {
        let (ns, var) = match pack { "wwmi" => ("wwmiv1", "wwmi_version"), "efmi" => ("efmiv1", "version"), _ => return None };
        let dir = self.importer.as_ref()?.join("Core").join(pack.to_uppercase());
        std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")))
            .filter(|p| cached_facts(p).is_some_and(|f| f.namespace.as_deref().is_some_and(|n| norm_ns(n) == ns)))
            .find_map(|p| declared_vars(&parse(&read_text(&p, FULL_MAX).ok()?)).into_iter().find(|(n, ..)| n.eq_ignore_ascii_case(var))?.2)
    }

    /// The name of the library the loader ships that `ini` is a copy of (the same namespace), when it is one.
    pub(crate) fn shipped_copy(&self, ini: &Path) -> Option<String> {
        let ns = norm_ns(cached_facts(ini)?.namespace.as_deref()?);
        self.libs().iter().find(|l| l.ns == ns).map(|l| l.name.clone())
    }

    /// Every namespace that loads: the loader's own inis and every mod that is on.
    fn known(&self) -> &HashSet<String> {
        self.known.get_or_init(|| {
            let mut set: HashSet<String> = HashSet::new();
            let dirs = self.importer.iter().map(|r| r.join("Core")).chain(self.mods.iter().cloned());
            for d in dirs {
                for (abs, _) in mod_inis(&d) {
                    if let Some(ns) = cached_facts(&abs).and_then(|f| f.namespace.clone()) { set.insert(norm_ns(&ns)); }
                }
            }
            set
        })
    }
}

/// Namespaces an ini reaches into (`run = CommandList\global\ORFix\ORFix`, `Resource\RabbitFX\Mask`,
/// `$\SlotFix\active`): (namespace as written, the reference). Path namespaces (`$\mods\x\a.ini\var`) are left out.
/// `reads`: only references the mod's own drawing depends on. A line that only sets another mod's value
/// (`$\RoxyHair\hat = 1`, `Resource\RabbitFX\Mask = ref X`) tells that mod something; without it nothing changes.
fn namespace_refs(ini: &Ini, reads: bool) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for l in ini.sections.iter().flat_map(|s| &s.lines) {
        let cond = ["if ", "elif ", "else if "].iter().any(|p| l.lkey.starts_with(p));
        let key = (!reads || cond).then_some(l.lkey.as_str());
        for tok in [key, l.value.as_deref()].into_iter().flatten().filter(|t| t.contains('\\')).flat_map(|t| t.split(|c: char| c.is_whitespace() || "=,()!&|<>+*/;\"".contains(c))) {
            let lower = tok.to_ascii_lowercase();
            let rest = if let Some(r) = tok.strip_prefix("$\\") { r } else if ["commandlist\\", "resource\\", "customshader\\"].iter().any(|p| lower.starts_with(p)) {
                tok.split_once('\\').map(|(_, r)| r).unwrap_or("")
            } else { continue };
            let Some((ns, name)) = rest.rsplit_once('\\') else { continue };
            if ns.is_empty() || name.is_empty() || ns.to_ascii_lowercase().contains(".ini") { continue; }
            match out.iter_mut().find(|(n, _)| norm_ns(n) == norm_ns(ns)) {
                // keys are read lowercased: keep the author's spelling when a value has it
                Some(seen) => if seen.0.chars().all(|c| !c.is_ascii_uppercase()) { *seen = (ns.to_string(), tok.to_string()); },
                None => out.push((ns.to_string(), tok.to_string())),
            }
        }
    }
    out
}

/// A library's name from a namespace as a mod wrote it: its last part, spelled the way its author does for the
/// libraries players install by hand ("global\orfix" -> "ORFix", "rabbitfx" -> "RabbitFX").
pub(crate) fn library_name(ns: &str) -> String {
    let last = ns.trim().replace('/', "\\").trim_matches('\\').rsplit('\\').next().unwrap_or("").to_string();
    const KNOWN: [&str; 6] = ["RabbitFX", "ORFix", "SlotFix", "TexFX", "Shapekeys", "TTLib"];
    KNOWN.iter().find(|k| k.eq_ignore_ascii_case(&last)).map(|k| k.to_string()).unwrap_or(last)
}

/// The libraries a mod calls that aren't here at all, by namespace as its author wrote them. One that is here and off isn't
/// among them, nor the loader's own files (an update of the loader brings those).
pub fn missing_libraries(db: &Db, game: &str, id: &str) -> Result<Vec<String>> { Ok(missing_in(&mods_or_empty(db, game)?, LintCtx::of_game(db, game), id)) }

fn missing_in(mods: &[crate::model::ModEntry], ctx: LintCtx, id: &str) -> Vec<String> {
    let Some(m) = mods.iter().find(|m| m.id == id) else { return Vec::new() };
    let ctx = ctx.with_off(mods.iter().filter(|m| !m.loaded()).map(|m| (m.id.clone(), PathBuf::from(&m.path))).collect());
    if !ctx.importer.as_ref().is_some_and(|r| r.join("d3dx.ini").is_file()) { return Vec::new(); }
    let inis = read_mod(Path::new(&m.path));
    let own: HashSet<String> = inis.iter().filter_map(|i| i.parsed.as_ref().ok()).filter_map(namespace_of).map(|n| norm_ns(&n)).collect();
    let mut out: Vec<String> = Vec::new();
    for i in &inis {
        let Ok(ini) = &i.parsed else { continue };
        for (ns, _) in namespace_refs(ini, true) {
            let key = norm_ns(&ns);
            if loaders_own(&key) || own.contains(&key) || ctx.known().contains(&key) || ctx.off().contains_key(&key) || out.iter().any(|o| norm_ns(o) == key) { continue; }
            out.push(as_written(&ns, &i.text));
        }
    }
    out
}

/// `missing_libraries` for the download queue: the inis are read without the database.
pub fn missing_libraries_shared(db: &crate::db::Shared, game: &str, id: &str) -> Result<Vec<String>> {
    let (mods, ctx) = {
        let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
        (mods_or_empty(&d, game)?, LintCtx::of_game(&d, game))
    };
    Ok(missing_in(&mods, ctx, id))
}

/// A namespace only seen in a key was read in small letters: the author's spelling, from the file.
fn as_written(ns: &str, text: &str) -> String {
    if ns.chars().any(|c| c.is_ascii_uppercase()) { return ns.to_string(); }
    let at = text.to_ascii_lowercase().find(&format!("\\{}\\", ns.to_ascii_lowercase())).map(|i| i + 1);
    at.and_then(|i| text.get(i..i + ns.len())).unwrap_or(ns).to_string()
}

/// `[ShaderRegex*]` sections with no `.pattern` that run CheckTextureOverride, themselves or in a command list they
/// run (XXMI Launcher's "global trigger"): (section as written, slots).
fn global_triggers(ini: &Ini) -> Vec<(String, Vec<String>)> {
    let by_name: HashMap<&str, &Sec> = ini.sections.iter().map(|s| (s.lower.as_str(), s)).collect();
    let mut out = Vec::new();
    for s in ini.sections.iter().filter(|s| s.lower.starts_with("shaderregex")) {
        if by_name.contains_key(format!("{}.pattern", s.lower).as_str()) { continue; }
        let mut slots: Vec<String> = Vec::new();
        let runs = s.get("run").filter_map(|r| by_name.get(r.trim().to_lowercase().as_str()).copied());
        for sec in std::iter::once(s).chain(runs) {
            for v in sec.get("checktextureoverride").map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()) {
                if !slots.contains(&v) { slots.push(v); }
            }
        }
        if !slots.is_empty() { out.push((s.name.clone(), slots)); }
    }
    out
}

/// Problems from the loader's point of view: a copy of a library it already loads, a library the mod needs that
/// isn't there, and global triggers.
fn lint_libraries(dir: &Path, inis: &[ModIni], ctx: &LintCtx, out: &mut Vec<Problem>) {
    let own: HashSet<String> = inis.iter().filter_map(|m| m.parsed.as_ref().ok()).filter_map(namespace_of).map(|n| norm_ns(&n)).collect();
    for m in inis {
        let Ok(ini) = &m.parsed else { continue };
        if let Some(ns) = namespace_of(ini) {
            let key = norm_ns(&ns);
            let shipped = ctx.libs().iter().find(|l| l.ns == key);
            // a library mod that lives in the loader's own folder is the library itself
            if let Some(lib) = shipped.filter(|_| ctx.importer.as_ref().is_none_or(|r| !dir.starts_with(r.join("Core")))) {
                let mut p = problem("duplicate_library", "bad", Some(&m.rel), format!(
                    "{} is a copy of {}, which the loader already loads from {}. Two copies of a library break the mods that use it. Turn this copy off",
                    m.rel, lib.name, lib.folder));
                p.fix = Some(ProblemFix { kind: "off".into(), ini: Some(m.rel.clone()), from: None, to: None, inis: vec![m.rel.clone()], mod_id: None });
                out.push(p);
            }
        }
        // a folder without d3dx.ini holds no loader, so what the loader has can't be told
        if ctx.importer.as_ref().is_some_and(|r| r.join("d3dx.ini").is_file()) {
            for (ns, _) in namespace_refs(ini, true) {
                let key = norm_ns(&ns);
                if own.contains(&key) || ctx.known().contains(&key) { continue; }
                let fix = |kind: &str, name: &str, mod_id: Option<String>| ProblemFix {
                    kind: kind.into(), ini: Some(m.rel.clone()), to: Some(name.to_string()), mod_id, ..Default::default()
                };
                out.push(if let Some(lib) = ctx.off().get(&key) {
                    let mut p = problem("missing_library", "warn", Some(&m.rel), format!(
                        "{} uses {}, which is installed but turned off, so the parts of the mod that use it don't work", m.rel, lib.name));
                    p.fix = Some(fix("on", &lib.name, Some(lib.mod_id.clone())));
                    p
                } else {
                    let name = library_name(&as_written(&ns, &m.text));
                    let mut p = problem("missing_library", "warn", Some(&m.rel), format!(
                        "{} uses {name}, which isn't installed, so the parts of the mod that use it don't work", m.rel));
                    p.fix = Some(fix("find", &name, None));
                    p
                });
            }
        }
        let triggers = global_triggers(ini);
        if !triggers.is_empty() {
            let sections: Vec<String> = triggers.iter().map(|(s, _)| format!("[{s}]")).collect();
            let mut slots: Vec<String> = Vec::new();
            for s in triggers.iter().flat_map(|(_, s)| s) { if !slots.contains(s) { slots.push(s.clone()); } }
            out.push(problem("global_trigger", "warn", Some(&m.rel), format!(
                "The mod costs FPS everywhere in the game, not only while the model is on screen. {} in {} runs CheckTextureOverride on {} for every matching shader",
                oxford(&sections, 4), m.rel, oxford(&slots, 4))));
        }
    }
}

// ── a character mod that never calls ORFix ──

/// `s` starts with `prefix`, ignoring ASCII case. No allocation.
fn starts_with_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// `s` holds `part`, ignoring ASCII case. No allocation.
fn contains_ci(s: &str, part: &str) -> bool {
    s.len() >= part.len() && s.as_bytes().windows(part.len()).any(|w| w.eq_ignore_ascii_case(part.as_bytes()))
}

/// A part of a character that sets textures by slot and needs an ORFix call.
#[derive(Debug, Clone, PartialEq)]
struct OrfixPart {
    /// The section as written ("TextureOverrideYelanBody").
    name: String,
    /// Diffuse and light map only: the call is NNFix. Otherwise the part has a normal map too and the call is ORFix.
    two_slot: bool,
    /// Lines (0-based) the call goes after: the last texture binding of each group of bindings. A part with
    /// bindings in several `if` branches has one group per branch.
    after: Vec<usize>,
}

/// The call line a part needs.
fn orfix_call(two_slot: bool) -> &'static str {
    if two_slot { "run = CommandList\\global\\ORFix\\NNFix" } else { "run = CommandList\\global\\ORFix\\ORFix" }
}

/// Which of `ps-t0`, `ps-t1` and `ps-t2` a line binds (0, 1 or 2), and whether it binds a resource of the mod
/// (`ResourceBodyDiffuse`, with or without `ref`) and not a shadow or a copy of another slot.
fn slot_binding(key: &str, value: &str) -> Option<(u8, bool)> {
    let k = key.as_bytes();
    if k.len() != 5 || !k[..4].eq_ignore_ascii_case(b"ps-t") || !matches!(k[4], b'0'..=b'2') { return None; }
    let mut v = value.trim();
    if v.len() > 3 && v.as_bytes()[..3].eq_ignore_ascii_case(b"ref") && v.as_bytes()[3].is_ascii_whitespace() {
        v = v[4..].trim_start();
    }
    Some((k[4] - b'0', starts_with_ci(v, "resource") && !contains_ci(v, "shadow")))
}

/// `if`, `elif`, `else` and `endif` lines end a group of bindings.
fn is_flow_line(t: &str) -> bool {
    let word = t.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("");
    ["if", "elif", "else", "endif"].iter().any(|w| word.eq_ignore_ascii_case(w))
}

/// The section being read by `orfix_parts`.
struct OpenPart { name: String, slots: u8, other: bool, after: Vec<usize>, last: Option<usize> }

impl OpenPart {
    fn finish(mut self, character: bool) -> Option<OrfixPart> {
        if let Some(l) = self.last.take() { self.after.push(l); }
        // a slot bound to something that isn't a resource is the author doing their own thing
        if self.other { return None; }
        let two_slot = match self.slots { 0b111 => false, 0b011 if character => true, _ => return None };
        Some(OrfixPart { name: self.name, two_slot, after: self.after })
    }
}

/// The parts in one ini's lines that need an ORFix call: a `[TextureOverride*]` or `[CommandList*]` section that isn't
/// a face and binds `ps-t0`, `ps-t1` and `ps-t2` to resources (three slots: ORFix), or only `ps-t0` and `ps-t1`
/// (two slots: NNFix, and only for a character mod, since a weapon or an item with two slots is normal). Lint and the
/// fix both read the lines with this, so they always agree.
fn orfix_parts<'a>(lines: impl Iterator<Item = &'a str>, character: bool) -> Vec<OrfixPart> {
    let mut out = Vec::new();
    let mut cur: Option<OpenPart> = None;
    for (i, line) in lines.enumerate() {
        if let Some(name) = crate::keys::header_name(line) {
            out.extend(cur.take().and_then(|o| o.finish(character)));
            if (starts_with_ci(name, "textureoverride") || starts_with_ci(name, "commandlist")) && !contains_ci(name, "face") {
                cur = Some(OpenPart { name: name.to_string(), slots: 0, other: false, after: Vec::new(), last: None });
            }
            continue;
        }
        let Some(o) = cur.as_mut() else { continue };
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') { continue; }
        if is_flow_line(t) {
            if let Some(l) = o.last.take() { o.after.push(l); }
            continue;
        }
        let Some((k, v)) = t.split_once('=') else { continue };
        match slot_binding(k.trim(), v) {
            Some((slot, true)) => { o.slots |= 1 << slot; o.last = Some(i); }
            Some((_, false)) => o.other = true,
            None => {}
        }
    }
    out.extend(cur.take().and_then(|o| o.finish(character)));
    out
}

/// Whether an ini skins its parts to the character's skeleton: a Blend buffer or override on a line that isn't a
/// comment ("Blender" doesn't count). Only those parts are judged by their two slots. A weapon in a character mod
/// (one static vb0, no blend) with a diffuse and a light map only is normal, even when the mod has a character.
fn skins_parts(text: &str) -> bool {
    text.lines().any(|l| {
        let t = l.trim_start();
        !t.starts_with(';') && contains_ci(t, "blend") && !contains_ci(t, "blender")
    })
}

/// Whether a `run` value names a command list under the ORFix library (`CommandList\global\ORFix\NNFix`), cut at a `;`.
fn runs_orfix(value: &str) -> bool {
    let v = value.split(';').next().unwrap_or("");
    if !contains_ci(v, "orfix") { return false; }
    let v = v.trim().replace('/', "\\").to_ascii_lowercase();
    let v = v.strip_prefix("commandlist\\").unwrap_or(&v);
    v.starts_with("global\\orfix\\")
}

/// Whether anything in the mod calls ORFix: a `run` line to the ORFix library, or any use of the GIMI API
/// (`run = CommandList\GIMI\SetTextures`), which runs ORFix itself.
fn calls_orfix(inis: &[ModIni]) -> bool {
    inis.iter().filter_map(|m| m.parsed.as_ref().ok().map(|ini| (m, ini))).any(|(m, ini)| {
        ini.sections.iter().flat_map(|s| &s.lines).any(|l| l.lkey == "run" && l.value.as_deref().is_some_and(runs_orfix))
            || (contains_ci(&m.text, "gimi") && namespace_refs(ini, false).iter().any(|(ns, _)| {
                let n = norm_ns(ns);
                n == "gimi" || n.starts_with("gimi\\")
            }))
    })
}

/// Where a Genshin character mod lacks the ORFix call: each ini (the index in `inis`) with the parts that need one.
/// Empty when the game isn't Genshin, the loader has no ORFix library (the call would point nowhere), the mod is the
/// loader's own or ships a library, an ini couldn't be read (it may hold the call), or anything in the mod already
/// calls ORFix. Mod-wide on purpose: a face or a dress with no normal map leaves the call out, so one call anywhere
/// means the author handled it. Cheapest checks first: this runs for every mod on every check.
fn orfix_work(dir: &Path, inis: &[ModIni], ctx: &LintCtx, character: bool) -> Vec<(usize, Vec<OrfixPart>)> {
    if !ctx.genshin { return Vec::new(); }
    let Some(root) = &ctx.importer else { return Vec::new() };
    if !ctx.libs().iter().any(|l| l.ns == "global\\orfix") || dir.starts_with(root.join("Core")) { return Vec::new(); }
    if inis.iter().any(|m| m.parsed.is_err()) { return Vec::new(); }
    let library = inis.iter().filter_map(|m| m.parsed.as_ref().ok()).filter_map(namespace_of).any(|n| norm_ns(&n).starts_with("global\\"));
    if library || calls_orfix(inis) { return Vec::new(); }
    inis.iter().enumerate().filter_map(|(i, m)| {
        let parts = orfix_parts(m.text.split('\n'), character && skins_parts(&m.text));
        (!parts.is_empty()).then_some((i, parts))
    }).collect()
}

/// A Genshin character mod whose parts set their textures by slot while nothing in the mod calls ORFix: outlines and
/// reflections come out in the wrong colors in game. The fix adds the call.
fn lint_orfix(dir: &Path, inis: &[ModIni], ctx: &LintCtx, character: bool, out: &mut Vec<Problem>) {
    let work = orfix_work(dir, inis, ctx, character);
    if work.is_empty() { return; }
    let rels: Vec<String> = work.iter().map(|(i, _)| inis[*i].rel.clone()).collect();
    let mut parts: Vec<&str> = Vec::new();
    for name in work.iter().flat_map(|(_, p)| p.iter().map(|x| x.name.as_str())) {
        if !parts.contains(&name) { parts.push(name); }
    }
    let (verb, shown) = if rels.len() == 1 { ("sets", rels[0].clone()) } else { ("set", oxford(&rels, 3)) };
    let detail = format!(
        "Outlines and reflections of the mod can show the wrong colors in game. {shown} {verb} the textures of {} by slot, and nothing in the mod calls ORFix. A fix adds the call",
        oxford(&parts, 3));
    let first = rels[0].clone();
    let mut p = problem("missing_orfix", "warn", Some(&first), detail);
    p.fix = Some(ProblemFix { kind: "orfix".into(), ini: Some(first), from: None, to: None, inis: rels, mod_id: None });
    out.push(p);
}

/// One ini with the ORFix calls added.
#[derive(Debug)]
struct OrfixEdit { rel: String, abs: PathBuf, old: Vec<u8>, new: Vec<u8> }

/// The inis of `wanted` (paths inside the mod) with the missing calls added: a line right after the last texture
/// binding of each group, indented like it. Line endings, encoding and every other line stay as they were. Empty
/// when the mod needs nothing (the call is there now, or the files changed). Reads only, so a failure leaves every
/// file untouched.
fn orfix_edits(dir: &Path, inis: &[ModIni], ctx: &LintCtx, character: bool, wanted: &[String]) -> Result<Vec<OrfixEdit>> {
    let mut out = Vec::new();
    for (i, _) in orfix_work(dir, inis, ctx, character) {
        let m = &inis[i];
        if !wanted.iter().any(|w| w.replace('\\', "/").eq_ignore_ascii_case(&m.rel)) { continue; }
        let old = std::fs::read(&m.abs).map_err(|e| Error::Invalid(format!("Couldn't read {}: {}", m.rel, crate::error::io_text(&e))))?;
        let mut doc = crate::keys::Doc::from_bytes(&old);
        if doc.to_bytes() != old {
            return Err(Error::Invalid(format!("{} has text gachamod can't keep exactly, so it left the file alone", m.rel)));
        }
        let mut calls: Vec<(usize, bool)> = orfix_parts(doc.lines.iter().map(String::as_str), character && skins_parts(&m.text))
            .into_iter().flat_map(|p| p.after.into_iter().map(move |a| (a, p.two_slot))).collect();
        if calls.is_empty() { continue; }
        // from the bottom up, so the lines above keep their numbers
        calls.sort_by(|a, b| b.0.cmp(&a.0));
        for (at, two_slot) in calls {
            let indent: String = doc.lines[at].chars().take_while(|c| c.is_whitespace()).collect();
            doc.insert(at + 1, format!("{indent}{}", orfix_call(two_slot)));
        }
        out.push(OrfixEdit { rel: m.rel.clone(), abs: m.abs.clone(), old, new: doc.to_bytes() });
    }
    Ok(out)
}

/// Write the edits, each through a temporary file. When one fails the ones already written go back as they were.
fn write_orfix_edits(edits: &[OrfixEdit]) -> Result<()> {
    let writes: Vec<(&Path, &[u8], &[u8])> = edits.iter().map(|e| (e.abs.as_path(), e.old.as_slice(), e.new.as_slice())).collect();
    crate::keys::write_all(&writes)
}

/// Rename each (from, to), never over a file that is there: all of them, or none when one fails (the ones already
/// moved go back).
pub(crate) fn rename_all(moves: &[(PathBuf, PathBuf)]) -> Result<()> {
    for (n, (from, to)) in moves.iter().enumerate() {
        let done = if to.exists() {
            let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Err(Error::Invalid(format!("{name} is already there. Check the mod's folder")))
        } else {
            rename_retry(from, to)
        };
        if let Err(e) = done {
            for (back_to, moved) in moves[..n].iter().rev() { let _ = std::fs::rename(moved, back_to); }
            return Err(e);
        }
    }
    Ok(())
}

/// Everything that looks wrong in one mod's files, worst first, each with a fix when gachamod found one. `dir` is
/// the mod folder; the loader and Mods folder are found from it.
#[cfg(test)]
fn lint_mod(dir: &Path, inis: &[ModIni]) -> Vec<Problem> { lint_mod_ctx(dir, inis, &LintCtx::near(dir), false) }

/// A mod folder's problems, for other modules' tests.
#[cfg(test)]
pub(crate) fn lint_dir_for_test(dir: &Path) -> Vec<Problem> { lint_mod(dir, &read_mod(dir)) }

/// `character`: the mod is for a character (not a weapon or an item), so a part with two texture slots is judged too.
fn lint_mod_ctx(dir: &Path, inis: &[ModIni], ctx: &LintCtx, character: bool) -> Vec<Problem> {
    let mut out = Vec::new();
    // the game loads these by itself: an ini beside them is the mod's own settings file
    if crate::games::def(&ctx.game).is_some_and(|g| g.paks()) || crate::paks::holds_set(dir) { return crate::paks::checks::problems(dir, &ctx.game); }
    // no section the loader does anything with ([Mod] is another loader's)
    let idle = if inis.is_empty() { !any_ini_file(dir) } else { inis.iter().all(|m| m.parsed.as_ref().is_ok_and(|i| i.sections.iter().any(|s| s.lower == "mod") && i.sections.iter().all(|s| s.lower.is_empty() || s.lower == "mod"))) };
    if idle {
        // it isn't for the loader, and gachamod puts it where it belongs (placed.rs)
        if crate::library::read_sidecar(dir).is_some_and(|s| s.goes.is_some()) { return out; }
        if let Some(line) = crate::install::what_it_is(dir) {
            out.push(problem("no_ini", "warn", None, line));
            return out;
        }
    }
    if inis.is_empty() {
        // inis that are only turned off mean the mod (or each of its variants) is off, which is the user's choice
        if !any_ini_file(dir) {
            out.push(problem("no_ini", "bad", None, "This mod has no .ini file, so the game loads nothing from it".into()));
        }
        return out;
    }
    let used = used_resources(inis);
    let all_sections: HashSet<&str> = inis.iter().filter_map(|m| m.parsed.as_ref().ok()).flat_map(|i| i.sections.iter().map(|s| s.lower.as_str())).collect();
    let mut core: Option<std::sync::Arc<HashSet<String>>> = None;
    let mut off_sections: Option<HashMap<String, String>> = None;
    let mut files: Option<HashMap<String, Vec<PathBuf>>> = None;
    let mut empty: Vec<&str> = Vec::new();
    let mut commented_out = true;
    let mut loads = false;
    // what is wrong with an old copy is wrong with the ini beside it, and says so there
    let old = copies::old_copies(inis);
    let is_old = |i: usize| old.iter().any(|(c, _)| *c == i);
    if !old.is_empty() {
        let names: Vec<&str> = old.iter().map(|(c, _)| inis[*c].rel.as_str()).collect();
        let mut p = problem("old_copy", "warn", Some(names[0]), if let [(_, of)] = old.as_slice() {
            format!("{} is an old copy of {}, and the game loads both, so the mod gets drawn twice or the keys clash", names[0], inis[*of].rel)
        } else {
            format!("{} are old copies that the game loads too, so the mod gets drawn twice or the keys clash", oxford(&names, 3))
        });
        p.fix = Some(ProblemFix { kind: "copies".into(), ini: Some(names[0].to_string()), inis: names.iter().map(|s| s.to_string()).collect(), ..Default::default() });
        out.push(p);
    }
    for (i, m) in inis.iter().enumerate().filter(|(i, _)| !is_old(*i)) {
        let ini = match &m.parsed {
            Ok(i) => i,
            Err(e) => {
                // 3DMigoto reads big files fine; gachamod just didn't
                let big = std::fs::metadata(&m.abs).is_ok_and(|md| md.len() > FULL_MAX);
                if big { loads = true; }
                out.push(problem("bad_ini", if big { "info" } else { "bad" }, Some(&m.rel), if big { format!("gachamod didn't check {}: {e}", m.rel) } else { e.clone() }));
                continue;
            }
        };
        if ini.sections.iter().all(|s| s.lines.is_empty()) { empty.push(&m.rel); commented_out &= m.text.lines().any(|l| l.trim_start().starts_with(";[")); continue; }
        loads = true;
        let base = m.abs.parent().unwrap_or(dir);
        let mut missing: Vec<String> = Vec::new();
        let mut no_key: Vec<String> = Vec::new();
        let mut no_run: Vec<String> = Vec::new();
        // the model files (.buf, .ib) the ini draws with, lowercased: when none of them is here, nothing of the mod
        // draws (an add-on's ini installed without the mod it goes into)
        let mut models: BTreeSet<String> = BTreeSet::new();
        for s in &ini.sections {
            // 3DMigoto loads a resource's file the first time a command uses it, so the file of a [Resource] nothing
            // names doesn't matter. Exporters leave these for parts drawn as part of another (a dress in the body)
            if s.lower.starts_with("resource") && used[i].contains(s.lower.as_str()) {
                for f in s.get("filename") {
                    let f = f.trim().trim_matches('"');
                    if f.is_empty() { continue; }
                    let lower = f.to_lowercase();
                    if lower.ends_with(".buf") || lower.ends_with(".ib") { models.insert(lower.replace('\\', "/")); }
                    // a drive path is checked as it is; a network share or device path counts as missing without
                    // asking Windows, which would connect to that host and send it the user's sign-in hash
                    let ok = if Path::new(f).is_absolute() { !f.starts_with(['\\', '/']) && Path::new(f).exists() } else { exists_ci(base, f) };
                    if !ok && !missing.iter().any(|x| x.eq_ignore_ascii_case(f)) { missing.push(f.to_string()); }
                }
            }
            if s.lower.starts_with("key") && !s.get("key").any(|k| !k.trim().is_empty()) {
                no_key.push(format!("[{}]", s.name));
            }
            for run in s.get("run") {
                let r = run.trim();
                let lower = r.to_lowercase();
                // [CommandListCreditInfo] is the exporter template's "mod by" popup, which loaders with warnings off
                // never show: a mod that runs it without having it looks the same in game
                if lower.starts_with("commandlist") && !r.contains('\\') && lower != "commandlistcreditinfo"
                    && !all_sections.contains(lower.as_str())
                    && !core.get_or_insert_with(|| importer_sections(dir)).contains(&lower) {
                    let name = format!("[{r}]");
                    if !no_run.contains(&name) { no_run.push(name); }
                }
            }
        }
        // one problem per kind of missing file, except ones with a fix of their own. A missing file is a warning:
        // authors often leave lines for textures they didn't ship and the mod still shows fine. What a part is drawn
        // with is the exception
        let mut groups: BTreeMap<Gone, Vec<String>> = BTreeMap::new();
        let undrawn = undrawn(ini, &missing);
        for f in &missing {
            let shown_f = f.replace('\\', "/");
            let name = Path::new(&shown_f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let gone = if name.to_lowercase().contains("remap") { Gone::Remap } else if undrawn.contains(f) { Gone::Part } else { Gone::Look };
            let index = files.get_or_insert_with(|| files_by_name(dir));
            let mut found = index.get(&name.to_lowercase()).map(Vec::as_slice).unwrap_or(&[]);
            // a texture shipped with another extension than the ini says (LightH.jpg in the ini, LightH.dds in the
            // mod): 3DMigoto reads each by its own extension, so pointing the line at it works
            const TEX: [&str; 4] = ["dds", "png", "jpg", "jpeg"];
            let lower = name.to_lowercase();
            if found.is_empty() {
                if let Some((stem, ext)) = lower.rsplit_once('.').filter(|(_, e)| TEX.contains(e)) {
                    found = TEX.iter().filter(|e| *e != &ext).find_map(|e| index.get(&format!("{stem}.{e}"))).map(Vec::as_slice).unwrap_or(&[]);
                }
            }
            // WWMI names a texture after the parts that use it and its hash ("Components-2-3 t=946ec36c.dds"). A
            // re-export for other parts keeps the hash, so the one file that ends the same way is the same texture
            if found.is_empty() {
                let hashed = lower.rfind(" t=").filter(|&at| {
                    let rest = lower[at + 3..].as_bytes();
                    rest.len() > 9 && rest[8] == b'.' && rest[..8].iter().all(u8::is_ascii_hexdigit)
                });
                if let Some(at) = hashed {
                    let tail = &lower[at..];
                    let same: Vec<&String> = index.keys().filter(|k| k.ends_with(tail)).collect();
                    if let [one] = same.as_slice() { found = index[*one].as_slice(); }
                }
            }
            if let Some(to) = pick_copy(f, found).and_then(|c| path_from(base, &c, f)) {
                let mut p = problem("missing_file", gone.severity(), Some(&m.rel), missing_group(&m.rel, &[shown_f], gone, ctx.genshin));
                p.fix = Some(ProblemFix { kind: "point".into(), ini: Some(m.rel.clone()), from: Some(f.clone()), to: Some(to), inis: vec![], mod_id: None });
                p.files = vec![name.clone()];
                out.push(p);
                continue;
            }
            groups.entry(gone).or_default().push(shown_f);
        }
        // none of the model files is here: nothing of the mod draws, which is broken, not a warning. Usually an
        // add-on's ini (new legs for another Belle mod) installed on its own; with `handling = skip` on the
        // character's parts it also hides the character
        let addon = !models.is_empty() && models.iter().all(|mf| groups.values().flatten().any(|g| g.to_lowercase() == *mf));
        if addon {
            let all: Vec<String> = std::mem::take(&mut groups).into_values().flatten().collect();
            let hides = ini.sections.iter().any(|s| s.get("handling").any(|h| h.trim().eq_ignore_ascii_case("skip")));
            let what = if models.len() == 1 {
                let f = all.iter().find(|g| models.contains(&g.to_lowercase())).cloned().unwrap_or_default();
                format!("{} draws with {f}, which isn't in the mod folder", m.rel)
            } else {
                format!("{} draws with {} model files that aren't in the mod folder", m.rel, models.len())
            };
            let shows = if hides { "so the mod doesn't show in game and the character shows with parts missing" } else { "so the mod doesn't show in game" };
            let mut p = problem("missing_file", "bad", Some(&m.rel), format!("{what}, {shows}. If it's an add-on for another mod, the mod's page says which one"));
            p.files = all.iter().map(|f| f.rsplit('/').next().unwrap_or(f).to_string()).collect();
            p.fix = Some(ProblemFix { kind: "page".into(), ini: Some(m.rel.clone()), from: None, to: None, inis: vec![], mod_id: None });
            out.push(p);
        }
        for (gone, list) in groups {
            let mut p = problem("missing_file", gone.severity(), Some(&m.rel), missing_group(&m.rel, &list, gone, ctx.genshin));
            p.files = list.iter().map(|f| f.rsplit('/').next().unwrap_or(f).to_string()).collect();
            out.push(p);
        }
        if !no_key.is_empty() {
            out.push(problem("no_key", "info", Some(&m.rel), if no_key.len() == 1 {
                format!("{} in {} has no key line, so it does nothing", no_key[0], m.rel)
            } else {
                format!("{} in {} have no key line, so they do nothing", oxford(&no_key, 10), m.rel)
            }));
        }
        if !no_run.is_empty() {
            // a command list in one of the mod's turned-off inis (a variant switched off by renaming it) isn't missing:
            // say which file has it
            let off = off_sections.get_or_insert_with(|| off_ini_sections(dir));
            let mut in_off: Vec<(String, Vec<String>)> = Vec::new();
            no_run.retain(|name| {
                let Some(file) = off.get(&name.trim_matches(|c| c == '[' || c == ']').to_lowercase()) else { return true };
                match in_off.iter_mut().find(|(f, _)| f == file) {
                    Some((_, names)) => names.push(name.clone()),
                    None => in_off.push((file.clone(), vec![name.clone()])),
                }
                false
            });
            for (file, names) in in_off {
                out.push(problem("missing_section", "info", Some(&m.rel), if names.len() == 1 {
                    format!("{} runs {}, which is in {file}. That file is turned off, so the step is skipped", m.rel, names[0])
                } else {
                    format!("{} runs {}, which are in {file}. That file is turned off, so those steps are skipped", m.rel, oxford(&names, 10))
                }));
            }
        }
        // a note, not a warning: the lists real mods run without having are an exporter's leftovers or ones the mod's
        // own tool writes (WWEmote), and skipping them rarely changes what shows
        if !no_run.is_empty() {
            out.push(problem("missing_section", "info", Some(&m.rel), if no_run.len() == 1 {
                format!("{} runs {}, which isn't in the mod. That step is skipped", m.rel, no_run[0])
            } else {
                format!("{} runs {}, which aren't in the mod. Those steps are skipped", m.rel, oxford(&no_run, 10))
            }));
        }
    }
    if !empty.is_empty() {
        let verb = if empty.len() == 1 { "is" } else { "are" };
        let list = oxford(&empty, 8);
        let (severity, detail) = if loads {
            ("info", format!("{list} {verb} empty. The mod's other inis still load"))
        } else {
            // sections the author wrote and commented out are off on purpose (icons nobody has the hash of yet)
            (if commented_out { "warn" } else { "bad" }, format!("{list} {verb} empty, so the game loads nothing from this mod"))
        };
        out.push(problem("bad_ini", severity, Some(empty[0]), detail));
    }
    lint_libraries(dir, inis, ctx, &mut out);
    lint_orfix(dir, inis, ctx, character, &mut out);
    refused::lint(inis, &is_old, ctx, &mut out);
    // a merged ini with the variants it was built from still on: keep the merged one
    let merges: Vec<(usize, Vec<usize>)> = merge_sources(inis).into_iter().filter(|(a, _)| !is_old(*a))
        .map(|(a, s)| (a, s.into_iter().filter(|i| !is_old(*i)).collect::<Vec<_>>())).filter(|(_, s)| !s.is_empty()).collect();
    for (a, sources) in &merges {
        let merged = inis[*a].rel.as_str();
        let src: Vec<&str> = sources.iter().map(|&i| inis[i].rel.as_str()).collect();
        let mut p = problem("overlap", "bad", Some(merged), if src.len() == 1 {
            format!("{merged} already includes {}, but that ini is on too, so they draw over each other in game. Keep only {merged} on", src[0])
        } else {
            format!("{merged} already switches between {} variants, but the variant inis are on too, so they draw over each other in game. Keep only {merged} on", src.len())
        });
        let mut all = vec![merged.to_string()];
        all.extend(src.iter().map(|s| s.to_string()));
        p.fix = Some(ProblemFix { kind: "keep".into(), ini: Some(merged.to_string()), from: None, to: None, inis: all, mod_id: None });
        out.push(p);
    }
    for (mut group, plain) in overlaps(inis) {
        group.retain(|i| !is_old(*i));
        if !plain || group.len() < 2 { continue; }
        // already reported as a merged ini with its variants
        if merges.iter().any(|(a, s)| group.iter().all(|i| i == a || s.contains(i))) { continue; }
        let names: Vec<&str> = group.iter().map(|&i| inis[i].rel.as_str()).collect();
        let mut p = problem("overlap", "bad", Some(names[0]),
            format!("{} change the same parts of the model, so they draw over each other in game. Keep one of them on", name_list(&names)));
        p.fix = Some(ProblemFix { kind: "keep".into(), ini: Some(names[0].to_string()), from: None, to: None, inis: names.iter().map(|s| s.to_string()).collect(), mod_id: None });
        out.push(p);
    }
    out.sort_by_key(|p| severity_rank(&p.severity));
    out
}

/// The old copies of a mod's inis that load beside them (copies.rs), by path inside the mod.
pub(crate) fn old_copies_in(dir: &Path) -> Vec<String> {
    let now = read_mod(dir);
    copies::old_copies(&now).into_iter().map(|(c, _)| now[c].rel.clone()).collect()
}

/// Where an ini goes when it is turned off: a free name the loader skips, on disk and inside the mod.
pub(crate) fn off_name(abs: &Path, rel: &str) -> Option<(PathBuf, String)> {
    let (parent, name) = (abs.parent()?, abs.file_name()?.to_string_lossy().into_owned());
    let mut new_name = format!("DISABLED_{name}");
    let mut n = 2;
    while parent.join(&new_name).exists() { new_name = format!("DISABLED{n}_{name}"); n += 1; }
    let new_rel = match rel.rsplit_once('/') { Some((d, _)) => format!("{d}/{new_name}"), None => new_name.clone() };
    Some((parent.join(&new_name), new_rel))
}

/// Make a fix that `lint` offered. Returns the backup that undoes it.
pub fn apply_fix(db: &Db, game: &str, id: &str, fix: &ProblemFix) -> Result<crate::backups::Backup> {
    let m = library::get(db, game, id)?;
    let dir = PathBuf::from(&m.path);
    if !dir.is_dir() { return Err(Error::Invalid(format!("{}'s folder isn't there any more. Rescan to update the list", m.name))); }
    let changed = || Error::Invalid(format!("{} changed since the last check. Check again", m.name));
    let ini = fix.ini.as_deref().ok_or_else(changed)?.replace('\\', "/");
    let ini_abs = crate::backups::inside(&dir, &ini)?;
    if !ini_abs.is_file() { return Err(changed()); }
    let backup = match fix.kind.as_str() {
        "point" => {
            let (Some(from), Some(to)) = (fix.from.as_deref(), fix.to.as_deref()) else { return Err(changed()) };
            let base = ini_abs.parent().unwrap_or(&dir);
            if !lexical(&base.join(to.replace('\\', "/"))).starts_with(&dir) {
                return Err(Error::Invalid(format!("Not a path inside the mod: {to}")));
            }
            if !exists_ci(base, to) { return Err(changed()); }
            let raw = std::fs::read(&ini_abs)?;
            if !crate::keys::exact(&raw) { return Err(Error::Invalid(format!("{ini} has text gachamod can't keep exactly, so it left the file alone"))); }
            let mut doc = crate::keys::Doc::from_bytes(&raw);
            let mut in_resource = false;
            let mut hits = 0;
            for line in doc.lines.iter_mut() {
                if let Some(h) = crate::keys::header_name(line) { in_resource = h.to_lowercase().starts_with("resource"); continue; }
                if !in_resource { continue; }
                let Some((k, v)) = crate::keys::kv(line) else { continue };
                if k != "filename" || !v.trim_matches('"').eq_ignore_ascii_case(from) { continue; }
                let value = if v.starts_with('"') { format!("\"{to}\"") } else { to.to_string() };
                *line = crate::keys::with_value(line, &value);
                hits += 1;
            }
            if hits == 0 { return Err(changed()); }
            let label = format!("{ini} now uses {}", to.replace('\\', "/").trim_start_matches("./"));
            let b = crate::backups::take_fix(db, game, &m.id, &dir, std::slice::from_ref(&ini), &label)?;
            if let Err(e) = crate::xxmi::write_atomic(&ini_abs, &doc.to_bytes()) {
                crate::keys::settle(db, b, &dir);
                return Err(e);
            }
            b
        }
        "keep" | "off" | "copies" => {
            if !fix.inis.iter().any(|i| i.replace('\\', "/").eq_ignore_ascii_case(&ini)) { return Err(changed()); }
            // "keep" turns off every other ini, "off" only `ini`, "copies" each one that still is an old copy
            let off_one = fix.kind == "off";
            let old: Option<Vec<String>> = (fix.kind == "copies").then(|| old_copies_in(&dir));
            let mut moves: Vec<(PathBuf, PathBuf, String, String)> = Vec::new();
            for other in fix.inis.iter().map(|i| i.replace('\\', "/")).filter(|i| match &old { Some(o) => o.iter().any(|x| x.eq_ignore_ascii_case(i)), None => i.eq_ignore_ascii_case(&ini) == off_one }) {
                let abs = crate::backups::inside(&dir, &other)?;
                if !abs.is_file() { continue; }
                let Some((to, new_rel)) = off_name(&abs, &other) else { continue };
                moves.push((abs, to, other, new_rel));
            }
            if moves.is_empty() { return Err(changed()); }
            let files: Vec<String> = moves.iter().flat_map(|(_, _, a, b)| [a.clone(), b.clone()]).collect();
            let off = if moves.len() == 1 { moves[0].2.clone() } else { format!("{} others", moves.len()) };
            let label = if off_one { format!("Turned off {ini}") }
                else if old.is_some() { if moves.len() == 1 { format!("Turned off the old copy {off}") } else { format!("Turned off {} old copies", moves.len()) } }
                else { format!("Kept {ini} on and turned off {off}") };
            let b = crate::backups::take_fix(db, game, &m.id, &dir, &files, &label)?;
            let pairs: Vec<(PathBuf, PathBuf)> = moves.iter().map(|(f, t, ..)| (f.clone(), t.clone())).collect();
            if let Err(e) = rename_all(&pairs) {
                crate::keys::settle(db, b, &dir);
                return Err(e);
            }
            b
        }
        "orfix" => {
            let edits = orfix_edits(&dir, &read_mod(&dir), &LintCtx::of_game(db, game), m.character.is_some(), &fix.inis)?;
            // nothing to add: the call is there already (a second click, or added by hand since the check)
            if edits.is_empty() { return Err(Error::Invalid(format!("{} already calls ORFix", m.name))); }
            let files: Vec<String> = edits.iter().map(|e| e.rel.clone()).collect();
            let label = if let [one] = files.as_slice() { format!("Added the ORFix call to {one}") } else { format!("Added the ORFix call to {} inis", files.len()) };
            let b = crate::backups::take_fix(db, game, &m.id, &dir, &files, &label)?;
            if let Err(e) = write_orfix_edits(&edits) {
                crate::keys::settle(db, b, &dir);
                return Err(e);
            }
            b
        }
        "declare" | "endif" | "rename" => {
            let raw = std::fs::read(&ini_abs)?;
            if !crate::keys::exact(&raw) { return Err(Error::Invalid(format!("{ini} has text gachamod can't keep exactly, so it left the file alone"))); }
            let mut doc = crate::keys::Doc::from_bytes(&raw);
            if !refused::repair(&fix.kind, &read_mod(&dir), &LintCtx::of_game(db, game), &ini, &mut doc) { return Err(changed()); }
            let label = match fix.kind.as_str() {
                "declare" => format!("Set up the missing variables in {ini}"),
                "endif" => format!("Closed the open if in {ini}"),
                _ => format!("Gave the second sections in {ini} their own names"),
            };
            let b = crate::backups::take_fix(db, game, &m.id, &dir, std::slice::from_ref(&ini), &label)?;
            if let Err(e) = crate::xxmi::write_atomic(&ini_abs, &doc.to_bytes()) {
                crate::keys::settle(db, b, &dir);
                return Err(e);
            }
            b
        }
        "key" => {
            let (Some(section), Some(to)) = (fix.inis.first(), fix.to.as_deref()) else { return Err(changed()) };
            let raw = std::fs::read(&ini_abs)?;
            if !crate::keys::exact(&raw) { return Err(Error::Invalid(format!("{ini} has text gachamod can't keep exactly, so it left the file alone"))); }
            let mut doc = crate::keys::Doc::from_bytes(&raw);
            let (old, new) = crate::keys::repair_key(&mut doc, &ini, section, to)?;
            let label = format!("Changed the key of [{section}] in {ini} from {old} to {new}");
            let b = crate::backups::take_fix(db, game, &m.id, &dir, std::slice::from_ref(&ini), &label)?;
            if let Err(e) = crate::xxmi::write_atomic(&ini_abs, &doc.to_bytes()) {
                crate::keys::settle(db, b, &dir);
                return Err(e);
            }
            b
        }
        _ => return Err(Error::Invalid("gachamod doesn't know that fix. Check again".into())),
    };
    if m.loaded() { crate::devtools::mark_changed(game); }
    Ok(crate::backups::known_as(db, backup, Some(fix_name(game, &fix.kind))))
}

/// A repair's name in what players say about it (votes.rs).
fn fix_name(game: &str, kind: &str) -> String { format!("{game}/file/{kind}") }

/// What an ini's own [Constants] set its global variables to, by name in small letters.
pub(crate) fn starting_values(text: &str) -> HashMap<String, String> {
    declared_vars(&parse(text)).into_iter().filter_map(|(name, _, value)| Some((name, value?))).collect()
}

/// Declared global variables of one ini: (name, persist, default).
fn declared_vars(ini: &Ini) -> Vec<(String, bool, Option<String>)> {
    let mut out = Vec::new();
    for s in ini.sections.iter().filter(|s| s.lower == "constants") {
        for l in &s.lines {
            let toks: Vec<&str> = l.lkey.split_whitespace().collect();
            let Some((last, flags)) = toks.split_last() else { continue };
            let Some(name) = last.strip_prefix('$') else { continue };
            if name.is_empty() || name.contains('\\') || flags.is_empty() || !flags.iter().all(|f| matches!(*f, "global" | "persist" | "local")) { continue; }
            if !flags.contains(&"global") && !flags.contains(&"persist") { continue; }
            let default = Some(l.value.as_deref().map(norm_value).unwrap_or_else(|| "0".into()));
            out.push((name.to_string(), flags.contains(&"persist"), default));
        }
    }
    out
}

fn key_bindings(rel: &str, ini: &Ini) -> Vec<KeyBinding> {
    let mut out = Vec::new();
    for s in ini.sections.iter().filter(|s| s.lower.starts_with("key")) {
        let keys: Vec<String> = s.get("key").map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect();
        if keys.is_empty() { continue; }
        let labels: Vec<String> = keys.iter().map(|k| binding_label(k)).collect();
        let vars = s.lines.iter().filter_map(|l| {
            let name = l.lkey.strip_prefix('$')?;
            if name.is_empty() || name.contains('\\') || name.contains(' ') { return None; }
            let values = l.value.as_deref()?.split(',').map(str::trim).filter(|v| !v.is_empty()).map(norm_value).collect();
            Some(KeyVar { var: name.to_string(), values })
        }).collect();
        let kind = s.first("type").map(|t| t.trim().to_lowercase()).filter(|t| matches!(t.as_str(), "cycle" | "toggle" | "hold" | "activate")).unwrap_or_else(|| "activate".into());
        out.push(KeyBinding {
            ini: rel.to_string(), section: s.name.clone(), key: keys[0].clone(), label: labels[0].clone(),
            back: s.first("back").map(str::trim).filter(|b| !b.is_empty()).map(binding_label),
            kind, vars, condition: s.first("condition").map(|c| c.trim().to_string()).filter(|c| !c.is_empty()),
            keys, labels,
        });
    }
    out
}

/// Keys, options with their current values, and problems for one mod folder. `saved` are its saved values.
fn inspect_dir(dir: &Path, saved: &[VarValue], ctx: &LintCtx, character: bool) -> ModInspect {
    let inis = read_mod(dir);
    let mut out = ModInspect { inis: inis.iter().map(|m| m.rel.clone()).collect(), ..Default::default() };
    let mut hashes = BTreeSet::new();
    for m in &inis {
        let Ok(ini) = &m.parsed else { continue };
        let keys = key_bindings(&m.rel, ini);
        for (name, persist, default) in declared_vars(ini) {
            if !persist { continue; }
            let mut values: Vec<String> = Vec::new();
            let mut sections: Vec<&str> = Vec::new();
            for k in &keys {
                for kv in k.vars.iter().filter(|kv| kv.var == name) {
                    sections.push(&k.section);
                    for v in &kv.values { if !values.contains(v) { values.push(v.clone()); } }
                }
            }
            if let Some(d) = &default { if !values.contains(d) { values.insert(0, d.clone()); } }
            let current = saved.iter().find(|s| s.ini.eq_ignore_ascii_case(&m.rel) && s.var.eq_ignore_ascii_case(&name)).map(|s| norm_value(&s.value));
            if let Some(c) = &current { if !values.contains(c) { values.push(c.clone()); } }
            let switch = values.len() == 2 && values.iter().all(|v| v == "0" || v == "1");
            if values.iter().all(|v| v.parse::<f64>().is_ok()) {
                values.sort_by(|a, b| a.parse::<f64>().unwrap_or(0.0).total_cmp(&b.parse::<f64>().unwrap_or(0.0)));
            }
            let mut label = var_label(&name);
            if generic_label(&label) {
                if let Some(better) = sections.iter().map(|s| section_label(s)).find(|l| !generic_label(l)) { label = better; }
            }
            out.vars.push(VarInfo {
                ini: m.rel.clone(), var: name, persist, default, current, values, label,
                kind: if switch { "switch".into() } else { "list".into() }, names: BTreeMap::new(),
            });
        }
        out.keys.extend(keys);
        for s in ini.sections.iter().filter(|s| is_override(&s.lower)) { hashes.extend(s.get("hash").filter_map(norm_hash)); }
    }
    out.hash_count = hashes.len() as u32;
    // a merged mod's swap values show the variant names ("Swap: Raiden Kimono", not "Swap: 2")
    out.merged = crate::merged::info(dir);
    if let Some(mg) = &out.merged {
        for v in out.vars.iter_mut().filter(|v| v.ini.eq_ignore_ascii_case(&mg.ini) && v.var.eq_ignore_ascii_case(&mg.var)) {
            v.names = mg.variants.iter().map(|x| (x.value.clone(), x.name.clone())).collect();
        }
    }
    out.problems = lint_mod_ctx(dir, &inis, ctx, character);
    out.readmes = readmes(dir);
    out
}

/// Text files in the mod's root under 64 KB, with their first 8 KB.
fn readmes(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let lower = name.to_lowercase();
        if !(lower.ends_with(".txt") || lower.ends_with(".md")) || library::is_disabled_name(&name) { return None; }
        let meta = e.metadata().ok()?;
        if !meta.is_file() || meta.len() > 64 * 1024 || meta.len() == 0 { return None; }
        let mut text = decode(&std::fs::read(e.path()).ok()?);
        if text.len() > 8 * 1024 {
            let mut cut = 8 * 1024;
            while !text.is_char_boundary(cut) { cut -= 1; }
            text.truncate(cut);
        }
        let text = text.replace("\r\n", "\n");
        (!text.trim().is_empty()).then_some((name, text))
    }).collect();
    out.sort_by_key(|(n, _)| n.to_lowercase());
    out
}

/// The mod list, or empty while the library isn't built (Todo).
fn mods_or_empty(db: &Db, game: &str) -> Result<Vec<crate::model::ModEntry>> {
    match library::list(db, game) {
        Ok(l) => Ok(l),
        Err(Error::Todo(_)) => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Hash -> enabled mod indexes, for enabled mods only, and each mod's `Spans` by its index.
fn enabled_hashes(mods: &[crate::model::ModEntry]) -> (HashMap<String, Vec<usize>>, Vec<Spans>) {
    let mut by_hash: HashMap<String, Vec<usize>> = HashMap::new();
    let mut spans = vec![Spans::new(); mods.len()];
    let on: Vec<usize> = (0..mods.len()).filter(|&i| mods[i].enabled).collect();
    for &i in crate::progress::each(&on) {
        let f = quick_facts(Path::new(&mods[i].path));
        for h in f.active { by_hash.entry(h).or_default().push(i); }
        spans[i] = f.spans;
    }
    (by_hash, spans)
}

/// Hashes this many enabled mods share are common buffers (UI, effects), not conflicts.
const COMMON_HASH: usize = 5;

pub fn inspect(db: &Db, game: &str, id: &str) -> Result<ModInspect> {
    let m = library::get(db, game, id)?;
    let dir = PathBuf::from(&m.path);
    if !dir.is_dir() { return Err(Error::Invalid(format!("{}'s folder isn't there any more. Rescan to update the list", m.name))); }
    let mut saved = library::saved_vars(db, game, id).unwrap_or_default();
    if saved.is_empty() && m.loaded() {
        if let Ok(imp) = crate::games::importer_dir(db, game) { saved = user_vars(&imp, &m.rel_path).unwrap_or_default(); }
    }
    let mut out = inspect_dir(&dir, &saved, &LintCtx::of_game(db, game), m.character.is_some());
    out.mod_id = m.id.clone();
    if m.enabled {
        let mods = mods_or_empty(db, game).unwrap_or_default();
        let mine: HashSet<String> = quick_facts(&dir).active.into_iter().collect();
        let (by_hash, spans) = crate::progress::aside(0.0, 1.0, || enabled_hashes(&mods));
        let ignored = ignored_pairs(db, game);
        // the same rules as the Conflict tag on the card (library::compute_conflicts)
        let live = crate::live::groups_by_mod(db, game);
        let my_group = live.get(&m.id);
        let mut shared: HashMap<usize, Vec<String>> = HashMap::new();
        for h in &mine {
            let Some(list) = by_hash.get(h) else { continue };
            let groups = rival_groups(list.clone(), h, &spans);
            let Some(list) = groups.iter().find(|g| g.iter().any(|&i| mods[i].id == m.id)) else { continue };
            if list.len() < 2 || list.len() >= COMMON_HASH { continue; }
            for &i in list {
                let same_group = my_group.is_some() && live.get(&mods[i].id) == my_group;
                if mods[i].id != m.id && !same_group && !ignored.contains(&pair_key(&m.id, &mods[i].id)) && !library::fit_together(&m, &mods[i]) { shared.entry(i).or_default().push(h.clone()); }
            }
        }
        let parts = if shared.is_empty() { HashMap::new() } else { parts_by_hash(&dir) };
        let mut c: Vec<ConflictRef> = shared.into_iter().map(|(i, hs)| ConflictRef {
            mod_id: mods[i].id.clone(), name: mods[i].name.clone(), shared: hs.len() as u32, parts: part_names(&parts, &hs),
            hashes: { let mut v = hs.clone(); v.sort(); v },
        }).collect();
        c.sort_by(|a, b| b.shared.cmp(&a.shared).then_with(|| a.name.cmp(&b.name)));
        out.conflicts = c;
    }
    Ok(out)
}

/// Save one variable value for a mod in d3dx_user.ini. Refused while the game runs (it writes its own values when
/// it closes). A mod that is off keeps the value in gachamod's store until it is turned on.
pub fn set_var(db: &Db, game: &str, id: &str, value: &VarValue) -> Result<()> {
    let m = library::get(db, game, id)?;
    if crate::launch::running(game) {
        return Err(Error::Conflict("Close the game first. It overwrites saved options when it closes".into()));
    }
    let value = VarValue { ini: value.ini.replace('\\', "/"), var: value.var.trim_start_matches('$').to_lowercase(), value: norm_value(&value.value) };
    if m.loaded() {
        set_user_vars(&crate::games::importer_dir(db, game)?, &m.rel_path, std::slice::from_ref(&value))?;
    } else {
        let mut all = library::saved_vars(db, game, id).unwrap_or_default();
        all.retain(|v| !(v.ini.eq_ignore_ascii_case(&value.ini) && v.var.eq_ignore_ascii_case(&value.var)));
        all.push(value);
        library::stash_vars(db, game, id, &all)?;
    }
    crate::devtools::mark_changed(game);
    Ok(())
}

/// Group enabled mods by the hashes they share (each group is an exact set of mods with the hashes they all
/// override). Hashes five or more enabled mods share are left out.
// ── ignored conflicts ──

fn ignored_key(game: &str) -> String { format!("{game}.conflicts.ignored") }

/// Two mods as one ignore-list entry, the same whichever comes first.
pub(crate) fn pair_key(a: &str, b: &str) -> String { if a <= b { format!("{a}+{b}") } else { format!("{b}+{a}") } }

/// Pairs of mods whose conflict the user said to ignore.
pub(crate) fn ignored_pairs(db: &Db, game: &str) -> HashSet<String> {
    db.setting_json::<Vec<String>>(&ignored_key(game)).ok().flatten().unwrap_or_default().into_iter().collect()
}

/// Ignore the conflict between these mods (every pair of them), or stop ignoring it. The mods stay as they are.
pub fn ignore_conflict(db: &Db, game: &str, ids: &[String], on: bool) -> Result<()> {
    ignore_conflicts(db, game, std::slice::from_ref(&ids.to_vec()), on)
}

/// `ignore_conflict` for several conflicts at once, with one save and one recount. Each group's mods are paired only
/// with each other, never with another group's.
pub fn ignore_conflicts(db: &Db, game: &str, groups: &[Vec<String>], on: bool) -> Result<()> {
    let mut set = ignored_pairs(db, game);
    for ids in groups {
        for a in ids {
            for b in ids {
                if a == b { continue; }
                if on { set.insert(pair_key(a, b)); } else { set.remove(&pair_key(a, b)); }
            }
        }
    }
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    db.set_setting_json(&ignored_key(game), &list)?;
    library::recount_conflicts(db, game);
    Ok(())
}

/// Take a conflict's shared parts out of one mod: each override section in its inis that changes one of `hashes`
/// is commented out with ";", so the other mod shows those parts and this one keeps the rest. A backup undoes it.
pub fn drop_overrides(db: &Db, game: &str, id: &str, hashes: &[String]) -> Result<crate::backups::Backup> {
    let m = library::get(db, game, id)?;
    let dir = PathBuf::from(&m.path);
    if !dir.is_dir() { return Err(Error::Invalid(format!("{}'s folder isn't there any more. Rescan to update the list", m.name))); }
    let want: HashSet<String> = hashes.iter().filter_map(|h| norm_hash(h)).collect();
    let mut edits: Vec<(PathBuf, String, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut sections = 0;
    for (path, rel) in mod_inis(&dir) {
        let Ok(raw) = std::fs::read(&path) else { continue };
        let mut doc = crate::keys::Doc::from_bytes(&raw);
        let heads: Vec<(usize, String)> = doc.lines.iter().enumerate()
            .filter_map(|(i, l)| crate::keys::header_name(l).map(|n| (i, n.to_ascii_lowercase()))).collect();
        let mut hit = false;
        for (k, (start, name)) in heads.iter().enumerate() {
            if !is_override(name) { continue; }
            let end = heads.get(k + 1).map(|(i, _)| *i).unwrap_or(doc.lines.len());
            let shared = doc.lines[start + 1..end].iter()
                .any(|l| crate::keys::kv(l).is_some_and(|(key, v)| key == "hash" && norm_hash(v).is_some_and(|h| want.contains(&h))));
            if !shared { continue; }
            for line in &mut doc.lines[*start..end] {
                let t = line.trim_start();
                if !t.is_empty() && !t.starts_with(';') { *line = format!(";{line}"); }
            }
            hit = true;
            sections += 1;
        }
        if !hit { continue; }
        if !crate::keys::exact(&raw) { return Err(Error::Invalid(format!("{rel} has text gachamod can't keep exactly, so it left the file alone"))); }
        edits.push((path, rel.replace('\\', "/"), raw, doc.to_bytes()));
    }
    if edits.is_empty() { return Err(Error::Invalid(format!("{} no longer changes those parts. Check again", m.name))); }
    let files: Vec<String> = edits.iter().map(|(_, rel, ..)| rel.clone()).collect();
    let label = format!("Took {} out of {}", if sections == 1 { "1 shared part".to_string() } else { format!("{sections} shared parts") }, m.name);
    let backup = crate::backups::take_fix(db, game, &m.id, &dir, &files, &label)?;
    let writes: Vec<(&Path, &[u8], &[u8])> = edits.iter().map(|(p, _, old, new)| (p.as_path(), old.as_slice(), new.as_slice())).collect();
    if let Err(e) = crate::keys::write_all(&writes) {
        crate::keys::settle(db, backup, &dir);
        return Err(e);
    }
    if m.loaded() { crate::devtools::mark_changed(game); }
    library::recount_conflicts(db, game);
    Ok(backup)
}

pub fn conflicts(db: &Db, game: &str) -> Result<Vec<ConflictGroup>> {
    let mods = mods_or_empty(db, game)?;
    let ignored = ignored_pairs(db, game);
    // reading every mod's hashes is most of the wait; naming the shared parts of each group is the rest
    let (by_hash, spans) = crate::progress::part(0.0, 0.8, || enabled_hashes(&mods));
    let mut groups: BTreeMap<Vec<usize>, Vec<String>> = BTreeMap::new();
    for (h, mut list) in by_hash {
        list.sort_unstable();
        list.dedup();
        for list in rival_groups(list, &h, &spans) {
            if list.len() < 2 || list.len() >= COMMON_HASH { continue; }
            if list.iter().enumerate().all(|(n, &a)| list[n + 1..].iter().all(|&b| library::fit_together(&mods[a], &mods[b]))) { continue; }
            groups.entry(list).or_default().push(h.clone());
        }
    }
    // a mod is the first of many groups: its folder is walked once, not once per group
    let mut parts_of: HashMap<usize, HashMap<String, Vec<String>>> = HashMap::new();
    let mut out: Vec<ConflictGroup> = crate::progress::aside(0.8, 1.0, || crate::progress::each(groups).map(|(idx, mut hashes)| {
        hashes.sort();
        let n = hashes.len() as u32;
        let first = mods[idx[0]].character.clone();
        let character = first.filter(|c| idx.iter().all(|&i| mods[i].character.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(c))));
        let parts = part_names(parts_of.entry(idx[0]).or_insert_with(|| parts_by_hash(Path::new(&mods[idx[0]].path))), &hashes);
        let all_ignored = idx.iter().all(|&a| idx.iter().all(|&b| a == b || ignored.contains(&pair_key(&mods[a].id, &mods[b].id))));
        ConflictGroup {
            mods: idx.iter().map(|&i| ConflictRef { mod_id: mods[i].id.clone(), name: mods[i].name.clone(), shared: n, parts: parts.clone(), hashes: Vec::new() }).collect(),
            hashes, character, ignored: all_ignored,
        }
    }).collect());
    out.sort_by(|a, b| b.hashes.len().cmp(&a.hashes.len()));
    Ok(out)
}

/// Problems for every mod, on or off. Mods without problems are left out.
pub fn lint(db: &Db, game: &str) -> Result<Vec<ModProblems>> {
    let mods = mods_or_empty(db, game)?;
    let off = mods.iter().filter(|m| !m.loaded()).map(|m| (m.id.clone(), PathBuf::from(&m.path))).collect();
    let ctx = LintCtx::of_game(db, game).with_off(off);
    let mut out = Vec::new();
    for m in crate::progress::each(&mods) {
        let dir = Path::new(&m.path);
        if !dir.is_dir() { continue; }
        let mut problems = lint_mod_ctx(dir, &read_mod(dir), &ctx, m.character.is_some());
        // (a game with a list of fixes says so there)
        if let Some(why) = crate::fixes::known_harm(game, m.source.as_ref()) { problems.insert(0, problem("harmful", "bad", None, why)); }
        let page = crate::votes::page_of(m.source.as_ref());
        let votes = problems.iter().filter_map(|p| { let f = p.fix.as_ref()?; Some((f.kind.clone(), crate::votes::about(&fix_name(game, &f.kind), page)?)) }).collect();
        if !problems.is_empty() {
            out.push(ModProblems { mod_id: m.id.clone(), name: m.name.clone(), enabled: m.enabled, source: m.source.clone(), problems, votes });
        }
    }
    Ok(out)
}

/// The names of the files one mod's inis need that aren't in its folder, for what a new download brings back.
pub fn missing_files(shared: &crate::db::Shared, game: &str, id: &str) -> Vec<String> {
    let found = shared.lock().ok().and_then(|db| library::get(&db, game, id).ok().map(|m| (PathBuf::from(m.path), LintCtx::of_game(&db, game))));
    let Some((dir, ctx)) = found else { return Vec::new() };
    let mut names: Vec<String> = lint_mod_ctx(&dir, &read_mod(&dir), &ctx, false).into_iter().filter(|p| p.kind == "missing_file").flat_map(|p| p.files).collect();
    names.sort();
    names.dedup();
    names
}

/// Which mods (on or off) override a hash, any case, with or without 0x.
pub fn hash_lookup(db: &Db, game: &str, hash: &str) -> Result<Vec<HashHit>> {
    let Some(want) = norm_hash(hash) else {
        return Err(Error::Invalid("That isn't a hash. Hashes look like 7a8b9c0d (8 letters and digits, 0-9 and a-f)".into()));
    };
    let mods = mods_or_empty(db, game)?;
    let mut out = Vec::new();
    for m in crate::progress::each(&mods) {
        for (abs, rel) in mod_inis(Path::new(&m.path)) {
            let Some(f) = cached_facts(&abs) else { continue };
            for (section, h, ..) in &f.hashes {
                if *h == want { out.push(HashHit { mod_id: m.id.clone(), name: m.name.clone(), ini: rel.clone(), section: section.clone(), enabled: m.enabled }); }
            }
        }
    }
    out.sort_by(|a, b| b.enabled.cmp(&a.enabled).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gachamod-ini-{name}-{}", library::new_id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn spread_keeps_the_order() {
        for n in [3u32, 100] {
            let items: Vec<u32> = (0..n).collect();
            assert_eq!(spread(&items, |x| x * 2), items.iter().map(|x| x * 2).collect::<Vec<_>>());
        }
    }

    #[test]
    fn decodes_boms() {
        assert_eq!(decode(b"\xEF\xBB\xBFabc"), "abc");
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain("[Key]".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
        assert_eq!(decode(&le), "[Key]");
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain("x=1".encode_utf16().flat_map(|u| u.to_be_bytes())).collect();
        assert_eq!(decode(&be), "x=1");
        assert_eq!(decode(b"a\xFFb"), "a\u{fffd}b");
    }

    #[test]
    fn labels_keys() {
        assert_eq!(binding_label("ctrl alt VK_UP"), "Ctrl+Alt+Up");
        assert_eq!(binding_label("alt ctrl up"), "Ctrl+Alt+Up");
        assert_eq!(binding_label("no_modifiers x"), "X");
        assert_eq!(binding_label("VK_NUMPAD1"), "Num 1");
        assert_eq!(binding_label("no_ctrl no_alt VK_F5"), "F5");
        assert_eq!(binding_label("VK_OEM_4"), "[");
        assert_eq!(binding_label("0x41"), "A");
        assert_eq!(binding_label("XB_A"), "Pad A");
        assert_eq!(binding_label("XB_LEFT_TRIGGER"), "Pad LT");
        assert_eq!(binding_label("XB2_RIGHT_SHOULDER"), "Pad 2 RB");
        assert_eq!(binding_label("shift 5"), "Shift+5");
        assert_eq!(binding_label("VK_PRIOR"), "Page Up");
    }

    #[test]
    fn formats_like_3dmigoto() {
        assert_eq!(format_g9(1.0), "1");
        assert_eq!(format_g9(0.5), "0.5");
        assert_eq!(format_g9(-2.0), "-2");
        assert_eq!(format_g9(0.0), "0");
        assert_eq!(format_g9(123456789.0), "123456789");
        assert_eq!(format_g9(1e10), "1e+10");
        assert_eq!(format_g9(0.0001), "0.0001");
        assert_eq!(format_g9(0.00001), "1e-05");
        assert_eq!(norm_value(" 1.000 "), "1");
        assert_eq!(norm_value("abc"), "abc");
    }

    #[test]
    fn labels_vars() {
        assert_eq!(var_label("swapvar"), "Swap");
        assert_eq!(var_label("jacket_off"), "Jacket off");
        assert_eq!(section_label("KeyJacket"), "Jacket");
        assert_eq!(section_label("KeyToggleCoat"), "Toggle coat");
        assert_eq!(section_label("Key_hat_2"), "Hat 2");
        assert!(generic_label("Swap"));
        assert!(generic_label("Swap 2"));
        assert!(!generic_label("Jacket"));
    }

    const MOD_INI: &str = "; a comment\r\nnamespace = ignored\r\n[Constants]\r\nglobal persist $swapvar = 0\r\npersist global $jacket = 1\r\nglobal $active\r\nglobal persist $hat\r\n\
        [Present]\r\npost $active = 0\r\n# not a comment = 1\r\n[KeySwap]\r\ncondition = $active == 1\r\nkey = VK_DOWN\r\nkey = XB_A\r\nback = VK_UP\r\ntype = cycle\r\n$swapvar = 0,1,2,\r\n\
        [keyjacket]\r\nkey = ctrl alt j\r\ntype = toggle\r\n$jacket = 0\r\n[KeyBroken]\r\ntype = cycle\r\n[TextureOverrideBody]\r\nhash = 0xABCDEF12\r\nrun = CommandListBody\r\n\
        [ShaderOverrideX]\r\nhash = 1234\r\n[CommandListBody]\r\n[TextureOverrideFace]\r\nhash = 11112222\r\nrun = CommandListGone\r\nps-t0 = ResourceFace\r\n[ResourceBody]\r\nfilename = Textures\\Body.dds\r\n[ResourceFace]\r\nfilename = face.dds\r\n";

    fn write_mod(dir: &Path) {
        fs::create_dir_all(dir.join("textures")).unwrap();
        fs::write(dir.join("mod.ini"), MOD_INI).unwrap();
        fs::write(dir.join("textures/body.dds"), b"x").unwrap();
        fs::write(dir.join("DISABLED old.ini"), "[TextureOverrideOld]\nhash = deadbeef\n").unwrap();
        fs::create_dir_all(dir.join("DISABLED_backup")).unwrap();
        fs::write(dir.join("DISABLED_backup/x.ini"), "[TextureOverrideOld]\nhash = cafebabe\n").unwrap();
        fs::write(dir.join("desktop.ini"), "[.ShellClassInfo]\n").unwrap();
        fs::write(dir.join("readme.txt"), "Press down to swap.").unwrap();
    }

    #[test]
    fn quick_facts_tell_drawing_from_hiding() {
        // as real mods write them: a GIMI part, a WWMI component inside its ifs, a merged ini that draws in a command
        // list, a texture swap, a mesh that is only hidden, a shader, and a menu module that only calls its host
        let ini = parse("[TextureOverrideBodyIB]\nhash = 0011aabb\nhandling = skip\ndrawindexed = auto\n\
            [TextureOverrideBody]\nhash = 0x0011AABB\nmatch_first_index = 0\nib = ResourceBodyIB\nps-t0 = ResourceDiffuse\n\
            [TextureOverrideComponent1]\nhash = ce9406a1\nmatch_first_index = 18798\nmatch_index_count = 26106\n$object_detected = 1\nif $mod_enabled\n    handling = skip\n    drawindexed = 26106, 18798, 0\nendif\n\
            [TextureOverrideHead]\nhash = 22222222\nrun = CommandListHead\n[CommandListHead]\nif $swapvar == 0\nrun = CommandListHeadA\nendif\nrun = CommandListHead\n[CommandListHeadA]\nvb0 = ResourceHead\n\
            [TextureOverrideTexture0]\nhash = 33333333\nmatch_priority = 0\nthis = ResourceTexture0\n\
            [TextureOverrideSkirt]\nhash = 44444444\nhandling = skip\n[TextureOverrideOldSkirt]\nhash = 45454545\nib = null\n\
            [ShaderOverridePortrait]\nhash = ea5e7d0bbe2bedc0\nhandling = skip\nps-t100 = ResourceFace\ndraw = 4, 0\n\
            [TextureOverrideModule]\nhash = 55555555\nrun = CommandListIsModuleOn\nrun = CommandList\\Host\\Menu\\SetCallback\n[CommandListIsModuleOn]\n$module = 1\n");
        let f = add_up(std::iter::once(Some(Arc::new(facts_of(&ini)))));
        let draws: Vec<(&str, &str)> = f.draws.iter().map(|(h, i)| (h.as_str(), i.as_str())).collect();
        assert_eq!(draws, [("0011aabb", ""), ("0011aabb", "0"), ("22222222", ""), ("ce9406a1", "18798")]);
        assert_eq!(f.swaps, ["33333333"]);
    }

    #[test]
    fn quick_facts_skip_disabled() {
        let d = temp("quick");
        write_mod(&d);
        let f = quick_facts(&d);
        assert_eq!(f.ini_count, 1);
        assert!(f.has_keys);
        assert_eq!(f.hashes, vec!["00001234", "11112222", "abcdef12"]);
        // [ShaderOverrideX] only names its hash, so it changes nothing and conflicts leave it out
        assert_eq!(f.active, vec!["11112222", "abcdef12"]);
        // a mod folder that is itself DISABLED still counts its own files
        let off = d.join("DISABLED Coca Cola");
        fs::create_dir_all(&off).unwrap();
        fs::write(off.join("a.ini"), "[Key1]\nkey = x\n").unwrap();
        assert_eq!(quick_facts(&off).ini_count, 1);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn inspects_keys_vars_and_problems() {
        let d = temp("inspect");
        write_mod(&d);
        let saved = vec![VarValue { ini: "mod.ini".into(), var: "swapvar".into(), value: "2.0".into() }];
        let r = inspect_dir(&d, &saved, &LintCtx::near(&d), false);
        assert_eq!(r.inis, vec!["mod.ini"]);
        assert_eq!(r.keys.len(), 2);
        let swap = &r.keys[0];
        assert_eq!(swap.labels, vec!["Down", "Pad A"]);
        assert_eq!(swap.back.as_deref(), Some("Up"));
        assert_eq!(swap.kind, "cycle");
        assert_eq!(swap.vars[0].values, vec!["0", "1", "2"]);
        assert_eq!(swap.condition.as_deref(), Some("$active == 1"));
        assert_eq!(r.keys[1].label, "Ctrl+Alt+J");
        assert_eq!(r.vars.len(), 3);
        let v = |n: &str| r.vars.iter().find(|v| v.var == n).unwrap();
        assert_eq!(v("swapvar").current.as_deref(), Some("2"));
        assert_eq!(v("swapvar").kind, "list");
        assert_eq!(v("swapvar").label, "Swap");
        assert_eq!(v("jacket").kind, "switch");
        assert_eq!(v("jacket").label, "Jacket");
        assert_eq!(v("jacket").default.as_deref(), Some("1"));
        assert_eq!(v("hat").default.as_deref(), Some("0"));
        assert_eq!(r.hash_count, 3);
        let kinds: Vec<&str> = r.problems.iter().map(|p| p.kind.as_str()).collect();
        assert!(kinds.contains(&"no_key"), "{kinds:?}");
        assert!(kinds.contains(&"missing_section"), "{kinds:?}");
        assert!(r.problems.iter().any(|p| p.kind == "missing_file" && p.detail.contains("face.dds")), "{:?}", r.problems);
        assert!(!r.problems.iter().any(|p| p.detail.contains("Body.dds")));
        assert_eq!(r.readmes.len(), 1);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn lints_empty_and_missing_inis() {
        let d = temp("lint");
        assert_eq!(lint_mod(&d, &read_mod(&d))[0].kind, "no_ini");
        // what is made for something else isn't a broken mod, just in the wrong place
        for (file, text, line) in [("overtone.mod.toml", "id = \"x\"\n", "This mod is made for Timbre, "), ("mod.ini", "[Mod]\nformat = 1\n", "This mod is made for Endfield Framework (EFF), "),
            ("preset.addon64", "x", "This file is for ReShade, not a mod. "), ("tool.exe", "x", "This is a program or script, ")] {
            let e = d.join(file.split('.').next().unwrap());
            fs::create_dir_all(&e).unwrap();
            fs::write(e.join(file), text).unwrap();
            let ps = lint_mod(&e, &read_mod(&e));
            assert_eq!(ps.iter().map(|p| (p.kind.as_str(), p.severity.as_str())).collect::<Vec<_>>(), [("no_ini", "warn")], "{file}");
            assert!(ps[0].detail.starts_with(line), "{}", ps[0].detail);
            fs::remove_dir_all(&e).unwrap();
        }
        fs::write(d.join("a.ini"), "; only a comment\n").unwrap();
        assert_eq!((lint_mod(&d, &read_mod(&d))[0].kind.as_str(), lint_mod(&d, &read_mod(&d))[0].severity.as_str()), ("bad_ini", "bad"));
        // its author wrote the section and turned it off
        fs::write(d.join("a.ini"), ";[TextureOverrideIcon]\n;hash =\n;this = ResourceIcon\n").unwrap();
        assert_eq!(lint_mod(&d, &read_mod(&d))[0].severity, "warn");
        fs::remove_dir_all(&d).unwrap();
    }

    fn lint_dir(d: &Path) -> Vec<Problem> { lint_mod(d, &read_mod(d)) }

    #[test]
    fn a_merged_ini_with_its_variants_on_keeps_the_merged_one() {
        let d = temp("merged");
        let variant = "[TextureOverrideBody]\nhash = 78d10c03\nps-t0 = ResourceDiffuse\n[ResourceDiffuse]\nfilename = Diffuse.dds\n";
        for v in ["1 - Detailed", "2 - Ripped"] {
            fs::create_dir_all(d.join(v)).unwrap();
            fs::write(d.join(v).join("Stelle.ini"), variant).unwrap();
            fs::write(d.join(v).join("Diffuse.dds"), "x").unwrap();
        }
        fs::write(d.join("Merged.ini"), "[KeySwap]\nkey = 8\n$swapvar = 0,1\n[TextureOverrideBody]\nhash = 78d10c03\nrun = CommandListBody\n\
            [CommandListBody]\nif $swapvar == 0\nps-t0 = ResourceDiffuse.0\nelse if $swapvar == 1\nps-t0 = ResourceDiffuse.1\nendif\n\
            [ResourceDiffuse.0]\nfilename = .\\1 - Detailed\\Diffuse.dds\n[ResourceDiffuse.1]\nfilename = .\\2 - Ripped\\Diffuse.dds\n").unwrap();
        let ps: Vec<Problem> = lint_dir(&d).into_iter().filter(|p| p.kind == "overlap").collect();
        assert_eq!(ps.len(), 1, "one problem, not a second plain overlap: {ps:?}");
        assert_eq!(ps[0].severity, "bad");
        assert_eq!(ps[0].detail, "Merged.ini already switches between 2 variants, but the variant inis are on too, so they draw over each other in game. Keep only Merged.ini on");
        let fix = ps[0].fix.as_ref().unwrap();
        assert_eq!((fix.kind.as_str(), fix.ini.as_deref()), ("keep", Some("Merged.ini")));
        assert_eq!(fix.inis.len(), 3);
        assert_eq!(merged_with_sources(&d).len(), 1);

        // once the variants are off, nothing is left to report
        for v in ["1 - Detailed", "2 - Ripped"] { fs::rename(d.join(v).join("Stelle.ini"), d.join(v).join("DISABLED_Stelle.ini")).unwrap(); }
        assert!(lint_dir(&d).iter().all(|p| p.kind != "overlap"));
        assert!(merged_with_sources(&d).is_empty());

        // a mod that just keeps its variants in folders, with no ini loading from them, isn't a merge
        let d2 = temp("variants");
        for v in ["A", "B"] { fs::create_dir_all(d2.join(v)).unwrap(); fs::write(d2.join(v).join("Stelle.ini"), variant).unwrap(); }
        fs::write(d2.join("Other.ini"), "[TextureOverrideBody]\nhash = 78d10c03\n").unwrap();
        assert!(merged_with_sources(&d2).is_empty());
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&d2);
    }

    #[test]
    fn importer_command_lists_count() {
        // ZZMI defines [CommandListSkinTexture] in Core/ZZMI/main.ini; a mod that runs it isn't missing anything
        let root = temp("importer");
        fs::write(root.join("d3dx.ini"), "[Constants]\n").unwrap();
        fs::create_dir_all(root.join("Core/ZZMI")).unwrap();
        fs::write(root.join("Core/ZZMI/main.ini"), "[CommandListSkinTexture]\nrun = x\n").unwrap();
        let d = root.join("Mods/Roxy");
        fs::create_dir_all(&d).unwrap();
        // the exporter template's credit popup is never missing, since loaders with warnings off never show it
        fs::write(d.join("a.ini"), "[TextureOverrideBody]\nhash = 0011aabb\nrun = CommandListSkinTexture\nrun = CommandListNope\n[Present]\nrun = CommandListCreditInfo\n").unwrap();
        let ps = lint_dir(&d);
        let missing: Vec<&Problem> = ps.iter().filter(|p| p.kind == "missing_section").collect();
        assert_eq!(missing.len(), 1, "{missing:?}");
        assert_eq!(missing[0].detail, "a.ini runs [CommandListNope], which isn't in the mod. That step is skipped");
        // a note: skipping a list rarely changes what shows
        assert_eq!(missing[0].severity, "info");
        // the same list in one of the mod's turned-off inis: named, as a note, not "isn't in the mod"
        fs::write(d.join("DISABLED_extra.ini"), "[CommandListNope]\nrun = x\n").unwrap();
        let ps = lint_dir(&d);
        let p: Vec<&Problem> = ps.iter().filter(|p| p.kind == "missing_section").collect();
        assert_eq!(p.len(), 1, "{ps:?}");
        assert_eq!(p[0].severity, "info");
        assert_eq!(p[0].detail, "a.ini runs [CommandListNope], which is in DISABLED_extra.ini. That file is turned off, so the step is skipped");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_ini_with_none_of_its_model_files_is_broken() {
        // an add-on's ini (new legs for another mod) installed on its own: no .buf or .ib it draws with is here
        let d = temp("addon");
        let legs = "[TextureOverrideBelleLegs]\nhash = 0a1b2c3d\nhandling = skip\nvb0 = ResourceLegsPosition\nib = ResourceLegsIB\nps-t0 = ResourceLegsDiffuse\ndrawindexed = auto\n\
            [ResourceLegsPosition]\nfilename = Meshes\\LegsPosition.buf\n[ResourceLegsIB]\nfilename = Meshes\\Legs.ib\n[ResourceLegsDiffuse]\nfilename = LegsDiffuse.dds\n";
        fs::write(d.join("legs.ini"), legs).unwrap();
        let ps = lint_dir(&d);
        let broken: Vec<&Problem> = ps.iter().filter(|p| p.kind == "missing_file").collect();
        // one problem for the whole ini, not a warning per file
        assert_eq!(broken.len(), 1, "{ps:?}");
        assert_eq!(broken[0].severity, "bad");
        assert_eq!(broken[0].detail, "legs.ini draws with 2 model files that aren't in the mod folder, so the mod doesn't show in game and the character shows with parts missing. If it's an add-on for another mod, the mod's page says which one");
        assert_eq!(broken[0].fix.as_ref().map(|f| f.kind.as_str()), Some("page"));
        let mut files = broken[0].files.clone();
        files.sort();
        assert_eq!(files, ["Legs.ib", "LegsDiffuse.dds", "LegsPosition.buf"]);

        // one model file, and no `handling = skip`: only the mod is missing in game
        fs::write(d.join("legs.ini"), "[TextureOverrideLegs]\nhash = 0a1b2c3d\nib = ResourceLegsIB\n[ResourceLegsIB]\nfilename = Legs.ib\n").unwrap();
        let ps = lint_dir(&d);
        assert_eq!(ps.iter().filter(|p| p.kind == "missing_file").map(|p| p.detail.as_str()).collect::<Vec<_>>(),
            ["legs.ini draws with Legs.ib, which isn't in the mod folder, so the mod doesn't show in game. If it's an add-on for another mod, the mod's page says which one"]);

        // one of the model files is here: other parts may draw, this one doesn't, and its texture is a warning as before
        fs::write(d.join("legs.ini"), legs).unwrap();
        fs::create_dir_all(d.join("Meshes")).unwrap();
        fs::write(d.join("Meshes/Legs.ib"), b"x").unwrap();
        let ps = lint_dir(&d);
        let p: Vec<(&str, &str)> = ps.iter().filter(|p| p.kind == "missing_file").map(|p| (p.severity.as_str(), p.detail.as_str())).collect();
        assert_eq!(p, [("bad", "legs.ini needs Meshes/LegsPosition.buf, which isn't in the mod folder, so that part is missing in the game"),
            ("warn", "legs.ini needs LegsDiffuse.dds, which isn't in the mod folder, so that part can look wrong in game")]);
        assert!(ps.iter().all(|p| p.fix.is_none()));
        // textures alone missing are never the add-on case
        fs::write(d.join("Meshes/LegsPosition.buf"), b"x").unwrap();
        let ps = lint_dir(&d);
        assert!(ps.iter().all(|p| p.severity != "bad"), "{ps:?}");
        fs::remove_dir_all(&d).unwrap();
    }

    /// The mod of the first start whose body wasn't in its download: the hat was there, so nothing said the mod is broken.
    #[test]
    fn a_part_without_its_buffers_is_broken() {
        let d = temp("body");
        let part = |n: &str, draw: &str| format!("[TextureOverride{n}Position]\nhash = 0a1b2c3d\nvb0 = Resource{n}Position\n[TextureOverride{n}IB]\nhash = 1a1b2c3d\nhandling = skip\n\
            [TextureOverride{n}A]\nhash = 1a1b2c3d\nmatch_first_index = 0\nib = Resource{n}AIB\nps-t3 = Resource{n}ADiffuse\n{draw}\n\
            [Resource{n}Position]\ntype = Buffer\nfilename = {n}Position.buf\n[Resource{n}AIB]\ntype = Buffer\nfilename = {n}A.ib\n[Resource{n}ADiffuse]\nfilename = {n}ADiffuse.dds\n");
        for f in ["HatPosition.buf", "HatA.ib", "HatADiffuse.dds"] { fs::write(d.join(f), b"x").unwrap(); }
        let said = |body: &str| -> Vec<(String, Vec<String>)> {
            fs::write(d.join("Tea.ini"), part("Hat", "drawindexed = 9, 0, 0") + &part("Body", body)).unwrap();
            lint_dir(&d).into_iter().map(|p| (p.severity, p.files)).collect()
        };
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let whole = vec![("bad".to_string(), list(&["BodyPosition.buf", "BodyA.ib"])), ("warn".to_string(), list(&["BodyADiffuse.dds"]))];
        assert_eq!(said("drawindexed = 100, 0, 0"), whole);
        assert_eq!(said(""), whole, "without its vertices nothing draws it either way");
        // the index buffer alone: gone from a part the ini draws itself, or left out by the author to hide the part
        fs::write(d.join("BodyPosition.buf"), b"x").unwrap();
        fs::write(d.join("BodyADiffuse.dds"), b"x").unwrap();
        assert_eq!(said("drawindexed = 100, 0, 0"), [("bad".to_string(), list(&["BodyA.ib"]))]);
        for hidden in ["", "drawindexed = auto"] { assert_eq!(said(hidden), [("warn".to_string(), list(&["BodyA.ib"]))], "{hidden}"); }
        fs::write(d.join("Tea.ini"), "[TextureOverrideComponent0]\nhash = 0a1b2c3d\nrun = CommandListBuffers\ndrawindexed = 100, 0, 0\n[CommandListBuffers]\nib = ResourceIndex\nvb0 = ResourceBodyPosition\n\
            [ResourceIndex]\nfilename = Index.buf\n[ResourceBodyPosition]\nfilename = BodyPosition.buf\n").unwrap();
        assert_eq!(lint_dir(&d).iter().map(|p| (p.severity.as_str(), p.files.clone())).collect::<Vec<_>>(), [("bad", list(&["Index.buf"]))]);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_wwmi_texture_with_the_same_hash_is_offered() {
        // WWMI names textures after the parts and the hash: a re-export for other parts keeps the hash
        let d = temp("thash");
        fs::write(d.join("mod.ini"), "[TextureOverrideBody]\nhash = 11112222\nps-t0 = ResourceTex\n[ResourceTex]\nfilename = Textures/Components-0-1 t=946ec36c.dds\n").unwrap();
        fs::create_dir_all(d.join("Textures")).unwrap();
        fs::write(d.join("Textures/Components-2-3 t=946ec36c.dds"), b"x").unwrap();
        fs::write(d.join("Textures/Components-0-1 t=0000aaaa.dds"), b"x").unwrap();
        let ps = lint_dir(&d);
        let p: Vec<&Problem> = ps.iter().filter(|p| p.kind == "missing_file").collect();
        assert_eq!(p.len(), 1, "{ps:?}");
        let fix = p[0].fix.as_ref().expect("a point fix");
        assert_eq!(fix.kind, "point");
        assert!(fix.to.as_deref().is_some_and(|t| t.ends_with("Components-2-3 t=946ec36c.dds")), "{fix:?}");
        // two files with that hash: no way to tell which, so no fix
        fs::write(d.join("Textures/Components-4-5 t=946ec36c.dds"), b"x").unwrap();
        let ps = lint_dir(&d);
        assert!(ps.iter().filter(|p| p.kind == "missing_file").all(|p| p.fix.is_none()), "{ps:?}");
        // a name that only looks like it (no 8-digit hash) isn't matched
        fs::write(d.join("mod.ini"), "[TextureOverrideBody]\nhash = 11112222\nps-t0 = ResourceTex\n[ResourceTex]\nfilename = Body t=12.dds\n").unwrap();
        fs::write(d.join("Other t=12.dds"), b"x").unwrap();
        let ps = lint_dir(&d);
        assert!(ps.iter().filter(|p| p.kind == "missing_file").all(|p| p.fix.is_none()), "{ps:?}");
        fs::remove_dir_all(&d).unwrap();
    }

    const REMAP_INI: &str ="[TextureOverrideRemap]\nhash = fe5c0180\nrun = CommandListRemap\n[CommandListRemap]\nvb1 = ResourceRemap.0\nib = ResourceBodyIB\n\
        [ResourceRemap.0]\nfilename = .\\Regular\\RaidenShogunRemapBlend.buf\n[ResourceBodyIB]\nfilename = Body.ib\n[ResourceDressIB]\nfilename = Dress.ib\n";

    fn write_remap_mod(d: &Path) {
        fs::create_dir_all(d.join("RegularRaiden")).unwrap();
        fs::create_dir_all(d.join("NarukamiRaiden")).unwrap();
        fs::write(d.join("RegularRaiden/RaidenShogunRemapBlend.buf"), b"a").unwrap();
        fs::write(d.join("NarukamiRaiden/RaidenShogunRemapBlend.buf"), b"b").unwrap();
        fs::write(d.join("merged.ini"), REMAP_INI).unwrap();
    }

    #[test]
    fn missing_files_rated_by_what_uses_them() {
        let d = temp("severity");
        write_remap_mod(&d);
        let ps = lint_dir(&d);
        let of = |f: &str| ps.iter().find(|p| p.detail.contains(f)).unwrap_or_else(|| panic!("{f}: {ps:?}"));
        // a part that draws with it is a warning (mods often still show fine), with nothing to point it to
        assert_eq!(of("Body.ib").severity, "warn");
        assert!(of("Body.ib").fix.is_none());
        // nothing names [ResourceDressIB], so 3DMigoto never loads it and its missing file isn't a problem
        assert!(!ps.iter().any(|p| p.detail.contains("Dress.ib")), "{ps:?}");
        // a boss or skin remap: a warning, pointed to the folder whose name is closest ("Regular" -> "RegularRaiden")
        let remap = of("RemapBlend");
        assert_eq!(remap.severity, "warn");
        assert_eq!(remap.fix.as_ref().and_then(|f| f.to.as_deref()), Some(r".\RegularRaiden\RaidenShogunRemapBlend.buf"));
        // the Raiden boss is Genshin's; any other game says that the usual look is fine
        assert!(remap.detail.ends_with("(a skin, or the Raiden boss) uses it"), "{}", remap.detail);
        let zzz = lint_mod_ctx(&d, &read_mod(&d), &LintCtx::new(None, None, false), false);
        assert!(zzz.iter().any(|p| p.detail.ends_with("isn't in the mod folder. Only another look of this character uses it, and the usual look is fine")), "{zzz:?}");

        // a file one folder up is found from a variant folder
        let v = temp("up");
        fs::create_dir_all(v.join("1")).unwrap();
        fs::write(v.join("Body.ib"), b"x").unwrap();
        fs::write(v.join("1/a.ini"), "[TextureOverrideBody]\nhash = 1234abcd\nib = ResourceBodyIB\n[ResourceBodyIB]\nfilename = Body.ib\n").unwrap();
        let p = &lint_dir(&v)[0];
        assert_eq!(p.fix.as_ref().and_then(|f| f.to.as_deref()), Some(r"..\Body.ib"));

        // a copy of the ini in Hair/ declares the body's file without using it: a plain ResourceBodyIB in the main
        // ini doesn't reach that copy, so nothing is missing
        let h = temp("copy");
        fs::create_dir_all(h.join("Hair")).unwrap();
        fs::write(h.join("Body.ib"), b"x").unwrap();
        fs::write(h.join("Hair/Hair.ib"), b"x").unwrap();
        fs::write(h.join("a.ini"), "[TextureOverrideBody]\nhash = 1234abcd\nib = ResourceBodyIB\n[ResourceBodyIB]\nfilename = Body.ib\n[ResourceHairIB]\nfilename = Hair.ib\n").unwrap();
        fs::write(h.join("Hair/a.ini"), "[TextureOverrideHair]\nhash = 5678abcd\nib = ResourceHairIB\n[ResourceBodyIB]\nfilename = Body.ib\n[ResourceHairIB]\nfilename = Hair.ib\n").unwrap();
        assert!(lint_dir(&h).is_empty(), "{:?}", lint_dir(&h));

        // buffers named only in a command list nothing runs never load; one that a part runs does
        let c = temp("deadlist");
        fs::write(c.join("a.ini"), "[TextureOverrideA]\nhash = 1234abcd\nrun = CommandListLive\n\
            [CommandListLive]\nvb0 = ResourceLive\n[CommandListDead]\nvb0 = ResourceDead\n\
            [ResourceLive]\nfilename = Live.buf\n[ResourceDead]\nfilename = Dead.buf\n").unwrap();
        let ps = lint_dir(&c);
        assert_eq!(ps.len(), 1, "{ps:?}");
        assert!(ps[0].detail.contains("Live.buf"));

        // a texture shipped with another extension than the ini asks for gets a fix that points the line at it
        let x = temp("ext");
        fs::write(x.join("LightH.dds"), b"dds").unwrap();
        fs::write(x.join("a.ini"), "[TextureOverrideA]\nhash = 1234abcd\nps-t1 = ResourceLightH\n[ResourceLightH]\nfilename = LightH.jpg\n").unwrap();
        let ps = lint_dir(&x);
        assert_eq!(ps.len(), 1, "{ps:?}");
        assert_eq!(ps[0].fix.as_ref().and_then(|f| f.to.as_deref()), Some("LightH.dds"));
        fs::remove_dir_all(&d).unwrap();
        fs::remove_dir_all(&v).unwrap();
        fs::remove_dir_all(&h).unwrap();
        fs::remove_dir_all(&c).unwrap();
        fs::remove_dir_all(&x).unwrap();
    }

    #[test]
    fn missing_files_of_one_kind_are_one_problem() {
        let d = temp("grouped");
        let mut ini = String::from("[TextureOverrideHair]\nhash = 1234abcd\n");
        for (i, n) in ["Diffuse", "NormalMap", "LightMap", "MaterialMap"].iter().enumerate() {
            ini.push_str(&format!("ps-t{i} = ResourceHair{n}\n"));
        }
        for n in ["Diffuse", "NormalMap", "LightMap", "MaterialMap"] {
            ini.push_str(&format!("[ResourceHair{n}]\nfilename = ./Covered/Hair{n}.dds\n"));
        }
        ini.push_str("[KeyA]\ntype = cycle\n[KeyB]\ntype = cycle\n");
        fs::write(d.join("mod.ini"), ini).unwrap();
        let ps = lint_dir(&d);
        let missing: Vec<&Problem> = ps.iter().filter(|p| p.kind == "missing_file").collect();
        assert_eq!(missing.len(), 1, "{ps:?}");
        assert_eq!(missing[0].detail, "mod.ini needs 4 files from ./Covered that aren't in the mod folder: HairDiffuse.dds, \
            HairNormalMap.dds, HairLightMap.dds, and HairMaterialMap.dds. Those parts can look wrong in game");
        let keys: Vec<&Problem> = ps.iter().filter(|p| p.kind == "no_key").collect();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].detail, "[KeyA] and [KeyB] in mod.ini have no key line, so they do nothing");
        assert_eq!(oxford(&["a", "b", "c", "d", "e"], 3), "a, b, and 3 more");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn variants_that_draw_over_each_other() {
        let d = temp("overlap");
        let drawn = |extra: &str, vb: &str, ib: &str| format!("[TextureOverrideVB]\nhash = 11111111\n{extra}{vb}\n[TextureOverrideIB]\nhash = 22222222\nmatch_first_index = 0\n{extra}{ib}\n");
        let variant = |extra: &str| drawn(extra, "vb0 = ResourceBody", "ib = ResourceBodyIB");
        let write = |extra: &dyn Fn(&str) -> String| for n in ["1", "2", "3"] {
            fs::create_dir_all(d.join(n)).unwrap();
            fs::write(d.join(n).join("a.ini"), variant(&extra(n))).unwrap();
        };
        write(&|_| String::new());
        let ps = lint_dir(&d);
        let o = ps.iter().find(|p| p.kind == "overlap").expect("overlap");
        assert_eq!(o.severity, "bad");
        assert_eq!(o.fix.as_ref().unwrap().inis, vec!["1/a.ini", "2/a.ini", "3/a.ini"]);
        assert!(o.detail.starts_with("1/a.ini, 2/a.ini, and 3/a.ini change"), "{}", o.detail);
        // match_priority says which wins, and variants that each check a condition take turns
        write(&|n| format!("match_priority = {n}\n"));
        assert!(!lint_dir(&d).iter().any(|p| p.kind == "overlap"));
        write(&|n| format!("if $\\master\\swapvar == {n}\n"));
        assert!(!lint_dir(&d).iter().any(|p| p.kind == "overlap"));
        // two forms of one character: the same faces, vertices of their own
        for n in ["1", "2", "3"] { fs::write(d.join(n).join("a.ini"), format!("{}[TextureOverrideHairIB]\nhash = 33333333\nib = ResourceHairIB\n", drawn("", "match_priority = 0\nvb0 = ResourceBody", "ib = ResourceBodyIB").replace("11111111", &format!("1111111{n}")))).unwrap(); }
        assert!(!lint_dir(&d).iter().any(|p| p.kind == "overlap"));
        // sections that only note that a part is on screen, or hide it, put nothing there twice
        for n in ["1", "2", "3"] { fs::write(d.join(n).join("a.ini"), drawn("", "$active = 1", "handling = skip")).unwrap(); }
        assert!(!lint_dir(&d).iter().any(|p| p.kind == "overlap"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn turned_off_inis_are_not_a_problem() {
        let d = temp("offinis");
        fs::create_dir_all(d.join("DISABLED 2")).unwrap();
        fs::write(d.join("DISABLED 2/a.ini"), "[TextureOverrideX]\nhash = 1\n").unwrap();
        fs::write(d.join("DISABLED_b.ini"), "[TextureOverrideX]\nhash = 1\n").unwrap();
        assert!(lint_dir(&d).is_empty());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn fixes_apply_and_undo() {
        let root = temp("fix");
        let mods = root.join("Mods");
        let m = mods.join("Raiden/Xentinel");
        write_remap_mod(&m);
        fs::write(m.join("RegularRaiden/Body.ib"), b"x").unwrap();
        for n in ["1", "2"] {
            fs::create_dir_all(m.join(n)).unwrap();
            fs::write(m.join(n).join("v.ini"), "[TextureOverrideVB]\nhash = 11111111\nvb0 = ResourceBody\n[TextureOverrideIB]\nhash = 22222222\nib = ResourceBodyIB\n").unwrap();
        }
        let db = crate::db::Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = Arc::new(Mutex::new(db));
        let id = library::scan(&shared, "zzz").unwrap()[0].id.clone();
        let db = shared.lock().unwrap();
        let fixes = |kind: &str| lint(&db, "zzz").unwrap().into_iter().flat_map(|m| m.problems).filter_map(|p| p.fix).filter(|f| f.kind == kind).collect::<Vec<_>>();

        // "point": every line naming the file changes, the rest of the file stays byte for byte
        let point = fixes("point").into_iter().find(|f| f.from.as_deref().is_some_and(|x| x.contains("Remap"))).unwrap();
        let b = apply_fix(&db, "zzz", &id, &point).unwrap();
        let after = fs::read_to_string(m.join("merged.ini")).unwrap();
        assert_eq!(after, REMAP_INI.replace(r".\Regular\", r".\RegularRaiden\"));
        assert!(apply_fix(&db, "zzz", &id, &point).is_err(), "a second try finds nothing to change");
        crate::backups::restore(&db, &b.id).unwrap();
        assert_eq!(fs::read_to_string(m.join("merged.ini")).unwrap(), REMAP_INI);

        // "keep": the other variant is renamed off, and undo names it back
        let mut keep = fixes("keep").pop().unwrap();
        keep.ini = Some("2/v.ini".into());
        let b = apply_fix(&db, "zzz", &id, &keep).unwrap();
        assert!(m.join("1/DISABLED_v.ini").is_file() && !m.join("1/v.ini").exists() && m.join("2/v.ini").is_file());
        assert!(fixes("keep").is_empty());
        crate::backups::restore(&db, &b.id).unwrap();
        assert!(m.join("1/v.ini").is_file() && !m.join("1/DISABLED_v.ini").exists());

        // a path that climbs out of the mod is refused
        let bad = ProblemFix { to: Some(r"..\..\..\x.buf".into()), ..point };
        assert!(apply_fix(&db, "zzz", &id, &bad).is_err());
        drop(db);
        drop(shared);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn one_buffer_with_different_parts_taken_is_no_conflict() {
        let root = temp("spans");
        let mods = root.join("Mods");
        let part = |count: u32| format!("[TextureOverride_EntryPoint_Component7]\nhash = 6ec0fbe0\nmatch_index_count = {count}\nhandling = skip\n");
        for (n, count) in [("Gilberta", 600), ("Yvonne", 900)] {
            fs::create_dir_all(mods.join(n)).unwrap();
            fs::write(mods.join(n).join("mod.ini"), part(count)).unwrap();
        }
        let db = crate::db::Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "ef", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = Arc::new(Mutex::new(db));
        let list = library::scan(&shared, "ef").unwrap();
        assert!(list.iter().all(|m| m.conflicts == 0), "{list:?}");
        assert!(conflicts(&shared.lock().unwrap(), "ef").unwrap().is_empty());
        // the same part of it: a conflict again
        fs::write(mods.join("Yvonne/mod.ini"), part(600)).unwrap();
        let list = library::scan(&shared, "ef").unwrap();
        assert!(list.iter().all(|m| m.conflicts == 1), "{list:?}");
        assert_eq!(conflicts(&shared.lock().unwrap(), "ef").unwrap().len(), 1);
        drop(shared);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn conflicts_can_be_ignored_or_taken_out_of_one_mod() {
        let root = temp("conflict");
        let mods = root.join("Mods");
        let ini = "[TextureOverrideBody]
hash = 11111111
ib = Body.ib

[TextureOverrideHair]
hash = 33333333
ib = Hair.ib
";
        for n in ["A", "B"] {
            fs::create_dir_all(mods.join(n)).unwrap();
            fs::write(mods.join(n).join("mod.ini"), ini).unwrap();
        }
        // B changes the hair only
        fs::write(mods.join("B/mod.ini"), "[TextureOverrideHair]
hash = 33333333
ib = Hair.ib
").unwrap();
        let db = crate::db::Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = Arc::new(Mutex::new(db));
        let list = library::scan(&shared, "zzz").unwrap();
        assert!(list.iter().all(|m| m.conflicts == 1));
        let a = list.iter().find(|m| m.name == "A").unwrap().id.clone();
        let b = list.iter().find(|m| m.name == "B").unwrap().id.clone();
        {
            let db = shared.lock().unwrap();
            let g = conflicts(&db, "zzz").unwrap();
            assert_eq!(g.len(), 1);
            assert_eq!(g[0].hashes, vec!["33333333".to_string()]);
            assert!(!g[0].ignored);

            // taking the shared part out of A comments out its hair section only, and undo puts it back
            let backup = drop_overrides(&db, "zzz", &a, &g[0].hashes).unwrap();
            let after = fs::read_to_string(mods.join("A/mod.ini")).unwrap();
            assert!(after.contains("[TextureOverrideBody]
hash = 11111111"));
            assert!(after.contains(";[TextureOverrideHair]
;hash = 33333333
;ib = Hair.ib"));
            assert!(conflicts(&db, "zzz").unwrap().is_empty());
            let cards = |db: &crate::db::Db| library::list(db, "zzz").unwrap().iter().map(|m| m.conflicts).collect::<Vec<_>>();
            assert_eq!(cards(&db), vec![0, 0], "cards drop the tag without a rescan");
            crate::backups::restore(&db, &backup.id).unwrap();
            assert_eq!(fs::read_to_string(mods.join("A/mod.ini")).unwrap(), ini);
            assert_eq!(cards(&db), vec![1, 1], "undo brings it back");

            library::set_enabled(&db, "zzz", &[b.clone()], false).unwrap();
            assert_eq!(cards(&db), vec![0, 0], "turning one off clears both");
            library::set_enabled(&db, "zzz", &[b.clone()], true).unwrap();
            assert_eq!(cards(&db), vec![1, 1]);

            ignore_conflict(&db, "zzz", &[a.clone(), b.clone()], true).unwrap();
            assert!(conflicts(&db, "zzz").unwrap()[0].ignored);
            assert!(inspect(&db, "zzz", &a).unwrap().conflicts.is_empty());
            assert_eq!(cards(&db), vec![0, 0]);
        }
        assert!(library::scan(&shared, "zzz").unwrap().iter().all(|m| m.conflicts == 0), "mod cards stop counting it");
        {
            let db = shared.lock().unwrap();
            ignore_conflict(&db, "zzz", &[a.clone(), b.clone()], false).unwrap();
            assert!(!conflicts(&db, "zzz").unwrap()[0].ignored);
        }
        drop(shared);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn parser_never_panics_on_junk() {
        for junk in ["", "[", "]", "=", "[]\n=\n$=\nkey=", "[Key\nkey = ctrl\n$x = ,,,\n", "\u{0}\u{1}[Constants]\nglobal persist $ = 1\n"] {
            let ini = parse(junk);
            let _ = facts_of(&ini);
            let _ = key_bindings("a.ini", &ini);
            let _ = declared_vars(&ini);
        }
    }

    #[test]
    fn user_ini_round_trip() {
        let imp = temp("user");
        fs::create_dir_all(imp.join("Mods/Ellen Joe/Coca Cola/b")).unwrap();
        fs::write(imp.join("Mods/Ellen Joe/Coca Cola/b/coca.ini"), "").unwrap();
        fs::create_dir_all(imp.join("Mods/Ellen Joe/Coca Cola/Nested")).unwrap();
        let original = "; AUTOMATICALLY GENERATED FILE - DO NOT EDIT\r\n[Constants]\r\n$\\debugger\\show_debug_output = 0\r\n$\\mods\\other\\o.ini\\swapvar = 3\r\n\
            $\\mods\\ellen joe\\coca cola\\nested\\n.ini\\x = 1\r\n";
        fs::write(imp.join("d3dx_user.ini"), original).unwrap();

        set_user_vars(&imp, "Ellen Joe/Coca Cola", &[VarValue { ini: "b/coca.ini".into(), var: "swapvar".into(), value: "1.0".into() }]).unwrap();
        let text = fs::read_to_string(imp.join("d3dx_user.ini")).unwrap();
        assert!(text.starts_with(original), "{text}");
        assert!(text.ends_with("$\\mods\\ellen joe\\coca cola\\b\\coca.ini\\swapvar = 1\r\n"), "{text}");
        assert_eq!(fs::read_to_string(imp.join("d3dx_user.ini.gachamod.bak")).unwrap(), original);

        // the nested mod's line is not this mod's
        let vars = user_vars(&imp, "Ellen Joe/Coca Cola").unwrap();
        assert_eq!(vars, vec![VarValue { ini: "b/coca.ini".into(), var: "swapvar".into(), value: "1".into() }]);

        set_user_vars(&imp, "Ellen Joe/Coca Cola", &[VarValue { ini: "b/coca.ini".into(), var: "swapvar".into(), value: "0.5".into() }]).unwrap();
        assert_eq!(user_vars(&imp, "Ellen Joe/Coca Cola").unwrap()[0].value, "0.5");

        move_user_vars(&imp, "Ellen Joe/Coca Cola", "Ellen Joe/DISABLED Coca Cola").unwrap();
        let text = fs::read_to_string(imp.join("d3dx_user.ini")).unwrap();
        assert!(text.contains("$\\mods\\ellen joe\\disabled coca cola\\b\\coca.ini\\swapvar = 0.5\r\n"), "{text}");
        assert!(text.contains("$\\mods\\ellen joe\\disabled coca cola\\nested\\n.ini\\x = 1\r\n"), "{text}");
        assert!(text.contains("$\\mods\\other\\o.ini\\swapvar = 3\r\n"));
        assert!(text.contains("$\\debugger\\show_debug_output = 0\r\n"));
        // "ellen joe\coca" must not match "ellen joe\coca cola" (whole segments only)
        move_user_vars(&imp, "Ellen Joe/Coca", "X").unwrap();
        assert!(fs::read_to_string(imp.join("d3dx_user.ini")).unwrap().contains("disabled coca cola"));
        fs::remove_dir_all(&imp).unwrap();
    }

    #[test]
    fn user_ini_created_when_missing() {
        let imp = temp("create");
        set_user_vars(&imp, "A", &[VarValue { ini: "a.ini".into(), var: "$Hat".into(), value: "2".into() }]).unwrap();
        assert_eq!(fs::read_to_string(imp.join("d3dx_user.ini")).unwrap(), "[Constants]\r\n$\\mods\\a\\a.ini\\hat = 2\r\n");
        assert!(user_vars(&imp, "B").unwrap().is_empty());
        fs::remove_dir_all(&imp).unwrap();
    }

    /// d3dx_user.ini belongs to 3DMigoto: a value gachamod sets changes that line only, and every other line keeps
    /// its bytes whatever the encoding. Text it can't write back as it was is left alone.
    #[test]
    fn user_ini_keeps_its_encoding() {
        let imp = temp("user-enc");
        let path = imp.join("d3dx_user.ini");
        // a code page path (GBK) that isn't UTF-8
        let mut gbk = b"[Constants]\r\n$\\mods\\".to_vec();
        gbk.extend_from_slice(&[0xC5, 0xAE, 0xD6, 0xF7]);
        gbk.extend_from_slice(b"\\a.ini\\v = 1\r\n");
        fs::write(&path, &gbk).unwrap();
        set_user_value(&imp, "gachamod\\live\\g1", "2").unwrap();
        let mut want = gbk.clone();
        want.extend_from_slice(b"$\\gachamod\\live\\g1 = 2\r\n");
        assert_eq!(fs::read(&path).unwrap(), want);
        assert_eq!(fs::read(imp.join("d3dx_user.ini.gachamod.bak")).unwrap(), gbk, "the copy from before the first write");
        // setting the same value again doesn't write
        let at = fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        set_user_value(&imp, "gachamod\\live\\g1", "2").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), at);

        // UTF-8 with a BOM, and UTF-16, stay as they are
        fs::write(&path, b"\xEF\xBB\xBF[Constants]\n$\\x = 1\n").unwrap();
        set_user_value(&imp, "x", "3").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"\xEF\xBB\xBF[Constants]\n$\\x = 3\n");
        let utf16 = |t: &str| -> Vec<u8> { [0xFF, 0xFE].into_iter().chain(t.encode_utf16().flat_map(|u| u.to_le_bytes())).collect() };
        fs::write(&path, utf16("[Constants]\r\n$\\x = 1\r\n")).unwrap();
        set_user_value(&imp, "x", "4").unwrap();
        assert_eq!(fs::read(&path).unwrap(), utf16("[Constants]\r\n$\\x = 4\r\n"));

        // half a UTF-16 character at the end: refused, file untouched
        let mut odd = utf16("[Constants]\r\n$\\x = 1\r\n");
        odd.push(0x41);
        fs::write(&path, &odd).unwrap();
        assert!(set_user_value(&imp, "x", "5").is_err());
        assert_eq!(fs::read(&path).unwrap(), odd);
        let left: Vec<String> = fs::read_dir(&imp).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(!left.iter().any(|n| n.contains("tmp")), "{left:?}");
        fs::remove_dir_all(&imp).unwrap();
    }

    /// Turning inis off renames every one or none, and never over a file that is there.
    #[test]
    fn renames_all_or_none() {
        let d = temp("rename-all");
        for n in ["a.ini", "b.ini", "DISABLED_b.ini"] { fs::write(d.join(n), n).unwrap(); }
        let moves = vec![(d.join("a.ini"), d.join("DISABLED_a.ini")), (d.join("b.ini"), d.join("DISABLED_b.ini"))];
        assert!(rename_all(&moves).is_err());
        for n in ["a.ini", "b.ini", "DISABLED_b.ini"] { assert_eq!(fs::read_to_string(d.join(n)).unwrap(), n); }
        assert!(!d.join("DISABLED_a.ini").exists());
        fs::remove_file(d.join("DISABLED_b.ini")).unwrap();
        rename_all(&moves).unwrap();
        assert_eq!(fs::read_to_string(d.join("DISABLED_b.ini")).unwrap(), "b.ini");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn many_mods_values_in_one_read_and_write() {
        let imp = temp("user-many");
        fs::create_dir_all(imp.join("Mods/a/b")).unwrap();
        fs::write(imp.join("Mods/a/b/inner.ini"), "").unwrap();
        let path = imp.join("d3dx_user.ini");
        fs::write(&path, "[Constants]\r\n$\\mods\\a\\a.ini\\hat = 1\r\n$\\mods\\c\\c.ini\\x = 0\r\n").unwrap();
        let v = |ini: &str, var: &str, value: &str| VarValue { ini: ini.into(), var: var.into(), value: value.into() };
        let (a, b, c) = ([v("a.ini", "hat", "2")], [v("inner.ini", "coat", "1")], [v("c.ini", "x", "3")]);
        set_user_vars_many(&imp, &[("a", &a[..]), ("a/b", &b[..]), ("c", &c[..]), ("d", &[][..])]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(),
            "[Constants]\r\n$\\mods\\a\\a.ini\\hat = 2\r\n$\\mods\\c\\c.ini\\x = 3\r\n$\\mods\\a\\b\\inner.ini\\coat = 1\r\n");
        // one read answers for every mod the same as a read each
        let lines = read_user_vars(&imp).unwrap();
        for rel in ["a", "a/b", "c", "d"] { assert_eq!(user_vars_in(&lines, &imp, rel), user_vars(&imp, rel).unwrap(), "{rel}"); }
        assert_eq!(user_vars_in(&lines, &imp, "a/b"), vec![v("inner.ini", "coat", "1")]);
        assert_eq!(user_vars_in(&lines, &imp, "c"), vec![v("c.ini", "x", "3")]);
        fs::remove_dir_all(&imp).unwrap();
    }

    #[test]
    fn ignoring_several_conflicts_pairs_within_each_only() {
        let db = crate::db::Db::memory().unwrap();
        let ids = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        ignore_conflicts(&db, "zzz", &[ids(&["a", "b"]), ids(&["c", "d", "e"])], true).unwrap();
        let mut got: Vec<String> = ignored_pairs(&db, "zzz").into_iter().collect();
        got.sort();
        assert_eq!(got, ["a+b", "c+d", "c+e", "d+e"]);
        ignore_conflicts(&db, "zzz", &[ids(&["c", "d", "e"])], false).unwrap();
        assert_eq!(ignored_pairs(&db, "zzz").into_iter().collect::<Vec<_>>(), ["a+b"]);
    }

    #[test]
    fn saved_values_never_add_lines() {
        let imp = temp("inject");
        let vals = [
            VarValue { ini: "a.ini".into(), var: "swapvar".into(), value: "1\n[Present]\nrun = CommandListEvil".into() },
            VarValue { ini: "a.ini\n[X]".into(), var: "hat".into(), value: "1".into() },
            VarValue { ini: "a.ini".into(), var: "hat\n[X]".into(), value: "1".into() },
            VarValue { ini: "a.ini".into(), var: "ok".into(), value: "3".into() },
        ];
        set_user_vars(&imp, "A", &vals).unwrap();
        assert_eq!(fs::read_to_string(imp.join("d3dx_user.ini")).unwrap(), "[Constants]\r\n$\\mods\\a\\a.ini\\ok = 3\r\n");
        assert!(set_user_value(&imp, r"gachamod\live\g3", "1\r\n[X]").is_err());
        fs::remove_dir_all(&imp).unwrap();
    }

    #[test]
    fn ini_filenames_stay_off_network_shares_and_drives() {
        let d = temp("rooted");
        fs::write(d.join("a.dds"), "x").unwrap();
        assert!(find_ci(&d, "a.dds").is_some());
        assert!(find_ci(&d, "A.DDS").is_some());
        for bad in [r"\\host\share\a.dds", "//host/share/a.dds", r"\a.dds", r"C:\a.dds", "C:a.dds", "a.dds:x"] {
            assert!(find_ci(&d, bad).is_none(), "{bad}");
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn saved_values_follow_a_mods_folder_with_another_name() {
        let imp = temp("modsname");
        note_mods_dir(&imp, &imp.join("Mods_Custom"));
        set_user_vars(&imp, "A", &[VarValue { ini: "a.ini".into(), var: "hat".into(), value: "2".into() }]).unwrap();
        assert_eq!(fs::read_to_string(imp.join("d3dx_user.ini")).unwrap(), "[Constants]\r\n$\\mods_custom\\a\\a.ini\\hat = 2\r\n");
        assert_eq!(user_vars(&imp, "A").unwrap()[0].value, "2");
        // a Mods folder somewhere else keeps the usual name
        note_mods_dir(&imp, Path::new("D:\\Elsewhere\\Mods"));
        assert_eq!(mod_namespace(&imp, "A"), "mods\\a");
        fs::remove_dir_all(&imp).unwrap();
    }

    /// A loader folder with ORFix in its libraries, and a Mods folder next to it.
    fn loader_with_libs(name: &str) -> PathBuf {
        let root = temp(name);
        fs::write(root.join("d3dx.ini"), "[Loader]\n").unwrap();
        let lib = root.join("Core/GIMI/Libraries/ORFix");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("ORFix.ini"), "; ORFix\nnamespace = global\\ORFix\n[CommandListORFix]\nps-t1 = ps-t0\n").unwrap();
        fs::create_dir_all(root.join("Mods")).unwrap();
        root
    }

    fn lint_kinds(dir: &Path) -> Vec<Problem> {
        lint_mod(dir, &read_mod(dir)).into_iter().filter(|p| matches!(p.kind.as_str(), "duplicate_library" | "missing_library" | "global_trigger")).collect()
    }

    #[test]
    fn flags_a_copy_of_a_shipped_library() {
        let root = loader_with_libs("duplib");
        let m = root.join("Mods/Raiden");
        fs::create_dir_all(m.join("ORFix")).unwrap();
        fs::write(m.join("ORFix/ORFix.ini"), "namespace = Global/ORFix\n[CommandListORFix]\n").unwrap();
        fs::write(m.join("raiden.ini"), "[TextureOverrideBody]\nhash = 11112222\nrun = CommandList\\global\\ORFix\\ORFix\n").unwrap();
        let p = lint_kinds(&m);
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].kind, "duplicate_library");
        assert_eq!(p[0].severity, "bad");
        assert_eq!(p[0].detail, "ORFix/ORFix.ini is a copy of ORFix, which the loader already loads from Core\\GIMI\\Libraries. Two copies of a library break the mods that use it. Turn this copy off");
        assert_eq!(p[0].fix, Some(ProblemFix { kind: "off".into(), ini: Some("ORFix/ORFix.ini".into()), from: None, to: None, inis: vec!["ORFix/ORFix.ini".into()], mod_id: None }));
        // a mod folder outside any loader can't be checked against its libraries
        let alone = temp("duplib-alone");
        fs::write(alone.join("ORFix.ini"), "namespace = global\\ORFix\n[CommandListORFix]\n").unwrap();
        assert!(lint_kinds(&alone).is_empty());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&alone);
    }

    #[test]
    fn flags_a_library_that_isnt_installed() {
        let root = loader_with_libs("misslib");
        // another mod defines SlotFix, so that one counts as installed
        fs::create_dir_all(root.join("Mods/SlotFix")).unwrap();
        fs::write(root.join("Mods/SlotFix/SlotFix.ini"), "namespace = SlotFix\n[CommandListRun]\n").unwrap();
        let m = root.join("Mods/Jane");
        fs::create_dir_all(&m).unwrap();
        fs::write(m.join("jane.ini"), "namespace = JaneMod\n[TextureOverrideBody]\nhash = 11112222\nrun = CommandList\\global\\ORFix\\ORFix\nrun = CommandList\\RabbitFX\\Run\n\
            run = CommandList\\SlotFix\\Run\nif $\\JaneMod\\on == 1\nps-t5 = Resource\\RabbitFX\\Mask\nendif\nx = $\\mods\\other\\a.ini\\var\n\
            $\\RoxyHair\\hat = 1\nResource\\RoxyHair\\Hat = ref ResourceHat\nif $\\HairFX\\on == 1\nendif\n").unwrap();
        // RoxyHair is only told values, so without it nothing changes; HairFX is read in a condition
        let p = lint_kinds(&m);
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(p.iter().all(|p| p.kind == "missing_library" && p.severity == "warn"));
        assert_eq!(p[0].detail, "jane.ini uses RabbitFX, which isn't installed, so the parts of the mod that use it don't work");
        assert_eq!(p[0].fix.as_ref().map(|f| (f.kind.as_str(), f.to.as_deref())), Some(("find", Some("RabbitFX"))));
        assert_eq!(p[1].detail, "jane.ini uses HairFX, which isn't installed, so the parts of the mod that use it don't work");
        // the library turned off doesn't load, and the problem says it's off with a fix that turns it on
        fs::rename(root.join("Mods/SlotFix"), root.join("Mods/DISABLED SlotFix")).unwrap();
        let ctx = LintCtx::near(&m).with_off(vec![("slot-id".into(), root.join("Mods/DISABLED SlotFix"))]);
        let p: Vec<Problem> = lint_mod_ctx(&m, &read_mod(&m), &ctx, false).into_iter().filter(|p| p.kind == "missing_library").collect();
        assert_eq!(p.len(), 3, "{p:?}");
        let slot = p.iter().find(|p| p.detail.contains("SlotFix")).unwrap();
        assert_eq!(slot.detail, "jane.ini uses SlotFix, which is installed but turned off, so the parts of the mod that use it don't work");
        let fix = slot.fix.as_ref().unwrap();
        assert_eq!((fix.kind.as_str(), fix.to.as_deref(), fix.mod_id.as_deref()), ("on", Some("SlotFix"), Some("slot-id")));
        // a mod another manager turned off by renaming its inis counts too
        fs::rename(root.join("Mods/DISABLED SlotFix"), root.join("Mods/SlotFix")).unwrap();
        fs::rename(root.join("Mods/SlotFix/SlotFix.ini"), root.join("Mods/SlotFix/DISABLED_SlotFix.ini")).unwrap();
        let ctx = LintCtx::near(&m).with_off(vec![("slot-id".into(), root.join("Mods/SlotFix"))]);
        let p = lint_mod_ctx(&m, &read_mod(&m), &ctx, false);
        assert!(p.iter().any(|p| p.fix.as_ref().is_some_and(|f| f.kind == "on")), "{p:?}");
        // a loader folder picked wrongly (no d3dx.ini) says nothing about what the loader is missing
        fs::remove_file(root.join("d3dx.ini")).unwrap();
        let ctx = LintCtx::new(Some(root.clone()), Some(root.join("Mods")), false);
        assert!(lint_mod_ctx(&m, &read_mod(&m), &ctx, false).iter().all(|p| p.kind != "missing_library"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn flags_global_triggers_like_xxmi() {
        let d = temp("trigger");
        fs::write(d.join("glow.ini"), "[ShaderRegexGlow]\nshader_model = ps_5_0\nrun = CommandListGlow\ncheckTextureOverride = ps-t0\n\
            [CommandListGlow]\ncheckTextureOverride = ps-t1\ncheckTextureOverride = ps-t0\n\
            [ShaderRegexOutline]\nshader_model = ps_5_0\ncheckTextureOverride = ps-t3\n[ShaderRegexOutline.pattern]\nmov o0\\.w, l\\(0\\)\n\
            [TextureOverrideX]\nhash = 11112222\ncheckTextureOverride = ps-t0\n").unwrap();
        let p = lint_kinds(&d);
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].kind, "global_trigger");
        assert_eq!(p[0].severity, "warn");
        assert_eq!(p[0].detail, "The mod costs FPS everywhere in the game, not only while the model is on screen. [ShaderRegexGlow] in glow.ini runs CheckTextureOverride on ps-t0 and ps-t1 for every matching shader");
        assert!(p[0].fix.is_none());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn off_fix_turns_one_ini_off_and_undoes() {
        let root = loader_with_libs("offfix");
        let mods = root.join("Mods");
        let m = mods.join("Raiden");
        fs::create_dir_all(m.join("ORFix")).unwrap();
        fs::write(m.join("ORFix/ORFix.ini"), "namespace = global\\ORFix\n[CommandListORFix]\n").unwrap();
        fs::write(m.join("raiden.ini"), "[TextureOverrideBody]\nhash = 11112222\nhandling = skip\n").unwrap();
        let db = crate::db::Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "gi", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = Arc::new(Mutex::new(db));
        let id = library::scan(&shared, "gi").unwrap()[0].id.clone();
        let db = shared.lock().unwrap();
        let fix = lint(&db, "gi").unwrap().into_iter().flat_map(|m| m.problems).find_map(|p| p.fix.filter(|f| f.kind == "off")).unwrap();
        let b = apply_fix(&db, "gi", &id, &fix).unwrap();
        assert_eq!(b.label, "Turned off ORFix/ORFix.ini");
        assert!(m.join("ORFix/DISABLED_ORFix.ini").is_file() && !m.join("ORFix/ORFix.ini").exists() && m.join("raiden.ini").is_file());
        crate::backups::restore(&db, &b.id).unwrap();
        assert!(m.join("ORFix/ORFix.ini").is_file() && !m.join("ORFix/DISABLED_ORFix.ini").exists());
        drop(db);
        drop(shared);
        let _ = fs::remove_dir_all(&root);
    }

    /// A character part that sets textures by slot, the way a mod does before ORFix is called.
    const THREE_SLOTS: &str = "[TextureOverrideVaresaBody]\nhash = 11112222\nib = ResourceBodyIB\nps-t0 = ResourceBodyNormal\nps-t1 = ResourceBodyDiffuse\nps-t2 = ResourceBodyLightMap\n";

    /// The call a three-slot part needs, and the one a part with no normal map needs.
    const ORFIX_LINE: &str = "run = CommandList\\global\\ORFix\\ORFix";
    const NNFIX_LINE: &str = "run = CommandList\\global\\ORFix\\NNFix";

    /// The flagged problems for a mod that isn't known to be a character's: only three-slot parts count.
    fn orfix_problems(dir: &Path) -> Vec<Problem> { orfix_lint(dir, false) }

    fn orfix_lint(dir: &Path, character: bool) -> Vec<Problem> {
        lint_mod_ctx(dir, &read_mod(dir), &LintCtx::near(dir), character).into_iter().filter(|p| p.kind == "missing_orfix").collect()
    }

    /// A mod shaped like the Yelan Qipao one: a blend override (so the parts are skinned to her), parts that bind only
    /// diffuse and light map, one inside gachamod's live wrapper, a face part that gets no call, and no ORFix or NNFix
    /// anywhere.
    fn yelan() -> String {
        [
            "[TextureOverrideYelanBlend]", "hash = 00000000", "vb1 = ResourceYelanBlend", "handling = skip", "draw = 100,0", "",
            "[TextureOverrideYelanHead]", "hash = 11111111", "ib = ResourceYelanHeadIB", "ps-t0 = ResourceYelanHeadDiffuse",
            "ps-t1 = ResourceYelanHeadLightMap", "drawindexed = auto", "",
            "[TextureOverrideYelanBody]", "hash = 22222222", "ib = ResourceYelanBodyIB", "ps-t0 = ResourceYelanBodyDiffuse",
            "ps-t1 = ResourceYelanBodyLightMap", "drawindexed = auto", "",
            "[TextureOverrideYelanDress]", "hash = 33333333", "; gachamod:begin", r"run = CommandList\gachamod\live\Seen1",
            r"if $\gachamod\live\g1 == 5", "\tib = ResourceYelanDressIB", "\tps-t0 = ResourceYelanDressDiffuse",
            "\tps-t1 = ResourceYelanDressLightMap", "\tps-t69 = Resource1", "\trun = CommandList\\TexFx\\Transparency.0", "endif",
            "; gachamod:end", "",
            "[TextureOverrideYelanExtra]", "hash = 44444444", "ps-t0 = ResourceYelanExtraDiffuse", "ps-t1 = ResourceYelanExtraLightMap", "",
            "[TextureOverrideYelanFaceHeadDiffuse]", "hash = 55555555", "ps-t0 = ResourceYelanFaceDiffuse", "ps-t1 = ResourceYelanFaceLightMap",
        ].join("\n") + "\n"
    }

    /// `yelan()` with the NNFix call right after the light map binding of the four parts, and nothing else changed.
    fn yelan_fixed() -> String {
        let mut s = yelan();
        for (binding, indent) in [("YelanHead", ""), ("YelanBody", ""), ("YelanDress", "\t"), ("YelanExtra", "")] {
            let line = format!("{indent}ps-t1 = Resource{binding}LightMap\n");
            assert_eq!(s.matches(&line).count(), 1, "{line}");
            s = s.replace(&line, &format!("{line}{indent}{NNFIX_LINE}\n"));
        }
        s
    }

    fn yelan_mod(root: &Path, text: &[u8]) -> PathBuf {
        let m = root.join("Mods/Yelan Qipao Mod");
        fs::create_dir_all(&m).unwrap();
        fs::write(m.join("yelan.ini"), text).unwrap();
        m
    }

    /// What `orfix_edits` makes of a mod's inis, as text.
    fn orfix_texts(dir: &Path, character: bool) -> Vec<(String, String)> {
        let wanted: Vec<String> = read_mod(dir).iter().map(|m| m.rel.clone()).collect();
        orfix_edits(dir, &read_mod(dir), &LintCtx::near(dir), character, &wanted).unwrap()
            .into_iter().map(|e| (e.rel, String::from_utf8(e.new).unwrap())).collect()
    }

    #[test]
    fn flags_the_yelan_mod_and_adds_nnfix() {
        let root = loader_with_libs("yelan");
        let m = yelan_mod(&root, yelan().as_bytes());

        // a character mod: one warning naming the ini and the parts, with the fix
        let p = orfix_lint(&m, true);
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].severity, "warn");
        assert_eq!(p[0].ini.as_deref(), Some("yelan.ini"));
        assert_eq!(p[0].detail, "Outlines and reflections of the mod can show the wrong colors in game. yelan.ini sets the textures of TextureOverrideYelanHead, TextureOverrideYelanBody, and 2 more by slot, and nothing in the mod calls ORFix. A fix adds the call");
        assert_eq!(p[0].fix, Some(ProblemFix { kind: "orfix".into(), ini: Some("yelan.ini".into()), from: None, to: None, inis: vec!["yelan.ini".into()], mod_id: None }));

        // two slots are normal for a weapon or an item, so a mod with no character isn't judged
        assert!(orfix_lint(&m, false).is_empty());
        // another game has no ORFix to call
        let other = LintCtx::new(Some(root.clone()), Some(root.join("Mods")), false);
        assert!(lint_mod_ctx(&m, &read_mod(&m), &other, true).iter().all(|p| p.kind != "missing_orfix"));

        // the fix: the call goes right after the light map binding with the same indent, and the lines after stay
        let texts = orfix_texts(&m, true);
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].0, "yelan.ini");
        assert_eq!(texts[0].1, yelan_fixed());
        let dress = texts[0].1.split("[TextureOverrideYelanDress]").nth(1).unwrap();
        let at = |needle: &str| dress.find(needle).unwrap_or_else(|| panic!("{needle}"));
        assert!(at("\tps-t1 =") < at(&format!("\t{NNFIX_LINE}")) && at(&format!("\t{NNFIX_LINE}")) < at("\tps-t69 =") && at("\tps-t69 =") < at(r"TexFx\Transparency.0"));

        // once the call is there it is a clean mod, and a second run adds nothing
        fs::write(m.join("yelan.ini"), &texts[0].1).unwrap();
        assert!(orfix_lint(&m, true).is_empty());
        assert!(orfix_texts(&m, true).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_call_keeps_line_endings() {
        let root = loader_with_libs("orfixeol");
        let crlf = yelan().replace('\n', "\r\n");
        let m = yelan_mod(&root, crlf.as_bytes());
        let texts = orfix_texts(&m, true);
        assert_eq!(texts[0].1, yelan_fixed().replace('\n', "\r\n"));
        assert_eq!(texts[0].1.matches('\n').count(), texts[0].1.matches("\r\n").count());
        fs::write(m.join("yelan.ini"), yelan().as_bytes()).unwrap();
        let texts = orfix_texts(&m, true);
        assert_eq!(texts[0].1, yelan_fixed());
        assert!(!texts[0].1.contains('\r'));
        // a byte order mark stays, and a file that doesn't end in a line break still gets the call
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(THREE_SLOTS.trim_end().as_bytes());
        fs::write(m.join("yelan.ini"), &bom).unwrap();
        let wanted = vec!["yelan.ini".to_string()];
        let edits = orfix_edits(&m, &read_mod(&m), &LintCtx::near(&m), false, &wanted).unwrap();
        assert_eq!(edits[0].new, [&[0xEF, 0xBB, 0xBF][..], format!("{}\n{ORFIX_LINE}\n", THREE_SLOTS.trim_end()).as_bytes()].concat());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn three_slot_parts_get_orfix_and_two_slot_parts_nnfix_after_each_branch() {
        let root = loader_with_libs("orfixmix");
        let m = root.join("Mods/Varesa");
        fs::create_dir_all(&m).unwrap();
        let ini = "[TextureOverrideVaresaBlend]\nhash = 99998888\nvb1 = ResourceVaresaBlend\n[TextureOverrideVaresaBody]\nhash = 11112222\nif $swap == 0\n    ps-t0 = ResourceBodyNormal\n    ps-t1 = ResourceBodyDiffuse\n    ps-t2 = ResourceBodyLightMap\n\
            else\n    ps-t0 = ResourceBodyNormal2\n    ps-t1 = ResourceBodyDiffuse2\n    ps-t2 = ref ResourceBodyLightMap2\n    drawindexed = auto\nendif\n\
            [TextureOverrideVaresaHead]\nhash = 33334444\nps-t0 = ResourceHeadDiffuse\nps-t1 = ResourceHeadLightMap\nps-t3 = ResourceHeadShadow\n\
            [TextureOverrideVaresaSword]\nhash = 55556666\nps-t0 = ResourceSwordDiffuse\nps-t1 = ps-t0\n";
        fs::write(m.join("varesa.ini"), ini).unwrap();
        let expected = "[TextureOverrideVaresaBlend]\nhash = 99998888\nvb1 = ResourceVaresaBlend\n[TextureOverrideVaresaBody]\nhash = 11112222\nif $swap == 0\n    ps-t0 = ResourceBodyNormal\n    ps-t1 = ResourceBodyDiffuse\n    ps-t2 = ResourceBodyLightMap\n    run = CommandList\\global\\ORFix\\ORFix\n\
            else\n    ps-t0 = ResourceBodyNormal2\n    ps-t1 = ResourceBodyDiffuse2\n    ps-t2 = ref ResourceBodyLightMap2\n    run = CommandList\\global\\ORFix\\ORFix\n    drawindexed = auto\nendif\n\
            [TextureOverrideVaresaHead]\nhash = 33334444\nps-t0 = ResourceHeadDiffuse\nps-t1 = ResourceHeadLightMap\nrun = CommandList\\global\\ORFix\\NNFix\nps-t3 = ResourceHeadShadow\n\
            [TextureOverrideVaresaSword]\nhash = 55556666\nps-t0 = ResourceSwordDiffuse\nps-t1 = ps-t0\n";
        assert_eq!(orfix_texts(&m, true)[0].1, expected);
        // not a character: the three-slot body still gets the call, the two-slot head does not
        let body_only = expected.replace("ps-t1 = ResourceHeadLightMap\nrun = CommandList\\global\\ORFix\\NNFix\n", "ps-t1 = ResourceHeadLightMap\n");
        assert_eq!(orfix_texts(&m, false)[0].1, body_only);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_character_mod_that_never_calls_orfix_is_flagged() {
        let root = loader_with_libs("orfix");
        let case = |name: &str, files: &[(&str, &str)]| {
            let m = root.join("Mods").join(name);
            fs::create_dir_all(&m).unwrap();
            for (f, text) in files { fs::write(m.join(f), text).unwrap(); }
            m
        };

        // three slots, no call anywhere: one warning with the fix attached, character or not
        let m = case("plain", &[("varesa.ini", THREE_SLOTS)]);
        let p = orfix_problems(&m);
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].severity, "warn");
        assert_eq!(p[0].ini.as_deref(), Some("varesa.ini"));
        assert_eq!(p[0].detail, "Outlines and reflections of the mod can show the wrong colors in game. varesa.ini sets the textures of TextureOverrideVaresaBody by slot, and nothing in the mod calls ORFix. A fix adds the call");
        assert_eq!(p[0].fix, Some(ProblemFix { kind: "orfix".into(), ini: Some("varesa.ini".into()), from: None, to: None, inis: vec!["varesa.ini".into()], mod_id: None }));
        assert!(!p[0].detail.split_whitespace().any(|w| w.eq_ignore_ascii_case("its")) && !p[0].detail.contains('\u{2014}'));
        assert_eq!(orfix_lint(&m, true).len(), 1);

        // several inis name each one
        let m = case("two", &[("a.ini", THREE_SLOTS), ("b.ini", THREE_SLOTS)]);
        let p = orfix_problems(&m);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].detail.contains("a.ini and b.ini set the textures of TextureOverrideVaresaBody by slot"), "{}", p[0].detail);
        assert_eq!(p[0].fix.as_ref().map(|f| f.inis.clone()), Some(vec!["a.ini".to_string(), "b.ini".to_string()]));

        // bindings inside gachamod's live wrapping, and `ref` in any case followed by a space, still count
        let wrapped = "[TextureOverrideBody]\nhash = 11112222\nif $\\gachamod\\live\\g1 == 5\nps-t0 = Ref ResourceN\nps-t1 = REF\tResourceD\nps-t2 = ref ResourceL\nendif\n";
        assert_eq!(orfix_problems(&case("wrapped", &[("w.ini", wrapped)])).len(), 1);
        // "ref" glued to the name is a different word, so that slot isn't a resource
        let glued = "[TextureOverrideBody]\nhash = 11112222\nps-t0 = RefResourceN\nps-t1 = ResourceD\nps-t2 = ResourceL\n";
        assert!(orfix_problems(&case("glued", &[("g.ini", glued)])).is_empty());

        // a call to ORFix or NNFix anywhere in the mod, even in another ini, means the author handled it
        let call = "[TextureOverrideHead]\nhash = 33334444\nps-t1 = ResourceHeadD\nrun = CommandList\\global\\ORFix\\ORFix\n";
        assert!(orfix_problems(&case("called", &[("varesa.ini", THREE_SLOTS), ("head.ini", call)])).is_empty());
        let nn = "[TextureOverrideHead]\nhash = 33334444\nrun = CommandList\\global\\ORFix\\NNFix\n";
        assert!(orfix_problems(&case("nnfix", &[("varesa.ini", THREE_SLOTS), ("head.ini", nn)])).is_empty());
        // slashes and capitals don't matter
        let slashes = "[TextureOverrideHead]\nhash = 33334444\nrun = commandlist/Global/orfix/nnfix\n";
        assert!(orfix_problems(&case("slashes", &[("varesa.ini", THREE_SLOTS), ("head.ini", slashes)])).is_empty());
        // one part that calls and others that don't: the author handled it, nothing is flagged
        let partial = format!("{THREE_SLOTS}{ORFIX_LINE}\n[TextureOverrideVaresaDress]\nhash = 99990000\nps-t0 = ResourceN\nps-t1 = ResourceD\nps-t2 = ResourceL\n");
        assert!(orfix_problems(&case("partial", &[("varesa.ini", partial.as_str())])).is_empty());
        // the GIMI API runs ORFix itself
        let api = "[ResourceGIMIDiffuse]\nfilename = d.dds\n[TextureOverrideBody]\nhash = 55556666\nResource\\GIMI\\Diffuse = ref ResourceGIMIDiffuse\nrun = CommandList\\GIMI\\SetTextures\n";
        assert!(orfix_problems(&case("api", &[("varesa.ini", THREE_SLOTS), ("api.ini", api)])).is_empty());

        // a call that is only in a comment, after a `;`, in a file name or in a variable name is no call
        let commented = format!("{THREE_SLOTS};{ORFIX_LINE}\n");
        assert_eq!(orfix_problems(&case("commented", &[("varesa.ini", commented.as_str())])).len(), 1);
        let after = format!("{THREE_SLOTS}run = CommandListOther ; {ORFIX_LINE}\n");
        assert_eq!(orfix_problems(&case("after", &[("varesa.ini", after.as_str())])).len(), 1);
        let named = format!("{THREE_SLOTS}[ResourceORFixLookalike]\nfilename = ORFix.dds\n$orfix_done = 1\n");
        assert_eq!(orfix_problems(&case("named", &[("varesa.ini", named.as_str())])).len(), 1);

        // two slots: a skinned part of a character needs NNFix. A mod with no character, or an ini that skins nothing
        // (a weapon, one static vb0 and no blend, even inside a character mod), is never judged by them
        let two = "[TextureOverrideSword]\nhash = 11112222\nps-t0 = ResourceD\nps-t1 = ResourceL\nps-t70 = ResourceOutline\n";
        let sword = case("two-slots", &[("sword.ini", two)]);
        assert!(orfix_problems(&sword).is_empty());
        assert!(orfix_lint(&sword, true).is_empty());
        let skinned = format!("[TextureOverrideBlend]\nhash = 99998888\nvb1 = ResourceBlend\n{two}");
        let body = case("two-slots-skinned", &[("body.ini", skinned.as_str())]);
        assert!(orfix_problems(&body).is_empty());
        assert_eq!(orfix_lint(&body, true).len(), 1);
        // "Blender" in a comment or a name doesn't make a part skinned, and a commented blend line doesn't either
        let blender = format!("; made in Blender\n;vb1 = ResourceBlend\n[ResourceBlenderExport]\nfilename = x.buf\n{two}");
        assert!(orfix_lint(&case("two-slots-blender", &[("b.ini", blender.as_str())]), true).is_empty());
        // a slot that isn't set to a resource doesn't count
        let copy = "[TextureOverrideBody]\nhash = 11112222\nps-t0 = ResourceN\nps-t1 = ResourceD\nps-t2 = ps-t0\n";
        assert!(orfix_lint(&case("copy", &[("c.ini", copy)]), true).is_empty());
        // a shadow isn't a texture
        let shadow = "[TextureOverrideBody]\nhash = 11112222\nps-t0 = ResourceN\nps-t1 = ResourceBodyShadow\nps-t2 = ResourceL\n";
        assert!(orfix_lint(&case("shadow", &[("s.ini", shadow)]), true).is_empty());
        // a face never gets the call
        let face = "[TextureOverrideVaresaFace]\nhash = 11112222\nps-t0 = ResourceN\nps-t1 = ResourceD\nps-t2 = ResourceL\n";
        assert!(orfix_lint(&case("face", &[("face.ini", face)]), true).is_empty());

        // a copy of the library inside a mod: the mod is left to the duplicate library warning
        let lib = "namespace = global\\ORFix\n[CommandListORFix]\nps-t0 = ResourceN\nps-t1 = ResourceD\nps-t2 = ResourceL\n";
        assert!(orfix_problems(&case("libcopy", &[("ORFix.ini", lib), ("varesa.ini", THREE_SLOTS)])).is_empty());

        // the loader's own folder is the library, not a mod
        let core = root.join("Core/GIMI/Libraries/Other");
        fs::create_dir_all(&core).unwrap();
        fs::write(core.join("other.ini"), THREE_SLOTS).unwrap();
        assert!(orfix_problems(&core).is_empty());

        // a loader without the ORFix library (an old install, or another game) can't say what is missing
        let bare = temp("orfix-bare");
        fs::write(bare.join("d3dx.ini"), "[Loader]\n").unwrap();
        fs::create_dir_all(bare.join("Mods/Varesa")).unwrap();
        fs::write(bare.join("Mods/Varesa/varesa.ini"), THREE_SLOTS).unwrap();
        assert!(orfix_problems(&bare.join("Mods/Varesa")).is_empty());
        // and a mod outside any loader has no libraries to check
        let alone = temp("orfix-alone");
        fs::write(alone.join("varesa.ini"), THREE_SLOTS).unwrap();
        assert!(orfix_problems(&alone).is_empty());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&bare);
        let _ = fs::remove_dir_all(&alone);
    }

    #[test]
    fn the_orfix_fix_backs_up_and_undoes() {
        let root = loader_with_libs("orfixfix");
        let mods = root.join("Mods");
        fs::create_dir_all(mods.join("Varesa")).unwrap();
        let path = mods.join("Varesa/varesa.ini");
        let original = THREE_SLOTS.replace('\n', "\r\n");
        fs::write(&path, &original).unwrap();
        let db = crate::db::Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "gi", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let shared = Arc::new(Mutex::new(db));
        let id = library::scan(&shared, "gi").unwrap()[0].id.clone();
        let db = shared.lock().unwrap();
        let flagged = lint(&db, "gi").unwrap().into_iter().flat_map(|m| m.problems).filter(|p| p.kind == "missing_orfix").collect::<Vec<_>>();
        assert_eq!(flagged.len(), 1, "{flagged:?}");
        let fix = flagged[0].fix.clone().expect("the problem has a fix");

        let b = apply_fix(&db, "gi", &id, &fix).unwrap();
        assert_eq!(b.label, "Added the ORFix call to varesa.ini");
        assert_eq!(b.files, vec!["varesa.ini".to_string()]);
        let fixed = format!("{original}{ORFIX_LINE}\r\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), fixed);
        assert!(lint(&db, "gi").unwrap().into_iter().flat_map(|m| m.problems).all(|p| p.kind != "missing_orfix"));

        // a second click finds the call there and changes nothing
        let err = apply_fix(&db, "gi", &id, &fix).unwrap_err();
        assert!(matches!(err, Error::Invalid(_)), "{err:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), fixed);

        // Undo puts the file back byte for byte
        crate::backups::restore(&db, &b.id).unwrap();
        assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
        assert_eq!(lint(&db, "gi").unwrap().into_iter().flat_map(|m| m.problems).filter(|p| p.kind == "missing_orfix").count(), 1);
        drop(db);
        drop(shared);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_orfix_fix_refuses_files_it_cannot_keep_exactly() {
        let root = loader_with_libs("orfixexact");
        let m = root.join("Mods/Varesa");
        fs::create_dir_all(&m).unwrap();
        // UTF-16 text with a stray byte can't be written back as it was
        let mut odd = vec![0xFF, 0xFE];
        odd.extend(THREE_SLOTS.encode_utf16().flat_map(|u| u.to_le_bytes()));
        odd.push(0x41);
        fs::write(m.join("varesa.ini"), &odd).unwrap();
        let wanted = vec!["varesa.ini".to_string()];
        let err = orfix_edits(&m, &read_mod(&m), &LintCtx::near(&m), true, &wanted).unwrap_err();
        assert!(err.to_string().contains("can't keep exactly"), "{err}");
        assert_eq!(fs::read(m.join("varesa.ini")).unwrap(), odd);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn merged_swap_values_get_names() {
        let d = temp("mergednames");
        for (f, ini) in [("Raiden", "Raiden.ini"), ("Raiden Kimono", "RaidenKimono.ini")] {
            fs::create_dir_all(d.join(f)).unwrap();
            fs::write(d.join(f).join(format!("DISABLED{ini}")), "[TextureOverrideBody]\nhash = 11112222\n").unwrap();
        }
        fs::write(d.join("merged.ini"), "; Merged Mod: .\\Raiden\\Raiden.ini, .\\Raiden Kimono\\RaidenKimono.ini\n\n[Constants]\nglobal persist $swapvar = 0\n\
            [KeySwap]\nkey = 5\ntype = cycle\n$swapvar = 0,1\n").unwrap();
        let r = inspect_dir(&d, &[], &LintCtx::near(&d), false);
        let v = r.vars.iter().find(|v| v.var == "swapvar").unwrap();
        assert_eq!(v.label, "Swap");
        assert_eq!(v.names.get("1").map(String::as_str), Some("Raiden Kimono"));
        assert_eq!(v.names.get("0").map(String::as_str), Some("Raiden"));
        assert!(r.merged.is_some_and(|m| m.blocked.is_none()));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn hashes_normalise() {
        assert_eq!(norm_hash("0xABCDEF12").as_deref(), Some("abcdef12"));
        assert_eq!(norm_hash(" 1234 ").as_deref(), Some("00001234"));
        assert_eq!(norm_hash("0123456789abcdef").as_deref(), Some("0123456789abcdef"));
        assert!(norm_hash("xyz").is_none());
        assert!(norm_hash("").is_none());
    }
}
