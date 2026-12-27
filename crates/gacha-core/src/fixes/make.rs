//! Makes the files players get without an update (patches.rs) from the data in this tree and the data of a release: what changed since.
//! `node scripts/patches.mjs` runs `the_files_for_players` and puts the result in `curated/`. It stops when a file would tell a player's
//! gachamod something else than this tree's data says: the release's data with the files put into it has to come out the same.
//! Only in test builds. Owner: FIXES area.

use super::remote::{self, number, order, still_used};
use super::rules::{self, OPEN, OURS};
use super::*;
use crate::aliases::{norm, Matcher};
use crate::remote_characters as people;
use std::fmt::Write;

/// What one game's files say, what can only come with a release, and what must not go out. `left`: pairs and rules that wait for the release.
#[derive(Default)]
struct Made { hashes: remote::Game, rules: rules::Game, later: Vec<String>, stop: Vec<String>, left: (BTreeSet<(Key, String)>, BTreeSet<Key>) }

type Key = (String, String, String);

fn plain(version: &str) -> String { version.trim_end_matches(|c: char| !c.is_ascii_digit()).to_string() }

/// The pairs in use by their hashes and character (two sources can have the same one), and the two hashes of the ones that turned out wrong.
type Pairs<'a> = BTreeMap<Key, Vec<(&'a RawBlock, &'a RawPair)>>;
fn pairs(raw: &RawFile) -> (Pairs<'_>, BTreeSet<(String, String)>) {
    let (mut live, mut wrong) = (Pairs::new(), BTreeSet::new());
    for b in &raw.versions {
        for p in &b.hashes {
            if p.wrong { wrong.insert((p.old.clone(), p.new.clone())); }
            if !p.unconfirmed && p.old != p.new { live.entry((p.old.clone(), p.new.clone(), p.character.clone())).or_default().push((b, p)); }
        }
    }
    (live, wrong)
}

/// The rules that say something to the program, by version, character and kind.
fn rules_of(raw: &RawFile, known: &RawFile, later: &mut Vec<String>) -> BTreeMap<Key, Vec<rules::Rule>> {
    let mut out: BTreeMap<Key, Vec<rules::Rule>> = BTreeMap::new();
    for b in &raw.versions {
        for r in &b.rules {
            let get = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            let split = r.get("split").filter(|s| Split::read(s).is_some()).cloned().map(|mut s| {
                // where the numbers are from is for people
                if let Some(l) = s.get_mut("from").and_then(Value::as_array_mut) { for f in l { if let Some(f) = f.as_object_mut() { f.remove("source"); } } }
                s
            });
            let (mut triggers, mut lines, mut of_kind) = goes_by(r);
            if split.is_some() { (triggers, lines, of_kind) = (Vec::new(), None, String::new()); }
            if triggers.is_empty() && lines.is_none() && of_kind.is_empty() && split.is_none() { continue; }
            let key = (b.version.clone(), get("character"), get("kind"));
            let link = get("tool").split_whitespace().find(|w| w.starts_with("http")).unwrap_or_default().trim_end_matches('/').to_lowercase();
            let fixer = known.sources.iter().find(|s| !link.is_empty() && s.url.trim_end_matches('/').to_lowercase() == link).map(|s| s.id.clone()).unwrap_or_default();
            if fixer.is_empty() && !link.is_empty() { later.push(format!("the fixer {link}, which their version doesn't know: mods it is for are found, and gachamod can't run it")); }
            let reviewed = raw.sources.iter().any(|s| s.id == b.source && !s.reviewed.trim().is_empty());
            out.entry(key.clone()).or_default().push(rules::Rule {
                version: key.0, character: key.1, kind: key.2, source: b.source.clone(), fixer, triggers, lines, of_kind,
                checked: split.is_some() && (reviewed && r.get("unseen").is_none() || !get("reviewed").is_empty()), split,
            });
        }
    }
    out
}

