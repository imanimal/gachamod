//! Hash changes newer than this copy of gachamod: `curated/fixes.json`, read from GitHub with the other files (patches.rs, one switch in
//! Settings). The file only says which hash became which, which pairs turned out wrong, and
//! how many indices a part is drawn with. It changes what the app knows, never a mod: a fix still waits for the player's click. One
//! entry that doesn't fit refuses the whole file, and a game whose built-in data is as new or newer leaves it aside. A pair that needs
//! more said about it (whose table it is from, its bones) goes in `rules.json` (rules.rs).
//! docs/game-updates.md says how the file is made. Owner: FIXES area.

use super::{RawBlock, RawFile, RawPair, Source};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::patches::{date, hash};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::RwLock;

const SETTING: &str = "fixes.remote";
pub(crate) const MAX_BYTES: usize = 512 * 1024;
/// Per game. A big update changes a few hundred hashes.
const MAX_PAIRS: usize = 4000;
pub(super) const KINDS: &[&str] = &["ib", "position", "blend", "texcoord", "draw", "main", "texture", "other"];

/// The last copy read, as text: it's parsed when something asks about hashes, not at start.
static SAVED: RwLock<Option<String>> = RwLock::new(None);

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct File { pub updated: String, pub games: HashMap<String, Game> }

/// `wrong`: pairs of the built-in data or an earlier file that mods disprove: a mod gachamod changed by one gets its old hash offered back.
/// `off`: pairs with too little behind them, which are just not used any more. `counts`: index counts by hash, for a loader that
/// asks for them.
#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields, default)]
pub(super) struct Game { pub version: String, pub pairs: Vec<Pair>, pub wrong: Vec<(String, String)>, pub off: Vec<(String, String)>, pub counts: HashMap<String, u32> }

/// `uses`: authors of mods first put up since the change that go by the old hash alone, and by the new one.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Pair { pub version: String, pub old: String, pub new: String, pub character: String, pub part: String, pub kind: String, pub uses: [u32; 2], #[serde(default)] pub after: String }

/// New mods find the old hash in the game, so it isn't over.
pub(super) fn still_used([old, new]: [u32; 2]) -> bool { old >= 2 && old.saturating_mul(4) >= new }

pub(super) fn parse(text: &str) -> Result<File> {
    let bad = |what: &str| Err(Error::Invalid(format!("The file with new hashes was left out: {what}")));
    if text.len() > MAX_BYTES { return bad("it is too big"); }
    let f: File = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let two = |old: &str, new: &str| hash(old) && hash(new) && old != new;
    let name = |s: &str, max: usize| s.chars().count() <= max && s.chars().all(|c| c.is_alphanumeric() || " '-_.&,()[]".contains(c));
    if !date(&f.updated) { return bad("its date"); }
    for (id, g) in &f.games {
        // one this copy has no data for is a newer one's
        if !crate::patches::id(id) { return bad("a game"); }
        if number(&g.version).is_none() { return bad("a version"); }
        if [g.pairs.len(), g.wrong.len(), g.off.len(), g.counts.len()].iter().any(|n| *n > MAX_PAIRS) { return bad("too many entries"); }
        for p in &g.pairs {
            // a texture or a vertex limit says nothing without its character
            let whose = !p.character.trim().is_empty() || !matches!(p.kind.as_str(), "texture" | "draw");
            if number(&p.version).is_none() || !two(&p.old, &p.new) || !whose || !name(&p.character, 60) || !name(&p.part, 60) || !KINDS.contains(&p.kind.as_str()) { return bad("a pair of hashes"); }
        }
        if !g.wrong.iter().chain(&g.off).all(|(old, new)| two(old, new)) { return bad("a pair of hashes"); }
        if g.pairs.iter().any(|p| still_used(p.uses) || !p.after.is_empty() && number(&p.after).is_none()) { return bad("a hash that is still in use"); }
        if !g.counts.iter().all(|(h, n)| hash(h) && (1..10_000_000).contains(n)) { return bad("an index count"); }
    }
    Ok(f)
}

