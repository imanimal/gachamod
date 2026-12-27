//! Parts of a mod: the folders inside a mod folder that hold their own .ini files (an archive's several mods
//! installed as one, a mod another manager kept with its variants in folders of their own, or one split into body, hair
//! and weapon). A part is off when its folder name starts with DISABLED, which 3DMigoto skips, so turning one off leaves
//! the rest of the mod on.

use super::*;

/// One part of a mod, as the drawer lists it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModPart {
    /// Where the folder is in the mod right now, with DISABLED on its name when off ("DISABLED Night", or
    /// "Season pack/DISABLED Night" when one folder holds them all). The key for `set_part`.
    pub folder: String,
    /// The folder's name without DISABLED.
    pub name: String,
    pub enabled: bool,
    pub ini_count: u32,
    pub size_bytes: u64,
}

/// The parts of the mod folder `dir` (`Listing::part_folders`). Empty when there's nothing to choose between.
pub fn parts_in(dir: &Path) -> Vec<ModPart> {
    let here = Listing::whole(dir);
    let mut out: Vec<ModPart> = here.part_folders().into_iter().map(|d| {
        let f = d.inside.facts();
        let enabled = !is_disabled_name(&d.name);
        // a part that is off counts its inis as if it were on, so the list says what turning it on brings
        let inis = if enabled { f.inis } else { ini::mod_inis(&d.path).len() as u32 };
        ModPart { name: display_folder(&d.name).to_string(), folder: rel_of(dir, &d.path).unwrap_or_else(|| d.name.clone()), enabled, ini_count: inis, size_bytes: f.size }
    }).collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// How many of the meshes `of` are among `by`. One named without a first index is the whole mesh, whatever pieces the other
/// side names.
fn met(of: &[(String, String)], by: &[(String, String)]) -> usize {
    let whole: HashSet<&str> = by.iter().filter(|(_, i)| i.is_empty()).map(|(h, _)| h.as_str()).collect();
    let any: HashSet<&str> = by.iter().map(|(h, _)| h.as_str()).collect();
    let exact: HashSet<&(String, String)> = by.iter().collect();
    of.iter().filter(|m| exact.contains(m) || whole.contains(m.0.as_str()) || (m.1.is_empty() && any.contains(m.0.as_str()))).count()
}

/// `part` has nothing to show beside `other`, which draws half of its meshes or more, or is another look of the same textures.
pub(crate) fn drawn_by(part: &ini::QuickFacts, other: &ini::QuickFacts) -> bool {
    if part.draws.is_empty() { same_look(part, other) } else { met(&part.draws, &other.draws) * 2 >= part.draws.len() }
}

/// Two folders are looks of one thing, so only one of them can show: each draws at least half of the meshes the other
/// draws, or, with no mesh on either side, most of the textures they swap are the same. A weapon beside an outfit, the
/// normal and the ultimate model, or a sword and its sheath share some hashes and belong on together. Checked by hand on
/// the inis of 600 archives from GameBanana with several folders. Two with `.pak` sets are when they are for the same things.
pub(crate) fn same_look(a: &ini::QuickFacts, b: &ini::QuickFacts) -> bool {
    if a.paks && b.paks { return a.swaps.iter().any(|p| b.swaps.contains(p)) || !a.main.is_empty() && a.main == b.main && !crate::paks::checks::leans(&a.needs, &b.active) && !crate::paks::checks::leans(&b.needs, &a.active); }
    match (a.draws.is_empty(), b.draws.is_empty()) {
        (false, false) => met(&a.draws, &b.draws) * 2 >= a.draws.len() && met(&b.draws, &a.draws) * 2 >= b.draws.len(),
        (true, true) => a.swaps.iter().filter(|h| b.swaps.contains(h)).count() * 2 > a.swaps.len().max(b.swaps.len()),
        _ => false,
    }
}

/// The parts of a mod in the library.
pub fn parts(db: &Db, game: &str, id: &str) -> Result<Vec<ModPart>> {
    let e = get(db, game, id)?;
    Ok(parts_in(Path::new(&e.path)))
}

/// Saved options of a part that is off live in `mod_vars` under "<mod id>/<part name>", so they don't mix with the
/// mod's own (those are written back when the mod turns on).
fn part_key(id: &str, name: &str) -> String { format!("{id}/{}", name.to_lowercase()) }

/// Turn one part of a mod on or off by renaming its folder. Returns the mod with its new ini count and size.
pub fn set_part(db: &Db, game: &str, id: &str, folder: &str, on: bool) -> Result<ModEntry> {
    let _hold = crate::watch::hold(game);
    let e = get(db, game, id)?;
    if is_imm_rel(&e.rel_path) { return Err(imm_error()); }
    let cx = ctx(db, game)?;
    let dir = PathBuf::from(&e.path);
    let part = parts_in(&dir).into_iter().find(|p| p.folder == folder)
        .ok_or_else(|| Error::Invalid(format!("{} has no part named \"{}\" anymore. Reopen it to refresh the list", e.name, display_folder(folder.rsplit('/').next().unwrap_or(folder)))))?;
    if part.enabled == on { return Ok(e); }
    let key = part_key(&e.id, &part.name);
    let rel = |f: &str| format!("{}/{f}", e.rel_path);

    if !on && e.loaded() {
        if let Some(imp) = &cx.importer {
            if let Ok(v) = ini::user_vars(imp, &rel(&part.folder)) { if !v.is_empty() { let _ = keep_vars(db, game, &key, &v, true); } }
        }
    }
    let want = if on { part.name.clone() } else { format!("{DISABLED_PREFIX}{}", part.name) };
    let old = dir.join(&part.folder);
    let new = unique_child(old.parent().unwrap_or(&dir), &want);
    // the part's rename and the mod's sidecar start no scan: add_folder below reads the mod again
    crate::watch::expect(game, &[&dir]);
    rename_dir(&old, &new)?;

    if on && e.loaded() && !cx.running {
        if let (Some(imp), Ok(vals)) = (&cx.importer, kept_vars(db, game, &key)) {
            if !vals.is_empty() && ini::set_user_vars(imp, &rel(&rel_of(&dir, &new).unwrap_or_else(|| name_of(&new))), &vals).is_ok() {
                let _ = db.conn.execute("DELETE FROM mod_vars WHERE game = ?1 AND mod_id = ?2", params![game, key]);
            }
        }
    }
    let entry = crate::progress::aside(0.0, 0.5, || add_folder(db, game, &dir, None))?;
    crate::progress::aside(0.5, 1.0, || crate::live::regate(db, game));
    Ok(entry)
}

// ── combining mods into one ──

/// "Coca Cola - Red", "Coca Cola - Blue" -> ("Coca Cola", ["Red", "Blue"]): the longest " - " prefix all names share.
fn split_names(names: &[String]) -> Option<(String, Vec<String>)> {
    let first = names.first()?;
    let cut = first.match_indices(" - ").map(|(i, _)| i)
        .filter(|&i| names.iter().all(|n| n.len() > i + 3 && n.is_char_boundary(i + 3) && n[..i + 3].eq_ignore_ascii_case(&first[..i + 3])))
        .last()?;
    Some((first[..cut].trim().to_string(), names.iter().map(|n| n[cut + 3..].trim().to_string()).collect()))
}

/// Make several mods the parts of one mod: a new folder (next to the first mod that is on) holds each mod's folder,
/// named after it. The whole keeps the first one's id, details and preview, so profiles and links still find it. A
/// part that draws the same thing as an earlier one starts off. Saved options move along.
pub fn merge(db: &Db, game: &str, ids: &[String]) -> Result<ModChange> {
    let mut mods: Vec<ModEntry> = ids.iter().map(|id| get(db, game, id)).collect::<Result<_>>()?;
    if mods.len() < 2 { return Err(Error::Invalid("Pick at least two mods to combine".into())); }
    if mods.iter().any(|m| is_imm_rel(&m.rel_path)) { return Err(imm_error()); }
    if let Some(m) = mods.iter().find(|m| !Path::new(&m.path).is_dir()) {
        return Err(Error::Invalid(format!("{}'s folder is gone. Rescan to refresh the list", m.name)));
    }
    // the first one that is on leads (an archive's main mod), the rest keep their order
    if let Some(i) = mods.iter().position(|m| m.loaded()) { let lead = mods.remove(i); mods.insert(0, lead); }
    let cx = ctx(db, game)?;
    let names: Vec<String> = mods.iter().map(|m| m.name.clone()).collect();
    let (base, part_names) = split_names(&names).unwrap_or_else(|| (mods[0].name.clone(), names.clone()));
    let lead_dir = PathBuf::from(&mods[0].path);
    let lead_sc = sidecar_of_entry(&lead_dir, &mods[0])?;
    let parent = lead_dir.parent().map(Path::to_path_buf).unwrap_or_else(|| cx.root.clone());
    let top = unique_child(&parent, &crate::install::sanitize_name(&base));
    fs::create_dir(&top)?;

    // every folder moves first; when one can't, the ones moved go back, so a failure leaves the mods as they were
    let mut shown: Vec<ini::QuickFacts> = Vec::new();
    let mut placed: Vec<(PathBuf, PathBuf, bool, Vec<VarValue>)> = Vec::new();
    for (m, name) in crate::progress::each(mods.iter().zip(&part_names)) {
        let dir = PathBuf::from(&m.path);
        // options as they are now: from d3dx_user.ini when on, else gachamod's own store
        let mut own = if m.loaded() { cx.importer.as_ref().and_then(|imp| ini::user_vars(imp, &m.rel_path).ok()).unwrap_or_default() } else { Vec::new() };
        own.extend(kept_vars(db, game, &m.id).unwrap_or_default());
        let facts = ini::quick_facts(&dir);
        let on = !shown.iter().any(|s| same_look(s, &facts));
        if on { shown.push(facts); }
        let part = crate::install::sanitize_name(name);
        let want = if on { part.clone() } else { format!("{DISABLED_PREFIX}{part}") };
        let target = unique_child(&top, &want);
        if let Err(err) = rename_dir(&dir, &target) {
            for (from, to, _, _) in placed.iter().rev() {
                if let Err(e) = rename_dir(to, from) { crate::logs::warn(format!("couldn't move {} back to {}: {e}", to.display(), from.display())); }
            }
            let _ = fs::remove_dir(&top);
            return Err(err);
        }
        placed.push((dir, target, on, own));
    }

    let mut vars: Vec<VarValue> = Vec::new();
    let mut parts_off = Vec::new();
    let mut folders = Vec::new();
    for (i, (_, target, on, own)) in placed.into_iter().enumerate() {
        // where it came from, for updates of the whole: they bring the lead again, and what came in the same download
        let was = if i == 0 { lead_sc.clone() } else { sidecar_of_entry(&target, &mods[i]).unwrap_or_else(|_| from_row(&mods[i])) };
        match if i == 0 { Some(true) } else { same_download(lead_sc.source.as_ref(), was.source.as_ref()) } {
            Some(own) => PartMark { own, variant: was.variant, source: was.source }.put(&target),
            None => { let _ = fs::remove_file(target.join(PART_FILE)); }
        }
        let _ = fs::remove_file(target.join(SIDECAR_FILE));
        let folder = name_of(&target);
        folders.push((mods[i].id.clone(), display_folder(&folder).to_string()));
        if on {
            vars.extend(own.into_iter().map(|v| VarValue { ini: format!("{folder}/{}", v.ini), ..v }));
        } else {
            let key = part_key(&mods[0].id, display_folder(&folder));
            if !own.is_empty() { let _ = keep_vars(db, game, &key, &own, true); }
            parts_off.push(display_folder(&folder).to_string());
        }
        // the lead's own picture moves up so the whole shows it: only a file right in its folder, named by its sidecar
        if i == 0 {
            let names = lead_sc.custom_preview.iter().chain(lead_sc.preview.iter()).filter(|f| !f.contains(['/', '\\', ':']) && preview_ext(f).is_some());
            for f in names {
                if target.join(f).is_file() && fs::symlink_metadata(top.join(f)).is_err() { let _ = fs::copy(target.join(f), top.join(f)); }
            }
        }
    }

    crate::profiles::combined(db, game, &folders)?;
    let sc = Sidecar { name: base.clone(), variant: None, preview_backups: Vec::new(), ..lead_sc };
    for m in &mods[1..] {
        db.conn.execute("DELETE FROM mods WHERE game = ?1 AND id = ?2", params![game, m.id])?;
        db.conn.execute("DELETE FROM mod_vars WHERE game = ?1 AND mod_id = ?2", params![game, m.id])?;
    }
    db.conn.execute("DELETE FROM mod_vars WHERE game = ?1 AND mod_id = ?2", params![game, mods[0].id])?;
    let entry = add_folder(db, game, &top, Some(sc))?;
    if !vars.is_empty() {
        keep_vars(db, game, &entry.id, &vars, true)?;
        if entry.loaded() && !cx.running { write_kept(db, &cx, &entry); }
    }
    crate::progress::aside(1.0, 1.0, || crate::live::regate(db, game));
    let mut change = ModChange { changed: vec![entry], removed: mods[1..].iter().map(|m| m.id.clone()).collect(), ..Default::default() };
    change.notes.push(format!("Combined {} mods into {base}", mods.len()));
    if !parts_off.is_empty() {
        let (verb, pron) = if parts_off.len() == 1 { ("draws", "it's") } else { ("draw", "they're") };
        change.notes.push(format!("{} {verb} the same things as another part, so {pron} off", crate::ini::oxford(&parts_off, 8)));
    }
    finish(db, game, &change);
    Ok(change)
}

/// Mods an older gachamod installed one per folder from the same archive ("Coca Cola - Red", "Coca Cola - Blue")
/// become the parts of one mod. Runs once per game, from the scan.
pub(crate) fn merge_split_installs(db: &Db, game: &str) {
    let key = format!("{game}.partsMerged");
    if db.setting(&key).ok().flatten().is_some() { return; }
    let _ = db.set_setting(&key, "1");
    let Ok(all) = list(db, game) else { return };
    let mut groups: HashMap<(u64, u64, String), Vec<(String, String)>> = HashMap::new();
    for m in &all {
        let Some(src) = &m.source else { continue };
        let Some(sc) = read_sidecar(Path::new(&m.path)) else { continue };
        if sc.variant.is_none() || is_imm_rel(&m.rel_path) { continue; }
        let k = (src.mod_id, src.file_id.unwrap_or(0), m.group.clone().unwrap_or_default().to_lowercase());
        groups.entry(k).or_default().push((m.id.clone(), m.name.clone()));
    }
    for list in groups.into_values().filter(|l| l.len() > 1) {
        let names: Vec<String> = list.iter().map(|(_, n)| n.clone()).collect();
        if split_names(&names).is_none() { continue; }
        let ids: Vec<String> = list.into_iter().map(|(id, _)| id).collect();
        let _ = merge(db, game, &ids);
    }
}
