//! Mod fixes after a game update. An update changes the hashes (and sometimes the buffer layouts) that mods target,
//! and the community's fixers rewrite the mods. `data/fixes/<game>.json` holds those fixers' hash tables and rules
//! (docs/fixers.md says what each field means). This finds installed mods that still use a hash an update replaced
//! and swaps it for the new one: the old line stays as a comment and the files get a backup, so Undo puts them back.
//! What changed after a release comes from files on GitHub (`remote.rs`, `rules.rs`, `known_bad.rs`).
//!
//! Only hash swaps are done here, with the index count beside the hash where a loader wants one (Endfield, `counts`) and
//! the texture slots an update moved (`slots.rs`), and a part that an update made two of (`split.rs`). When a mod also needs a buffer rewrite or moved index ranges (a rule's trigger hash is in it), the hash swap alone
//! would leave it broken, so it is marked as needing the fixer that does the whole job and left alone. Owner: FIXES area.

use crate::aliases::Matcher;
use crate::backups::{self, Backup};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::keys::{ModBackup, ModSkip};
use crate::model::ModEntry;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) mod known_bad;
pub(crate) mod remote;
pub(crate) mod rules;
#[cfg(test)]
mod make;
mod slots;
mod split;
mod takeback;
use slots::SlotMove;
use split::{Outcome, Split};

const DATA: &[(&str, &str)] = &[
    ("zzz", include_str!("../data/fixes/zzz.json")),
    ("ww", include_str!("../data/fixes/ww.json")),
    ("hsr", include_str!("../data/fixes/hsr.json")),
    ("gi", include_str!("../data/fixes/gi.json")),
    ("ef", include_str!("../data/fixes/ef.json")),
];

/// The comment a swapped hash line keeps: `; hash = <old> (before <version>, changed by gachamod)`.
pub(crate) const MARK: &str = "changed by gachamod";

// ── what the app shows ──

/// A community fixer the data comes from, or one the app links to.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub name: String,
    pub author: String,
    pub url: String,
    pub license: String,
    /// When the data was checked against the fixer ("2026-11-13").
    pub checked: String,
    /// What the app took from it ("data and rules", "NOT used ...").
    pub used: String,
    /// How its hash pairs were checked: compared with another source, or the fixer's own data taken as it is. Empty:
    /// nobody checked them, so a swap from them shows as a possible fix (docs/fixers.md, "Review").
    pub reviewed: String,
    /// When and on what a run of this fixer was checked on a real broken mod. Empty: never, so running it shows as a
    /// possible fix.
    pub tested: String,
    /// Where its author takes support ("https://ko-fi.com/..."), from their own page.
    pub support: String,
    /// The game's fixer: the one a player can also run on a mod nothing is known about. At most one a game.
    pub main: bool,
    /// Its author let gachamod use the table and is named beside every fix that goes by it (`ModHealth::credits`).
    pub credit: bool,
}

/// A fixer: its name and page, who made it and where they take support (empty: unknown), said wherever it's offered.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToolLink { pub name: String, pub url: String, pub by: String, pub support: String }

/// What a game update did to one installed mod. Mods with nothing known wrong are left out.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModHealth {
    pub mod_id: String,
    pub name: String,
    pub enabled: bool,
    /// "broken" (hashes gachamod can swap), "partly" (the same, but so few that the mod mostly shows right: said in softer
    /// words, never counted), "unfixable" (needs a fixer gachamod can't run) or "fixed" (gachamod
    /// swapped its hashes and nothing else is known wrong).
    pub status: String,
    /// One line each: "The mod still points to Belle's old Body from before 1.1, so that part doesn't show (hash)".
    pub reasons: Vec<String>,
    /// The oldest game version a broken hash comes from.
    pub since: Option<String>,
    /// The fixer to run for an "unfixable" mod.
    pub tool: Option<ToolLink>,
    /// How many hash lines a fix would change.
    pub swaps: u32,
    /// How many hashes gachamod itself changed by a pair that turned out wrong. A fix puts those back first.
    pub wrong: u32,
    /// The game changed the model itself, so no fixer can repair the mod: it needs an update from its author.
    pub needs_author: bool,
    /// The last fixer run on it that left it broken.
    pub tried: Option<Tried>,
    /// The fix it gets was checked: every swap comes from reviewed data, or its fixer was tested on a real mod. False:
    /// the app offers it as a possible fix, never as the main action.
    pub reviewed: bool,
    /// The fix goes in by itself, when the mod is installed or the update is known (`at_install`): it was checked, or all that
    /// nobody looked at is whether the bones kept their numbers. With the old hash such a mod is broken in any case.
    pub auto: bool,
    /// Whose hash tables the fix goes by, or went by for a fixed mod: the sources that are named beside it (`Source::credit`).
    pub credits: Vec<ToolLink>,
    /// How the fix went for other players, when enough of them said so (votes.rs).
    pub votes: Option<crate::votes::Votes>,
}

/// A fixer run that didn't fix a mod.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Tried {
    /// The fixer's name ("ZZZ Mod Fixer").
    pub tool: String,
    pub at: i64,
    /// Files it changed. 0: it found nothing in the mod it knows how to fix.
    pub changed: u32,
}

/// What the fix data holds for a game, for Mods > Problems > Fixes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FixInfo {
    pub game: String,
    /// The newest game version the data knows ("3.3"; HSR says "unknown ...").
    pub current_version: String,
    /// Hash pairs gachamod can swap.
    pub pairs: u32,
    pub sources: Vec<Source>,
    /// The game's own fixer (`Source::main`), which a player can run on any mod.
    pub fixer: Option<ToolLink>,
    /// The sources that are named beside every fix by their table (`Source::credit`), for the credits in Settings.
    pub credits: Vec<ToolLink>,
}

/// The result of fixing several mods: one backup per changed mod (Undo restores them) and why others were left.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixAll { pub changed: Vec<ModBackup>, pub skipped: Vec<ModSkip> }

// ── the data ──

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
/// `counts`: how many indices the game draws a part with, by the part's hash. From `counts_since` on the loader only takes
/// a part whose section says so (`match_index_count`), and skips every other. `counts_tool`: the fixer for a mod from before
/// that whose parts these hashes don't tell. `cuts`: parts the game draws in two since (`cut_parts`). `slots`: the texture slots updates moved.
struct RawFile { current_version: String, generated: String, sources: Vec<Source>, versions: Vec<RawBlock>, counts: HashMap<String, u32>, counts_since: String, counts_tool: String, cuts: Vec<Cut>, slots: Vec<SlotMove>, minor: Minor }

/// An update cut this part in two: the game draws the rest of it by itself, under a hash of its own.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(default)]
struct Cut { character: String, part: String, rest: String }

/// When a mod is only a little out of date: at most `percent` of its hashes are old, and with `textures` no mesh is among
/// them. Players of such mods hardly notice (docs/fixers.md, "A little out of date").
#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(default)]
struct Minor { percent: usize, textures: bool }

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawBlock { version: String, source: String, hashes: Vec<RawPair>, rules: Vec<Value> }

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
/// `unconfirmed`: a pair nothing backs up (its version was guessed from a commit date and no fixer script has it, or a
/// texture slot moved). It stays in the data as a record but is never swapped or counted as broken, since a wrong
/// swap stops a mod loading. `wrong`: one of those that mods disprove, so a mod gachamod changed by it gets its old hash offered
/// back. `after`: a later update than the block's ended the old hash. `uses` and `by` are what the pair rests on (docs/fixers.md, "The
/// mod survey"); the test below holds every pair against them. `bones`: only the blend changed, so the bones can have new numbers, and
/// new hashes alone would bend the mod. "no": nobody listed them, so the hash stays. "maybe": mods get by with the new hash as far
/// as anybody said, so it is a possible fix. "same": looked at, and the numbers are what they were.
struct RawPair {
    old: String, new: String, character: String, part: String, kind: String, also: Vec<String>, current: bool, unconfirmed: bool, wrong: bool, after: String, bones: String,
    #[cfg(test)] uses: Option<[u32; 2]>,
    #[cfg(test)] by: u32,
}

/// One `old -> new` pair. `rank` orders the versions: chains only move to later ones, so a hash that came back in a
/// later version can't loop.
#[derive(Debug, Clone)]
/// `sure`: its block's source has a `reviewed` note. `reviewed`: that, and its bones are no open question. `held`: the part's bones have new numbers that nobody listed.
/// `credit`: the source to name beside a fix by it, by its place in the list.
/// `off`: gachamod's fix for this update broke mods (known_bad.rs).
struct Step { new: String, rank: usize, version: String, character: String, also: Vec<String>, part: String, kind: String, reviewed: bool, sure: bool, held: bool, off: bool, credit: Option<usize> }

/// A change that needs more than a hash swap, and how to spot a mod that needs it.
#[derive(Debug, Clone)]
struct Rule {
    character: String,
    /// Old hashes: a mod that has one needs this change.
    triggers: Vec<String>,
    /// Old `match_first_index` / `match_index_count` values for the rule's character (WW): (key prefix, values).
    lines: Option<(String, Vec<String>)>,
    version: String,
    tool: String,
    /// The model itself changed: a mod with a trigger hash needs remaking by its author.
    model: bool,
    /// Every outdated hash of this kind up to `rank` is a trigger ("position": the game stopped reading a part's position
    /// the way older mods hook it).
    of_kind: String,
    rank: usize,
}

struct Index {
    current_version: String,
    sources: Vec<Source>,
    steps: HashMap<String, Vec<Step>>,
    /// Hashes the newest table lists as live (ZZZ): never broken.
    current: HashSet<String>,
    /// Pairs that turned out wrong, by their old hash, and every hash a fix could have ended at over one of them.
    wrong: HashMap<String, Vec<String>>,
    wrong_ends: HashSet<String>,
    rules: Vec<Rule>,
    splits: Vec<Split>,
    pairs: u32,
    /// Index counts by hash, and the version the loader began to need them with its rank (empty for most games).
    counts: HashMap<String, u32>,
    counts_since: (usize, String),
    counts_tool: String,
    cuts: Vec<Cut>,
    slots: Vec<SlotMove>,
    minor: Minor,
    bad: known_bad::Game,
}

/// What GitHub said about a game after this version came out.
#[derive(Default)]
struct Newer { hashes: Option<remote::Game>, rules: Option<rules::Game>, bad: known_bad::Game }

fn hex8(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches("0x").to_ascii_lowercase();
    (s.len() == 8 && s.chars().all(|c| c.is_ascii_hexdigit())).then_some(s)
}

fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    }
}

/// How a rule finds the mods that need its change: old hashes, old lines, or every old hash of a kind.
fn goes_by(r: &Value) -> (Vec<String>, Option<(String, Vec<String>)>, String) {
    let get = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    // `trigger_hash` says which mods need the change. `blend_hash` only says which buffer it rewrites, so it
    // is the trigger only for a rule that names nothing else (Belle's 1.1 remap names her position hash as
    // the buffer, and that hash stayed live until 3.0)
    let mut triggers: Vec<String> = strings(r.get("trigger_hash")).iter().filter_map(|h| hex8(h)).collect();
    if triggers.is_empty() {
        triggers = strings(r.get("blend_hash")).iter().filter_map(|h| hex8(h)).collect();
        if let Some(Value::Object(m)) = r.get("position_to_blend") { triggers.extend(m.keys().filter_map(|h| hex8(h))); }
    }
    // WW line value changes: only the index ranges with large old values, which can't be anything else
    let mut lines = None;
    let prefix = get("line_prefix");
    if matches!(prefix.as_str(), "match_first_index" | "match_index_count") {
        let olds: Vec<String> = r.get("replacements").and_then(Value::as_array).into_iter().flatten()
            .flat_map(|x| strings(x.get("old"))).collect();
        if !olds.is_empty() && olds.iter().all(|o| o.parse::<u64>().is_ok_and(|n| n >= 1000)) { lines = Some((prefix, olds)); }
    }
    (triggers, lines, get("trigger_kind"))
}

impl Index {
    fn build(text: &str, newer: Newer) -> Index {
        let mut raw: RawFile = serde_json::from_str(text).unwrap_or_default();
        // the hashes after the rest: what they say is wrong or off counts for the pairs of the rules too
        if let Some(g) = newer.rules { rules::merge(&mut raw, g); }
        if let Some(g) = newer.hashes { remote::merge(&mut raw, g); }
        let bad = newer.bad;
        let checked: HashSet<String> = raw.sources.iter().filter(|s| !s.reviewed.trim().is_empty()).map(|s| s.id.clone()).collect();
        let named: HashMap<String, usize> = raw.sources.iter().enumerate().filter(|(_, s)| s.credit).map(|(n, s)| (s.id.clone(), n)).collect();
        // two sources can have the same pair
        let mut told: HashSet<(String, String)> = HashSet::new();
        let mut ranks: Vec<String> = Vec::new();
        let mut idx = Index {
            current_version: raw.current_version, sources: raw.sources, steps: HashMap::new(),
            current: HashSet::new(), wrong: HashMap::new(), wrong_ends: HashSet::new(), rules: Vec::new(), splits: Vec::new(), pairs: 0,
            counts: raw.counts.iter().filter_map(|(h, n)| Some((hex8(h)?, *n))).collect(), counts_since: (0, raw.counts_since.clone()),
            counts_tool: raw.counts_tool, cuts: raw.cuts, slots: raw.slots, minor: raw.minor, bad: Default::default(),
        };
        for b in &raw.versions {
            if !ranks.contains(&b.version) { ranks.push(b.version.clone()); }
        }
        idx.counts_since.0 = ranks.iter().position(|v| *v == raw.counts_since).unwrap_or(0);
        for b in raw.versions {
            let rank = ranks.iter().position(|v| *v == b.version).unwrap_or(0);
            let reviewed = checked.contains(&b.source);
            let credit = named.get(&b.source).copied();
            for p in b.hashes {
                let (Some(old), Some(new)) = (hex8(&p.old), hex8(&p.new)) else { continue };
                if old == new { continue; }
                if p.current { idx.current.insert(new.clone()); }
                if p.wrong { idx.wrong.entry(old).or_default().push(new); continue; }
                if p.unconfirmed { continue; }
                idx.pairs += u32::from(told.insert((old.clone(), new.clone())));
                idx.steps.entry(old).or_default().push(Step {
                    new, rank, version: if p.after.is_empty() { b.version.clone() } else { p.after }, character: p.character, also: p.also, part: p.part, kind: p.kind,
                    reviewed: reviewed && matches!(p.bones.as_str(), "" | "same"), sure: reviewed, held: p.bones == "no", credit, off: false,
                });
            }
            for r in b.rules {
                let get = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                if let Some(mut s) = r.get("split").and_then(Split::read) {
                    (s.character, s.version, s.rank, s.reviewed) = (get("character"), b.version.clone(), rank, (reviewed && r.get("unseen").is_none()) || !get("reviewed").is_empty());
                    (s.tool, s.credit) = (get("tool"), credit);
                    idx.splits.push(s);
                    continue;
                }
                let (triggers, lines, of_kind) = goes_by(&r);
                let model = get("kind") == "model_change";
                if triggers.is_empty() && lines.is_none() && of_kind.is_empty() { continue; }
                idx.rules.push(Rule { character: get("character"), triggers, lines, version: b.version.clone(), tool: get("tool"), model, of_kind, rank });
            }
        }
        for r in idx.rules.iter_mut().filter(|r| !r.of_kind.is_empty()) {
            r.triggers.extend(idx.steps.iter().filter(|(_, s)| s.iter().any(|s| s.kind == r.of_kind && s.rank <= r.rank)).map(|(h, _)| h.clone()));
        }
        let mut todo: Vec<String> = idx.wrong.values().flatten().cloned().collect();
        while let Some(h) = todo.pop() {
            todo.extend(idx.steps.get(&h).into_iter().flatten().map(|s| s.new.clone()).filter(|n| !idx.wrong_ends.contains(n)));
            idx.wrong_ends.insert(h);
        }
        // a trigger only counts when it is an old hash: a live one would flag every mod of that character
        let olds: HashSet<String> = idx.steps.keys().cloned().collect();
        // (a model change lists hashes the game dropped, which have no new hash to be the old one of)
        for r in idx.rules.iter_mut().filter(|r| !r.model) { r.triggers.retain(|h| olds.contains(h)); }
        idx.rules.retain(|r| !r.triggers.is_empty() || r.lines.is_some());
        if !bad.is_empty() {
            for s in idx.steps.values_mut().flatten() { s.off = bad.stops(&s.version, &s.character); }
            idx.slots.retain(|m| !bad.stops(&m.version, ""));
            idx.bad = bad;
        }
        idx
    }

    /// None: gachamod knows of no hash an update of this game changed.
    fn get(game: &str) -> Option<&'static Index> { DATA.iter().any(|(g, _)| *g == game).then(|| Index::of(game)) }

