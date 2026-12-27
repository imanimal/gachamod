//! Textures, meshes and shaders that came without an ini: they replace files in the mod they were made for. Read on 100
//! such archives from GameBanana: for one on the mod's own page the file names match that mod's, one in four holds several
//! looks of the same files, and the rest are for a mod the page names or links to.

use super::*;
use kind::PART_EXT;
use std::collections::{HashMap, HashSet};

/// Where one file of the archive goes in the mod: the files there with its name, by the most folders in common, so
/// "Avatars/Lauma.dds" replaces that one and not "Portraits/Lauma.dds".
fn targets(rel: &str, there: &HashMap<String, Vec<String>>) -> Vec<String> {
    let parts: Vec<String> = rel.to_lowercase().split('/').rev().map(str::to_string).collect();
    let Some(same) = there.get(&parts[0]) else { return Vec::new() };
    let common = |t: &str| t.to_lowercase().split('/').rev().zip(&parts).take_while(|(a, b)| a == b).count();
    let best = same.iter().map(|t| common(t)).max().unwrap_or(0);
    same.iter().filter(|t| common(t) == best).cloned().collect()
}

/// The mod's files by lowercase name, as paths inside it.
fn files_by_name(m: &ModEntry) -> HashMap<String, Vec<String>> {
    let dir = Path::new(&m.path);
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for e in walkdir::WalkDir::new(dir).follow_links(false).max_depth(8).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        out.entry(e.file_name().to_string_lossy().to_lowercase()).or_default().push(rel_key(dir, e.path()));
    }
    out
}

/// The archive's folders that each hold a full set: no file name twice in one. Several mean several looks.
fn looks(dir: &str, files: &[String], out: &mut Vec<(String, Vec<String>)>) {
    let name = |f: &str| f.rsplit('/').next().unwrap_or(f).to_lowercase();
    let mut seen = HashSet::new();
    if files.iter().all(|f| seen.insert(name(f))) { out.push((dir.to_string(), files.to_vec())); return; }
    let inside = |f: &str| if dir.is_empty() { f.to_string() } else { f[dir.len() + 1..].to_string() };
    let (mut here, mut below): (Vec<String>, Vec<(String, Vec<String>)>) = (Vec::new(), Vec::new());
    for f in files {
        let Some((first, _)) = inside(f).split_once('/').map(|(a, b)| (a.to_string(), b.to_string())) else { here.push(f.clone()); continue };
        let d = if dir.is_empty() { first } else { format!("{dir}/{first}") };
        match below.iter_mut().find(|(b, _)| *b == d) { Some((_, v)) => v.push(f.clone()), None => below.push((d, vec![f.clone()])) }
    }
    if !here.is_empty() { out.push((dir.to_string(), here)); }
    for (d, v) in below { looks(&d, &v, out); }
}

type Home<'a> = (&'a ModEntry, HashMap<String, Vec<String>>);

