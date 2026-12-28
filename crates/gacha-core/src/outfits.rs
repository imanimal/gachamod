//! Official in-game outfits, and which one a mod needs. Owner: LIBRARY area (docs/spec.md, "Characters").
//!
//! A mod made for an outfit replaces that outfit's model, so it only shows while the player has that outfit
//! equipped. `data/characters/outfits.json` lists the outfits per game and character; `outfit-hashes.json` lists the
//! hashes only one look of a character uses (built from model importer asset repos and fixer data, see
//! docs/research.md section 5).
//!
//! Finding a mod's outfit, most certain first:
//! 1. The user's pick (`Sidecar::outfit`, "default" for the usual look) wins.
//! 2. The mod's ini hashes: hashes of one outfit only and none of the usual look's mean that outfit. Hashes of the
//!    usual look only, or of both, mean nothing is shown, whatever the name says ("Sea Breeze for default Jean").
//! 3. With no known hash, the names (the mod's name, its folders, the archive's name): an outfit's name or other
//!    name found as whole words. "Lisa over Jean Sea Breeze" counts only what comes after "over"; a name that says
//!    "default" or "base", or names two outfits, says nothing.
//!
//! Unsure means nothing: most mods are for the usual look, and a wrong outfit is worse than none.

use crate::aliases::{norm, tokens};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const OUTFITS: &str = include_str!("../data/characters/outfits.json");
const HASHES: &str = include_str!("../data/characters/outfit-hashes.json");

/// The value a sidecar keeps when the user said a mod is for the usual look.
pub const DEFAULT: &str = "default";

/// One official outfit.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Outfit {
    pub id: String,
    pub name: String,
    pub since: Option<String>,
    pub aka: Vec<String>,
}

/// A character's outfits.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Wardrobe {
    pub character: String,
    pub outfits: Vec<Outfit>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct File { games: HashMap<String, Vec<Wardrobe>> }

/// Where a hash points: a character (index into the game's list) and an outfit (None: the usual look).
type Owner = (usize, Option<usize>);

struct Game {
    list: Vec<Wardrobe>,
    /// normalised character name or other name -> index into `list`
    by_name: HashMap<String, usize>,
    hashes: HashMap<String, Owner>,
}

static TABLES: crate::patches::Tables<Game> = crate::patches::Tables::new();

/// The hashes of a character's looks, by look.
type Looks = Vec<(String, Vec<String>)>;

/// A game's outfits, with the ones that came after this version (remote_characters.rs).
fn data(game: &str) -> &'static Game {
    TABLES.get(game, || {
        let mut file: File = serde_json::from_str(OUTFITS).unwrap_or_default();
        let hashes: HashMap<String, serde_json::Value> = serde_json::from_str(HASHES).unwrap_or_default();
        let mut list = file.games.remove(game).unwrap_or_default();
        let mut of: Vec<(String, Looks)> = hashes.get(game).and_then(|v| v.as_object()).into_iter().flatten().filter_map(|(ch, looks)| {
            Some((ch.clone(), looks.as_object()?.iter().map(|(look, l)| (look.clone(), l.as_array().into_iter().flatten().filter_map(|h| Some(h.as_str()?.to_ascii_lowercase())).collect())).collect()))
        }).collect();
        if let Some(g) = crate::remote_characters::newer(game) {
            g.add_outfits(&mut list);
            of.retain(|(ch, _)| !g.outfit_hashes.keys().any(|n| norm(n) == norm(ch)));
            of.extend(g.outfit_hashes.into_iter().map(|(ch, looks)| (ch, looks.into_iter().map(|(look, l)| (look, l.split_whitespace().map(String::from).collect())).collect())));
        }
        let mut by_name = HashMap::new();
        let table = crate::aliases::table(game);
        for (i, w) in list.iter().enumerate() {
            by_name.insert(norm(&w.character), i);
            // the alias table's other names for the character ("Lucy" for Luciana de Montefio)
            if let Some(e) = table.characters.iter().find(|e| norm(&e.name) == norm(&w.character)) {
                for a in &e.aka { by_name.entry(norm(a)).or_insert(i); }
            }
        }
        let mut index: HashMap<String, Owner> = HashMap::new();
        for (ch, looks) in of {
            let Some(&ci) = by_name.get(&norm(&ch)) else { continue };
            for (look, hashes) in looks {
                let oi = if look == DEFAULT { None } else {
                    match list[ci].outfits.iter().position(|o| o.id == look) { Some(i) => Some(i), None => continue }
                };
                index.extend(hashes.into_iter().map(|h| (h, (ci, oi))));
            }
        }
        Game { list, by_name, hashes: index }
    })
}

