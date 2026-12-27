//! An update gave a model other bones: one part became two (Jane's hair and arms, 2.5), a part got new bone numbers, or a piece
//! went to another part (Belle's hat and ornament, 3.0). A mod from before hangs on the wrong bones then, whatever its hashes say.
//! The data (`split` in a rule, docs/fixers.md) says for each old part which bone went where. This sorts a mod's triangles by
//! their bones, gives every part its numbers and its triangles, copies the mod's sections for a part it didn't know, and adds a
//! piece to the part it belongs to now. The author's buffers stay as they are, and so do the draws with their conditions: an index
//! buffer has the triangles that left emptied. When a triangle hangs on two parts or the files aren't what the data expects, nothing
//! changes. An update that only gave a part's bones other numbers (seven Genshin models, 3.6 and 4.4) takes the short way: `renumber`.
//! Owner: FIXES area.

use super::{hex8, own_line, takeback, MARK};
use crate::keys::{header_name, kv, with_value, Doc};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

/// A part as the game has it now.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Part {
    /// Ends the names of its sections and files ("Arms").
    name: String,
    /// "blend", "position", "texcoord", "draw" and "ib" to the part's hash.
    hashes: HashMap<String, String>,
}

/// Where some of an old part's bones went.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct To {
    /// The part they are in now. Empty: the game draws them on its own, so the mod's go.
    part: String,
    /// `match_first_index` before and after, and the range's `match_index_count` now. A range that isn't listed has nothing for this part.
    ranges: Vec<(u32, u32, u32)>,
    /// Bone numbers before and after, by the old blend hash they are for ("*": any).
    bones: HashMap<String, Vec<(u32, u32)>>,
    /// Old numbers whose new one was worked out, not seen, by the same hashes.
    guess: HashMap<String, Vec<u32>>,
    /// What vertices of the other parts get, which nothing draws here. Without it they keep their number.
    rest: Option<u32>,
}

/// The game's own triangles that a mod brings along: a draw of `count` indices, `gone` of its triangles on bones that went. Only the
/// indices from `keep.0` to `keep.1` are still the part's, though the rest hangs on bones it has too.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Stock { count: usize, gone: usize, keep: (usize, usize) }

/// The game's own mesh of a whole part. A mod that only brings that along is better off without it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Own { vertices: usize, indices: u32 }

/// A part as mods from before know it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct From {
    /// The hashes it had, each with its kind.
    old: HashMap<String, String>,
    /// The part that took its place and goes on with its sections. Empty: it is a piece of another part now.
    home: String,
    to: Vec<To>,
    stock: Vec<Stock>,
    own: Option<Own>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(super) struct Split {
    /// What changed, as the player reads it.
    pub what: String,
    /// The slot mods bind the blend in: "vb1" in Genshin. Empty: "vb2".
    slot: String,
    parts: Vec<Part>,
    from: Vec<From>,
    #[serde(skip)] pub character: String,
    #[serde(skip)] pub version: String,
    #[serde(skip)] pub rank: usize,
    #[serde(skip)] pub reviewed: bool,
    /// The fixer's page, and the source to name beside the fix by its place in the data's list.
    #[serde(skip)] pub tool: String,
    #[serde(skip)] pub credit: Option<usize>,
}

/// What `repair` found.
#[derive(Debug, PartialEq)]
pub(super) enum Outcome {
    /// Made for the model as it is now.
    Fine,
    /// From before, and gachamod can't bring it over.
    Stuck,
    Done(Made),
}

/// `files`: the new buffers, by path inside the mod. `moved`: an earlier fix of gachamod's changed its hashes and nothing else.
/// `guess`: some of it rests on bones nobody has seen.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Made { pub files: BTreeMap<String, Vec<u8>>, pub moved: bool, pub guess: bool }

const COUNT: &str = "override_vertex_count";
const BLEND: usize = 32;
const POSITION: usize = 40;
/// In the comment of an old hash: what hangs on the part came along.
pub(super) const BONES: &str = " with its bones, ";
/// A weight below this doesn't show, so a number nobody knows goes to the bone that holds the vertex.
const STRAY: f32 = 0.01;

/// A section of an ini: its header line, the last line of its own, and its name in small letters.
struct Sec { head: usize, last: usize, lower: String }

impl Sec { fn body(&self) -> std::ops::RangeInclusive<usize> { self.head + 1..=self.last } }

fn sections(doc: &Doc) -> Vec<Sec> {
    let heads: Vec<(usize, String)> = doc.lines.iter().enumerate().filter_map(|(i, l)| Some((i, header_name(l)?.to_lowercase()))).collect();
    heads.iter().enumerate().map(|(n, (head, lower))| {
        let end = heads.get(n + 1).map_or(doc.lines.len(), |(h, _)| *h);
        // what a fix wrote down can stand below everything else (live.rs moves the lines of a section around)
        Sec { head: *head, last: (*head..end).rev().find(|&i| i == *head || own_line(&doc.lines[i]) || takeback::was(&doc.lines[i]).is_some()).unwrap_or(*head), lower: lower.clone() }
    }).collect()
}

/// A section that replaces something of an old part. `was`: the old hash it has or had before a fix.
struct Hit { sec: usize, from: usize, kind: String, hash_line: usize, was: Option<String>, live: bool, start: Option<(usize, u32)> }

/// The conditions around a line. `chain`: the lines from its `if` on, as the mod writes them. `now`: the last of them, to compare.
#[derive(Clone)]
struct Open { chain: Vec<String>, now: String }

fn key_of(open: &[Open]) -> Vec<String> { open.iter().map(|o| o.now.clone()).collect() }

/// A buffer a section binds and its conditions.
struct Bound { res: String, when: Vec<String> }

#[derive(Default)]
struct Bounds(Vec<Bound>);

impl Bounds {
    fn set(&mut self, res: String, when: Vec<String>) {
        self.0.retain(|b| !b.when.starts_with(&when));
        self.0.push(Bound { res, when });
    }
    /// What can be bound for a draw under `when`.
    fn at(&self, when: &[String]) -> BTreeSet<&str> {
        let sure = self.0.iter().rposition(|b| when.starts_with(&b.when));
        self.0.iter().enumerate().filter(|(n, b)| sure.is_none_or(|s| *n == s || *n > s && b.when.starts_with(when))).map(|(_, b)| b.res.as_str()).collect()
    }
}

/// A draw of a section: the index buffers and blends that can be bound then, and its indices, first and behind the last (None: all).
/// `at`: the hit whose section says so, which older mods have one of for all ranges.
/// `none`: the mod took the index buffer away, so nothing shows.
struct Draw { by: usize, at: usize, open: Vec<Open>, none: bool, index: BTreeSet<String>, blend: BTreeSet<String>, range: Option<(u32, u32)> }

