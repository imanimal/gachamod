//! Whose model a hash belongs to, so the game can tell who is on screen (docs/ingame.md, "Which character is on
//! screen"). `data/characters/model-hashes.json` has the hashes from the inis of every mod on GameBanana.
//!
//! A mod's section speaks for its character only when what it changes is that character's alone. Mods also change flat
//! squares (posters, screens and effects of the whole game share one index list), faces and shadows several characters
//! wear, health bars, and pieces of another character: none of those say who is there (`Count::No`). Neither do a
//! character's weapons, pets and what their skills leave behind (`apart`): the game draws those without them too.
//!
//! gachamod also watches each character's own model by itself (`looks`), so one without a mod is seen too, and one whose
//! mod doesn't change the model the game shows now: many have others for menus, cutscenes, a transformation or far away.
//! Every part of a body that is known is watched. Those sections only note that something was drawn. Owner: INGAME area.

use crate::aliases::norm;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const DATA: &str = include_str!("../../data/characters/model-hashes.json");

/// What a hash in a mod of a character says about who is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Count {
    /// It is this character's, and nobody else's.
    Sure,
    /// Nobody knows it: a new character, a new version of the game. Two of them in one frame count, one doesn't
    /// (unless the mod has only one).
    Maybe,
    /// Several characters, menus or places have it, or another character does.
    No,
}

#[derive(Default, Deserialize)]
struct File { games: HashMap<String, RawGame> }
#[derive(Default, Deserialize)]
struct RawGame { shared: String, characters: HashMap<String, RawCharacter> }
#[derive(Default, Deserialize)]
struct RawCharacter { n: u32, own: String, look: String, #[serde(default)] apart: String }

/// A character gachamod watches for: `n` is their number in live.ini, `hashes` their models' index buffers. `counts`: how
/// many indices a part is drawn with, where the loader skips a section that doesn't say so (`fixes::drawn_with`).
#[derive(Debug, Clone)]
pub(crate) struct Look { pub n: u32, pub name: String, pub hashes: Vec<String>, pub counts: HashMap<String, u32> }

#[derive(Default)]
pub(crate) struct Table {
    /// hash -> the character (`norm`) whose it is
    own: HashMap<String, String>,
    shared: HashSet<String>,
    /// Some character's, but also drawn without them.
    apart: HashSet<String>,
    /// By number.
    pub looks: Vec<Look>,
    /// Every hash in `looks`.
    bodies: HashSet<String>,
}

impl Table {
    /// `hash` is a part of this character's, also a weapon or a pet, and of nobody else.
    pub fn owns(&self, character: &str, hash: &str) -> bool { self.own.get(&hash.trim().to_ascii_lowercase()).is_some_and(|c| *c == norm(character)) }

    /// `hash` is a part of somebody's body: while it is drawn, that character is there.
    pub fn watches(&self, hash: &str) -> bool { self.bodies.contains(hash) }

    /// `hash` is drawn without any one character too: a plain shape, something several share, a weapon, a pet.
    pub fn says_nothing(&self, hash: &str) -> bool { is_plain(hash) || self.shared.contains(hash) || self.apart.contains(hash) }

    /// What `hash` in a mod of `character` says.
    pub fn count(&self, character: &str, hash: &str) -> Count {
        let hash = hash.trim().to_ascii_lowercase();
        if self.says_nothing(&hash) { return Count::No; }
        match self.own.get(&hash) {
            Some(c) if *c == norm(character) => Count::Sure,
            Some(_) => Count::No,
            None => Count::Maybe,
        }
    }

