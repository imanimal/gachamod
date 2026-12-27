//! Downloads whose inis load files they don't bring: an update with only a new ini, or a fix or add-on that goes over
//! another mod's files. One in 75 on GameBanana, and on its page mostly the newest file, so it is the one that updates a
//! mod. On its own it draws nothing, and in the mod's place it would leave a broken one.
//!
//! No name decides what is a fix: of 545 pages with "fix" or "update" in theirs, two in three are whole outfits. The files
//! say that it needs another mod, and it only goes into one that also stands on its page (a link, the name) or is by the
//! same author. Else the player is asked (`ask`), and nothing goes into Mods before the answer.

use super::*;
use std::collections::{HashMap, HashSet};

/// The files the live `ib =` lines of an ini load (without them nothing is drawn), and whether it draws at all.
fn index_files(ini: &crate::ini::Ini) -> (Vec<&str>, bool) {
    let (mut files, mut draws) = (Vec::new(), false);
    for l in ini.sections.iter().filter(|s| !s.lower.starts_with("resource")).flat_map(|s| &s.lines) {
        let key = l.lkey.rsplit(' ').next().unwrap_or_default();
        draws |= key == "ib" || key.starts_with("draw");
        if key != "ib" { continue; }
        for n in l.value.as_deref().unwrap_or_default().split_whitespace().filter(|w| w.get(..8).is_some_and(|h| h.eq_ignore_ascii_case("resource"))) {
            let of = ini.sections.iter().find(|s| s.name.eq_ignore_ascii_case(n)).and_then(|s| s.first("filename"));
            files.extend(of.map(|f| f.trim().trim_matches('"')).filter(|f| !f.is_empty()));
        }
    }
    (files, draws)
}

/// The files an ini's live sections use: the `filename` of every resource that another section names, or that such a
/// resource copies. Sections nobody uses are leftovers of the tool that made the ini.
fn used_files(ini: &crate::ini::Ini) -> Vec<&str> {
    let named = |s: &crate::ini::Sec, out: &mut Vec<String>| {
        for l in &s.lines {
            for text in [Some(l.lkey.as_str()), l.value.as_deref()].into_iter().flatten() {
                let t = text.to_lowercase();
                for (at, _) in t.match_indices("resource") {
                    let end = t[at..].find(|c: char| c.is_whitespace() || "=,;()&|".contains(c)).map_or(t.len(), |e| at + e);
                    out.push(t[at..end].to_string());
                }
            }
        }
    };
    let resources: HashMap<&str, &crate::ini::Sec> = ini.sections.iter().filter(|s| s.lower.starts_with("resource")).map(|s| (s.lower.as_str(), s)).collect();
    let mut todo = Vec::new();
    for s in ini.sections.iter().filter(|s| !s.lower.starts_with("resource")) { named(s, &mut todo); }
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    while let Some(n) = todo.pop() {
        let Some((&key, s)) = resources.get_key_value(n.as_str()) else { continue };
        if !seen.insert(key) { continue; }
        out.extend(s.get("filename").map(|f| f.trim().trim_matches('"')).filter(|f| !f.is_empty()));
        named(s, &mut todo);
    }
    out
}

/// `rel` as written in an ini in the folder `base` ("" for the top), as a lowercase path; None when it leaves the top.
fn at(base: &str, rel: &str) -> Option<String> {
    let mut out: Vec<String> = base.split('/').filter(|p| !p.is_empty()).map(str::to_lowercase).collect();
    for p in rel.split(['/', '\\']) {
        match p { "" | "." => {} ".." => { out.pop()?; } p => out.push(p.to_lowercase()) }
    }
    Some(out.join("/"))
}

fn folder_of(rel: &str) -> &str { rel.rsplit_once('/').map_or("", |(d, _)| d) }

/// One live ini of the download and the files it uses that didn't come with it.
struct Lack { ini: String, files: Vec<String> }

/// A download that lacks most of the files its inis draw, or every index buffer.
struct Lacking {
    inis: Vec<Lack>,
    /// Four in five of them, or every index buffer.
    nearly_all: bool,
    /// All of them, and none of its inis does anything without them.
    bare: bool,
    /// Every index buffer: nothing it draws can show.
    blind: bool,
}