/// What the sections of one ini do, with the command lists they run.
#[derive(Default)]
struct Found {
    /// Blend, position and texcoord buffers by the hit that binds them.
    bound: Vec<(usize, &'static str, Bound)>,
    /// How many vertices a hit has skinned.
    skinned: Vec<(usize, u32)>,
    draws: Vec<Draw>,
    /// Hits that keep the game from drawing its own.
    skips: BTreeSet<usize>,
    lists: BTreeSet<usize>,
    /// Hits that bind or draw something in a command list.
    deep: HashSet<usize>,
}

/// The name at the end of `ref ResourceX`, in small letters.
fn named(value: &str) -> String { value.split_whitespace().last().unwrap_or_default().to_lowercase() }

fn renamed(line: &str, to: &str) -> String {
    let value = kv(line).map_or("", |(_, v)| v);
    let front = value.rfind(char::is_whitespace).map_or("", |i| &value[..=i]);
    with_value(line, &format!("{front}{to}"))
}

/// Which buffers a section has bound so far.
#[derive(Default)]
struct State { index: Bounds, blend: Bounds }

impl State {
    fn draw(&self, by: usize, at: usize, when: &[String], range: Option<(u32, u32)>, open: Vec<Open>) -> Draw {
        let own = |b: &Bounds| b.at(when).into_iter().map(String::from).collect::<BTreeSet<_>>();
        let mut index = own(&self.index);
        let none = index.remove("null");
        Draw { by, at, none, index, blend: own(&self.blend), range, open }
    }
}

/// Follow a section's lines into the command lists they run. None: it is written in a way this can't follow.
fn walk(doc: &Doc, secs: &[Sec], at: usize, by: usize, around: &[Open], depth: usize, state: &mut State, out: &mut Found) -> Option<()> {
    if depth > 8 { return None; }
    // whether the mod's skin is the one on (live.rs), or which draw of a mesh it is, says nothing about which buffers go together
    let shown = |o: &Open| !o.now.contains("\\gachamod\\live\\") && !o.now.contains("draw_type");
    let mut open: Vec<Open> = Vec::new();
    for line in &doc.lines[secs[at].body()] {
        let t = line.trim().to_lowercase();
        if t.is_empty() || t.starts_with(';') { continue; }
        let tight = |c: &str| c.split_whitespace().collect::<String>();
        if let Some(c) = t.strip_prefix("if").filter(|c| c.starts_with([' ', '\t', '('])) { open.push(Open { chain: vec![line.trim().into()], now: tight(c) }); continue; }
        if let Some(c) = t.strip_prefix("else if ").or_else(|| t.strip_prefix("elif ")) { let o = open.last_mut()?; o.chain.push(line.trim().into()); o.now = tight(c); continue; }
        if t == "else" { let o = open.last_mut()?; o.chain.push(line.trim().into()); o.now = format!("!{}", o.now); continue; }
        // an endif too many is one the loader skips
        if t == "endif" { open.pop(); continue; }
        let Some((k, v)) = kv(line) else { continue };
        let here = || around.iter().chain(open.iter().filter(|o| shown(o))).cloned().collect::<Vec<_>>();
        match k.as_str() {
            "ib" | "vb0" | "vb1" | "vb2" => {
                let res = named(v);
                if res == "null" { if k == "ib" { state.index.set(res, key_of(&here())); } continue; }
                if !res.starts_with("resource") || res.contains('\\') { return None; }
                let when = key_of(&here());
                match k.as_str() { "ib" => state.index.set(res, when), "vb2" => { state.blend.set(res.clone(), when.clone()); out.bound.push((by, "vb2", Bound { res, when })) } "vb0" => out.bound.push((by, "vb0", Bound { res, when })), _ => out.bound.push((by, "vb1", Bound { res, when })) }
                if depth > 0 { out.deep.insert(by); }
            }
            "handling" if v.eq_ignore_ascii_case("skip") => { out.skips.insert(by); }
            "draw" => { out.skinned.push((by, v.split(',').next()?.trim().parse().ok()?)); if depth > 0 { out.deep.insert(by); } }
            "drawindexed" | "drawindexedinstanced" => {
                let range = if v.eq_ignore_ascii_case("auto") { None } else {
                    let n: Vec<u32> = v.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
                    let (count, first, base) = match n[..] { [c, f, b] if k == "drawindexed" => (c, f, b), [c, _, f, b, _] => (c, f, b), _ => return None };
                    // indices are counted from the first vertex, three to a triangle
                    if base != 0 || first % 3 != 0 { return None; }
                    Some((first, first.checked_add(count)?))
                };
                let open = here();
                let when = key_of(&open);
                out.draws.push(state.draw(by, by, &when, range, open));
                if depth > 0 { out.deep.insert(by); }
            }
            "run" => {
                let name = named(v);
                let Some(n) = secs.iter().position(|s| s.lower == name) else { continue };
                out.lists.insert(n);
                walk(doc, secs, n, by, &here(), depth + 1, state, out)?;
            }
            _ => {}
        }
    }
    Some(())
}

/// A buffer's file: its path inside the mod, its bytes, and the resource section's place. `size`: bytes per vertex or index.
struct Buffer { sec: usize, rel: String, bytes: Vec<u8>, size: usize }

fn buffer(dir: &Path, ini: &str, doc: &Doc, secs: &[Sec], res: &str) -> Option<Buffer> {
    let sec = secs.iter().position(|s| s.lower == res)?;
    let get = |key: &str| doc.lines[secs[sec].body()].iter().filter_map(|l| kv(l)).find(|(k, _)| k == key).map(|(_, v)| v);
    let format = get("format").unwrap_or_default().to_ascii_uppercase();
    let size = match get("stride") { Some(s) => s.parse().ok()?, None if format.contains("R32_UINT") => 4, None if format.contains("R16_UINT") => 2, None => return None };
    let abs = crate::ini::lexical(&dir.join(ini).parent()?.join(get("filename")?.trim_matches('"').replace('\\', "/")));
    let rel = abs.strip_prefix(dir).ok()?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
    let bytes = std::fs::read(&abs).ok()?;
    (size > 0 && (size < POSITION / 4 || bytes.len() % size == 0)).then_some(Buffer { sec, rel, bytes, size })
}

fn word(b: &[u8], at: usize) -> u32 { u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) }

/// The four bones of a vertex with their weights.
fn held_by(blend: &[u8], v: usize) -> [(f32, u32); 4] {
    let at = v * BLEND;
    std::array::from_fn(|i| (f32::from_bits(word(blend, at + i * 4)), word(blend, at + 16 + i * 4)))
}

fn indices(b: &Buffer) -> Vec<u32> {
    if b.size == 4 { b.bytes.chunks_exact(4).map(|c| word(c, 0)).collect() } else { b.bytes.chunks_exact(2).map(|c| u32::from(u16::from_le_bytes([c[0], c[1]]))).collect() }
}

/// Every old bone's place among a part's `to`, its new number and whether that one was worked out.
type Table = HashMap<u32, (usize, u32, bool)>;

/// Where a triangle goes. `Bad`: it hangs on two parts or on a bone the old part didn't have.
#[derive(Clone, Copy, PartialEq)]
enum Side { Free, To(usize), Bad }

/// What the lines of a part's sections and command lists say instead.
#[derive(Default, Clone)]
struct Names {
    res: HashMap<String, String>,
    lists: HashMap<String, String>,
    /// How many vertices the part has now, when pieces came along.
    skinned: Option<u32>,
    /// How many indices it had, for a draw of all of them.
    all: Option<u32>,
}

impl Names {
    fn line(&self, line: &str) -> String {
        let Some((k, v)) = kv(line) else { return line.to_string() };
        match k.as_str() {
            "ib" | "vb0" | "vb1" | "vb2" => self.res.get(&named(v)).map(|to| renamed(line, to)),
            "run" => self.lists.get(&named(v)).map(|to| renamed(line, to)),
            "draw" => self.skinned.zip(v.split_once(',')).map(|(n, (_, rest))| with_value(line, &format!("{n},{rest}"))),
            "drawindexed" if v.eq_ignore_ascii_case("auto") => self.all.map(|n| with_value(line, &format!("{n}, 0, 0"))),
            _ => None,
        }.unwrap_or_else(|| line.to_string())
    }
}

/// `name.buf` as `name_Arms.buf`, in a path as an ini writes it.
fn with_end(path: &str, end: &str) -> String {
    match path.rfind('.').filter(|&i| !path[i..].contains(['/', '\\'])) { Some(i) => format!("{}_{end}{}", &path[..i], &path[i..]), None => format!("{path}_{end}") }
}

/// The new buffers and the resource sections that load them.
struct Files<'a> { dir: &'a Path, files: BTreeMap<String, Vec<u8>> }

/// A resource section to copy: which one, its new name, and what ends its file's name.
struct Copy { sec: usize, name: String, end: String }

impl Files<'_> {
    /// Put `bytes` beside `b`'s file, and say what the new file's name ends with.
    fn place(&mut self, b: &Buffer, part: &str, bytes: Vec<u8>) -> Option<String> {
        // a file of that name that says something else is somebody's
        let end = (1..20).map(|n| if n == 1 { part.to_string() } else { format!("{part}{n}") }).find(|end| {
            let rel = with_end(&b.rel, end);
            let there = self.dir.join(&rel);
            match self.files.get(&rel) { Some(f) => *f == bytes, None => !there.exists() || std::fs::read(&there).is_ok_and(|f| f == bytes) }
        })?;
        self.files.insert(with_end(&b.rel, &end), bytes);
        Some(end)
    }

    /// Put `bytes` beside `b`'s file, and say how the resource for it is called.
    fn add(&mut self, doc: &Doc, secs: &[Sec], b: &Buffer, part: &str, bytes: Vec<u8>, copies: &mut Vec<Copy>) -> Option<String> {
        let name = format!("{}_{part}", header_name(&doc.lines[secs[b.sec].head])?);
        if secs.iter().any(|x| x.lower == name.to_lowercase()) || copies.iter().any(|c| c.name == name) { return None; }
        let end = self.place(b, part, bytes)?;
        copies.push(Copy { sec: b.sec, name: name.clone(), end });
        Some(name)
    }
}