/// `was`: the release's data, `now`: this tree's. `told`: pairs an earlier file brought.
fn make(was: &RawFile, now: &RawFile, told: &BTreeSet<(String, String)>) -> Made {
    let mut m = Made::default();
    let version = plain(&now.current_version);
    let version = if number(&version).is_some() { version } else { now.versions.last().map(|b| plain(&b.version)).unwrap_or_default() };
    (m.hashes.version, m.rules.version) = (version.clone(), version);
    let source = |raw: &RawFile, id: &str| raw.sources.iter().find(|s| s.id == id).map(|s| (!s.reviewed.trim().is_empty(), s.credit));
    // whose table it is, as a player's version can know it. None: its author has to be named beside every fix by it, and that version
    // has never heard of them
    let from = |id: &str| -> Option<String> {
        let ours = source(now, id).unwrap_or_default();
        if source(was, id) == Some(ours) { return Some(id.into()); }
        if ours.1 { return None; }
        Some(if ours.0 { OURS } else { OPEN }.into())
    };
    let mut waits: BTreeMap<String, (usize, usize)> = BTreeMap::new();

    let (old_rules, new_rules) = (rules_of(was, was, &mut Vec::new()), rules_of(now, was, &mut m.later));
    let text = |l: Option<&Vec<rules::Rule>>| l.map(|l| { let mut t: Vec<String> = l.iter().map(|r| serde_json::to_string(r).unwrap()).collect(); t.sort(); t });
    for key in old_rules.keys().chain(new_rules.keys()).collect::<BTreeSet<_>>() {
        if text(old_rules.get(key)) == text(new_rules.get(key)) { continue; }
        let Some(l) = new_rules.get(key) else { m.rules.off.push(key.clone()); continue };
        // all of them or none: they take the place of the ones there
        if let Some(r) = l.iter().find(|r| from(&r.source).is_none()) {
            waits.entry(r.source.clone()).or_default().1 += l.len();
            m.left.1.insert(key.clone());
            continue;
        }
        m.rules.rules.extend(l.iter().filter_map(|r| Some(rules::Rule { source: from(&r.source)?, ..r.clone() })));
    }
    // a hash one of these rules is about doesn't go out without it
    let about = |r: &rules::Rule, p: &RawPair| r.of_kind == p.kind || r.triggers.contains(&p.old) || r.split.as_ref().is_some_and(|s| s.to_string().contains(&p.old));
    let waiting: Vec<&rules::Rule> = m.left.1.iter().filter_map(|k| new_rules.get(k)).flatten().collect();
    let ruled = |p: &RawPair| m.rules.rules.iter().any(|r| about(r, p));

    let ((had, _), (have, wrong)) = (pairs(was), pairs(now));
    let says = |raw: &RawFile, b: &RawBlock, p: &RawPair| (b.version.clone(), p.kind.clone(), p.after.clone(), p.bones.clone(), p.also.clone(), source(raw, &b.source));
    for (key, all) in &have {
        let before: BTreeSet<_> = had.get(key).into_iter().flatten().map(|(b, p)| says(was, b, p)).collect();
        let mut l: Vec<&(&RawBlock, &RawPair)> = all.iter().filter(|(b, p)| {
            if before.contains(&says(now, b, p)) { return true; }
            // without the rule the hash alone would break the mod, unless the pair itself says that it's held
            let rule = waiting.iter().find(|r| p.bones != "no" && about(r, p)).map(|r| r.source.clone());
            let Some(whose) = rule.or_else(|| from(&b.source).is_none().then(|| b.source.clone())) else { return true };
            waits.entry(whose).or_default().0 += 1;
            m.left.0.insert((key.clone(), b.source.clone()));
            false
        }).collect();
        l.sort_by_key(|(b, _)| &b.source);
        if l.is_empty() || l.iter().map(|(b, p)| says(now, b, p)).collect::<BTreeSet<_>>() == before { continue; }
        let alone = l.len() == 1 && !had.contains_key(key);
        // swapped until now, and it bends the mod: 1.0.0-alpha.4 reads only this file
        if !before.is_empty() && before.iter().all(|s| s.3 != "no") && l.iter().any(|(_, p)| p.bones == "no") { m.hashes.off.push((key.0.clone(), key.1.clone())); }
        for (b, p) in l {
            let what = format!("{} {} {} {} > {}", b.version, p.character, p.part, p.old, p.new);
            match p.uses {
                None => { m.stop.push(format!("{what}: nobody counted who still uses the old hash (undo_pairs.py write=1)")); continue; }
                Some(u) if still_used(u) => { m.stop.push(format!("{what}: new mods still use the old hash")); continue; }
                _ => {}
            }
            let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").chars().map(|c| if c.is_alphanumeric() || " '-_.&,()[]".contains(c) { c } else { ' ' }).take(60).collect::<String>().trim().to_string();
            let uses = p.uses.unwrap_or_default();
            let simple = alone && source(now, &b.source) == Some((true, false)) && matches!(p.bones.as_str(), "" | "same") && p.also.is_empty() && !ruled(p) && number(&b.version).is_some();
            if simple {
                m.hashes.pairs.push(remote::Pair { version: b.version.clone(), old: p.old.clone(), new: p.new.clone(), character: clean(&p.character), part: clean(&p.part), kind: p.kind.clone(), uses, after: p.after.clone() });
            } else {
                let source = from(&b.source).unwrap_or_else(|| OPEN.into());
                m.rules.pairs.push(rules::Pair { version: b.version.clone(), old: p.old.clone(), new: p.new.clone(), character: clean(&p.character), part: clean(&p.part), kind: p.kind.clone(), uses, source, also: p.also.clone(), after: p.after.clone(), bones: p.bones.clone() });
            }
        }
    }
    // the app takes a pair out by its hashes alone, so one that is right for another character stays in
    let still: BTreeSet<(String, String)> = have.keys().map(|k| (k.0.clone(), k.1.clone())).collect();
    for gone in had.keys().map(|k| (k.0.clone(), k.1.clone())).chain(told.iter().cloned()).collect::<BTreeSet<_>>().difference(&still) {
        if wrong.contains(gone) { m.hashes.wrong.push(gone.clone()); } else { m.hashes.off.push(gone.clone()); }
    }
    for (id, (pairs, rules)) in waits { m.later.push(format!("{pairs} hashes and {rules} rules that rest on {id}, whose author has to be named beside every fix by them, and that version doesn't know them")); }
    m.hashes.off.sort();
    m.hashes.off.dedup();
    let by = |v: &str| (order(v) * 1000.0) as u64;
    m.hashes.pairs.sort_by_key(|p| (by(&p.version), p.character.clone(), p.part.clone(), p.old.clone()));
    m.rules.pairs.sort_by_key(|p| (by(&p.version), p.character.clone(), p.part.clone(), p.old.clone()));

    m.hashes.counts = now.counts.iter().filter(|(h, n)| was.counts.get(*h) != Some(n)).map(|(h, n)| (h.clone(), *n)).collect();
    if was.counts.is_empty() && !m.hashes.counts.is_empty() { m.hashes.counts.clear(); m.later.push("index counts, which their version doesn't have for this game".into()); }
    if was.slots != now.slots { m.rules.slots = Some(now.slots.iter().map(|s| rules::Slots { version: s.version.clone(), after: s.after, before: s.before, from: s.from, by: s.by }).collect()); }
    if (was.minor.percent, was.minor.textures) != (now.minor.percent, now.minor.textures) { m.later.push("when a mod counts as only a little out of date".into()); }
    if (&was.counts_since, &was.counts_tool) != (&now.counts_since, &now.counts_tool) { m.later.push("since when the loader needs index counts, and the fixer for that".into()); }
    if was.cuts != now.cuts { m.later.push("parts an update cut in two".into()); }
    m
}

