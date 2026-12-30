//! A mod's keys as an editable list, and edits to them in the mod's own .ini files: rebind a key (keyboard or pad),
//! turn one off, put the author's keys back, and make the keys work only while the mod's character is on screen.
//! Also key clashes between enabled mods. Owner: KEYBINDS area (docs/spec.md, "Mod internals").
//!
//! Edits are made in place, line by line: comments, order, blank lines, text encoding and line endings stay as they
//! were. Every line gachamod changes keeps what it replaced in a comment line right above it, so the file alone says
//! how to undo it (also after the app's own backups are gone):
//!
//! ```ini
//! [KeySwap]
//! ; gachamod added the next line (keys only while on screen)
//! condition = $gachamod_onscreen == 1
//! ; gachamod changed this key. It was: key = VK_DOWN
//! key = VK_F6
//! ; gachamod turned this key off: back = VK_UP
//! ```
//!
//! "Only while on screen" is the pattern most mods already use: a flag set to 1 in the section that draws the
//! character, set back to 0 in [Present] after each frame, and `condition = $flag == 1` on the keys. 3DMigoto runs
//! the draws, then the keys, then the `post` lines, so a key only fires in a frame where the character was drawn.
//! Before each write the files go through `crate::backups`, which is what the app's Undo restores, and
//! `crate::originals` keeps the author's copy from before the first change. When a write leaves a file with none of
//! gachamod's markers, that copy is what gets written, byte for byte, so taking a change out never depends on the
//! markers alone.

use crate::backups::{self, Backup};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::ini::{self, KeyVar};
use crate::model::ModEntry;
use crate::originals;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

// ── what the UI gets ──

/// One `key =` or `back =` line of a key section.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyLine {
    /// "key" or "back" (the key that steps a cycle backwards).
    pub field: String,
    /// Its place among the section's lines of the same field, counting lines that are off.
    pub index: u32,
    /// As written now ("ctrl VK_F6", "XB_LEFT_SHOULDER XB_A").
    pub value: String,
    /// Readable ("Ctrl+F6", "Pad LB+Pad A").
    pub label: String,
    /// The author's line when gachamod changed it, and its readable form.
    pub original: Option<String>,
    pub original_label: Option<String>,
    pub off: bool,
    /// A controller binding (XB_ buttons only).
    pub pad: bool,
}

/// One key section (`[KeySwap]`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyEntry {
    /// The .ini's path inside the mod folder, forward slashes.
    pub ini: String,
    pub section: String,
    /// "cycle", "toggle", "hold" or "activate".
    pub kind: String,
    /// What it changes, readable ("Jacket", "Hair, Hat"), from the variable and section names.
    pub name: String,
    pub vars: Vec<KeyVar>,
    /// The author's condition (gachamod's own part left out).
    pub condition: Option<String>,
    pub lines: Vec<KeyLine>,
    /// Every key line of the section is off.
    pub off: bool,
    /// It only works while the character is on screen (the author's condition or gachamod's).
    pub on_screen: bool,
}

/// A mod's keys and where it stands on "only while on screen".
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModKeys {
    pub mod_id: String,
    pub inis: Vec<String>,
    pub keys: Vec<KeyEntry>,
    /// "own": the mod already limits its keys itself; "on": gachamod did it; "partial": gachamod did it for some
    /// files; "off": keys work any time and the fix can be made; "cant": no section that draws the character was
    /// found; "global": the mod draws no character (a UI or effects mod); "none": no keys.
    pub on_screen: String,
    /// One sentence about `on_screen` when it needs saying.
    pub on_screen_note: Option<String>,
    /// gachamod changed or turned off some of the author's keys.
    pub changed: bool,
    /// With "own": the author forgot some keys, and those can be made to wait as well.
    #[serde(default)]
    pub left: bool,
    /// The files whose keys the check can still be given to.
    #[serde(skip)]
    pub can_wait: Vec<String>,
}

/// Which line to rebind.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyTarget { pub ini: String, pub section: String, pub field: String, pub index: u32 }

/// A line and the key it gets.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyMove { pub target: KeyTarget, pub binding: String }

/// A key line on the number pad, with the key proposed for it. `to` is None when no key is free.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumpadMove { pub ini: String, pub section: String, pub field: String, pub index: u32, pub label: String, pub to: Option<String> }

/// A section that draws the character, picked by hand or by the AI helper.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrawRef { pub ini: String, pub section: String }

/// The result of a key edit: the keys now, the backup that undoes it (None when nothing changed) and a sentence for
/// the user when something needs saying.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyEdit { pub keys: ModKeys, pub backup: Option<Backup>, pub note: Option<String> }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModBackup { pub mod_id: String, pub name: String, pub backup: Backup }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModSkip { pub mod_id: String, pub name: String, pub reason: String }

/// "Only while on screen" for every mod of a game.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnScreenAll {
    pub changed: Vec<ModBackup>,
    /// Mods the fix couldn't be made for, with why (the AI helper can look at them).
    pub skipped: Vec<ModSkip>,
    /// Mods that already did it, or have no keys to change.
    pub already: u32,
}

/// A mod that has gachamod's on-screen check, so it can be taken out of just that one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnScreenMod {
    pub mod_id: String,
    pub name: String,
    pub character: Option<String>,
    pub enabled: bool,
    /// Only some of its files have it ("partial").
    pub partial: bool,
}

/// One side of a key clash.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashKey {
    pub mod_id: String,
    pub name: String,
    pub character: Option<String>,
    pub ini: String,
    pub section: String,
    pub field: String,
    pub index: u32,
    pub value: String,
    pub label: String,
    /// What the key does in that mod ("Jacket").
    pub what: String,
    pub on_screen: bool,
    /// The automatic "only while on screen" fix can be made for this line.
    pub fixable: bool,
    /// This one has to take another key to end the clash. The others keep theirs.
    #[serde(default)]
    pub moves: bool,
    /// The free key for it, written as a binding, and how it reads. None when no key is free.
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub to_label: Option<String>,
}

/// A key that two or more enabled mods bind and that can fire in both at once. `keys`: only the lines at fault, which work at any
/// time or share the key with another mod of the same character. `others`: the mods that use the key too and do wait until
/// they are on screen, so nothing is wrong with them. `fix`: what ends it. "check": they are never on screen together, so waiting
/// until they are is enough. "key": they can be, or one can't wait, so one needs another key.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyClash { pub label: String, pub keys: Vec<ClashKey>, #[serde(default)] pub others: Vec<ClashMod>, #[serde(default)] pub fix: String }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashMod { pub mod_id: String, pub name: String }

/// The sections of one ini that may draw the character, for the AI helper (no other file contents).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IniOutline {
    pub ini: String,
    pub namespace: Option<String>,
    /// Key section names in this ini.
    pub keys: Vec<String>,
    pub sections: Vec<SectionOutline>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionOutline { pub section: String, pub lines: Vec<String> }

// ── markers ──

const KEY_WAS: &str = "; gachamod changed this key. It was: ";
const KEY_OFF: &str = "; gachamod turned this key off: ";
const OS_ADDED: &str = "; gachamod added the next line (keys only while on screen)";
const OS_WAS: &str = "; gachamod changed the next line (keys only while on screen). It was: ";
const OS_SECTION: &str = "; gachamod added this section (keys only while on screen)";
const FLAG: &str = "gachamod_onscreen";

fn marker<'a>(line: &'a str, prefix: &str) -> Option<&'a str> { line.trim_start().strip_prefix(prefix) }
/// A key line gachamod turned off, as it was when on.
pub(crate) fn off_line(line: &str) -> Option<&str> { marker(line, KEY_OFF) }
fn is_marker(line: &str, exact: &str) -> bool { line.trim() == exact }

// ── a file, line by line ──

#[derive(Debug, Clone, Copy, PartialEq)]
enum Enc { Utf8, Utf8Bom, Bytes, Utf16Le, Utf16Be }

/// An ini's text as lines with their own endings, written back exactly as read apart from the lines changed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Doc { enc: Enc, pub(crate) lines: Vec<String>, ends: Vec<&'static str>, nl: &'static str }

impl Doc {
    pub(crate) fn from_bytes(b: &[u8]) -> Doc {
        let utf16 = |rest: &[u8], le: bool| {
            let units: Vec<u16> = rest.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
            String::from_utf16_lossy(&units)
        };
        let (enc, text) = if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            (Enc::Utf8Bom, String::from_utf8_lossy(r).into_owned())
        } else if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
            (Enc::Utf16Le, utf16(r, true))
        } else if let Some(r) = b.strip_prefix(&[0xFE, 0xFF]) {
            (Enc::Utf16Be, utf16(r, false))
        } else {
            match std::str::from_utf8(b) {
                Ok(s) => (Enc::Utf8, s.to_string()),
                // GBK or Latin-1 comments: keep every byte as it is (each byte is one char here)
                Err(_) => (Enc::Bytes, b.iter().map(|&c| c as char).collect()),
            }
        };
        Doc::from_text(enc, &text)
    }

    fn from_text(enc: Enc, text: &str) -> Doc {
        let (mut lines, mut ends) = (Vec::new(), Vec::new());
        let mut rest = text;
        while !rest.is_empty() {
            match rest.find('\n') {
                Some(i) => {
                    let crlf = i > 0 && rest.as_bytes()[i - 1] == b'\r';
                    lines.push(rest[..if crlf { i - 1 } else { i }].to_string());
                    ends.push(if crlf { "\r\n" } else { "\n" });
                    rest = &rest[i + 1..];
                }
                None => { lines.push(rest.to_string()); ends.push(""); rest = ""; }
            }
        }
        let crlf = ends.iter().filter(|e| **e == "\r\n").count();
        let lf = ends.iter().filter(|e| **e == "\n").count();
        Doc { enc, lines, ends, nl: if lf > crlf { "\n" } else { "\r\n" } }
    }

    fn text(&self) -> String {
        let mut s = String::new();
        for (l, e) in self.lines.iter().zip(&self.ends) { s.push_str(l); s.push_str(e); }
        s
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let text = self.text();
        match self.enc {
            Enc::Utf8 => text.into_bytes(),
            Enc::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
            Enc::Bytes => text.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }).collect(),
            Enc::Utf16Le => [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(|u| u.to_le_bytes())).collect(),
            Enc::Utf16Be => [0xFE, 0xFF].into_iter().chain(text.encode_utf16().flat_map(|u| u.to_be_bytes())).collect(),
        }
    }

    pub(crate) fn insert(&mut self, at: usize, line: String) {
        // a line added after a last line without a newline needs one first
        if at > 0 && at == self.lines.len() && self.ends[at - 1].is_empty() { self.ends[at - 1] = self.nl; }
        self.lines.insert(at, line);
        self.ends.insert(at, self.nl);
    }

    pub(crate) fn remove(&mut self, at: usize) { self.lines.remove(at); self.ends.remove(at); }
}

#[derive(Debug, Clone)]
struct Sec { name: String, lower: String, head: usize, end: usize }

pub(crate) fn header_name(line: &str) -> Option<&str> {
    let t = line.trim();
    let r = t.strip_prefix('[').filter(|_| !crate::live::is_list(t))?;
    Some(r.find(']').map(|i| &r[..i]).unwrap_or(r).trim())
}

fn sections(doc: &Doc) -> Vec<Sec> {
    let mut out: Vec<Sec> = Vec::new();
    for (i, l) in doc.lines.iter().enumerate() {
        if let Some(name) = header_name(l) {
            if let Some(last) = out.last_mut() { last.end = i; }
            out.push(Sec { lower: name.to_lowercase(), name: name.to_string(), head: i, end: doc.lines.len() });
        }
    }
    out
}

/// `key = value` of a live line (not a comment): the lowercased key and the trimmed value.
pub(crate) fn kv(line: &str) -> Option<(String, &str)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') || t.starts_with('[') { return None; }
    let (k, v) = t.split_once('=')?;
    Some((k.trim().to_lowercase(), v.trim()))
}

fn is_key_section(lower: &str) -> bool { lower.starts_with("key") }
fn is_override(lower: &str) -> bool { lower.starts_with("textureoverride") || lower.starts_with("shaderoverride") }

/// One ini of a mod, read for editing.
struct IniDoc { rel: String, abs: PathBuf, raw: Vec<u8>, doc: Doc }

impl IniDoc {
    /// Writing it back unchanged gives the same bytes (false for broken text that can't be kept exactly).
    fn exact(&self) -> bool { Doc::from_bytes(&self.raw).to_bytes() == self.raw }
    fn changed(&self) -> bool { self.doc.to_bytes() != self.raw }
    /// The file as it is now with every marked change of gachamod's taken out.
    fn clean(&self) -> Vec<u8> {
        if !self.exact() { return self.raw.clone(); }
        let mut d = Doc::from_bytes(&self.raw);
        reset_doc(&mut d);
        strip_on_screen(&mut d);
        d.to_bytes()
    }
    /// Make the doc the author's kept copy when that copy reads and writes back byte for byte.
    fn take(&mut self, original: Vec<u8>) -> bool {
        let d = Doc::from_bytes(&original);
        if d.to_bytes() != original { return false; }
        self.doc = d;
        true
    }
}

/// Any line gachamod added or changed is marked by a comment starting like this.
fn has_marks(doc: &Doc) -> bool { doc.lines.iter().any(|l| l.trim_start().starts_with("; gachamod ")) }

const MAX_INI: u64 = 16 * 1024 * 1024;

fn load(dir: &Path) -> Vec<IniDoc> {
    ini::mod_inis(dir).into_iter().filter_map(|(abs, rel)| {
        if std::fs::metadata(&abs).ok()?.len() > MAX_INI { return None; }
        let raw = std::fs::read(&abs).ok()?;
        let doc = Doc::from_bytes(&raw);
        Some(IniDoc { rel, abs, raw, doc })
    }).collect()
}

// ── key lines ──

#[derive(Debug, Clone)]
struct LineAt {
    at: usize,
    field: &'static str,
    index: u32,
    off: bool,
    /// The line as it would be live (for an off line, the stored line).
    raw: String,
    /// The author's line, when gachamod changed it (from the marker above).
    was: Option<String>,
}

