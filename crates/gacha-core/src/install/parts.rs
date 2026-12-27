//! An archive with several mod folders: whether they are the parts of one mod, looks of it (only one can show) or mods of
//! their own, and how the picked ones become one folder with parts (library::parts).

use super::*;
use crate::ini::QuickFacts;
use crate::library::{same_look, PartMark};

/// Where `combine` gathers the parts inside a staging folder when they can't stay where they are.
const PARTS_DIR: &str = ".gachamod-parts";

pub(super) fn plural_parts(n: usize) -> String { if n == 1 { "1 part".into() } else { format!("{n} parts") } }

pub(super) fn dir_of(staging: &Path, key: &str) -> PathBuf { if key.is_empty() { staging.to_path_buf() } else { staging.join(key) } }

/// The deepest folder around all of these, as a key ("" for the staging folder itself).
pub(super) fn around(keys: &[&str]) -> String {
    let mut common: Vec<&str> = match keys.first() { Some(k) => k.split('/').collect(), None => return String::new() };
    common.pop();
    for k in &keys[1..] {
        let parts: Vec<&str> = k.split('/').collect();
        let same = common.iter().zip(&parts[..parts.len() - 1]).take_while(|(a, b)| a == b).count();
        common.truncate(same);
    }
    common.join("/")
}

/// Turn a folder of the mod off or on by its name, where it is. Returns where it is then.
pub(super) fn switch(src: &Path, on: bool) -> Result<PathBuf> {
    let parent = src.parent().unwrap_or(src);
    let shown = crate::library::display_folder(&name_of(src)).to_string();
    let want = if on { shown.clone() } else { format!("{DISABLED_PREFIX}{shown}") };
    // only another folder of that name is in the way, not this one under its other name
    let taken = child_dirs(parent).iter().any(|d| d != src && crate::library::display_folder(&name_of(d)).eq_ignore_ascii_case(&shown));
    let to = if taken { unique_child(parent, &want) } else { parent.join(want) };
    move_dir(src, &to)?;
    Ok(to)
}

/// The folders of an archive with `.pak` sets, the ones that are versions of the same thing marked and side by side, the author's main one
/// first: that one is picked, or stays on, when nobody says.
pub(super) fn group_versions(staging: &Path, mut all: Vec<Candidate>) -> Vec<Candidate> {
    let facts: Vec<QuickFacts> = all.iter().map(|c| crate::ini::quick_facts(&dir_of(staging, &c.key))).collect();
    for i in 0..all.len() {
        let mut alike = (0..all.len()).filter(|&j| j == i || same_look(&facts[i], &facts[j]));
        let first = alike.next();
        if alike.next().is_some() { all[i].group = first.map(|f| f as u32); }
    }
    all.sort_by_cached_key(|c| (c.group.is_none(), c.group, c.group.is_some() && !crate::paks::checks::is_main(&c.key)));
    all
}

/// The author shipped this folder turned off ("DISABLED_Arrow" beside "Sphere_Lines").
fn off_by_author(key: &str) -> bool { crate::library::is_disabled_name(key.rsplit('/').next().unwrap_or(key)) }

/// Which of the picked folders start off, and how many of them because they are another look of one that is on. `was`: the
/// parts of the copy an update replaces, whose state stays.
fn off_at_first(staging: &Path, chosen: &[Candidate], was: &[crate::library::ModPart]) -> (Vec<bool>, usize) {
    let facts: Vec<QuickFacts> = chosen.iter().map(|c| crate::ini::quick_facts(&dir_of(staging, &c.key))).collect();
    let had: Vec<Option<bool>> = chosen.iter().map(|c| {
        let name = sanitize_name(&c.label);
        was.iter().find(|p| p.name.eq_ignore_ascii_case(&name)).map(|p| p.enabled)
    }).collect();
    let some_on = chosen.iter().any(|c| !off_by_author(&c.key));
    let mut off = vec![false; chosen.len()];
    let mut on: Vec<usize> = (0..chosen.len()).filter(|&i| had[i] == Some(true)).collect();
    let mut looks = 0;
    for i in 0..chosen.len() {
        off[i] = match had[i] {
            Some(on) => !on,
            None if some_on && off_by_author(&chosen[i].key) => true,
            None if on.iter().any(|&o| same_look(&facts[o], &facts[i])) => { looks += 1; true }
            None => { on.push(i); false }
        };
    }
    (off, looks)
}

/// A name for each picked folder when they go side by side: its own, with the folders above it when that says nothing or
/// another one has it too ("Full - Bloodflow", "Plug and Play - Bloodflow").
fn part_names(top: &str, chosen: &[Candidate]) -> Vec<String> {
    let own: Vec<String> = chosen.iter().map(|c| sanitize_name(&c.label)).collect();
    chosen.iter().enumerate().map(|(i, c)| {
        let alone = own.iter().enumerate().all(|(j, n)| j == i || !n.eq_ignore_ascii_case(&own[i]));
        if alone && !GENERIC.contains(&own[i].to_ascii_lowercase().as_str()) { return own[i].clone(); }
        let inside = c.key.strip_prefix(top).unwrap_or(&c.key).trim_matches('/');
        sanitize_name(&inside.split('/').map(crate::library::display_folder).collect::<Vec<_>>().join(" - "))
    }).collect()
}

