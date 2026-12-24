//! Hash changes newer than this copy of gachamod: `curated/fixes.json`, read from GitHub together with the game data
//! (remote_games.rs, the same switch in Settings). The file only says which hash became which, which pairs turned out wrong, and
//! how many indices a part is drawn with. It changes what the app knows, never a mod: a fix still waits for the player's click. One
//! entry that doesn't fit refuses the whole file, and a game whose built-in data is as new or newer leaves it aside.
//! docs/game-updates.md says how the file is made. Owner: FIXES area.

use super::{RawBlock, RawFile, RawPair, Source, DATA};
use crate::db::Db;
use crate::error::{Error, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::RwLock;

const URL: &str = "https://raw.githubusercontent.com/imanimal/gachamod/main/curated/fixes.json";
const SETTING: &str = "fixes.remote";
const MAX_BYTES: usize = 512 * 1024;
/// Per game. A big update changes a few hundred hashes.
const MAX_PAIRS: usize = 4000;
const KINDS: &[&str] = &["ib", "position", "blend", "texcoord", "draw", "main", "texture", "other"];

/// The last copy read, as text: it's parsed when something asks about hashes, not at start.
static SAVED: RwLock<Option<String>> = RwLock::new(None);

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File { updated: String, games: HashMap<String, Game> }

/// `wrong`: pairs of the built-in data or an earlier file that mods disprove: a mod gachamod changed by one gets its old hash offered back.
/// `off`: pairs with too little behind them, which are just not used any more. `counts`: index counts by hash, for a loader that
/// asks for them.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Game { version: String, pairs: Vec<Pair>, wrong: Vec<(String, String)>, off: Vec<(String, String)>, counts: HashMap<String, u32> }

/// `uses`: authors of mods first put up since the change that go by the old hash alone, and by the new one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair { version: String, old: String, new: String, character: String, part: String, kind: String, uses: [u32; 2], #[serde(default)] after: String }

/// New mods find the old hash in the game, so it isn't over.
pub(super) fn still_used([old, new]: [u32; 2]) -> bool { old >= 2 && old.saturating_mul(4) >= new }

fn parse(text: &str) -> Result<File> {
    let bad = |what: &str| Err(Error::Invalid(format!("The file with new hashes was left out: {what}")));
    if text.len() > MAX_BYTES { return bad("it is too big"); }
    let f: File = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let hash = |h: &str| h.len() == 8 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let two = |old: &str, new: &str| hash(old) && hash(new) && old != new;
    let name = |s: &str, max: usize| s.chars().count() <= max && s.chars().all(|c| c.is_alphanumeric() || " '-_.&,()[]".contains(c));
    if !date(&f.updated) { return bad("its date"); }
    for (id, g) in &f.games {
        if !DATA.iter().any(|(d, _)| d == id) { return bad("a game"); }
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

/// "2026-12-22", or "2026-12-22T18:00Z" for a second file on one day. Text order is time order.
fn date(s: &str) -> bool {
    let like = |s: &str, form: &str| s.len() == form.len() && s.bytes().zip(form.bytes()).all(|(c, f)| if f == b'0' { c.is_ascii_digit() } else { c == f });
    like(s, "0000-00-00") || like(s, "0000-00-00T00:00Z")
}

/// "3.4" as (3, 4).
pub(super) fn number(version: &str) -> Option<(u32, u32)> {
    let (a, b) = version.split_once('.')?;
    let part = |s: &str| ((1..=2).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit())).then(|| s.parse().ok()).flatten();
    Some((part(a)?, part(b)?))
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
        p.unconfirmed |= g.off.contains(&k);
    }
    // one an earlier file brought: this copy of gachamod only knows it from there
    let gone = wrong.into_iter().filter(|(_, seen)| !seen).map(|((old, new), _)| RawPair { old, new, unconfirmed: true, wrong: true, ..Default::default() });
    if let Some(b) = raw.versions.last_mut() { b.hashes.extend(gone); }
    if number(&g.version) > number(&raw.current_version) { raw.current_version = g.version; }
    if !raw.counts.is_empty() { raw.counts.extend(g.counts); }
    if g.pairs.is_empty() { return; }
    let id = "newer-hashes".to_string();
    raw.sources.push(Source {
        id: id.clone(), name: "Hashes that changed after this version came out".into(), author: "gachamod".into(), used: "data".into(),
        reviewed: "Compared with the mods on GameBanana, like the built-in pairs from there".into(), ..Default::default()
    });
    for p in g.pairs {
        let pair = RawPair { old: p.old, new: p.new, character: p.character, part: p.part, kind: p.kind, after: p.after, ..Default::default() };
        raw.versions.push(RawBlock { version: p.version, source: id.clone(), hashes: vec![pair], rules: Vec::new() });
    }
    // blocks are ranked in this order, and the ones of one version stay as they were ("1.5B" is a second 1.5)
    raw.versions.sort_by_key(|b| number(b.version.trim_end_matches(|c: char| !c.is_ascii_digit())));
}

/// Take the last copy read, when the app starts.
pub fn load(db: &Db) {
    if let (Ok(Some(text)), Ok(mut saved)) = (db.setting(SETTING), SAVED.write()) { *saved = Some(text); }
}

/// Read the file from GitHub. Checks every entry before handing it back.
pub async fn fetch(http: &reqwest::Client) -> Result<String> {
    let mut resp = http.get(URL).timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_BYTES { return Err(Error::Decode("the file with new hashes is too big".into())); }
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    parse(&text)?;
    Ok(text)
}

/// Keep a copy read by `fetch`. True when it says something new, so mods are worth checking again.
pub fn save(db: &Db, text: &str) -> Result<bool> {
    parse(text)?;
    if SAVED.read().is_ok_and(|s| s.as_deref() == Some(text)) { return Ok(false); }
    db.set_setting(SETTING, text)?;
    if let Ok(mut s) = SAVED.write() { *s = Some(text.into()); }
    super::forget_indexes();
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::{resolve, Index, Who};
    use super::*;
    use crate::aliases::Matcher;

    const ONE: &str = r#"{"updated":"2099-01-01","games":{"zzz":{"version":"9.1","pairs":[
        {"version":"9.1","old":"0a1b2c3d","new":"1a1b2c3d","character":"Ellen Joe","part":"Hair Blend","kind":"blend","uses":[0,4]},
        {"version":"9.0","old":"00112233","new":"0a1b2c3d","character":"Ellen Joe","part":"Hair Blend","kind":"blend","uses":[1,5]}],"wrong":[],"counts":{}}}}"#;

    fn index(text: &str) -> Index {
        let mut games = parse(text).unwrap().games;
        Index::build(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1, games.remove("zzz"))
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
        assert_eq!(idx.pairs, Index::build(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1, None).pairs + 2);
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
            ("2099-01-01", "soon"), ("2099-01-01", "2099-01-01T18:00"), ("\"zzz\"", "\"xyz\""), ("\"version\":\"9.1\",\"pairs\"", "\"version\":\"9\",\"pairs\""),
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
        let dir = std::env::temp_dir().join(format!("gachamod-fixes-remote-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("gachamod.db")).unwrap();
        // no game of that id is in a test that runs beside this one: the file says nothing of the real ones
        let text = r#"{"updated":"2026-12-24","games":{"hi3":{"version":"8.9"}}}"#;
        assert!(save(&db, text).is_err(), "a game without data");
        let text = r#"{"updated":"2000-01-01","games":{"gi":{"version":"1.0"}}}"#;
        assert!(save(&db, text).unwrap() && !save(&db, text).unwrap(), "the same file again is nothing new");
        assert!(newer("gi", "1999-12-31").is_some() && newer("gi", "2000-01-01").is_none() && newer("ww", "").is_none());
        *SAVED.write().unwrap() = None;
        load(&db);
        assert!(newer("gi", "1999-12-31").is_some());
        // a broken copy on disk leaves the built-in data
        db.set_setting(SETTING, "{").unwrap();
        load(&db);
        assert!(newer("gi", "").is_none());
        *SAVED.write().unwrap() = None;
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