/// The mod these files belong in: one from the same page, then the one the page links to or names, when it is the only one here
/// that it names and has all of these files. A name that no mod here has says nothing, but half of the names must be there. Else
/// the mods to ask about. `into` is the player's answer.
fn home<'a>(mods: &'a [ModEntry], meta: &InstallMeta, names: &HashSet<String>, said: &str, into: Option<&str>) -> std::result::Result<Home<'a>, Vec<&'a ModEntry>> {
    if let Some(id) = into { return mods.iter().find(|m| m.id == id).map(|m| (m, files_by_name(m))).ok_or_else(Vec::new); }
    let page = |m: &ModEntry| m.source.as_ref().map(|s| s.mod_id).filter(|&i| i > 0);
    let own = meta.source.as_ref().map(|s| s.mod_id).filter(|&i| i > 0);
    let share = |there: &HashMap<String, Vec<String>>| names.iter().filter(|n| there.contains_key(*n)).count();
    // on its own page one name in five will do, as looks bring names of their own. Several mods from the page: the one with the
    // most of these files, and of those the one that is on
    let mut same: Vec<Home> = mods.iter().filter(|m| own.is_some() && page(m) == own).map(|m| (m, files_by_name(m))).filter(|(_, t)| share(t) * 5 >= names.len()).collect();
    let most = same.iter().map(|(_, t)| share(t)).max().unwrap_or(0);
    same.retain(|(_, t)| share(t) == most);
    if same.iter().filter(|(m, _)| m.enabled).count() == 1 { same.retain(|(m, _)| m.enabled); }
    match same.len() { 0 => {} 1 => return Ok(same.remove(0)), _ => return Err(same.into_iter().map(|(m, _)| m).collect()) }
    let mut all: Vec<Home> = mods.iter().filter(|m| addon::same_character(m, meta)).map(|m| (m, files_by_name(m))).collect();
    let tell: Vec<&String> = names.iter().filter(|n| all.iter().any(|(_, t)| t.contains_key(*n))).collect();
    let half = |t: &HashMap<String, Vec<String>>| share(t) * 2 >= names.len();
    let whole = |t: &HashMap<String, Vec<String>>| !tell.is_empty() && share(t) == tell.len();
    let told = addon::pointed(mods, meta, said, |m| all.iter().any(|(x, t)| x.id == m.id && half(t)));
    let is_told = |m: &ModEntry| told.iter().any(|x| x.id == m.id);
    if let [one] = told.as_slice() {
        if let Some(i) = all.iter().position(|(m, t)| m.id == one.id && half(t) && whole(t)) { return Ok(all.swap_remove(i)); }
    }
    // a mod whose page is known isn't the one that this page links to
    all.retain(|(m, t)| half(t) && (is_told(m) || (whole(t) && (meta.needs.is_empty() || page(m).is_none()))));
    all.sort_by_key(|(m, t)| (std::cmp::Reverse((is_told(m), addon::points(m, meta, said), share(t))), !m.enabled));
    Err(all.into_iter().map(|(m, _)| m).collect())
}

/// One of these mods is the one these files are for, or may be.
pub(super) fn has_home(mods: &[ModEntry], staging: &Path, meta: &InstallMeta) -> bool {
    let names: HashSet<String> = all_files(staging).iter().filter(|f| PART_EXT.contains(&ext_of(f).as_str())).map(|f| name_of(f).to_lowercase()).collect();
    match home(mods, meta, &names, &addon::said(staging, meta), None) { Ok(_) => true, Err(ask) => !ask.is_empty() }
}