impl Made {
    fn empty(&self) -> bool {
        let (h, r) = (&self.hashes, &self.rules);
        h.pairs.is_empty() && h.wrong.is_empty() && h.off.is_empty() && h.counts.is_empty() && r.pairs.is_empty() && r.rules.is_empty() && r.off.is_empty() && r.slots.is_none()
    }
}

/// What gachamod would do by an index: where each hash goes and how sure it is, what each rule and repair is about.
fn does(game: &str, idx: &Index) -> BTreeSet<String> {
    let everybody: BTreeSet<String> = idx.steps.values().flatten().map(|s| s.character.clone()).collect();
    let mt = Matcher::new(game, &[]);
    let mut who = Who::new(&mt);
    let mut out = BTreeSet::new();
    let credit = |c: &BTreeSet<usize>| c.iter().map(|n| idx.sources[*n].id.clone()).collect::<Vec<_>>().join("+");
    for h in idx.steps.keys() {
        let whose: BTreeSet<&String> = idx.steps[h].iter().flat_map(|s| s.also.iter().chain([&s.character])).filter(|c| everybody.contains(*c)).collect();
        for c in whose.into_iter().map(|c| who.of(c)).collect::<BTreeSet<_>>() {
            let Some(hop) = resolve(idx, h, c.as_deref(), &mut who) else { continue };
            let bones = on_the_way(idx, h, |s| s.held).map(|s| s.version.clone());
            out.insert(format!("{h} of {} becomes {} since {} (checked {}, {}, by {}, bones {bones:?})", c.unwrap_or_default(), hop.new, hop.version, hop.reviewed, hop.sure, credit(&hop.credits)));
        }
    }
    for r in &idx.rules {
        let mut t = r.triggers.clone();
        t.sort();
        // a fixer is told by its link. The data may say more behind it
        out.insert(format!("rule {} {} model {} tool {} by {t:?} {:?} {}", r.version, r.character, r.model, idx.tool_link(&r.tool).url, r.lines, r.of_kind));
    }
    for s in &idx.splits {
        let mut olds: Vec<String> = idx.steps.keys().filter(|h| s.is_old(h)).cloned().collect();
        olds.sort();
        out.insert(format!("repair {} {} \"{}\" checked {} by {:?} {olds:?}", s.version, s.character, s.what, s.reviewed, s.credit.map(|n| &idx.sources[n].id)));
    }
    let mut counts: Vec<_> = idx.counts.iter().collect();
    counts.sort();
    out.insert(format!("{counts:?} {:?} {:?} {}", idx.slots, idx.cuts, plain(&idx.current_version)));
    out
}