/// What a download lacks: most of the meshes its inis draw, or of the textures when they draw none. None for a whole mod.
/// Meshes count by name: a merged mod may ship 40 of the 320 variants its ini names, and every kind of mesh is there. A
/// few missing textures are the author's slip, and the mod still shows. Without any index buffer it can't, whatever else came
/// with it (a new face for one outfit). One that has no line to draw hides something on purpose.
fn lacking(staging: &Path) -> Option<Lacking> {
    let all: Vec<PathBuf> = all_files(staging);
    let have: HashSet<String> = all.iter().map(|f| rel_key(staging, f).to_lowercase()).collect();
    let names: HashSet<String> = all.iter().map(|f| name_of(f).to_lowercase()).collect();
    // what the inis use, and whether it's missing
    let (mut meshes, mut textures, mut texture_names) = (HashMap::new(), HashMap::new(), HashMap::new());
    let (mut inis, mut whole, mut draws, mut index) = (Vec::new(), false, false, Vec::new());
    for f in all.iter().filter(|f| is_mod_ini(f)) {
        let rel = rel_key(staging, f);
        if rel.split('/').any(|p| skipped(p) || crate::library::is_disabled_name(p)) { continue; }
        let Ok(text) = crate::ini::read_text(f, crate::ini::FULL_MAX) else { continue };
        let ini = crate::ini::parse(&text);
        let mut lost = Vec::new();
        let name_in = |v: &str| v.rsplit(['/', '\\']).next().unwrap_or(v).to_lowercase();
        let (ib, any) = index_files(&ini);
        draws |= any;
        index.extend(ib.into_iter().map(name_in));
        for v in used_files(&ini) {
            let name = name_in(v);
            // "filename = .dds" is a slip, and what lies in the loader's folders or outside the download isn't for it to bring
            let Some((_, ext)) = name.rsplit_once('.').filter(|(s, _)| !s.is_empty()) else { continue };
            let from = v.trim_start_matches(['.', '/', '\\']).to_ascii_lowercase().replace('\\', "/");
            let Some(path) = at(folder_of(&rel), v).filter(|_| !["shaderfixes/", "core/", "buffervalues/"].iter().any(|d| from.starts_with(d))) else { continue };
            if !have.contains(&path) { lost.push(v.to_string()); }
            let gone = !names.contains(&name);
            if ["dds", "png", "jpg", "jpeg", "bmp", "tga"].contains(&ext) {
                textures.insert(path.clone(), !have.contains(&path));
                texture_names.insert(name, gone);
            } else { meshes.insert(name, gone); }
        }
        whole |= lost.is_empty() && ini.sections.iter().any(|s| ["textureoverride", "shaderoverride", "shaderregex"].iter().any(|k| s.lower.starts_with(k)));
        if !lost.is_empty() { inis.push(Lack { ini: rel, files: lost }); }
    }
    let gone = |m: &HashMap<String, bool>| m.values().filter(|g| **g).count();
    let (most, by_name) = if meshes.is_empty() { (&textures, &texture_names) } else { (&meshes, &meshes) };
    if !meshes.is_empty() && !draws { return None; }
    let blind = !index.is_empty() && index.iter().all(|n| meshes.get(n) == Some(&true));
    if most.is_empty() || (gone(most) * 10 < most.len() * 6 && !blind) { return None; }
    let n = gone(by_name);
    Some(Lacking { inis, nearly_all: blind || n * 10 >= by_name.len() * 8, bare: n == by_name.len() && !whole, blind })
}

/// What a download lacks, by the folder of the ini that looks for it. A merged ini can name thousands of files; a few hundred
/// tell where they are.
fn sought(lack: &[Lack]) -> Vec<(&str, Vec<&str>)> {
    let mut by: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for l in lack { by.entry(folder_of(&l.ini)).or_default().extend(l.files.iter().map(String::as_str)); }
    by.into_iter().map(|(from, files)| { let n = files.len().div_ceil(300).max(1); (from, files.into_iter().step_by(n).collect()) }).collect()
}

/// A mod as the place for these files: its folder for each folder of the download with an ini, which of the files are there, and
/// the names of everything in it.
struct Place<'a> { m: &'a ModEntry, dirs: HashMap<String, String>, there: Vec<bool>, names: HashSet<String> }

fn seek<'a>(m: &'a ModEntry, files: &[(&str, Vec<&str>)]) -> Place<'a> {
    let dir = Path::new(&m.path);
    let have: HashSet<String> = all_files(dir).iter().map(|f| rel_key(dir, f).to_lowercase()).collect();
    // as written on disk, so the files go into the folder that is there
    let mut folders: Vec<String> = walkdir::WalkDir::new(dir).max_depth(5).into_iter().flatten().filter(|e| e.file_type().is_dir()).map(|e| rel_key(dir, e.path())).take(2000).collect();
    folders.sort_by_key(|d| d.matches('/').count());
    let (mut dirs, mut there) = (HashMap::new(), Vec::new());
    for (from, files) in files {
        let found = |d: &str| files.iter().map(|v| at(d, v).is_some_and(|p| have.contains(&p))).collect::<Vec<bool>>();
        let best = folders.iter().rev().max_by_key(|d| found(d).into_iter().filter(|t| *t).count()).cloned().unwrap_or_default();
        there.extend(found(&best));
        dirs.insert(from.to_string(), best);
    }
    let names = have.iter().map(|f| f.rsplit('/').next().unwrap_or(f).to_string()).collect();
    Place { m, dirs, there, names }
}

impl Place<'_> {
    fn got(&self) -> usize { self.there.iter().filter(|t| **t).count() }
    fn has_most(&self) -> bool { self.got() * 10 >= self.there.len() * 6 }
    /// All of the files that `tell` something.
    fn has_all(&self, tell: &[bool]) -> bool { tell.contains(&true) && self.there.iter().zip(tell).all(|(t, c)| *t || !*c) }
}