/// Triangles that go to another part: the mesh they come from and their draws there.
struct Piece { from: usize, to: usize, blend: String, draws: Vec<(Vec<Open>, Vec<u32>)> }

impl Split {
    /// None when the entry doesn't fit together.
    pub fn read(v: &serde_json::Value) -> Option<Split> {
        let s: Split = serde_json::from_value(v.clone()).ok()?;
        let named = |n: &str| s.parts.iter().any(|p| p.name == n);
        let hashes = || s.parts.iter().flat_map(|p| p.hashes.values()).chain(s.from.iter().flat_map(|f| f.old.keys()));
        let fits = |f: &From| {
            let bones = f.to.iter().flat_map(|t| t.bones.keys()).collect::<BTreeSet<_>>();
            let once = bones.iter().all(|h| { let all: Vec<u32> = f.to.iter().flat_map(|t| t.table(h)).map(|b| b.0).collect(); all.iter().collect::<HashSet<_>>().len() == all.len() });
            !f.old.is_empty() && once && (f.home.is_empty() || named(&f.home)) && f.to.iter().all(|t| t.part.is_empty() || named(&t.part)) && (f.own.is_some() || !f.to.is_empty())
                && f.old.values().all(|k| f.home.is_empty() || s.part(&f.home).is_some_and(|p| p.hashes.contains_key(k)))
        };
        (!s.what.is_empty() && !s.from.is_empty() && s.from.iter().all(fits) && hashes().all(|h| hex8(h).as_ref() == Some(h)) && hashes().collect::<HashSet<_>>().len() == hashes().count()).then_some(s)
    }

    /// Whether an entry from outside (rules.rs) fits together, says nothing the repair doesn't know, and stays within what a model can
    /// have: its names end up in an ini and in file names, and its numbers in tables as long as the biggest of them.
    pub fn fits_a_model(v: &serde_json::Value) -> bool {
        use serde_json::Value;
        fn only(v: &Value, keys: &[&str], lists: &[(&str, &dyn Fn(&Value) -> bool)]) -> bool {
            v.as_object().is_some_and(|m| m.keys().all(|k| keys.contains(&k.as_str())))
                && lists.iter().all(|(k, f)| v.get(k).is_none_or(|l| l.as_array().is_some_and(|l| l.len() <= 32 && l.iter().all(f))))
        }
        let to = |v: &Value| only(v, &["part", "ranges", "bones", "guess", "rest"], &[]);
        let stock = |v: &Value| only(v, &["count", "gone", "keep"], &[]);
        let from = |v: &Value| only(v, &["old", "home", "to", "stock", "own"], &[("to", &to), ("stock", &stock)]) && v.get("own").is_none_or(|o| only(o, &["vertices", "indices"], &[]));
        let part = |v: &Value| only(v, &["name", "hashes"], &[]);
        if !only(v, &["what", "slot", "parts", "from"], &[("parts", &part), ("from", &from)]) { return false; }
        let Some(s) = Split::read(v) else { return false };
        const BONES: u32 = 4096;
        const INDICES: u32 = 30_000_000;
        let word = |s: &str| (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric());
        let kinds = |k: &String| super::remote::KINDS.contains(&k.as_str());
        let blend = |h: &String| h == "*" || hex8(h).as_ref() == Some(h);
        let fits = |t: &To| t.ranges.len() <= 64 && t.ranges.iter().all(|r| r.0.max(r.1).max(r.2) < INDICES) && t.rest.is_none_or(|n| n < BONES)
            && t.bones.iter().all(|(h, l)| blend(h) && l.len() <= BONES as usize && l.iter().all(|b| b.0.max(b.1) < BONES)) && t.guess.iter().all(|(h, l)| blend(h) && l.len() <= BONES as usize);
        let whole = |s: &Stock| s.gone <= s.count && s.keep.0 <= s.keep.1 && s.keep.1 <= s.count && s.count < INDICES as usize;
        crate::patches::name(&s.what, 160) && matches!(s.slot.as_str(), "" | "vb1") && s.parts.iter().all(|p| word(&p.name) && p.hashes.keys().all(kinds))
            && s.from.iter().all(|f| f.old.values().all(kinds) && f.to.iter().all(fits) && f.stock.iter().all(whole))
    }

    fn part(&self, name: &str) -> Option<&Part> { self.parts.iter().find(|p| p.name == name) }

    pub fn is_old(&self, hash: &str) -> bool { self.from.iter().any(|f| f.old.contains_key(hash)) }

    /// The old part a hash is of, before or after, and its kind.
    fn whose(&self, hash: &str) -> Option<(usize, &str)> {
        self.from.iter().enumerate().find_map(|(n, f)| Some((n, f.old.get(hash)?.as_str())))
            .or_else(|| self.from.iter().enumerate().find_map(|(n, f)| self.part(&f.home)?.hashes.iter().find(|(_, h)| *h == hash).map(|(k, _)| (n, k.as_str()))))
    }

    /// The part didn't exist before, so a mod from then can't have it.
    fn is_new(&self, part: &str) -> bool { !part.is_empty() && !self.from.iter().any(|f| f.home == part) }

    /// The update only gave a part's bones other numbers: no triangle and no range went anywhere, and only the blend says so.
    pub fn only_numbers(&self) -> bool {
        matches!((&self.from[..], &self.parts[..]), ([f], [_]) if f.own.is_none() && f.stock.is_empty() && f.old.values().all(|k| k == "blend")
            && matches!(&f.to[..], [t] if t.part == f.home && t.ranges.is_empty() && t.rest.is_none()))
    }

    /// A mod with these hashes replaces one of the old parts, and none that is new. A draw hash alone says nothing: every buffer of
    /// that size has it. `fixed`: gachamod changed hashes in it before.
    pub fn touches(&self, has: &HashSet<&str>, fixed: bool) -> bool {
        // the numbers are the same ones in another order, so with today's hash only an old one in a comment tells
        if self.only_numbers() && !fixed { return has.iter().any(|h| self.is_old(h)); }
        has.iter().any(|h| self.whose(h).is_some_and(|(_, k)| k != "draw"))
            && !self.parts.iter().filter(|p| self.is_new(&p.name)).flat_map(|p| p.hashes.values()).any(|h| has.contains(h.as_str()))
    }

    fn hits(&self, doc: &Doc, secs: &[Sec]) -> Vec<Hit> {
        let mut out = Vec::new();
        for (n, s) in secs.iter().enumerate().filter(|(_, s)| s.lower.starts_with("textureoverride")) {
            let mut lines = s.body().filter_map(|i| kv(&doc.lines[i]).map(|(k, v)| (i, k, v)));
            let Some((hash_line, hash)) = lines.clone().find(|(_, k, _)| k == "hash").and_then(|(i, _, v)| Some((i, hex8(v)?))) else { continue };
            let Some((from, kind)) = self.whose(&hash) else { continue };
            let live = self.from[from].old.contains_key(&hash);
            // the first, when several fixes changed it: new hashes alone left the numbers as they were
            let done = s.body().any(|i| doc.lines[i].contains(BONES));
            let was = s.body().filter_map(|i| takeback::was(&doc.lines[i])).find(|o| self.from[from].old.contains_key(o)).or_else(|| live.then_some(hash)).filter(|_| !done);
            let start = lines.find(|(_, k, _)| k == "match_first_index").and_then(|(i, _, v)| Some((i, v.parse().ok()?)));
            out.push(Hit { sec: n, from, kind: kind.to_string(), hash_line, was, live, start });
        }
        out
    }

    fn home(&self, from: usize) -> Option<&To> { let f = &self.from[from]; f.to.iter().find(|t| !f.home.is_empty() && t.part == f.home) }

    /// The range's place before, whichever of the two the mod says.
    fn before(&self, from: usize, start: u32) -> Option<u32> {
        let Some(home) = self.home(from) else { return Some(start) };
        home.ranges.iter().find(|r| r.0 == start).or_else(|| home.ranges.iter().find(|r| r.1 == start)).map(|r| r.0)
    }

    /// The tables that can be the one for a blend, which came from the hashes in `was`.
    fn tables(&self, from: usize, was: &BTreeSet<&str>) -> Vec<Table> {
        let f = &self.from[from];
        let mut by: BTreeSet<&str> = f.to.iter().flat_map(|t| t.bones.keys()).map(String::as_str).filter(|h| *h != "*").collect();
        if by.iter().any(|h| was.contains(h)) { by.retain(|h| was.contains(h)); }
        if by.is_empty() { by.insert("*"); }
        by.into_iter().map(|h| f.to.iter().enumerate().flat_map(|(n, t)| {
            let guess = t.guess.get(h).or_else(|| t.guess.get("*"));
            t.table(h).iter().map(move |&(o, new)| (o, (n, new, guess.is_some_and(|g| g.contains(&o)))))
        }).collect()).collect()
    }