fn key_lines(doc: &Doc, sec: &Sec) -> Vec<LineAt> {
    let mut out = Vec::new();
    let (mut nk, mut nb) = (0u32, 0u32);
    for i in sec.head + 1..sec.end {
        let line = &doc.lines[i];
        let (raw, off) = match marker(line, KEY_OFF) { Some(r) => (r.to_string(), true), None => (line.clone(), false) };
        let Some((k, v)) = kv(&raw) else { continue };
        let field = match k.as_str() { "key" => "key", "back" => "back", _ => continue };
        if v.is_empty() { continue; }
        let n = if field == "key" { &mut nk } else { &mut nb };
        let index = *n;
        *n += 1;
        let was = (i > sec.head + 1).then(|| marker(&doc.lines[i - 1], KEY_WAS).map(String::from)).flatten();
        out.push(LineAt { at: i, field, index, off, raw, was });
    }
    out
}

fn line_value(raw: &str) -> String { kv(raw).map(|(_, v)| v.to_string()).unwrap_or_default() }

fn is_pad_binding(value: &str) -> bool {
    let keys: Vec<&str> = value.split_whitespace().filter(|t| !is_modifier_token(t)).collect();
    !keys.is_empty() && keys.iter().all(|t| t.to_ascii_uppercase().starts_with("XB"))
}

fn is_modifier_token(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    matches!(l.as_str(), "ctrl" | "alt" | "shift" | "windows") || l.starts_with("no_")
}

// ── variables that say "the character is on screen" ──

/// `$name` and `$\namespace\name` references in an expression: (namespace lowercased if any, name lowercased).
fn var_refs(expr: &str) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    let b = expr.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'$' {
            let start = i + 1;
            let mut j = start;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'\\' || b[j] == b'.') { j += 1; }
            let r = expr[start..j].to_lowercase();
            if let Some(path) = r.strip_prefix('\\') {
                if let Some((ns, name)) = path.rsplit_once('\\') { out.push((Some(ns.to_string()), name.to_string())); }
            } else if !r.is_empty() {
                out.push((None, r));
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// `$name = v`, `post $name = v` or `$\namespace\name = v` (any indentation): (namespace and name lowercased, value).
fn assign(line: &str) -> Option<(Option<String>, String, String)> {
    let (k, v) = kv(line)?;
    let k = k.strip_prefix("post").map(str::trim_start).unwrap_or(&k);
    let path = k.strip_prefix('$')?;
    let (ns, name) = match path.strip_prefix('\\') {
        Some(p) => { let (ns, n) = p.rsplit_once('\\')?; (Some(ns.to_string()), n) }
        None => (None, path),
    };
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') { return None; }
    Some((ns, name.to_string(), v.to_string()))
}

/// The condition holds while the variable is 0 (`$active == 0`, `!$active`): the key works when the character is NOT there.
fn wants_off(cond: &str, name: &str) -> bool {
    let c = cond.to_lowercase();
    c.match_indices(name).any(|(i, _)| {
        let start = c[..i].rfind('$');
        let whole = start.is_some_and(|s| c[s + 1..i].is_empty() || c[s + 1..i].ends_with('\\') && !c[s + 1..i].contains(' '));
        let after = &c[i + name.len()..];
        if !whole || after.starts_with(|x: char| x.is_ascii_alphanumeric() || x == '_') { return false; }
        c[..start.unwrap_or(0)].trim_end().ends_with('!')
            || after.trim_start().strip_prefix("==").is_some_and(|v| is_zero(v.trim_start().split(|x: char| !(x.is_ascii_digit() || x == '.')).next().unwrap_or_default()))
    })
}
fn is_zero(v: &str) -> bool { v.parse::<f64>().is_ok_and(|n| n == 0.0) }

/// The sections `start` picks and the command lists they run, directly or through other command lists.
fn reached(doc: &Doc, secs: &[Sec], start: impl Fn(&Sec) -> bool) -> HashSet<usize> {
    let by_name: HashMap<&str, usize> = secs.iter().enumerate().map(|(i, s)| (s.lower.as_str(), i)).collect();
    let mut seen = HashSet::new();
    let mut todo: Vec<usize> = secs.iter().enumerate().filter(|(_, s)| start(s)).map(|(i, _)| i).collect();
    while let Some(i) = todo.pop() {
        if !seen.insert(i) { continue; }
        for l in &doc.lines[secs[i].head + 1..secs[i].end] {
            if let Some((k, v)) = kv(l) {
                if k == "run" { if let Some(&j) = by_name.get(v.to_lowercase().as_str()) { todo.push(j); } }
            }
        }
    }
    seen
}

/// `reached` over all inis of a mod: a command list can stand in another file, of the same namespace or named by it
/// (`run = CommandList\Bird\Body`).
fn reached_all(docs: &[IniDoc], secs: &[Vec<Sec>], ns: &HashMap<String, usize>, home: &[usize], start: impl Fn(&Sec) -> bool) -> Vec<HashSet<usize>> {
    let mut by_name: HashMap<(usize, &str), Vec<(usize, usize)>> = HashMap::new();
    for (di, l) in secs.iter().enumerate() { for (i, s) in l.iter().enumerate() { by_name.entry((home[di], s.lower.as_str())).or_default().push((di, i)); } }
    let mut seen = vec![HashSet::new(); docs.len()];
    let mut todo: Vec<(usize, usize)> = secs.iter().enumerate().flat_map(|(di, l)| l.iter().enumerate().filter(|(_, s)| start(s)).map(move |(i, _)| (di, i))).collect();
    while let Some((di, i)) = todo.pop() {
        if !seen[di].insert(i) { continue; }
        for l in &docs[di].doc.lines[secs[di][i].head + 1..secs[di][i].end] {
            let Some(run) = kv(l).filter(|(k, _)| k == "run").map(|(_, v)| v.to_lowercase()) else { continue };
            let there = match run.strip_prefix("commandlist\\").and_then(|p| p.rsplit_once('\\')) {
                Some((n, name)) => ns.get(n).and_then(|&o| by_name.get(&(o, format!("commandlist{name}").as_str())).cloned()),
                None => by_name.get(&(home[di], run.as_str())).cloned(),
            };
            todo.extend(there.unwrap_or_default());
        }
    }
    seen
}

/// The namespaces of a mod's inis, and which ini each one's variables belong to: files with the same namespace share them, so the
/// first of those stands for all.
fn scopes(docs: &[IniDoc], secs: &[Vec<Sec>]) -> (HashMap<String, usize>, Vec<usize>) {
    let mut ns: HashMap<String, usize> = HashMap::new();
    let home = docs.iter().zip(secs).enumerate().map(|(i, (d, s))| namespace_of(&d.doc, s).map_or(i, |n| *ns.entry(n.to_lowercase()).or_insert(i))).collect();
    (ns, home)
}

/// Where an ini sets variables to 1 while drawing (or to 2 and counts down from there), and back to 0 each frame. `set` gets, per owning ini and variable,
/// the sections of this ini that set it (none when this ini sets another's flag through `ns`, its namespaces). `di`: the ini its own
/// variables belong to.
/// `present`: [Present] and what it runs, once a frame. `drawn`: overrides and what they run, when something is drawn.
fn flag_sets(doc: &Doc, secs: &[Sec], di: usize, ns: &HashMap<String, usize>, (present, drawn): (&HashSet<usize>, &HashSet<usize>), set: &mut [HashMap<String, Vec<usize>>], reset: &mut [HashSet<String>]) {
    for (si, s) in secs.iter().enumerate() {
        let in_present = present.contains(&si);
        let draws = !in_present && drawn.contains(&si);
        if !in_present && !draws { continue; }
        for l in &doc.lines[s.head + 1..s.end] {
            let Some((n, name, v)) = assign(l) else { continue };
            let Some(owner) = (match &n { None => Some(di), Some(n) => ns.get(n).copied() }) else { continue };
            if in_present && (is_zero(&v) || v.contains('-') && var_refs(&v).iter().any(|r| r.1 == name)) {
                reset[owner].insert(name);
            } else if draws && v.parse::<f64>().is_ok_and(|n| n > 0.0) {
                let at = set[owner].entry(name).or_default();
                if owner == di { at.push(si); }
            }
        }
    }
}

/// Variables an ini sets to 1 where something is drawn and back to 0 in [Present] (or a command list [Present] runs):
/// (var, sections of this ini setting it).
fn onscreen_vars(doc: &Doc, secs: &[Sec]) -> HashMap<String, Vec<usize>> {
    let mut set = vec![HashMap::new()];
    let mut reset = vec![HashSet::new()];
    flag_sets(doc, secs, 0, &HashMap::new(), (&reached(doc, secs, |s| s.lower == "present"), &reached(doc, secs, |s| is_override(&s.lower))), &mut set, &mut reset);
    let mut set = set.pop().unwrap_or_default();
    set.retain(|k, v| !v.is_empty() && reset[0].contains(k));
    set
}

/// The on-screen variables of every ini of a mod, including flags one ini sets in another through its namespace
/// (`$\LootBeacons\Master\chest_detected = 1`).
fn onscreen_flags(docs: &[IniDoc], secs: &[Vec<Sec>], ns: &HashMap<String, usize>, home: &[usize]) -> Vec<HashSet<String>> {
    let mut set = vec![HashMap::new(); docs.len()];
    let mut reset = vec![HashSet::new(); docs.len()];
    // `post $active = $bodySeen`: a flag handed on once a frame says the same
    let mut handed: Vec<((usize, String), (usize, String))> = Vec::new();
    // declared as 0, and nothing in the mod ever sets it to more: a key that needs it never works
    let mut never: Vec<(usize, String)> = Vec::new();
    let mut raised: HashSet<(usize, String)> = HashSet::new();
    let present = reached_all(docs, secs, ns, home, |s| s.lower == "present");
    let drawn = reached_all(docs, secs, ns, home, |s| is_override(&s.lower));
    for (di, d) in docs.iter().enumerate() {
        flag_sets(&d.doc, &secs[di], home[di], ns, (&present[di], &drawn[di]), &mut set, &mut reset);
        let owner = |n: &Option<String>| match n { None => Some(home[di]), Some(n) => ns.get(n).copied() };
        for l in &d.doc.lines {
            if let Some((n, name, _)) = assign(l).filter(|a| !is_zero(&a.2)) { raised.extend(owner(&n).map(|o| (o, name))); }
            let words = l.to_lowercase();
            let Some(rest) = words.trim().strip_prefix("global ").map(str::trim).and_then(|r| r.strip_prefix('$')) else { continue };
            let (name, value) = rest.split_once('=').map_or((rest, "0"), |(n, v)| (n, v));
            if is_zero(value.trim()) && (name.trim() == FLAG || says_drawn(name.trim())) { never.push((home[di], name.trim().to_string())); }
        }
        for &si in &present[di] {
            for l in &d.doc.lines[secs[di][si].head + 1..secs[di][si].end] {
                let Some((n, name, v)) = assign(l) else { continue };
                if !v.trim().strip_prefix('$').is_some_and(|r| r.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'\\' | b'.'))) { continue; }
                let Some((from_ns, from)) = var_refs(&v).pop() else { continue };
                if let (Some(to), Some(at)) = (owner(&n), owner(&from_ns)) { handed.push(((to, name), (at, from))); }
            }
        }
    }
    let mut flags: Vec<HashSet<String>> = set.into_iter().zip(reset).map(|(s, r)| s.into_keys().filter(|k| r.contains(k)).collect()).collect();
    for (o, name) in never { if !raised.contains(&(o, name.clone())) { flags[o].insert(name); } }
    while let Some(((o, name), _)) = handed.iter().find(|((o, name), (at, from))| flags[*at].contains(from) && !flags[*o].contains(name)) { flags[*o].insert(name.clone()); }
    flags
}

/// The ini's explicit `namespace =` (above the first section), when it has one.
fn namespace_of(doc: &Doc, secs: &[Sec]) -> Option<String> {
    let first = secs.first().map(|s| s.head).unwrap_or(doc.lines.len());
    doc.lines[..first].iter().find_map(|l| kv(l).filter(|(k, _)| k == "namespace").map(|(_, v)| v.to_string())).filter(|v| !v.is_empty())
}

/// The first live `condition =` line of a section.
fn condition_at(doc: &Doc, sec: &Sec) -> Option<usize> {
    (sec.head + 1..sec.end).find(|&i| kv(&doc.lines[i]).is_some_and(|(k, _)| k == "condition"))
}

// ── sections that draw the character ──

/// A per-frame flag whose name says "drawn this frame": `$active`, `$activecharacter`, `$object_detected`. Mods
/// reset other flags each frame too, and those mean something else: `$detectskyward` (a weapon is held, by
/// whoever holds it), `$attack`, `$loading`, `$submerged_start` (the swim icon is up).
fn says_drawn(var: &str) -> bool {
    let v = var.to_lowercase();
    v.contains("active") || v.contains("onscreen") || v.contains("on_screen") || v.contains("visible") || v.ends_with("detected")
}

/// How sure we are that an override section means "the character is drawn now". Lower is better; None: not a draw.
fn draw_tier(doc: &Doc, secs: &[Sec], si: usize, own: &HashMap<String, Vec<usize>>) -> Option<u8> {
    let sec = &secs[si];
    if !sec.lower.starts_with("textureoverride") { return None; }
    let pairs = |s: &Sec| doc.lines[s.head + 1..s.end].iter().filter_map(|l| kv(l).map(|(k, _)| k)).collect::<Vec<String>>();
    let mine = pairs(sec);
    if !mine.iter().any(|k| k == "hash") { return None; }
    // vertex count raises run once when the buffer is made, not per frame
    if mine.iter().any(|k| k.starts_with("override_")) { return None; }
    // the author's own "drawn" flag is the surest sign (gachamod's own flag says only where it was put before)
    if own.iter().any(|(var, at)| at.contains(&si) && var != FLAG && says_drawn(var)) { return Some(0); }
    // what the section does, also through the command lists it runs (merged mods bind vb0 in one per skin)
    let ran = reached(doc, secs, |s| s.head == sec.head);
    let keys: Vec<String> = ran.iter().flat_map(|&j| pairs(&secs[j])).collect();
    let base = sec.lower.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_' || c == '.');
    let vb = keys.iter().any(|k| k.len() == 3 && k.starts_with("vb") && k.as_bytes()[2].is_ascii_digit());
    let draw = keys.iter().any(|k| k == "draw");
    if (base.ends_with("position") || base.ends_with("blend")) && (vb || draw) { return Some(1); }
    if vb || draw { return Some(2); }
    if keys.iter().any(|k| k == "ib" || k == "match_first_index" || k == "drawindexed" || k == "handling") { return Some(3); }
    Some(4)
}