/// Which of the files say anything about the mod that is meant: not one that none of these has under any path, as its author
/// forgot it.
fn telling(files: &[(&str, Vec<&str>)], places: &[Place]) -> Vec<bool> {
    files.iter().flat_map(|(_, v)| v).map(|v| { let n = v.rsplit(['/', '\\']).next().unwrap_or(v).to_lowercase(); places.iter().any(|p| p.names.contains(&n)) }).collect()
}

/// Where a download goes: into a mod, by the folders its inis find their files in, or the mods to ask about, the likeliest
/// first (`ask`). None when no mod has its files.
enum Home<'a> { In(&'a ModEntry, HashMap<String, String>), Ask(Vec<&'a ModEntry>) }

/// The one it updates, or one from the same page. Then the one that the page links to or names, when it is the only one here that
/// it names and has all of the files, whatever else has them. Anything else is a question: two such mods, one with most of the
/// files, one by the same author, one nothing points at. Names of files alone say little, as the tools that make mods call them
/// the same in every mod of a character.
fn home<'a>(mods: &'a [ModEntry], meta: &InstallMeta, l: &Lacking, said: &str) -> Option<Home<'a>> {
    let own = page_of(meta.source.as_ref());
    let files = sought(&l.inis);
    let updates = |m: &ModEntry| meta.replaces.as_deref() == Some(m.id.as_str());
    // a mod excluded from automatic fixes keeps its files
    let mut page: Vec<&ModEntry> = mods.iter().filter(|m| !m.no_auto_fix && (updates(m) || (own.is_some() && page_of(m.source.as_ref()) == own))).collect();
    page.sort_by_key(|m| (!updates(m), !m.enabled));
    if let Some(p) = page.iter().map(|m| seek(m, &files)).find(Place::has_most) { return Some(Home::In(p.m, p.dirs)); }
    // the mod of its own page is here with other files: it isn't for any other
    if !page.is_empty() || meta.replaces.is_some() { return None; }
    let all: Vec<Place> = mods.iter().filter(|m| same_character(m, meta)).map(|m| seek(m, &files)).collect();
    let tell = telling(&files, &all);
    let mut told = pointed(mods, meta, said, |m| all.iter().any(|p| p.m.id == m.id && p.has_most()));
    // an ini alone beside a bigger file is for that one, the page's own mod, unless it's called like another ("ini for night raven")
    let has_own = meta.others && l.bare;
    let file = plain(meta.source.as_ref().and_then(|s| s.file_name.as_deref()).unwrap_or_default());
    let called = |m: &ModEntry| own_name(m).is_some_and(|n| file.contains(&n));
    if has_own && !told.iter().any(|m| called(m)) { told.clear(); }
    let is_told = |m: &ModEntry| told.iter().any(|x| x.id == m.id);
    if let [one] = told.as_slice() {
        if let Some(p) = all.iter().find(|p| p.m.id == one.id && !p.m.no_auto_fix && p.has_most() && p.has_all(&tell)) { return Some(Home::In(p.m, p.dirs.clone())); }
    }
    // one or two files of a common name ("Diffuse.dds") say nothing by themselves, and a download that takes something away lacks
    // its files on purpose. A mod whose page is known isn't the one that this page has or links to
    let other = |m: &ModEntry| page_of(m.source.as_ref()).is_some() && (has_own || !meta.needs.is_empty());
    let mut fit: Vec<&Place> = all.iter().filter(|p| !p.m.no_auto_fix && p.has_most() && (is_told(p.m) || (p.has_all(&tell) && (p.got() > 2 || l.blind) && !other(p.m)))).collect();
    if fit.is_empty() || meta.name.as_deref().is_some_and(takes_away) { return None; }
    fit.sort_by_key(|p| (std::cmp::Reverse((p.has_all(&tell), is_told(p.m), called(p.m), points(p.m, meta, said), p.got())), !p.m.enabled));
    Some(Home::Ask(fit.into_iter().map(|p| p.m).take(ASK_MAX).collect()))
}

/// The mods here that a download is said to be for: linked on its page, or named there or in its own texts. One for no
/// character that is only named, like a library, counts when it `has` the files.
pub(super) fn pointed<'a>(mods: &'a [ModEntry], meta: &InstallMeta, said: &str, has: impl Fn(&ModEntry) -> bool) -> Vec<&'a ModEntry> {
    let linked = |m: &ModEntry| page_of(m.source.as_ref()).is_some_and(|p| meta.needs.iter().any(|n| n.id == p));
    let v: Vec<&ModEntry> = mods.iter().filter(|m| same_character(m, meta) && (linked(m) || points(m, meta, said) > 1))
        .filter(|m| linked(m) || m.character.is_some() || meta.character.is_none() || has(m)).collect();
    // of two names on the page the longer one holds the other ("Coca Cola Maid" and "Coca Cola")
    let names: Vec<String> = v.iter().map(|m| plain(&bare(&m.name))).collect();
    v.iter().zip(&names).filter(|(m, n)| linked(m) || !names.iter().any(|x| x != *n && x.contains(n.as_str()))).map(|(m, _)| *m).collect()
}

/// At most this many mods in the question.
const ASK_MAX: usize = 6;

pub(super) fn same_character(m: &ModEntry, meta: &InstallMeta) -> bool {
    match (&m.character, &meta.character) { (Some(a), Some(b)) => a.eq_ignore_ascii_case(b), _ => true }
}