    /// Bring a mod over to the model as it is now. `docs` are its inis with their paths, and change only when all of it fits.
    pub fn repair(&self, dir: &Path, rels: &[&str], docs: &mut [Doc]) -> Outcome {
        let secs: Vec<Vec<Sec>> = docs.iter().map(sections).collect();
        let hits: Vec<Vec<Hit>> = docs.iter().zip(&secs).map(|(d, s)| self.hits(d, s)).collect();
        let old: Vec<bool> = (0..self.from.len()).map(|f| self.from_before(f, dir, rels, docs, &secs, &hits)).collect();
        if !old.contains(&true) { return Outcome::Fine; }
        let moved = hits.iter().flatten().any(|h| old[h.from] && !h.live && h.was.is_some());
        let done = if self.only_numbers() { self.renumber(dir, rels, docs, &secs, &hits).map(|(d, f)| (d, f, false)) } else { self.bring_over(dir, rels, docs, &secs, &hits, &old) };
        match done {
            Some((new, files, guess)) => {
                for (doc, new) in docs.iter_mut().zip(new) { *doc = new; }
                Outcome::Done(Made { files, moved, guess })
            }
            None => Outcome::Stuck,
        }
    }

    /// The mod replaces this part as it was before.
    fn from_before(&self, from: usize, dir: &Path, rels: &[&str], docs: &[Doc], secs: &[Vec<Sec>], hits: &[Vec<Hit>]) -> bool {
        let mine = || hits.iter().enumerate().flat_map(|(d, h)| h.iter().map(move |h| (d, h))).filter(|(_, h)| h.from == from && h.kind != "draw");
        // a section of its own for today's hash: the mod was brought over by adding one, and the old one beside it does nothing
        if self.only_numbers() { return mine().any(|(_, h)| h.was.is_some()) && !mine().any(|(_, h)| h.was.is_none()); }
        let ranges: &[(u32, u32, u32)] = self.home(from).map_or(&[], |t| &t.ranges);
        let moves = |s: u32| ranges.iter().any(|r| r.0 == s && r.0 != r.1) && !ranges.iter().any(|r| r.1 == s);
        if mine().any(|(_, h)| h.was.is_some() || h.start.is_some_and(|(_, s)| moves(s))) { return true; }
        // its hashes are the ones of today. Bones the part had and doesn't have now say that only those were changed
        let now: HashSet<u32> = self.from.iter().flat_map(|f| &f.to).filter(|t| t.part == self.from[from].home).flat_map(|t| t.bones.values().flatten().map(|b| b.1)).collect();
        let gone: HashSet<u32> = self.from[from].to.iter().flat_map(|t| t.bones.values().flatten().map(|b| b.0)).filter(|b| !now.contains(b)).collect();
        if self.home(from).is_none() || gone.is_empty() || !(0..now.len() as u32).all(|b| now.contains(&b)) { return false; }
        mine().filter(|(_, h)| h.kind != "ib").any(|(d, h)| {
            let mut f = Found::default();
            walk(&docs[d], &secs[d], h.sec, 0, &[], 0, &mut State::default(), &mut f).is_some() && f.bound.iter().filter(|b| b.1 == "vb2")
                .filter_map(|(.., b)| buffer(dir, rels[d], &docs[d], &secs[d], &b.res)).filter(|b| b.size == BLEND)
                .any(|b| (0..b.bytes.len() / BLEND).any(|v| held_by(&b.bytes, v).iter().any(|(w, bone)| *w > STRAY && gone.contains(bone))))
        })
    }

    /// An update that only gave a part's bones other numbers. Each blend the mod has for it gets them in a file of its own beside the
    /// author's, and the resource section loads that one. None: a blend this can't follow, or one with a bone the part never had.
    #[allow(clippy::type_complexity)]
    fn renumber(&self, dir: &Path, rels: &[&str], docs: &[Doc], secs: &[Vec<Sec>], hits: &[Vec<Hit>]) -> Option<(Vec<Doc>, BTreeMap<String, Vec<u8>>)> {
        let part = self.parts.first()?;
        let (hash, table) = (part.hashes.get("blend")?, self.home(0)?.table("*").iter().copied().collect::<HashMap<u32, u32>>());
        // by its place: the check goes through every vertex of such a mod
        let table: Vec<Option<u32>> = (0..=table.keys().max().copied()?).map(|b| table.get(&b).copied()).collect();
        let slot = if self.slot.is_empty() { "vb2" } else { self.slot.as_str() };
        let mut files = Files { dir, files: BTreeMap::new() };
        let mut out = Vec::new();
        for (d, doc) in docs.iter().enumerate() {
            let (secs, hits) = (&secs[d], &hits[d]);
            let pad = |l: &str| l.chars().take_while(|c| c.is_whitespace()).collect::<String>();
            // line -> what stands there afterwards
            let mut edits: BTreeMap<usize, Vec<String>> = BTreeMap::new();
            let mut found = Found::default();
            for (by, h) in hits.iter().enumerate() {
                walk(doc, secs, h.sec, by, &[], 0, &mut State::default(), &mut found)?;
                let line = &doc.lines[h.hash_line];
                if h.live { edits.insert(h.hash_line, vec![format!("{}; hash = {} (before {}{BONES}{MARK})", pad(line), hex8(kv(line)?.1)?, self.version), with_value(line, hash)]); }
                for i in secs[h.sec].body() {
                    let line = &doc.lines[i];
                    if takeback::was(line).is_some_and(|o| self.is_old(&o)) && !line.contains(BONES) { edits.insert(i, vec![line.replace(&format!(", {MARK}"), &format!("{BONES}{MARK}"))]); }
                }
            }
            let mine: HashSet<usize> = hits.iter().map(|h| h.sec).chain(found.lists.iter().copied()).collect();
            let blends: BTreeSet<&str> = found.bound.iter().filter(|b| b.1 == slot).map(|(.., b)| b.res.as_str()).collect();
            for res in blends {
                let b = buffer(dir, rels[d], doc, secs, res)?;
                // filled while the game runs, or used for something else too
                for (n, sec) in secs.iter().enumerate() {
                    if doc.lines[sec.body()].iter().filter_map(|l| kv(l)).any(|(k, v)| k == res || named(v) == res && !(mine.contains(&n) && k == slot)) { return None; }
                }
                if b.size != BLEND { return None; }
                let new = renumbered(&b.bytes, &table)?;
                if new == b.bytes { continue; }
                let end = files.place(&b, &part.name, new)?;
                let (i, line, v) = secs[b.sec].body().map(|i| (i, &doc.lines[i])).find_map(|(i, l)| kv(l).filter(|(k, _)| k == "filename").map(|(_, v)| (i, l, v)))?;
                let name = with_end(v.trim_matches('"'), &end);
                edits.insert(i, vec![format!("{}; {} ({MARK})", pad(line), line.trim()), with_value(line, &if v.starts_with('"') { format!("\"{name}\"") } else { name })]);
            }
            let mut new = doc.clone();
            for (i, lines) in edits.iter().rev() {
                new.lines[*i] = lines[0].clone();
                for (n, l) in lines[1..].iter().enumerate() { new.insert(i + 1 + n, l.clone()); }
            }
            out.push(new);
        }
        Some((out, files.files))
    }

    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn bring_over(&self, dir: &Path, rels: &[&str], docs: &[Doc], secs: &[Vec<Sec>], hits: &[Vec<Hit>], old: &[bool]) -> Option<(Vec<Doc>, BTreeMap<String, Vec<u8>>, bool)> {
        let mut files = Files { dir, files: BTreeMap::new() };
        let mut guess = false;
        // how many vertices each old part has in the mod, at most
        let mut most = vec![0usize; self.from.len()];
        let mut plans = Vec::new();
        for (d, doc) in docs.iter().enumerate() { plans.push(self.plan(d, rels[d], doc, &secs[d], hits, old, &mut files, &mut most, &mut guess)?); }
        // a mesh in one ini and its draws in another: nothing here says which go together
        for f in (0..self.from.len()).filter(|&f| old[f]) {
            let any = |of: fn(&Plan) -> &Vec<bool>| plans.iter().any(|p| of(p)[f]);
            let (skins, draws) = (any(|p| &p.skins), any(|p| &p.draws));
            // the game's triangles over the mod's vertices, or the other way round: those fit the old mesh only
            if draws && !skins || skins && (any(|p| &p.theirs) || !draws && !any(|p| &p.hidden)) { return None; }
        }
        let limited: HashSet<usize> = hits.iter().flatten().filter(|h| h.kind == "draw").map(|h| h.from).collect();
        let mut roomy = limited.clone();
        let mut out = Vec::new();
        for (d, doc) in docs.iter().enumerate() { out.push(self.write(doc, &secs[d], &hits[d], old, &plans[d], &most, &mut roomy)?); }
        Some((out, files.files, guess))
    }