    /// A game without data has nothing in it but the mods that are known to do harm.
    fn of(game: &str) -> &'static Index {
        INDEXES.get(game, || {
            let Some((_, text)) = DATA.iter().find(|(g, _)| *g == game) else { return Index::build("{}", Newer { bad: known_bad::of(game), ..Default::default() }) };
            let made = serde_json::from_str::<RawFile>(text).map(|r| r.generated).unwrap_or_default();
            Index::build(text, Newer { hashes: remote::newer(game, &made), rules: rules::newer(game), bad: known_bad::of(game) })
        })
    }

    /// The fixer behind a link does more harm than good since a game update (known_bad.rs).
    fn harms(&self, url: &str) -> bool {
        let same = |s: &Source| !s.url.is_empty() && url.trim_end_matches('/').eq_ignore_ascii_case(s.url.trim_end_matches('/'));
        !self.bad.fixers.is_empty() && self.sources.iter().any(|s| same(s) && self.bad.fixers.iter().any(|f| f.fixer == s.id))
    }

    /// A fixer's name from its link: a known source's name, else the repository's ("ZZZ Mod Fixer"). The data may say
    /// more than the link ("<link> (--rendering-33)", "<link> and <link>"): the first link is the fixer.
    fn tool_link(&self, text: &str) -> ToolLink {
        let url = text.split_whitespace().find(|w| w.starts_with("https://") || w.starts_with("http://")).unwrap_or(text.trim());
        if let Some(s) = self.sources.iter().find(|s| !s.url.is_empty() && url.trim_end_matches('/').eq_ignore_ascii_case(s.url.trim_end_matches('/'))) {
            // without what the data adds in brackets ("(gui-version branch)")
            let plain = |s: &str| s.split(" (").next().unwrap_or_default().to_string();
            return ToolLink { name: plain(&s.name), url: url.into(), by: plain(&s.author), support: s.support.clone() };
        }
        let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let name = if url.contains("github.com/") && !last.is_empty() { last.replace(['-', '_'], " ") } else { "the fixer".into() };
        ToolLink { name, url: url.into(), ..Default::default() }
    }

    /// The sources to name beside a fix.
    fn named(&self, credits: &BTreeSet<usize>) -> Vec<ToolLink> { credits.iter().filter_map(|n| self.sources.get(*n)).map(|s| self.tool_link(&s.url)).collect() }

    /// A run of the fixer at `url` was checked on a real broken mod (its source has a `tested` note).
    fn tested(&self, url: &str) -> bool {
        self.sources.iter().any(|s| !s.url.is_empty() && !s.tested.trim().is_empty() && url.trim_end_matches('/').eq_ignore_ascii_case(s.url.trim_end_matches('/')))
    }
}

static INDEXES: crate::patches::Tables<Index> = crate::patches::Tables::new();

/// Build each index again the next time it's asked for, and what is made of them.
fn forget_indexes() {
    INDEXES.forget();
    crate::remote_characters::forget_tables();
}

/// As if nothing had ever come from GitHub.
#[cfg(test)]
pub(crate) fn forget_all() { remote::forget(); rules::forget(); known_bad::forget(); crate::remote_characters::forget(); forget_indexes(); }
#[cfg(test)]
pub(crate) fn forget_tables() { forget_indexes(); }

/// Whether gachamod may run this fixer: `Err` says why not (known_bad.rs). `tool_id`: its number on GameBanana, `source`: its link elsewhere.
pub(crate) fn may_run(game: &str, tool: &str, tool_id: u64, source: &str) -> Result<()> {
    let harms = |url: &str| Index::get(game).is_some_and(|i| i.harms(url));
    if harms(source) || tool_id > 0 && harms(&format!("https://gamebanana.com/tools/{tool_id}")) { return Err(Error::Invalid(harm(tool))); }
    Ok(())
}
fn harm(tool: &str) -> String { format!("{tool} breaks mods right now, so gachamod doesn't run it") }

/// Every hash an update of the game replaced, with the one it became (live/who.rs: a character keeps their hashes).
pub(crate) fn became(game: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    Index::get(game).into_iter().flat_map(|i| i.steps.iter().flat_map(|(old, s)| s.iter().map(|s| (old.as_str(), s.new.as_str()))))
}

/// How many indices the game draws a part with, by its hash, in a game whose loader looks at no section without that number
/// (Endfield: `match_index_count`).
pub(crate) fn drawn_with(game: &str, hash: &str) -> Option<u32> { Index::get(game)?.counts.get(hash).copied() }

// ── matching a mod ──

/// Which roster character a data name means ("Ellen Campus", "AemeathMecha"), cached per scan.
struct Who<'a> { m: &'a Matcher, cache: HashMap<String, Option<String>> }

impl<'a> Who<'a> {
    fn new(m: &'a Matcher) -> Self { Who { m, cache: HashMap::new() } }
    fn of(&mut self, name: &str) -> Option<String> {
        if let Some(c) = self.cache.get(name) { return c.clone(); }
        let r = self.m.exact(name).or_else(|| self.m.best(&[name]));
        self.cache.insert(name.into(), r.clone());
        r
    }
    fn is(&mut self, data_name: &str, character: &str) -> bool {
        self.of(data_name).is_some_and(|c| c.eq_ignore_ascii_case(character))
    }
}

/// The first step of a chain a mod's hash is on, and where the chain ends. `reviewed`: every step on the way comes from
/// reviewed data. `credits`: the sources to name beside a swap by it. `last`: the update the chain ends with, by rank and version.
#[derive(Debug, Clone, Default)]
struct Hop { new: String, version: String, last: (usize, String), rank: usize, character: String, part: String, kind: String, reviewed: bool, sure: bool, credits: BTreeSet<usize> }

/// Where `h` ends up after every update the data knows, for a mod of `character` (None: unknown). None when it isn't
/// an outdated hash for this mod, or when the data can't say which way it went.
fn resolve(idx: &Index, h: &str, character: Option<&str>, who: &mut Who) -> Option<Hop> {
    if idx.current.contains(h) || !idx.steps.contains_key(h) { return None; }
    let mut ok = |s: &Step| match character {
        // a pair without a character is a mesh's that no other thing in the game shares (a weapon, an object)
        Some(c) => s.character.is_empty() || who.is(&s.character, c) || s.also.iter().any(|a| who.is(a, c)),
        // without a character only mesh hashes are safe: textures are shared and move differently per character, and a
        // draw hash is made from a buffer's size alone, so two models with as many vertices have the same one
        None => s.kind != "texture" && s.kind != "draw",
    };
    let mut seen: Vec<String> = vec![h.to_string()];
    let mut cur = h.to_string();
    let mut rank: Option<usize> = None;
    let mut first: Option<Hop> = None;
    let mut reviewed = true; let mut sure = true;
    let mut credits = BTreeSet::new();
    let mut last = (0, String::new());
    for _ in 0..64 {
        // the next update after the current one, from any hash on the chain so far (a newer source may map an earlier
        // hash straight to a later target: prefer that over stopping)
        let mut cands: Vec<(&String, &Step)> = Vec::new();
        for v in &seen {
            for s in idx.steps.get(v).into_iter().flatten() {
                if rank.is_none_or(|r| s.rank > r) && ok(s) { cands.push((v, s)); }
            }
        }
        let Some(low) = cands.iter().map(|(_, s)| s.rank).min() else { break };
        cands.retain(|(_, s)| s.rank == low);
        let mut targets: BTreeSet<&str> = cands.iter().map(|(_, s)| s.new.as_str()).collect();
        if targets.len() > 1 {
            // two answers for the same update: the one from the hash the chain is on now, if that settles it
            let here: BTreeSet<&str> = cands.iter().filter(|(v, _)| **v == cur).map(|(_, s)| s.new.as_str()).collect();
            if here.len() != 1 { return None; }
            targets = here;
        }
        let next = targets.into_iter().next()?.to_string();
        // several sources can say so: one that was checked is enough, and none may leave the bones open
        let says: Vec<&Step> = cands.iter().map(|(_, s)| *s).filter(|s| s.new == next).collect();
        let step = *says.first()?;
        first.get_or_insert_with(|| Hop { new: String::new(), version: step.version.clone(), rank: step.rank, character: step.character.clone(), part: step.part.clone(), kind: step.kind.clone(), reviewed: true, sure: true, ..Default::default() });
        reviewed &= says.iter().any(|s| s.reviewed) && !says.iter().any(|s| s.sure && !s.reviewed);
        sure &= says.iter().any(|s| s.sure);
        credits.extend(says.iter().filter_map(|s| s.credit));
        rank = Some(low);
        last = (low, step.version.clone());
        if !seen.contains(&next) { seen.push(next.clone()); }
        cur = next;
    }
    let mut hop = first?;
    if cur == h { return None; }
    hop.new = cur;
    (hop.reviewed, hop.sure, hop.credits, hop.last) = (reviewed, sure, credits, last);
    Some(hop)
}

/// The first update like that on the way from an old hash to today's: one that gave a part bones nobody has listed (`held`), or one
/// whose fix is off (`off`).
fn on_the_way<'a>(idx: &'a Index, h: &str, like: impl Fn(&Step) -> bool) -> Option<&'a Step> {
    let (mut todo, mut seen) = (vec![h], HashSet::new());
    while let Some(h) = todo.pop() {
        for s in idx.steps.get(h).into_iter().flatten() {
            if like(s) { return Some(s); }
            if seen.insert(s.new.as_str()) { todo.push(&s.new); }
        }
    }
    None
}

/// What is wrong with one mod folder: the swaps a fix makes (old -> hop) and the fixers it needs instead.
#[derive(Debug, Default)]
struct Check {
    swaps: Vec<(String, Hop)>,
    /// Swaps gachamod made by a pair that turned out wrong, and whether one moved a texture. The fix takes them back first, and
    /// `swaps` is what is left then.
    wrong: usize,
    wrong_texture: bool,
    needs: Vec<(String, ToolLink)>,
    since_rank: Option<(usize, String)>,
    needs_author: bool,
    /// Parts that get the index count the loader needs, and since which version it does.
    counts: usize,
    counts_since: String,
    /// Parts an update cut in two of which gachamod gave the mod only the one half (`lone_halves`).
    halves: usize,
    /// Parts nobody has seen the new hash of, out of how many.
    unknown: (usize, usize),
    /// No part names its index count: the mod is from before the loader asked for them.
    uncounted: bool,
    /// The mod puts its textures into slots an update moved.
    slots: Option<SlotMove>,
    /// The mod hangs on bones the model doesn't have now, and gachamod can bring it over.
    split: Option<Over>,
    /// How many hashes the mod has, when so few are old that it mostly shows right (`Minor`), or how many parts, when few of
    /// them lack their index count.
    minor: Option<usize>,
    /// The sources to name beside the fix, by their place in the data's list.
    credits: BTreeSet<usize>,
    /// The mod itself is known to do harm (known_bad.rs), in the player's words.
    harmful: Option<String>,
    /// The updates a change of the bones came with, and whose, for the fix's name (`name_of`).
    bones: Vec<(usize, String, String)>,
}

/// `moved`: gachamod changed the mod's hashes before without the rest. `copies`: old copies of its inis that load too.
/// `guess`: some of the new bones were worked out, not seen.
#[derive(Debug)]
struct Over { why: Vec<String>, moved: bool, copies: bool, reviewed: bool, guess: bool }

impl Check {
    /// Nothing known is wrong.
    fn clean(&self) -> bool { self.swaps.is_empty() && self.wrong == 0 && self.needs.is_empty() && self.counts == 0 && self.halves == 0 && self.slots.is_none() && self.split.is_none() }
}

/// Everything known about a mod of the library. When its file was uploaded says which texture slots it was made for.
fn check_mod(idx: &Index, m: &ModEntry, who: &mut Who) -> Check {
    let dir = Path::new(&m.path);
    let mut c = check_dir(idx, dir, m.character.as_deref(), who);
    if !idx.slots.is_empty() && c.needs.is_empty() { c.slots = slots_of(idx, dir, m.source.as_ref().and_then(|s| s.remote_updated), &c); }
    match idx.bad.about(m.source.as_ref()) {
        // what a wrong pair did to it is still taken back
        Some(known_bad::About::Leave) => c = Check { wrong: c.wrong, wrong_texture: c.wrong_texture, ..Default::default() },
        Some(known_bad::About::Harmful(why)) => {
            c = Check { wrong: c.wrong, wrong_texture: c.wrong_texture, needs: vec![(why.clone(), ToolLink::default())], needs_author: true, harmful: Some(why), ..Default::default() };
        }
        None => {}
    }
    c
}

fn slots_of(idx: &Index, dir: &Path, uploaded: Option<i64>, c: &Check) -> Option<SlotMove> {
    // a mod without index counts is from before the first update that moved them, whatever its date says
    let mv = if c.uncounted { idx.slots.first() } else { idx.slots.iter().find(|m| uploaded.is_some_and(|t| (m.after..m.before).contains(&t))) }?;
    slots::needs(&docs_of(idx, dir).0.into_iter().map(|(.., d)| d).collect::<Vec<_>>(), mv).then(|| mv.clone())
}

/// A mod's inis, each with its path from the mod's folder, its place on disk, its bytes and its lines. In the lines, what a fix
/// did by a wrong pair is taken back already: how many times that was, and how often with a texture.
#[allow(clippy::type_complexity)]
fn docs_of(idx: &Index, dir: &Path) -> (Vec<(String, PathBuf, Vec<u8>, crate::keys::Doc)>, (usize, usize)) {
    let mut wrong = (0, 0);
    let docs = crate::ini::mod_inis(dir).into_iter().filter_map(|(abs, rel)| {
        let raw = std::fs::read(&abs).ok()?;
        let mut doc = crate::keys::Doc::from_bytes(&raw);
        let (n, textures) = takeback::put_back(idx, &mut doc);
        wrong = (wrong.0 + n, wrong.1 + textures);
        Some((rel, abs, raw, doc))
    }).collect();
    (docs, wrong)
}

/// The updates that gave this mod's parts other bones, if its hashes say so. `fixed`: gachamod changed hashes in it before.
fn splits_of<'a>(idx: &'a Index, has: &HashSet<&str>, fixed: bool, character: Option<&str>, who: &mut Who) -> Vec<&'a Split> {
    idx.splits.iter().filter(|s| s.touches(has, fixed) && character.is_none_or(|ch| who.is(&s.character, ch))).collect()
}

/// A mod's inis after one or more of those updates, with what each needed.
struct Brought { outcomes: Vec<Outcome>, copies: Vec<String>, docs: Vec<(String, crate::keys::Doc)> }

/// Bring a mod over, in all inis but the old copies the loader reads too: those would go on drawing the old model.
fn bring_over(idx: &Index, splits: &[&Split], dir: &Path) -> Brought {
    let copies = crate::ini::old_copies_in(dir);
    let (rels, mut docs): (Vec<String>, Vec<_>) = docs_of(idx, dir).0.into_iter().filter(|(rel, ..)| !copies.contains(rel)).map(|(rel, .., doc)| (rel, doc)).unzip();
    let paths: Vec<&str> = rels.iter().map(String::as_str).collect();
    let outcomes = splits.iter().map(|s| s.repair(dir, &paths, &mut docs)).collect();
    Brought { outcomes, copies, docs: rels.into_iter().zip(docs).collect() }
}