/// What a player's version would do otherwise than this one, with the files. What waits for the release is left out of both.
fn differs(game: &str, was: &str, now: &str, m: Made) -> Vec<String> {
    let mut data: Value = serde_json::from_str(now).unwrap();
    let get = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    for b in data["versions"].as_array_mut().into_iter().flatten() {
        let (version, source) = (get(b, "version"), get(b, "source"));
        if let Some(l) = b.get_mut("hashes").and_then(Value::as_array_mut) { l.retain(|p| !m.left.0.contains(&((get(p, "old"), get(p, "new"), get(p, "character")), source.clone()))); }
        if let Some(l) = b.get_mut("rules").and_then(Value::as_array_mut) { l.retain(|r| !m.left.1.contains(&(version.clone(), get(r, "character"), get(r, "kind")))); }
    }
    let now = &data.to_string();
    let theirs = does(game, &Index::build(was, Newer { hashes: Some(m.hashes), rules: Some(m.rules), ..Default::default() }));
    let ours = does(game, &Index::build(now, Newer::default()));
    ours.difference(&theirs).map(|s| format!("missing: {s}")).chain(theirs.difference(&ours).map(|s| format!("only with the files: {s}"))).collect()
}

/// Characters and outfits that changed. `file`: one of `data/characters` of the release (true) or of this tree.
fn characters(game: &str, file: &dyn Fn(bool, &str) -> Value, later: &mut Vec<String>) -> people::Game {
    let mut out = people::Game::default();
    let read = |then: bool| serde_json::from_value::<crate::aliases::Table>(file(then, game)).unwrap_or_default();
    let (was, now) = (read(true), read(false));
    let same = |a: &crate::aliases::Entry, b: &crate::aliases::Entry| (&a.name, &a.ids, &a.aka) == (&b.name, &b.ids, &b.aka);
    if file(true, game).is_null() && !now.characters.is_empty() { later.push("other names for a game the released version has none for".into()); }
    else { for e in now.characters.iter().filter(|e| !was.characters.iter().any(|o| same(o, e))) { out.names.push(people::Name { name: e.name.clone(), ids: e.ids.clone(), aka: e.aka.clone() }); } }
    let words = |v: &Value| v.as_str().unwrap_or_default().split_whitespace().map(String::from).collect::<BTreeSet<_>>();
    let line = |v: &Value| words(v).into_iter().collect::<Vec<_>>().join(" ");
    let map = |v: Value| match v { Value::Object(m) => m, _ => Default::default() };
    let (m0, m1) = (file(true, "model-hashes")["games"][game].clone(), file(false, "model-hashes")["games"][game].clone());
    out.shared = words(&m1["shared"]).difference(&words(&m0["shared"])).cloned().collect::<Vec<_>>().join(" ");
    let old = map(m0["characters"].clone());
    for (who, c) in map(m1["characters"].clone()) {
        let n = c["n"].as_u64().unwrap_or(0) as u32;
        if old.get(&who).is_some_and(|o| o["n"] == c["n"] && words(&o["own"]) == words(&c["own"]) && words(&o["look"]) == words(&c["look"])) { continue; }
        if let Some((other, _)) = old.iter().find(|(o, c0)| norm(o) != norm(&who) && c0["n"] == c["n"]) { later.push(format!("the model of {who}, who has the number {n} that was {other}'s")); continue; }
        out.models.insert(who, people::Model { n, own: line(&c["own"]), look: line(&c["look"]) });
    }
    let bodies = |then: bool| map(file(then, "body-hashes")["games"][game].clone());
    let old = bodies(true);
    for (who, forms) in bodies(false) {
        if old.get(&who) != Some(&forms) { out.bodies.insert(who, map(forms).iter().map(|(f, l)| (f.clone(), line(l))).collect()); }
    }
    let fits = |then: bool| serde_json::from_value::<Vec<crate::outfits::Wardrobe>>(file(then, "outfits")["games"][game].clone()).unwrap_or_default();
    let old = fits(true);
    for w in fits(false).iter().filter(|w| !old.contains(w)) {
        out.outfits.push(people::Fits { character: w.character.clone(), outfits: w.outfits.iter().map(|o| people::Fit { id: o.id.clone(), name: o.name.clone(), since: o.since.clone().unwrap_or_default(), aka: o.aka.clone() }).collect() });
    }
    let looks = |then: bool| map(file(then, "outfit-hashes")[game].clone());
    let old = looks(true);
    for (who, l) in looks(false) {
        if old.get(&who) != Some(&l) { out.outfit_hashes.insert(who, map(l).iter().map(|(look, h)| (look.clone(), h.as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" "))).collect()); }
    }
    out
}