    /// What changes in one ini, and the new buffers for it.
    #[allow(clippy::too_many_arguments)]
    fn plan(&self, d: usize, rel: &str, doc: &Doc, secs: &[Sec], all: &[Vec<Hit>], old: &[bool], files: &mut Files, most: &mut [usize], guess: &mut bool) -> Option<Plan> {
        let hits = &all[d];
        let mut found = Found::default();
        let (mut silent, mut spoken_for) = (Vec::new(), HashSet::new());
        for (by, h) in hits.iter().enumerate().filter(|(_, h)| old[h.from]) {
            // a range the old part didn't have
            if let Some((_, s)) = h.start { self.before(h.from, s)?; }
            let mut state = State::default();
            walk(doc, secs, h.sec, by, &[], 0, &mut state, &mut found)?;
            if h.kind != "ib" || state.index.0.is_empty() { continue; }
            spoken_for.insert(h.from);
            if !found.draws.iter().any(|d| d.by == by && (d.none || !d.index.is_empty())) { silent.push((by, state)); }
        }
        let n = self.from.len();
        let mut plan = Plan { names: vec![Vec::new(); n], copies: Vec::new(), added: HashMap::new(), stripped: vec![false; n], skins: vec![false; n], draws: vec![false; n], theirs: vec![false; n], hidden: vec![false; n] };
        // older mods bind a buffer in each range's section, and the part's section without a range draws whichever it is. Without one
        // the game draws the mod's triangles, and it draws another number of them now
        let for_all = |d: &Draw| hits[d.by].start.is_none() && !d.none && d.index.is_empty() && d.range.is_none();
        for (by, state) in silent {
            let draws: Vec<Draw> = found.draws.iter().filter(|d| hits[d.by].from == hits[by].from && for_all(d))
                .map(|d| state.draw(by, d.at, &key_of(&d.open), None, d.open.clone())).collect();
            if draws.is_empty() && state.index.0.iter().any(|b| b.res != "null") { return None; }
            plan.hidden[hits[by].from] |= draws.is_empty();
            found.draws.extend(draws);
        }
        for d in &found.draws {
            let f = hits[d.by].from;
            plan.theirs[f] |= !d.none && d.index.is_empty() && !(for_all(d) && spoken_for.contains(&f));
            plan.hidden[f] |= d.none;
        }
        for by in &found.skips { if hits[*by].kind == "ib" { plan.hidden[hits[*by].from] = true; } }
        let mut bufs: HashMap<String, Buffer> = HashMap::new();
        let mut load = |res: &str| -> Option<()> {
            if !bufs.contains_key(res) { bufs.insert(res.to_string(), buffer(files.dir, rel, doc, secs, res)?); }
            Some(())
        };
        // which old part a blend is the skeleton of: the one it is skinned for
        let skins = |by: usize| matches!(hits[by].kind.as_str(), "blend" | "position");
        let mut owner: BTreeMap<&str, usize> = BTreeMap::new();
        for (by, slot, b) in &found.bound {
            if *slot == "vb2" && skins(*by) && *owner.entry(&b.res).or_insert(hits[*by].from) != hits[*by].from { return None; }
        }
        for draw in &found.draws { for res in &draw.index { load(res)?; } }
        for res in owner.keys() { load(res)?; }
        if owner.keys().any(|b| bufs[*b].size != BLEND) || found.draws.iter().flat_map(|d| &d.index).any(|i| bufs[i].size > 4) { return None; }
        // filled by the mod while the game runs, or used in a way this doesn't change
        let mine: HashSet<usize> = hits.iter().map(|h| h.sec).chain(found.lists.iter().copied()).collect();
        let changing = |res: &str| owner.contains_key(res) || found.draws.iter().any(|d| d.index.contains(res));
        for (n, sec) in secs.iter().enumerate() {
            for l in &doc.lines[sec.body()] {
                let Some((k, v)) = kv(l) else { continue };
                if changing(&k) || (mine.contains(&n) && !matches!(k.as_str(), "ib" | "vb0" | "vb1" | "vb2") && changing(&named(v))) { return None; }
            }
        }
        for (by, ..) in found.bound.iter().filter(|(by, ..)| hits[*by].kind != "ib") { plan.skins[hits[*by].from] = true; }
        for (res, from) in &owner { most[*from] = most[*from].max(bufs[*res].bytes.len() / BLEND); }

        for f in (0..n).filter(|&f| old[f] && self.from[f].own.is_some()) {
            let own = self.from[f].own.as_ref()?;
            let draws: Vec<&Draw> = found.draws.iter().filter(|d| hits[d.by].from == f && !d.index.is_empty()).collect();
            let blends: Vec<&&str> = owner.iter().filter(|(_, o)| **o == f).map(|(b, _)| b).collect();
            if draws.is_empty() && blends.is_empty() { continue; }
            // the game's own mesh, drawn once, whole and always. Any other takes a table
            let whole = |d: &Draw| d.open.is_empty() && d.index.iter().all(|i| { let all = bufs[i].bytes.len() / bufs[i].size; d.range.unwrap_or((0, all as u32)) == (0, own.indices) });
            let theirs = matches!(draws[..], [d] if whole(d)) && !blends.is_empty() && blends.iter().all(|b| bufs[**b].bytes.len() / BLEND == own.vertices) && !found.deep.iter().any(|&by| hits[by].from == f);
            if !theirs && self.from[f].to.is_empty() { return None; }
            plan.stripped[f] = theirs;
            plan.draws[f] = theirs;
        }

        // the table of each blend, and what its vertices become in each part
        let mut tables: HashMap<&str, Table> = HashMap::new();
        for (res, from) in owner.iter().filter(|(_, f)| !plan.stripped[**f]) {
            let was = |hits: &[Hit]| -> BTreeSet<&str> { let from = *from; self.from[from].old.iter().filter(|(h, k)| *k == "blend" && hits.iter().any(|x| x.from == from && x.was.as_ref() == Some(h))).map(|(h, _)| h.as_str()).collect() };
            let mut known = was(hits);
            if known.is_empty() { known = all.iter().flat_map(|h| was(h)).collect(); }
            let mut can = self.tables(*from, &known).into_iter();
            let table = can.next()?;
            let blend = &bufs[*res].bytes;
            let used: HashSet<u32> = (0..blend.len() / BLEND).flat_map(|v| held_by(blend, v)).filter(|(w, _)| *w > 0.0).map(|(_, b)| b).collect();
            // from before one update or another, and they had other numbers
            if can.any(|t| used.iter().any(|b| t.get(b).map(|x| (x.0, x.1)) != table.get(b).map(|x| (x.0, x.1)))) { return None; }
            tables.insert(res, table);
        }

        // which part every triangle of an index buffer goes to, and which of them the game draws on its own now
        let mut sides: BTreeMap<&str, Vec<Side>> = BTreeMap::new();
        let mut spare: HashMap<&str, HashSet<usize>> = HashMap::new();
        let mut meshes: BTreeMap<&str, &str> = BTreeMap::new();
        let mut pieces: Vec<Piece> = Vec::new();
        // a mod with many keys draws one big index buffer a hundred times: read and sorted once
        let mut read: HashMap<&str, Vec<u32>> = HashMap::new();
        let mut sorted: HashSet<(&str, &str)> = HashSet::new();
        for draw in found.draws.iter().filter(|d| !d.index.is_empty() && !plan.stripped[hits[d.by].from]) {
            let hit = &hits[draw.by];
            let f = hit.from;
            let when = key_of(&draw.open);
            let mut with: BTreeSet<&str> = draw.blend.iter().map(String::as_str).collect();
            if with.is_empty() {
                let skin = || found.bound.iter().filter(|(by, slot, _)| *slot == "vb2" && skins(*by) && hits[*by].from == f).map(|(.., b)| b);
                with = skin().filter(|b| b.when == when).map(|b| b.res.as_str()).collect();
                if with.is_empty() { with = skin().filter(|b| b.when.is_empty() || when.is_empty() || when.starts_with(&b.when)).map(|b| b.res.as_str()).collect(); }
            }
            // another mesh of the mod's, on a skeleton this doesn't change
            if !with.is_empty() && !with.iter().any(|b| owner.contains_key(*b)) { continue; }
            if with.is_empty() || with.iter().any(|b| !tables.contains_key(*b)) { return None; }
            plan.draws[f] = true;
            let from = owner[*with.iter().next()?];
            if with.iter().any(|b| owner[*b] != from) { return None; }
            let start = hit.start.and_then(|(_, s)| self.before(f, s));
            for res in &draw.index {
                let ib = &*read.entry(res).or_insert_with(|| indices(&bufs[res]));
                for b in &with {
                    meshes.insert(res, b);
                    if !sorted.insert((res, b)) { continue; }
                    let now = sort(ib, &bufs[*b].bytes, &tables[b]);
                    // one index buffer over blends that differ
                    if sides.get(res.as_str()).is_some_and(|s| *s != now) { return None; }
                    sides.insert(res, now);
                }
                let sides = &sides[res.as_str()];
                let (first, end) = draw.range.map_or((0, ib.len()), |(a, b)| (a as usize, (b as usize).min(ib.len())));
                let drawn = first / 3..end / 3;
                if sides[drawn.clone()].contains(&Side::Bad) { return None; }
                let gone = sides[drawn.clone()].iter().filter(|s| matches!(s, Side::To(n) if self.from[from].to[*n].part.is_empty())).count();
                if let Some(s) = self.from[from].stock.iter().find(|s| (s.count, s.gone) == (end - first, gone)) {
                    let keep = (first + s.keep.0) / 3..(first + s.keep.1) / 3;
                    spare.entry(res).or_default().extend(drawn.clone().filter(|t| !keep.contains(t)));
                } else if gone > 0 && !self.from[from].stock.is_empty() { *guess = true; }
                for (n, to) in self.from[from].to.iter().enumerate().filter(|(n, _)| sides[drawn.clone()].contains(&Side::To(*n))) {
                    if to.part == self.from[from].home && !to.part.is_empty() { continue; }
                    // a mesh drawn along with another part, or a range this part has nothing in now
                    if f != from || (self.is_new(&to.part) && start.is_some_and(|s| !to.ranges.iter().any(|r| r.0 == s))) { return None; }
                    if to.part.is_empty() || self.is_new(&to.part) { continue; }
                    let (Some(blend), 1, 1) = (with.iter().next(), with.len(), draw.index.len()) else { return None };
                    let tri: Vec<u32> = drawn.clone().filter(|t| sides[*t] == Side::To(n)).flat_map(|t| ib[t * 3..t * 3 + 3].iter().copied()).collect();
                    let piece = match pieces.iter_mut().find(|p| (p.from, p.to, p.blend.as_str()) == (from, n, *blend)) {
                        Some(p) => p,
                        None => { pieces.push(Piece { from, to: n, blend: blend.to_string(), draws: Vec::new() }); pieces.last_mut()? }
                    };
                    piece.draws.push((draw.open.clone(), tri));
                }
            }
        }

        // the parts themselves
        let ends = |f: usize| -> Vec<(usize, &str)> { self.from[f].to.iter().enumerate().filter(|(_, t)| !t.part.is_empty() && (t.part == self.from[f].home || self.is_new(&t.part))).map(|(n, t)| (n, t.part.as_str())).collect() };
        let home = |f: usize, n: usize| self.from[f].to[n].part == self.from[f].home;
        let mut made: Vec<HashMap<usize, HashMap<String, String>>> = vec![HashMap::new(); n];
        let mut blends: HashMap<(usize, &str), Vec<u8>> = HashMap::new();
        for (res, f) in owner.iter().filter(|(_, f)| !plan.stripped[**f]) {
            let table = &tables[res];
            let old = &bufs[*res].bytes;
            *guess |= (0..old.len() / BLEND).flat_map(|v| held_by(old, v)).any(|(w, b)| w > 0.0 && table.get(&b).is_some_and(|x| x.2));
            for (n, _) in ends(*f) { blends.insert((n, res), numbered(old, table, n, self.from[*f].to[n].rest)); }
        }
        let mut cuts: HashMap<(usize, &str), Vec<u8>> = HashMap::new();
        for (res, sides) in &sides {
            let f = owner[meshes[res]];
            for (n, _) in ends(f) {
                let gone = |t: usize, s: Side| matches!(s, Side::To(x) if x != n) || (home(f, n) && spare.get(res).is_some_and(|s| s.contains(&t)));
                // nothing but a range this part has nothing in
                let here = found.draws.iter().any(|d| d.index.contains(*res) && hits[d.by].start.is_none_or(|(_, s)| home(f, n) || self.before(hits[d.by].from, s).is_some_and(|s| self.from[f].to[n].ranges.iter().any(|r| r.0 == s))));
                if !here || !sides.iter().enumerate().any(|(t, s)| gone(t, *s)) { continue; }
                let size = bufs[*res].size * 3;
                let mut new = bufs[*res].bytes.clone();
                for (t, _) in sides.iter().enumerate().filter(|(t, s)| gone(*t, **s)) { new[t * size..(t + 1) * size].fill(0); }
                cuts.insert((n, res), new);
            }
        }

        // pieces go to the part they belong to now, when the mod has one of its own. If not, the game draws them
        let mut joined: BTreeSet<usize> = pieces.iter().filter_map(|p| self.from.iter().position(|f| f.home == self.from[p.from].to[p.to].part)).collect();
        joined.retain(|&g| old[g] && plan.skins[g] && plan.draws[g] && !plan.stripped[g]);
        pieces.sort_by_key(|p| p.from);
        let one = |f: usize, slot: &str, kinds: &[&str]| -> Option<&str> {
            let all: BTreeSet<&str> = found.bound.iter().filter(|(by, s, _)| *s == slot && hits[*by].from == f && kinds.contains(&hits[*by].kind.as_str())).map(|(.., b)| b.res.as_str()).collect();
            all.iter().next().copied().filter(|_| all.len() == 1)
        };
        let skin = ["blend", "position"];
        for g in joined {
            let (to, _) = *ends(g).iter().find(|(n, _)| home(g, *n))?;
            let part = self.from[g].home.as_str();
            let read = |res: &str| buffer(files.dir, rel, doc, secs, res);
            let (blend, position_name, texcoord_name) = (one(g, "vb2", &skin)?, one(g, "vb0", &skin)?, one(g, "vb1", &["texcoord"])?);
            let (position, texcoord) = (read(position_name)?, read(texcoord_name)?);
            let drawing: Vec<&Draw> = found.draws.iter().filter(|d| hits[d.by].from == g && !d.index.is_empty()).collect();
            let index: BTreeSet<&str> = drawing.iter().flat_map(|d| d.index.iter().map(String::as_str)).collect();
            let (Some(&index), 1) = (index.iter().next(), index.len()) else { return None };
            let at = hits[drawing.iter().find(|d| d.open.is_empty()).or(drawing.first())?.at].sec;
            let mut vertices = bufs[blend].bytes.len() / BLEND;
            let whole = bufs[index].bytes.len() / bufs[index].size;
            let mut new_blend = blends.remove(&(to, blend))?;
            let mut new_position = position.bytes.clone();
            let mut new_texcoord = texcoord.bytes.clone();
            let mut new_index = cuts.remove(&(to, index)).unwrap_or_else(|| bufs[index].bytes.clone());
            if new_position.len() != vertices * POSITION || new_texcoord.len() != vertices * texcoord.size { return None; }
            let mut lines = Vec::new();
            for p in pieces.iter().filter(|p| self.from[p.from].to[p.to].part == part) {
                let (from_position, from_texcoord) = (read(one(p.from, "vb0", &skin)?)?, read(one(p.from, "vb1", &["texcoord"])?)?);
                let (from_blend, table, stride) = (&bufs[&p.blend].bytes, &tables[p.blend.as_str()], texcoord.size);
                if from_texcoord.size != stride || from_position.size != POSITION { return None; }
                let used: BTreeSet<u32> = p.draws.iter().flat_map(|(_, t)| t.iter().copied()).collect();
                let place: HashMap<u32, u32> = used.iter().enumerate().map(|(n, v)| (*v, (vertices + n) as u32)).collect();
                for &v in &used {
                    let v = v as usize;
                    new_position.extend(from_position.bytes.get(v * POSITION..(v + 1) * POSITION)?);
                    new_texcoord.extend(from_texcoord.bytes.get(v * stride..(v + 1) * stride)?);
                    new_blend.extend(&from_blend[v * BLEND..v * BLEND + 16]);
                    for (_, b) in held_by(from_blend, v) { new_blend.extend(table.get(&b).filter(|x| x.0 == p.to).map_or(0, |x| x.1).to_le_bytes()); }
                }
                vertices += used.len();
                if bufs[index].size == 2 && vertices > 65535 { return None; }
                for (open, tri) in &p.draws {
                    let first = new_index.len() / bufs[index].size;
                    for v in tri { let v = place[v]; if bufs[index].size == 4 { new_index.extend(v.to_le_bytes()) } else { new_index.extend((v as u16).to_le_bytes()) } }
                    let deep = |n: usize| "\t".repeat(n);
                    for (n, o) in open.iter().enumerate() { lines.extend(o.chain.iter().map(|c| format!("{}{c}", deep(n)))); }
                    lines.push(format!("{}drawindexed = {}, {first}, 0", deep(open.len()), tri.len()));
                    lines.extend((0..open.len()).rev().map(|n| format!("{}endif", deep(n))));
                }
            }
            most[g] = most[g].max(vertices);
            lines.insert(0, format!("; pieces that belong to this part since {} ({MARK})", self.version));
            plan.added.insert(at, lines);
            plan.names[g].push((to, Names { skinned: Some(vertices as u32), all: Some(whole as u32), ..Default::default() }));
            blends.insert((to, blend), new_blend);
            cuts.insert((to, index), new_index);
            for (res, old, bytes) in [(position_name, &position, new_position), (texcoord_name, &texcoord, new_texcoord)] {
                let name = files.add(doc, secs, old, part, bytes, &mut plan.copies)?;
                made[g].entry(to).or_default().insert(res.to_string(), name);
            }
        }
        let mut last: Vec<((usize, &str), usize, Vec<u8>)> = blends.into_iter().map(|(k, b)| (k, owner[k.1], b)).chain(cuts.into_iter().map(|(k, b)| (k, owner[meshes[k.1]], b))).collect();
        last.sort_by(|a, b| (a.1, a.0).cmp(&(b.1, b.0)));
        for ((n, res), f, bytes) in last {
            if bytes == bufs[res].bytes { continue; }
            let name = files.add(doc, secs, &bufs[res], &self.from[f].to[n].part, bytes, &mut plan.copies)?;
            made[f].entry(n).or_default().insert(res.to_string(), name);
        }

        // a part's own sections follow every mesh of the mod to its new files, a new part's only its own
        let homes: HashMap<String, String> = (0..n).flat_map(|f| made[f].iter().filter(move |(n, _)| home(f, **n)).flat_map(|(_, m)| m.clone())).collect();
        for f in (0..n).filter(|&f| old[f] && !plan.stripped[f]) {
            for (n, part) in ends(f) {
                let mut names = plan.names[f].iter().position(|(x, _)| *x == n).map_or_else(Names::default, |i| plan.names[f].remove(i).1);
                names.res = if home(f, n) { homes.clone() } else { made[f].get(&n).cloned().unwrap_or_default() };
                // a command list gets a copy for a part when something in it has another name there
                while let Some(&l) = found.lists.iter().find(|&&l| !names.lists.contains_key(&secs[l].lower) && doc.lines[secs[l].body()].iter().any(|x| names.line(x) != **x)) {
                    let name = format!("{}_{part}", header_name(&doc.lines[secs[l].head])?);
                    if secs.iter().any(|x| x.lower == name.to_lowercase()) { return None; }
                    names.lists.insert(secs[l].lower.clone(), name);
                }
                plan.names[f].push((n, names));
            }
        }
        Some(plan)
    }