/// What tells a section that draws a character from one that draws a weapon or a prop: the words the game's characters go
/// by in section names (`words`), and in `game` whose model each hash is (live/who.rs). Empty: nothing is known.
#[derive(Default)]
struct Signs { words: Vec<String>, game: String }

impl Signs {
    fn of(game: &str) -> Signs { Signs { words: character_words(game), game: game.into() } }
    /// Surely a part of a character's body.
    fn body(&self, hash: &str) -> bool { !self.game.is_empty() && crate::live::watches(&self.game, hash) }
    /// Drawn without the character too: shared with others, a weapon, a pet, a plain square.
    fn anywhere(&self, hash: &str) -> bool { !self.game.is_empty() && crate::live::says_nothing(&self.game, hash) }
}

/// Words the game's characters go by in section names (`TextureOverrideRaidenShogunPosition`): names, other names
/// and in-game file names, and the words of each. Words under four letters are left out ("Ei", "Hu"), since they
/// turn up inside other words.
fn character_words(game: &str) -> Vec<String> {
    let t = crate::aliases::table(game);
    let names = t.characters.iter().flat_map(|c| std::iter::once(&c.name).chain(&c.aka))
        .chain(t.groups.iter().flat_map(|g| std::iter::once(&g.name).chain(&g.members).chain(&g.aka)));
    let mut out: HashSet<String> = HashSet::new();
    for n in names {
        out.insert(crate::aliases::norm(n));
        out.extend(crate::aliases::tokens(n));
    }
    out.into_iter().filter(|w| w.chars().count() >= 4).collect()
}

/// The sections that draw the character's mesh, best kind first. Texture-only overrides (tier 4) are left out: a
/// texture can also show in menus or on other things, so those mods go to the AI helper or the user instead.
/// When some sections are named after a character (`Signs::words`), the others are left out too: a weapon, glider or prop
/// in the same file shows with whoever uses it.
/// Sections whose hash is surely the character's body always count, whatever their kind and name: many characters have
/// other models for menus, cutscenes, a transformation or far away, and the toggles have to work there as well. Next to
/// one of those, a section for something the game draws without the character doesn't count.
fn draw_sections(doc: &Doc, secs: &[Sec], signs: &Signs) -> Vec<usize> {
    let own = onscreen_vars(doc, secs);
    let mut tiers: Vec<(usize, u8)> = secs.iter().enumerate()
        .filter_map(|(i, _)| draw_tier(doc, secs, i, &own).filter(|t| *t <= 3).map(|t| (i, t))).collect();
    let hash = |i: usize| doc.lines[secs[i].head + 1..secs[i].end].iter().filter_map(|l| kv(l)).find(|(k, _)| k == "hash").map(|(_, v)| v.trim().to_ascii_lowercase()).unwrap_or_default();
    let bodies: Vec<usize> = tiers.iter().map(|(i, _)| *i).filter(|&i| signs.body(&hash(i))).collect();
    let named: Vec<(usize, u8)> = tiers.iter().copied().filter(|(i, _)| {
        let n = crate::aliases::norm(&secs[*i].name);
        signs.words.iter().any(|w| n.contains(w.as_str()))
    }).collect();
    if !named.is_empty() { tiers = named; }
    let Some(best) = tiers.iter().map(|(_, t)| *t).min() else { return Vec::new() };
    let mut out: Vec<usize> = tiers.into_iter().filter(|(i, t)| *t == best && (bodies.is_empty() || !signs.anywhere(&hash(*i)))).map(|(i, _)| i).chain(bodies.iter().copied()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Any TextureOverride with a hash: the mod draws or retextures something. Mods with none (UI shaders, effects)
/// have no character, so their keys are meant to work everywhere.
fn has_texture_override(doc: &Doc, secs: &[Sec]) -> bool {
    secs.iter().any(|s| s.lower.starts_with("textureoverride") && doc.lines[s.head + 1..s.end].iter().any(|l| kv(l).is_some_and(|(k, _)| k == "hash")))
}

// ── reading a mod ──

struct Analysis {
    keys: Vec<KeyEntry>,
    /// The author's own on-screen gating is used by some key.
    own: bool,
    /// Some key section is gated by gachamod's flag.
    ours: bool,
    /// Key sections without any on-screen gating, per ini index.
    ungated: BTreeMap<usize, Vec<usize>>,
    /// Any ini has a TextureOverride with a hash.
    draws: bool,
}

/// A key section while reading a mod.
struct Found { di: usize, si: usize, now: Option<String>, author: Option<String>, own: bool, ours: bool, sets: Vec<String> }

fn analyse(docs: &[IniDoc]) -> Analysis {
    let mut a = Analysis { keys: Vec::new(), own: false, ours: false, ungated: BTreeMap::new(), draws: false };
    let secs: Vec<Vec<Sec>> = docs.iter().map(|d| sections(&d.doc)).collect();
    let (by_ns, home) = scopes(docs, &secs);
    let owner = |di: usize, ns: &Option<String>| match ns { None => Some(home[di]), Some(n) => by_ns.get(n).copied() };
    let flags = onscreen_flags(docs, &secs, &by_ns, &home);
    // variables something other than a key sets to a value other than 0
    let mut free: Vec<HashSet<String>> = vec![HashSet::new(); docs.len()];
    let mut found: Vec<Found> = Vec::new();
    for (di, d) in docs.iter().enumerate() {
        let doc = &d.doc;
        a.draws |= has_texture_override(doc, &secs[di]);
        for (si, s) in secs[di].iter().enumerate() {
            if !is_key_section(&s.lower) {
                if s.lower == "constants" { continue; }
                for l in &doc.lines[s.head + 1..s.end] {
                    if let Some((ns, name, v)) = assign(l) { if !is_zero(&v) { if let Some(o) = owner(di, &ns) { free[o].insert(name); } } }
                }
                continue;
            }
            if key_lines(doc, s).is_empty() { continue; }
            // the condition as it is now, and the author's
            let cond_at = condition_at(doc, s);
            let now = cond_at.map(|i| line_value(&doc.lines[i])).filter(|c| !c.is_empty());
            let author = now.as_deref().and_then(bare_condition);
            let (mut own, mut ours) = (false, false);
            for (ns, name) in now.as_deref().map(var_refs).unwrap_or_default() {
                let Some(o) = owner(di, &ns) else {
                    // another mod's flag by name (a shared "active" helper): trust names that say so
                    if says_drawn(&name) { own = true; }
                    continue;
                };
                if !flags[o].contains(&name) || now.as_deref().is_some_and(|c| wants_off(c, &name)) { continue; }
                if name == FLAG { ours = true; } else { own = true; }
            }
            let sets = section_vars(doc, s).into_iter().map(|v| v.var.to_lowercase()).collect();
            found.push(Found { di, si, now, author, own, ours, sets });
        }
    }
    // A variable that only gated keys change is gated too: [KeyMenu] with `condition = $active == 1` opens `$menu`,
    // so keys that need `$menu == 1` only work while the character is on screen.
    loop {
        let mut via: HashMap<(usize, String), (bool, bool)> = HashMap::new();
        let mut open: HashSet<(usize, String)> = HashSet::new();
        for f in &found {
            for v in &f.sets {
                if f.own || f.ours {
                    let e = via.entry((home[f.di], v.clone())).or_default();
                    e.0 |= f.own;
                    e.1 |= f.ours;
                } else {
                    open.insert((home[f.di], v.clone()));
                }
            }
        }
        let mut changed = false;
        for f in found.iter_mut().filter(|f| !f.own && !f.ours) {
            for (ns, name) in f.now.as_deref().map(var_refs).unwrap_or_default() {
                let Some(o) = owner(f.di, &ns).filter(|o| !free[*o].contains(&name)) else { continue };
                let k = (o, name);
                if open.contains(&k) { continue; }
                if let Some(&(o, u)) = via.get(&k) { f.own |= o; f.ours |= u; changed = true; }
            }
        }
        if !changed { break; }
    }
    for f in found {
        let doc = &docs[f.di].doc;
        let s = &secs[f.di][f.si];
        a.own |= f.own;
        a.ours |= f.ours;
        if !f.own && !f.ours { a.ungated.entry(f.di).or_default().push(s.head); }
        let vars = section_vars(doc, s);
        let kind = (s.head + 1..s.end).find_map(|i| kv(&doc.lines[i]).filter(|(k, _)| k == "type").map(|(_, v)| v.to_lowercase()))
            .filter(|t| matches!(t.as_str(), "cycle" | "toggle" | "hold" | "activate")).unwrap_or_else(|| "activate".into());
        let out: Vec<KeyLine> = key_lines(doc, s).iter().map(|l| {
            let value = line_value(&l.raw);
            let original = l.was.as_deref().map(line_value);
            KeyLine {
                field: l.field.into(), index: l.index, label: ini::binding_label(&value), pad: is_pad_binding(&value),
                original_label: original.as_deref().map(ini::binding_label), original, off: l.off, value,
            }
        }).collect();
        a.keys.push(KeyEntry {
            ini: docs[f.di].rel.clone(), section: s.name.clone(), name: entry_name(&s.name, &vars), kind, vars, condition: f.author,
            off: out.iter().all(|l| l.off), lines: out, on_screen: f.own || f.ours,
        });
    }
    a
}

fn section_vars(doc: &Doc, s: &Sec) -> Vec<KeyVar> {
    doc.lines[s.head + 1..s.end].iter().filter_map(|l| {
        let (k, v) = kv(l)?;
        let name = k.strip_prefix('$')?;
        if name.is_empty() || name.contains('\\') || name.contains(' ') { return None; }
        let values = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(ini::norm_value).collect();
        Some(KeyVar { var: name.to_string(), values })
    }).collect()
}

/// A variable that says nothing about what a key does: the credits picture many mods clear on any key
/// (`$creditinfo = 0` in every key section).
pub(crate) fn noise_var(var: &str) -> bool { var.to_lowercase().contains("credit") }

/// `$swapvar`, `$swapvarg`, `$swaptex2`: names from a template, so the section name is used when it says more.
fn stock_var(var: &str) -> bool {
    let v = var.to_lowercase();
    let Some(rest) = v.strip_prefix("swap") else { return false };
    let rest = rest.strip_prefix("var").or_else(|| rest.strip_prefix("tex")).unwrap_or(rest);
    rest.len() <= 2 && rest.bytes().all(|c| c.is_ascii_alphanumeric())
}

/// "Jacket" from `$jacket`, or from the section name when the variable says nothing (`$swapvar` in [KeyHat]). A key
/// that sets more than three things is named by its section ("Reset"), or by the first two and how many more.
fn entry_name(section: &str, vars: &[KeyVar]) -> String {
    let from_section = ini::section_label(section);
    let section_says = !ini::generic_label(&from_section);
    let mut names: Vec<String> = Vec::new();
    for v in vars.iter().filter(|v| !noise_var(&v.var)) {
        let mut l = ini::var_label(&v.var);
        if section_says && (ini::generic_label(&l) || stock_var(&v.var)) { l = from_section.clone(); }
        if !names.contains(&l) { names.push(l); }
    }
    match names.len() {
        0 => from_section,
        1..=3 => names.join(", "),
        _ if section_says => from_section,
        n => format!("{}, {}, and {} more", names[0], names[1], n - 2),
    }
}

fn state_of(a: &Analysis, can_wait: bool) -> (String, Option<String>) {
    if a.keys.is_empty() { return ("none".into(), None); }
    if a.ours && a.ungated.is_empty() { return ("on".into(), None); }
    if a.ours {
        return ("partial".into(), Some("Some toggles still work any time: gachamod couldn't find what draws the character in every file".into()));
    }
    if a.own { return ("own".into(), Some("This mod's toggles already turn off while the character isn't on screen".into())); }
    if !a.draws { return ("global".into(), Some("This mod doesn't draw a character, so the toggles work everywhere".into())); }
    if !can_wait {
        return ("cant".into(), Some("gachamod couldn't tell which part of the mod draws the character".into()));
    }
    ("off".into(), None)
}

fn read_keys(mod_id: &str, docs: &[IniDoc]) -> ModKeys {
    let a = analyse(docs);
    let ask = !a.ungated.is_empty() && !a.ours && (a.own || a.draws);
    let can_wait: Vec<String> = if ask { plan(docs, &a, None, &Signs::default()).iter().map(|g| docs[g.keys_in].rel.clone()).collect() } else { Vec::new() };
    let (state, note) = state_of(&a, !can_wait.is_empty());
    let left = state == "own" && !a.ungated.is_empty() && can_wait.len() == a.ungated.len();
    ModKeys {
        left, can_wait,
        mod_id: mod_id.to_string(), inis: docs.iter().map(|d| d.rel.clone()).collect(),
        changed: a.keys.iter().any(|k| k.lines.iter().any(|l| l.off || l.original.is_some())),
        keys: a.keys, on_screen: state, on_screen_note: note,
    }
}

/// A mod folder's keys (no database needed).
pub fn keys_in(mod_id: &str, dir: &Path) -> ModKeys { read_keys(mod_id, &load(dir)) }

// ── key names ──

/// What this PC's keyboard prints on a punctuation key ("OEM_4" is "[" in the US and "ß" in Germany).
pub(crate) fn printed(name: &str) -> Option<String> {
    #[cfg(all(windows, not(test)))]
    if let Some(vk) = name.starts_with("OEM_").then(|| vk_named(name)).flatten() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_CHAR};
        // SAFETY: a pure lookup.
        let c = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) };
        return char::from_u32(c & 0xFFFF).filter(|c| !c.is_control() && !c.is_whitespace()).map(String::from);
    }
    let _ = name;
    None
}

