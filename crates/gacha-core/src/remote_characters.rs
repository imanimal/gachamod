//! Characters and outfits newer than this copy of gachamod: `curated/characters.json`, read from GitHub with the other files (patches.rs).
//! Other names for them (aliases.rs), whose model a hash is (live/who.rs), which hashes are a body (library/bodies.rs) and the official
//! outfits with their hashes (outfits.rs). So mods for a character a game update brought are sorted, told apart and switched live before
//! gachamod itself is updated.
//!
//! What the file says about a character takes the place of all the built-in data of that kind about them. One entry that doesn't fit
//! refuses the file. Only names and hashes: nothing in it is a path or a link. Owner: LIBRARY area.

use crate::aliases::{self, norm};
use crate::db::Db;
use crate::error::Result;
use crate::outfits::{Outfit, Wardrobe, DEFAULT};
use crate::patches::{self, date, hash, id, name, Dated, Saved};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) const MAX_BYTES: usize = 512 * 1024;
const MAX: usize = 600;

static SAVED: Saved<File> = Saved::new("patches.characters", include_str!("../../../curated/characters.json"), parse);

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(Serialize))]
#[serde(deny_unknown_fields)]
pub(crate) struct File { pub updated: String, pub games: HashMap<String, Game> }
impl Dated for File { fn updated(&self) -> &str { &self.updated } }

/// Lists of hashes are text with spaces between them, as in the built-in data. `shared`: hashes that say nothing, on top of the built-in
/// ones. `bodies`: by character and form. `outfit_hashes`: by character and outfit id ("default": the usual look).
#[derive(Debug, Default, Clone, Deserialize)]
#[cfg_attr(test, derive(Serialize))]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Game {
    pub names: Vec<Name>,
    pub models: BTreeMap<String, Model>,
    pub shared: String,
    pub bodies: BTreeMap<String, BTreeMap<String, String>>,
    pub outfits: Vec<Fits>,
    pub outfit_hashes: BTreeMap<String, BTreeMap<String, String>>,
}

/// As in `data/characters/<game>.json`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Name { pub name: String, #[serde(default)] pub ids: Vec<String>, #[serde(default)] pub aka: Vec<String> }

/// As in `model-hashes.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[cfg_attr(test, derive(Serialize))]
#[serde(deny_unknown_fields)]
pub(crate) struct Model { pub n: u32, pub own: String, pub look: String }

