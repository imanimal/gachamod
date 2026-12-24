//! Sub-mod suggestions: installed mods that look like an add-on for another installed mod (a hair recolour for one
//! outfit), so the UI can offer "Make it a sub-mod?" once. Owner: LIBRARY area (the menus role of the Dec 2026 pass;
//! `library.rs` keeps `set_parent`, this only finds the pairs and remembers the ones the player turned down).
//!
//! Three signs, strongest first, one suggestion per mod:
//! - folder: the mod sits inside the other mod's folder, or in a folder named after it ("Coca Cola/Hair").
//! - name: its name holds the other mod's whole name plus an add-on word (hair, recolor, addon, patch, fix, part).
//! - hashes: every part it changes (`ini::QuickFacts::active`) is also changed by exactly one other mod of the same
//!   character, which changes more. Two or more such mods is a hair mod that fits every outfit: no suggestion.
//!
//! A mod that is a sub-mod already, or has sub-mods, gets no suggestion, and a parent is never a sub-mod itself.
//! Dismissed pairs live in the settings table under "<game>.subModDismissed" and are never suggested again.

use crate::db::Db;
use crate::error::Result;
use crate::ini;
use crate::library::{display_folder, list};
use crate::model::ModEntry;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Why a mod looks like an add-on of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason { Folder, Name, Hashes }

/// "`mod_id` looks like an add-on for `parent_id`".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParentSuggestion { pub mod_id: String, pub parent_id: String, pub reason: Reason }

/// Words that, next to another mod's whole name, say a mod adds to it rather than replaces it.
const ADDON_WORDS: &[&str] = &[
    "hair", "recolor", "recolour", "recolors", "recolours", "color", "colour", "addon", "addons", "patch", "fix", "part",
    "parts", "extra", "extras", "accessory", "accessories",
];

fn dismissed_key(game: &str) -> String { format!("{game}.subModDismissed") }

fn dismissed(db: &Db, game: &str) -> Result<Vec<(String, String)>> {
    Ok(db.setting_json::<Vec<(String, String)>>(&dismissed_key(game))?.unwrap_or_default())
}

/// The suggestions for a game's mods, best parent per mod, without the pairs the player dismissed.
pub fn suggest_parents(db: &Db, game: &str) -> Result<Vec<ParentSuggestion>> {
    let mods = list(db, game)?;
    let off: HashSet<(String, String)> = dismissed(db, game)?.into_iter().collect();
    // only mods of a character that has two or more can match on hashes, so only those are read
    let mut per_char: HashMap<String, u32> = HashMap::new();
    for m in &mods { if let Some(c) = &m.character { *per_char.entry(c.to_lowercase()).or_default() += 1; } }
    let read: Vec<&ModEntry> = mods.iter()
        .filter(|m| m.ini_count > 0 && !m.path.is_empty() && m.character.as_ref().is_some_and(|c| per_char.get(&c.to_lowercase()).copied().unwrap_or(0) > 1))
        .collect();
    let facts = ini::quick_facts_all(&read.iter().map(|m| Path::new(&m.path)).collect::<Vec<_>>());
    let parts: HashMap<String, HashSet<String>> = read.iter().zip(facts).map(|(m, f)| (m.id.clone(), active_parts(&f))).collect();
    Ok(suggest(&mods, &parts, &off))
}

/// Never suggest `parent_id` for `mod_id` again.
pub fn dismiss_parent_suggestion(db: &Db, game: &str, mod_id: &str, parent_id: &str) -> Result<()> {
    let mut all = dismissed(db, game)?;
    if !all.iter().any(|(m, p)| m == mod_id && p == parent_id) { all.push((mod_id.to_string(), parent_id.to_string())); }
    db.set_setting_json(&dismissed_key(game), &all)
}

fn active_parts(f: &ini::QuickFacts) -> HashSet<String> {
    f.active.iter()
        .map(|h| h.trim().trim_start_matches("0x").to_ascii_lowercase()).filter(|h| !h.is_empty()).collect()
}

/// The path from Mods with every folder's DISABLED prefix taken off, lower case.
fn clean_rel(rel: &str) -> String {
    rel.split('/').map(|s| display_folder(s).trim().to_lowercase()).collect::<Vec<_>>().join("/")
}

/// A name as words: lower case, letters and digits only.
fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// `inner` appears in `outer` as a run of whole words; the words of `outer` left over.
fn rest_after(outer: &[String], inner: &[String]) -> Option<Vec<String>> {
    if inner.is_empty() || inner.len() >= outer.len() { return None; }
    let at = (0..=outer.len() - inner.len()).find(|&i| outer[i..i + inner.len()] == *inner)?;
    Some(outer[..at].iter().chain(&outer[at + inner.len()..]).cloned().collect())
}

fn same_character(a: &ModEntry, b: &ModEntry) -> bool {
    match (&a.character, &b.character) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        _ => false,
    }
}

/// A mod as the rules see it, worked out once: every mod is compared with every other.
struct Look<'a> { m: &'a ModEntry, rel: String, words: Vec<String> }