/// Letters and digits only, in lower case.
fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }

/// A name without what's in brackets.
fn bare(name: &str) -> String {
    let mut deep = 0;
    name.chars().filter(|c| { if "([".contains(*c) { deep += 1; } let keep = deep == 0; if ")]".contains(*c) && deep > 0 { deep -= 1; } keep }).collect()
}

/// What a mod's name says beside the character's, as `plain`. None when that isn't much.
fn own_name(m: &ModEntry) -> Option<String> {
    let name = plain(&bare(&m.name));
    let own = m.character.as_deref().map(plain).filter(|c| !c.is_empty()).map_or(name.clone(), |c| name.replace(&c, ""));
    (own.chars().count() >= 5).then_some(own)
}

/// How much says that the download is for `m`, 0 for nothing: the length of the mod's name when it stands on the page or in
/// the download's own texts, else 1 for the same author. A name counts without what's in brackets, and only when it says more
/// than the character's.
pub(super) fn points(m: &ModEntry, meta: &InstallMeta, said: &str) -> usize {
    let name = plain(&bare(&m.name));
    if name.chars().count() >= 8 && own_name(m).is_some() && said.contains(&name) { return name.len(); }
    let by = |s: Option<&ModSource>| s.and_then(|s| s.submitter.clone()).filter(|b| !b.trim().is_empty());
    usize::from(by(meta.source.as_ref()).is_some_and(|a| by(m.source.as_ref()) == Some(a)))
}

/// A name that says the mod removes something ("Delete Freminet", "Invisible bow"): it lacks files because nothing should show.
fn takes_away(name: &str) -> bool {
    let n = name.to_lowercase();
    ["delete", "remov", "hide", "hiding", "invisible", "no more", "disappear", "去除", "移除", "删除", "刪除", "隐藏", "隱藏", "消失", "非表示", "제거", "숨기"].iter().any(|w| n.contains(w))
}

/// What the page and the download's own texts say, as `plain`: its title and text, the comments in the inis, a readme.
pub(super) fn said(staging: &Path, meta: &InstallMeta) -> String {
    let mut out = format!("{} {}", meta.name.as_deref().unwrap_or_default(), meta.says);
    let mut left = 64 << 10;
    for f in all_files(staging) {
        let (ini, size) = (is_mod_ini(&f), f.metadata().map_or(u64::MAX, |m| m.len()));
        if !(ini || ["txt", "md"].contains(&ext_of(&f).as_str())) || (!ini && size > left) { continue; }
        let Ok(text) = crate::ini::read_text(&f, crate::ini::FULL_MAX) else { continue };
        for l in text.lines().filter(|l| !ini || l.trim_start().starts_with(';')) {
            if left < l.len() as u64 { return plain(&out); }
            left -= l.len() as u64;
            out.push(' ');
            out.push_str(l);
        }
    }
    plain(&out)
}

fn page_of(s: Option<&ModSource>) -> Option<u64> { s.map(|s| s.mod_id).filter(|&i| i > 0) }

/// What a download without a home waits for: a mod its page names, its own page's main file, or another version of one of
/// these that is here (its page and name). None when it goes in as it is, which is better than turning a whole mod away:
/// many inis name files their author never shipped.
enum Waits<'a> { For(&'a NeededMod), Main, Version(u64, String) }

fn waits<'a>(mods: &[ModEntry], meta: &'a InstallMeta, l: &Lacking) -> Option<Waits<'a>> {
    let here = |id: u64| mods.iter().find(|m| page_of(m.source.as_ref()) == Some(id)).map(|m| Waits::Version(id, m.name.clone()));
    let main = (meta.others && l.bare).then(|| page_of(meta.source.as_ref()).and_then(here).unwrap_or(Waits::Main));
    if !l.nearly_all { return main; }
    // one the page lists as needed counts before one it only links to
    let version = || meta.needs.iter().filter(|n| n.required).chain(&meta.needs).find_map(|n| here(n.id));
    meta.needs.iter().find(|n| here(n.id).is_none()).map(Waits::For).or(main).or_else(version)
}

/// True when the download only works over the files of another mod, and that mod isn't here.
pub(super) fn is_waiting(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta) -> bool {
    let Some(l) = lacking(staging) else { return false };
    let said = said(staging, meta);
    lock(db).and_then(|d| crate::library::list(&d, game)).is_ok_and(|mods| home(&mods, meta, &l, &said).is_none() && waits(&mods, meta, &l).is_some())
}

/// `is_waiting`, for the main file of the download's own page rather than for a mod that its page names.
pub(super) fn waits_for_main(mods: &[ModEntry], staging: &Path, meta: &InstallMeta) -> bool {
    let Some(l) = lacking(staging) else { return false };
    home(mods, meta, &l, &said(staging, meta)).is_none() && matches!(waits(mods, meta, &l), Some(Waits::Main))
}

/// The question's answer that the download is a mod of its own. The others are `HOME` and a mod's id.
pub(super) const HOME: &str = "home:";
pub(super) const ALONE: &str = "home:own";
pub(super) const HOME_GONE: &str = "The mod these files go into isn't there anymore. Press Retry and pick another one";