    /// One ini with its part of the repair in it.
    #[allow(clippy::too_many_arguments)]
    fn write(&self, doc: &Doc, secs: &[Sec], hits: &[Hit], old: &[bool], plan: &Plan, most: &[usize], roomy: &mut HashSet<usize>) -> Option<Doc> {
        // line -> what stands there afterwards
        let mut edits: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        let pad = |l: &str| l.chars().take_while(|c| c.is_whitespace()).collect::<String>();
        let room = |l: &str, n: usize| [format!("{}{COUNT} = {n}", pad(l)), format!("{}override_byte_stride = {POSITION}", pad(l))];
        for h in hits.iter().filter(|h| old[h.from]) {
            let f = &self.from[h.from];
            // a piece now: its sections match nothing any more
            if f.home.is_empty() {
                let line = &doc.lines[h.hash_line];
                edits.insert(h.hash_line, vec![format!("{}; hash = {} (before {}{BONES}{MARK})", pad(line), hex8(kv(line)?.1)?, self.version), line.clone()]);
                continue;
            }
            let (sec, most) = (&secs[h.sec], most[h.from]);
            let own = |i: usize, key: &str| kv(&doc.lines[i]).is_some_and(|(k, _)| k == key);
            let grows = h.kind == "draw" && most > 0 && !plan.stripped[h.from] && !sec.body().any(|i| own(i, COUNT));
            let mut after = Vec::new();
            let stay = [(usize::MAX, Names::default())];
            let parts: &[(usize, Names)] = if plan.stripped[h.from] || plan.names[h.from].is_empty() { &stay } else { &plan.names[h.from] };
            for (n, names) in parts {
                let to = f.to.get(*n);
                let part = to.map_or(f.home.as_str(), |t| t.part.as_str());
                let main = part == f.home;
                let range = match h.start.and_then(|(_, s)| self.before(h.from, s)) {
                    Some(s) => match to.or(self.home(h.from)) { Some(t) => match t.ranges.iter().find(|r| r.0 == s) { Some(r) => Some(*r), None if main => None, None => continue }, None => None },
                    None => None,
                };
                let hash = self.part(part)?.hashes.get(&h.kind)?;
                if !main {
                    let name = format!("{}_{part}", header_name(&doc.lines[sec.head])?);
                    if secs.iter().any(|x| x.lower == name.to_lowercase()) { return None; }
                    after.extend([String::new(), format!("; {part}: a part of its own since {} ({MARK})", self.version), format!("[{name}]")]);
                }
                for i in sec.body() {
                    let line = &doc.lines[i];
                    let start_line = h.start.is_some_and(|(at, _)| at == i);
                    let mut now = match (range, kv(line)) {
                        _ if i == h.hash_line => vec![with_value(line, hash)],
                        _ if main && takeback::was(line).is_some_and(|o| f.old.contains_key(&o)) && !line.contains(BONES) => vec![line.replace(&format!(", {MARK}"), &format!("{BONES}{MARK}"))],
                        (Some(r), _) if start_line => vec![with_value(line, &r.1.to_string())],
                        (r, Some((k, _))) if k == "match_index_count" => vec![with_value(line, &r.filter(|r| r.2 > 0)?.2.to_string())],
                        _ if plan.stripped[h.from] && mesh_line(line, &h.kind) => Vec::new(),
                        _ => vec![names.line(line)],
                    };
                    if main && now.first().is_some_and(|n| n != line) {
                        if i == h.hash_line { now.insert(0, format!("{}; hash = {} (before {}{BONES}{MARK})", pad(line), hex8(kv(line)?.1)?, self.version)); }
                        else if start_line || own(i, "match_index_count") { now.insert(0, format!("{}; {} ({MARK})", pad(line), line.trim())); }
                    }
                    if i == h.hash_line && grows { now.extend(room(line, most)); }
                    // more vertices than the mod asked room for, also in what switching in game keeps of its own line
                    if h.kind == "draw" && !plan.stripped[h.from] {
                        for l in &mut now {
                            let own = l.strip_prefix("; gachamod:was ").unwrap_or(l);
                            if kv(own).is_some_and(|(k, v)| k == COUNT && v.parse::<usize>().is_ok_and(|v| v < most)) { *l = with_value(l, &most.to_string()); }
                        }
                    }
                    if main { edits.insert(i, now); } else if !line.contains(MARK) { after.extend(now); }
                }
            }
            if plan.stripped[h.from] && h.kind == "ib" { edits.get_mut(&h.hash_line)?.push(format!("; the game's own mesh, left to the game since {} ({MARK})", self.version)); }
            if let Some(lines) = plan.added.get(&h.sec) {
                let at = after_draws(doc, secs, sec)?;
                let pad = pad(&doc.lines[at]);
                edits.entry(at).or_insert_with(|| vec![doc.lines[at].clone()]).extend(lines.iter().map(|l| format!("{pad}{l}")));
            }
            edits.entry(sec.last).or_insert_with(|| vec![doc.lines[sec.last].clone()]).extend(after);
            // more vertices than the new parts have on their own, and nothing in the mod asks for the room
            if most > 0 && !plan.stripped[h.from] && matches!(h.kind.as_str(), "blend" | "position") && roomy.insert(h.from) {
                let quiet: Vec<String> = sec.body().filter(|&i| own(i, "match_priority")).flat_map(|i| (i - 1..=i).filter(move |&n| n == i || doc.lines[n].trim() == "; gachamod:added")).map(|n| doc.lines[n].clone()).collect();
                let e = edits.get_mut(&sec.last)?;
                for (n, _) in parts {
                    let part = f.to.get(*n).map_or(f.home.as_str(), |t| t.part.as_str());
                    let name = format!("{}_{part}Room", header_name(&doc.lines[sec.head])?);
                    e.extend([String::new(), format!("; room for the mod's vertices ({MARK})"), format!("[{name}]"), format!("hash = {}", self.part(part)?.hashes.get("draw")?)]);
                    e.extend(room("", most));
                    e.extend(quiet.iter().cloned());
                }
            }
        }
        let mut below = |sec: &Sec, name: &str, lines: Vec<String>| {
            let e = edits.entry(sec.last).or_insert_with(|| vec![doc.lines[sec.last].clone()]);
            e.extend([String::new(), format!("[{name}]")]);
            e.extend(lines);
        };
        for c in &plan.copies {
            let lines = doc.lines[secs[c.sec].body()].iter().map(|l| match kv(l) {
                Some((k, v)) if k == "filename" => { let quoted = v.starts_with('"'); let f = with_end(v.trim_matches('"'), &c.end); with_value(l, &if quoted { format!("\"{f}\"") } else { f }) }
                _ => l.clone(),
            }).collect();
            below(&secs[c.sec], &c.name, lines);
        }
        let mut lists: BTreeMap<(usize, &str), Vec<String>> = BTreeMap::new();
        for (_, names) in plan.names.iter().flatten() {
            for (l, name) in &names.lists {
                let sec = secs.iter().position(|x| x.lower == *l)?;
                let lines: Vec<String> = doc.lines[secs[sec].body()].iter().map(|l| names.line(l)).collect();
                // one list that two parts run and that would have to say two things
                if lists.insert((sec, name), lines.clone()).is_some_and(|there| there != lines) { return None; }
            }
        }
        for ((sec, name), lines) in lists { below(&secs[sec], name, lines); }
        let mut new = doc.clone();
        for (i, lines) in edits.iter().rev() {
            let mut lines = lines.iter();
            match lines.next() { Some(first) => new.lines[*i] = first.clone(), None => { new.remove(*i); } }
            for (n, l) in lines.enumerate() { new.insert(i + 1 + n, l.clone()); }
        }
        Some(new)
    }
}

