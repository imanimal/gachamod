//! What a game update changed that a new hash alone doesn't put right, newer than this copy of gachamod: `curated/rules.json`, read from
//! GitHub with the other files (patches.rs). A model that was made anew, a change some fixer makes, a part whose bones got other numbers,
//! texture slots that moved, and hashes that need more said about them than `fixes.json` can (whose table they are from, their bones).
//! A pair that isn't enough without its rule is in here with it, so nobody gets the one without the other.
//!
//! What a repair does is in the program (split.rs, slots.rs): the file says for which model, from which number to which. A fixer is named by
//! its id in the built-in data, never by a link, so the file can't bring a program gachamod wasn't built with. Entries for one version,
//! character and kind take the place of all the built-in ones, and a pair the place of the same pair there. Owner: FIXES area.

use super::remote::{ended, now_at, number, place, still_used, KINDS};
use super::slots::SlotMove;
use super::split::Split;
use super::{RawBlock, RawFile, RawPair, Source};
use crate::db::Db;
use crate::error::Result;
use crate::patches::{self, date, hash, id, name, Dated, Saved};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub(crate) const MAX_BYTES: usize = 512 * 1024;
/// Per game.
const MAX_PAIRS: usize = 4000;
const MAX_RULES: usize = 500;
/// Pairs that aren't from a table the built-in data names: compared with the mods on GameBanana, or not by anybody.
pub(super) const OURS: &str = "newer-hashes";
pub(super) const OPEN: &str = "newer-unchecked";

static SAVED: Saved<File> = Saved::new("patches.rules", include_str!("../../../../curated/rules.json"), parse);

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct File { pub updated: String, pub games: HashMap<String, Game> }
impl Dated for File { fn updated(&self) -> &str { &self.updated } }

/// `off`: version, character and kind of built-in rules that are no longer true. `slots`: in place of the built-in list.
#[derive(Debug, Default, Clone, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields, default)]
pub(super) struct Game { pub version: String, pub pairs: Vec<Pair>, pub rules: Vec<Rule>, pub off: Vec<(String, String, String)>, pub slots: Option<Vec<Slots>> }

/// As in the built-in data (`RawPair`). `source`: whose table it is from, by its id there, or `OURS` or `OPEN`.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Pair {
    pub version: String, pub old: String, pub new: String, pub character: String, pub part: String, pub kind: String, pub uses: [u32; 2], pub source: String,
    #[serde(default)] pub also: Vec<String>, #[serde(default)] pub after: String, #[serde(default)] pub bones: String,
}

/// `kind`: "model_change" is a model no fixer can bring a mod over to; every other one says what the change was. `source`: whose data it is.
/// `fixer`: the one that makes the change, by its source's id. `triggers`, `lines` and `of_kind` say which mods need it (fixes.rs `Rule`),
/// `split` what gachamod does itself. `checked`: somebody looked at a mod it was done to.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    pub version: String, pub character: String, pub kind: String, pub source: String,
    #[serde(default)] pub fixer: String, #[serde(default)] pub triggers: Vec<String>, #[serde(default)] pub lines: Option<(String, Vec<String>)>, #[serde(default)] pub of_kind: String,
    #[serde(default)] pub split: Option<Value>, #[serde(default)] pub checked: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Slots { pub version: String, pub after: i64, pub before: i64, pub from: u32, pub by: u32 }

/// "3.4", or the "1.5B" of a second table for 1.5.
pub(super) fn block(version: &str) -> bool { number(version.strip_suffix(|c: char| c.is_ascii_uppercase()).unwrap_or(version)).is_some() }