fn vk_named(name: &str) -> Option<u32> {
    Some(match name {
        "LBUTTON" => 0x01, "RBUTTON" => 0x02, "CANCEL" => 0x03, "MBUTTON" => 0x04, "XBUTTON1" => 0x05, "XBUTTON2" => 0x06,
        "BACK" | "BACKSPACE" => 0x08, "TAB" => 0x09, "CLEAR" => 0x0C, "RETURN" | "ENTER" => 0x0D, "SHIFT" => 0x10,
        "CONTROL" => 0x11, "MENU" => 0x12, "PAUSE" => 0x13, "CAPITAL" => 0x14, "ESCAPE" | "ESC" => 0x1B, "SPACE" => 0x20,
        "PRIOR" | "PAGEUP" => 0x21, "NEXT" | "PAGEDOWN" => 0x22, "END" => 0x23, "HOME" => 0x24, "LEFT" => 0x25, "UP" => 0x26,
        "RIGHT" => 0x27, "DOWN" => 0x28, "SELECT" => 0x29, "PRINT" => 0x2A, "EXECUTE" => 0x2B, "SNAPSHOT" => 0x2C,
        "INSERT" | "INS" => 0x2D, "DELETE" | "DEL" => 0x2E, "HELP" => 0x2F, "LWIN" => 0x5B, "RWIN" => 0x5C, "APPS" => 0x5D,
        "SLEEP" => 0x5F, "MULTIPLY" => 0x6A, "ADD" => 0x6B, "SEPARATOR" => 0x6C, "SUBTRACT" => 0x6D, "DECIMAL" => 0x6E,
        "DIVIDE" => 0x6F, "NUMLOCK" => 0x90, "SCROLL" => 0x91, "LSHIFT" => 0xA0, "RSHIFT" => 0xA1, "LCONTROL" => 0xA2,
        "RCONTROL" => 0xA3, "LMENU" => 0xA4, "RMENU" => 0xA5, "OEM_1" => 0xBA, "OEM_PLUS" => 0xBB, "OEM_COMMA" => 0xBC,
        "OEM_MINUS" => 0xBD, "OEM_PERIOD" => 0xBE, "OEM_2" => 0xBF, "OEM_3" => 0xC0, "OEM_4" => 0xDB, "OEM_5" => 0xDC,
        "OEM_6" => 0xDD, "OEM_7" => 0xDE, "OEM_8" => 0xDF, "OEM_102" => 0xE2,
        // other spellings mods use for the same keys
        "CTRL" => 0x11, "ALT" => 0x12, "LCTRL" => 0xA2, "RCTRL" => 0xA3, "LALT" => 0xA4, "RALT" => 0xA5,
        _ => {
            if let Some(n) = name.strip_prefix("NUMPAD") { if let Ok(d) = n.parse::<u32>() { if d <= 9 { return Some(0x60 + d); } } }
            if let Some(n) = name.strip_prefix('F') { if let Ok(d) = n.parse::<u32>() { if (1..=24).contains(&d) { return Some(0x6F + d); } } }
            return None;
        }
    })
}

/// A d3dx.ini key binding ("no_modifiers VK_F10", "ctrl VK_F5") as the keyboard key to press, the modifiers to hold
/// with it and the name people know it by ("F10", "Ctrl+F5"). None when it names no keyboard key.
pub fn press_of(binding: &str) -> Option<(u32, Vec<u32>, String)> {
    let (mut held, mut names, mut found) = (Vec::new(), String::new(), None);
    for t in binding.split_whitespace() {
        let (code, name) = match t.to_ascii_lowercase().as_str() {
            "ctrl" => (0x11, "Ctrl"),
            "alt" => (0x12, "Alt"),
            "shift" => (0x10, "Shift"),
            "windows" => (0x5B, "Win"),
            _ => {
                if found.is_none() && !t.to_ascii_lowercase().starts_with("no_") {
                    found = vk_code(t).filter(|c| *c >= 0x08).map(|c| (c, t));
                }
                continue;
            }
        };
        if !held.contains(&code) { held.push(code); names.push_str(name); names.push('+'); }
    }
    let (code, token) = found?;
    let name = match code {
        0x70..=0x87 => format!("F{}", code - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => (code as u8 as char).to_string(),
        _ => { let up = token.to_ascii_uppercase(); up.strip_prefix("VK_").unwrap_or(&up).to_string() }
    };
    Some((code, held, names + &name))
}

/// The Windows key code of a keyboard or mouse key name ("VK_UP", "up", "A", "0x41").
fn vk_code(token: &str) -> Option<u32> {
    let up = token.trim().to_ascii_uppercase();
    if let Some(hex) = up.strip_prefix("0X") { return u32::from_str_radix(hex, 16).ok().filter(|c| *c > 0 && *c < 256); }
    if up.len() == 1 {
        let c = up.as_bytes()[0];
        if c.is_ascii_alphanumeric() { return Some(c as u32); }
        // punctuation written as itself ("no_modifiers /")
        return match c {
            b';' => Some(0xBA), b'=' => Some(0xBB), b',' => Some(0xBC), b'-' => Some(0xBD), b'.' => Some(0xBE), b'/' => Some(0xBF),
            b'`' => Some(0xC0), b'[' => Some(0xDB), b'\\' => Some(0xDC), b']' => Some(0xDD), b'\'' => Some(0xDE), _ => None,
        };
    }
    match up.strip_prefix("VK_") {
        // "VK_J" isn't a Windows name, but people write it for J
        Some(r) if r.len() == 1 && r.as_bytes()[0].is_ascii_alphanumeric() => Some(r.as_bytes()[0] as u32),
        Some(r) => vk_named(r),
        None => vk_named(&up),
    }
}

const PAD_BUTTONS: [&str; 17] = [
    "LEFT_TRIGGER", "RIGHT_TRIGGER", "LEFT_SHOULDER", "RIGHT_SHOULDER", "LEFT_THUMB", "RIGHT_THUMB", "DPAD_UP", "DPAD_DOWN",
    "DPAD_LEFT", "DPAD_RIGHT", "A", "B", "X", "Y", "START", "BACK", "GUIDE",
];

/// Whether the loader can read a whole `key =` line ("ctrl no_shift VK_F6"). It drops one with a word it doesn't know.
pub(crate) fn readable(value: &str) -> bool {
    value.split_whitespace().all(|t| {
        let t = t.to_ascii_lowercase();
        let one = |t: &str| MODS.contains(&t) || pad_token(t).is_some() || vk_code(t).is_some();
        t == "no_modifiers" || one(&t) || t.strip_prefix("no_").is_some_and(one)
    })
}

/// The key somebody meant by a `key =` line the loader can't read, written the way it can: "_" is the key with "-" on it,
/// "ALT+1" is Alt and 1, "num 1" the 1 on the number pad. None when it isn't plain.
pub(crate) fn meant(value: &str) -> Option<String> {
    // what Shift makes of a key on a US keyboard, which the names of 3DMigoto's keys go by
    const SHIFTED: [(&str, &str); 21] = [("_", "-"), ("+", "="), ("{", "["), ("}", "]"), (":", ";"), ("\"", "'"), ("<", ","), (">", "."), ("?", "/"), ("~", "`"), ("|", "\\"),
        ("!", "1"), ("@", "2"), ("#", "3"), ("$", "4"), ("%", "5"), ("^", "6"), ("&", "7"), ("*", "8"), ("(", "9"), (")", "0")];
    let low = value.trim().to_ascii_lowercase();
    // "ctrl+j", "ctrl + j", and "ctrl++" for the plus itself
    let plus = low == "+" || low.ends_with("++") || low.ends_with(" +");
    let body = if plus { &low[..low.len() - 1] } else { low.as_str() };
    let mut words: Vec<String> = body.split(|c: char| c == '+' || c.is_whitespace()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    if plus { words.push("+".into()); }
    let mut out: Vec<String> = Vec::new();
    let mut words = words.into_iter().peekable();
    while let Some(w) = words.next() {
        let bare = w.strip_prefix("vk_").filter(|r| !r.is_empty() && vk_code(&w).is_none()).unwrap_or(&w).to_string();
        let digit = |s: &str| s.len() == 1 && s.as_bytes()[0].is_ascii_digit();
        let pad = ["numpad", "num"].iter().find_map(|p| bare.strip_prefix(p)).map(|r| r.trim_start_matches(['_', '-']).to_string());
        out.push(match (bare.as_str(), pad) {
            ("control", _) => "ctrl".into(),
            ("win", _) => "windows".into(),
            (_, Some(n)) if digit(&n) => format!("VK_NUMPAD{n}"),
            (_, Some(n)) if n.is_empty() && words.peek().is_some_and(|n| digit(n)) => format!("VK_NUMPAD{}", words.next()?),
            (b, _) => SHIFTED.iter().find(|(s, _)| *s == b).map_or(b, |(_, k)| k).to_string(),
        });
    }
    let line = out.join(" ");
    // one key, held modifiers aside: anything else is a guess
    (readable(&line) && out.iter().filter(|t| !MODS.contains(&t.as_str()) && !t.starts_with("no_")).count() == 1).then(|| compose("", &line).ok()).flatten()
}

/// Whether one press can fire both `key =` lines.
pub(crate) fn same_press(a: &str, b: &str) -> bool { matches!((combo(a), combo(b)), (Some(a), Some(b)) if overlap(&a, &b)) }

/// The first key of a section changed to `binding`, for the repair of one the loader can't read (ini/refused.rs): what it said and says now.
pub(crate) fn repair_key(doc: &mut Doc, rel: &str, section: &str, binding: &str) -> Result<(String, String)> {
    rebind_doc(doc, rel, &KeyTarget { ini: rel.into(), section: section.into(), field: "key".into(), index: 0 }, binding)
}

/// A pad button token ("XB_A", "xb2_dpad_up") as 3DMigoto spells it, and the button without the pad number.
fn pad_token(token: &str) -> Option<(String, String)> {
    let up = token.trim().to_ascii_uppercase();
    let rest = up.strip_prefix("XB_").map(|r| ("XB_", r))
        .or_else(|| ["XB1_", "XB2_", "XB3_", "XB4_"].iter().find_map(|p| up.strip_prefix(p).map(|r| (*p, r))))?;
    PAD_BUTTONS.contains(&rest.1).then(|| (format!("{}{}", rest.0, rest.1), rest.1.to_string()))
}

/// A key name the way gachamod writes it: letters and digits as themselves, everything else as a VK_ name.
fn canon_key(token: &str) -> Option<String> {
    if let Some((t, _)) = pad_token(token) { return Some(t); }
    let code = vk_code(token)?;
    if (0x30..=0x39).contains(&code) || (0x41..=0x5A).contains(&code) { return Some((code as u8 as char).to_string()); }
    let up = token.trim().to_ascii_uppercase();
    if up.starts_with("0X") { return Some(format!("0x{code:02X}")); }
    if up.len() == 1 {
        let name = match code { 0xBA => "OEM_1", 0xBB => "OEM_PLUS", 0xBC => "OEM_COMMA", 0xBD => "OEM_MINUS", 0xBE => "OEM_PERIOD",
            0xBF => "OEM_2", 0xC0 => "OEM_3", 0xDB => "OEM_4", 0xDC => "OEM_5", 0xDD => "OEM_6", _ => "OEM_7" };
        return Some(format!("VK_{name}"));
    }
    let name = up.strip_prefix("VK_").unwrap_or(&up);
    let name = match name {
        "ENTER" => "RETURN", "ESC" => "ESCAPE", "PAGEUP" => "PRIOR", "PAGEDOWN" => "NEXT", "DEL" => "DELETE",
        "INS" => "INSERT", "BACKSPACE" => "BACK", other => other,
    };
    Some(format!("VK_{name}"))
}

/// Keys the player pressed for one of gachamod's own menus ("ctrl VK_F6", "XB_LEFT_SHOULDER XB_A"), checked and
/// written one way: the held modifiers in order, then the keys by the names 3DMigoto knows. Guards (`no_...`) are
/// dropped.
pub(crate) fn clean_binding(binding: &str) -> Result<String> {
    const MODS: [&str; 4] = ["ctrl", "alt", "shift", "windows"];
    let mut held = [false; 4];
    let mut keys: Vec<String> = Vec::new();
    for t in binding.split_whitespace() {
        let l = t.to_ascii_lowercase();
        if let Some(i) = MODS.iter().position(|m| *m == l) { held[i] = true; continue; }
        if l.starts_with("no_") { continue; }
        let k = canon_key(t).ok_or_else(|| Error::Invalid(format!("\"{t}\" isn't a key name 3DMigoto knows")))?;
        if !keys.contains(&k) { keys.push(k); }
    }
    if keys.is_empty() { return Err(Error::Invalid("Pick a key. Ctrl, Alt, or Shift alone can't be a key".into())); }
    if keys.len() == 1 && keys[0] == "VK_F10" { return Err(Error::Invalid("F10 reloads mods in game. Pick another key".into())); }
    let mut out: Vec<String> = MODS.iter().zip(held).filter(|(_, h)| *h).map(|(m, _)| m.to_string()).collect();
    out.extend(keys);
    Ok(out.join(" "))
}

/// The new value for a key line: the keys the user pressed (`binding`, held modifiers then keys, like "ctrl VK_F6" or
/// "XB_LEFT_SHOULDER XB_A") written in the style of the line it replaces: the same `no_` guards (minus the modifiers
/// now held) and the same spelling of modifiers. A pad binding gets no keyboard guards.
fn compose(old: &str, binding: &str) -> Result<String> {
    let mut held: Vec<String> = Vec::new();
    let mut guards_in: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for t in binding.split_whitespace() {
        let l = t.to_ascii_lowercase();
        match l.as_str() {
            "ctrl" | "alt" | "shift" | "windows" => { if !held.contains(&l) { held.push(l); } }
            g if g.starts_with("no_") => guards_in.push(g.to_string()),
            _ => {
                let k = canon_key(t).ok_or_else(|| Error::Invalid(format!("\"{t}\" isn't a key name 3DMigoto knows")))?;
                if !keys.contains(&k) { keys.push(k); }
            }
        }
    }
    if keys.is_empty() { return Err(Error::Invalid("Pick a key. Ctrl, Alt, or Shift alone can't be a key".into())); }
    let f10 = keys.len() == 1 && keys[0] == "VK_F10";
    if f10 && (held.is_empty() || (held.contains(&"ctrl".to_string()) && held.contains(&"alt".to_string()))) {
        return Err(Error::Invalid("F10 reloads mods in game, so a mod can't use it. Pick another key".into()));
    }
    let order = |v: &mut Vec<String>| v.sort_by_key(|m| ["ctrl", "alt", "shift", "windows"].iter().position(|x| x == m).unwrap_or(9));
    order(&mut held);
    let pad = keys.iter().all(|k| k.starts_with("XB"));
    let old_toks: Vec<&str> = old.split_whitespace().collect();
    let spelled: HashMap<String, &str> = old_toks.iter().filter(|t| is_modifier_token(t)).map(|t| (t.to_ascii_lowercase(), *t)).collect();
    let spell = |s: &str| spelled.get(s).map(|x| x.to_string()).unwrap_or_else(|| s.to_string());
    let mut out: Vec<String> = Vec::new();
    if !guards_in.is_empty() {
        out.extend(guards_in);
    } else if !pad {
        let old_guards: Vec<String> = old_toks.iter().map(|t| t.to_ascii_lowercase()).filter(|t| t.starts_with("no_")).collect();
        if old_guards.iter().any(|g| g == "no_modifiers") {
            if held.is_empty() { out.push(spell("no_modifiers")); } else {
                for m in ["ctrl", "alt", "shift"] { if !held.iter().any(|h| h == m) { out.push(spell(&format!("no_{m}"))); } }
            }
        } else {
            for g in old_guards {
                let m = &g[3..];
                if held.iter().any(|h| h == m) { continue; }
                out.push(spell(&g));
            }
        }
    }
    out.extend(held.iter().map(|h| spell(h)));
    out.extend(keys);
    Ok(out.join(" "))
}

/// The line with a new value, keeping its indentation and the spacing around `=`.
pub(crate) fn with_value(raw: &str, value: &str) -> String {
    match raw.find('=') {
        Some(i) => {
            let after = &raw[i + 1..];
            let pad = &after[..after.len() - after.trim_start().len()];
            format!("{}={pad}{value}", &raw[..i])
        }
        None => raw.to_string(),
    }
}

// ── edits on one document ──

/// A key line as another manager left it (nrmm.rs): the section, "key" or "back", its place among the section's lines
/// of that field, its binding and whether the user turned it off there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeyChoice { pub section: String, pub field: &'static str, pub index: u32, pub value: String, pub off: bool }

/// Put another manager's key choices onto the author's file, marked as gachamod's own changes so they show in the key
/// list and "put the author's keys back" undoes them. True when anything changed.
pub(crate) fn carry_key_choices(doc: &mut Doc, choices: &[KeyChoice]) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
    let mut changed = false;
    for c in choices {
        let secs = sections(doc);
        let Some(sec) = find_section(&secs, &c.section).filter(|s| is_key_section(&s.lower)) else { continue };
        let Some(line) = key_lines(doc, sec).into_iter().find(|l| l.field == c.field && l.index == c.index) else { continue };
        if line.off { continue; }
        let mut at = line.at;
        if !c.value.trim().is_empty() && norm(&line_value(&line.raw)) != norm(&c.value) {
            doc.lines[at] = with_value(&line.raw, c.value.trim());
            doc.insert(at, format!("{KEY_WAS}{}", line.raw));
            at += 1;
            changed = true;
        }
        if c.off {
            doc.lines[at] = format!("{KEY_OFF}{}", doc.lines[at]);
            changed = true;
        }
    }
    changed
}

fn find_section<'a>(secs: &'a [Sec], name: &str) -> Option<&'a Sec> { secs.iter().find(|s| s.name.eq_ignore_ascii_case(name)) }