fn no_people(g: &people::Game) -> bool { g.names.is_empty() && g.models.is_empty() && g.shared.is_empty() && g.bodies.is_empty() && g.outfits.is_empty() && g.outfit_hashes.is_empty() }

/// A file as text: one entry to a line, so a change of it can be read, and without what says nothing.
fn written(updated: &str, games: BTreeMap<&str, Value>) -> String {
    const EMPTY: [&str; 11] = ["after", "also", "bones", "fixer", "triggers", "lines", "of_kind", "split", "checked", "ids", "since"];
    fn short(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.retain(|k, v| !(EMPTY.contains(&k.as_str()) && (v.is_null() || *v == Value::Bool(false) || v.as_str() == Some("") || v.as_array().is_some_and(Vec::is_empty))));
                m.values_mut().for_each(short);
            }
            Value::Array(l) => l.iter_mut().for_each(short),
            _ => {}
        }
    }
    let mut out = format!("{{\n  \"updated\": \"{updated}\",\n  \"games\": {{");
    for (i, (game, mut v)) in games.into_iter().enumerate() {
        short(&mut v);
        let _ = write!(out, "{}\n    \"{game}\": {{", if i > 0 { "," } else { "" });
        let parts = v.as_object().cloned().unwrap_or_default();
        for (i, (key, part)) in parts.iter().filter(|(_, p)| !p.is_null()).enumerate() {
            let _ = write!(out, "{}\n      \"{key}\": ", if i > 0 { "," } else { "" });
            let lines: Vec<String> = match part {
                Value::Array(l) => l.iter().map(Value::to_string).collect(),
                Value::Object(m) if key != "counts" => m.iter().map(|(k, v)| format!("{}: {v}", Value::from(k.as_str()))).collect(),
                _ => Vec::new(),
            };
            let (open, close) = if part.is_array() { ('[', ']') } else { ('{', '}') };
            if lines.is_empty() { let _ = write!(out, "{part}"); } else { let _ = write!(out, "{open}\n        {}\n      {close}", lines.join(",\n        ")); }
        }
        out.push_str("\n    }");
    }
    if !out.ends_with('{') { out.push_str("\n  "); }
    out.push_str("}\n}\n");
    out
}

fn list(names: impl Iterator<Item = String>) -> String {
    let all: BTreeSet<String> = names.map(|n| if n.is_empty() { "things nobody else has".into() } else { n }).collect();
    let shown: Vec<String> = all.iter().take(12).cloned().collect();
    if all.len() > 12 { format!("{} and {} more", shown.join(", "), all.len() - 12) } else { shown.join(", ") }
}