/// Put textures and model files that came without an ini into the mod they belong to, over its own files, which are
/// backed up first so the mod's details can undo it. Several looks of the same files are the player's to pick (`choose`
/// holds the folders). None when no mod you have is the one. `into`: the mod the player picked.
pub(super) fn place(db: &crate::db::Shared, game: &str, staging: &Path, meta: &InstallMeta, name: &str, choose: &[String], into: Option<&str>) -> Result<Option<InstallOutcome>> {
    let files: Vec<String> = all_files(staging).iter().filter(|f| PART_EXT.contains(&ext_of(f).as_str())).map(|f| rel_key(staging, f)).collect();
    let names: HashSet<String> = files.iter().map(|f| f.rsplit('/').next().unwrap_or(f).to_lowercase()).collect();
    if files.is_empty() { return Ok(None); }
    let d = lock(db)?;
    let mods = crate::library::list(&d, game)?;
    // the answer now, or the one the player gave for this page before
    let kept = if into.is_none() { addon::answer_of(&d, game, meta) } else { None };
    let into = into.or(kept.as_deref().and_then(|a| a.strip_prefix(addon::HOME))).filter(|id| mods.iter().any(|m| m.id == *id));
    let said = if into.is_some() { String::new() } else { addon::said(staging, meta) };
    // a mod excluded from automatic fixes keeps its files
    let (m, there) = match home(&mods, meta, &names, &said, into) {
        Ok((m, there)) if !m.no_auto_fix => (m, there),
        Err(ask) if ask.iter().any(|m| !m.no_auto_fix) => return Ok(Some(addon::ask_into(ask.into_iter().filter(|m| !m.no_auto_fix)))),
        _ => return Ok(None),
    };
    let to: HashMap<&String, Vec<String>> = files.iter().map(|f| (f, targets(f, &there))).collect();
    let mut taken = HashSet::new();
    let twice = files.iter().flat_map(|f| &to[f]).any(|t| !taken.insert(t.to_lowercase()));
    let mut from: Vec<&String> = files.iter().filter(|f| !to[*f].is_empty()).collect();
    if twice {
        let mut sets = Vec::new();
        looks("", &files, &mut sets);
        sets.retain(|(_, v)| v.iter().any(|f| !to[f].is_empty()));
        if sets.len() > 1 && choose.is_empty() {
            let own: Vec<String> = sets.iter().map(|(k, _)| k.rsplit('/').next().unwrap_or(k).to_string()).collect();
            let cands = sets.iter().enumerate().map(|(i, (key, v))| {
                let dir = if key.is_empty() { staging.to_path_buf() } else { staging.join(key) };
                let alone = own.iter().filter(|n| n.eq_ignore_ascii_case(&own[i])).count() == 1;
                let label = if key.is_empty() { name.to_string() } else if alone { own[i].clone() } else { key.replace('/', " - ") };
                let size = v.iter().filter_map(|f| fs::metadata(staging.join(f)).ok()).map(|x| x.len()).sum();
                let key = into.map_or(key.clone(), |id| format!("{}{id}|{key}", addon::HOME));
                Candidate { key, label, ini_count: 0, size, preview: own_image(&dir).map(|p| p.to_string_lossy().into_owned()), ..Default::default() }
            }).collect();
            return Ok(Some(InstallOutcome { needs_choice: Some(cands), looks: true, ..Default::default() }));
        }
        if !choose.is_empty() {
            let picked: HashSet<&String> = sets.iter().filter(|(k, _)| choose.contains(k)).flat_map(|(_, v)| v).collect();
            from.retain(|f| picked.contains(*f));
        }
    }
    // of two files for one place the later one stays
    let mut plan: Vec<(String, &String)> = Vec::new();
    for f in from { for t in &to[f] { plan.retain(|(p, _)| p != t); plan.push((t.clone(), f)); } }
    if plan.is_empty() { return Ok(None); }
    let dir = PathBuf::from(&m.path);
    let rels: Vec<String> = plan.iter().map(|(t, _)| t.clone()).collect();
    let used: HashSet<&String> = plan.iter().map(|(_, f)| *f).collect();
    let what = match used.iter().next() { Some(f) if used.len() == 1 => f.rsplit('/').next().unwrap_or(f).to_string(), _ => format!("{} files", used.len()) };
    let label = if used.len() == 1 { format!("Replaced {what} with the one from {name}") } else { format!("Replaced {what} with the ones from {name}") };
    let own = meta.source.as_ref().map(|s| s.mod_id).filter(|&i| i > 0).is_some_and(|p| m.source.as_ref().is_some_and(|s| s.mod_id == p));
    let backup = crate::backups::take_from(&d, game, &m.id, &dir, &rels, &label, (!own).then_some(name))?;
    let undo = backup.id.clone();
    drop(d);
    let files: Vec<(String, PathBuf)> = plan.iter().map(|(t, f)| (t.clone(), staging.join(f))).collect();
    copy_all(db, &dir, &files, backup)?;
    let note = format!("Replaced {what} in {}. Undo it in the mod's details", m.name);
    let entry = addon::read_again(db, game, m, meta)?;
    Ok(Some(InstallOutcome { notes: vec![note], replaced_in: Some(entry), undo: Some(undo), ..Default::default() }))
}
