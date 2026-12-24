//! Whose model a hash belongs to, so the game can tell who is on screen (docs/ingame.md, "Which character is on
//! screen"). `data/characters/model-hashes.json` has the hashes from the inis of every mod on GameBanana.
//!
//! A mod's section speaks for its character only when what it changes is that character's alone. Mods also change flat
//! squares (posters, screens and effects of the whole game share one index list), faces and shadows several characters
//! wear, health bars, and pieces of another character: none of those say who is there (`Count::No`).
//!
//! gachamod also watches each character's own model by itself (`looks`), so one without a mod is seen too. Those sections
//! only note that something was drawn. Owner: INGAME area.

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
struct RawCharacter { n: u32, own: String, look: String }

/// A character gachamod watches for: `n` is their number in live.ini, `hashes` their models' index buffers.
#[derive(Debug, Clone)]
pub(crate) struct Look { pub n: u32, pub name: String, pub hashes: Vec<String> }

#[derive(Default)]
pub(crate) struct Table {
    /// hash -> the character (`norm`) whose it is
    own: HashMap<String, String>,
    shared: HashSet<String>,
    /// By number.
    pub looks: Vec<Look>,
}

impl Table {
    /// What `hash` in a mod of `character` says.
    pub fn count(&self, character: &str, hash: &str) -> Count {
        let hash = hash.trim().to_ascii_lowercase();
        if is_plain(&hash) || self.shared.contains(&hash) { return Count::No; }
        match self.own.get(&hash) {
            Some(c) if *c == norm(character) => Count::Sure,
            Some(_) => Count::No,
            None => Count::Maybe,
        }
    }

    fn build(game: &str, raw: RawGame) -> Table {
        let mut t = Table { shared: raw.shared.split_whitespace().map(String::from).collect(), ..Default::default() };
        for (name, c) in raw.characters {
            let who = norm(&name);
            for h in c.own.split_whitespace() { t.own.insert(h.into(), who.clone()); }
            t.looks.push(Look { n: c.n, name, hashes: c.look.split_whitespace().map(String::from).collect() });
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
                more = true;
                for l in t.looks.iter_mut().filter(|l| l.hashes.iter().any(|h| h == old)) { l.hashes.push((*new).into()); }
            }
            if !more { break; }
        }
        t
    }
}

pub(crate) fn table(game: &str) -> &'static Table {
    static ALL: OnceLock<HashMap<String, Table>> = OnceLock::new();
    static NONE: OnceLock<Table> = OnceLock::new();
    ALL.get_or_init(|| {
        let f: File = serde_json::from_str(DATA).unwrap_or_default();
        f.games.into_iter().map(|(g, raw)| { let t = Table::build(&g, raw); (g, t) }).collect()
    }).get(game).unwrap_or_else(|| NONE.get_or_init(Table::default))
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
        for g in ["zzz", "gi", "hsr", "ww", "ef"] {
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
                    assert!(l.hashes.iter().any(|h| of(fit).contains(h.as_str())), "{g}: {who} in {fit}");
                    outfits += 1;
                }
                let others: HashSet<&str> = looks.as_object().unwrap().keys().filter(|k| *k != "default").flat_map(|k| of(k)).collect();
                assert!(l.hashes.iter().any(|h| !others.contains(h.as_str())), "{g}: {who} as usual");
            }
        }
        assert!(outfits >= 50, "{outfits}");
    }

    #[test]
    fn every_character_is_watched_by_hashes_of_their_own() {
        for g in ["zzz", "gi", "hsr", "ww", "ef"] {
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
        assert!(watched("zzz") >= 60 && watched("gi") >= 110, "{} and {}", watched("zzz"), watched("gi"));
    }
}