/// "Which mod is this for?": the mods it can go into, the likeliest first, and a mod of its own last.
fn ask(mods: &[&ModEntry]) -> InstallOutcome {
    let mut o = ask_into(mods.iter().copied());
    if let Some(c) = &mut o.needs_choice { c.push(Candidate { key: ALONE.into(), label: "As a separate mod".into(), ..Default::default() }); }
    o
}

/// The question for files that are no mod by themselves.
pub(super) fn ask_into<'a>(mods: impl Iterator<Item = &'a ModEntry>) -> InstallOutcome {
    let c = mods.take(ASK_MAX).map(|m| Candidate { key: format!("{HOME}{}", m.id), label: m.name.clone(), preview: m.thumb.clone().or(m.preview.clone()), nsfw: m.nsfw, page: page_of(m.source.as_ref()), ..Default::default() }).collect();
    InstallOutcome { needs_choice: Some(c), home: true, ..Default::default() }
}

fn answers_key(game: &str) -> String { format!("{game}.fixHome") }

/// What the player answered for a page, kept so that its next version goes the same way.
pub(super) fn answer_of(d: &crate::db::Db, game: &str, meta: &InstallMeta) -> Option<String> {
    let page = page_of(meta.source.as_ref())?.to_string();
    d.setting_json::<HashMap<String, String>>(&answers_key(game)).ok().flatten()?.remove(&page)
}

/// Keep the answer `key` (a candidate's) for the page.
pub(super) fn remember(d: &crate::db::Db, game: &str, meta: &InstallMeta, key: &str) -> Result<()> {
    let Some(page) = page_of(meta.source.as_ref()) else { return Ok(()) };
    let mut all: HashMap<String, String> = d.setting_json(&answers_key(game))?.unwrap_or_default();
    all.insert(page.to_string(), key.into());
    d.set_setting_json(&answers_key(game), &all)
}

/// Put a download that only works over another mod's files into that mod (`home`), or ask which mod it is for. None when the
/// download is a whole mod, or nothing says that it isn't.
pub(super) fn place(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta, name: &str) -> Result<Option<InstallOutcome>> {
    let said = said(staging, meta);
    // what the player answered for this page the last time
    let (mods, answer) = { let d = lock(db)?; (crate::library::list(&d, game)?, answer_of(&d, game, meta).filter(|_| meta.replaces.is_none())) };
    match answer {
        Some(a) if a == ALONE => return Ok(None),
        Some(a) if mods.iter().any(|m| a.strip_prefix(HOME) == Some(m.id.as_str())) => if let Ok(o) = put_answer(db, game, staging, meta, name, &a) { return Ok(Some(o)); },
        _ => {}
    }
    let Some(l) = lacking(staging) else { return Ok(retexture_of(&mods, staging, meta, &said).map(|m| ask(&m))) };
    let own = page_of(meta.source.as_ref());
    let found = match home(&mods, meta, &l, &said) {
        Some(Home::Ask(m)) => return Ok(Some(ask(&m))),
        Some(Home::In(m, dirs)) => Some((m, dirs)),
        _ => None,
    };
    let Some((m, dirs)) = found else {
        let missing = match waits(&mods, meta, &l) {
            None => return Ok(None),
            Some(Waits::For(n)) => Some(n),
            Some(Waits::Main) => None,
            Some(Waits::Version(id, name)) => {
                let line = format!("This goes with {name}, but your copy has other files. This mod's page says which version fits");
                return Ok(Some(InstallOutcome { notes: vec![line.clone()], elsewhere: Some(line), next: Some(NextStep::GetMod { id, name }), ..Default::default() }));
            }
        };
        let line = match missing {
            Some(n) if !n.name.is_empty() => format!("This only works together with {}, a mod you don't have. Once that one is in, this follows by itself", n.name),
            Some(_) => "This only works together with another mod, which you don't have. Once that one is in, this follows by itself".into(),
            None => "This is an update or add-on without the mod's own files. Once the mod's main file is in, this follows by itself".to_string(),
        };
        let next = missing.map(|n| NextStep::GetMod { id: n.id, name: n.name.clone() }).or(own.map(|id| NextStep::GetMod { id, name: name.into() }));
        return Ok(Some(InstallOutcome { notes: vec![line.clone()], elsewhere: Some(line), next, ..Default::default() }));
    };
    put(db, game, staging, meta, name, m, dirs, &l.inis).map(Some)
}

/// The mods that a download which draws by itself is said to go into: new textures for one, whose page says to put them in
/// its folder. Of the ones the page names, those that have files of these names. Always a question, as one in three of these
/// pages means something else. None for anything with a mesh.
fn retexture_of<'a>(mods: &'a [ModEntry], staging: &Path, meta: &InstallMeta, said: &str) -> Option<Vec<&'a ModEntry>> {
    if !meta.into_other || meta.replaces.is_some() || all_files(staging).iter().any(|f| ["buf", "ib", "vb"].contains(&ext_of(f).as_str())) { return None; }
    let named = |m: &ModEntry| page_of(m.source.as_ref()).is_some_and(|p| meta.needs.iter().any(|n| n.id == p)) || points(m, meta, said) > 1;
    let own = page_of(meta.source.as_ref());
    let v: Vec<&ModEntry> = mods.iter().filter(|m| !m.no_auto_fix && same_character(m, meta) && (own.is_none() || page_of(m.source.as_ref()) != own))
        .filter(|m| named(m) && same_names(m, staging).is_some()).take(ASK_MAX).collect();
    (!v.is_empty()).then_some(v)
}