/// What players get, in words.
fn told(m: &Made, p: &people::Game) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |n: usize, one: &str, many: &str, who: String| if n > 0 { out.push(format!("{n} {}{}", if n == 1 { one } else { many }, if who.is_empty() { String::new() } else { format!(": {who}") })); };
    let (h, r) = (&m.hashes, &m.rules);
    say(h.pairs.len(), "hash that changed", "hashes that changed", list(h.pairs.iter().map(|p| p.character.clone())));
    let sure = |p: &&rules::Pair| matches!(p.bones.as_str(), "" | "same") && p.source != OPEN;
    say(r.pairs.iter().filter(sure).count(), "changed hash with more said about it", "changed hashes with more said about them", list(r.pairs.iter().filter(sure).map(|p| p.character.clone())));
    say(r.pairs.iter().filter(|p| !sure(p) && p.bones != "no").count(), "changed hash that is only a possible fix", "changed hashes that are only possible fixes", list(r.pairs.iter().filter(|p| !sure(p) && p.bones != "no").map(|p| p.character.clone())));
    say(r.pairs.iter().filter(|p| p.bones == "no").count(), "changed hash whose bones nobody knows, so its mods are left alone", "changed hashes whose bones nobody knows, so their mods are left alone", list(r.pairs.iter().filter(|p| p.bones == "no").map(|p| p.character.clone())));
    say(h.wrong.len(), "earlier fix that was wrong and is offered to be taken back", "earlier fixes that were wrong and are offered to be taken back", String::new());
    say(h.off.len(), "earlier fix that isn't made any more", "earlier fixes that aren't made any more", String::new());
    say(h.counts.len(), "index count", "index counts", String::new());
    let of = |f: &dyn Fn(&rules::Rule) -> bool| { let l: Vec<&rules::Rule> = r.rules.iter().filter(|r| f(r)).collect(); (l.len(), list(l.iter().map(|r| format!("{} {}", r.character, r.version)))) };
    let (n, who) = of(&|r| r.split.is_some() && r.checked); say(n, "repair of a model with other bones", "repairs of models with other bones", who);
    let (n, who) = of(&|r| r.split.is_some() && !r.checked); say(n, "repair nobody has seen in the game, offered as a possible fix", "repairs nobody has seen in the game, offered as possible fixes", who);
    let (n, who) = of(&|r| r.kind == "model_change"); say(n, "model that is new, so its mods need their author", "models that are new, so their mods need their author", who);
    let (n, who) = of(&|r| r.split.is_none() && r.kind != "model_change"); say(n, "change that needs somebody's fixer", "changes that need somebody's fixer", who);
    say(r.off.len(), "rule that is no longer true", "rules that are no longer true", list(r.off.iter().map(|(v, c, _)| format!("{c} {v}"))));
    say(r.slots.as_ref().map_or(0, Vec::len), "move of the texture slots", "moves of the texture slots", String::new());
    say(p.names.len(), "character with new or other names", "characters with new or other names", list(p.names.iter().map(|n| n.name.clone())));
    say(p.models.len(), "character's model", "characters' models", list(p.models.keys().cloned()));
    say(p.bodies.len(), "character's body", "characters' bodies", list(p.bodies.keys().cloned()));
    say(p.outfits.iter().map(|w| w.outfits.len()).sum(), "official outfit in the lists that changed", "official outfits in the lists that changed", list(p.outfits.iter().map(|w| w.character.clone())));
    out
}

fn games() -> Vec<String> { let mut l: BTreeSet<String> = DATA.iter().map(|(g, _)| g.to_string()).collect(); l.extend(crate::aliases::games().map(String::from)); l.into_iter().collect() }

