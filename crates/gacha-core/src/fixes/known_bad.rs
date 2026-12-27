//! What to keep away from: fixes that turned out to break mods, fixers that do more harm than good since a game update, and mods that
//! crash the game. `curated/known-bad.json`, read from GitHub with the other files (patches.rs), so a fix is off for everybody within hours
//! and without an update. It is written by hand, and it only ever stops something: a fix that is off leaves the mod as it is and says so.
//! The copy built in counts until a later one is read. Owner: FIXES area.

use super::remote::number;
use crate::db::Db;
use crate::error::Result;
use crate::model::ModSource;
use crate::patches::{self, date, id, name, Dated, Saved};
use serde::Deserialize;
use std::collections::HashMap;

pub(crate) const MAX_BYTES: usize = 256 * 1024;
const MAX: usize = 2000;

static SAVED: Saved<File> = Saved::new("patches.known-bad", BUNDLED, parse);
const BUNDLED: &str = include_str!("../../../../curated/known-bad.json");

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File { #[serde(default)] note: String, updated: String, games: HashMap<String, Game> }
impl Dated for File { fn updated(&self) -> &str { &self.updated } }

/// `note`, everywhere: why, for whoever reads the file next.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Game { fixes: Vec<Fix>, pub fixers: Vec<Fixer>, mods: Vec<Mod> }

/// gachamod's own fix for what a game version changed on a character ("": on everybody).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fix { version: String, #[serde(default)] character: String, #[serde(default)] note: String }

/// Somebody's fixer, by its source's id in the fix data.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fixer { pub fixer: String, #[serde(default)] note: String }

/// A mod on GameBanana, by its number. `since`: the game version it broke with. `before`: only copies from before that day, for one its
/// author repaired.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mod { id: u64, why: Why, #[serde(default)] since: String, #[serde(default)] before: String, #[serde(default)] note: String }

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Why {
    /// The game closes with it on.
    Crash,
    /// It can't be brought up to date, whatever its hashes say.
    Broken,
    /// It gets by as it is, and gachamod's fix breaks it.
    Fix,
}

/// `Leave`: gachamod doesn't touch it, and finds nothing wrong with it. `Harmful`: as the player reads it.
pub(super) enum About { Leave, Harmful(String) }

pub(super) fn parse(text: &str) -> Result<File> {
    let bad = |what: &str| patches::bad("known-bad.json", what);
    if text.len() > MAX_BYTES { return bad("it is too big"); }
    let f: File = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    if !date(&f.updated) { return bad("its date"); }
    let note = |s: &str| s.chars().count() <= 500;
    if !note(&f.note) { return bad("a note"); }
    for (game, g) in &f.games {
        if !id(game) { return bad("a game"); }
        if [g.fixes.len(), g.fixers.len(), g.mods.len()].iter().any(|n| *n > MAX) { return bad("too many entries"); }
        if !g.fixes.iter().all(|x| number(&x.version).is_some() && name(&x.character, 60) && note(&x.note)) { return bad("a fix"); }
        if !g.fixers.iter().all(|x| id(&x.fixer) && note(&x.note)) { return bad("a fixer"); }
        let day = |s: &str| s.is_empty() || (s.len() == 10 && midnight(s).is_some());
        if !g.mods.iter().all(|m| m.id > 0 && (m.since.is_empty() || number(&m.since).is_some()) && day(&m.before) && note(&m.note)) { return bad("a mod"); }
    }
    Ok(f)
}

/// "2026-12-25" as unix seconds.
fn midnight(day: &str) -> Option<i64> { Some(chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0)?.and_utc().timestamp()) }

impl Game {
    pub fn is_empty(&self) -> bool { self.fixes.is_empty() && self.fixers.is_empty() && self.mods.is_empty() }

    /// gachamod's fix for `version` on this character is off.
    pub fn stops(&self, version: &str, character: &str) -> bool {
        self.fixes.iter().any(|x| x.version == version.trim_end_matches(|c: char| c.is_ascii_uppercase()) && (x.character.is_empty() || crate::aliases::norm(&x.character) == crate::aliases::norm(character)))
    }