/// The section or key line the list named isn't in the file now.
fn not_found(ini: &str) -> Error {
    Error::Invalid(format!("{ini} changed since this list was read. Close the mod and open it again"))
}

/// Rebind one line. Returns the old and new readable keys.
fn rebind_doc(doc: &mut Doc, rel: &str, t: &KeyTarget, binding: &str) -> Result<(String, String)> {
    let secs = sections(doc);
    let sec = find_section(&secs, &t.section).filter(|s| is_key_section(&s.lower)).ok_or_else(|| not_found(rel))?;
    let line = key_lines(doc, sec).into_iter().find(|l| l.field == t.field && l.index == t.index).ok_or_else(|| not_found(rel))?;
    if line.off { return Err(Error::Invalid("Turn this toggle on first".into())); }
    let old_value = line_value(&line.raw);
    let new_value = compose(&old_value, binding)?;
    let labels = (ini::binding_label(&old_value), ini::binding_label(&new_value));
    if new_value == old_value { return Ok(labels); }
    put_value(doc, &line, &new_value);
    Ok(labels)
}

/// Write a key line's new value, keeping the author's line in the marker above it.
fn put_value(doc: &mut Doc, line: &LineAt, value: &str) {
    let new_line = with_value(&line.raw, value);
    match &line.was {
        // back to what the author had: drop the marker
        Some(orig) if line_value(orig) == value => { doc.lines[line.at] = orig.clone(); doc.remove(line.at - 1); }
        Some(_) => doc.lines[line.at] = new_line,
        None => { doc.lines[line.at] = new_line; doc.insert(line.at, format!("{KEY_WAS}{}", line.raw)); }
    }
}

/// Turn every key line of a section off or on.
fn set_off_doc(doc: &mut Doc, rel: &str, section: &str, off: bool) -> Result<()> {
    let secs = sections(doc);
    let sec = find_section(&secs, section).filter(|s| is_key_section(&s.lower)).ok_or_else(|| not_found(rel))?;
    for l in key_lines(doc, sec) {
        if l.off == off { continue; }
        doc.lines[l.at] = if off { format!("{KEY_OFF}{}", l.raw) } else { l.raw };
    }
    Ok(())
}

/// Put every key line back as the author wrote it, and on.
fn reset_doc(doc: &mut Doc) {
    let mut i = 0;
    while i < doc.lines.len() {
        if let Some(orig) = marker(&doc.lines[i], KEY_WAS).map(String::from) {
            if i + 1 < doc.lines.len() && (kv(&doc.lines[i + 1]).is_some() || marker(&doc.lines[i + 1], KEY_OFF).is_some()) {
                doc.lines[i + 1] = orig;
            }
            doc.remove(i);
            continue;
        }
        if let Some(raw) = marker(&doc.lines[i], KEY_OFF).map(String::from) { doc.lines[i] = raw; }
        i += 1;
    }
}

// ── gates on a key's condition ──
//
// The in-game menu (live.rs) and "only while on screen" both gate a key by wrapping its condition: `(old) && gate`,
// or `gate` alone when there was none. Either can come first, and each puts its marker comment above the line, so
// each takes out only its own gate and finds the line past the other's markers.

/// The condition with the gate `is_gate` matches taken out, wherever it sits among the stacked gates, and the gate's
/// text. None when it isn't there; `(None, _)` when nothing is left.
pub(crate) fn peel_gate(cond: &str, is_gate: &dyn Fn(&str) -> bool) -> Option<(Option<String>, String)> {
    let c = cond.trim();
    if is_gate(c) { return Some((None, c.to_string())); }
    if !c.starts_with('(') { return None; }
    let mut depth = 0i32;
    let close = c.char_indices().find(|&(_, ch)| {
        match ch { '(' => depth += 1, ')' => depth -= 1, _ => {} }
        depth == 0
    })?.0;
    let rest = c[close + 1..].trim_start().strip_prefix("&&")?.trim();
    let inner = c[1..close].trim();
    if is_gate(rest) { return Some((Some(inner.to_string()), rest.to_string())); }
    let (left, gate) = peel_gate(inner, is_gate)?;
    Some((Some(match left { Some(l) => format!("({l}) && {rest}"), None => rest.to_string() }), gate))
}

/// `$gachamod_onscreen == 1`, or the same through a namespace (`$\Ns\gachamod_onscreen == 1`).
pub(crate) fn is_on_screen_gate(clause: &str) -> bool {
    clause.strip_suffix(" == 1").is_some_and(|v| v.starts_with('$') && v.ends_with(FLAG) && !v.contains(char::is_whitespace))
}

/// Text in every marker "only while on screen" leaves.
pub(crate) const ON_SCREEN_TAG: &str = "(keys only while on screen)";

/// A key's condition line gated by "only while on screen" (`clause`, like `$gachamod_onscreen == 1`): the marker
/// that keeps the line as it was, and the new line. `raw` is the condition line (no line ending), None for none.
pub(crate) fn on_screen_condition(raw: Option<&str>, clause: &str) -> (String, String) {
    match raw {
        Some(raw) => (format!("{OS_WAS}{raw}"), with_value(raw, &format!("({}) && {clause}", line_value(raw)))),
        None => (OS_ADDED.to_string(), format!("condition = {clause}")),
    }
}

/// The author's part of a condition: every gate gachamod stacked on it taken out. None when nothing is left.
fn bare_condition(cond: &str) -> Option<String> {
    let any = |s: &str| is_on_screen_gate(s) || crate::live::is_gate(s);
    let mut c = cond.trim().to_string();
    loop {
        match peel_gate(&c, &any) {
            Some((None, _)) => return None,
            Some((Some(left), _)) => c = left,
            None => return Some(c).filter(|c| !c.is_empty()),
        }
    }
}

/// Take out everything "only while on screen" added, and put back what it changed.
fn strip_on_screen(doc: &mut Doc) {
    let mut i = 0;
    while i < doc.lines.len() {
        let line = doc.lines[i].clone();
        if is_marker(&line, OS_SECTION) {
            doc.remove(i);
            // our section header, then its lines up to the next section
            if i < doc.lines.len() && header_name(&doc.lines[i]).is_some() { doc.remove(i); }
            while i < doc.lines.len() && header_name(&doc.lines[i]).is_none() { doc.remove(i); }
            continue;
        }
        let was = marker(&line, OS_WAS).map(str::to_string);
        if was.is_none() && !is_marker(&line, OS_ADDED) { i += 1; continue; }
        doc.remove(i);
        // a key's condition can sit below the in-game menu's marker
        let cond = (i..doc.lines.len()).take_while(|&j| header_name(&doc.lines[j]).is_none())
            .find(|&j| !doc.lines[j].trim_start().starts_with(';'))
            .filter(|&j| kv(&doc.lines[j]).is_some_and(|(k, _)| k == "condition"));
        match (cond, was) {
            (Some(j), was) => {
                let now = line_value(&doc.lines[j]);
                // just as it was left: the author's line, byte for byte
                let left_as_is = was.as_deref().is_some_and(|w| now.strip_prefix(&format!("({}) && ", line_value(w))).is_some_and(is_on_screen_gate));
                match (left_as_is, was) {
                    (true, Some(w)) => doc.lines[j] = w,
                    _ => match peel_gate(&now, &is_on_screen_gate) {
                        Some((None, _)) => doc.remove(j),
                        Some((Some(left), _)) => doc.lines[j] = with_value(&doc.lines[j], &left),
                        None => {}
                    },
                }
            }
            (None, Some(orig)) => if i < doc.lines.len() { doc.lines[i] = orig; },
            (None, None) => if i < doc.lines.len() { doc.remove(i); },
        }
    }
}

/// What the on-screen fix will do in one mod: per ini that has ungated keys, the ini that owns the flag and the
/// name the keys use for it.
#[derive(Debug, Clone, PartialEq)]
struct Gate { keys_in: usize, owner: usize, flag_ref: String, sections: Vec<usize> }

fn plan(docs: &[IniDoc], a: &Analysis, draw: Option<&[DrawRef]>, signs: &Signs) -> Vec<Gate> {
    let secs: Vec<Vec<Sec>> = docs.iter().map(|d| sections(&d.doc)).collect();
    // draw sections per ini, picked by hand or found
    let draws: Vec<Vec<usize>> = docs.iter().enumerate().map(|(i, d)| match draw {
        Some(list) => list.iter().filter(|r| r.ini.eq_ignore_ascii_case(&d.rel))
            .filter_map(|r| secs[i].iter().position(|s| s.name.eq_ignore_ascii_case(&r.section) && is_override(&s.lower))).collect(),
        None => draw_sections(&d.doc, &secs[i], signs),
    }).collect();
    let mut out: Vec<Gate> = Vec::new();
    // files with one namespace share the flag, so only one of them declares it
    let home = scopes(docs, &secs).1;
    for &k in a.ungated.keys() {
        if let Some(j) = out.iter().map(|g| g.owner).find(|&j| home[j] == home[k]) {
            out.push(Gate { keys_in: k, owner: j, flag_ref: format!("${FLAG}"), sections: draws[j].clone() });
            continue;
        }
        if !draws[k].is_empty() {
            out.push(Gate { keys_in: k, owner: k, flag_ref: format!("${FLAG}"), sections: draws[k].clone() });
            continue;
        }
        // another ini of the mod draws it and has a name the keys can reach it by
        let other = (0..docs.len()).find(|&j| j != k && !draws[j].is_empty()
            && namespace_of(&docs[j].doc, &secs[j]).is_some_and(|n| !n.contains(char::is_whitespace)));
        if let Some(j) = other {
            let ns = namespace_of(&docs[j].doc, &secs[j]).unwrap_or_default();
            out.push(Gate { keys_in: k, owner: j, flag_ref: format!("$\\{ns}\\{FLAG}"), sections: draws[j].clone() });
        }
    }
    out
}

/// Add the flag to an ini that owns it: declared in [Constants], set in the draw sections, cleared in [Present].
fn add_flag(doc: &mut Doc, draw_heads: &[usize]) {
    // draw sections first (bottom up, so line numbers above stay right)
    let mut heads = draw_heads.to_vec();
    heads.sort_unstable();
    for &h in heads.iter().rev() {
        let at = if h + 1 < doc.lines.len() && kv(&doc.lines[h + 1]).is_some_and(|(k, _)| k == "hash") { h + 2 } else { h + 1 };
        doc.insert(at, format!("${FLAG} = 1"));
        doc.insert(at, OS_ADDED.into());
    }
    let secs = sections(doc);
    match secs.iter().find(|s| s.lower == "present") {
        Some(p) => {
            doc.insert(p.head + 1, format!("post ${FLAG} = 0"));
            doc.insert(p.head + 1, OS_ADDED.into());
        }
        None => {
            let end = doc.lines.len();
            for (n, l) in [OS_SECTION.to_string(), "[Present]".into(), format!("post ${FLAG} = 0")].into_iter().enumerate() { doc.insert(end + n, l); }
        }
    }
    let secs = sections(doc);
    match secs.iter().find(|s| s.lower == "constants") {
        Some(c) => {
            doc.insert(c.head + 1, format!("global ${FLAG} = 0"));
            doc.insert(c.head + 1, OS_ADDED.into());
        }
        None => {
            let at = secs.first().map(|s| s.head).unwrap_or(doc.lines.len());
            let block = [OS_SECTION.to_string(), "[Constants]".into(), format!("global ${FLAG} = 0"), String::new()];
            for (n, l) in block.into_iter().enumerate() { doc.insert(at + n, l); }
        }
    }
}