pub(crate) fn forget() { TABLES.forget(); }

/// The outfits of a character (empty when the game or the character has none). Any name the alias table knows
/// works ("Lucy", "Luciana de Montefio").
pub fn of(game: &str, character: &str) -> &'static [Outfit] {
    wardrobe(game, character).map(|(g, i)| g.list[i].outfits.as_slice()).unwrap_or(&[])
}

/// The game's data and the character's place in its list.
fn wardrobe(game: &str, character: &str) -> Option<(&'static Game, usize)> {
    let g = data(game);
    let i = *g.by_name.get(&norm(character))?;
    Some((g, i))
}

/// The official outfit whose own model a hash is in. None for the usual look's, for what both share and for one nobody knows.
pub(crate) fn outfit_with(game: &str, character: &str, hash: &str) -> Option<&'static str> {
    let (g, ci) = wardrobe(game, character)?;
    let &(c, look) = g.hashes.get(hash)?;
    if c == ci { Some(g.list[ci].outfits[look?].id.as_str()) } else { None }
}

/// Every game's outfit lists, for the UI.
pub fn all() -> HashMap<String, Vec<Wardrobe>> {
    serde_json::from_str::<File>(OUTFITS).unwrap_or_default().games.into_keys().map(|g| { let list = data(&g).list.clone(); (g, list) }).collect()
}

/// What a mod's hashes say.
#[derive(Debug, PartialEq)]
enum ByHash { Nothing, Usual, Outfit(usize), Several }

fn by_hash(g: &Game, ci: usize, hashes: &[String]) -> ByHash {
    let mut looks: HashSet<Option<usize>> = HashSet::new();
    for h in hashes {
        if let Some(&(c, o)) = g.hashes.get(&h.trim().trim_start_matches("0x").to_ascii_lowercase()) {
            if c == ci { looks.insert(o); }
        }
    }
    match looks.len() {
        0 => ByHash::Nothing,
        1 => match looks.into_iter().next().flatten() { Some(o) => ByHash::Outfit(o), None => ByHash::Usual },
        _ => ByHash::Several,
    }
}

/// Words that put what follows over what came before: in "Lisa over Jean Sea Breeze" the mod is for Jean's outfit.
const SEPARATORS: &[&str] = &["over", "on", "as", "to", "for", "into", "replace", "replaces", "replacing"];
/// Words that say a mod moved an outfit's look onto the usual one, or is for the usual one.
const USUAL: &[&str] = &["default", "base", "original", "vanilla"];

/// Words without apostrophes, so "Gunnhildr's" and "Gunnhildrs" are the same word.
fn words(s: &str) -> Vec<String> { tokens(&s.replace(['\'', '\u{2019}'], "")) }

/// A name without what it adds with "+" or "&": "Yixuan (+Trails of Ink)" has that outfit too, beside the usual one. Of 156 mods on
/// GameBanana that a name gave an outfit, seven were for both like that.
fn without_extras(s: &str) -> String {
    let mut extra = false;
    s.chars().map(|c| match c {
        '+' | '&' => { extra = true; ' ' }
        '(' | ')' | '[' | ']' | '|' => { extra = false; c }
        _ if extra => ' ',
        c => c,
    }).collect()
}

/// The outfit the names point at, if exactly one.
fn by_name(outfits: &[Outfit], hints: &[&str]) -> Option<usize> {
    let phrases: Vec<(usize, Vec<String>, String)> = outfits.iter().enumerate()
        .flat_map(|(i, o)| std::iter::once(&o.name).chain(o.aka.iter()).map(move |p| (i, p)))
        .map(|(i, p)| (i, words(p), norm(&p.replace(['\'', '\u{2019}'], ""))))
        .filter(|(_, w, _)| !w.is_empty())
        .collect();
    let mut found: HashSet<usize> = HashSet::new();
    for hint in &hints.iter().map(|h| without_extras(h)).collect::<Vec<_>>() {
        let toks = words(hint);
        if toks.is_empty() { continue; }
        if toks.iter().any(|t| USUAL.contains(&t.as_str())) { return None; }
        // (outfit, first word, past the last word)
        let mut hits: Vec<(usize, usize, usize)> = Vec::new();
        for (i, w, _) in &phrases {
            if w.len() > toks.len() { continue; }
            for s in 0..=toks.len() - w.len() {
                if toks[s..s + w.len()] == w[..] { hits.push((*i, s, s + w.len())); }
            }
        }
        let covered = |j: usize| hits.iter().any(|&(_, s, e)| j >= s && j < e);
        let last_sep = (0..toks.len()).filter(|&j| SEPARATORS.contains(&toks[j].as_str()) && !covered(j)).max();
        match last_sep {
            Some(sep) => found.extend(hits.iter().filter(|&&(_, s, _)| s > sep).map(|&(i, _, _)| i)),
            None => {
                found.extend(hits.iter().map(|&(i, _, _)| i));
                // a long name run together with others ("jeanseabreezedandelion")
                let hn = norm(&hint.replace(['\'', '\u{2019}'], ""));
                for (i, _, n) in &phrases {
                    if n.len() >= 8 && hn.contains(n.as_str()) { found.insert(*i); }
                }
            }
        }
    }
    if found.len() == 1 { found.into_iter().next() } else { None }
}