fn check_dir(idx: &Index, dir: &Path, character: Option<&str>, who: &mut Who) -> Check {
    let facts = crate::ini::quick_facts(dir);
    let mut c = Check::default();
    let mut hashes = facts.hashes;
    if facts.fixed && hashes.iter().any(|h| idx.wrong_ends.contains(h)) {
        let (docs, (wrong, textures)) = docs_of(idx, dir);
        (c.wrong, c.wrong_texture) = (wrong, textures > 0);
        // what is outdated is asked of the mod as it was
        if wrong > 0 { hashes = docs.iter().flat_map(|(.., d)| part_sections(d)).map(|p| p.hash).collect::<BTreeSet<_>>().into_iter().collect(); }
    }
    let has: HashSet<&str> = hashes.iter().map(String::as_str).collect();
    for h in &hashes {
        // a mod that already has the new hash was fixed by adding a section (the GI 4.1 fix does that): the old one
        // left beside it is harmless, and swapping it would make two sections for one hash
        if let Some(hop) = resolve(idx, h, character, who).filter(|hop| !has.contains(hop.new.as_str())) { c.swaps.push((h.clone(), hop)); }
    }
    // and one that got a section for every update until some time has several old hashes of one part: the newest is the one that
    // stopped working, and the others stay what they are
    let mut newest: HashMap<String, usize> = HashMap::new();
    for (_, hop) in &c.swaps { let r = newest.entry(hop.new.clone()).or_insert(hop.rank); *r = (*r).max(hop.rank); }
    c.swaps.retain(|(_, hop)| hop.rank == newest[&hop.new]);
    let mut texts: Option<Vec<String>> = None;
    for r in &idx.rules {
        let mut half = false;
        let hit = if r.model {
            // a hash of the old model, in a mod of that character (or of nobody known)
            r.triggers.iter().any(|t| has.contains(t.as_str())) && character.is_none_or(|ch| who.is(&r.character, ch))
        } else if !r.triggers.is_empty() {
            // the trigger is an old hash of this mod's character, and the mod doesn't have its new hash yet
            let swap = c.swaps.iter().any(|(h, _)| r.triggers.contains(h));
            // or gachamod swapped that hash before this rule was known, and the mod lacks the rest of the change
            half = !swap && facts.fixed && r.of_kind.is_empty() && character.is_some_and(|ch| who.is(&r.character, ch))
                && texts.get_or_insert_with(|| ini_texts(dir)).iter().any(|t| swap_notes(t).any(|h| r.triggers.contains(&h)));
            swap || half
        } else if let (Some((prefix, olds)), Some(ch)) = (&r.lines, character) {
            who.is(&r.character, ch) && texts.get_or_insert_with(|| ini_texts(dir)).iter().any(|t| has_line(t, prefix, olds))
        } else { false };
        if !hit { continue; }
        let tool = idx.tool_link(&r.tool);
        let who_s = if r.character.is_empty() || r.character.starts_with("all") || r.character.starts_with("see ") { String::new() } else { format!("{}'s ", r.character) };
        let why = if r.model {
            c.needs_author = true;
            format!("The {} update changed {}model, so this mod needs an update from the author", r.version, if who_s.is_empty() { "the ".into() } else { who_s })
        } else {
            may_repair(&tool.name, who_s.trim_end_matches("'s "), &r.version)
        };
        if c.needs.iter().any(|(w, _)| *w == why) { continue; }
        // the model change goes first: it is why nothing else will fix the mod
        if r.model { c.needs.insert(0, (why, tool)); } else { c.needs.push((why, tool)); }
        if half { c.needs.push((HALF.into(), ToolLink::default())); }
    }
    if !idx.counts.is_empty() { check_counts(idx, dir, &mut c); }
    // another fixer's change goes first
    let splits = if c.needs.is_empty() { splits_of(idx, &has, facts.fixed, character, who) } else { Vec::new() };
    if !splits.is_empty() {
        let b = bring_over(idx, &splits, dir);
        let mut over = Over { why: Vec::new(), moved: false, copies: !b.copies.is_empty(), reviewed: true, guess: false };
        let mut stuck: Vec<&Split> = Vec::new();
        let is_off = |s: &Split| idx.bad.stops(&s.version, &s.character);
        for (s, out) in splits.iter().zip(&b.outcomes).filter(|(_, o)| **o != Outcome::Fine) {
            // the hashes change with the bones they stand for, never alone
            c.swaps.retain(|(h, _)| !s.is_old(h));
            if c.since_rank.as_ref().is_none_or(|(r, _)| s.rank < *r) { c.since_rank = Some((s.rank, s.version.clone())); }
            over.why.push(format!("Made for {} before game version {}. {}", s.character, s.version, s.what));
            over.reviewed &= s.reviewed;
            match out { Outcome::Done(m) if !is_off(s) => { over.moved |= m.moved; over.guess |= m.guess; } _ => stuck.push(s) }
            c.credits.extend(s.credit);
            c.bones.push((s.rank, s.version.clone(), s.character.clone()));
        }
        if stuck.iter().any(|s| is_off(s)) {
            c.needs.extend(over.why.into_iter().map(|w| (w, ToolLink::default())));
            c.needs.extend(stuck.iter().filter(|s| is_off(s)).map(|s| (switched_off(&s.version), ToolLink::default())));
        } else if !stuck.is_empty() && stuck.iter().all(|s| s.only_numbers() && s.tool.starts_with("http")) {
            // the fixer the numbers come from gives them to every blend beside the ini, whatever the mod does with it
            c.needs.extend(stuck.iter().map(|s| { let tool = idx.tool_link(&s.tool); (may_repair(&tool.name, &s.character, &s.version), tool) }));
            if facts.fixed && ini_texts(dir).iter().any(|t| swap_notes(t).any(|h| stuck.iter().any(|s| s.is_old(&h)))) { c.needs.push((HALF.into(), ToolLink::default())); }
        } else if !stuck.is_empty() {
            c.needs_author = true;
            over.why.push("gachamod can't bring this mod to the new model, so it needs an update from the author".into());
            c.needs.extend(over.why.into_iter().map(|w| (w, ToolLink::default())));
        } else if !over.why.is_empty() { c.split = Some(over); }
    }
    if c.needs.is_empty() {
        let part = |s: &Step| {
            let p = s.part.split_whitespace().filter(|w| !matches!(*w, "Blend" | "VB" | "blend_vb" | "component0")).collect::<Vec<_>>().join(" ").to_lowercase();
            if p.is_empty() { "model".to_string() } else { p }
        };
        let why: BTreeSet<String> = c.swaps.iter().filter_map(|(h, _)| on_the_way(idx, h, |s| s.held)).map(|s| format!("{}'s {} hangs on other bones since {}, so the mod looks bent in game, and gachamod doesn't know the new bones yet", s.character, part(s), s.version)).collect();
        if !why.is_empty() {
            (c.split, c.needs_author) = (None, true);
            c.needs.extend(why.into_iter().map(|w| (w, ToolLink::default())));
        }
    }
    if c.needs.is_empty() {
        let off: BTreeSet<String> = c.swaps.iter().filter_map(|(h, _)| on_the_way(idx, h, |s| s.off)).map(|s| switched_off(&s.version)).collect();
        if !off.is_empty() {
            c.split = None;
            c.needs.extend(off.into_iter().map(|w| (w, ToolLink::default())));
        }
    }
    c.credits.extend(c.swaps.iter().flat_map(|(_, h)| &h.credits));
    for (_, hop) in &c.swaps {
        if c.since_rank.as_ref().is_none_or(|(r, _)| hop.rank < *r) { c.since_rank = Some((hop.rank, hop.version.clone())); }
    }
    if c.since_rank.is_none() && c.counts + c.halves > 0 { c.since_rank = Some(idx.counts_since.clone()); }
    let few = !c.swaps.is_empty() && c.wrong == 0 && c.swaps.len() * 100 <= idx.minor.percent * hashes.len();
    if few && c.needs.is_empty() && c.counts + c.halves == 0 && c.split.is_none() && (!idx.minor.textures || c.swaps.iter().all(|(_, h)| h.kind == "texture")) { c.minor = Some(hashes.len()); }
    c
}

/// The index counts a mod's parts lack. A mod where no part has one is from before the loader asked for them: nothing of
/// it loads. When fewer than half of its parts can be told by their hash, the fixer for that update has to do it.
fn check_counts(idx: &Index, dir: &Path, c: &mut Check) {
    let plan = plan_of(&c.swaps);
    let (mut parts, mut named, mut known, mut lacking) = (0, 0, 0, 0);
    let docs: Vec<crate::keys::Doc> = docs_of(idx, dir).0.into_iter().map(|(.., doc)| doc).collect();
    for doc in &docs {
        for p in part_sections(doc).iter().filter(|p| p.mesh) {
            parts += 1;
            named += usize::from(p.count.is_some());
            let has = idx.counts.contains_key(plan.get(p.hash.as_str()).map_or(p.hash.as_str(), |h| h.new.as_str()));
            known += usize::from(has);
            lacking += usize::from(has && p.count.is_none() && p.whole);
        }
    }
    c.counts_since = idx.counts_since.1.clone();
    c.halves = lone_halves(&docs, idx).iter().map(|(n, line, _)| (n, line)).collect::<HashSet<_>>().len();
    c.uncounted = named == 0 && parts > 0;
    if named == 0 && known * 2 < parts {
        let tool = idx.tool_link(&idx.counts_tool);
        c.needs.insert(0, (may_repair(&tool.name, "", &c.counts_since), tool));
        c.since_rank = Some(idx.counts_since.clone());
        return;
    }
    c.counts = lacking;
    if named == 0 { c.unknown = (parts - known, parts); }
    // one forgotten part among many: the rest of the mod shows
    if c.swaps.is_empty() && c.halves == 0 && lacking > 0 && lacking * 4 < parts { c.minor = Some(parts); }
}

/// A `[TextureOverride]` section's lines that say what it matches.
struct PartSection {
    hash_line: usize,
    hash: String,
    /// The `match_index_count` line and its value.
    count: Option<(usize, String)>,
    /// It stands for the whole part, not a range that starts further in.
    whole: bool,
    /// It draws, skips or replaces a mesh. A section that only swaps a texture (`this =`) needs no index count.
    mesh: bool,
}

fn part_sections(doc: &crate::keys::Doc) -> Vec<PartSection> {
    let mut out: Vec<PartSection> = Vec::new();
    let mut open = false;
    let mut texture = false;
    let mut cur: Option<PartSection> = None;
    let mut close = |cur: &mut Option<PartSection>, texture: bool| if let Some(mut p) = cur.take() { p.mesh &= !texture; out.push(p); };
    for (i, line) in doc.lines.iter().enumerate() {
        if let Some(h) = crate::keys::header_name(line) {
            close(&mut cur, texture);
            open = h.to_ascii_lowercase().starts_with("textureoverride");
            texture = false;
            continue;
        }
        if !open { continue; }
        let Some((k, v)) = crate::keys::kv(line) else { continue };
        if k == "hash" {
            if cur.is_none() { cur = hex8(v).map(|hash| PartSection { hash_line: i, hash, count: None, whole: true, mesh: false }); }
            continue;
        }
        texture |= k == "this";
        let Some(p) = cur.as_mut() else { continue };
        match k.as_str() {
            "match_index_count" | "match_vertex_count" => p.count = Some((i, v.to_string())),
            "match_first_index" => p.whole = v == "0",
            _ => p.mesh |= matches!(k.as_str(), "ib" | "handling") || k.starts_with("vb") || k.starts_with("draw") || (k == "run" && v.to_ascii_lowercase().contains("draw")),
        }
    }
    close(&mut cur, texture);
    out
}

/// A line that does something, or one of the fences switching in game puts around those (live.rs). Any other comment at the end of
/// a section belongs to what comes next.
fn own_line(line: &str) -> bool { let l = line.trim(); !l.is_empty() && (!l.starts_with(';') || l.starts_with("; gachamod:")) }

fn plan_of(swaps: &[(String, Hop)]) -> HashMap<&str, &Hop> { swaps.iter().map(|(o, h)| (o.as_str(), h)).collect() }

fn ini_texts(dir: &Path) -> Vec<String> {
    crate::ini::mod_inis(dir).into_iter()
        .filter(|(p, _)| std::fs::metadata(p).is_ok_and(|m| m.len() < 4 * 1024 * 1024))
        .filter_map(|(p, _)| std::fs::read(p).ok().map(|b| crate::ini::decode(&b)))
        .collect()
}

/// What is known against a mod of a game that has no list of fixes (.pak mods, Honkai Impact 3rd), for the problems of its files.
pub(crate) fn known_harm(game: &str, source: Option<&crate::model::ModSource>) -> Option<String> {
    if DATA.iter().any(|(g, _)| *g == game) { return None; }
    match Index::of(game).bad.about(source)? { known_bad::About::Harmful(why) => Some(why), known_bad::About::Leave => None }
}

/// What a mod needs that only a fixer from the community does.
fn may_repair(tool: &str, character: &str, version: &str) -> String {
    if character.is_empty() { format!("A free program, {tool}, may repair it for the {version} change") } else { format!("A free program, {tool}, may repair it for {character}'s {version} change") }
}

/// The mod waits for the next data: nothing it needs is known to be right.
fn switched_off(version: &str) -> String { format!("gachamod's fix for {version} broke mods, so it's off for now") }

const HALF: &str = "An earlier gachamod fix changed only the hashes, so parts of this mod hang in the wrong place or are missing";

/// The old hashes in the comments gachamod left where it swapped only them.
fn swap_notes(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines().filter(|l| l.contains(MARK) && !l.contains(split::BONES)).filter_map(|l| hex8(l.trim().trim_start_matches([';', ' ']).strip_prefix("hash = ")?.get(..8)?))
}

/// Whose tables a fix went by, from the old hashes it left in the comments of these inis.
fn went_by(idx: &Index, texts: &[String], character: Option<&str>, who: &mut Who) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    if !idx.sources.iter().any(|s| s.credit) { return out; }
    let olds: BTreeSet<(String, bool)> = texts.iter().flat_map(|t| t.lines()).filter(|l| l.contains(MARK))
        .filter_map(|l| Some((takeback::was(l)?, l.contains(split::BONES)))).collect();
    for (old, bones) in olds {
        if bones { out.extend(idx.splits.iter().filter(|s| s.is_old(&old)).filter_map(|s| s.credit)); }
        else if let Some(hop) = resolve(idx, &old, character, who) { out.extend(hop.credits); }
    }
    out
}

/// A live `<prefix>... = <one of olds>` line.
fn has_line(text: &str, prefix: &str, olds: &[String]) -> bool {
    text.lines().any(|l| {
        let t = l.trim();
        if t.starts_with(';') { return false; }
        let Some((k, v)) = t.split_once('=') else { return false };
        k.trim().to_ascii_lowercase().starts_with(prefix) && olds.iter().any(|o| o == v.trim())
    })
}

fn reasons(c: &Check) -> Vec<String> {
    if let (Some(all), Some((_, since))) = (c.minor, &c.since_rank) {
        let n = c.swaps.len();
        if n == 0 { return vec![if c.counts == 1 { format!("1 of the mod's {all} parts doesn't show, because the loader needs an index count for it since {since}") } else { format!("{} of the mod's {all} parts don't show, because the loader needs an index count for them since {since}", c.counts) }]; }
        return vec![format!("{n} of the mod's {all} hashes {} from before {since}, so a small part might not show", if n == 1 { "is" } else { "are" })];
    }
    // what the player sees of it. A moved texture lands on one that other characters use too
    let mut out: Vec<String> = match (c.wrong, c.wrong_texture) {
        (0, _) => Vec::new(),
        (_, true) => vec!["An earlier gachamod fix went wrong here. While this mod is on, light and colors on other characters can look off".into()],
        _ => vec!["An earlier gachamod fix went wrong here. Parts of this mod can be missing or look broken".into()],
    };
    out.extend(c.needs.iter().map(|(w, _)| w.clone()));
    if let Some(s) = &c.split {
        out.extend(s.why.iter().cloned());
        if s.moved { out.push(HALF.into()); }
        if s.copies { out.push("Old copies of the mod's .ini load too, so parts get drawn twice. The fix turns them off".into()); }
        if s.guess { out.push("Some small parts may still be off after the fix".into()); }
    }
    // the old hashes of one update in one line: an update can change every part of a character
    let mut same: Vec<(&str, &str, usize, Vec<&str>)> = Vec::new();
    for (_, hop) in &c.swaps {
        let at = same.iter().position(|(ch, v, ..)| *ch == hop.character && *v == hop.version).unwrap_or_else(|| { same.push((&hop.character, &hop.version, 0, Vec::new())); same.len() - 1 });
        same[at].2 += 1;
        if !hop.part.is_empty() && !same[at].3.contains(&hop.part.as_str()) { same[at].3.push(&hop.part); }
    }
    for (who, version, n, parts) in same {
        out.push(match (who.is_empty(), n, parts.as_slice()) {
            (true, 1, _) => format!("The mod still points to a part from before {version}, so that part doesn't show (hash)"),
            (true, ..) => format!("The mod still points to {n} parts from before {version}, so those parts don't show (hashes)"),
            (false, 1..=4, [part]) => format!("The mod still points to {who}'s old {part} from before {version}, so that part doesn't show (hash)"),
            (false, 1..=4, [_, _, ..]) => format!("The mod still points to {who}'s old {} from before {version}, so those parts don't show (hashes)", crate::ini::oxford(&parts, 4)),
            (false, 1, _) => format!("The mod still points to an old part of {who} from before {version}, so that part doesn't show (hash)"),
            (false, ..) => format!("The mod still points to {n} old parts of {who} from before {version}, so those parts don't show (hashes)"),
        });
    }
    if c.swaps.is_empty() && c.counts > 0 { out.push(format!("Nothing of the mod shows, because the loader needs index counts since {}", c.counts_since)); }
    if c.halves > 0 { out.push(if c.halves == 1 { format!("The game draws one part of the mod in two pieces since {}, and gachamod's earlier fix only brought over one of them, so the original shows through", c.counts_since) } else { format!("The game draws {} parts of the mod in two pieces each since {}, and gachamod's earlier fix only brought over one of them, so the original shows through", c.halves, c.counts_since) }); }
    if c.unknown.0 > 0 && !out.is_empty() {
        out.push(format!("{} of the {} parts can't be brought up to date, so those stay as the game draws them", c.unknown.0, c.unknown.1));
    }
    if let Some(mv) = &c.slots { out.push(format!("The mod's textures go where the game had them before {}, so the colors come out wrong", mv.version)); }
    out
}