/// PATCHES_SINCE: a folder with the release's `data` (`fixes/`, `characters/`). PATCHES_CURATED: the folder with the files, which this
/// writes to. PATCHES_DATE: when, "2026-12-25T18:00Z".
#[test]
#[ignore = "scripts/patches.mjs runs it"]
fn the_files_for_players() {
    let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} isn't set: node scripts/patches.mjs"));
    let (since, curated, date) = (PathBuf::from(env("PATCHES_SINCE")), PathBuf::from(env("PATCHES_CURATED")), env("PATCHES_DATE"));
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let text = |then: bool, part: &str, name: &str| std::fs::read_to_string((if then { &since } else { &here }).join(part).join(format!("{name}.json"))).ok();
    let json = |then: bool, name: &str| text(then, "characters", name).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let before = |file: &str| std::fs::read_to_string(curated.join(file)).unwrap_or_default();
    let mut told_before: HashMap<String, BTreeSet<(String, String)>> = HashMap::new();
    for (g, f) in remote::parse(&before("fixes.json")).map(|f| f.games).unwrap_or_default() { told_before.entry(g).or_default().extend(f.pairs.into_iter().map(|p| (p.old, p.new)).chain(f.wrong)); }
    for (g, f) in rules::parse(&before("rules.json")).map(|f| f.games).unwrap_or_default() { told_before.entry(g).or_default().extend(f.pairs.into_iter().map(|p| (p.old, p.new))); }

    let (mut hashes, mut rest, mut who) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let (mut stop, mut later) = (Vec::new(), Vec::new());
    let games = games();
    for game in &games {
        let name = crate::games::def(game).map_or(game.as_str(), |g| g.name);
        let mut m = Made::default();
        if let Some(now) = text(false, "fixes", game) {
            match text(true, "fixes", game) {
                None => later.push(format!("{name}: fixes for a game the released version has none for")),
                Some(was) => {
                    let read = |t: &str| serde_json::from_str::<RawFile>(t).unwrap();
                    let none = BTreeSet::new();
                    let before = told_before.get(game).unwrap_or(&none);
                    m = make(&read(&was), &read(&now), before);
                    // a second time for the comparison: it takes them apart
                    let other = differs(game, &was, &now, make(&read(&was), &read(&now), before));
                    if m.stop.is_empty() && !other.is_empty() { stop.extend(other.iter().take(20).map(|s| format!("{name}: {s}"))); stop.push(format!("{name}: {} differences to this tree's data", other.len())); }
                }
            }
        }
        let p = characters(game, &json, &mut m.later);
        stop.extend(m.stop.iter().map(|s| format!("{name}: {s}")));
        later.extend(m.later.iter().map(|s| format!("{name}: {s}")));
        let lines = told(&m, &p);
        if !lines.is_empty() { println!("\n{name}{}", if m.hashes.version.is_empty() { String::new() } else { format!(" (the data is for {})", m.hashes.version) }); }
        for l in lines { println!("  {l}"); }
        let nothing = m.empty();
        let Made { hashes: h, rules: r, .. } = m;
        if !nothing {
            if !(h.pairs.is_empty() && h.wrong.is_empty() && h.off.is_empty() && h.counts.is_empty()) { hashes.insert(game.as_str(), serde_json::to_value(h).unwrap()); }
            if !(r.pairs.is_empty() && r.rules.is_empty() && r.off.is_empty() && r.slots.is_none()) { rest.insert(game.as_str(), serde_json::to_value(r).unwrap()); }
        }
        if !no_people(&p) { who.insert(game.as_str(), serde_json::to_value(p).unwrap()); }
    }
    if hashes.is_empty() && rest.is_empty() && who.is_empty() { println!("\nNothing changed since the release."); }
    if !later.is_empty() { println!("\nOnly with the next release:"); for l in later.iter().collect::<BTreeSet<_>>() { println!("  {l}"); } }

    // the app's own word on each file, and on the ones written by hand
    let checks: [(&str, String, &dyn Fn(&str) -> Result<()>); 3] = [
        ("fixes.json", written(&date, hashes), &|t| remote::parse(t).map(drop)),
        ("rules.json", written(&date, rest), &|t| rules::parse(t).map(drop)),
        ("characters.json", written(&date, who), &|t| people::parse(t).map(drop)),
    ];
    for (file, t, check) in &checks { if let Err(e) = check(t) { stop.push(format!("{file}: {e}")); } }
    let bad = before("known-bad.json");
    match known_bad::parse(&bad) {
        Err(e) => stop.push(format!("known-bad.json: {e}")),
        Ok(f) => {
            for (game, line) in f.in_words() { println!("\n{}: {line}", crate::games::def(&game).map_or(game.as_str(), |g| g.name)); }
            for g in &games {
                let (Some(t), bad) = (text(false, "fixes", g), f.game(g)) else { continue };
                stop.extend(bad.unknown_in(&serde_json::from_str(&t).unwrap()).into_iter().map(|s| format!("known-bad.json, {g}: {s}")));
            }
        }
    }
    if let Err(e) = crate::remote_games::parse(&before("games.json")) { stop.push(format!("games.json: {e}")); }

    if !stop.is_empty() {
        println!("\nNothing was written, because:");
        for s in &stop { println!("  {s}"); }
        panic!("{} things in the way", stop.len());
    }
    for (file, t, _) in &checks {
        let says = |t: &str| serde_json::from_str::<Value>(t).map(|v| v["games"].clone()).ok();
        if says(&before(file)) == says(t) { println!("\n{file}: as it was"); continue; }
        std::fs::write(curated.join(file), t).unwrap();
        println!("\n{file}: written, {} KB, dated {date}", t.len().div_ceil(1024));
    }
}