/// `for_mod` for a library entry: its name, its folders from Mods down and its archive's name are the hints.
pub fn for_entry(e: &crate::model::ModEntry, picked: Option<&str>, hashes: &[String]) -> (Option<String>, bool) {
    let Some(ch) = e.character.as_deref() else { return (None, false) };
    if of(&e.game, ch).is_empty() { return (None, false); }
    let mut hints: Vec<&str> = vec![e.name.as_str()];
    hints.extend(e.rel_path.split('/').map(crate::library::display_folder));
    if let Some(f) = e.source.as_ref().and_then(|s| s.file_name.as_deref()) { hints.push(f); }
    for_mod(&e.game, Some(ch), picked, hashes, &hints)
}

/// The outfit a mod needs (an id from outfits.json), or None for the usual look or when unsure. `picked` is the
/// sidecar's `outfit`; `hashes` the mod's ini hashes (`ini::quick_facts`); `hints` its name, folder names and
/// archive name. Returns the outfit and whether the user picked it.
pub fn for_mod(game: &str, character: Option<&str>, picked: Option<&str>, hashes: &[String], hints: &[&str]) -> (Option<String>, bool) {
    let Some((g, ci)) = character.and_then(|c| wardrobe(game, c)) else { return (None, false) };
    let w = &g.list[ci];
    if let Some(p) = picked.map(str::trim).filter(|p| !p.is_empty()) {
        if p == DEFAULT { return (None, true); }
        if w.outfits.iter().any(|o| o.id == p) { return (Some(p.to_string()), true); }
        // an outfit of another character (the mod moved): find it again
    }
    let found = match by_hash(g, ci, hashes) {
        ByHash::Outfit(o) => Some(o),
        ByHash::Usual | ByHash::Several => None,
        ByHash::Nothing => by_name(&w.outfits, hints),
    };
    (found.map(|o| w.outfits[o].id.clone()), false)
}