/// As in `outfits.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[cfg_attr(test, derive(Serialize))]
#[serde(deny_unknown_fields)]
pub(crate) struct Fits { pub character: String, pub outfits: Vec<Fit> }
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[cfg_attr(test, derive(Serialize))]
#[serde(deny_unknown_fields)]
pub(crate) struct Fit { pub id: String, pub name: String, #[serde(default)] pub since: String, #[serde(default)] pub aka: Vec<String> }

pub(crate) fn parse(text: &str) -> Result<File> {
    let bad = |what: &str| patches::bad("characters.json", what);
    if text.len() > MAX_BYTES { return bad("it is too big"); }
    let f: File = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    if !date(&f.updated) { return bad("its date"); }
    let called = |s: &str| name(s, 60) && !norm(s).is_empty();
    let hashes = |l: &str, max: usize| l.split_whitespace().count() <= max && l.split_whitespace().all(hash);
    // a shader's is twice as long
    let any = |l: &str, max: usize| l.split_whitespace().count() <= max && l.split_whitespace().all(|h| hash(h) || h.len() == 16 && hash(&h[..8]) && hash(&h[8..]));
    for (game, g) in &f.games {
        if !id(game) { return bad("a game"); }
        if [g.names.len(), g.models.len(), g.bodies.len(), g.outfits.len(), g.outfit_hashes.len()].iter().any(|n| *n > MAX) { return bad("too many entries"); }
        let mut seen = HashSet::new();
        for n in &g.names {
            let number = |s: &String| (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
            if !called(&n.name) || !seen.insert(norm(&n.name)) || n.ids.len().max(n.aka.len()) > 80 || !n.aka.iter().all(|a| called(a)) || !n.ids.iter().all(number) { return bad("a character's names"); }
        }
        let mut numbers = HashSet::new();
        if !g.models.iter().all(|(who, m)| called(who) && (1..10_000).contains(&m.n) && numbers.insert(m.n) && any(&m.own, 3000) && hashes(&m.look, 64)) { return bad("a character's model"); }
        if !any(&g.shared, 8000) { return bad("a hash"); }
        let form = |s: &String| s.len() <= 20 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if !g.bodies.iter().all(|(who, forms)| called(who) && forms.len() <= 20 && forms.iter().all(|(f, l)| form(f) && hashes(l, 1000))) { return bad("a character's body"); }
        for w in &g.outfits {
            let mut ids = HashSet::new();
            let fits = |o: &Fit| id(&o.id) && o.id != DEFAULT && ids.insert(o.id.clone()) && called(&o.name) && name(&o.since, 20) && o.aka.len() <= 40 && o.aka.iter().all(|a| called(a));
            if !called(&w.character) || w.outfits.len() > 60 || !w.outfits.iter().all(fits) { return bad("an outfit"); }
        }
        if !g.outfit_hashes.iter().all(|(who, looks)| called(who) && looks.len() <= 60 && looks.iter().all(|(look, l)| id(look) && hashes(l, 1000))) { return bad("an outfit's hashes"); }
    }
    Ok(f)
}

/// What the file read last says about a game, when that is newer than the built-in data.
pub(crate) fn newer(game: &str) -> Option<Game> { SAVED.newer()?.games.get(game).cloned() }

impl Game {
    pub fn add_names(self, t: &mut aliases::Table) {
        for n in self.names {
            let new = aliases::Entry { name: n.name, ids: n.ids, aka: n.aka };
            match t.characters.iter_mut().find(|e| norm(&e.name) == norm(&new.name)) { Some(e) => *e = new, None => t.characters.push(new) }
        }
    }

    /// Outfit hashes come with `list`'s own outfits or with these, so the list goes first.
    pub fn add_outfits(&self, list: &mut Vec<Wardrobe>) {
        for w in &self.outfits {
            let new = w.into();
            match list.iter_mut().find(|l| norm(&l.character) == norm(&w.character)) { Some(l) => *l = new, None => list.push(new) }
        }
    }
}

impl From<&Fits> for Wardrobe {
    fn from(w: &Fits) -> Wardrobe {
        Wardrobe { character: w.character.clone(), outfits: w.outfits.iter().map(|o| Outfit { id: o.id.clone(), name: o.name.clone(), since: (!o.since.is_empty()).then(|| o.since.clone()), aka: o.aka.clone() }).collect() }
    }
}

/// What the window has to know beside its own copy of the built-in lists (src/lib/newCharacters.ts).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Added { pub names: Vec<Name>, pub outfits: Vec<Wardrobe> }

/// By game.
pub fn added() -> BTreeMap<String, Added> {
    let Some(f) = SAVED.newer() else { return BTreeMap::new() };
    f.games.iter().map(|(g, d)| (g.clone(), Added { names: d.names.clone(), outfits: d.outfits.iter().map(Wardrobe::from).collect() }))
        .filter(|(_, a)| !a.names.is_empty() || !a.outfits.is_empty()).collect()
}

pub fn load(db: &Db) { SAVED.load(db); }

/// Keep a copy from GitHub. True when it says something new, so the mods are worth reading again.
pub fn save(db: &Db, text: &str) -> Result<bool> {
    let news = SAVED.save(db, text)?;
    if news { forget_tables(); }
    Ok(news)
}

/// Make every table that rests on these files or on the fix data again.
pub(crate) fn forget_tables() {
    aliases::forget();
    crate::outfits::forget();
    crate::live::forget_who();
    crate::library::forget_bodies();
}

#[cfg(test)]
pub(crate) fn forget() { SAVED.forget(); }

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"{"updated":"2099-01-01","games":{"hi3":{
        "names":[{"name":"Testa Nova","ids":["9001"],"aka":["新星"]}],"shared":"cc00c1d2 0123456789abcdef",
        "models":{"Testa Nova":{"n":901,"own":"cc00c1d3 cc00c1d4","look":"cc00c1d3"}},"bodies":{"Testa Nova":{"":"cc00c1d3","wings":"cc00c1d4"}},
        "outfits":[{"character":"Testa Nova","outfits":[{"id":"night-shift","name":"Night Shift"}]}],"outfit_hashes":{"Testa Nova":{"night-shift":"cc00c1d4"}}}}}"#;

    #[test]
    fn the_file_in_the_repository_is_accepted() { parse(include_str!("../../../curated/characters.json")).unwrap(); }

    #[test]
    fn one_entry_that_does_not_fit_refuses_the_whole_file() {
        assert!(parse(ONE).is_ok() && parse(&ONE.replacen("hi3", "a-game-from-2099", 1)).is_ok());
        for (from, to) in [
            ("2099-01-01", "2099"), ("\"hi3\"", "\"..\""), ("\"names\"", "\"paths\""), ("\"name\":\"Testa Nova\"", "\"name\":\"a/b\""), ("\"name\":\"Testa Nova\"", "\"name\":\"---\""), ("\"name\":\"Testa Nova\"", "\"name\":\"\""), ("\"9001\"", "\"9 1\""),
            ("新星", "https://x.example"), ("\"aka\":[\"新星\"]}", "\"aka\":[]},{\"name\":\"testa-nova\"}"), ("\"n\":901", "\"n\":0"), ("\"n\":901", "\"n\":901,\"exe\":\"x\""), ("cc00c1d3 cc00c1d4", "cc00c1d3 run"), ("\"look\":\"cc00c1d3\"", "\"look\":\"0123456789abcdef\""),
            ("0123456789abcdef", "0123456789abcde"), ("\"wings\"", "\"../x\""), ("\"night-shift\",\"name\"", "\"default\",\"name\""), ("\"Night Shift\"", "\"a\\\\b\""), ("{\"night-shift\":\"cc00c1d4\"}", "{\"Night Shift\":\"cc00c1d4\"}"),
        ] {
            let text = ONE.replacen(from, to, 1);
            assert!(text != ONE, "{from}");
            assert!(parse(&text).is_err(), "{from} > {to}");
        }
        assert!(parse(&format!("{ONE}{}", " ".repeat(MAX_BYTES))).is_err());
    }

    /// The copy this version was built with is in its data already, so only a later file counts. And a file can't take a character's number
    /// in the running game away.
    #[test]
    fn only_a_later_file_counts_and_a_number_stays_with_its_character() {
        let _turn = crate::patches::tests::alone();
        crate::fixes::forget_all();
        let dir = std::env::temp_dir().join(format!("gachamod-characters-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("gachamod.db")).unwrap();
        let ours = SAVED.bundled().unwrap().updated;
        assert!(!save(&db, &ONE.replacen("2099-01-01", &ours, 1)).unwrap() && newer("hi3").is_none() && added().is_empty());
        assert!(save(&db, ONE).unwrap() && newer("hi3").is_some() && newer("gi").is_none());
        assert!(crate::live::known_characters("hi3").iter().any(|c| c == "Testa Nova"));
        let taken = crate::live::known_characters("hi3").into_iter().find(|c| c != "Testa Nova").unwrap();
        for n in 1..20 {
            assert!(save(&db, &ONE.replacen("\"n\":901", &format!("\"n\":{n}"), 1).replacen("2099-01-01", &format!("2099-02-{n:02}"), 1)).unwrap());
            assert!(crate::live::known_characters("hi3").contains(&taken));
        }
        // back to a file that says nothing is news too
        assert!(save(&db, r#"{"updated":"2099-03-01","games":{}}"#).unwrap() && !crate::live::known_characters("hi3").iter().any(|c| c == "Testa Nova"));
        crate::fixes::forget_all();
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