/// The folder of a download and the one in the mod that have the most files in common, by name and place.
fn same_names(m: &ModEntry, staging: &Path) -> Option<HashMap<String, String>> {
    let dir = Path::new(&m.path);
    let mut there: HashMap<String, Vec<String>> = HashMap::new();
    for f in all_files(dir) { there.entry(name_of(&f).to_lowercase()).or_default().push(rel_key(dir, &f)); }
    let mut tally: HashMap<(String, String), usize> = HashMap::new();
    for f in all_files(staging).iter().filter(|f| !is_side_file(staging, f)) {
        let ours = rel_key(staging, f);
        let mut pairs = HashSet::new();
        for theirs in there.get(&name_of(f).to_lowercase()).into_iter().flatten() {
            let (mut a, mut b) = (ours.as_str(), theirs.as_str());
            // up one folder at a time while both paths end alike
            while !a.is_empty() && !b.is_empty() {
                let ((up_a, x), (up_b, y)) = (a.rsplit_once('/').unwrap_or(("", a)), b.rsplit_once('/').unwrap_or(("", b)));
                if !x.eq_ignore_ascii_case(y) { break; }
                pairs.insert((up_a.to_string(), up_b.to_string()));
                (a, b) = (up_a, up_b);
            }
        }
        for p in pairs { *tally.entry(p).or_default() += 1; }
    }
    let best = tally.into_iter().max_by_key(|((a, b), n)| (*n, std::cmp::Reverse((a.len(), b.len(), b.clone()))))?;
    Some(HashMap::from([best.0]))
}

/// The answer to `ask`, a candidate's key: put the files into that mod and keep the answer for the page. After "|" it holds
/// the look the player picked of a download with several.
pub(super) fn put_answer(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta, name: &str, key: &str) -> Result<InstallOutcome> {
    let (id, look) = key[HOME.len()..].split_once('|').map_or((&key[HOME.len()..], None), |(i, l)| (i, Some(l)));
    let gone = || Error::Invalid(HOME_GONE.into());
    if !kind::has_mod(staging) {
        let looks: Vec<String> = look.map(String::from).into_iter().collect();
        let o = mod_files::place(db, game, staging, meta, name, &looks, Some(id))?.ok_or_else(gone)?;
        if o.needs_choice.is_none() { remember(&*lock(db)?, game, meta, &format!("{HOME}{id}"))?; }
        return Ok(o);
    }
    let m = { let d = lock(db)?; crate::library::get(&d, game, id).map_err(|_| gone())? };
    let (inis, dirs) = match lacking(staging) {
        Some(l) => { let p = seek(&m, &sought(&l.inis)); let dirs = p.has_most().then_some(p.dirs); (l.inis, dirs) }
        None => (Vec::new(), same_names(&m, staging)),
    };
    let mut dirs = dirs.ok_or_else(gone)?;
    if let Some(l) = look { dirs.retain(|k, _| k == l); }
    let o = put(db, game, staging, meta, name, &m, dirs, &inis)?;
    if o.needs_choice.is_none() { remember(&*lock(db)?, game, meta, &format!("{HOME}{id}"))?; }
    Ok(o)
}