/// "3.4" as (3, 4).
pub(super) fn number(version: &str) -> Option<(u32, u32)> {
    let (a, b) = version.split_once('.')?;
    let part = |s: &str| ((1..=2).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit())).then(|| s.parse().ok()).flatten();
    Some((part(a)?, part(b)?))
}

/// Where a version comes among the data's blocks ("1.5B" is a second 1.5, and "3.21" lies between 3.2 and 3.3).
pub(super) fn order(version: &str) -> f64 { version.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(f64::MAX) }

/// The game is at `version` now, if that is later than what the data says ("unknown" is not).
pub(super) fn now_at(raw: &mut RawFile, version: String) {
    if raw.current_version.parse::<f64>().map_or(true, |v| order(&version) > v) { raw.current_version = version; }
}

/// A block goes behind the last one that isn't newer: blocks are ranked in this order, and the ones there stay as they are.
pub(super) fn place(raw: &mut RawFile, block: RawBlock) {
    let at = raw.versions.iter().rposition(|b| order(&b.version) <= order(&block.version)).map_or(0, |n| n + 1);
    raw.versions.insert(at, block);
}

/// `old` ended in `version`, so the data doesn't call it a hash of today any more.
pub(super) fn ended(raw: &mut RawFile, old: &str, version: &str) {
    for b in raw.versions.iter_mut().filter(|b| order(&b.version) <= order(version)) {
        for p in b.hashes.iter_mut().filter(|p| p.current && p.new == old) { p.current = false; }
    }
}

/// What the file read last says about a game, when that is newer than the built-in data.
pub(super) fn newer(game: &str, built_in: &str) -> Option<Game> {
    let f = parse(SAVED.read().ok()?.as_deref()?).ok()?;
    if f.updated.as_str() <= built_in { return None; }
    let mut games = f.games;
    games.remove(game)
}

/// Put the file's changes into a game's data, each in the place of its version.
pub(super) fn merge(raw: &mut RawFile, g: Game) {
    let mut wrong: HashMap<(String, String), bool> = g.wrong.into_iter().map(|p| (p, false)).collect();
    for p in raw.versions.iter_mut().flat_map(|b| &mut b.hashes) {
        let k = (p.old.clone(), p.new.clone());
        if let Some(seen) = wrong.get_mut(&k) { (p.unconfirmed, p.wrong, *seen) = (true, true, true); }
        // (one that is held for its bones is never swapped: the mod goes on saying why)
        p.unconfirmed |= p.bones != "no" && g.off.contains(&k);
    }
    // one an earlier file brought: this copy of gachamod only knows it from there
    let gone = wrong.into_iter().filter(|(_, seen)| !seen).map(|((old, new), _)| RawPair { old, new, unconfirmed: true, wrong: true, ..Default::default() });
    if let Some(b) = raw.versions.last_mut() { b.hashes.extend(gone); }
    now_at(raw, g.version);
    if !raw.counts.is_empty() { raw.counts.extend(g.counts); }
    if g.pairs.is_empty() { return; }
    let id = "newer-hashes".to_string();
    raw.sources.push(Source {
        id: id.clone(), name: "Hashes that changed after this version came out".into(), author: "gachamod".into(), used: "data".into(),
        reviewed: "Compared with the mods on GameBanana, like the built-in pairs from there".into(), ..Default::default()
    });
    for p in g.pairs {
        ended(raw, &p.old, &p.version);
        let pair = RawPair { old: p.old, new: p.new, character: p.character, part: p.part, kind: p.kind, after: p.after, ..Default::default() };
        place(raw, RawBlock { version: p.version, source: id.clone(), hashes: vec![pair], rules: Vec::new() });
    }
}

/// Take the last copy read, when the app starts.
pub fn load(db: &Db) {
    if let (Ok(Some(text)), Ok(mut saved)) = (db.setting(SETTING), SAVED.write()) { *saved = Some(text); }
}

/// Keep a copy from GitHub. True when it says something new, so mods are worth checking again.
pub fn save(db: &Db, text: &str) -> Result<bool> {
    parse(text)?;
    if SAVED.read().is_ok_and(|s| s.as_deref() == Some(text)) { return Ok(false); }
    db.set_setting(SETTING, text)?;
    if let Ok(mut s) = SAVED.write() { *s = Some(text.into()); }
    super::forget_indexes();
    Ok(true)
}