fn health_of(idx: &Index, m: &ModEntry, c: &Check, fixed: bool, tried: &HashMap<String, Tried>) -> Option<ModHealth> {
    let since = c.since_rank.as_ref().map(|(_, v)| v.clone()).or_else(|| c.slots.as_ref().map(|m| m.version.clone()));
    let base = ModHealth {
        mod_id: m.id.clone(), name: m.name.clone(), enabled: m.enabled, reasons: reasons(c), since, swaps: if c.split.is_some() { 0 } else { c.swaps.len() as u32 }, wrong: c.wrong as u32,
        needs_author: c.needs_author, tried: tried.get(&m.id).cloned(), credits: idx.named(&c.credits),
        ..Default::default()
    };
    // the fixer to try: the first one a rule links to
    if !c.needs.is_empty() && c.wrong == 0 {
        let (tool, harmful): (Vec<&ToolLink>, Vec<&ToolLink>) = c.needs.iter().map(|(_, t)| t).filter(|t| t.url.starts_with("http")).partition(|t| !idx.harms(&t.url));
        let tool = tool.first().map(|t| (*t).clone());
        let mut base = base;
        if let Some(t) = harmful.first().filter(|_| tool.is_none()) { base.reasons.push(harm(&t.name)); }
        let reviewed = tool.as_ref().is_some_and(|t| idx.tested(&t.url));
        return Some(ModHealth { status: "unfixable".into(), tool, reviewed, ..base });
    }
    if !c.clean() {
        let whole = c.slots.is_none() && c.split.as_ref().is_none_or(|s| s.reviewed && !s.guess);
        return Some(ModHealth {
            status: if c.minor.is_some() && c.slots.is_none() { "partly" } else { "broken" }.into(),
            reviewed: whole && c.swaps.iter().all(|(_, h)| h.reviewed), auto: whole && c.swaps.iter().all(|(_, h)| h.sure), ..base
        });
    }
    fixed.then(|| ModHealth { status: "fixed".into(), reasons: vec!["gachamod swapped the outdated hashes".into()], tried: None, ..base })
}

/// A fix's name for what players say about it (votes.rs): the fixer without its file, or the updates gachamod's own brings the mod over
/// and whose parts they changed.
fn name_of(game: &str, idx: &Index, c: &Check) -> Option<String> {
    if !c.needs.is_empty() && c.wrong == 0 {
        let link = c.needs.iter().map(|(_, t)| t).find(|t| t.url.starts_with("http") && !idx.harms(&t.url))?;
        return fixer_name(game, &link.url, 0);
    }
    let one = |rank: usize, v: &str, who: &str| ((rank, v.to_string()), (rank, v.to_string()), who.to_string());
    let mut spans: Vec<_> = c.swaps.iter().map(|(_, h)| ((h.rank, h.version.clone()), h.last.clone(), h.character.clone())).chain(c.bones.iter().map(|(r, v, who)| one(*r, v, who))).collect();
    if c.counts + c.halves > 0 { spans.push(one(idx.counts_since.0, &idx.counts_since.1, "")); }
    if spans.is_empty() { spans.extend(c.slots.iter().map(|m| one(0, &m.version, ""))); }
    if spans.is_empty() { return (c.wrong > 0).then(|| format!("{game}/taken-back")); }
    let (from, to) = (spans.iter().map(|s| &s.0).min()?, spans.iter().map(|s| &s.1).max()?);
    let who = spans.iter().filter(|s| !s.2.is_empty()).min().map(|s| crate::aliases::norm(&s.2)).unwrap_or_else(|| "all".into());
    Some(if from.1 == to.1 { format!("{game}/{}/{who}", from.1) } else { format!("{game}/{}-{}/{who}", from.1, to.1) })
}

/// A fixer's name there, from its link or its number on GameBanana: by the source the fix data has it under.
pub(crate) fn fixer_name(game: &str, link: &str, tool_id: u64) -> Option<String> {
    let page = if link.is_empty() && tool_id > 0 { format!("https://gamebanana.com/tools/{tool_id}") } else { link.to_string() };
    let source = Index::get(game)?.sources.iter().find(|s| !s.url.is_empty() && page.trim_end_matches('/').eq_ignore_ascii_case(s.url.trim_end_matches('/')))?;
    Some(format!("{game}/fixer/{}", source.id))
}

/// `health_of` with what players say about the fix. One that didn't work for most of them is only a possible fix, whoever checked it.
fn judged(game: &str, idx: &Index, m: &ModEntry, c: &Check, fixed: bool, tried: &HashMap<String, Tried>) -> Option<ModHealth> {
    let mut h = health_of(idx, m, c, fixed, tried)?;
    if h.status == "fixed" { return Some(h); }
    let page = crate::votes::page_of(m.source.as_ref());
    h.votes = name_of(game, idx, c).and_then(|n| if h.tool.is_some() { crate::votes::about_fixer(&n, page) } else { crate::votes::about(&n, page) });
    if h.votes.is_some_and(|v| v.fails) { (h.reviewed, h.auto) = (false, false); }
    Some(h)
}

fn matcher(game: &str, mods: &[ModEntry]) -> Matcher {
    let roster: Vec<String> = mods.iter().filter_map(|m| m.character.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    Matcher::new(game, &roster)
}

fn fixed_key(game: &str) -> String { format!("fixes.fixed.{game}") }
fn tried_key(game: &str) -> String { format!("fixes.tried.{game}") }

/// Remember that a fixer ran on a mod and how many files it changed. Health shows it for as long as the mod stays
/// broken, so "the fixer did nothing here" is still said after the toast is gone.
pub fn note_attempt(db: &Db, game: &str, mod_id: &str, tool: &str, changed: usize) -> Result<()> {
    let mut all: HashMap<String, Tried> = db.setting_json(&tried_key(game))?.unwrap_or_default();
    if all.len() > 2000 {
        // drop the older half
        let mut ats: Vec<i64> = all.values().map(|t| t.at).collect();
        ats.sort_unstable();
        let cut = ats[ats.len() / 2];
        all.retain(|_, t| t.at > cut);
    }
    all.insert(mod_id.into(), Tried { tool: tool.into(), at: crate::db::now(), changed: changed as u32 });
    db.set_setting_json(&tried_key(game), &all)
}

fn mods_of(db: &Db, game: &str) -> Result<Vec<ModEntry>> {
    match crate::library::list(db, game) { Ok(l) => Ok(l), Err(Error::Todo(_)) => Ok(Vec::new()), Err(e) => Err(e) }
}

// ── the API ──

/// The fixers and data the app has for a game.
pub fn info(game: &str) -> FixInfo {
    let Some(idx) = Index::get(game) else { return FixInfo { game: game.into(), ..Default::default() } };
    FixInfo { game: game.into(), current_version: idx.current_version.clone(), pairs: idx.pairs, sources: idx.sources.clone(), fixer: idx.sources.iter().find(|s| s.main && !idx.harms(&s.url)).map(|s| idx.tool_link(&s.url)), credits: idx.named(&(0..idx.sources.len()).filter(|&n| idx.sources[n].credit).collect()) }
}

/// Mods of a game (on or off) that a game update broke, or that gachamod fixed.
pub fn health(shared: &crate::db::Shared, game: &str) -> Result<Vec<ModHealth>> {
    let Some(idx) = Index::get(game) else { return Ok(vec![]) };
    // the database is held for the three reads only, not while every mod's inis are read
    let (mods, fixed, tried) = {
        let db = shared.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()))?;
        let fixed: HashSet<String> = db.setting_json::<Vec<String>>(&fixed_key(game))?.unwrap_or_default().into_iter().collect();
        let tried: HashMap<String, Tried> = db.setting_json(&tried_key(game))?.unwrap_or_default();
        (mods_of(&db, game)?, fixed, tried)
    };
    let mt = matcher(game, &mods);
    let mut who = Who::new(&mt);
    let mut out = Vec::new();
    for m in crate::progress::each(&mods) {
        let dir = Path::new(&m.path);
        if !dir.is_dir() { continue; }
        let mut c = check_mod(idx, m, &mut who);
        // "fixed" lasts while the swapped lines are there: an update from the author or an Undo takes them away
        let mut fixed = c.clean() && fixed.contains(&m.id);
        if fixed {
            let texts = ini_texts(dir);
            fixed = texts.iter().any(|t| t.contains(MARK));
            c.credits = went_by(idx, &texts, m.character.as_deref(), &mut who);
        }
        if let Some(h) = judged(game, idx, m, &c, fixed, &tried) { out.push(h); }
    }
    Ok(out)
}

/// Bring one mod folder up to date. Returns the backup, or None when there was nothing to change.
fn fix_dir(db: &Db, game: &str, m: &ModEntry, c: &Check, idx: &Index) -> Result<Option<Backup>> {
    if c.swaps.is_empty() && c.wrong == 0 && c.counts + c.halves == 0 && c.slots.is_none() && c.split.is_none() { return Ok(None); }
    let dir = PathBuf::from(&m.path);
    let plan = plan_of(&c.swaps);
    let (at, mut lines): (Vec<_>, Vec<_>) = docs_of(idx, &dir).0.into_iter().map(|(rel, abs, raw, doc)| ((rel, abs, raw), doc)).unzip();
    let mut given = HashSet::new();
    let (mut made, mut off) = (Vec::new(), Vec::new());
    let mut quiet = false;
    if c.split.is_some() {
        let facts = crate::ini::quick_facts(&dir);
        let has: HashSet<&str> = facts.hashes.iter().map(String::as_str).collect();
        let mt = matcher(game, std::slice::from_ref(m));
        let splits = splits_of(idx, &has, facts.fixed, m.character.as_deref(), &mut Who::new(&mt));
        quiet = splits.iter().any(|s| s.only_numbers());
        let b = bring_over(idx, &splits, &dir);
        for out in b.outcomes {
            match out { Outcome::Fine => {} Outcome::Done(m) => made.extend(m.files), Outcome::Stuck => return Err(Error::Invalid(format!("{} changed since the last check. Check again", m.name))) }
        }
        for (rel, doc) in b.docs { if let Some(n) = at.iter().position(|(r, ..)| *r == rel) { lines[n] = doc; } }
        let copies = b.copies;
        off = copies.into_iter().filter_map(|rel| { let from = dir.join(&rel); crate::ini::off_name(&from, &rel).map(|(to, new)| (from, to, rel, new)) }).collect();
    }
    // a mod only another fixer can bring up to date just gets back what was its own
    if c.needs.is_empty() {
        for (doc, (rel, ..)) in lines.iter_mut().zip(&at) {
            if off.iter().any(|(.., old, _)| old == rel) { continue; }
            swap_doc(doc, &plan, &idx.counts, &mut given);
        }
        cut_parts(&mut lines, idx);
        if let Some(mv) = &c.slots { slots::shift(&mut lines, mv); }
    }
    // the fixer for such a model looks for the old hashes anywhere in the text, comments too, and would give the bones new numbers a
    // second time. In two halves it doesn't find them
    if quiet {
        for l in lines.iter_mut().flat_map(|d| &mut d.lines) { if let Some(h) = takeback::was(l) { *l = l.replacen(&h, &format!("{} {}", &h[..4], &h[4..]), 1); } }
    }
    let mut docs: Vec<(String, PathBuf, Vec<u8>, Vec<u8>)> = Vec::new();
    for ((rel, abs, raw), doc) in at.into_iter().zip(lines) {
        if doc == crate::keys::Doc::from_bytes(&raw) || off.iter().any(|(.., old, _)| *old == rel) { continue; }
        // text that can't be written back as it was (broken UTF-16, bad bytes after a BOM) stays as it is
        if !crate::keys::exact(&raw) { return Err(Error::Invalid(format!("{rel} has text gachamod can't keep exactly, so it left the file alone"))); }
        docs.push((rel, abs, raw, doc.to_bytes()));
    }
    if docs.is_empty() { return Ok(None); }
    let files: Vec<String> = docs.iter().map(|(r, ..)| r.clone()).chain(made.iter().map(|(r, _)| r.clone())).chain(off.iter().flat_map(|(_, _, a, b)| [a.clone(), b.clone()])).collect();
    let n = if c.split.is_some() { 0 } else { c.swaps.len() };
    let label = if c.wrong > 0 && (n == 0 || !c.needs.is_empty()) { format!("Took back the wrong fix in {}", m.name) }
        else if n == 0 { format!("Fixed {} for the game update", m.name) }
        else { format!("Fixed {} for the game update ({})", m.name, if n == 1 { "1 hash".into() } else { format!("{n} hashes") }) };
    let b = backups::take_fix(db, game, &m.id, &dir, &files, &label)?;
    // a file that can't be written (the game has it open) puts the ones already changed back, so the mod is never
    // left half swapped
    let writes: Vec<(&Path, &[u8], &[u8])> = docs.iter().map(|(_, abs, old, new)| (abs.as_path(), old.as_slice(), new.as_slice())).collect();
    // new buffers first: an ini never names a file that isn't there yet
    let done = made.iter().try_for_each(|(rel, bytes)| crate::xxmi::write_atomic(&dir.join(rel), bytes))
        .and_then(|()| crate::keys::write_all(&writes))
        .and_then(|()| crate::ini::rename_all(&off.iter().map(|(from, to, ..)| (from.clone(), to.clone())).collect::<Vec<_>>()));
    if let Err(e) = done {
        if c.split.is_some() { backups::take_back(db, b, &dir); } else { crate::keys::settle(db, b, &dir); }
        return Err(e);
    }
    Ok(Some(backups::known_as(db, b, name_of(game, idx, c))))
}

/// Replace live `hash = old` lines of TextureOverride sections, keeping each old line above as a comment, and give each
/// part the index count `counts` has for it: the old hash's own count changes with it, a missing one goes in below. A texture's
/// section stays, and gets a second one for the new hash below it: the game keeps some textures in two
/// sizes with a hash each, so the old one may still be in use. `given`: the new hashes that have such a section, over all files
/// of the mod (two old sizes can end at one hash).
/// Returns how many lines changed.
fn swap_doc(doc: &mut crate::keys::Doc, plan: &HashMap<&str, &Hop>, counts: &HashMap<String, u32>, given: &mut HashSet<String>) -> usize {
    // line -> the lines that take its place
    let mut edits: Vec<(usize, Vec<String>)> = Vec::new();
    let indent = |l: &str| l.chars().take_while(|c| c.is_whitespace()).collect::<String>();
    let mut in_override = false;
    let mut header = 0;
    for (i, line) in doc.lines.iter().enumerate() {
        if let Some(h) = crate::keys::header_name(line) { in_override = h.to_ascii_lowercase().starts_with("textureoverride"); header = i; continue; }
        if !in_override { continue; }
        let Some((k, v)) = crate::keys::kv(line) else { continue };
        if k != "hash" { continue; }
        let Some(old) = hex8(v) else { continue };
        let Some(hop) = plan.get(old.as_str()) else { continue };
        let end = (i + 1..doc.lines.len()).find(|&n| crate::keys::header_name(&doc.lines[n]).is_some()).unwrap_or(doc.lines.len());
        if let (true, Some(last)) = (hop.kind == "texture", (i..end).rev().find(|&n| own_line(&doc.lines[n]))) {
            if !given.insert(hop.new.clone()) { continue; }
            let name = crate::keys::header_name(&doc.lines[header]).unwrap_or_default();
            let mut second = vec![doc.lines[last].clone(), String::new(), format!("; the same texture for {} and later ({MARK})", hop.version), format!("[{name}_{}]", hop.new)];
            second.extend((header + 1..=last).map(|n| if n == i { crate::keys::with_value(line, &hop.new) } else { doc.lines[n].clone() }));
            edits.push((last, second));
            continue;
        }
        edits.push((i, vec![format!("{}; hash = {old} (before {}, {MARK})", indent(line), hop.version), crate::keys::with_value(line, &hop.new)]));
    }
    for p in if counts.is_empty() { Vec::new() } else { part_sections(doc) } {
        let hop = plan.get(p.hash.as_str());
        let Some(want) = counts.get(hop.map_or(p.hash.as_str(), |h| h.new.as_str())).filter(|_| p.mesh && p.whole) else { continue };
        match &p.count {
            None => {
                let line = &doc.lines[p.hash_line];
                let added = [format!("{}; how many indices the game draws this part with ({MARK})", indent(line)), format!("{}match_index_count = {want}", indent(line))];
                match edits.iter_mut().find(|(i, _)| *i == p.hash_line) {
                    Some((_, l)) => l.extend(added),
                    None => edits.push((p.hash_line, std::iter::once(line.clone()).chain(added).collect())),
                }
            }
            // the old part's own count: the new part has another
            Some((i, v)) if hop.is_some() && *v != want.to_string() && counts.get(&p.hash).is_some_and(|n| n.to_string() == *v) => {
                let line = &doc.lines[*i];
                edits.push((*i, vec![format!("{}; {} ({MARK})", indent(line), line.trim()), crate::keys::with_value(line, &want.to_string())]));
            }
            _ => {}
        }
    }
    edits.sort_by_key(|(i, _)| *i);
    for (i, lines) in edits.iter().rev() {
        let mut lines = lines.iter();
        if let Some(first) = lines.next() { doc.lines[*i] = first.clone(); }
        for (n, l) in lines.enumerate() { doc.insert(i + 1 + n, l.clone()); }
    }
    edits.len()
}