    /// What is known of this mod.
    pub fn about(&self, source: Option<&ModSource>) -> Option<About> {
        let source = source.filter(|s| s.mod_id > 0)?;
        let mine = |x: &&Mod| x.id == source.mod_id && (x.before.is_empty() || source.remote_updated.is_none_or(|t| midnight(&x.before).is_some_and(|b| t < b)));
        self.mods.iter().find(mine).map(|x| match (x.why, x.since.as_str()) {
            (Why::Fix, _) => About::Leave,
            (Why::Crash, "") => About::Harmful("This mod crashes the game".into()),
            (Why::Crash, v) => About::Harmful(format!("This mod crashes the game since {v}")),
            (Why::Broken, "") => About::Harmful("This mod doesn't work, and only the author can repair it".into()),
            (Why::Broken, v) => About::Harmful(format!("This mod doesn't work since {v}, and only the author can repair it")),
        })
    }
}

/// What is known for a game now.
pub(super) fn of(game: &str) -> Game {
    match SAVED.newer() { Some(f) => f.games.get(game).cloned(), None => SAVED.bundled().and_then(|mut f| f.games.remove(game)) }.unwrap_or_default()
}

pub fn load(db: &Db) { SAVED.load(db); }

/// Keep a copy from GitHub. True when it says something new, so mods are worth checking again.
pub fn save(db: &Db, text: &str) -> Result<bool> {
    let news = SAVED.save(db, text)?;
    if news { super::forget_indexes(); }
    Ok(news)
}

#[cfg(test)]
impl File {
    pub fn game(&self, game: &str) -> Game { self.games.get(game).cloned().unwrap_or_default() }

    /// What it stops, a line each.
    pub fn in_words(&self) -> Vec<(String, String)> {
        self.games.iter().flat_map(|(game, g)| {
            let fixes = g.fixes.iter().map(|x| format!("no fix for {} on {}", x.version, if x.character.is_empty() { "anybody" } else { &x.character }));
            let mods = g.mods.iter().map(|x| format!("mod {} {}", x.id, match x.why { Why::Crash => "is said to crash the game", Why::Broken => "is said to need its author", Why::Fix => "is left as it is" }));
            fixes.chain(g.fixers.iter().map(|x| format!("{} isn't run", x.fixer))).chain(mods).map(|l| (game.clone(), l)).collect::<Vec<_>>()
        }).collect()
    }
}
#[cfg(test)]
impl Game {
    /// Entries that name nothing the fix data has, so they would stop nothing.
    pub fn unknown_in(&self, raw: &super::RawFile) -> Vec<String> {
        let changed = |x: &&Fix| raw.versions.iter().any(|b| Game { fixes: vec![Fix { version: x.version.clone(), character: String::new(), note: String::new() }], ..Default::default() }.stops(&b.version, "")
            && (x.character.is_empty() || b.hashes.iter().map(|p| p.character.as_str()).chain(b.rules.iter().filter_map(|r| r.get("character")?.as_str())).any(|c| crate::aliases::norm(c) == crate::aliases::norm(&x.character))));
        self.fixes.iter().filter(|x| !changed(x)).map(|x| format!("no fix for {} on {:?}", x.version, x.character))
            .chain(self.fixers.iter().filter(|x| !raw.sources.iter().any(|s| s.id == x.fixer)).map(|x| format!("no fixer called {}", x.fixer))).collect()
    }
}

#[cfg(test)]
pub(super) fn forget() { SAVED.forget(); }

#[cfg(test)]
mod tests {
    use super::super::{check_mod, health_of, Index, ModHealth, Newer, Who, DATA};
    use super::*;
    use crate::aliases::Matcher;
    use crate::model::ModEntry;