    /// `newer`: characters that came after this version, or whose hashes did (remote_characters.rs).
    fn build(game: &str, mut raw: RawGame, newer: Option<crate::remote_characters::Game>) -> Table {
        let mut t = Table { shared: raw.shared.split_whitespace().map(String::from).collect(), ..Default::default() };
        let mut late = Vec::new();
        if let Some(g) = newer {
            t.shared.extend(g.shared.split_whitespace().map(String::from));
            for (name, m) in g.models {
                // a number stays with its character for good
                if raw.characters.iter().any(|(other, c)| c.n == m.n && norm(other) != norm(&name)) { continue; }
                raw.characters.retain(|other, _| norm(other) != norm(&name));
                late.push((name, RawCharacter { n: m.n, own: m.own, look: m.look, apart: String::new() }));
            }
        }
        // the late ones last: a hash that changed hands is theirs
        for (name, c) in raw.characters.into_iter().chain(late) {
            let who = norm(&name);
            for h in c.own.split_whitespace() { t.own.insert(h.into(), who.clone()); }
            t.apart.extend(c.apart.split_whitespace().map(String::from));
            t.looks.push(Look { n: c.n, name, hashes: c.look.split_whitespace().map(String::from).collect(), counts: HashMap::new() });
        }
        t.looks.sort_by_key(|l| l.n);
        // a hash an update replaced: the new one is the same character's, also when the update came after the table
        let steps: Vec<(&str, &str)> = crate::fixes::became(game).collect();
        for _ in 0..8 {
            let mut more = false;
            for (old, new) in &steps {
                if t.shared.contains(*new) || t.own.contains_key(*new) || is_plain(new) { continue; }
                let Some(who) = t.own.get(*old).cloned() else { continue };
                t.own.insert((*new).into(), who);
                if t.apart.contains(*old) { t.apart.insert((*new).into()); }
                more = true;
                for l in t.looks.iter_mut().filter(|l| l.hashes.iter().any(|h| h == old)) { l.hashes.push((*new).into()); }
            }
            if !more { break; }
        }
        let (own, shared, apart) = (&t.own, &t.shared, &t.apart);
        for l in &mut t.looks { let who = norm(&l.name); l.hashes.retain(|h| own.get(h) == Some(&who) && !shared.contains(h) && !apart.contains(h) && !is_plain(h)); }
        for l in &mut t.looks { l.counts = l.hashes.iter().filter_map(|h| Some((h.clone(), crate::fixes::drawn_with(game, h)?))).collect(); }
        t.bodies = t.looks.iter().flat_map(|l| l.hashes.iter().cloned()).collect();
        t
    }
}

static TABLES: crate::patches::Tables<Table> = crate::patches::Tables::new();

/// A game's table (without anybody in it for a game that has none).
pub(crate) fn table(game: &str) -> &'static Table {
    TABLES.get(game, || {
        let mut f: File = serde_json::from_str(DATA).unwrap_or_default();
        Table::build(game, f.games.remove(game).unwrap_or_default(), crate::remote_characters::newer(game))
    })
}

pub(crate) fn forget() { TABLES.forget(); }

/// The game these hashes are from, when it isn't `game`: three or more are of characters there, and none is known here.
pub(crate) fn other_game(game: &str, hashes: &HashSet<String>) -> Option<&'static crate::games::GameDef> {
    let of = |g: &str| { let t = table(g); hashes.iter().filter(|h| !is_plain(h) && t.own.contains_key(*h)).count() };
    if of(game) > 0 || hashes.iter().any(|h| table(game).shared.contains(h)) { return None; }
    let mut there = crate::games::GAMES.iter().filter(|g| g.id != game && of(g.id) > 2);
    there.next().filter(|_| there.next().is_none())
}

/// `hash` is a plain shape's: the index list of one triangle or square in any order its corners can have, of a row of
/// squares, or a plain count. The game draws posters, screens, smoke, sword trails and its menus with those, so they match
/// everywhere and say nothing about who is there. Worked out, not listed: 23 of them turned up in real mods.
fn is_plain(hash: &str) -> bool {
    static ALL: OnceLock<HashSet<u32>> = OnceLock::new();
    hash.len() == 8 && u32::from_str_radix(hash, 16).is_ok_and(|h| ALL.get_or_init(plain).contains(&h))
}

/// How many squares in a row, and how long a plain count, are looked at.
const ROW: u32 = 1024;
const COUNT: u32 = 3072;