#[cfg(test)]
pub(super) fn forget() { *SAVED.write().unwrap() = None; }

#[cfg(test)]
mod tests {
    use super::super::{resolve, Index, Newer, Who, DATA};
    use super::*;
    use crate::aliases::Matcher;

    const ONE: &str = r#"{"updated":"2099-01-01","games":{"zzz":{"version":"9.1","pairs":[
        {"version":"9.1","old":"0a1b2c3d","new":"1a1b2c3d","character":"Ellen Joe","part":"Hair Blend","kind":"blend","uses":[0,4]},
        {"version":"9.0","old":"00112233","new":"0a1b2c3d","character":"Ellen Joe","part":"Hair Blend","kind":"blend","uses":[1,5]}],"wrong":[],"counts":{}}}}"#;

    fn index(text: &str) -> Index {
        let mut games = parse(text).unwrap().games;
        Index::build(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1, Newer { hashes: games.remove("zzz"), ..Default::default() })
    }

    /// FIXES_FILE: another one to try before it takes that place.
    #[test]
    fn the_file_in_the_repository_is_accepted() {
        let other = std::env::var("FIXES_FILE").ok().map(|p| std::fs::read_to_string(p).unwrap());
        parse(other.as_deref().unwrap_or(include_str!("../../../../curated/fixes.json"))).unwrap();
    }

    #[test]
    fn new_pairs_join_the_chains_in_the_order_of_their_versions() {
        let idx = index(ONE);
        let mt = Matcher::new("zzz", &["Ellen Joe".to_string()]);
        let hop = resolve(&idx, "00112233", Some("Ellen Joe"), &mut Who::new(&mt)).unwrap();
        assert_eq!((hop.new.as_str(), hop.version.as_str(), hop.reviewed), ("1a1b2c3d", "9.0", true));
        assert_eq!(idx.current_version, "9.1");
        // the built-in pairs are all still there
        assert_eq!(idx.pairs, Index::build(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1, Newer::default()).pairs + 2);
    }

    #[test]
    fn a_pair_that_turned_out_wrong_is_swapped_no_more() {
        let mt = Matcher::new("zzz", &["Belle".to_string()]);
        let old = "d7ca821f";
        let new = resolve(&index(ONE), old, Some("Belle"), &mut Who::new(&mt)).expect("an old hash of Belle's").new;
        let raw: RawFile = serde_json::from_str(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1).unwrap();
        let wrong: Vec<String> = raw.versions.iter().flat_map(|b| &b.hashes).filter(|p| p.old == old).map(|p| format!(r#"["{}","{}"]"#, p.old, p.new)).collect();
        assert!(!wrong.is_empty(), "{new}");
        let idx = index(&format!(r#"{{"updated":"2099-01-01","games":{{"zzz":{{"version":"9.1","wrong":[{}]}}}}}}"#, wrong.join(",")));
        assert!(resolve(&idx, old, Some("Belle"), &mut Who::new(&mt)).is_none());
        // and a mod that was changed by it can get its old hash back; one with too little behind it is just not used any more
        assert!(idx.wrong_ends.contains(&new));
        let idx = index(&format!(r#"{{"updated":"2099-01-01","games":{{"zzz":{{"version":"9.1","off":[{}]}}}}}}"#, wrong.join(",")));
        assert!(resolve(&idx, old, Some("Belle"), &mut Who::new(&mt)).is_none() && !idx.wrong.contains_key(old));
        // also one that only an earlier file had
        let idx = index(r#"{"updated":"2099-01-01","games":{"zzz":{"version":"9.1","wrong":[["0a1b2c3d","1a1b2c3d"]]}}}"#);
        assert_eq!(idx.wrong.get("0a1b2c3d"), Some(&vec!["1a1b2c3d".to_string()]));
    }

    /// The lists sometimes name an update long before the one that ended a hash.
    #[test]
    fn a_later_update_can_have_ended_the_hash() {
        let idx = index(&ONE.replacen("\"uses\":[1,5]", "\"uses\":[1,5],\"after\":\"9.1\"", 1));
        let mt = Matcher::new("zzz", &["Ellen Joe".to_string()]);
        let hop = resolve(&idx, "00112233", Some("Ellen Joe"), &mut Who::new(&mt)).unwrap();
        assert_eq!((hop.new.as_str(), hop.version.as_str()), ("1a1b2c3d", "9.1"));
    }

    /// Whoever writes this file can say that a hash is over, and nothing else.
    #[test]
    fn one_entry_that_does_not_fit_refuses_the_whole_file() {
        assert!(parse(ONE).is_ok());
        for (from, to) in [
            ("2099-01-01", "soon"), ("2099-01-01", "2099-01-01T18:00"), ("\"zzz\"", "\"../zzz\""), ("\"version\":\"9.1\",\"pairs\"", "\"version\":\"9\",\"pairs\""),
            ("0a1b2c3d\",\"new\":\"1a1b2c3d", "0A1B2C3D\",\"new\":\"1a1b2c3d"), ("\"new\":\"1a1b2c3d\"", "\"new\":\"1a1b2c3\""), ("\"new\":\"1a1b2c3d\"", "\"new\":\"0a1b2c3d\""),
            ("\"new\":\"1a1b2c3d\"", "\"new\":\"1a1b2c3g\""), ("\"kind\":\"blend\"", "\"kind\":\"run\""), ("\"uses\":[1,5]", "\"uses\":[1,5],\"run\":\"x.exe\""),
            ("\"character\":\"Ellen Joe\"", "\"character\":\"C:\\\\x\""), ("\"part\":\"Hair Blend\"", "\"part\":\"https://x.example\""),
            // new mods still use the old hash, or nobody counted
            ("\"uses\":[1,5]", "\"uses\":[2,8]"), (",\"uses\":[1,5]", ""), ("\"uses\":[1,5]", "\"uses\":[1,5],\"after\":\"soon\""),
            ("Ellen Joe\",\"part\":\"Hair Blend\",\"kind\":\"blend\"", "\",\"part\":\"Hair Draw\",\"kind\":\"draw\""), ("\"wrong\":[]", "\"wrong\":[[\"0a1b2c3d\",\"x\"]]"), ("\"wrong\":[]", "\"off\":[[\"0a1b2c3d\",\"0a1b2c3d\"]]"), ("\"wrong\":[]", "\"url\":\"https://x.example\""),
            ("\"counts\":{}", "\"counts\":{\"0a1b2c3d\":0}"), ("\"counts\":{}", "\"counts\":{\"..\":6}"),
        ] {
            let text = ONE.replacen(from, to, 1);
            assert!(text != ONE, "{from}");
            assert!(parse(&text).is_err(), "{from} > {to}");
        }
        let many = (0..=MAX_PAIRS).map(|i| format!(r#"["{i:08x}","ffffffff"]"#)).collect::<Vec<_>>().join(",");
        assert!(parse(&ONE.replacen("\"wrong\":[]", &format!("\"wrong\":[{many}]"), 1)).is_err());
        assert!(parse(&format!("{ONE}{}", " ".repeat(MAX_BYTES))).is_err());
    }

    #[test]
    fn a_saved_file_counts_only_when_it_is_newer_and_outlives_a_restart() {
        let _turn = crate::patches::tests::alone();
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-remote-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("gachamod.db")).unwrap();
        forget();
        // a game this copy has no data for is a newer one's
        assert!(parse(r#"{"updated":"2026-12-24","games":{"hi3":{"version":"8.9"}}}"#).is_ok());
        let text = r#"{"updated":"2000-01-01","games":{"gi":{"version":"1.0"}}}"#;
        assert!(save(&db, text).unwrap() && !save(&db, text).unwrap(), "the same file again is nothing new");
        assert!(newer("gi", "1999-12-31").is_some() && newer("gi", "2000-01-01").is_none() && newer("ww", "").is_none());
        forget();
        load(&db);
        assert!(newer("gi", "1999-12-31").is_some());
        // a broken copy on disk leaves the built-in data
        db.set_setting(SETTING, "{").unwrap();
        load(&db);
        assert!(newer("gi", "").is_none());
        forget();
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