/// Add `<flag> == 1` to the condition of key sections (by header line), keeping the author's condition.
fn gate_keys(doc: &mut Doc, heads: &[usize], flag_ref: &str) {
    let mut heads = heads.to_vec();
    heads.sort_unstable();
    for &h in heads.iter().rev() {
        let secs = sections(doc);
        let Some(sec) = secs.iter().find(|s| s.head == h) else { continue };
        match condition_at(doc, sec) {
            Some(i) => {
                let (mark, line) = on_screen_condition(Some(&doc.lines[i]), &format!("{flag_ref} == 1"));
                doc.lines[i] = line;
                doc.insert(i, mark);
            }
            None => {
                doc.insert(h + 1, format!("condition = {flag_ref} == 1"));
                doc.insert(h + 1, OS_ADDED.into());
            }
        }
    }
}

/// Make the keys of a mod's inis work only while the character is drawn. Returns what couldn't be done.
fn on_screen_docs(docs: &mut [IniDoc], draw: Option<&[DrawRef]>, signs: &Signs) -> Vec<String> {
    let a = analyse(docs);
    if a.ungated.is_empty() { return Vec::new(); }
    let gates = plan(docs, &a, draw, signs);
    let missing: Vec<String> = a.ungated.keys().filter(|k| !gates.iter().any(|g| g.keys_in == **k)).map(|&k| docs[k].rel.clone()).collect();
    // keys first: that only adds lines inside key sections, so the draw sections keep their place in the list
    let mut owners: Vec<(usize, Vec<usize>)> = Vec::new();
    for g in &gates {
        let heads = a.ungated.get(&g.keys_in).cloned().unwrap_or_default();
        gate_keys(&mut docs[g.keys_in].doc, &heads, &g.flag_ref);
        if !owners.iter().any(|(o, _)| *o == g.owner) { owners.push((g.owner, g.sections.clone())); }
    }
    for (o, secs_idx) in owners {
        let now = sections(&docs[o].doc);
        let heads: Vec<usize> = secs_idx.iter().filter_map(|&i| now.get(i).map(|s| s.head)).collect();
        add_flag(&mut docs[o].doc, &heads);
    }
    missing
}

// ── writing ──

/// Reading `raw` as a `Doc` and writing it back gives the same bytes. Text that doesn't (broken UTF-16, bad bytes
/// after a BOM) is left alone, since writing it would change lines nobody asked to change.
pub(crate) fn exact(raw: &[u8]) -> bool { Doc::from_bytes(raw).to_bytes() == raw }

/// Write every file or none. Each is (path, bytes now, new bytes). When one can't be written (the game has it
/// open), the ones already written get their old bytes back, so a mod is never left half changed.
pub(crate) fn write_all(files: &[(&Path, &[u8], &[u8])]) -> Result<()> {
    for (n, (path, _, new)) in files.iter().enumerate() {
        if let Err(e) = crate::xxmi::write_atomic(path, new) {
            for (done, old, _) in &files[..n] { let _ = crate::xxmi::write_atomic(done, old); }
            return Err(e);
        }
    }
    Ok(())
}

/// After `write_all` failed: drop the backup's copies of files that are as they were, and the backup itself when
/// all are, so Undo isn't offered for a change that didn't happen. A copy of a file that couldn't be put back stays.
pub(crate) fn settle(db: &Db, mut b: Backup, mod_dir: &Path) {
    b.created.retain(|rel| backups::inside(mod_dir, rel).is_ok_and(|p| p.exists()));
    let differ = backups::differing(&backups::folder(db, &b.id), mod_dir, &b.files);
    let _ = backups::keep_only(db, b, &differ, &[]);
}

fn check_exact(docs: &[IniDoc]) -> Result<()> {
    if let Some(d) = docs.iter().find(|d| d.changed() && !d.exact()) {
        return Err(Error::Invalid(format!("gachamod can't change {} without changing other text in it, so it left it alone. Change the key in the file itself", d.rel)));
    }
    Ok(())
}

/// Keep the author's copy of each changed ini (once), back them up, then write them. None when nothing changed.
fn commit(db: &Db, game: &str, m: &ModEntry, docs: &[IniDoc], label: &str) -> Result<Option<Backup>> {
    check_exact(docs)?;
    let changed: Vec<&IniDoc> = docs.iter().filter(|d| d.changed()).collect();
    if changed.is_empty() { return Ok(None); }
    let made: Vec<(Vec<u8>, Vec<u8>)> = changed.iter().map(|d| (d.clean(), d.doc.to_bytes())).collect();
    let writes: Vec<originals::Write> = changed.iter().zip(&made)
        .map(|(d, (clean, after))| originals::Write { rel: &d.rel, before: &d.raw, clean, after }).collect();
    originals::keep(db, game, &m.id, &writes)?;
    let files: Vec<String> = changed.iter().map(|d| d.rel.clone()).collect();
    let b = backups::take(db, game, &m.id, Path::new(&m.path), &files, label)?;
    let writes: Vec<(&Path, &[u8], &[u8])> = changed.iter().zip(&made).map(|(d, (_, after))| (d.abs.as_path(), d.raw.as_slice(), after.as_slice())).collect();
    if let Err(e) = write_all(&writes) {
        settle(db, b, Path::new(&m.path));
        return Err(e);
    }
    crate::devtools::mark_changed(game);
    Ok(Some(b))
}

fn mod_of(db: &Db, game: &str, id: &str) -> Result<ModEntry> {
    let m = crate::library::get(db, game, id)?;
    if !Path::new(&m.path).is_dir() {
        return Err(Error::Invalid(format!("{}'s folder isn't there any more. Rescan to update the list", m.name)));
    }
    Ok(m)
}

fn running_note(game: &str) -> Option<String> {
    (crate::launch::running(game) && !crate::launch::loaded::runs_bare(game)).then(|| format!("Press {} in game to load the change", crate::devtools::key_name(game)))
}

/// An ini this edit leaves with none of gachamod's markers gets the author's kept copy, byte for byte, instead of
/// what taking the markers out made (they should be the same; the copy is the one to trust).
fn to_original(db: &Db, game: &str, mod_id: &str, docs: &mut [IniDoc]) {
    for d in docs.iter_mut().filter(|d| d.changed() && !has_marks(&d.doc)) {
        if let Some(o) = originals::original(db, game, mod_id, &d.rel, &d.raw) { d.take(o); }
    }
}

fn finish(db: &Db, game: &str, m: &ModEntry, docs: &mut [IniDoc], label: &str, note: Option<String>) -> Result<KeyEdit> {
    to_original(db, game, &m.id, docs);
    let backup = commit(db, game, m, docs, label)?;
    // the key list the game draws shows these keys
    if backup.is_some() { crate::keylist::keys_changed(db, game); }
    let note = note.or_else(|| backup.as_ref().and_then(|_| running_note(game)));
    Ok(KeyEdit { keys: keys_in(&m.id, Path::new(&m.path)), backup, note })
}

fn doc_for<'a>(docs: &'a mut [IniDoc], ini: &str) -> Result<&'a mut IniDoc> {
    let want = ini.replace('\\', "/");
    docs.iter_mut().find(|d| d.rel.eq_ignore_ascii_case(&want)).ok_or_else(|| Error::Invalid(format!("{ini} isn't in the mod any more. Open it again")))
}

// ── the commands ──

pub fn list(db: &Db, game: &str, id: &str) -> Result<ModKeys> {
    let m = mod_of(db, game, id)?;
    Ok(keys_in(&m.id, Path::new(&m.path)))
}

pub fn rebind(db: &Db, game: &str, id: &str, target: &KeyTarget, binding: &str) -> Result<KeyEdit> {
    let m = mod_of(db, game, id)?;
    let before = keys_in(&m.id, Path::new(&m.path));
    let mut docs = load(Path::new(&m.path));
    let d = doc_for(&mut docs, &target.ini)?;
    let (old, new) = rebind_doc(&mut d.doc, &d.rel, target, binding)?;
    let note = if old == new { None } else { clash_note(db, game, &before, target, binding, &new) }
        .map(|c| match running_note(game) { Some(r) => format!("{c}. {r}"), None => c });
    finish(db, game, &m, &mut docs, &format!("Changed {old} to {new} in {}", m.name), note)
}

/// Give lines of a mod the keys found for them, with one backup.
pub fn rebind_many(db: &Db, game: &str, id: &str, moves: &[KeyMove]) -> Result<KeyEdit> {
    let m = mod_of(db, game, id)?;
    let mut docs = load(Path::new(&m.path));
    let mut said: Vec<(String, String)> = Vec::new();
    for k in moves {
        let d = doc_for(&mut docs, &k.target.ini)?;
        let r = rebind_doc(&mut d.doc, &d.rel, &k.target, &k.binding)?;
        if !said.contains(&r) { said.push(r); }
    }
    let label = match &said[..] { [(old, new)] => format!("Changed {old} to {new} in {}", m.name), _ => format!("Changed {} keys in {}", said.len(), m.name) };
    finish(db, game, &m, &mut docs, &label, None)
}

/// What else the new key does, a sentence each: the mod's other toggles on it and gachamod's own keys ("Ctrl+Alt+J
/// also changes Jacket"). The change still goes through; this is said with it.
fn clash_note(db: &Db, game: &str, before: &ModKeys, t: &KeyTarget, binding: &str, label: &str) -> Option<String> {
    let ini = t.ini.replace('\\', "/");
    let is_target = |e: &KeyEntry| e.ini.eq_ignore_ascii_case(&ini) && e.section.eq_ignore_ascii_case(&t.section);
    let line = before.keys.iter().find(|e| is_target(e))?.lines.iter().find(|l| l.field == t.field && l.index == t.index)?;
    let want = combo(&compose(&line.value, binding).ok()?)?;
    let hits = |value: &str| combo(value).is_some_and(|c| overlap(&c, &want));
    let mut what: Vec<String> = Vec::new();
    for e in before.keys.iter().filter(|e| !e.off) {
        if is_target(e) || !e.lines.iter().any(|l| !l.off && hits(&l.value)) { continue; }
        let s = format!("changes {}", e.name);
        if !what.contains(&s) { what.push(s); }
    }
    let own = |key: &str| hits(&crate::hotkeys::migoto_form(key));
    if crate::live::has_groups(db, game) && own(&crate::live::menu_settings(db, game).key) { what.push("opens gachamod's menu".into()); }
    let list = crate::keylist::settings(db, game);
    if list.on && own(&list.key) { what.push("shows the key list".into()); }
    if own(&crate::devtools::key_name(game)) { what.push("reloads mods in game".into()); }
    if what.is_empty() { return None; }
    Some(what.iter().map(|w| format!("{label} also {w}")).collect::<Vec<_>>().join(". "))
}

// ── number pad keys ──

fn numpad_code(token: &str) -> Option<u32> { vk_code(token).filter(|c| matches!(c, 0x60..=0x6B | 0x6D..=0x6F)) }