fn plain() -> HashSet<u32> {
    let mut out = HashSet::new();
    let corners = |n: u32, k: u32| (0..n.pow(k)).map(move |i| (0..k).map(|j| i / n.pow(j) % n).collect::<Vec<u32>>());
    let all_differ = |v: &[u32]| (1..v.len()).all(|i| !v[..i].contains(&v[i]));
    let tri: Vec<Vec<u32>> = corners(4, 3).filter(|t| all_differ(t)).collect();
    let mut lists: Vec<Vec<u32>> = corners(3, 3).chain(corners(4, 4)).filter(|t| all_differ(t)).collect();
    for a in &tri {
        lists.extend(tri.iter().map(|b| [a.as_slice(), b].concat()).filter(|s| (0..4).all(|c| s.contains(&c))));
    }
    // the two triangles of a square, in the orders tools write a row of them
    const ROWS: [[u32; 6]; 8] = [[0, 1, 2, 0, 2, 3], [0, 1, 2, 2, 3, 0], [0, 1, 2, 2, 1, 3], [0, 1, 2, 1, 3, 2], [0, 2, 1, 0, 3, 2], [0, 2, 1, 2, 3, 1], [0, 1, 3, 1, 2, 3], [0, 1, 3, 0, 3, 2]];
    for wide in [false, true] {
        let size = if wide { 4 } else { 2 };
        let more = |from: u32, list: &mut dyn Iterator<Item = u32>| list.fold(from, |c, i| crc32c(c, &i.to_le_bytes()[..size]));
        // the loader's hash: over what is in the buffer, then over how it was made (D3D11_BUFFER_DESC: size, usage, bound
        // as an index buffer, nothing else)
        let mut note = |inside: u32, len: u32| for usage in 0..2u32 {
            let made: Vec<u8> = [len * size as u32, usage, 2, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
            out.insert(crc32c(inside, &made));
        };
        for l in &lists { note(more(0, &mut l.iter().copied()), l.len() as u32); }
        for row in ROWS {
            let mut c = 0;
            for q in 0..ROW { c = more(c, &mut row.iter().map(|i| 4 * q + i)); note(c, 6 * (q + 1)); }
        }
        let mut c = 0;
        for i in 0..COUNT { c = more(c, &mut std::iter::once(i)); note(c, i + 1); }
    }
    out
}

fn crc32c(start: u32, data: &[u8]) -> u32 {
    !data.iter().fold(!start, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0x82F6_3B78 } else { c >> 1 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_shape_is_nobodys() {
        // as they are in real mods: one square (0 1 2, 0 2 3: a sign one agent carries, and every poster in the game), 2, 24
        // and 129 squares in a row, squares in other orders, and counts to 12 and 96
        for h in ["0b9bd38f", "e07d9851", "4b465238", "1c164f7f", "5fe7f21f", "f40b56b8", "e23d92fd", "afb7fde7", "a936c3b3", "f4d10c87", "f1569491"] {
            assert!(is_plain(h), "{h}");
            for (game, who) in [("zzz", "Hoshimi Miyabi"), ("gi", "Raiden Shogun"), ("nte", "Anyone")] { assert_eq!(table(game).count(who, h), Count::No, "{h}"); }
        }
        assert_eq!(table("zzz").count("Sunna", "0B9BD38F"), Count::No);
        for h in ["904ecd0f", "b3c6ea5a", "", "0b9bd38", "zzzzzzzz"] { assert!(!is_plain(h), "{h}"); }
    }

    #[test]
    fn no_plain_shape_is_in_the_table() {
        for g in ["zzz", "gi", "hsr", "ww", "ef", "hi3", "pgr"] {
            let t = table(g);
            assert!(t.own.keys().all(|h| !is_plain(h) && !t.shared.contains(h)), "{g}");
        }
    }

    #[test]
    fn a_hash_counts_only_for_its_own_character() {
        let t = table("zzz");
        assert_eq!(t.count("Sunna", "904ecd0f"), Count::Sure);
        assert_eq!(t.count("Ellen Joe", "904ecd0f"), Count::No, "a piece of someone else in Ellen's mod");
        // the health bar of the menus, in the mods of dozens of characters
        assert_eq!(t.count("Hoshimi Miyabi", "ebac056e"), Count::No);
        assert_eq!(t.count("Sunna", "00000001"), Count::Maybe);
    }

    #[test]
    fn forms_and_official_outfits_are_watched_too() {
        // Sunbringer's three forms are models of their own on one page
        let t = table("zzz");
        let look = |who: &str| t.looks.iter().find(|l| l.name == who).unwrap().hashes.clone();
        for (form, hash) in [("Eldreda", "31c1e79c"), ("Dracaene", "8242fef3"), ("Lindverne", "c0975bbf")] {
            assert!(look("Sunbringer").iter().any(|h| h == hash), "{form}");
            assert_eq!(t.count("Sunbringer", hash), Count::Sure, "{form}");
        }
        assert!(look("Cissia").len() >= 3);
        // every outfit from the game: one of the parts only it has, and for the usual look one no outfit has
        let fits: HashMap<String, serde_json::Value> = serde_json::from_str(include_str!("../../data/characters/outfit-hashes.json")).unwrap();
        let mut outfits = 0;
        for g in ["zzz", "gi", "hsr", "ww"] {
            for (who, looks) in fits[g].as_object().unwrap() {
                let Some(l) = table(g).looks.iter().find(|l| norm(&l.name) == norm(who)) else { panic!("{g}: {who} isn't watched") };
                let of = |k: &str| looks[k].as_array().map(|a| a.iter().filter_map(|h| h.as_str()).collect::<HashSet<_>>()).unwrap_or_default();
                for fit in looks.as_object().unwrap().keys().filter(|k| *k != "default") {
                    // the same meshes in other colours: seen as in the usual look
                    let recolour = (who.as_str(), fit.as_str()) == ("Komano Manato", "white-heart-silhouette");
                    assert!(recolour || l.hashes.iter().any(|h| of(fit).contains(h.as_str())), "{g}: {who} in {fit}");
                    outfits += 1;
                }
                let others: HashSet<&str> = looks.as_object().unwrap().keys().filter(|k| *k != "default").flat_map(|k| of(k)).collect();
                assert!(l.hashes.iter().any(|h| !others.contains(h.as_str())), "{g}: {who} as usual");
            }
        }
        assert!(outfits >= 50, "{outfits}");
    }

    #[test]
    fn every_model_of_a_character_is_watched() {
        // one part of each: what they are called in mods and in the model importers' lists
        for (g, who, models) in [
            // the usual one, the student in the story, the outfit; the ones for the middle and far away
            ("zzz", "Ellen Joe", &["e30fae03", "e1cc5542", "4a938c0a"][..]),
            ("zzz", "Piper Wheel", &["585da98b", "eedd4135", "0cb9d3c7"]),
            ("zzz", "Aria", &["8c5b553a", "046400d3", "845f6543"]),
            // close to the camera the pieces of a body, and all of it as one model in menus and story scenes
            ("ww", "Lupa", &["5b33088a", "c5633912"]),
            ("ww", "Carlotta", &["4ba716ae", "b4e15332"]),
            ("ww", "Lucilla", &["24d1e3e3", "356cc2a3", "3ab7eda1", "9c29365d"]),
            ("ww", "Rebecca", &["99ec9b61", "e082ca87", "aed00161", "51ce0269"]),
            // whole models that mods for everybody list too (a damage meter, a colour changer)
            ("ww", "Shorekeeper", &["0266ab77"]),
            ("ww", "Yuanwu", &["51c230c2"]),
            // a body for a skill
            ("gi", "Skirk", &["dafe18b6", "ac3db451"]),
            ("hsr", "Firefly", &["423c22f1", "3cedd48a"]),
            ("hsr", "Acheron", &["6f8c993d", "eec7e4eb"]),
            // close and far away
            ("ef", "Typhoeus", &["ddc92b8b", "6cef2edc"]),
        ] {
            let t = table(g);
            let l = t.looks.iter().find(|l| l.name == who).unwrap();
            for m in models { assert!(l.hashes.iter().any(|h| h == m), "{g}: {who} {m}, watched: {:?}", l.hashes); }
        }
    }

    #[test]
    fn endfields_parts_come_with_their_index_count() {
        // its loader finds a part by the number of indices first, and never looks at a section without it
        // a part without the number is never found, so somebody without any can't be named
        let unseen: Vec<&str> = table("ef").looks.iter().filter(|l| l.counts.is_empty()).map(|l| l.name.as_str()).collect();
        assert!(unseen.is_empty(), "{unseen:?}");
        let partly: Vec<&str> = table("ef").looks.iter().filter(|l| !l.counts.is_empty() && l.counts.len() < l.hashes.len()).map(|l| l.name.as_str()).collect();
        // some old numbers nobody could follow, beside plenty that are known
        assert_eq!(partly, ["Alesh", "Antal", "Catcher", "Lifeng"]);
        assert!(["Alesh", "Antal", "Lifeng"].iter().all(|w| table("ef").looks.iter().any(|l| l.name == *w && l.counts.len() >= 5)));
        assert!(["zzz", "gi", "hsr", "ww"].iter().all(|g| table(g).looks.iter().all(|l| l.counts.is_empty())));
    }

    #[test]
    fn weapons_and_pets_dont_say_their_character_is_there() {
        // Xiangling's bear and Furina's sea horse stay when another character is switched in; Ellen's scissors, Miyabi's sword
        for (g, who, thing) in [("gi", "Xiangling", "f05857b1"), ("gi", "Furina", "66ad7a54"), ("zzz", "Ellen Joe", "569f47ac"), ("zzz", "Hoshimi Miyabi", "562b2030")] {
            let t = table(g);
            assert!(t.owns(who, thing) && t.count(who, thing) == Count::No && !t.watches(thing), "{g}: {thing} of {who}");
        }
        // nor when an update of the game gave it another hash
        let raw = RawGame { characters: HashMap::from([("Ellen Joe".to_string(), RawCharacter { n: 1, own: "7f89a2b3 a72cfb34".into(), look: "7f89a2b3 a72cfb34".into(), apart: "a72cfb34".into() })]), ..Default::default() };
        let t = Table::build("zzz", raw, None);
        assert!(t.watches("d44a8015") && t.count("Ellen Joe", "d44a8015") == Count::Sure);
        assert!(t.owns("Ellen Joe", "e30fae03") && !t.watches("e30fae03") && t.count("Ellen Joe", "e30fae03") == Count::No);
    }

    #[test]
    fn every_character_is_watched_by_hashes_of_their_own() {
        for g in ["zzz", "gi", "hsr", "ww", "ef", "hi3", "pgr"] {
            let t = table(g);
            let mut numbers = HashSet::new();
            let mut seen: HashMap<&str, &str> = HashMap::new();
            for l in &t.looks {
                assert!(l.n > 0 && numbers.insert(l.n), "{g}: {} has no number of their own", l.name);
                for h in &l.hashes {
                    assert_eq!(t.count(&l.name, h), Count::Sure, "{g}: {h} of {}", l.name);
                    assert!(seen.insert(h, &l.name).is_none_or(|w| w == l.name), "{g}: {h} is watched for two characters");
                }
            }
        }
        let watched = |g: &str| table(g).looks.iter().filter(|l| !l.hashes.is_empty()).count();
        for (g, least) in [("zzz", 67), ("gi", 127), ("hsr", 90), ("ww", 60), ("ef", 35), ("hi3", 19), ("pgr", 5)] { assert!(watched(g) >= least, "{g}: {}", watched(g)); }
        // a section each in live.ini, which the loader reads at every start
        for g in ["zzz", "gi", "hsr", "ww", "ef", "hi3", "pgr"] {
            let (all, most) = table(g).looks.iter().fold((0, 0), |(a, m), l| (a + l.hashes.len(), m.max(l.hashes.len())));
            assert!(all <= 1000 && most <= 64, "{g}: {all} parts, {most} of one character");
        }
    }
}