/// The archive's folders a shared mod was put together from, by its parts' names: a part is named after its folder, with
/// the ones above it when that isn't enough (`part_names`). None when a part has no folder here, or could be two.
pub(super) fn folders_of(all: &[Candidate], parts: &[crate::library::ModPart]) -> Option<Vec<String>> {
    let called = |c: &Candidate, name: &str| {
        let steps: Vec<&str> = c.key.split('/').map(crate::library::display_folder).collect();
        sanitize_name(&c.label).eq_ignore_ascii_case(name) || (1..=steps.len()).any(|n| sanitize_name(&steps[steps.len() - n..].join(" - ")).eq_ignore_ascii_case(name))
    };
    let keys: Vec<String> = parts.iter().map(|p| {
        let mut hits = all.iter().filter(|c| called(c, &p.name));
        hits.next().filter(|_| hits.next().is_none()).map(|c| c.key.clone())
    }).collect::<Option<_>>()?;
    (!keys.is_empty()).then_some(keys)
}

/// Make the picked folders one mod with parts. When they are all the mod folders in the archive and sit side by side, the
/// folder around them stays as the author packed it: names, `..` paths and readmes keep their places. Otherwise they go
/// side by side into a new folder, where each can be switched, with the folders they share (`../textures`) beside them. A
/// folder that is another look of one before it starts off (DISABLED), so two never draw over each other, and so does one
/// the author shipped turned off. Returns the candidate for the whole and how many looks start off.
pub(super) fn combine(staging: &Path, all: &[Candidate], chosen: &[Candidate], was: &[crate::library::ModPart]) -> Result<(Candidate, usize)> {
    let (off, looks) = off_at_first(staging, chosen, was);
    // for the next update: these are the mod's own, whatever the player calls them by then
    for c in chosen { PartMark { own: true, variant: Some(c.key.clone()), source: None }.put(&dir_of(staging, &c.key)); }
    let keys: Vec<&str> = chosen.iter().map(|c| c.key.as_str()).collect();
    let top = around(&keys);
    let in_top = |k: &str| top.is_empty() || k.starts_with(&format!("{top}/"));
    let whole = chosen.len() > 1 && all.iter().filter(|c| in_top(&c.key)).count() == chosen.len();
    let siblings = keys.iter().all(|k| k.rsplit_once('/').map_or("", |(d, _)| d) == top);
    let preview = chosen.iter().find_map(|c| c.preview.clone());
    let label = chosen[0].label.clone();
    if whole && siblings {
        for (c, off) in chosen.iter().zip(&off) {
            if *off != off_by_author(&c.key) { switch(&dir_of(staging, &c.key), !off)?; }
        }
        let _ = fs::remove_file(staging.join(NESTED_FILE));
        let (ini_count, size) = tree_facts(&dir_of(staging, &top));
        return Ok((Candidate { key: top, label, ini_count, size, preview, ..Default::default() }, looks));
    }
    let root = staging.join(PARTS_DIR);
    if root.exists() { fs::remove_dir_all(&root)?; }
    fs::create_dir_all(&root)?;
    let names = part_names(&top, chosen);
    for sib in &shared_folders(staging, chosen) {
        let name = name_of(sib);
        // a part with the same name would move the folder aside and break the paths: leave it
        if names.iter().any(|n| n.eq_ignore_ascii_case(&name)) || root.join(&name).exists() { continue; }
        move_dir(sib, &root.join(&name))?;
    }
    for ((c, name), off) in chosen.iter().zip(names).zip(off) {
        let folder = if off { format!("{DISABLED_PREFIX}{name}") } else { name };
        move_dir(&staging.join(&c.key), &unique_child(&root, &folder))?;
    }
    let (ini_count, size) = tree_facts(&root);
    Ok((Candidate { key: PARTS_DIR.into(), label, ini_count, size, preview, ..Default::default() }, looks))
}

/// An update keeps the parts of a mod as the player has them: one with the same name is on or off as in the old copy.
pub(crate) fn keep_part_states(new: &Path, was: &[crate::library::ModPart]) {
    for p in crate::library::parts_in(new) {
        let Some(old) = was.iter().find(|o| o.name.eq_ignore_ascii_case(&p.name)) else { continue };
        if old.enabled != p.enabled { let _ = switch(&new.join(&p.folder), old.enabled); }
    }
}

/// A group of candidates that make one mod in a bundle, with the name and character it gets.
pub(super) struct BundleGroup { pub keys: Vec<String>, pub name: String, pub character: Option<String>, pub source: Option<crate::model::ModSource> }