/// What changes in one ini. The lists go by the data's old parts.
struct Plan {
    /// The parts that go on with an old one's sections, each by its place in `to`, and what their lines say.
    names: Vec<Vec<(usize, Names)>>,
    copies: Vec<Copy>,
    /// Draws of pieces that came along, by section.
    added: HashMap<usize, Vec<String>>,
    /// The mod's mesh of the part goes.
    stripped: Vec<bool>,
    /// The mod has vertices for it, draws them, draws the game's own triangles, or keeps the game from drawing it.
    skins: Vec<bool>,
    draws: Vec<bool>,
    theirs: Vec<bool>,
    hidden: Vec<bool>,
}

impl To {
    fn table(&self, hash: &str) -> &[(u32, u32)] { self.bones.get(hash).or_else(|| self.bones.get("*")).map_or(&[], |b| b) }
}

/// Which part each triangle belongs to by its bones.
fn sort(ib: &[u32], blend: &[u8], table: &Table) -> Vec<Side> {
    let vertices = blend.len() / BLEND;
    ib.chunks_exact(3).map(|t| {
        let mut side = Side::Free;
        for &v in t {
            if v as usize >= vertices { return Side::Bad; }
            for (w, bone) in held_by(blend, v as usize) {
                if !(w > 0.0) { continue; }
                let Some(x) = table.get(&bone) else { if w < STRAY { continue; } return Side::Bad };
                match side { Side::Free => side = Side::To(x.0), Side::To(p) if p == x.0 => {} _ => return Side::Bad }
            }
        }
        side
    }).collect()
}