impl<'a> Look<'a> {
    fn new(m: &'a ModEntry) -> Self { Look { m, rel: clean_rel(&m.rel_path), words: words(&m.name) } }
    fn folder(&self) -> &str { self.rel.rsplit('/').next().unwrap_or(&self.rel) }
}

/// The rules over a list of mods. `parts`: each mod's active hashes (missing or empty: the hash rule skips it).
pub(crate) fn suggest(mods: &[ModEntry], parts: &HashMap<String, HashSet<String>>, dismissed: &HashSet<(String, String)>) -> Vec<ParentSuggestion> {
    let has_kids: HashSet<&str> = mods.iter().filter_map(|m| m.parent.as_deref()).collect();
    let looks: Vec<Look> = mods.iter().map(Look::new).collect();
    let can_parent: Vec<&Look> = looks.iter().filter(|p| p.m.parent.is_none()).collect();
    let mut out = Vec::new();
    for look in &looks {
        let m = look.m;
        if m.parent.is_some() || has_kids.contains(m.id.as_str()) { continue; }
        let no: HashSet<&str> = dismissed.iter().filter(|(child, _)| *child == m.id).map(|(_, p)| p.as_str()).collect();
        let others = || can_parent.iter().copied().filter(|p| p.m.id != m.id && !no.contains(p.m.id.as_str()));
        // a different character on both sides is never an add-on
        let fits = |p: &&Look| m.character.is_none() || p.m.character.is_none() || same_character(m, p.m);
        let mut found = |p: &Look, reason: Reason| out.push(ParentSuggestion { mod_id: m.id.clone(), parent_id: p.m.id.clone(), reason });
        let rel = look.rel.as_str();
        let group = rel.rsplit_once('/').map(|(g, _)| g);
        let group_name = group.map(|g| g.rsplit('/').next().unwrap_or(g));
        let folder = others().filter(fits).find(|p| {
            rel.strip_prefix(p.rel.as_str()).is_some_and(|r| r.starts_with('/')) || (group_name == Some(p.folder()) && group != Some(p.rel.as_str()))
        });
        if let Some(p) = folder { found(p, Reason::Folder); continue; }

        let adds = |w: &[String]| w.iter().any(|w| ADDON_WORDS.contains(&w.as_str())) || w.windows(2).any(|w| w[0] == "add" && w[1] == "on");
        let char_words: HashSet<String> = m.character.as_deref().map(words).unwrap_or_default().into_iter().collect();
        // the longest name wins: "Coca Cola" over "Cola". A name without an add-on word can't match any
        let by_name = others().filter(|_| adds(&look.words)).filter(fits).filter_map(|p| {
            // a mod named only after the character ("Ellen") would claim every add-on for her
            if p.words.iter().map(String::len).sum::<usize>() < 4 || p.words.iter().all(|w| char_words.contains(w)) { return None; }
            adds(&rest_after(&look.words, &p.words)?).then_some((p.words.len(), p))
        }).max_by_key(|(n, _)| *n);
        if let Some((_, p)) = by_name { found(p, Reason::Name); continue; }

        let Some(own) = parts.get(&m.id).filter(|s| !s.is_empty()) else { continue };
        let mut covers = others().filter(|p| same_character(m, p.m)).filter(|p| {
            parts.get(&p.m.id).is_some_and(|theirs| theirs.len() > own.len() && own.is_subset(theirs))
        });
        if let (Some(p), None) = (covers.next(), covers.next()) { found(p, Reason::Hashes); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, name: &str, rel: &str, character: Option<&str>) -> ModEntry {
        ModEntry { id: id.into(), name: name.into(), rel_path: rel.into(), character: character.map(Into::into), ini_count: 1, ..Default::default() }
    }
    fn set(hs: &[&str]) -> HashSet<String> { hs.iter().map(|h| h.to_string()).collect() }
    fn run(mods: &[ModEntry], parts: &[(&str, &[&str])]) -> Vec<(String, String, Reason)> {
        let parts = parts.iter().map(|(id, hs)| (id.to_string(), set(hs))).collect();
        suggest(mods, &parts, &HashSet::new()).into_iter().map(|s| (s.mod_id, s.parent_id, s.reason)).collect()
    }

    #[test]
    fn folder_inside_or_named_after_another_mod() {
        let mods = [
            m("a", "Coca Cola", "Ellen Joe/Coca Cola", Some("Ellen Joe")),
            m("b", "Shiny hair", "Ellen Joe/DISABLED Coca Cola/Shiny hair", Some("Ellen Joe")),
            m("c", "Glasses", "Coca Cola/Glasses", Some("Ellen Joe")),
            m("d", "Maid", "Ellen Joe/Maid", Some("Ellen Joe")),
        ];
        let got = run(&mods, &[]);
        assert!(got.contains(&("b".into(), "a".into(), Reason::Folder)), "{got:?}");
        assert!(got.contains(&("c".into(), "a".into(), Reason::Folder)), "{got:?}");
        // a mod beside another in the character's folder is not inside it
        assert!(!got.iter().any(|g| g.0 == "d" || g.0 == "a"), "{got:?}");
    }

    #[test]
    fn name_with_an_addon_word() {
        let mods = [
            m("a", "Coca Cola", "Ellen Joe/Coca Cola", Some("Ellen Joe")),
            m("b", "Coca-Cola Hair Recolor", "Ellen Joe/Coca-Cola Hair Recolor", Some("Ellen Joe")),
            m("c", "Coca Cola v2", "Ellen Joe/Coca Cola v2", Some("Ellen Joe")),
            m("d", "Ellen", "Ellen Joe/Ellen", Some("Ellen Joe")),
            m("e", "Ellen hair", "Ellen Joe/Ellen hair", Some("Ellen Joe")),
            m("f", "Coca Cola add-on", "Jane Doe/Coca Cola add-on", Some("Jane Doe")),
            m("g", "Maid patch", "Ellen Joe/Maid patch", Some("Ellen Joe")),
        ];
        let got = run(&mods, &[]);
        assert!(got.contains(&("b".into(), "a".into(), Reason::Name)), "{got:?}");
        // a newer version is not an add-on, a mod named only after the character claims nothing, and another
        // character's mod never matches
        assert!(!got.iter().any(|g| ["c", "e", "f"].contains(&g.0.as_str())), "{got:?}");
        assert!(!got.iter().any(|g| g.0 == "g"), "no mod called Maid: {got:?}");
    }

    #[test]
    fn hashes_that_only_one_other_mod_covers() {
        let mods = [
            m("outfit", "Coca Cola", "Ellen Joe/Coca Cola", Some("Ellen Joe")),
            m("bits", "Shiny thing", "Ellen Joe/Shiny thing", Some("Ellen Joe")),
            m("maid", "Maid", "Ellen Joe/Maid", Some("Ellen Joe")),
            m("hair", "Pink", "Ellen Joe/Pink", Some("Ellen Joe")),
            m("jane", "Jane outfit", "Jane Doe/Jane outfit", Some("Jane Doe")),
        ];
        let parts: &[(&str, &[&str])] = &[
            ("outfit", &["body", "face", "bag"]),
            ("bits", &["bag"]),
            ("maid", &["body", "face", "hair"]),
            ("hair", &["face"]),
            ("jane", &["body", "face", "bag", "x"]),
        ];
        let got = run(&mods, parts);
        assert!(got.contains(&("bits".into(), "outfit".into(), Reason::Hashes)), "{got:?}");
        // "face" is in two outfits: it fits both, so neither is suggested; Jane's mod is another character
        assert!(!got.iter().any(|g| g.0 == "hair" || g.0 == "outfit" || g.0 == "maid"), "{got:?}");
        assert_eq!(got.len(), 1, "{got:?}");
    }

    #[test]
    fn family_and_dismissed_pairs_are_left_alone() {
        let mut sub = m("b", "Coca Cola hair", "Ellen Joe/Coca Cola hair", Some("Ellen Joe"));
        sub.parent = Some("a".into());
        let mods = [
            m("a", "Coca Cola", "Ellen Joe/Coca Cola", Some("Ellen Joe")),
            sub,
            m("c", "Coca Cola recolor", "Ellen Joe/Coca Cola recolor", Some("Ellen Joe")),
            m("d", "Coca Cola recolor patch", "Ellen Joe/Coca Cola recolor patch", Some("Ellen Joe")),
        ];
        let off: HashSet<(String, String)> = [("c".to_string(), "a".to_string())].into();
        let got: Vec<_> = suggest(&mods, &HashMap::new(), &off).into_iter().map(|s| (s.mod_id, s.parent_id)).collect();
        // b is a sub-mod already, c was dismissed for a, and a has sub-mods so it can't become one
        assert!(!got.iter().any(|g| g.0 == "a" || g.0 == "b"), "{got:?}");
        assert!(!got.contains(&("c".into(), "a".into())), "{got:?}");
        // d picks the longest name that fits: c's, over a's
        assert!(got.contains(&("d".into(), "c".into())), "{got:?}");
    }

    #[test]
    fn dismissal_is_stored_per_pair() {
        let db = Db::memory().unwrap();
        for e in [m("a", "Coca Cola", "Ellen Joe/Coca Cola", Some("Ellen Joe")), m("b", "Coca Cola hair", "Ellen Joe/Coca Cola hair", Some("Ellen Joe"))] {
            let path = std::env::temp_dir().join(format!("gachamod-test-nesting-missing-{}", e.id)).to_string_lossy().into_owned();
            crate::library::put_row(&db, &ModEntry { game: "zzz".into(), path, ..e }).unwrap();
        }
        let first = suggest_parents(&db, "zzz").unwrap();
        assert_eq!(first, vec![ParentSuggestion { mod_id: "b".into(), parent_id: "a".into(), reason: Reason::Name }]);
        dismiss_parent_suggestion(&db, "zzz", "b", "a").unwrap();
        dismiss_parent_suggestion(&db, "zzz", "b", "a").unwrap();
        assert!(suggest_parents(&db, "zzz").unwrap().is_empty());
        assert_eq!(dismissed(&db, "zzz").unwrap().len(), 1);
        // another game keeps its own list
        assert!(dismissed(&db, "gi").unwrap().is_empty());
    }
}