pub(super) fn parse(text: &str) -> Result<File> {
    let bad = |what: &str| patches::bad("rules.json", what);
    if text.len() > MAX_BYTES { return bad("it is too big"); }
    let f: File = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    if !date(&f.updated) { return bad("its date"); }
    let word = |s: &str| (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    for (game, g) in &f.games {
        if !id(game) { return bad("a game"); }
        if number(&g.version).is_none() { return bad("a version"); }
        if g.pairs.len() > MAX_PAIRS || g.rules.len().max(g.off.len()) > MAX_RULES || g.slots.as_ref().is_some_and(|s| s.len() > 50) { return bad("too many entries"); }
        for p in &g.pairs {
            let whose = !p.character.is_empty() || !matches!(p.kind.as_str(), "texture" | "draw");
            let said = name(&p.character, 60) && name(&p.part, 60) && p.also.len() <= 20 && p.also.iter().all(|c| !c.is_empty() && name(c, 60)) && KINDS.contains(&p.kind.as_str()) && matches!(p.bones.as_str(), "" | "no" | "maybe" | "same");
            if !block(&p.version) || !hash(&p.old) || !hash(&p.new) || p.old == p.new || !whose || !said || !id(&p.source) { return bad("a pair of hashes"); }
            if still_used(p.uses) || !p.after.is_empty() && number(&p.after).is_none() { return bad("a hash that is still in use"); }
        }
        for r in &g.rules {
            if !block(&r.version) || !name(&r.character, 60) || !word(&r.kind) || !id(&r.source) || !(r.fixer.is_empty() || id(&r.fixer)) { return bad("a rule"); }
            let lines = r.lines.as_ref().is_none_or(|(key, old)| matches!(key.as_str(), "match_first_index" | "match_index_count") && (1..=100).contains(&old.len()) && old.iter().all(|o| o.len() <= 9 && o.parse::<u32>().is_ok_and(|n| n >= 1000)));
            if r.triggers.len() > 500 || !r.triggers.iter().all(|h| hash(h)) || !lines || !(r.of_kind.is_empty() || KINDS.contains(&r.of_kind.as_str())) { return bad("what a rule goes by"); }
            if r.split.as_ref().is_some_and(|s| !Split::fits_a_model(s)) { return bad("a part's bones"); }
            // one that finds nothing, or says two things
            if (r.triggers.is_empty() && r.lines.is_none() && r.of_kind.is_empty()) != r.split.is_some() { return bad("a rule without a mod to find"); }
            // it speaks of one character's model
            if r.character.is_empty() && (r.split.is_some() || r.lines.is_some() || r.kind == "model_change") { return bad("a rule without its character"); }
        }
        if !g.off.iter().all(|(v, c, k)| block(v) && name(c, 60) && word(k)) { return bad("a rule that is off"); }
        if !g.slots.iter().flatten().all(|s| number(&s.version).is_some() && s.after >= 0 && s.after < s.before && s.from < 40 && (1..40).contains(&s.by)) { return bad("a texture slot"); }
    }
    Ok(f)
}

pub(super) fn newer(game: &str) -> Option<Game> { SAVED.newer()?.games.get(game).cloned() }

/// Put the file's changes into a game's data, each in the place of its version.
pub(super) fn merge(raw: &mut RawFile, g: Game) {
    now_at(raw, g.version);
    if let Some(s) = g.slots { raw.slots = s.into_iter().map(|s| SlotMove { version: s.version, after: s.after, before: s.before, from: s.from, by: s.by }).collect(); }
    let links: HashMap<String, String> = raw.sources.iter().map(|s| (s.id.clone(), s.url.clone())).collect();
    let called = "Changes that came after this version of gachamod".to_string();
    raw.sources.push(Source { id: OURS.into(), name: called.clone(), author: "gachamod".into(), used: "data".into(), reviewed: "Compared with the mods on GameBanana, like the built-in pairs from there".into(), ..Default::default() });
    raw.sources.push(Source { id: OPEN.into(), name: called, author: "gachamod".into(), used: "data".into(), ..Default::default() });
    let theirs = g.rules.iter().map(|r| (&r.version, &r.character, &r.kind)).chain(g.off.iter().map(|(v, c, k)| (v, c, k)));
    for (version, character, kind) in theirs {
        let is = |r: &Value, key: &str, s: &str| r.get(key).and_then(Value::as_str).unwrap_or_default() == s;
        for b in raw.versions.iter_mut().filter(|b| b.version == *version) { b.rules.retain(|r| !(is(r, "character", character) && is(r, "kind", kind))); }
    }
    // somebody this copy doesn't know would have to be named beside the fix: it comes with the next version
    let pairs: Vec<Pair> = g.pairs.into_iter().filter(|p| links.contains_key(&p.source) || p.source == OURS || p.source == OPEN).collect();
    let again: HashSet<(&str, &str, &str)> = pairs.iter().map(|p| (p.old.as_str(), p.new.as_str(), p.character.as_str())).collect();
    for b in &mut raw.versions { b.hashes.retain(|h| h.wrong || !again.contains(&(h.old.as_str(), h.new.as_str(), h.character.as_str()))); }
    for p in pairs {
        ended(raw, &p.old, &p.version);
        let pair = RawPair { old: p.old, new: p.new, character: p.character, also: p.also, part: p.part, kind: p.kind, after: p.after, bones: p.bones, ..Default::default() };
        place(raw, RawBlock { version: p.version, source: p.source, hashes: vec![pair], rules: Vec::new() });
    }
    for r in g.rules {
        // a fixer this copy doesn't know: the mod still needs it, and gachamod has nothing to run
        let tool = links.get(&r.fixer).cloned().unwrap_or_default();
        let mut v = json!({ "kind": r.kind, "character": r.character, "tool": tool, "trigger_hash": r.triggers, "trigger_kind": r.of_kind });
        if let Some((key, old)) = r.lines { v["line_prefix"] = key.into(); v["replacements"] = json!([{ "old": old }]); }
        if let Some(s) = r.split { v["split"] = s; }
        if r.checked { v["reviewed"] = "yes".into(); } else { v["unseen"] = true.into(); }
        let source = if links.contains_key(&r.source) { r.source } else { OPEN.into() };
        place(raw, RawBlock { version: r.version, source, hashes: Vec::new(), rules: vec![v] });
    }
}

pub fn load(db: &Db) { SAVED.load(db); }

/// Keep a copy from GitHub. True when it says something new, so mods are worth checking again.
pub fn save(db: &Db, text: &str) -> Result<bool> {
    let news = SAVED.save(db, text)?;
    if news { super::forget_indexes(); }
    Ok(news)
}

#[cfg(test)]
pub(super) fn forget() { SAVED.forget(); }

#[cfg(test)]
mod tests {
    use super::super::{check_mod, health_of, Check, Index, ModHealth, Newer, Who, DATA};
    use super::*;
    use crate::aliases::Matcher;
    use crate::model::ModEntry;

    const ONE: &str = r#"{"updated":"2099-01-01","games":{"zzz":{"version":"9.1",
        "pairs":[{"version":"9.1","old":"0a1b2c3d","new":"1a1b2c3d","character":"Ellen Joe","part":"Hair","kind":"blend","uses":[0,4],"source":"newer-hashes","bones":"maybe","also":["Ellen"]}],
        "rules":[{"version":"9.1","character":"Ellen Joe","kind":"model_change","source":"newer-hashes","triggers":["00112233"]},
            {"version":"9.0","character":"Ellen Joe","kind":"stride_change","source":"mod-survey","fixer":"vonks-zzz-mod-fixer","triggers":["0a1b2c3d"]},
            {"version":"9.1","character":"Belle","kind":"bones","source":"newer-hashes","checked":true,"split":{"what":"The hat hangs on the head","parts":[{"name":"Hat","hashes":{"blend":"2a1b2c3d"}}],"from":[{"old":{"3a1b2c3d":"blend"},"home":"Hat","to":[{"part":"Hat","bones":{"*":[[0,1],[1,0]]}}]}]}}],
        "off":[["2.5","Jane Doe","bones"]],
        "slots":[{"version":"9.1","after":0,"before":1766000000,"from":10,"by":1}]}}}"#;

    fn text(game: &str) -> &'static str { DATA.iter().find(|(g, _)| *g == game).unwrap().1 }
    fn with(file: &str) -> Index { Index::build(text("zzz"), Newer { rules: parse(file).unwrap().games.remove("zzz"), ..Default::default() }) }
    /// What a mod with these hashes reads as.
    fn says(idx: &Index, character: &str, hashes: &[(&str, &str)]) -> (Check, Option<ModHealth>) {
        let dir = std::env::temp_dir().join(format!("gachamod-rules-{}", crate::library::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.ini"), hashes.iter().enumerate().map(|(n, (h, line))| format!("[TextureOverridePart{n}]\nhash = {h}\n{line}\n")).collect::<String>()).unwrap();
        let m = ModEntry { id: "x".into(), path: dir.to_string_lossy().into(), character: Some(character.into()), ..Default::default() };
        let mt = Matcher::new("zzz", &[character.to_string()]);
        let c = check_mod(idx, &m, &mut Who::new(&mt));
        let h = health_of(idx, &m, &c, false, &Default::default());
        let _ = std::fs::remove_dir_all(dir);
        (c, h)
    }

    #[test]
    fn the_file_in_the_repository_is_accepted() { parse(include_str!("../../../../curated/rules.json")).unwrap(); }

    #[test]
    fn a_new_model_and_a_change_for_a_fixer_are_known_from_the_file() {
        let idx = with(ONE);
        assert_eq!(idx.current_version, "9.1");
        let (_, h) = says(&idx, "Ellen Joe", &[("00112233", "ib = ResourceA")]);
        let h = h.unwrap();
        assert_eq!((h.status.as_str(), h.needs_author, h.reasons[0].as_str()), ("unfixable", true, "The 9.1 update changed Ellen Joe's model, so this mod needs an update from the author"));
        // the hash alone wouldn't do: the fixer the built-in data knows by that name
        let h = says(&idx, "Ellen Joe", &[("0a1b2c3d", "vb2 = ResourceA")]).1.unwrap();
        assert_eq!((h.status.as_str(), h.tool.as_ref().map(|t| t.name.as_str())), ("unfixable", Some("ZZZ Mod Fixer")));
        // one from a later version of gachamod has nothing to run, and the swap still isn't made
        let h = says(&with(&ONE.replace("vonks-zzz-mod-fixer", "a-fixer-from-2099")), "Ellen Joe", &[("0a1b2c3d", "vb2 = ResourceA")]).1.unwrap();
        assert_eq!((h.status.as_str(), h.tool), ("unfixable", None));
        // what the built-in rule was, is gone; everything else is as it was
        let built_in = Index::build(text("zzz"), Newer::default());
        assert_eq!((built_in.splits.len(), idx.splits.len()), (4, 4), "Jane's went and Belle's came");
        assert!(!idx.splits.iter().any(|s| s.character == "Jane Doe") && idx.splits.iter().any(|s| s.is_old("3a1b2c3d") && s.reviewed));
        assert_eq!((idx.rules.len(), idx.slots[0].from, idx.pairs), (built_in.rules.len() + 2, 10, built_in.pairs + 1));
        let open = ONE.replace(",\"checked\":true", "");
        assert!(with(&open).splits.iter().any(|s| s.is_old("3a1b2c3d") && !s.reviewed), "nobody looked at it: a possible fix");
    }

    #[test]
    fn a_pair_says_whose_it_is_and_what_became_of_the_bones() {
        let only = |pair: &str| ONE.replace(&ONE[ONE.find("\"rules\":[").unwrap()..ONE.find("\"off\"").unwrap()], "").replace("\"source\":\"newer-hashes\",\"bones\":\"maybe\"", pair);
        let look = |pair: &str| says(&with(&only(pair)), "Ellen Joe", &[("0a1b2c3d", "vb2 = ResourceA")]).1;
        let h = look("\"source\":\"newer-hashes\",\"bones\":\"maybe\"").unwrap();
        assert_eq!((h.status.as_str(), h.reviewed, h.auto), ("broken", false, true));
        let h = look("\"source\":\"newer-hashes\"").unwrap();
        assert_eq!((h.reviewed, h.auto), (true, true));
        let h = look("\"source\":\"newer-unchecked\"").unwrap();
        assert_eq!((h.reviewed, h.auto), (false, false));
        let h = look("\"source\":\"newer-hashes\",\"bones\":\"no\"").unwrap();
        assert_eq!((h.status.as_str(), h.needs_author), ("unfixable", true));
        // somebody this version has never heard of can't be named beside the fix, so there is none
        assert!(look("\"source\":\"a-table-from-2099\"").is_none());
    }

    /// The file can say what changed, and nothing else.
    #[test]
    fn one_entry_that_does_not_fit_refuses_the_whole_file() {
        assert!(parse(ONE).is_ok());
        // games, fixers and sources of a later version are fine
        assert!(parse(&ONE.replacen("\"zzz\"", "\"new-game\"", 1)).is_ok());
        for (from, to) in [
            ("2099-01-01", "soon"), ("\"zzz\"", "\"../zzz\""), ("\"version\":\"9.1\",\n", "\"version\":\"9\",\n"), ("\"off\":", "\"run\":"), ("\"what\":", "\"exe\":\"x\",\"what\":"),
            ("0a1b2c3d", "0A1B2C3D"), ("\"uses\":[0,4]", "\"uses\":[2,4]"), ("\"uses\":[0,4],", ""), ("\"maybe\"", "\"surely\""), ("\"also\":[\"Ellen\"]", "\"also\":[\"C:\\\\x\"]"), ("\"part\":\"Hair\"", "\"part\":\"a\\nrun = x\""),
            ("\"source\":\"newer-hashes\",\"bones\"", "\"source\":\"https://x.example\",\"bones\""), ("\"source\":\"newer-hashes\",\"bones\"", "\"bones\""),
            ("\"fixer\":\"vonks-zzz-mod-fixer\"", "\"fixer\":\"https://github.com/x/y\""), ("\"fixer\":\"vonks-zzz-mod-fixer\"", "\"tool\":\"https://github.com/x/y\""), ("\"stride_change\"", "\"../x\""),
            ("\"triggers\":[\"00112233\"]", "\"triggers\":[]"), ("\"triggers\":[\"00112233\"]", "\"triggers\":[\"x\"]"), ("\"triggers\":[\"00112233\"]", "\"lines\":[\"run\",[\"1000\"]]"), ("\"triggers\":[\"00112233\"]", "\"lines\":[\"match_first_index\",[\"0\"]]"),
            ("\"checked\":true,\"split\"", "\"triggers\":[\"00112233\"],\"split\""), ("\"character\":\"Belle\"", "\"character\":\"\""),
            // a part's name ends a file's name
            ("\"name\":\"Hat\"", "\"name\":\"../Hat\""), ("\"home\":\"Hat\"", "\"home\":\"Hut\""), ("\"home\":\"Hat\"", "\"home\":\"Hat\",\"path\":\"x\""), ("[[0,1],[1,0]]", "[[0,1],[4000000000,0]]"), ("[[0,1],[1,0]]", "[[0,1],[0,2]]"),
            ("The hat hangs on the head", "https://x.example"), ("\"slots\":[{", "\"slots\":[{\"path\":\"x\","), ("\"from\":10", "\"from\":4000000000"), ("\"by\":1}", "\"by\":0}"), ("\"bones\"]]", "\"bones\",1]]"), ("[\"2.5\",", "[\"now\","),
        ] {
            let text = ONE.replacen(from, to, 1);
            assert!(text != ONE, "{from}");
            assert!(parse(&text).is_err(), "{from} > {to}");
        }
        assert!(parse(&format!("{ONE}{}", " ".repeat(MAX_BYTES))).is_err());
        let many = format!("[{}]", vec![r#"["2.5","Jane Doe","bones"]"#; MAX_RULES + 1].join(","));
        assert!(parse(&ONE.replace(r#"[["2.5","Jane Doe","bones"]]"#, &many)).is_err());
    }
}