/// Sections of parts the game draws in two now (`Cut`) where the mod has only the one half, by document and `hash` line: it was made
/// when the part was one, and gachamod gave it the one half's hash, just now or before it knew of the other.
fn lone_halves<'a>(docs: &[crate::keys::Doc], idx: &'a Index) -> Vec<(usize, usize, &'a Cut)> {
    if idx.cuts.is_empty() { return Vec::new(); }
    let parts: Vec<Vec<PartSection>> = docs.iter().map(part_sections).collect();
    let live: HashSet<&str> = parts.iter().flatten().map(|p| p.hash.as_str()).collect();
    let cuts: Vec<&Cut> = idx.cuts.iter().filter(|c| !live.contains(c.rest.as_str()) && idx.counts.contains_key(&c.rest)).collect();
    // the note stands above the hash, or below it where switching in game put its own lines between them
    let ours = |doc: &crate::keys::Doc, p: &PartSection| {
        let inside = |l: &&String| crate::keys::header_name(l).is_none();
        doc.lines[..p.hash_line].iter().rev().take_while(inside).chain(doc.lines[p.hash_line..].iter().take_while(inside)).any(|l| takeback::was(l).is_some())
    };
    parts.iter().enumerate().flat_map(|(n, l)| l.iter().filter(|p| p.mesh && p.whole).map(move |p| (n, p)))
        .flat_map(|(n, p)| cuts.iter().filter(move |c| c.part == p.hash).map(move |c| (n, p, *c)))
        .filter(|(n, p, _)| ours(&docs[*n], p)).map(|(n, p, c)| (n, p.hash_line, c)).collect()
}

/// Gives each of those its other half: the section again below, or the game's own half would show through the mod. Mods made
/// since then have the two the same way.
fn cut_parts(docs: &mut [crate::keys::Doc], idx: &Index) {
    // from the last line up, so the places of the others stay
    for (n, hash_line, cut) in lone_halves(docs, idx).into_iter().rev() {
        let doc = &mut docs[n];
        let is_header = |n: usize| crate::keys::header_name(&doc.lines[n]);
        let Some(header) = (0..hash_line).rev().find(|&n| is_header(n).is_some()) else { continue };
        let end = (hash_line + 1..doc.lines.len()).find(|&n| is_header(n).is_some()).unwrap_or(doc.lines.len());
        let last = (header..end).rev().find(|&n| own_line(&doc.lines[n])).unwrap_or(hash_line);
        let mut second = vec![String::new(), format!("; the other half of the same part, which the game draws by itself now ({MARK})"), format!("[{}_{}]", is_header(header).unwrap_or_default(), cut.rest)];
        for line in &doc.lines[header + 1..=last] {
            match crate::keys::kv(line) {
                Some((k, _)) if k == "hash" => {
                    second.push(crate::keys::with_value(line, &cut.rest));
                    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                    second.push(format!("{indent}match_index_count = {}", idx.counts[&cut.rest]));
                }
                // where the half starts is the game's business
                Some((k, _)) if matches!(k.as_str(), "match_index_count" | "match_first_index") => {}
                // the note of the hash it had says what the first one was
                _ if line.contains(MARK) => {}
                _ => second.push(line.clone()),
            }
        }
        for (n, l) in second.into_iter().enumerate() { doc.insert(last + 1 + n, l); }
    }
}

/// What a mod that was installed just now needs for the game as it is: what goes in by itself (`ModHealth::auto`) does, before
/// the mod is ever on, and `notes` gets the line for the install's one message, also when gachamod can't bring it over.
pub(crate) fn at_install(shared: &crate::db::Shared, game: &str, installed: &[ModEntry], notes: &mut Vec<String>) {
    let Some(idx) = Index::get(game) else { return notes.extend(installed.iter().filter_map(|m| known_harm(game, m.source.as_ref()))) };
    let mt = matcher(game, installed);
    let mut who = Who::new(&mt);
    let of = |c: &Check, m: &ModEntry| judged(game, idx, m, c, false, &HashMap::new());
    let found: Vec<(&ModEntry, ModHealth)> = installed.iter().filter(|m| !m.no_auto_fix).filter_map(|m| {
        let c = check_mod(idx, m, &mut who);
        if let Some(why) = c.harmful { notes.push(why); return None; }
        Some((m, of(&c, m)?))
    }).collect();
    let ready: Vec<String> = found.iter().filter(|(_, h)| h.auto).map(|(m, _)| m.id.clone()).collect();
    let done: HashSet<String> = if ready.is_empty() { HashSet::new() } else {
        fix(shared, game, &ready).map(|f| f.changed.into_iter().map(|c| c.mod_id).collect()).unwrap_or_default()
    };
    let left = || found.iter().filter(|(m, h)| !done.contains(&m.id) && h.status != "partly");
    if found.iter().any(|(m, h)| done.contains(&m.id) && !h.reviewed) { notes.push("Updated for the current game version, though nobody has checked it in the game yet".into()); }
    else if !done.is_empty() { notes.push("Fixed for the current game version".into()); }
    if left().any(|(_, h)| h.status == "broken" || h.tool.is_some()) { notes.push(MAYBE.into()); }
    else if left().next().is_some() { notes.push(STUCK.into()); }
}
/// Notes of `at_install` for a mod that is still broken. The window offers what can be tried with them (afterInstall.ts).
const MAYBE: &str = "Made for an older game version, and parts can look broken until you try the fix";
const STUCK: &str = "Made for an older game version, so parts can look broken, and gachamod can't fix it yet";