/// A blend with the bone numbers of one part. The weights stay.
fn numbered(blend: &[u8], table: &Table, part: usize, rest: Option<u32>) -> Vec<u8> {
    let mut new = blend.to_vec();
    for v in 0..blend.len() / BLEND {
        let held = held_by(blend, v);
        let most = held.iter().fold(held[0], |a, b| if b.0 > a.0 { *b } else { a }).1;
        for (i, (w, bone)) in held.iter().enumerate() {
            // a slot nothing hangs on
            if !(*w > 0.0) && *bone == 0 { continue; }
            let number = match table.get(bone) {
                Some(x) if x.0 == part => Some(x.1),
                None if *w > 0.0 => table.get(&most).filter(|x| x.0 == part).map(|x| x.1).or(rest),
                _ => rest,
            };
            if let Some(n) = number { new[v * BLEND + 16 + i * 4..v * BLEND + 20 + i * 4].copy_from_slice(&n.to_le_bytes()); }
        }
    }
    new
}

/// The same for a part that kept all of its bones, in one go. None: a vertex hangs on a bone the part never had.
fn renumbered(blend: &[u8], table: &[Option<u32>]) -> Option<Vec<u8>> {
    let mut new = blend.to_vec();
    for vertex in new.chunks_exact_mut(BLEND) {
        let held: [(f32, u32); 4] = std::array::from_fn(|i| (f32::from_bits(word(vertex, i * 4)), word(vertex, 16 + i * 4)));
        for (i, (w, bone)) in held.into_iter().enumerate() {
            // a slot nothing hangs on
            if !(w > 0.0) && bone == 0 { continue; }
            let number = match table.get(bone as usize).copied().flatten() {
                None if w > STRAY => return None,
                None if w > 0.0 => { let most = held.iter().fold(held[0], |a, b| if b.0 > a.0 { *b } else { a }).1; table.get(most as usize).copied().flatten() }
                known => known,
            };
            if let Some(n) = number { vertex[16 + i * 4..20 + i * 4].copy_from_slice(&n.to_le_bytes()); }
        }
    }
    Some(new)
}

/// A line that puts the mod's mesh in the game's place, or the line switching in game keeps of one.
fn mesh_line(line: &str, kind: &str) -> bool {
    let line = line.trim();
    let Some((k, v)) = kv(line.strip_prefix("; gachamod:was ").unwrap_or(line)) else { return false };
    match k.as_str() {
        "ib" | "vb0" | "vb1" | "vb2" | "draw" | "drawindexed" | "drawindexedinstanced" => true,
        "handling" => v.eq_ignore_ascii_case("skip"),
        COUNT | "override_byte_stride" | "uav_byte_stride" => kind == "draw",
        _ => false,
    }
}

/// The line of a section after which everything it draws is drawn: behind the last draw, or the end of the conditions around it.
fn after_draws(doc: &Doc, secs: &[Sec], sec: &Sec) -> Option<usize> {
    let mut open: Vec<bool> = Vec::new();
    let (mut at, mut drew) = (None, false);
    for i in sec.body() {
        let t = doc.lines[i].trim().to_lowercase();
        if t.starts_with("if ") || t.starts_with("if(") { open.push(!t.contains("\\gachamod\\live\\")); continue; }
        let inside = |open: &[bool]| open.contains(&true);
        if t == "endif" { let own = open.pop() == Some(true); if own && drew && !inside(&open) { (at, drew) = (Some(i), false); } continue; }
        let Some((k, v)) = kv(&doc.lines[i]) else { continue };
        let draws = k.starts_with("drawindexed") || (k == "run" && secs.iter().find(|s| s.lower == named(v)).is_some_and(|s| doc.lines[s.body()].iter().any(|l| kv(l).is_some_and(|(k, _)| k.starts_with("drawindexed") || k == "ib"))));
        if draws { if inside(&open) { drew = true; } else { at = Some(i); } }
    }
    at
}

#[cfg(test)]
mod tests;