/// Put the download's files into `m`, each of its folders in `dirs` over the mod's. An ini of the mod that uses the same files
/// goes off, as the new one takes its place. Everything it changes is backed up, so Undo gives it back.
#[allow(clippy::too_many_arguments)]
fn put(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta, name: &str, m: &ModEntry, dirs: HashMap<String, String>, inis: &[Lack]) -> Result<InstallOutcome> {
    let dir = PathBuf::from(&m.path);
    // each file goes with the nearest of those folders around it. The author's readme and pictures stay out, unless an ini
    // loads them
    let mut plan: Vec<(String, PathBuf)> = Vec::new();
    let mut loaded: HashSet<String> = HashSet::new();
    for f in all_files(staging).iter().filter(|f| is_mod_ini(f)) {
        let Ok(text) = crate::ini::read_text(f, crate::ini::FULL_MAX) else { continue };
        loaded.extend(used_files(&crate::ini::parse(&text)).into_iter().filter_map(|v| at(folder_of(&rel_key(staging, f)), v)));
    }
    for f in all_files(staging) {
        let rel = rel_key(staging, &f);
        if name_of(&f).starts_with(".gachamod") || (is_side_file(staging, &f) && !loaded.contains(&rel.to_lowercase())) { continue; }
        let home = dirs.keys().filter(|k| k.is_empty() || rel.starts_with(&format!("{k}/"))).max_by_key(|k| k.len());
        let Some(k) = home else { continue };
        let inside = rel[k.len()..].trim_start_matches('/');
        let to = &dirs[k];
        plan.push((if to.is_empty() { inside.to_string() } else { format!("{to}/{inside}") }, f));
    }
    // two of its folders with the same files for one place are looks, and only one can go in
    let mut seen = HashSet::new();
    let mut twice: Vec<&String> = dirs.iter().filter(|(k, to)| dirs.iter().any(|(k2, t2)| k != &k2 && *to == t2)).map(|(k, _)| k).collect();
    if twice.len() > 1 && plan.iter().any(|(r, _)| !seen.insert(r.to_lowercase())) {
        twice.sort();
        let looks = twice.into_iter().map(|k| Candidate { key: format!("{HOME}{}|{k}", m.id), label: if k.is_empty() { name.into() } else { k.replace('/', " - ") }, preview: own_image(&staging.join(k)).map(|p| p.to_string_lossy().into_owned()), ..Default::default() }).collect();
        return Ok(InstallOutcome { needs_choice: Some(looks), looks: true, ..Default::default() });
    }
    let d = lock(db)?;
    // the mod's own inis in those folders that use the same files make room
    let new_uses: HashSet<String> = inis.iter().filter_map(|l| dirs.get(folder_of(&l.ini)).map(|to| (l, to))).flat_map(|(l, to)| l.files.iter().filter_map(move |v| at(to, v))).collect();
    let mut off: Vec<String> = Vec::new();
    for to in dirs.values().collect::<HashSet<_>>() {
        for e in entries(&if to.is_empty() { dir.clone() } else { dir.join(to) }) {
            let rel = rel_key(&dir, &e);
            if !is_mod_ini(&e) || crate::library::is_off_ini(&name_of(&e)) || plan.iter().any(|(p, _)| p.eq_ignore_ascii_case(&rel)) { continue; }
            let Ok(text) = crate::ini::read_text(&e, crate::ini::FULL_MAX) else { continue };
            let ini = crate::ini::parse(&text);
            let uses: Vec<String> = used_files(&ini).into_iter().filter_map(|v| at(to, v)).collect();
            if !uses.is_empty() && uses.iter().filter(|u| new_uses.contains(*u)).count() * 2 >= uses.len() { off.push(rel); }
        }
    }
    let gone: Vec<(String, String)> = off.iter().map(|o| {
        let (d, n) = o.rsplit_once('/').map_or((String::new(), o.as_str()), |(d, n)| (format!("{d}/"), n));
        let (mut to, mut i) = (format!("{d}DISABLED_{n}"), 2);
        while dir.join(&to).exists() || plan.iter().any(|(r, _)| r.eq_ignore_ascii_case(&to)) { to = format!("{d}DISABLED{i}_{n}"); i += 1; }
        (o.clone(), to)
    }).collect();
    let mut rels: Vec<String> = plan.iter().map(|(r, _)| r.clone()).collect();
    for (a, b) in &gone { rels.push(a.clone()); rels.push(b.clone()); }
    let inis: Vec<&str> = plan.iter().filter(|(r, _)| r.to_ascii_lowercase().ends_with(".ini")).map(|(r, _)| r.rsplit('/').next().unwrap_or(r)).collect();
    let what = match inis.as_slice() { [one] => one.to_string(), [] => "the files".into(), many => format!("{} inis", many.len()) };
    // a new ini from the mod's own page is its update, anything else is a fix by somebody
    let own = page_of(meta.source.as_ref()).is_some_and(|p| page_of(m.source.as_ref()) == Some(p));
    let backup = crate::backups::take_from(&d, game, &m.id, &dir, &rels, &format!("Put {what} from {name} into the mod"), (!own).then_some(name))?;
    let undo = backup.id.clone();
    drop(d);
    let players = crate::library::Own::of(&dir, m)?;
    // the old inis first: one that is open in another program can't go off, and both on would draw over each other
    if let Err(e) = crate::ini::rename_all(&gone.iter().map(|(a, b)| (dir.join(a), dir.join(b))).collect::<Vec<_>>()) {
        crate::backups::take_back(&*lock(db)?, backup, &dir);
        return Err(e);
    }
    copy_all(db, &dir, &plan, backup)?;
    let entry = read_again(db, game, m, meta)?;
    let mut notes = vec![if own { format!("Put {what} into {}, over the old {}. Undo it in the mod's details", m.name, if inis.len() == 1 { "one" } else { "ones" }) }
        else { format!("{name} went into {}. Undo it in the mod's details", m.name) }];
    if let [(a, _)] = gone.as_slice() { notes.push(format!("Turned off {}, which the new one replaces", a.rsplit('/').next().unwrap_or(a))); }
    else if !gone.is_empty() { notes.push(format!("Turned off {} inis, which the new one replaces", gone.len())); }
    // the new ini has the author's keys again. The backup of the one it replaces is Undo for this too
    if !inis.is_empty() {
        let d = lock(db)?;
        if let Some(b) = players.put_keys(&d, game, &entry, &mut notes) { let _ = crate::backups::keep_only(&d, b, &[], &[]); }
    }
    crate::keys::after_install(db, game, std::slice::from_ref(&entry), &mut notes);
    // a live skin's new ini comes without the gate that lets it switch in game. One that can't have it takes the skin out
    let out = {
        let d = lock(db)?;
        let was = crate::live::groups_by_mod(&d, game).contains_key(&m.id);
        crate::live::settle(&d, game);
        was && !crate::live::groups_by_mod(&d, game).contains_key(&m.id)
    };
    if out { notes.push(format!("{} can't switch in the game with this in it, so the in-game menu doesn't list it anymore", m.name)); }
    crate::devtools::mark_behind(game);
    Ok(InstallOutcome { notes, replaced_in: Some(entry), undo: Some(undo), ..Default::default() })
}