/// This tree's data as it was before the last updates: without the last `versions` of the game, and with what those ended called a hash
/// of today again.
fn as_before(now: &str, versions: usize) -> String {
    let mut v: Value = serde_json::from_str(now).unwrap();
    let all: Vec<String> = { let mut l: Vec<String> = v["versions"].as_array().unwrap().iter().map(|b| b["version"].as_str().unwrap().to_string()).collect(); l.dedup(); l };
    let gone = all[all.len() - versions..].to_vec();
    let blocks = v["versions"].as_array_mut().unwrap();
    let ended: HashSet<String> = blocks.iter().filter(|b| gone.iter().any(|g| b["version"] == g.as_str())).flat_map(|b| b["hashes"].as_array().cloned().unwrap_or_default()).filter_map(|p| Some(p["old"].as_str()?.to_string())).collect();
    let marks = blocks.iter().any(|b| b["hashes"].as_array().is_some_and(|l| l.iter().any(|p| p["current"] == true)));
    blocks.retain(|b| !gone.iter().any(|g| b["version"] == g.as_str()));
    for p in blocks.iter_mut().filter_map(|b| b["hashes"].as_array_mut()).flatten().filter(|_| marks) { if p["new"].as_str().is_some_and(|n| ended.contains(n)) { p["current"] = true.into(); } }
    v["current_version"] = all[all.len() - versions - 1].clone().into();
    v.to_string()
}

/// A version of gachamod from before the last updates of each game, with the files in it, does what this one does.
#[test]
fn an_older_version_with_the_files_does_what_this_one_does() {
    let mut rules_too = 0;
    for (game, now) in DATA {
        for versions in 1..=4 {
            let was = as_before(now, versions);
            let read = |t: &str| serde_json::from_str::<RawFile>(t).unwrap();
            let make = || make(&read(&was), &read(now), &BTreeSet::new());
            let m = make();
            assert!(m.stop.is_empty() && !m.empty(), "{game}: {:?}", m.stop);
            rules_too += m.rules.rules.len();
            assert_ne!(does(game, &Index::build(&was, Newer::default())), does(game, &Index::build(now, Newer::default())), "{game}: nothing to bring");
            let missing = differs(game, &was, now, make());
            assert!(missing.is_empty(), "{game}, {versions} versions back: {} differences\n{}", missing.len(), missing[..missing.len().min(8)].join("\n"));
            // as text, through the reader players have
            let one = |v: Value| written("2099-01-01T08:00Z", BTreeMap::from([(*game, v)]));
            let mut hashes = remote::parse(&one(serde_json::to_value(&m.hashes).unwrap())).unwrap();
            let mut rules = rules::parse(&one(serde_json::to_value(&m.rules).unwrap())).unwrap();
            assert_eq!(serde_json::to_value(hashes.games.remove(*game).unwrap()).unwrap(), serde_json::to_value(&m.hashes).unwrap());
            assert_eq!(serde_json::to_value(rules.games.remove(*game).unwrap()).unwrap(), serde_json::to_value(&m.rules).unwrap());
        }
    }
    assert!(rules_too > 10, "{rules_too} rules");
}

/// What a table's author asked for holds without a release too: named beside every fix by it, or no fix.
#[test]
fn a_table_whose_author_is_not_known_yet_waits_for_the_release() {
    let now = DATA.iter().find(|(g, _)| *g == "gi").unwrap().1;
    let mut was: Value = serde_json::from_str(now).unwrap();
    was["sources"].as_array_mut().unwrap().retain(|s| s["credit"] != true);
    was["versions"].as_array_mut().unwrap().retain(|b| b["source"] != "silentnightsound-gi-fix");
    let was = was.to_string();
    let read = |t: &str| serde_json::from_str::<RawFile>(t).unwrap();
    let m = make(&read(&was), &read(now), &BTreeSet::new());
    assert!(m.stop.is_empty() && !m.left.0.is_empty() && m.later.iter().any(|l| l.contains("silentnightsound-gi-fix")), "{:?} {:?}", m.stop, m.later);
    assert!(!m.hashes.pairs.iter().any(|p| m.left.0.iter().any(|((old, new, _), _)| *old == p.old && *new == p.new)));
    let missing = differs("gi", &was, now, m);
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// Whatever rule the data has now could go out in the file: its limits don't stand in the way of a real one.
#[test]
fn every_built_in_rule_fits_the_file() {
    let mut repairs = 0;
    for (game, now) in DATA {
        let raw: RawFile = serde_json::from_str(now).unwrap();
        let rules: Vec<rules::Rule> = rules_of(&raw, &raw, &mut Vec::new()).into_values().flatten().collect();
        repairs += rules.iter().filter(|r| r.split.is_some()).count();
        for r in rules {
            let what = format!("{game} {} {} {}", r.version, r.character, r.kind);
            let one = serde_json::to_value(rules::Game { version: "9.1".into(), rules: vec![r], ..Default::default() }).unwrap();
            rules::parse(&written("2099-01-01", BTreeMap::from([(*game, one)]))).unwrap_or_else(|e| panic!("{what}: {e}"));
        }
    }
    assert!(repairs >= 11, "{repairs}");
}