    const ONE: &str = r#"{"note":"by hand","updated":"2099-01-01","games":{"zzz":{
        "fixes":[{"version":"2.5","character":"Jane Doe","note":"arms gone"}],
        "fixers":[{"fixer":"vonks-zzz-mod-fixer","note":"2099 release"}],
        "mods":[{"id":5,"why":"crash","since":"9.1","before":"2099-01-02"},{"id":6,"why":"broken"},{"id":7,"why":"fix"}]}}}"#;

    fn index(file: &str) -> Index { Index::build(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1, Newer { bad: parse(file).unwrap().games.remove("zzz").unwrap(), ..Default::default() }) }
    fn says(idx: &Index, character: &str, id: u64, updated: Option<i64>, ini: &str) -> Option<ModHealth> {
        let dir = std::env::temp_dir().join(format!("gachamod-known-bad-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), ini).unwrap();
        let source = (id > 0).then(|| ModSource { mod_id: id, remote_updated: updated, ..Default::default() });
        let m = ModEntry { id: "x".into(), path: dir.to_string_lossy().into(), character: Some(character.into()), source, ..Default::default() };
        let mt = Matcher::new("zzz", &[character.to_string()]);
        let c = check_mod(idx, &m, &mut Who::new(&mt));
        let _ = std::fs::remove_dir_all(dir);
        health_of(idx, &m, &c, false, &Default::default())
    }
    const PART: &str = "[TextureOverrideLeg]\nhash = f53b2eba\nvb2 = ResourceBlend\n";

    #[test]
    fn the_file_in_the_repository_is_accepted() { parse(BUNDLED).unwrap(); }

    #[test]
    fn a_harmful_mod_says_so_and_one_the_fix_breaks_is_left_alone() {
        let idx = index(ONE);
        let says = |id: u64, updated: Option<i64>| says(&idx, "Belle", id, updated, PART);
        // an outdated mod like any other
        assert_eq!(says(0, None).unwrap().status, "broken");
        let h = says(5, Some(1_700_000_000)).unwrap();
        assert_eq!((h.status.as_str(), h.needs_author, h.swaps, h.auto, h.tool, h.reasons), ("unfixable", true, 0, false, None, vec!["This mod crashes the game since 9.1".to_string()]));
        // the author repaired it: that copy is judged by its hashes again
        assert_eq!(says(5, Some(4_100_000_000)).unwrap().status, "broken");
        assert_eq!(says(6, None).unwrap().reasons, ["This mod doesn't work, and only the author can repair it"]);
        assert!(says(7, None).is_none());
    }

    #[test]
    fn a_fixer_that_does_harm_is_offered_nowhere() {
        let ellen = "[TextureOverrideBody]\nhash = 0a1b2c3d\nvb2 = ResourceBlend\n";
        let rules = |bad: Game| {
            let text = r#"{"updated":"2099-01-01","games":{"zzz":{"version":"9.1","pairs":[{"version":"9.1","old":"0a1b2c3d","new":"1a1b2c3d","character":"Ellen Joe","part":"","kind":"blend","uses":[0,4],"source":"newer-hashes"}],
                "rules":[{"version":"9.1","character":"Ellen Joe","kind":"stride_change","source":"newer-hashes","fixer":"vonks-zzz-mod-fixer","triggers":["0a1b2c3d"]}]}}}"#;
            Index::build(DATA.iter().find(|(g, _)| *g == "zzz").unwrap().1, Newer { rules: super::super::rules::parse(text).unwrap().games.remove("zzz"), bad, ..Default::default() })
        };
        let link = "https://github.com/Vonksdesu/ZZZ-Mod-Fixer";
        let (fine, off) = (rules(Game::default()), rules(parse(ONE).unwrap().games.remove("zzz").unwrap()));
        assert!(!fine.harms(link) && off.harms(link) && off.harms(&format!("{link}/")) && !off.harms("") && !off.harms("https://github.com/x/y"));
        assert_eq!(says(&fine, "Ellen Joe", 0, None, ellen).unwrap().tool.unwrap().url, link);
        let h = says(&off, "Ellen Joe", 0, None, ellen).unwrap();
        assert_eq!((h.status.as_str(), h.tool, h.reasons.last().unwrap().as_str()), ("unfixable", None, "ZZZ Mod Fixer breaks mods right now, so gachamod doesn't run it"));
    }

    #[test]
    fn one_entry_that_does_not_fit_refuses_the_whole_file() {
        assert!(parse(ONE).is_ok());
        for (from, to) in [
            ("2099-01-01", "today"), ("\"zzz\"", "\"C:\""), ("\"fixes\"", "\"fix\""), ("\"version\":\"2.5\"", "\"version\":\"2\""), ("\"version\":\"2.5\",", ""), ("\"Jane Doe\"", "\"a\\\\b\""), ("\"note\":\"arms gone\"", "\"url\":\"x\""),
            ("\"vonks-zzz-mod-fixer\"", "\"https://x.example\""), ("\"id\":5", "\"id\":0"), ("\"id\":5", "\"id\":-5"), ("\"crash\"", "\"delete\""), ("\"since\":\"9.1\"", "\"since\":\"soon\""), ("2099-01-02", "2099-13-02"), ("2099-01-02", "2099-1-2"),
        ] {
            let text = ONE.replacen(from, to, 1);
            assert!(text != ONE, "{from}");
            assert!(parse(&text).is_err(), "{from} > {to}");
        }
        assert!(parse(&ONE.replace("by hand", &"x".repeat(501))).is_err() && parse(&format!("{ONE}{}", " ".repeat(MAX_BYTES))).is_err());
    }
}