/// Fix these mods (the ones with hashes gachamod can swap). Each changed mod gets its own backup. A mod excluded from
/// automatic fixes is only fixed on its own (the player started the fix on it), never as one of several.
pub fn fix(shared: &crate::db::Shared, game: &str, ids: &[String]) -> Result<FixAll> {
    let lock = || shared.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()));
    let Some(idx) = Index::get(game) else { return Ok(FixAll::default()) };
    let mods = { mods_of(&*lock()?, game)? };
    let mt = matcher(game, &mods);
    let mut who = Who::new(&mt);
    let mut out = FixAll::default();
    let mut any_on = false;
    for id in crate::progress::each(ids) {
        let Some(m) = mods.iter().find(|m| m.id == *id) else { continue };
        let skip = |reason: String| ModSkip { mod_id: m.id.clone(), name: m.name.clone(), reason };
        if m.no_auto_fix && ids.len() > 1 { out.skipped.push(skip("Excluded from automatic fixes".into())); continue; }
        let dir = Path::new(&m.path);
        if !dir.is_dir() { out.skipped.push(skip("The mod's folder isn't there any more".into())); continue; }
        let c = check_mod(idx, m, &mut who);
        if let Some((why, _)) = c.needs.first().filter(|_| c.wrong == 0) { out.skipped.push(skip(why.clone())); continue; }
        if c.clean() { continue; }
        match fix_dir(&*lock()?, game, m, &c, idx) {
            Ok(Some(backup)) => { any_on |= m.loaded(); out.changed.push(ModBackup { mod_id: m.id.clone(), name: m.name.clone(), backup }); }
            // its hashes sit where a swap doesn't reach (a ShaderOverride section, a quoted value)
            Ok(None) => out.skipped.push(skip("The mod's outdated hashes are written in a way gachamod can't change".into())),
            Err(e) => out.skipped.push(skip(e.to_string())),
        }
    }
    if !out.changed.is_empty() {
        let d = lock()?;
        let mut fixed: Vec<String> = d.setting_json::<Vec<String>>(&fixed_key(game))?.unwrap_or_default();
        for c in &out.changed { if !fixed.contains(&c.mod_id) { fixed.push(c.mod_id.clone()); } }
        if fixed.len() > 5000 { fixed.drain(..fixed.len() - 5000); }
        d.set_setting_json(&fixed_key(game), &fixed)?;
    }
    if any_on { crate::devtools::mark_changed(game); }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx() -> &'static Index { Index::get("zzz").unwrap() }

    #[test]
    fn data_loads_for_every_game() {
        for (g, _) in DATA {
            let i = Index::get(g).unwrap();
            assert!(!i.sources.is_empty(), "{g} has no sources");
        }
        assert!(idx().pairs > 500);
        assert!(Index::get("ww").unwrap().pairs > 1000);
    }

    /// Blocks are ranked by where their version first appears, and a chain only moves to a later rank. A block out of
    /// order (or one with no version, which used to sit last and so counted as the newest update) sends chains to a
    /// hash that is itself outdated.
    #[test]
    fn blocks_are_listed_oldest_first() {
        for (g, text) in DATA {
            let raw: RawFile = serde_json::from_str(text).unwrap();
            let mut last = 0.0f64;
            for b in &raw.versions {
                let digits: String = b.version.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                let n: f64 = digits.parse().unwrap_or_else(|_| panic!("{g}.json has a block with the version \"{}\", which can't be ordered", b.version));
                assert!(n >= last, "{g}.json lists {} after a later version", b.version);
                last = n;
            }
        }
    }

    #[test]
    fn hsr_kafka_goes_to_her_3_2_hashes() {
        let hsr = Index::get("hsr").unwrap();
        let mt = Matcher::new("hsr", &["Kafka".to_string(), "Stelle".to_string()]);
        let mut who = Who::new(&mt);
        // head and hair each keep their own chain (the assets history once listed them swapped)
        for (old, new) in [("e811b655", "07e0c801"), ("91133916", "7ee24742"), ("132595c5", "1cb6a0c8"), ("7cbe836d", "650b9edf"), ("cdda77a3", "d46f6a11")] {
            assert_eq!(resolve(hsr, old, Some("Kafka"), &mut who).map(|h| h.new).as_deref(), Some(new), "{old}");
        }
        // a hash from before 1.4 carries on through the later updates
        let end = resolve(hsr, "0a98b451", Some("Stelle"), &mut who).expect("Stelle's first body texture").new;
        assert_ne!(end, "a19a8d2c");
        assert!(resolve(hsr, &end, Some("Stelle"), &mut who).is_none(), "{end} is outdated too");
    }

    #[test]
    fn every_pair_in_the_data_is_two_hashes() {
        for (g, text) in DATA {
            let raw: RawFile = serde_json::from_str(text).unwrap_or_else(|e| panic!("{g}.json doesn't parse: {e}"));
            let bad: Vec<String> = raw.versions.iter().flat_map(|b| b.hashes.iter().map(move |p| (b, p)))
                .filter(|(_, p)| hex8(&p.old).is_none() || hex8(&p.new).is_none())
                .map(|(b, p)| format!("{} {} -> {}", b.version, p.old, p.new)).collect();
            assert!(bad.is_empty(), "{g}.json has pairs that aren't 8 hex digits and would be dropped: {bad:?}");
        }
    }

    /// Swapping a hash that is still in use breaks a mod that works, so each pair says how many authors of mods first put up since
    /// the change go by the old hash alone, and how many by the new one. docs/fixers.md says where the numbers come from.
    #[test]
    fn new_mods_have_stopped_using_every_hash_the_data_calls_old() {
        for (g, text) in DATA {
            let raw: RawFile = serde_json::from_str(text).unwrap();
            for (b, p) in raw.versions.iter().flat_map(|b| b.hashes.iter().map(move |p| (b, p))).filter(|(_, p)| !p.unconfirmed && p.old != p.new) {
                let what = format!("{g}.json {}: {} {} {} -> {}", b.version, p.character, p.part, p.old, p.new);
                let uses = p.uses.unwrap_or_else(|| panic!("{what} has no counts"));
                assert!(!remote::still_used(uses), "{what}: {} authors of new mods still go by the old hash, {} by the new one", uses[0], uses[1]);
                assert!(p.after.is_empty() || remote::number(&p.after) > remote::number(&b.version), "{what}: ended by {}", p.after);
            }
            assert!(raw.versions.iter().flat_map(|b| &b.hashes).all(|p| !p.wrong || p.unconfirmed), "{g}.json swaps a pair it calls wrong");
        }
    }

    /// Two hashes of one part, one after the other, can also be an old outfit and a new one (Sunna got one in 3.3). So for a pair
    /// from the mod survey somebody has to have changed the one into the other, or the update flipped the same bits in many hashes.
    #[test]
    fn somebody_made_the_change_behind_every_pair_of_the_survey() {
        for (g, text) in DATA {
            let raw: RawFile = serde_json::from_str(text).unwrap();
            let bits = |p: &RawPair| u32::from_str_radix(&p.old, 16).unwrap() ^ u32::from_str_radix(&p.new, 16).unwrap();
            let mut same: HashMap<(&str, u32), u32> = HashMap::new();
            for p in raw.versions.iter().flat_map(|b| &b.hashes) { *same.entry((p.kind.as_str(), bits(p))).or_default() += 1; }
            for b in raw.versions.iter().filter(|b| b.source == "mod-survey") {
                // Endfield 1.1 changed every part there was
                if (*g, b.version.as_str()) == ("ef", "1.1") { continue; }
                for p in b.hashes.iter().filter(|p| !p.unconfirmed) {
                    assert!(p.by > 0 || same[&(p.kind.as_str(), bits(p))] >= 10, "{g}.json {}: only dates speak for {} {} {} -> {}", b.version, p.character, p.part, p.old, p.new);
                }
            }
        }
    }

    /// A blend that changed while its part's mesh stayed is one whose bones may have other numbers: the new hash alone bent Belle's
    /// summer outfit (3.0). Such a pair says what is known about them.
    #[test]
    fn a_pair_of_blends_alone_says_what_became_of_the_bones() {
        let raw: RawFile = serde_json::from_str(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1).unwrap();
        let rules: String = raw.versions.iter().flat_map(|b| &b.rules).filter(|r| r.get("split").is_some() || r.get("kind").is_some_and(|k| k == "remap_vertex_groups")).map(Value::to_string).collect();
        let words = |p: &RawPair| p.part.to_lowercase().split_whitespace().filter(|w| !matches!(*w, "blend" | "position" | "texcoord" | "draw" | "ib" | "vb")).map(String::from).collect::<HashSet<_>>();
        for b in &raw.versions {
            for p in b.hashes.iter().filter(|p| p.kind == "blend" && !p.unconfirmed) {
                let mesh = raw.versions.iter().filter(|o| o.version == b.version).flat_map(|o| &o.hashes)
                    .any(|o| matches!(o.kind.as_str(), "ib" | "position" | "draw") && o.character == p.character && (words(p).is_empty() || !words(o).is_disjoint(&words(p))));
                assert!(mesh || !p.bones.is_empty() || rules.contains(&p.old), "{}: {} {} {} -> {} says nothing about its bones", b.version, p.character, p.part, p.old, p.new);
                assert!(matches!(p.bones.as_str(), "" | "no" | "maybe" | "same"), "{}", p.bones);
            }
        }
        let belle = |ini: &str| { let (c, dir) = belle(ini); let _ = std::fs::remove_dir_all(dir); c };
        let c = belle("[TextureOverrideFaceBlend]\nhash = 36138f65\nvb2 = ResourceBlend\n");
        assert_eq!((c.needs_author, c.needs[0].0.as_str()), (true, "Belle's face hangs on other bones since 3.0, so the mod looks bent in game, and gachamod doesn't know the new bones yet"));
        // her legs kept their numbers
        let c = belle("[TextureOverrideLegBlend]\nhash = f53b2eba\nvb2 = ResourceBlend\n");
        assert!(c.needs.is_empty() && c.swaps.len() == 1 && c.swaps[0].1.reviewed);
        let mt = Matcher::new("zzz", &["Piper".to_string()]);
        assert!(resolve(idx(), "764276de", Some("Piper"), &mut Who::new(&mt)).is_some_and(|h| !h.reviewed), "nobody looked at these bones");
    }

    /// The name players' answers go by (votes.rs): the same for every mod the same updates broke, and for a fixer by its link or its number.
    #[test]
    fn a_fix_has_one_name_whatever_mod_it_is_made_on() {
        let name = |ini: &str| { let (c, dir) = belle(ini); let _ = std::fs::remove_dir_all(dir); name_of("zzz", idx(), &c) };
        let leg = name("[TextureOverrideLegBlend]\nhash = f53b2eba\nvb2 = ResourceBlend\n");
        assert_eq!(leg.as_deref(), Some("zzz/3.0/belledelicatesunlight"));
        // from an older mod, over every update since
        assert_eq!(name("[TextureOverrideBodyBlend]\nhash = d7ca821f\nvb2 = ResourceBlend\n").as_deref(), Some("zzz/1.1-3.0/belle"));
        assert_eq!(name("[TextureOverrideX]\nhash = 12345678\n"), None);
        assert_eq!((fixer_name("gi", "https://gamebanana.com/tools/16433/", 0), fixer_name("zzz", "https://github.com/x/y", 0)), (fixer_name("gi", "", 16433), None));
        assert!(fixer_name("gi", "", 16433).unwrap().starts_with("gi/fixer/"));
    }

    /// Nearly every ZZZ character got the same flat normal map at some point. A mod that puts its own there puts it on everybody.
    #[test]
    fn no_texture_moves_to_one_that_many_characters_share() {
        for (g, text) in DATA {
            let raw: RawFile = serde_json::from_str(text).unwrap();
            // the pairs out of use say so too
            let mut to: HashMap<&str, (HashSet<&str>, HashSet<&str>)> = HashMap::new();
            for p in raw.versions.iter().flat_map(|b| &b.hashes).filter(|p| p.kind == "texture") { let t = to.entry(&p.new).or_default(); t.0.insert(&p.old); t.1.insert(&p.character); }
            for p in raw.versions.iter().flat_map(|b| &b.hashes).filter(|p| !p.unconfirmed && p.kind == "texture") {
                let (olds, whose) = &to[p.new.as_str()];
                assert!(olds.len().min(whose.len()) < 4, "{g}.json: {} {} {} goes to {}, which {} characters share", p.character, p.part, p.old, p.new, whose.len());
            }
        }
    }

    /// What an earlier version of the data did to a mod for Sunna's first outfit.
    #[test]
    fn a_mod_changed_by_a_wrong_pair_gets_its_old_hashes_back() {
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        let folder = dir.join("mod");
        std::fs::create_dir_all(&folder).unwrap();
        let db = Db::open(&dir.join("gachamod.db")).unwrap();
        let m = ModEntry { id: "x".into(), name: "Sunna".into(), path: folder.to_string_lossy().into(), character: Some("Sunna".into()), ..Default::default() };
        let mt = Matcher::new("zzz", &["Sunna".to_string()]);
        let check = || check_mod(idx(), &m, &mut Who::new(&mt));
        let health = |c: &Check, fixed: bool| health_of(idx(), &m, c, fixed, &HashMap::new());
        let ini = |texcoord: &str, draw: &str| format!("[TextureOverrideBodyTexcoord]\n{texcoord}\nvb1 = ResourceTexcoord\n[TextureOverrideBodyDraw]\n{draw}\noverride_vertex_count = 9\n");
        let was = ini("hash = 712eb020", "hash = 8991360f");
        std::fs::write(folder.join("mod.ini"), ini("; hash = 712eb020 (before 3.3, changed by gachamod)\nhash = 85f8b8c0", "; hash = 8991360f (before 3.3, changed by gachamod)\nhash = e085bc47")).unwrap();
        let c = check();
        let h = health(&c, false).unwrap();
        assert_eq!((h.status.as_str(), h.reviewed, h.swaps, h.wrong, h.reasons), ("broken", true, 0, 2, vec!["An earlier gachamod fix went wrong here. Parts of this mod can be missing or look broken".to_string()]));
        let b = fix_dir(&db, "zzz", &m, &c, idx()).unwrap().expect("a backup");
        assert_eq!(std::fs::read_to_string(folder.join("mod.ini")).unwrap(), was);
        assert_eq!(b.label, "Took back the wrong fix in Sunna");
        assert!(health(&check(), false).is_none(), "nothing left to say");
        // a texture on one that everybody has, as the first releases of the fix wrote it
        std::fs::write(folder.join("mod.ini"), "[TextureOverrideHairNormal]\n; hash = 0f2c69e2 (before 2.5, changed by gachamod)\nhash = ebac056e\nthis = ResourceNormal\n").unwrap();
        assert_eq!(health(&check(), false).unwrap().reasons, ["An earlier gachamod fix went wrong here. While this mod is on, light and colors on other characters can look off"]);
        // the same hashes in a mod for the new outfit are its own
        std::fs::write(folder.join("mod.ini"), ini("hash = 85f8b8c0", "hash = e085bc47")).unwrap();
        assert!(check().clean());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_chain_ends_at_the_newest_hash_and_needs_the_character() {
        let mt = Matcher::new("zzz", &["Belle".to_string(), "Ellen Joe".to_string()]);
        let mut who = Who::new(&mt);
        let hop = resolve(idx(), "d7ca821f", Some("Belle"), &mut who).expect("Belle's old body blend hash");
        assert_ne!(hop.new, "d7ca821f");
        assert_eq!(hop.character, "Belle");
        // another character's mod with the same hash is left alone
        assert!(resolve(idx(), "d7ca821f", Some("Ellen Joe"), &mut who).is_none());
        // a hash the data never saw
        assert!(resolve(idx(), "12345678", Some("Belle"), &mut who).is_none());
    }

    #[test]
    fn swaps_keep_the_old_line_and_the_rest_of_the_file() {
        let hop = Hop { new: "c92a17d8".into(), version: "1.1".into(), rank: 0, character: "Belle".into(), part: "Body Blend".into(), kind: "blend".into(), reviewed: true, sure: true, ..Default::default() };
        let plan: HashMap<&str, &Hop> = [("d7ca821f", &hop)].into_iter().collect();
        let text = "[TextureOverrideBelleBlend]\r\nhash = d7ca821f\r\nvb2 = ResourceBlend\r\n\r\n[ResourceBlend]\r\nhash = d7ca821f\r\n;hash = d7ca821f\r\n";
        let mut doc = crate::keys::Doc::from_bytes(text.as_bytes());
        assert_eq!(swap_doc(&mut doc, &plan, &HashMap::new(), &mut HashSet::new()), 1);
        let out = String::from_utf8(doc.to_bytes()).unwrap();
        assert_eq!(out, "[TextureOverrideBelleBlend]\r\n; hash = d7ca821f (before 1.1, changed by gachamod)\r\nhash = c92a17d8\r\nvb2 = ResourceBlend\r\n\r\n[ResourceBlend]\r\nhash = d7ca821f\r\n;hash = d7ca821f\r\n");
        // a second run finds nothing
        assert_eq!(swap_doc(&mut doc, &plan, &HashMap::new(), &mut HashSet::new()), 0);
    }

    /// The game can keep both hashes of a texture alive, one per size, so a fix never takes the old one out.
    #[test]
    fn an_old_texture_keeps_its_section_and_gets_a_second_one() {
        let hop = Hop { new: "f2903153".into(), version: "3.5".into(), rank: 0, character: "Camellya".into(), part: "Diffuse".into(), kind: "texture".into(), reviewed: true, sure: true, ..Default::default() };
        let plan: HashMap<&str, &Hop> = [("e299e4ca", &hop)].into_iter().collect();
        let old = "[TextureOverrideTexture5]\r\nhash = e299e4ca\r\nmatch_priority = 0\r\nthis = ResourceTexture5\r\n";
        let rest = "\r\n; the files\r\n[ResourceTexture5]\r\nfilename = 5.dds\r\n";
        let mut doc = crate::keys::Doc::from_bytes(format!("{old}{rest}").as_bytes());
        assert_eq!(swap_doc(&mut doc, &plan, &HashMap::new(), &mut HashSet::new()), 1);
        assert_eq!(String::from_utf8(doc.to_bytes()).unwrap(), format!("{old}\r\n; the same texture for 3.5 and later (changed by gachamod)\r\n[TextureOverrideTexture5_f2903153]\r\nhash = f2903153\r\nmatch_priority = 0\r\nthis = ResourceTexture5\r\n{rest}"));
    }

    /// Genshin 4.3 flipped the same bits in the index buffer hashes of bows, books and many characters. Mods of weapons and
    /// objects have no character, and their pairs name none.
    #[test]
    fn a_weapon_from_before_4_3_gets_its_new_hash() {
        let gi = Index::get("gi").unwrap();
        let mt = Matcher::new("gi", &["Yanfei".to_string()]);
        let mut who = Who::new(&mt);
        for character in [None, Some("Yanfei")] {
            let hop = resolve(gi, "0843477b", character, &mut who).expect("Lost Prayer to the Sacred Winds");
            assert_eq!((hop.new.as_str(), hop.version.as_str(), hop.character.as_str()), ("30972da4", "4.3", ""));
            assert_eq!(reasons(&Check { swaps: vec![("0843477b".into(), hop)], ..Default::default() }), ["The mod still points to a part from before 4.3, so that part doesn't show (hash)"]);
        }
        // most swords and spears kept theirs, and new mods still go by them
        for h in ["0e69854d", "914f8315", "1cfef8f9"] { assert!(resolve(gi, h, None, &mut who).is_none(), "{h}"); }
    }

    /// Some authors add a section with every update and leave the ones before. Bringing all of them up to date would draw the part
    /// once for each.
    #[test]
    fn of_several_old_hashes_of_one_part_the_newest_changes() {
        let pair = |v: &str, old: &str, new: &str| format!(r#"{{"version":"{v}","source":"a","hashes":[{{"old":"{old}","new":"{new}","character":"Nicole Demara","part":"Body","kind":"texcoord"}}],"rules":[]}}"#);
        let (older, newer, now) = ("aaaaaaaa", "bbbbbbbb", "cccccccc");
        let idx = Index::build(&format!(r#"{{"versions":[{},{}]}}"#, pair("2.2", older, newer), pair("3.0", newer, now)), Newer::default());
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mt = Matcher::new("zzz", &["Nicole Demara".to_string()]);
        let check = |hashes: &[&str]| {
            std::fs::write(dir.join("mod.ini"), hashes.iter().map(|h| format!("[TextureOverride_{h}]\nhash = {h}\nvb1 = ResourceTexcoord\n")).collect::<String>()).unwrap();
            check_dir(&idx, &dir, Some("Nicole Demara"), &mut Who::new(&mt)).swaps.into_iter().map(|(old, hop)| (old, hop.new)).collect::<Vec<_>>()
        };
        assert_eq!(check(&[older]), [(older.to_string(), now.to_string())]);
        assert_eq!(check(&[older, newer]), [(newer.to_string(), now.to_string())]);
        assert!(check(&[older, newer, now]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_old_sizes_of_a_texture_get_one_new_section() {
        let hop = Hop { new: "f2903153".into(), version: "3.5".into(), rank: 0, character: "Camellya".into(), part: "Diffuse".into(), kind: "texture".into(), reviewed: true, sure: true, ..Default::default() };
        let plan: HashMap<&str, &Hop> = [("e299e4ca", &hop), ("e299e4cb", &hop)].into_iter().collect();
        let mut given = HashSet::new();
        let ini = |a: &str| crate::keys::Doc::from_bytes(format!("[TextureOverrideA]\nhash = {a}\nthis = ResourceA\n").as_bytes());
        let (mut one, mut two) = (ini("e299e4ca"), ini("e299e4cb"));
        assert_eq!((swap_doc(&mut one, &plan, &HashMap::new(), &mut given), swap_doc(&mut two, &plan, &HashMap::new(), &mut given)), (1, 0));
        assert_eq!(two.to_bytes(), ini("e299e4cb").to_bytes());
    }

    /// One old texture among thirty hardly shows in game: said softly, and never as a broken mod. Many of them, or a mesh, do.
    #[test]
    fn a_few_old_textures_are_not_a_broken_mod() {
        let health = |game: &str, character: &str, live: u32, old: &[&str]| {
            let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
            std::fs::create_dir_all(&dir).unwrap();
            let hashes = (0..live).map(|i| format!("{:08x}", 0x1000_0000 + i)).chain(old.iter().map(|h| h.to_string()));
            std::fs::write(dir.join("mod.ini"), hashes.map(|h| format!("[TextureOverride_{h}]\nhash = {h}\nthis = ResourceT\n")).collect::<String>()).unwrap();
            let i = Index::get(game).unwrap();
            let mt = Matcher::new(game, &[character.to_string()]);
            let c = check_dir(i, &dir, Some(character), &mut Who::new(&mt));
            let _ = std::fs::remove_dir_all(&dir);
            let h = health_of(i, &ModEntry { id: "x".into(), ..Default::default() }, &c, false, &HashMap::new()).unwrap();
            (h.status, h.reasons.into_iter().next().unwrap())
        };
        let (status, line) = health("ww", "Camellya", 30, &["e299e4ca"]);
        assert_eq!((status.as_str(), line.starts_with("1 of the mod's 31 hashes is from before "), line.ends_with(", so a small part might not show")), ("partly", true, true), "{line}");
        assert_eq!(health("ww", "Camellya", 30, &["e299e4ca", "4cbab190"]).1.split(" from ").next(), Some("2 of the mod's 32 hashes are"));
        // a quarter of its textures, or the mesh itself
        assert_eq!(health("ww", "Camellya", 5, &["e299e4ca", "4cbab190"]).0, "broken");
        assert_eq!(health("ww", "Phoebe", 30, &["a284a970"]).0, "broken");
        // where nobody measured that few old hashes go unnoticed, one is enough
        assert_eq!(health("hsr", "Kafka", 30, &["e811b655"]).0, "broken");
    }

    /// A mod for an older game version comes in working, with one line for the install's message.
    #[test]
    fn an_installed_mod_gets_its_fixes_at_once() {
        let root = std::env::temp_dir().join(format!("gachamod-at-install-{}", crate::library::new_id()));
        let mods = root.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        let db = Db::open(&root.join("gachamod.db")).unwrap();
        crate::games::save_paths(&db, "zzz", &crate::games::GamePaths { mods_dir: Some(mods.to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let db: crate::db::Shared = std::sync::Arc::new(std::sync::Mutex::new(db));
        let put = |name: &str, who: &str, ini: &str| {
            let dir = mods.join(who).join(format!("DISABLED {name}"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("mod.ini"), ini).unwrap();
            crate::library::scan(&db, "zzz").unwrap().into_iter().find(|m| m.name == name).unwrap()
        };
        let said = |m: &ModEntry| { let mut notes = Vec::new(); at_install(&db, "zzz", std::slice::from_ref(m), &mut notes); notes };
        let text = |m: &ModEntry| std::fs::read_to_string(Path::new(&m.path).join("mod.ini")).unwrap();

        let hair = put("Hair", "Astra Yao", "[TextureOverrideHairTexcoord]\nhash = f8b92870\nvb1 = ResourceHair\n");
        assert_eq!(said(&hair), ["Fixed for the current game version"]);
        assert!(text(&hair).contains("\nhash = 8ba0b335"));
        assert_eq!(said(&hair), Vec::<String>::new(), "nothing is left to say about it");
        assert_eq!(crate::backups::list(&db.lock().unwrap(), Some("zzz"), Some(&hair.id)).unwrap().len(), 1, "with a way back");

        // Casual Astra: nobody looked at the bones of this one, and with the old hash it is broken for certain
        let body = put("Body", "Astra Yao", "[TextureOverrideBodyBlend]\nhash = 3cd13d03\nvb2 = ResourceBody\n");
        assert_eq!(said(&body), ["Updated for the current game version, though nobody has checked it in the game yet"]);
        assert!(text(&body).contains("\nhash = 9d35c352"));

        // known to hang on other bones now: the hash stays, and the message says so
        let face = put("Face", "Belle", "[TextureOverrideFaceBlend]\nhash = 36138f65\nvb2 = ResourceFace\n");
        assert_eq!(said(&face), [STUCK]);
        assert!(text(&face).contains("hash = 36138f65"));

        let fine = put("Fine", "Astra Yao", "[TextureOverrideHairTexcoord]\nhash = 8ba0b335\nvb1 = ResourceHair\n");
        assert_eq!(said(&fine), Vec::<String>::new());
        let mut kept = put("Kept", "Astra Yao", "[TextureOverrideHairTexcoord]\nhash = f8b92870\nvb1 = ResourceHair\n");
        kept.no_auto_fix = true;
        assert_eq!(said(&kept), Vec::<String>::new());
        assert!(text(&kept).contains("\nhash = f8b92870"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_mod_with_a_buffer_change_is_left_for_its_fixer() {
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Ellen's 1.1 texcoord hash needs a stride change, which only ZZZ Mod Fixer does
        std::fs::write(dir.join("mod.ini"), "[TextureOverrideEllenTexcoord]\nhash = 9cddb082\n").unwrap();
        let mt = Matcher::new("zzz", &["Ellen Joe".to_string()]);
        let mut who = Who::new(&mt);
        let c = check_dir(idx(), &dir, Some("Ellen Joe"), &mut who);
        assert!(!c.needs.is_empty(), "the stride rule should fire");
        assert!(c.needs[0].1.url.contains("github.com"));
        let m = ModEntry { id: "x".into(), ..Default::default() };
        assert_eq!(health_of(idx(), &m, &c, false, &HashMap::new()).unwrap().status, "unfixable");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A swap is offered as a checked fix only when every pair on its chain comes from a source with a `reviewed` note,
    /// and a fixer run only when its source has a `tested` one (none has yet: docs/testing.md).
    #[test]
    fn only_checked_data_and_tested_fixers_count_as_reviewed() {
        let unchecked: Vec<String> = DATA.iter().flat_map(|(g, t)| {
            let raw: RawFile = serde_json::from_str(t).unwrap();
            raw.sources.into_iter().filter(|s| s.reviewed.is_empty()).map(move |s| format!("{g}:{}", s.id))
        }).collect();
        assert!(unchecked.contains(&"hsr:sr-assets-history".to_string()), "{unchecked:?}");
        for checked in ["zzz:vonks-zzz-mod-fixer", "ww:moonholder-wuwa-mod-fixer", "gi:gi-assets-history", "hsr:petrascyll-hsr-fix"] {
            assert!(!unchecked.contains(&checked.to_string()), "{checked} should be reviewed");
        }
        let mt = Matcher::new("ww", &[]);
        let mut who = Who::new(&mt);
        assert!(resolve(Index::get("ww").unwrap(), "48f26bb5", None, &mut who).unwrap().reviewed);
        // a 3.4 pair diffed from the assets history, never compared with a fixer
        let mt = Matcher::new("hsr", &[]);
        let mut who = Who::new(&mt);
        assert!(!resolve(Index::get("hsr").unwrap(), "8fcd6b42", None, &mut who).unwrap().reviewed);

        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), "[TextureOverrideHsinIB]\nhash = 48f26bb5\n").unwrap();
        let ww = Index::get("ww").unwrap();
        let mt = Matcher::new("ww", &[]);
        let c = check_dir(ww, &dir, None, &mut Who::new(&mt));
        let m = ModEntry { id: "x".into(), ..Default::default() };
        let h = health_of(ww, &m, &c, false, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.reviewed), ("broken", true));
        // Ellen's 1.1 texcoord needs ZZZ Mod Fixer, which nobody has run on a real mod yet
        std::fs::write(dir.join("mod.ini"), "[TextureOverrideEllenTexcoord]\nhash = 9cddb082\n").unwrap();
        let mt = Matcher::new("zzz", &["Ellen Joe".to_string()]);
        let c = check_dir(idx(), &dir, Some("Ellen Joe"), &mut Who::new(&mt));
        let h = health_of(idx(), &m, &c, false, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.reviewed), ("unfixable", false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn belle(ini: &str) -> (Check, PathBuf) {
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), ini).unwrap();
        let mt = Matcher::new("zzz", &["Belle".to_string()]);
        let mut who = Who::new(&mt);
        let c = check_dir(idx(), &dir, Some("Belle"), &mut who);
        (c, dir)
    }

    #[test]
    fn the_buffer_a_rule_rewrites_is_not_its_trigger() {
        // Belle's 1.1 remap rewrites the buffer of her position hash d2844c01. A mod made after 1.1 (new texcoord
        // hash) doesn't need it, even once 3.0 replaced d2844c01
        let (c, dir) = belle("[TextureOverrideBelleBodyPosition]\nhash = d2844c01\n[TextureOverrideBelleBodyTexcoord]\nhash = 801edbf4\n");
        assert!(!c.needs.iter().any(|(w, _)| w.contains("1.1")), "{:?}", c.needs);
        let _ = std::fs::remove_dir_all(&dir);
        // one from 1.0 still does
        let (c, dir) = belle("[TextureOverrideBelleBodyTexcoord]\nhash = caf95576\n");
        assert!(c.needs.iter().any(|(w, _)| w.contains("1.1")), "{:?}", c.needs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_changed_model_needs_the_author() {
        // 3.0 rebuilt Belle: her old body position hash means the mod was made for the old model
        let (c, dir) = belle("[TextureOverrideBelleBodyPosition]\nhash = d2844c01\n");
        assert!(c.needs_author);
        let m = ModEntry { id: "x".into(), ..Default::default() };
        let tried: HashMap<String, Tried> = [("x".to_string(), Tried { tool: "ZZZ Mod Fixer".into(), at: 1, changed: 0 })].into_iter().collect();
        let h = health_of(idx(), &m, &c, false, &tried).unwrap();
        assert_eq!(h.status, "unfixable");
        assert!(h.needs_author);
        assert!(h.reasons[0].contains("needs an update from the author"), "{:?}", h.reasons);
        // the fixer can still be tried again, and the last try is remembered
        assert!(h.tool.is_some());
        assert_eq!(h.tried.unwrap().changed, 0);
        let _ = std::fs::remove_dir_all(&dir);
        // a mod remade for the new model is left alone
        let (c, dir) = belle("[TextureOverrideBelleBodyPosition]\nhash = 5838ad30\n");
        assert!(!c.needs_author && c.needs.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn gi_check(character: &str, ini: &str) -> Check {
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), ini).unwrap();
        let mt = Matcher::new("gi", &[character.to_string()]);
        let mut who = Who::new(&mt);
        let c = check_dir(Index::get("gi").unwrap(), &dir, Some(character), &mut who);
        let _ = std::fs::remove_dir_all(&dir);
        c
    }

    /// A Xingqiu mod made for 5.2 and later was shown as "a game update broke this mod", and the swap it offered
    /// stopped the mod loading. The 5.2 pairs behind it came from an asset re-dump that wrote other characters' hashes
    /// into his folder.
    #[test]
    fn a_current_xingqiu_mod_is_not_flagged() {
        let ini = "[TextureOverrideXingqiuA]\nhash = 25aed172\n[TextureOverrideXingqiuB]\nhash = 82c97b1c\n\
                   [TextureOverrideXingqiuC]\nhash = 702fc085\n[TextureOverrideXingqiuD]\nhash = 4c25bd5f\n\
                   [TextureOverrideXingqiuE]\nhash = 8f0e9948\n";
        let c = gi_check("Xingqiu", ini);
        assert!(c.swaps.is_empty(), "{:?}", c.swaps);
        let m = ModEntry { id: "x".into(), ..Default::default() };
        assert!(!matches!(health_of(Index::get("gi").unwrap(), &m, &c, false, &HashMap::new()), Some(h) if h.status == "broken"));
    }

    /// Hashes that mods for the current game use, and that the 5.2 fix scripts keep as they are. The re-dump pairs
    /// made each of them an old hash.
    #[test]
    fn hashes_the_game_draws_now_are_never_old() {
        let gi = Index::get("gi").unwrap();
        for h in ["25aed172", "93bb2522", "c77e380b", "a4571ede", "888c4b7c", "d2bfc751", "531187c9"] {
            assert!(!gi.steps.contains_key(h), "{h} is still drawn by the game, but the data would swap it");
        }
    }

    /// Pairs marked `unconfirmed` (Faruzan's 3.7 textures, say: the version was guessed from a commit date and no fix
    /// script has them) stay in the data but are never swapped.
    #[test]
    fn unconfirmed_pairs_are_never_swapped() {
        let mut seen = 0;
        for (g, text) in DATA {
            let raw: RawFile = serde_json::from_str(text).unwrap();
            let idx = Index::get(g).unwrap();
            let pairs: Vec<&RawPair> = raw.versions.iter().flat_map(|b| &b.hashes).collect();
            for p in pairs.iter().filter(|p| p.unconfirmed) {
                seen += 1;
                let backed = pairs.iter().any(|q| !q.unconfirmed && q.old == p.old && q.new == p.new);
                let used = idx.steps.get(&p.old).is_some_and(|s| s.iter().any(|s| s.new == p.new));
                assert!(backed || !used, "{g}.json: {} {} -> {} is unconfirmed but still swapped", p.character, p.old, p.new);
            }
        }
        assert!(seen > 0);
    }

    /// A texture whose new hash is another slot's old hash in the same update comes from a dump that moved its slots
    /// (Faruzan's Diffuse "new" was her LightMap "old"). Following it puts the wrong texture in a slot, so a pair like
    /// that must be marked `unconfirmed`.
    #[test]
    fn no_texture_moves_into_another_slot() {
        for (g, text) in DATA {
            let raw: RawFile = serde_json::from_str(text).unwrap();
            for b in &raw.versions {
                let used: Vec<&RawPair> = b.hashes.iter().filter(|p| !p.unconfirmed).collect();
                for p in used.iter().filter(|p| p.kind == "texture") {
                    let moved = used.iter().any(|q| q.character == p.character && q.old == p.new);
                    assert!(!moved, "{g}.json {}: {} {} goes to {}, another slot's old hash", b.version, p.character, p.part, p.new);
                }
            }
        }
    }

    fn ef_mod(ini: &str) -> (Check, crate::keys::Doc) {
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), ini).unwrap();
        let ef = Index::get("ef").unwrap();
        let who = [("fc0211d2", "Antal"), ("957fa732", "Alesh"), ("aa4613a2", "Akekuri")].into_iter().find(|(h, _)| ini.contains(h)).map_or("Laevatain", |(_, w)| w);
        let mt = Matcher::new("ef", &["Laevatain".to_string(), who.to_string()]);
        let c = check_dir(ef, &dir, Some(who), &mut Who::new(&mt));
        let mut doc = crate::keys::Doc::from_bytes(ini.as_bytes());
        swap_doc(&mut doc, &plan_of(&c.swaps), &ef.counts, &mut HashSet::new());
        cut_parts(std::slice::from_mut(&mut doc), ef);
        let _ = std::fs::remove_dir_all(&dir);
        (c, doc)
    }

    /// Endfield 1.1 gave every part another hash, and its loader skips a part whose section doesn't name its index count.
    /// A mod from before gets both, through every update since (1.4 changed this part again).
    #[test]
    fn an_endfield_mod_gets_new_hashes_and_the_index_counts_the_loader_needs() {
        let old = "[TextureOverride_Component0]\r\n  hash = 642e1067\r\n  $object_detected = 1\r\n  handling = skip\r\n  run = CommandList_Draw_Component0\r\n\r\n\
                   [TextureOverride_Component1]\r\nhash = e3c1b9d5\r\nhandling = skip\r\n[TextureOverride_Texture0]\r\nhash = 0d1f8d95\r\nmatch_priority = 0\r\nthis = Resource_Texture0\r\n";
        let (c, doc) = ef_mod(old);
        assert!(!c.needs_author && c.needs.is_empty(), "{:?}", c.needs);
        assert_eq!((c.swaps.len(), c.counts), (2, 2));
        let text = String::from_utf8(doc.to_bytes()).unwrap();
        assert_eq!(text, "[TextureOverride_Component0]\r\n  ; hash = 642e1067 (before 1.1, changed by gachamod)\r\n  hash = aed09102\r\n  \
            ; how many indices the game draws this part with (changed by gachamod)\r\n  match_index_count = 102882\r\n  $object_detected = 1\r\n  handling = skip\r\n  run = CommandList_Draw_Component0\r\n\r\n\
            [TextureOverride_Component1]\r\n; hash = e3c1b9d5 (before 1.1, changed by gachamod)\r\nhash = db438d56\r\n; how many indices the game draws this part with (changed by gachamod)\r\n\
            match_index_count = 43044\r\nhandling = skip\r\n[TextureOverride_Texture0]\r\nhash = 0d1f8d95\r\nmatch_priority = 0\r\nthis = Resource_Texture0\r\n");
        let m = ModEntry { id: "x".into(), ..Default::default() };
        let h = health_of(Index::get("ef").unwrap(), &m, &c, false, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.reviewed, h.since.as_deref(), h.swaps), ("broken", true, Some("1.1"), 2));
        // what came out needs nothing more
        let (again, same) = ef_mod(&text);
        assert!(again.clean(), "{again:?}");
        assert_eq!(same.to_bytes(), text.as_bytes());
    }

    #[test]
    fn a_part_without_an_index_count_among_many_is_a_small_thing() {
        let others: String = (0..5).map(|i| format!("[TextureOverride_Component{i}]\nhash = 1000000{i}\nmatch_index_count = 60\nhandling = skip\n")).collect();
        let (c, doc) = ef_mod(&format!("{others}[TextureOverride_Component9]\nhash = aed09102\nhandling = skip\n"));
        let h = health_of(Index::get("ef").unwrap(), &ModEntry { id: "x".into(), ..Default::default() }, &c, false, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.reasons), ("partly", vec!["1 of the mod's 6 parts doesn't show, because the loader needs an index count for it since 1.1".to_string()]));
        assert!(String::from_utf8(doc.to_bytes()).unwrap().contains("match_index_count = 102882"));
    }

    #[test]
    fn an_index_count_changes_with_its_hash_and_a_range_keeps_its_own() {
        // made between 1.1 and 1.4: the part's own count goes with the hash
        let (c, doc) = ef_mod("[TextureOverride_Component0]\nhash = 6ec0fbe0\nmatch_index_count = 102927\nhandling = skip\n");
        assert_eq!((c.swaps.len(), c.counts), (1, 0));
        let text = String::from_utf8(doc.to_bytes()).unwrap();
        assert!(text.contains("\nhash = aed09102\n") && text.contains("\nmatch_index_count = 102882\n") && text.contains("; match_index_count = 102927 (changed by gachamod)"), "{text}");
        // a range further into the buffer, and a count that is the author's own, stay
        let (_, doc) = ef_mod("[TextureOverrideA]\nhash = 6ec0fbe0\nmatch_first_index = 300\nhandling = skip\n[TextureOverrideB]\nhash = 6ec0fbe0\nmatch_index_count = 600\nhandling = skip\n");
        let text = String::from_utf8(doc.to_bytes()).unwrap();
        assert!(text.contains("match_index_count = 600") && text.matches("match_index_count").count() == 1, "{text}");
        // hashes of today without a count: only the counts go in
        let (c, doc) = ef_mod("[TextureOverride_Component1]\nhash = db438d56\nhandling = skip\n");
        assert_eq!((c.swaps.len(), c.counts), (0, 1));
        assert_eq!(reasons(&c), ["Nothing of the mod shows, because the loader needs index counts since 1.1"]);
        assert!(String::from_utf8(doc.to_bytes()).unwrap().contains("match_index_count = 43044"));
    }

    /// No mod since 1.1 is for Alesh, Antal or Lifeng, so their hashes come from the 1.1 fixer's table. gachamod does the fix itself
    /// and names whose table it is.
    #[test]
    fn a_mod_for_antal_is_fixed_here_and_names_whose_hashes_they_are() {
        let (c, doc) = ef_mod("[TextureOverride_Component0]\nhash = fc0211d2\nhandling = skip\n[TextureOverride_Component0_LOD]\nhash = 1bef755f\nhandling = skip\n[TextureOverride_Component1]\nhash = 3a512b0d\nhandling = skip\n");
        assert!(c.needs.is_empty(), "{:?}", c.needs);
        let text = String::from_utf8(doc.to_bytes()).unwrap();
        for (hash, count) in [("bc07b597", 9948), ("58b42909", 9330), ("8e5c67f6", 936)] {
            assert!(text.contains(&format!("\nhash = {hash}\n; how many indices the game draws this part with (changed by gachamod)\nmatch_index_count = {count}\n")), "{text}");
        }
        let h = health_of(Index::get("ef").unwrap(), &ModEntry { id: "x".into(), ..Default::default() }, &c, false, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.reviewed, h.tool.is_none()), ("broken", true, true));
        assert_eq!(h.credits.iter().map(|t| (t.by.as_str(), t.support.as_str())).collect::<Vec<_>>(), [("Gustav0_", "https://ko-fi.com/gustav0_")]);
        // one by our own survey names nobody
        let (c, _) = ef_mod("[TextureOverride_Component0]\nhash = 642e1067\nhandling = skip\n");
        assert!(c.credits.is_empty() && !c.swaps.is_empty());
    }

    /// 1.1 cut some parts in two. With the first half alone the game's own other half shows through the mod.
    #[test]
    fn a_part_the_update_cut_in_two_gets_its_other_half() {
        let old = "[TextureOverride_Component0]\r\nhash = aa4613a2\r\n$object_detected = 1\r\nif $mod_enabled && DRAW_TYPE == 4\r\n    handling = skip\r\n    run = CommandList_Draw_Component0\r\nendif\r\n\r\n; the skirt\r\n[TextureOverride_Component1]\r\nhash = 8e5fcfc7\r\nhandling = skip\r\n";
        let (c, doc) = ef_mod(old);
        assert!(c.needs.is_empty(), "{:?}", c.needs);
        let text = String::from_utf8(doc.to_bytes()).unwrap();
        let half = "endif\r\n\r\n; the other half of the same part, which the game draws by itself now (changed by gachamod)\r\n[TextureOverride_Component0_3852bca5]\r\nhash = 3852bca5\r\nmatch_index_count = 54378\r\n$object_detected = 1\r\n\
            if $mod_enabled && DRAW_TYPE == 4\r\n    handling = skip\r\n    run = CommandList_Draw_Component0\r\nendif\r\n\r\n; the skirt\r\n[TextureOverride_Component1]\r\n";
        assert!(text.contains(half) && text.contains("\r\nhash = a536a1d4\r\n") && text.contains("match_index_count = 2862\r\n"), "{text}");
        // one that gachamod fixed before it knew of the other half gets it now, by itself
        let half = &text[..text.find("\r\n; the other half").unwrap()];
        let (c, doc) = ef_mod(&format!("{half}\r\n[TextureOverride_Component1]\r\nhash = 3623994e\r\nmatch_index_count = 60\r\nhandling = skip\r\n"));
        assert_eq!((c.halves, c.swaps.len(), c.clean()), (1, 0, false));
        assert_eq!(reasons(&c), ["The game draws one part of the mod in two pieces since 1.1, and gachamod's earlier fix only brought over one of them, so the original shows through"]);
        let h = health_of(Index::get("ef").unwrap(), &ModEntry { id: "x".into(), ..Default::default() }, &c, true, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.auto, h.since.as_deref()), ("broken", true, Some("1.1")));
        assert_eq!(String::from_utf8(doc.to_bytes()).unwrap().matches("\r\nhash = 3852bca5\r\nmatch_index_count = 54378\r\n").count(), 1);
        // also where switching in game put its lines between the hash and the note, and however the key is written
        let (c, doc) = ef_mod("[TextureOverride_Component0]\nHash = a536a1d4\nmatch_index_count = 2862\nif $x == 1 ; gachamod\n  ; hash = aa4613a2 (before 1.1, changed by gachamod)\n  handling = skip\nendif\n");
        assert_eq!(c.halves, 1);
        assert!(String::from_utf8(doc.to_bytes()).unwrap().contains("\nHash = 3852bca5\nmatch_index_count = 54378\nif $x == 1 ; gachamod\n  handling = skip\nendif"), "{:?}", doc.lines);
        // a mod that only has the one half by its author's choice is left alone
        let (c, _) = ef_mod("[TextureOverride_Component0]\nhash = a536a1d4\nmatch_index_count = 2862\nhandling = skip\n");
        assert!(c.clean(), "{c:?}");
        // done: nothing more to fix, and no third half
        let (again, same) = ef_mod(&text);
        assert!(again.clean() && String::from_utf8(same.to_bytes()).unwrap().matches("3852bca5").count() == 2, "{again:?}");
        // the mod's author has both already
        let (_, doc) = ef_mod(&format!("{old}[TextureOverride_Component0_Patched]\r\nhash = 3852bca5\r\nmatch_index_count = 54378\r\nhandling = skip\r\n"));
        assert_eq!(String::from_utf8(doc.to_bytes()).unwrap().matches("3852bca5").count(), 1);
        // Alesh's far-away model is a piece of its own too, and where a half starts isn't said
        let (_, doc) = ef_mod("[TextureOverride_Component9]\nhash = 957fa732\nmatch_first_index = 0\nhandling = skip\nrun = CommandList_Draw_Component9");
        let text = String::from_utf8(doc.to_bytes()).unwrap();
        for (hash, count) in [("6985f42b", 1080), ("6fb8a949", 20520), ("8d591a7a", 7560)] { assert!(text.contains(&format!("\nhash = {hash}\n")) && text.contains(&format!("\nmatch_index_count = {count}\n")), "{text}"); }
        assert_eq!((text.matches("run = CommandList_Draw_Component9").count(), text.matches("match_first_index").count()), (3, 1));
    }

    /// Every cut part is one a fix can end at, and both halves have their count.
    #[test]
    fn both_halves_of_a_cut_part_are_known() {
        let ef = Index::get("ef").unwrap();
        assert!(ef.cuts.len() >= 8);
        for c in &ef.cuts {
            assert!(ef.counts.contains_key(&c.part) && ef.counts.contains_key(&c.rest), "{c:?}");
            assert!(ef.steps.values().flatten().any(|s| s.new == c.part && s.character == c.character), "{c:?}");
        }
    }

    #[test]
    fn an_endfield_mod_nobody_can_place_goes_to_the_1_1_fixer() {
        // hashes our data doesn't know, but the loader skips every one of these parts
        let ini = "[TextureOverride_Component0]\nhash = 0badc0de\nhandling = skip\n[TextureOverride_Component1]\nhash = 0badc0df\nhandling = skip\n";
        let (c, doc) = ef_mod(ini);
        assert!(!c.needs_author && c.counts == 0);
        assert_eq!(reasons(&c), ["A free program, EFMI - Version 1.1 Fix, may repair it for the 1.1 change"]);
        let h = health_of(Index::get("ef").unwrap(), &ModEntry::default(), &c, false, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.since.as_deref(), h.reviewed), ("unfixable", Some("1.1"), false));
        let tool = h.tool.unwrap();
        assert_eq!((tool.url.as_str(), tool.by.as_str(), tool.support.as_str()), ("https://gamebanana.com/tools/22185", "Gustav0_", "https://ko-fi.com/gustav0_"));
        assert_eq!(doc.to_bytes(), ini.as_bytes());
        // a mod that only swaps textures needs no index counts
        let (c, _) = ef_mod("[TextureOverride_Texture0]\nhash = 0d1f8d95\nthis = Resource_Texture0\n");
        assert!(c.clean(), "{c:?}");
    }

    /// Genshin 4.4 gave these models other bone numbers. New hashes alone bend such a mod while it reads as fixed, so it goes to
    /// the fixer that changes the numbers too, also when gachamod swapped the hashes before it knew that.
    #[test]
    fn a_genshin_mod_with_other_bones_goes_to_silentnightsounds_fixer() {
        let check = |ini: &str, who: &str| {
            let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("mod.ini"), ini).unwrap();
            let mt = Matcher::new("gi", &[who.to_string()]);
            let c = check_dir(Index::get("gi").unwrap(), &dir, Some(who), &mut Who::new(&mt));
            let _ = std::fs::remove_dir_all(&dir);
            c
        };
        let old = "[TextureOverrideXiaoPosition]\nhash = 7f5ef8cc\nvb0 = ResourceXiaoPosition\n[TextureOverrideXiaoBlend]\nhash = 65a5e725\nhandling = skip\nvb1 = ResourceXiaoBlend\ndraw = 24118,0\n";
        let c = check(old, "Xiao");
        assert_eq!(reasons(&c)[0], "A free program, Fix All Character Mods, may repair it for Xiao's 4.4 change");
        let h = health_of(Index::get("gi").unwrap(), &ModEntry::default(), &c, false, &HashMap::new()).unwrap();
        assert_eq!((h.status.as_str(), h.auto, h.reviewed, h.needs_author), ("unfixable", false, false, false));
        let tool = h.tool.unwrap();
        assert_eq!((tool.url.as_str(), tool.by.as_str(), tool.support.as_str()), ("https://gamebanana.com/tools/16433", "SilentNightSound, Gustav0_", "https://ko-fi.com/silentnightsound"));

        let half = old.replace("hash = 65a5e725", "; hash = 65a5e725 (before 4.4, changed by gachamod)\nhash = 258ab074").replace("hash = 7f5ef8cc", "; hash = 7f5ef8cc (before 4.4, changed by gachamod)\nhash = 9464bf2d");
        let c = check(&half, "Xiao");
        assert_eq!(reasons(&c), ["A free program, Fix All Character Mods, may repair it for Xiao's 4.4 change", HALF]);
        // the fixer changes the note along with the bones, so the mod is done then
        assert!(check(&half.replace("hash = 65a5e725", "hash = 258ab074"), "Xiao").clean());
        // hashes alone are enough for everybody else, and for a mod made since
        assert!(check("[TextureOverrideLisaBlend]\nhash = de1311ae\nvb1 = ResourceLisaBlend\n", "Lisa").needs.is_empty());
        assert!(check("[TextureOverrideXiaoBlend]\nhash = 258ab074\nvb1 = ResourceXiaoBlend\n", "Xiao").clean());
    }

    /// Each game's own fixer can be run on any mod, so there is one with a page gachamod can get it from.
    #[test]
    fn every_game_has_one_fixer_of_its_own() {
        for (g, _) in DATA {
            let main: Vec<Source> = info(g).sources.into_iter().filter(|s| s.main).collect();
            assert!(matches!(main.as_slice(), [s] if s.url.starts_with("https://gamebanana.com/tools/") || s.url.starts_with("https://github.com/")), "{g}: {main:?}");
            let fixer = info(g).fixer.unwrap();
            assert!(fixer.url == main[0].url && !fixer.by.is_empty() && !fixer.name.contains('('), "{g}: {fixer:?}");
        }
    }

    /// Star Rail 3.2 stopped reading a part's position buffer the way older mods hook it. New hashes alone leave such a mod
    /// invisible while it reads as fixed, so it goes to the fixer that rewrites the sections.
    #[test]
    fn a_star_rail_mod_from_before_the_new_pose_needs_its_fixer() {
        let check = |ini: &str| {
            let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("mod.ini"), ini).unwrap();
            let mt = Matcher::new("hsr", &["Acheron".to_string()]);
            let c = check_dir(Index::get("hsr").unwrap(), &dir, Some("Acheron"), &mut Who::new(&mt));
            let _ = std::fs::remove_dir_all(&dir);
            c
        };
        let c = check("[TextureOverrideAcheronPosition]\nhash = 45f5804b\nhandling = skip\nvb0 = ResourceAcheronPosition\nvb2 = ResourceAcheronBlend\ndraw = 59166,0\n");
        assert_eq!(c.needs.len(), 1, "{:?}", c.needs);
        assert!(c.needs[0].0.contains("for the 3.2 change") && c.needs[0].1.url == "https://gamebanana.com/tools/19559", "{:?}", c.needs);
        // one written for it hooks the blend buffer and no position at all
        let c = check("[TextureOverrideAcheronBodyBlend]\nhash = 9de39691\nhandling = skip\nvb2 = ResourceAcheronBodyBlend\n[TextureOverrideAcheronBodyTexcoord]\nhash = da5b680e\nvb1 = ResourceAcheronBodyTexcoord\n");
        assert!(c.clean(), "{c:?}");
    }

    /// Eous (a Bangboo, no character of the roster) has as many vertices in one buffer as Lycaon's head, so their draw
    /// hashes are the same, and mods of Eous were called broken by an update to Lycaon.
    #[test]
    fn a_draw_hash_says_nothing_without_a_character() {
        let mt = Matcher::new("zzz", &["Lycaon".to_string()]);
        let mut who = Who::new(&mt);
        assert!(resolve(idx(), "7074f97e", None, &mut who).is_none());
        assert!(resolve(idx(), "7074f97e", Some("Lycaon"), &mut who).is_some());
    }

    /// Endfield 1.6 moved the texture slots by one, and mods made for 1.5 turned yellow. Which places a mod was made for is
    /// known by when its file was uploaded.
    #[test]
    fn an_endfield_mod_from_before_the_slots_moved_can_be_moved() {
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), "[TextureOverride_Component1]\nhash = db438d56\nmatch_index_count = 43044\nhandling = skip\nps-t13 = Resource_Texture0\ndrawindexed = 300, 0, 0\n").unwrap();
        let ef = Index::get("ef").unwrap();
        let mt = Matcher::new("ef", &["Laevatain".to_string()]);
        let on = |day: Option<i64>| {
            let m = ModEntry { path: dir.to_string_lossy().into(), character: Some("Laevatain".into()), source: Some(crate::model::ModSource { remote_updated: day, ..Default::default() }), ..Default::default() };
            let c = check_mod(ef, &m, &mut Who::new(&mt));
            (health_of(ef, &m, &c, false, &HashMap::new()), c)
        };
        // 2026-09-20 is in 1.5, 2026-08-01 in 1.4 (nothing to do), 2026-11-01 in 1.6
        let (h, c) = on(Some(1_789_862_400));
        let h = h.expect("made for 1.5");
        assert_eq!((h.status.as_str(), h.reviewed, h.since.as_deref(), h.swaps), ("broken", false, Some("1.6"), 0));
        assert_eq!(h.reasons, ["The mod's textures go where the game had them before 1.6, so the colors come out wrong"]);
        assert_eq!(c.slots.map(|m| (m.from, m.by)), Some((11, 1)));
        for day in [None, Some(1_785_542_400), Some(1_793_491_200)] { assert!(on(day).0.is_none(), "{day:?}"); }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn many_hashes_of_one_update_are_one_reason() {
        let hop = |part: &str| Hop { new: "00000001".into(), version: "1.1".into(), rank: 0, character: "Laevatain".into(), part: part.into(), kind: "ib".into(), reviewed: true, sure: true, ..Default::default() };
        let of = |n: usize| Check { swaps: (0..n).map(|i| (format!("{i:08x}"), hop(&format!("component {i}")))).collect(), unknown: (1, 6), ..Default::default() };
        assert_eq!(reasons(&of(2)), ["The mod still points to Laevatain's old component 0 and component 1 from before 1.1, so those parts don't show (hashes)",
            "1 of the 6 parts can't be brought up to date, so those stay as the game draws them"]);
        assert_eq!(reasons(&of(1))[0], "The mod still points to Laevatain's old component 0 from before 1.1, so that part doesn't show (hash)");
        assert_eq!(reasons(&of(5))[0], "The mod still points to 5 old parts of Laevatain from before 1.1, so those parts don't show (hashes)");
    }

    #[test]
    fn a_tool_link_is_only_the_first_link() {
        let ww = Index::get("ww").unwrap();
        let t = ww.tool_link("https://github.com/Moonholder/Wuwa_Mod_Fixer (--rendering-33)");
        assert_eq!(t.url, "https://github.com/Moonholder/Wuwa_Mod_Fixer");
        let hsr = Index::get("hsr").unwrap();
        assert_eq!(hsr.tool_link("https://gamebanana.com/tools/19559 and https://gamebanana.com/tools/19978").url, "https://gamebanana.com/tools/19559");
    }
}

#[cfg(test)]
mod table_tests;

#[cfg(test)]
mod real {
    /// What the checks say about a folder of mod folders (the survey's inis written out): `GACHAMOD_SURVEY=<game>=<folder>`.
    #[test]
    #[ignore]
    fn survey() {
        let Some((g, dir)) = std::env::var("GACHAMOD_SURVEY").ok().and_then(|v| v.split_once('=').map(|(g, d)| (g.to_string(), d.to_string()))) else { return };
        let idx = super::Index::get(&g).unwrap();
        let mt = super::Matcher::new(&g, &[]);
        let (mut mods, mut fixed, mut cut) = (0, 0, 0);
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            mods += 1;
            let c = super::check_dir(idx, &e.path(), None, &mut super::Who::new(&mt));
            if let Some((_, tool)) = c.needs.iter().find(|(_, t)| !t.url.is_empty()) { println!("tool {} {}", e.file_name().to_string_lossy(), tool.name); continue; }
            if c.needs_author { println!("author {}", e.file_name().to_string_lossy()); continue; }
            if c.swaps.is_empty() && c.counts == 0 { continue; }
            fixed += 1;
            cut += usize::from(c.swaps.iter().any(|(_, h)| idx.cuts.iter().any(|x| x.part == h.new)));
        }
        println!("{mods} mods, {fixed} gachamod fixes itself, {cut} of them with a part that was cut in two");
    }

    /// `GACHAMOD_REAL_DB=<path to a copy of gachamod.sqlite> cargo test -p gacha-core real_library -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_library() {
        let Some(p) = std::env::var_os("GACHAMOD_REAL_DB") else { return };
        let db = std::sync::Arc::new(std::sync::Mutex::new(crate::db::Db::open(std::path::Path::new(&p)).unwrap()));
        for g in ["zzz", "ww", "hsr", "gi", "ef"] {
            let mods = super::mods_of(&db.lock().unwrap(), g).map(|m| m.len()).unwrap_or(0);
            let t = std::time::Instant::now();
            let h = super::health(&db, g).unwrap_or_default();
            println!("{g}: {mods} mods, {} flagged in {:?}", h.len(), t.elapsed());
            for r in h.iter().take(12) { println!("  {} [{}] {:?} {:?}", r.name, r.status, r.reasons.iter().take(3).collect::<Vec<_>>(), r.tool.as_ref().map(|t| &t.name)); }
        }
    }
}