/// The character a candidate is for, from its own name and then the folders above it (nearest first).
fn guess_character(m: &crate::aliases::Matcher, c: &Candidate) -> Option<String> {
    let parts: Vec<&str> = c.key.split('/').filter(|s| !s.is_empty()).rev().collect();
    let hints: Vec<&str> = std::iter::once(c.label.as_str()).chain(parts).collect();
    m.best(&hints)
}

/// The folders named after different characters are those characters' skins: at least two of them bring meshes, and never
/// the same ones. Portraits or timers for sixty characters are one mod for the menus, and gliders named after their
/// owners are looks of one glider.
fn skins_of_their_own(staging: &Path, all: &[Candidate], chars: &[Option<String>]) -> bool {
    let mut each: Vec<(&str, QuickFacts)> = Vec::new();
    for (c, who) in all.iter().zip(chars) {
        let Some(who) = who else { continue };
        let f = crate::ini::quick_facts(&dir_of(staging, &c.key));
        match each.iter_mut().find(|(w, _)| w == who) {
            Some((_, have)) => { have.draws.extend(f.draws); have.draws.sort(); have.draws.dedup(); }
            None => each.push((who, f)),
        }
    }
    each.retain(|(_, f)| !f.draws.is_empty());
    each.len() > 1 && !(0..each.len()).any(|i| (i + 1..each.len()).any(|j| same_look(&each[i].1, &each[j].1)))
}

/// When the candidates are separate mods rather than the parts of one, how they split into mods: they are skins of
/// different characters, or, in a file from this PC, they came from different archives inside it (somebody's own zip of
/// mods). A page on GameBanana is one mod, however its author packed it, and one filed under a character is that
/// character's, whoever a folder in it sounds like. Candidates from one archive and for one character stay together as the
/// parts of one mod.
pub(super) fn bundle_groups(d: &crate::db::Db, game: &str, staging: &Path, all: &[Candidate], nested: &Nested, meta: &InstallMeta) -> Option<Vec<BundleGroup>> {
    let from_a_page = meta.source.is_some();
    if !from_a_page {
        if let Some(pack) = crate::pack::folders::apart(d, game, staging, all) {
            return Some(pack.into_iter().map(|p| BundleGroup { keys: p.keys, name: p.name, character: p.character, source: p.source }).collect());
        }
        if all.len() < 2 { return None; }
    }
    if from_a_page && meta.character.as_deref().is_some_and(|c| !c.trim().is_empty()) { return None; }
    let origin_of = |key: &str| -> String {
        if from_a_page { return String::new(); }
        nested.origins.iter().filter(|o| key == o.as_str() || key.starts_with(&format!("{o}/")))
            .max_by_key(|o| o.len()).cloned().unwrap_or_default()
    };
    let m = crate::library::matcher(d, game).ok()?;
    let chars: Vec<Option<String>> = all.iter().map(|c| guess_character(&m, c)).collect();
    // (origin, character) -> candidate indexes, in archive order
    let mut groups: Vec<((String, Option<String>), Vec<usize>)> = Vec::new();
    for (i, c) in all.iter().enumerate() {
        let k = (origin_of(&c.key), chars[i].clone());
        match groups.iter_mut().find(|g| g.0 == k) { Some(g) => g.1.push(i), None => groups.push((k, vec![i])) }
    }
    let origins: std::collections::HashSet<&str> = groups.iter().map(|g| g.0 .0.as_str()).collect();
    let known: std::collections::HashSet<&String> = chars.iter().flatten().collect();
    // a pack of bystanders has a name or two that sound like a character: skins of characters have one nearly each
    let few = chars.iter().flatten().count() * 2 < all.len();
    if origins.len() < 2 && (known.len() < 2 || few || !skins_of_their_own(staging, all, &chars)) { return None; }
    let mut out = Vec::new();
    for ((origin, character), idx) in groups {
        // candidates with no character and no archive of their own are told apart only by their folders
        let split = character.is_none() && origin.is_empty() && idx.len() > 1;
        let sets: Vec<Vec<usize>> = if split { idx.iter().map(|&i| vec![i]).collect() } else { vec![idx] };
        for set in sets {
            let first = &all[set[0]];
            let origin_name = origin.rsplit('/').next().filter(|s| !s.is_empty()).map(|s| crate::library::display_folder(s).to_string());
            let generic = |l: &str| l == "Mod" || GENERIC.contains(&l.to_ascii_lowercase().as_str());
            let name = if set.len() == 1 && !generic(&first.label) { first.label.clone() }
                else { origin_name.or_else(|| character.clone()).unwrap_or_else(|| first.label.clone()) };
            out.push(BundleGroup { keys: set.iter().map(|&i| all[i].key.clone()).collect(), name, character: character.clone(), source: None });
        }
    }
    Some(out)
}