/// The outfit the name of a GameBanana mod points at (no hashes there), for Browse.
pub fn by_mod_name(game: &str, character: &str, name: &str) -> Option<String> {
    let (g, ci) = wardrobe(game, character)?;
    let w = &g.list[ci];
    by_name(&w.outfits, &[name]).map(|o| w.outfits[o].id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(list: &[&str]) -> Vec<String> { list.iter().map(|s| s.to_string()).collect() }
    fn hashes_of(game: &str, character: &str, look: &str) -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(HASHES).unwrap();
        v[game][character][look].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
    }
    fn name(game: &str, ch: &str, hints: &[&str]) -> Option<String> { for_mod(game, Some(ch), None, &[], hints).0 }

    #[test]
    fn data_reads_and_ids_are_unique() {
        let all = all();
        for g in ["gi", "hsr", "zzz", "ww"] {
            let list = &all[g];
            assert!(!list.is_empty(), "{g}");
            for w in list {
                let mut ids = HashSet::new();
                for o in &w.outfits {
                    assert!(!o.id.is_empty() && !o.name.trim().is_empty(), "{g} {}", w.character);
                    assert!(o.id != DEFAULT, "{g} {}: \"default\" is reserved", w.character);
                    assert!(ids.insert(o.id.clone()), "{g} {}: {} twice", w.character, o.id);
                }
                // every character is one the alias table knows, or GameBanana's roster name
                assert!(!of(g, &w.character).is_empty());
            }
        }
        // the hash file names only characters and outfits outfits.json has
        let v: serde_json::Value = serde_json::from_str(HASHES).unwrap();
        for g in ["gi", "hsr", "zzz", "ww"] {
            for (ch, looks) in v[g].as_object().unwrap() {
                let list = of(g, ch);
                assert!(!list.is_empty(), "{g}: {ch} has hashes but no outfits");
                for look in looks.as_object().unwrap().keys() {
                    assert!(look == DEFAULT || list.iter().any(|o| &o.id == look), "{g} {ch}: unknown outfit {look}");
                }
            }
        }
        // no hash points at two looks
        let mut seen: HashMap<String, String> = HashMap::new();
        for g in ["gi", "hsr", "zzz", "ww"] {
            for (ch, looks) in v[g].as_object().unwrap() {
                for (look, list) in looks.as_object().unwrap() {
                    for x in list.as_array().unwrap() {
                        let k = format!("{g}:{}", x.as_str().unwrap());
                        if let Some(o) = seen.insert(k.clone(), format!("{ch}/{look}")) { panic!("{k} is both {o} and {ch}/{look}"); }
                    }
                }
            }
        }
    }

    #[test]
    fn other_names_find_the_character() {
        assert_eq!(of("zzz", "Lucy").len(), 1);
        assert_eq!(of("zzz", "luciana_de_montefio").len(), 1);
        assert_eq!(of("gi", "Ayaka").first().map(|o| o.id.as_str()), Some("springbloom-missive"));
        assert!(of("gi", "Raiden Shogun").is_empty());
        assert!(of("nope", "Jean").is_empty());
    }

    #[test]
    fn names_point_at_an_outfit() {
        assert_eq!(name("gi", "Jean", &["Jean Sea Breeze Dandelion Bikini"]).as_deref(), Some("sea-breeze-dandelion"));
        assert_eq!(name("gi", "Jean", &["JeanSea"]).as_deref(), Some("sea-breeze-dandelion"));
        assert_eq!(name("gi", "Jean", &["jeanseabreezedandelion_v2"]).as_deref(), Some("sea-breeze-dandelion"));
        assert_eq!(name("gi", "Jean", &["Gunnhildrs Legacy Recolor"]).as_deref(), Some("gunnhildrs-legacy"));
        assert_eq!(name("gi", "Jean", &["JeanCN Swimsuit"]).as_deref(), Some("gunnhildrs-legacy"));
        assert_eq!(name("gi", "Keqing", &["Opulent Keqing Qipao"]).as_deref(), Some("opulent-splendor"));
        assert_eq!(name("gi", "Hu Tao", &["Hu Tao Cherries Snow Laden Edit"]).as_deref(), Some("cherries-snow-laden"));
        assert_eq!(name("zzz", "Ellen Joe", &["Ellen On Campus Gym"]).as_deref(), Some("on-campus"));
        assert_eq!(name("zzz", "Luciana de Montefio", &["Lucy Princess on Holiday Recolor"]).as_deref(), Some("princess-on-holiday"));
        assert_eq!(name("zzz", "Astra Yao", &["AstraChandelier_Black"]).as_deref(), Some("chandelier"));
        assert_eq!(name("zzz", "Aria", &["Aria KFC Retexture"]).as_deref(), Some("cuteness-loading"));
        assert_eq!(name("ww", "Changli", &["Changli Laurel Nymph Black"]).as_deref(), Some("laurel-nymph"));
        // the folder can say it when the name doesn't
        assert_eq!(name("gi", "Jean", &["Jean", "Bikini v2", "JeanSea Bikini.zip"]).as_deref(), Some("sea-breeze-dandelion"));
    }

    #[test]
    fn unsure_names_say_nothing() {
        // the usual look, everyday words, other characters' outfits
        for n in ["Jean Bikini", "Jean Summer Dress", "Jean Breeze", "Seaside Jean", "Jean Legacy"] { assert_eq!(name("gi", "Jean", &[n]), None, "{n}"); }
        assert_eq!(name("gi", "Lisa", &["Lisa Sea Breeze Dandelion"]), None);
        assert_eq!(name("gi", "Barbara", &["Barbara Summer Bikini"]), None);
        assert_eq!(name("zzz", "Belle", &["Belle Summer Bikini"]), None);
        assert_eq!(name("zzz", "Sunna", &["Sunna Maid"]), None);
        // the look moved onto the usual outfit
        assert_eq!(name("gi", "Jean", &["Sea Breeze Dandelion for default Jean"]), None);
        assert_eq!(name("gi", "Jean", &["Jean Sea Breeze to Base"]), None);
        assert_eq!(name("gi", "Jean", &["Sea Breeze Dandelion over Jean"]), None);
        // what follows "over" counts
        assert_eq!(name("gi", "Jean", &["Lisa over Jean Sea Breeze"]).as_deref(), Some("sea-breeze-dandelion"));
        // an outfit that comes on top of the usual one, and the file with only that one
        for n in ["Jean (+Sea Breeze) - Bottom Heavy", "Oiled Jean + Sea Breeze Dandelion", "Jean Swimsuit & Sea Breeze", "Hefty Jean |+Sea Breeze|"] { assert_eq!(name("gi", "Jean", &[n]), None, "{n}"); }
        assert_eq!(name("gi", "Jean", &["Jean (+Sea Breeze) (Sea Breeze Dandelion)"]).as_deref(), Some("sea-breeze-dandelion"));
        assert_eq!(name("gi", "Jean", &["Jean Sea Breeze & Eye Fix"]).as_deref(), Some("sea-breeze-dandelion"));
        // two outfits named: unsure
        assert_eq!(name("gi", "Jean", &["Jean Sea Breeze and Gunnhildr's Legacy pack"]), None);
        assert_eq!(name("gi", "Jean", &["Jean Sea Breeze", "JeanCN"]), None);
        // no character, or one without outfits
        assert_eq!(for_mod("gi", None, None, &[], &["Jean Sea Breeze"]).0, None);
        assert_eq!(name("gi", "Raiden Shogun", &["Raiden Sea Breeze"]), None);
    }

    #[test]
    fn hashes_win_over_names() {
        let sea = hashes_of("gi", "Jean", "sea-breeze-dandelion");
        let usual = hashes_of("gi", "Jean", "default");
        // the outfit's model, whatever the name says
        assert_eq!(for_mod("gi", Some("Jean"), None, &sea[..2], &["Jean Bikini"]).0.as_deref(), Some("sea-breeze-dandelion"));
        // the usual model: nothing, even with the outfit in the name (a port onto the usual look)
        assert_eq!(for_mod("gi", Some("Jean"), None, &usual[..2], &["Jean Sea Breeze Dandelion"]).0, None);
        // both models: works either way, nothing shown
        let both: Vec<String> = sea[..1].iter().chain(usual[..1].iter()).cloned().collect();
        assert_eq!(for_mod("gi", Some("Jean"), None, &both, &["Jean Sea Breeze"]).0, None);
        // another character's hashes don't count; unknown hashes fall back to the name
        let ellen = hashes_of("zzz", "Ellen Joe", "on-campus");
        assert_eq!(for_mod("gi", Some("Jean"), None, &ellen, &["Jean Sea Breeze"]).0.as_deref(), Some("sea-breeze-dandelion"));
        assert_eq!(for_mod("zzz", Some("Ellen Joe"), None, &h(&["0x", &ellen[0].to_uppercase()]), &["Ellen"]).0.as_deref(), Some("on-campus"));
        assert_eq!(for_mod("gi", Some("Jean"), None, &h(&["12345678"]), &["Jean"]).0, None);
    }

    #[test]
    fn a_mod_for_the_usual_look_and_an_outfit_is_for_the_usual_one() {
        // the character's page lists a mod with no outfit under the usual outfit's tab
        let sea = hashes_of("gi", "Jean", "sea-breeze-dandelion");
        let cn = hashes_of("gi", "Jean", "gunnhildrs-legacy");
        let usual = hashes_of("gi", "Jean", "default");
        let all: Vec<String> = sea[..1].iter().chain(cn[..1].iter()).chain(usual[..1].iter()).cloned().collect();
        assert_eq!(for_mod("gi", Some("Jean"), None, &all, &["Jean Sea Breeze"]).0, None);
        // two outfits and not the usual one: unsure, so the usual one too
        let two: Vec<String> = sea[..1].iter().chain(cn[..1].iter()).cloned().collect();
        assert_eq!(for_mod("gi", Some("Jean"), None, &two, &["Jean"]).0, None);
        // a pack with a folder per look
        assert_eq!(name("gi", "Jean", &["Jean dress", "Default", "Sea Breeze Dandelion"]), None);
    }

    #[test]
    fn the_users_pick_wins() {
        let sea = hashes_of("gi", "Jean", "sea-breeze-dandelion");
        assert_eq!(for_mod("gi", Some("Jean"), Some("default"), &sea, &[]), (None, true));
        assert_eq!(for_mod("gi", Some("Jean"), Some("gunnhildrs-legacy"), &sea, &[]), (Some("gunnhildrs-legacy".into()), true));
        // a pick that doesn't fit the character anymore is dropped
        assert_eq!(for_mod("gi", Some("Jean"), Some("opulent-splendor"), &sea, &[]), (Some("sea-breeze-dandelion".into()), false));
        assert_eq!(by_mod_name("ww", "Rover Female", "Perpetual Spark Rover recolor").as_deref(), Some("perpetual-spark"));
    }
}