/// An installed mod that is a fix for another one here: its inis draw with files that only that mod has.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LooseFix { pub mod_id: String, pub name: String, pub into: String, pub into_name: String }

/// The fixes that were installed as mods of their own, for the offer to put them where they belong. Only the sure ones: every
/// file they lack is in one other mod of the character, and in no second one.
pub fn loose_fixes(mods: &[ModEntry]) -> Vec<LooseFix> {
    let near = |m: &ModEntry, o: &ModEntry| o.id != m.id && o.root() != m.root() && match (&m.character, &o.character) { (Some(a), Some(b)) => a.eq_ignore_ascii_case(b), _ => false };
    mods.iter().filter(|m| m.parent.is_none() && m.ini_count > 0 && !takes_away(&m.name) && mods.iter().any(|o| near(m, o))).filter_map(|m| {
        let l = lacking(Path::new(&m.path))?;
        let files = sought(&l.inis);
        let all: Vec<Place> = mods.iter().filter(|o| near(m, o)).map(|o| seek(o, &files)).collect();
        let tell = telling(&files, &all);
        let mut whole = all.iter().filter(|p| p.has_all(&tell));
        match (whole.next(), whole.next()) {
            (Some(p), None) if p.has_most() && (p.got() > 2 || l.blind) && !p.m.no_auto_fix => Some(LooseFix { mod_id: m.id.clone(), name: m.name.clone(), into: p.m.id.clone(), into_name: p.m.name.clone() }),
            _ => None,
        }
    }).collect()
}

/// What `move_in` did, for Undo: the backup of the mod the files went into, and how things were before the fix's own folder
/// went to the trash, where it comes back from by its id. `notes`: what else the player should know.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovedIn { pub undo: Option<String>, pub was: crate::model::ModStates, pub notes: Vec<String> }

/// Put an installed fix into the mod it is for (`loose_fixes`) and the fix's own folder in the trash. The mod stays on or off.
pub fn move_in(db: &crate::db::Shared, data_dir: &Path, game: &str, id: &str, into: &str) -> Result<MovedIn> {
    let _one = PLACING.lock().unwrap_or_else(|e| e.into_inner());
    let _hold = crate::watch::hold(game);
    let staging = new_staging(data_dir)?;
    let done = (|| {
        let m = {
            let d = lock(db)?;
            let m = crate::library::get(&d, game, id)?;
            let dir = Path::new(&m.path);
            for f in all_files(dir).iter().filter(|f| !name_of(f).starts_with(".gachamod") && !is_side_file(dir, f)) {
                let (rel, to) = (rel_key(dir, f), staging.join(rel_key(dir, f)));
                fs::create_dir_all(to.parent().unwrap_or(&staging))?;
                // as the author made it, without the lines gachamod added for this folder
                let clean = is_mod_ini(f).then(|| fs::read(f).ok()).flatten().and_then(|now| crate::originals::original(&d, game, id, &rel, &now));
                match clean { Some(b) => fs::write(&to, b)?, None => { fs::copy(f, &to)?; } }
            }
            m
        };
        let meta = InstallMeta { name: Some(m.name.clone()), character: m.character.clone(), source: m.source.clone(), ..Default::default() };
        let o = put_answer(db, game, &staging, &meta, &m.name, &format!("{HOME}{into}"))?;
        if o.needs_choice.is_some() { return Err(Error::Invalid("This fix has several looks. Install it again from the mod's page to pick one".into())); }
        // "replaced" stays in the trash for a while in any case, for Undo
        let d = lock(db)?;
        match crate::library::remove(&d, data_dir, game, &[id.to_string()], "replaced") {
            Ok(c) => Ok(MovedIn { undo: o.undo, was: c.states.was, notes: o.notes.into_iter().skip(1).collect() }),
            // open in another program: never in both places at once
            Err(e) => { if let Some(u) = &o.undo { let _ = crate::backups::restore(&d, u); } Err(e) }
        }
    })();
    let _ = remove_scratch(&staging_root(data_dir), &staging);
    done
}

/// Read a mod again after its files changed. A file from its own page counts as its newest, so the page's update flag
/// goes.
pub(super) fn read_again(db: &crate::db::Shared, game: &str, m: &ModEntry, meta: &InstallMeta) -> Result<ModEntry> {
    let d = lock(db)?;
    let dir = Path::new(&m.path);
    let mut sc = crate::library::sidecar_of_entry(dir, m)?;
    if let (Some(s), Some(new)) = (sc.source.as_mut(), meta.source.as_ref()) {
        if s.mod_id == new.mod_id && new.remote_updated > s.remote_updated { s.remote_updated = new.remote_updated; }
    }
    crate::library::add_folder(&d, game, dir, Some(sc))
}