/// A line that fires from the number pad: which pad key, and the modifiers held with it.
struct PadLine { doc: usize, line: LineAt, code: u32, held: Vec<&'static str>, to: Option<String> }

fn pad_lines(docs: &[IniDoc]) -> Vec<(String, PadLine)> {
    let mut out = Vec::new();
    for (di, d) in docs.iter().enumerate() {
        for s in sections(&d.doc).iter().filter(|s| is_key_section(&s.lower)) {
            for line in key_lines(&d.doc, s) {
                let value = line_value(&line.raw);
                if line.off || is_pad_binding(&value) || !readable(&value) { continue; }
                let Some(code) = value.split_whitespace().find_map(numpad_code) else { continue };
                let held = MODS.iter().copied().filter(|m| value.split_whitespace().any(|t| t.eq_ignore_ascii_case(m))).collect();
                out.push((s.name.clone(), PadLine { doc: di, line, code, held, to: None }));
            }
        }
    }
    out
}

/// `old` moved to `key`, with `add` (none when empty) held on top of the author's modifiers. Ctrl and Alt are ruled
/// out where they aren't held, so Ctrl+F8 and Shift+F8 never both fire on one press; a plain key rules out Shift too.
fn moved_value(old: &str, held: &[&str], add: &str, key: &str) -> Option<String> {
    let mut hold: Vec<&str> = held.to_vec();
    if !add.is_empty() && !hold.contains(&add) { hold.push(add); }
    let old: Vec<String> = old.split_whitespace().map(str::to_ascii_lowercase).collect();
    let any = old.iter().any(|t| t == "no_modifiers");
    let mut words: Vec<String> = ["ctrl", "alt", "shift"].into_iter()
        .filter(|m| !hold.contains(m) && (*m != "shift" || add.is_empty() || any || old.iter().any(|t| t == "no_shift")))
        .map(|m| format!("no_{m}")).collect();
    words.extend(hold.iter().map(|m| m.to_string()));
    words.push(key.to_string());
    compose("", &words.join(" ")).ok()
}

/// Keys a new binding stays off: the mod's other keys, the keys of the other mods that are on, gachamod's own and
/// the reload key.
fn taken_keys(db: &Db, game: &str, m: &ModEntry, docs: &[IniDoc], moving: &[(String, PadLine)]) -> Result<Vec<Combo>> {
    let mut taken = Vec::new();
    for (di, d) in docs.iter().enumerate() {
        for s in sections(&d.doc).iter().filter(|s| is_key_section(&s.lower)) {
            for l in key_lines(&d.doc, s) {
                if !moving.iter().any(|(_, p)| p.doc == di && p.line.at == l.at) { taken.extend(combo(&line_value(&l.raw))); }
            }
        }
    }
    let others = crate::library::list(db, game)?;
    for o in others.iter().filter(|o| o.id != m.id && o.loaded() && o.has_keys && Path::new(&o.path).is_dir()) {
        let k = keys_in(&o.id, Path::new(&o.path));
        taken.extend(k.keys.iter().flat_map(|e| &e.lines).filter(|l| !l.off).filter_map(|l| combo(&l.value)));
    }
    taken.extend(own_keys(db, game));
    Ok(taken)
}

/// gachamod's own keys and the reload key.
fn own_keys(db: &Db, game: &str) -> Vec<Combo> {
    let menu = crate::live::menu_settings(db, game);
    let mut out: Vec<Combo> = menu.binds.values().flatten().filter_map(|b| combo(b)).collect();
    let mut ours = crate::hotkeys::combos(db).unwrap_or_default();
    ours.extend([menu.key, crate::keylist::settings(db, game).key, crate::devtools::reload_key(db, game).name]);
    out.extend(ours.iter().filter_map(|k| combo(&crate::hotkeys::migoto_form(k))));
    out
}

/// The keys handed out, as what is held and the key: F8, F9, F11 and F7 with Ctrl, then Shift, then Alt, then F8, F9 and F11
/// alone. Never a digit: the games read it with Alt or Ctrl held too (party members, skills), so one press would do both.
/// F1 to F5 are left to the games, F6, F10 and F12 to the loaders, and Alt+F9 records in NVIDIA's app.
fn spare_keys() -> Vec<(&'static str, &'static str)> {
    ["ctrl", "shift", "alt"].into_iter()
        .flat_map(|m| ["VK_F8", "VK_F9", "VK_F11", "VK_F7"].map(|f| (m, f)))
        .filter(|k| *k != ("alt", "VK_F9"))
        .chain(["VK_F8", "VK_F9", "VK_F11"].map(|f| ("", f))).collect()
}

/// Give each number pad line a free key, handed out in the pad's order. Lines on the same key get the same new one.
fn propose(lines: &mut [(String, PadLine)], mut taken: Vec<Combo>) {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|&i| (lines[i].1.code, lines[i].1.held.len()));
    let same = |a: &PadLine, b: &PadLine| a.code == b.code && combo(&line_value(&a.line.raw)) == combo(&line_value(&b.line.raw));
    let mut heads: Vec<usize> = Vec::new();
    for &i in &order { if !heads.iter().any(|&h| same(&lines[h].1, &lines[i].1)) { heads.push(i); } }
    let keys = spare_keys();
    let mut next = 0;
    for &h in &heads {
        let p = &lines[h].1;
        let found = (next..keys.len()).find_map(|n| {
            let (add, key) = keys[n];
            // a plain key only for a line with nothing held: Alt held by the author would make it Alt+F9
            if add.is_empty() && !p.held.is_empty() { return None; }
            let value = moved_value(&line_value(&p.line.raw), &p.held, add, key)?;
            let c = combo(&value)?;
            (!taken.iter().any(|t| overlap(t, &c))).then_some((n, value, c))
        });
        if let Some((n, value, c)) = found {
            next = n + 1;
            lines[h].1.to = Some(value);
            taken.push(c);
        }
    }
    for &i in &order {
        let to = heads.iter().find(|&&h| same(&lines[h].1, &lines[i].1)).and_then(|&h| lines[h].1.to.clone());
        lines[i].1.to = to;
    }
}

fn numpad_plan(db: &Db, game: &str, m: &ModEntry, docs: &[IniDoc]) -> Result<Vec<(String, PadLine)>> {
    let mut lines = pad_lines(docs);
    if !lines.is_empty() {
        let taken = taken_keys(db, game, m, docs, &lines)?;
        propose(&mut lines, taken);
    }
    Ok(lines)
}

/// The mod's key lines on the number pad and where each can move.
pub fn numpad(db: &Db, game: &str, id: &str) -> Result<Vec<NumpadMove>> {
    let m = mod_of(db, game, id)?;
    let docs = load(Path::new(&m.path));
    Ok(numpad_plan(db, game, &m, &docs)?.into_iter().map(|(section, p)| NumpadMove {
        ini: docs[p.doc].rel.clone(), section, field: p.line.field.into(), index: p.line.index,
        label: ini::binding_label(&line_value(&p.line.raw)), to: p.to.as_deref().map(ini::binding_label),
    }).collect())
}

/// Move every number pad line that has a free key, with one backup. A line with none stays.
pub fn numpad_move(db: &Db, game: &str, id: &str) -> Result<KeyEdit> {
    let m = mod_of(db, game, id)?;
    let mut docs = load(Path::new(&m.path));
    let mut lines = numpad_plan(db, game, &m, &docs)?;
    // from the bottom up: a new marker line shifts the lines under it
    lines.sort_by_key(|(_, p)| std::cmp::Reverse((p.doc, p.line.at)));
    for (_, p) in &lines {
        if let Some(value) = &p.to { put_value(&mut docs[p.doc].doc, &p.line, value); }
    }
    finish(db, game, &m, &mut docs, &format!("Moved the number pad keys of {}", m.name), None)
}

pub fn set_off(db: &Db, game: &str, id: &str, ini: &str, section: &str, off: bool) -> Result<KeyEdit> {
    let m = mod_of(db, game, id)?;
    let mut docs = load(Path::new(&m.path));
    let d = doc_for(&mut docs, ini)?;
    set_off_doc(&mut d.doc, &d.rel, section, off)?;
    let what = ini::section_label(section);
    let label = if off { format!("Turned off the {what} toggle of {}", m.name) } else { format!("Turned on the {what} toggle of {}", m.name) };
    finish(db, game, &m, &mut docs, &label, None)
}

/// Take every change gachamod made out of a mod: keys, keys turned off and the on-screen check. Each ini gets the
/// author's kept copy when it is still as gachamod left it; otherwise (the mod was updated or edited by hand since)
/// gachamod's marked changes are taken out and the rest stays.
pub fn put_back(db: &Db, game: &str, id: &str) -> Result<KeyEdit> {
    let m = mod_of(db, game, id)?;
    let mut docs = load(Path::new(&m.path));
    for d in docs.iter_mut() {
        if originals::author(db, game, &m.id, &d.rel, &d.raw).is_some_and(|o| d.take(o)) { continue; }
        reset_doc(&mut d.doc);
        strip_on_screen(&mut d.doc);
    }
    finish(db, game, &m, &mut docs, &format!("Put back the original files of {}", m.name), None)
}

/// Turn "only while on screen" on or off for one mod. `draw` names the sections that draw the character when the
/// automatic search can't tell (from the AI helper).
pub fn on_screen(db: &Db, game: &str, id: &str, on: bool, draw: Option<&[DrawRef]>) -> Result<KeyEdit> {
    let m = mod_of(db, game, id)?;
    let mut docs = load(Path::new(&m.path));
    let mut note = None;
    if on {
        let a = analyse(&docs);
        if a.keys.is_empty() { return Err(Error::Invalid(format!("{} has no toggles", m.name))); }
        if a.own && a.ungated.is_empty() {
            return Ok(KeyEdit { keys: read_keys(&m.id, &docs), backup: None, note: Some("This mod already does this itself".into()) });
        }
        if let Some(list) = draw {
            for r in list {
                let d = doc_for(&mut docs, &r.ini)?;
                let secs = sections(&d.doc);
                if !secs.iter().any(|s| s.name.eq_ignore_ascii_case(&r.section) && is_override(&s.lower)) {
                    return Err(Error::Invalid(format!("[{}] isn't a TextureOverride section in {}", r.section, r.ini)));
                }
            }
        }
        let missing = on_screen_docs(&mut docs, draw, &Signs::of(game));
        if !missing.is_empty() && !docs.iter().any(|d| d.changed()) {
            return Err(Error::Invalid(format!("gachamod couldn't tell which part of {} draws the character", m.name)));
        }
        if !missing.is_empty() { note = Some(format!("Toggles in {} still work any time: nothing in it draws the character", missing.join(", "))); }
    } else {
        for d in docs.iter_mut() { strip_on_screen(&mut d.doc); }
    }
    let label = if on { format!("Toggles of {} work only while on screen", m.name) } else { format!("Toggles of {} work any time again", m.name) };
    finish(db, game, &m, &mut docs, &label, note)
}

/// "Only while on screen" for every mod of a game (on or off). Each mod gets its own backup.
pub fn on_screen_all(shared: &crate::db::Shared, game: &str, on: bool) -> Result<OnScreenAll> {
    let lock = || shared.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()));
    let mods = { crate::library::list(&*lock()?, game)? };
    let mut out = OnScreenAll::default();
    let signs = Signs::of(game);
    for m in crate::progress::each(mods) {
        let dir = PathBuf::from(&m.path);
        if !dir.is_dir() { continue; }
        let mut docs = load(&dir);
        if on {
            let a = analyse(&docs);
            if a.keys.is_empty() || a.own || !a.draws || (a.ungated.is_empty()) { out.already += 1; continue; }
            let missing = on_screen_docs(&mut docs, None, &signs);
            if !missing.is_empty() && !docs.iter().any(|d| d.changed()) {
                out.skipped.push(ModSkip { mod_id: m.id.clone(), name: m.name.clone(), reason: "gachamod couldn't tell which part draws the character".into() });
                continue;
            }
        } else {
            for d in docs.iter_mut() { strip_on_screen(&mut d.doc); }
            if !docs.iter().any(|d| d.changed()) { out.already += 1; continue; }
        }
        let label = if on { format!("Toggles of {} work only while on screen", m.name) } else { format!("Toggles of {} work any time again", m.name) };
        let r = {
            let d = lock()?;
            if !on { to_original(&d, game, &m.id, &mut docs); }
            commit(&d, game, &m, &docs, &label)
        };
        match r {
            Ok(Some(backup)) => out.changed.push(ModBackup { mod_id: m.id.clone(), name: m.name.clone(), backup }),
            Ok(None) => out.already += 1,
            Err(e) => out.skipped.push(ModSkip { mod_id: m.id.clone(), name: m.name.clone(), reason: e.to_string() }),
        }
    }
    Ok(out)
}

/// Mods of a game (on and off) that have gachamod's on-screen check, by name.
pub fn on_screen_mods(db: &Db, game: &str) -> Result<Vec<OnScreenMod>> {
    let mods = match crate::library::list(db, game) { Ok(l) => l, Err(Error::Todo(_)) => Vec::new(), Err(e) => return Err(e) };
    let mut out = Vec::new();
    for m in crate::progress::each(mods.iter().filter(|m| m.has_keys).collect::<Vec<_>>()) {
        let dir = Path::new(&m.path);
        if !dir.is_dir() { continue; }
        let docs = load(dir);
        if !docs.iter().any(|d| d.doc.lines.iter().any(|l| l.contains(FLAG))) { continue; }
        let k = read_keys(&m.id, &docs);
        if k.on_screen != "on" && k.on_screen != "partial" { continue; }
        out.push(OnScreenMod { mod_id: m.id.clone(), name: m.name.clone(), character: m.character.clone(), enabled: m.enabled, partial: k.on_screen == "partial" });
    }
    out.sort_by_key(|o| o.name.to_lowercase());
    Ok(out)
}

/// New installs get "only while on screen" when the user turned that on (setting "keys.onScreenOnInstall" = "1").
/// Called by install.rs after mods are placed; never fails the install.
pub fn after_install(shared: &crate::db::Shared, game: &str, installed: &[ModEntry], notes: &mut Vec<String>) {
    let Ok(d) = shared.lock() else { return };
    if d.setting("keys.onScreenOnInstall").ok().flatten().as_deref() != Some("1") { return; }
    let mut done: Vec<String> = Vec::new();
    let signs = Signs::of(game);
    for m in installed {
        let dir = Path::new(&m.path);
        if !dir.is_dir() { continue; }
        let mut docs = load(dir);
        let a = analyse(&docs);
        if a.keys.is_empty() || a.own || a.ungated.is_empty() { continue; }
        on_screen_docs(&mut docs, None, &signs);
        if let Ok(Some(_)) = commit(&d, game, m, &docs, &format!("Toggles of {} work only while on screen", m.name)) { done.push(m.name.clone()); }
    }
    match done.as_slice() {
        [] => {}
        [_] if installed.len() == 1 => notes.push("The mod's toggles work only while the character is on screen".into()),
        [one] => notes.push(format!("Toggles of {one} work only while the character is on screen")),
        _ => notes.push(format!("Toggles of {} work only while their characters are on screen", crate::ini::oxford(&done, 8))),
    }
}

// ── shared key settings (.gmod link lists) ──

/// One key edit to make again on a fresh copy of a mod, for a shared link list that carries no mod files.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum KeyChange {
    /// A line gachamod changed: its value now and the author's value.
    Set { ini: String, section: String, field: String, index: u32, value: String, original: String },
    /// A key section turned off.
    Off { ini: String, section: String },
}

/// The key edits in a mod folder, and whether gachamod made its keys work only while on screen.
pub fn shared_changes(dir: &Path) -> (Vec<KeyChange>, bool) {
    let docs = load(dir);
    let a = analyse(&docs);
    let mut out = Vec::new();
    for k in &a.keys {
        if k.off {
            out.push(KeyChange::Off { ini: k.ini.clone(), section: k.section.clone() });
            continue;
        }
        for l in k.lines.iter().filter(|l| !l.off) {
            if let Some(orig) = &l.original {
                out.push(KeyChange::Set { ini: k.ini.clone(), section: k.section.clone(), field: l.field.clone(), index: l.index, value: l.value.clone(), original: orig.clone() });
            }
        }
    }
    (out, a.ours)
}

/// Set one key line to an exact value, leaving the usual marker. False when the line isn't there or is off.
fn set_doc(doc: &mut Doc, section: &str, field: &str, index: u32, value: &str) -> bool {
    let secs = sections(doc);
    let Some(sec) = find_section(&secs, section).filter(|s| is_key_section(&s.lower)) else { return false };
    let Some(line) = key_lines(doc, sec).into_iter().find(|l| l.field == field && l.index == index && !l.off) else { return false };
    let value = value.trim();
    // a line break in a key value (from a shared .gmod) would start new ini lines
    if value.chars().any(char::is_control) { return false; }
    if value.is_empty() || line_value(&line.raw) == value { return true; }
    put_value(doc, &line, value);
    true
}

/// Make shared key edits on a mod, or the player's own on a new copy of it: rebinds, keys turned off and "only while on
/// screen". Edits that don't fit this copy of the mod (a section that isn't there any more) are left out, and the note
/// says how many. `label`: what the change is called among the mod's.
pub fn apply_shared(db: &Db, game: &str, id: &str, changes: &[KeyChange], on_screen: bool, label: &str) -> Result<(Option<Backup>, Option<String>)> {
    if changes.is_empty() && !on_screen { return Ok((None, None)); }
    let m = mod_of(db, game, id)?;
    let mut docs = load(Path::new(&m.path));
    let missed = apply_shared_docs(&mut docs, changes, on_screen, &Signs::of(game));
    let backup = commit(db, game, &m, &docs, label)?;
    Ok((backup, (missed > 0).then(|| format!("{missed} of {}'s key changes didn't fit this version of it", m.name))))
}

/// The edits of `apply_shared` on loaded files. Returns how many didn't fit.
fn apply_shared_docs(docs: &mut [IniDoc], changes: &[KeyChange], on_screen: bool, signs: &Signs) -> u32 {
    let mut missed = 0;
    for c in changes {
        let (KeyChange::Set { ini, .. } | KeyChange::Off { ini, .. }) = c;
        let Ok(d) = doc_for(docs, ini) else { missed += 1; continue };
        let ok = match c {
            KeyChange::Set { section, field, index, value, .. } => set_doc(&mut d.doc, section, field, *index, value),
            KeyChange::Off { section, .. } => { let rel = d.rel.clone(); set_off_doc(&mut d.doc, &rel, section, true).is_ok() }
        };
        if !ok { missed += 1; }
    }
    if on_screen {
        let a = analyse(docs);
        if !a.keys.is_empty() && !a.own && !a.ungated.is_empty() { on_screen_docs(docs, None, signs); }
    }
    missed
}

// ── clashes ──

#[derive(Debug, Clone, PartialEq)]
struct Combo { held: u8, guards: u8, keys: Vec<String> }

const MODS: [&str; 4] = ["ctrl", "alt", "shift", "windows"];

/// What has to be held and not held for a binding to fire, and its keys (normalised so "VK_UP" == "up" == "0x26").
fn combo(value: &str) -> Option<Combo> {
    let (mut held, mut guards, mut keys) = (0u8, 0u8, Vec::new());
    for t in value.split_whitespace() {
        let l = t.to_ascii_lowercase();
        if let Some(i) = MODS.iter().position(|m| *m == l) { held |= 1 << i; continue; }
        if l == "no_modifiers" { guards |= 0b1111; continue; }
        if let Some(m) = l.strip_prefix("no_") {
            if let Some(i) = MODS.iter().position(|x| *x == m) { guards |= 1 << i; }
            continue;
        }
        let k = match pad_token(t) { Some((_, b)) => format!("pad:{b}"), None => vk_code(t).map(|c| format!("vk:{c:02x}")).unwrap_or_else(|| l.clone()) };
        if !keys.contains(&k) { keys.push(k); }
    }
    keys.sort();
    (!keys.is_empty()).then_some(Combo { held, guards, keys })
}

/// Can one press fire both? Same keys, and neither needs held what the other forbids.
fn overlap(a: &Combo, b: &Combo) -> bool { a.keys == b.keys && a.held & b.guards == 0 && b.held & a.guards == 0 }

struct ClashLine { key: ClashKey, combo: Combo }

/// Keys bound by two or more enabled mods that can fire together: at least one of them works off screen, or both
/// are for the same character (so both can be on screen at once).
pub fn clashes(db: &Db, game: &str) -> Result<Vec<KeyClash>> {
    let mods = match crate::library::list(db, game) { Ok(l) => l, Err(Error::Todo(_)) => Vec::new(), Err(e) => return Err(e) };
    let lines = clash_lines(&mods);
    let mut found = find_clashes(&mods, &lines);
    if found.iter().any(|c| c.keys.iter().any(|k| k.moves)) { give_keys(db, game, &mods, &lines, &mut found); }
    Ok(found)
}

/// Find a free key for every line that has to move. A line on a controller, or with no key left, gets none.
fn give_keys(db: &Db, game: &str, mods: &[ModEntry], lines: &[ClashLine], found: &mut [KeyClash]) {
    let mut taken: Vec<Combo> = lines.iter().map(|l| l.combo.clone()).collect();
    for m in mods.iter().filter(|m| !m.enabled && m.loaded() && m.has_keys && Path::new(&m.path).is_dir()) {
        taken.extend(keys_in(&m.id, Path::new(&m.path)).keys.iter().flat_map(|e| &e.lines).filter(|l| !l.off).filter_map(|l| combo(&l.value)));
    }
    taken.extend(own_keys(db, game));
    let spare = spare_keys();
    // the same key in several files of a mod stays one key
    let mut given: Vec<(String, Combo, String)> = Vec::new();
    for k in found.iter_mut().flat_map(|c| &mut c.keys).filter(|k| k.moves && !is_pad_binding(&k.value)) {
        let Some(was) = combo(&k.value) else { continue };
        let to = given.iter().find(|(id, c, _)| *id == k.mod_id && *c == was).map(|g| g.2.clone()).or_else(|| {
            let held: Vec<&str> = MODS.iter().copied().filter(|m| k.value.split_whitespace().any(|t| t.eq_ignore_ascii_case(m))).collect();
            let (value, c) = spare.iter().filter(|(add, _)| !add.is_empty() || held.is_empty()).find_map(|(add, key)| {
                let value = moved_value(&k.value, &held, add, key)?;
                let c = combo(&value)?;
                (!taken.iter().any(|t| overlap(t, &c))).then_some((value, c))
            })?;
            taken.push(c);
            given.push((k.mod_id.clone(), was, value.clone()));
            Some(value)
        });
        k.to_label = to.as_deref().map(ini::binding_label);
        k.to = to;
    }
}

/// Mods that are on and react to `key` (written like a hotkey, "F7" or "Ctrl+Alt+M"), by name: they fire too when the
/// key opens gachamod's menu while playing.
pub fn mods_on_key(db: &Db, game: &str, key: &str) -> Vec<String> {
    let Some(want) = combo(&crate::hotkeys::migoto_form(key)) else { return Vec::new() };
    let mods = crate::library::list(db, game).unwrap_or_default();
    on_key(&mods, &want)
}

fn on_key(mods: &[ModEntry], want: &Combo) -> Vec<String> {
    let mut out = Vec::new();
    for m in mods.iter().filter(|m| m.enabled && m.has_keys) {
        let dir = Path::new(&m.path);
        if !dir.is_dir() { continue; }
        let k = keys_in(&m.id, dir);
        let hit = k.keys.iter().filter(|e| !e.off)
            .any(|e| e.lines.iter().filter(|l| !l.off).any(|l| combo(&l.value).is_some_and(|c| overlap(&c, want))));
        if hit { out.push(m.name.clone()); }
    }
    out
}

/// Every key line of the mods that are on.
fn clash_lines(mods: &[ModEntry]) -> Vec<ClashLine> {
    let mut lines: Vec<ClashLine> = Vec::new();
    let on: Vec<&ModEntry> = mods.iter().filter(|m| m.enabled && m.has_keys).collect();
    for m in crate::progress::each(on) {
        let dir = Path::new(&m.path);
        if !dir.is_dir() { continue; }
        let k = keys_in(&m.id, dir);
        let takes = k.on_screen == "off" || k.left;
        for e in k.keys.iter().filter(|e| !e.off) {
            for l in e.lines.iter().filter(|l| !l.off) {
                let Some(c) = combo(&l.value) else { continue };
                lines.push(ClashLine { combo: c, key: ClashKey {
                    mod_id: m.id.clone(), name: m.name.clone(), character: m.character.clone(), ini: e.ini.clone(),
                    section: e.section.clone(), field: l.field.clone(), index: l.index, value: l.value.clone(), label: l.label.clone(),
                    what: e.name.clone(), on_screen: e.on_screen, fixable: takes && k.can_wait.contains(&e.ini), ..Default::default()
                }});
            }
        }
    }
    lines
}

/// Every two lines that clash are sorted by what ends it, and each clash has one way out: the check, or another key.
fn find_clashes(mods: &[ModEntry], lines: &[ClashLine]) -> Vec<KeyClash> {
    let of = |id: &str| mods.iter().find(|m| m.id == id);
    // two looks of a character are never on screen at once, like two characters
    let apart: std::cell::RefCell<HashMap<(String, String), bool>> = Default::default();
    let apart = |a: &ClashKey, b: &ClashKey| *apart.borrow_mut().entry((a.mod_id.clone(), b.mod_id.clone())).or_insert_with(|| of(&a.mod_id).zip(of(&b.mod_id)).is_some_and(|(x, y)| crate::library::never_together(x, y)));
    let meshes: std::cell::RefCell<HashMap<String, HashSet<String>>> = Default::default();
    let mesh = |id: &str| meshes.borrow_mut().entry(id.to_string()).or_insert_with(|| of(id).map(|m| ini::quick_facts(Path::new(&m.path)).draws.into_iter().map(|d| d.0).collect()).unwrap_or_default()).clone();
    let same_char = |a: &ClashKey, b: &ClashKey| match (&a.character, &b.character) {
        (Some(x), Some(y)) => crate::aliases::norm(x) == crate::aliases::norm(y) && !apart(a, b),
        // nobody knows who one of them is for: drawing the same mesh says it's the same character
        _ => !mesh(&a.mod_id).is_disjoint(&mesh(&b.mod_id)),
    };
    let waits = |k: &ClashKey| k.on_screen || k.fixable;
    let mut by_keys: HashMap<&[String], Vec<usize>> = HashMap::new();
    for (i, l) in lines.iter().enumerate() { by_keys.entry(&l.combo.keys).or_default().push(i); }
    // two lines, whether both are for one character, and whether the check ends it
    let mut all: Vec<(usize, usize, bool, bool)> = Vec::new();
    for group in by_keys.values() {
        for (n, &i) in group.iter().enumerate() {
            for &j in &group[n + 1..] {
                let (a, b) = (&lines[i], &lines[j]);
                if a.key.mod_id == b.key.mod_id || !overlap(&a.combo, &b.combo) { continue; }
                let same = same_char(&a.key, &b.key);
                if a.key.on_screen && b.key.on_screen && !same { continue; }
                all.push((i, j, same, !same && waits(&a.key) && waits(&b.key)));
            }
        }
    }
    fn root(p: &mut [usize], mut i: usize) -> usize { while p[i] != i { p[i] = p[p[i]]; i = p[i]; } i }
    let mut out: Vec<KeyClash> = Vec::new();
    for check in [true, false] {
        let pairs: Vec<(usize, usize, bool)> = all.iter().filter(|p| p.3 == check).map(|p| (p.0, p.1, p.2)).collect();
        // union-find over them
        let mut parent: Vec<usize> = (0..lines.len()).collect();
        for &(i, j, _) in &pairs {
            let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
            if ri != rj { parent[ri] = rj; }
        }
        let mut ids: Vec<usize> = pairs.iter().flat_map(|p| [p.0, p.1]).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in ids { let r = root(&mut parent, i); groups.entry(r).or_default().push(i); }
        for idx in groups.into_values() {
            let at_fault = |i: usize| if check { !lines[i].key.on_screen } else { !waits(&lines[i].key) || pairs.iter().any(|p| p.2 && (p.0 == i || p.1 == i)) };
            let (bad, fine): (Vec<usize>, Vec<usize>) = idx.iter().partition(|&&i| at_fault(i));
            // the first one keeps its key, and so does everybody who isn't at fault
            let mut kept = fine.clone();
            let mut keys: Vec<ClashKey> = Vec::new();
            for &i in &bad {
                let moves = !check && pairs.iter().any(|p| (p.0 == i && kept.contains(&p.1)) || (p.1 == i && kept.contains(&p.0)));
                if !moves { kept.push(i); }
                keys.push(ClashKey { moves, ..lines[i].key.clone() });
            }
            let mut others: Vec<ClashMod> = Vec::new();
            for k in fine.iter().map(|&i| &lines[i].key) {
                if keys.iter().any(|x| x.mod_id == k.mod_id) || others.iter().any(|o| o.mod_id == k.mod_id) { continue; }
                others.push(ClashMod { mod_id: k.mod_id.clone(), name: k.name.clone() });
            }
            out.push(KeyClash { label: keys[0].label.clone(), keys, others, fix: if check { "check" } else { "key" }.into() });
        }
    }
    out.sort_by(|a, b| b.keys.len().cmp(&a.keys.len()).then_with(|| a.label.cmp(&b.label)).then_with(|| a.fix.cmp(&b.fix)));
    out
}

// ── for the AI helper ──

/// Override sections of each ini (name and up to 6 telling lines each), so a chatbot can say which draws the
/// character. Nothing else from the files.
pub fn outline(db: &Db, game: &str, id: &str) -> Result<Vec<IniOutline>> {
    let m = mod_of(db, game, id)?;
    Ok(outline_docs(&load(Path::new(&m.path))))
}

fn outline_docs(docs: &[IniDoc]) -> Vec<IniOutline> {
    docs.iter().map(|d| {
        let secs = sections(&d.doc);
        let keys = secs.iter().filter(|s| is_key_section(&s.lower)).map(|s| s.name.clone()).collect();
        let sections = secs.iter().filter(|s| is_override(&s.lower)).take(150).map(|s| {
            let lines = d.doc.lines[s.head + 1..s.end].iter().filter_map(|l| {
                let (k, v) = kv(l)?;
                let telling = k == "hash" || k == "ib" || k == "handling" || k == "draw" || k == "drawindexed" || k.starts_with("match_")
                    || (k.len() == 3 && k.starts_with("vb")) || k.starts_with("override_") || k.starts_with('$') || k == "run";
                telling.then(|| { let t = format!("{k} = {v}"); if t.chars().count() > 100 { t.chars().take(100).collect() } else { t } })
            }).take(6).collect();
            SectionOutline { section: s.name.clone(), lines }
        }).collect();
        IniOutline { ini: d.rel.clone(), namespace: namespace_of(&d.doc, &secs), keys, sections }
    }).filter(|o| !o.sections.is_empty() || !o.keys.is_empty()).collect()
}

#[cfg(test)]
mod tests;
