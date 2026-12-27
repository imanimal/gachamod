//! The new copy of a mod that an update brings, put together beside the old one before that goes: the download where the
//! mod's own part was, and what the player added to the mod (library/origin.rs) as they had it. And what a crash or a power
//! cut left of an update (`HalfDone`), which the next start finishes or takes back.

use super::parts::{around, dir_of, switch};
use super::*;
use crate::library::{drawn_by, pieces, same_look, CameFrom, ModPart, PartMark, Piece, PART_FILE};
use crate::model::ModStates;
use std::collections::HashSet;

// ── what the old copy holds ──

/// What a piece was called in its download, whatever the player calls it now.
fn first_name(p: &Piece) -> String {
    p.variant.as_deref().and_then(|v| v.rsplit('/').next()).filter(|v| !v.is_empty()).map_or_else(|| p.name.clone(), |v| sanitize_name(crate::library::display_folder(v)))
}

/// The archive's folder that a piece is.
fn folder_for<'a>(all: &'a [Candidate], p: &Piece) -> Option<&'a Candidate> {
    all.iter().find(|c| p.variant.as_deref() == Some(c.key.as_str())).or_else(|| all.iter().find(|c| sanitize_name(&c.label).eq_ignore_ascii_case(&first_name(p))))
}

/// The archive folders an update of a mod with these pieces installs without asking: all of its own, and one the player may
/// have put there when the archive has it. None when the archive lacks one of its own, or has nothing of it by name.
pub(super) fn wanted(dir: &Path, here: &[Piece], all: &[Candidate]) -> Option<Vec<String>> {
    let own: Vec<&Piece> = here.iter().filter(|p| p.from == CameFrom::Mod).collect();
    let mut keys: Vec<String> = Vec::new();
    match own.as_slice() {
        // one folder: by the folders inside it, as for a mod that stands alone
        [one] if one.variant.is_none() => {
            let parts = crate::library::parts_in(&dir_of(dir, &one.rel));
            if parts.is_empty() { return None; }
            for p in &parts { keys.push(all.iter().find(|c| sanitize_name(&c.label).eq_ignore_ascii_case(&p.name))?.key.clone()); }
        }
        _ => for p in &own { keys.push(folder_for(all, p)?.key.clone()); },
    }
    keys.extend(here.iter().filter(|p| p.from == CameFrom::Unknown).filter_map(|p| folder_for(all, p)).map(|c| c.key.clone()));
    keys.sort();
    keys.dedup();
    (!keys.is_empty()).then_some(keys)
}

/// The parts the download may bring again, on or off as the player has them, by the names they have in it.
pub(super) fn states(dir: &Path, here: &[Piece]) -> Vec<ModPart> {
    let one = matches!(here.iter().filter(|p| p.from == CameFrom::Mod).collect::<Vec<_>>().as_slice(), [_]);
    here.iter().filter(|p| p.from != CameFrom::Player).flat_map(|p| {
        if one && p.from == CameFrom::Mod { return crate::library::parts_in(&dir_of(dir, &p.rel)); }
        vec![ModPart { name: first_name(p), enabled: p.on, ..Default::default() }]
    }).collect()
}

/// Files that say nothing about where a folder came from, however alike two of them are.
pub(super) fn forget_marks(staging: &Path) {
    for f in all_files(staging) { if name_of(&f) == PART_FILE { let _ = fs::remove_file(f); } }
}

/// Two copies of one mod: they draw the same, or have an ini or a set of the same name.
fn alike(a: &Path, b: &Path) -> bool {
    let names = |d: &Path| -> HashSet<String> { all_files(d).iter().map(|f| name_of(f).to_lowercase()).filter(|n| crate::library::is_ini(n) || crate::paks::makes_mod(n)).collect() };
    !names(a).is_disjoint(&names(b)) || same_look(&crate::ini::quick_facts(a), &crate::ini::quick_facts(b))
}

/// The download has none of the parts the mod draws, so it is no update of it, whatever the page says: icons, a weapon, an .ini, a fix for
/// one texture. A new version shares a mesh with it or, when a game update changed every hash, the name of a model file. Held against
/// 3,024 real pairs of versions it stops 4, and a file that is stopped still goes in, beside the mod.
pub(super) fn only_a_part(old: &ModEntry, staging: &Path, meta: &InstallMeta) -> bool {
    let (was, now) = (old.source.as_ref(), meta.source.as_ref());
    let stem = |s: Option<&crate::model::ModSource>| s.and_then(|s| s.file_name.as_deref()).map(file_stem).filter(|n| !n.is_empty());
    if was.is_some_and(|w| w.file_id.is_some() && now.is_some_and(|n| n.file_id == w.file_id)) || stem(was).is_some_and(|w| stem(now) == Some(w)) { return false; }
    let dir = Path::new(&old.path);
    // a program draws nothing, and its folder can be called something else in every version
    if crate::paks::code::brings(dir) && crate::paks::code::brings(staging) { return false; }
    let (a, b) = (crate::ini::quick_facts(dir), crate::ini::quick_facts(staging));
    if a.paks || b.paks { return a.paks && b.paks && !a.active.is_empty() && !b.active.is_empty() && !a.active.iter().any(|x| b.active.contains(x)) && (a.main.is_empty() || a.main != b.main) && !alike(dir, staging); }
    let files = |d: &Path, ext: &[&str]| -> HashSet<String> { all_files(d).iter().filter(|f| ext.contains(&ext_of(f).as_str())).map(|f| name_of(f).to_lowercase()).collect() };
    let (models, all) = (["ib", "buf", "vb"], ["ib", "buf", "vb", "dds", "png", "jpg", "jpeg"]);
    let common = || a.active.iter().any(|h| b.active.contains(h));
    let (had, has) = (files(dir, &models), files(staging, &models));
    if had.is_empty() || a.draws.is_empty() {
        let had = files(dir, &all);
        // a mod that is only an .ini gets new hashes with every game update
        return !had.is_empty() && !a.active.is_empty() && !common() && had.is_disjoint(&files(staging, &all)) && !alike(dir, staging);
    }
    if has.is_empty() && b.draws.is_empty() { return tree_facts(staging).1 * 10 < tree_facts(dir).1 || !common() && files(dir, &all).is_disjoint(&files(staging, &all)); }
    had.is_disjoint(&has) && !a.draws.iter().any(|(h, _)| b.draws.iter().any(|(x, _)| x == h)) && !(b.draws.is_empty() && common())
}

/// A download's name without its version, its extension and the letters GameBanana adds to a name that was taken.
fn file_stem(name: &str) -> String {
    let name = name.to_lowercase();
    let mut words: Vec<&str> = name.rsplit_once('.').map_or(name.as_str(), |(n, _)| n).split(|c: char| !c.is_alphanumeric()).collect();
    if words.len() > 1 && words.last().is_some_and(|w| w.len() == 5 && w.chars().all(|c| c.is_ascii_hexdigit())) { words.pop(); }
    words.retain(|w| !w.strip_prefix('v').unwrap_or(w).chars().all(|c| c.is_ascii_digit()));
    words.concat()
}

// ── the new copy ──

/// Where the download goes in the new copy.
enum Place {
    /// It is this folder ("" is the mod's folder itself). `new`: a folder the old copy doesn't have.
    At { rel: String, new: bool },
    /// Its folders go side by side into this one.
    Among(String),
}

pub(super) struct Plan {
    /// What stays, as the player has it.
    kept: Vec<Piece>,
    /// What the download takes the place of.
    gone: Vec<Piece>,
    /// The folders of a download that has several.
    came: Vec<Piece>,
    place: Place,
}

fn parent_of(rel: &str) -> &str { rel.rsplit_once('/').map_or("", |(p, _)| p) }
fn child(parent: &str, name: &str) -> String { if parent.is_empty() { name.to_string() } else { format!("{parent}/{name}") } }

/// What an update does with a mod that holds something of the player's (`here`: its pieces). None when it doesn't, so the
/// download takes the whole folder's place. `src`: the download, `combined` when several of its folders go in, `name`: what
/// a new folder for it is called.
pub(super) fn plan(old: &ModEntry, here: Vec<Piece>, src: &Path, cand: &Candidate, combined: bool, name: &str) -> Option<Plan> {
    if here.iter().all(|p| p.from == CameFrom::Mod) { return None; }
    let dir = Path::new(&old.path);
    let came: Vec<Piece> = if combined { pieces(src).into_iter().filter(|p| !p.rel.is_empty()).collect() } else { Vec::new() };
    let none_own = !here.iter().any(|p| p.from == CameFrom::Mod);
    // of a mod from before parts said where they came from, one that is in the download is the mod's. A download that is one
    // folder says less: then only the one with the mod's own name, and only when it has the same files or draws the same
    let whole = [sanitize_name(&old.name), sanitize_name(&cand.label)];
    let mut found = false;
    let (gone, kept): (Vec<Piece>, Vec<Piece>) = here.into_iter().partition(|p| match p.from {
        CameFrom::Mod => true,
        CameFrom::Player => false,
        CameFrom::Unknown if combined => came.iter().any(|c| first_name(c).eq_ignore_ascii_case(&p.name)),
        CameFrom::Unknown => {
            let it = none_own && !found && whole.iter().any(|n| n.eq_ignore_ascii_case(&p.name)) && alike(&dir_of(dir, &p.rel), src);
            found |= it;
            it
        }
    });
    if kept.is_empty() { return None; }
    let beside = |of: &[Piece]| around(&of.iter().map(|p| p.rel.as_str()).collect::<Vec<_>>());
    let fresh = |node: String| Place::At { rel: child(&node, &name_of(&unique_child(&dir_of(dir, &node), &sanitize_name(name)))), new: true };
    let place = match gone.as_slice() {
        [] if !combined => fresh(beside(&kept)),
        some if some.iter().any(|p| p.rel.is_empty()) => Place::At { rel: String::new(), new: false },
        // a mod of its own that went into this one, whatever its download holds now
        [one] if !combined || (one.from == CameFrom::Mod && one.variant.is_none()) => Place::At { rel: one.rel.clone(), new: false },
        some if combined => {
            let node = beside(if some.is_empty() { &kept } else { some });
            // a folder the download's inis load from must keep its name, so it can't share a folder with a part called that
            let taken = |f: &PathBuf| kept.iter().any(|k| parent_of(&k.rel) == node && k.name.eq_ignore_ascii_case(crate::library::display_folder(&name_of(f))));
            let clash = entries(src).iter().any(|f| !came.iter().any(|c| c.rel == name_of(f)) && taken(f));
            if clash { fresh(node) } else { Place::Among(node) }
        }
        some => Place::At { rel: some.iter().find(|p| p.variant.as_deref() == Some(cand.key.as_str()) || first_name(p).eq_ignore_ascii_case(&sanitize_name(&cand.label))).unwrap_or(&some[0]).rel.clone(), new: false },
    };
    Some(Plan { kept, gone, came, place })
}

/// The new copy, beside the old one.
#[derive(Default)]
pub(super) struct Built {
    /// The parts that came along, by their paths in it.
    pub stays: Vec<String>,
    /// Where the download's folders are in it: (path in the download, path here).
    at: Vec<(String, String)>,
    /// How many parts it turned off, because they draw what another one does.
    pub off: usize,
}

impl Built {
    /// Where a file of the download is in the new copy.
    pub fn place_of(&self, rel: &str) -> String {
        self.at.iter().find_map(|(from, to)| {
            let rest = if from.is_empty() { rel } else { rel.strip_prefix(from.as_str())?.strip_prefix('/')? };
            Some(child(to, rest))
        }).unwrap_or_else(|| rel.to_string())
    }
}

/// Copy a mod's folder without what is in `but` (paths inside it).
fn copy_but(from: &Path, to: &Path, at: &str, but: &HashSet<String>) -> Result<()> {
    for f in entries(from) {
        let rel = child(at, &name_of(&f));
        let target = to.join(name_of(&f));
        if but.contains(&rel) { continue; }
        if but.iter().any(|b| b.strip_prefix(&rel).is_some_and(|r| r.starts_with('/'))) {
            fs::create_dir(&target)?;
            copy_but(&f, &target, &rel, but)?;
        } else { crate::library::copy_tree(&f, &target)?; }
    }
    Ok(())
}

/// Put the new copy together at `next`, from the download `src` and what stays of the old copy, which isn't touched: it goes
/// to the trash whole, so Undo has all of it. `mark`: what the download's folder says of itself when it is a part.
pub(super) fn build(old: &Path, plan: &Plan, src: &Path, next: &Path, mark: PartMark) -> Result<Built> {
    let mut out = Built { stays: plan.kept.iter().map(|p| p.rel.clone()).collect(), ..Default::default() };
    let size = |rel: &str| tree_facts(&dir_of(old, rel)).1;
    let within = |p: &Piece| plan.gone.iter().any(|g| g.rel.is_empty() || p.rel.strip_prefix(&g.rel).is_some_and(|r| r.starts_with('/')));
    let inner: u64 = plan.kept.iter().filter(|p| within(p)).map(|p| size(&p.rel)).sum();
    crate::platform::ensure_room(next, (size("") + inner).saturating_sub(plan.gone.iter().map(|p| size(&p.rel)).sum()))?;
    if plan.is_part() {
        fs::create_dir(next)?;
        // the mod's details and pictures come with the update, like for any mod
        let sc = crate::library::read_sidecar(old).unwrap_or_default();
        let pictures = sc.custom_preview.into_iter().chain(sc.preview).chain(sc.preview_backups).filter(|p| !p.contains(['/', '\\']));
        let but: HashSet<String> = plan.gone.iter().map(|p| p.rel.clone()).chain(pictures)
            .chain(entries(old).iter().map(|f| name_of(f)).filter(|n| n.starts_with(crate::model::SIDECAR_FILE))).collect();
        copy_but(old, next, "", &but)?;
    }
    // new folders that are on, which nothing in the old copy says anything about
    let mut fresh: Vec<PathBuf> = Vec::new();
    match &plan.place {
        Place::At { rel, .. } if rel.is_empty() => {
            move_dir(src, next)?;
            out.at.push((String::new(), String::new()));
        }
        Place::At { rel, new } => {
            let to = next.join(rel);
            if let Some(p) = to.parent() { fs::create_dir_all(p)?; }
            move_dir(src, &to)?;
            mark.put(&to);
            out.at.push((String::new(), rel.clone()));
            if *new { fresh.push(to); }
        }
        Place::Among(node) => {
            let to = dir_of(next, node);
            fs::create_dir_all(&to)?;
            // onto this drive in one go, then each folder to its place
            let all = next.join(".gachamod-new");
            move_dir(src, &all)?;
            for f in entries(&all) {
                let name = name_of(&f);
                let part = plan.came.iter().find(|c| c.rel == name);
                let was = part.and_then(|c| plan.gone.iter().find(|p| (c.variant.is_some() && p.variant == c.variant) || first_name(p).eq_ignore_ascii_case(&first_name(c))));
                let target = match (part, was) {
                    (Some(_), Some(p)) => next.join(&p.rel),
                    (Some(_), None) => unique_child(&to, &name),
                    // the old version's readme or shared textures, which came along above
                    (None, _) => { let t = to.join(&name); if fs::symlink_metadata(&t).is_ok() { crate::library::remove_tree(&t)?; } t }
                };
                if let Some(p) = target.parent() { fs::create_dir_all(p)?; }
                crate::platform::rename_new(&f, &target)?;
                out.at.push((name, rel_key(next, &target)));
                if part.is_some_and(|c| c.on) && was.is_none() { fresh.push(target); }
            }
            fs::remove_dir(&all)?;
        }
    }
    // a part in a folder that the download took the place of, under its own name unless the download has a folder called that
    for (p, stays) in plan.kept.iter().zip(&mut out.stays).filter(|(p, _)| within(p)) {
        let (parent, name) = (dir_of(next, parent_of(&p.rel)), name_of(Path::new(&p.rel)));
        fs::create_dir_all(&parent)?;
        let to = if fs::symlink_metadata(parent.join(&name)).is_err() { parent.join(&name) } else { unique_child(&parent, &name) };
        crate::library::copy_tree(&old.join(&p.rel), &to)?;
        *stays = rel_key(next, &to);
    }
    // two parts never draw over each other: the player's own look stays on, what may be of the mod's old version doesn't
    for new in fresh {
        let look = crate::ini::quick_facts(&new);
        let of = |i: usize| crate::ini::quick_facts(&next.join(&out.stays[i]));
        let on = |from: CameFrom| plan.kept.iter().enumerate().filter(move |(_, p)| p.on && p.from == from).map(|(i, _)| i);
        if on(CameFrom::Player).any(|i| same_look(&look, &of(i))) {
            let (from, to) = (rel_key(next, &new), rel_key(next, &switch(&new, false)?));
            for (_, at) in out.at.iter_mut().filter(|(_, at)| *at == from) { *at = to.clone(); }
            out.off += 1;
            continue;
        }
        for i in on(CameFrom::Unknown).filter(|&i| drawn_by(&of(i), &look)).collect::<Vec<_>>() {
            if crate::library::is_disabled_name(&name_of(Path::new(&out.stays[i]))) { continue; }
            out.stays[i] = rel_key(next, &switch(&next.join(&out.stays[i]), false)?);
            out.off += 1;
        }
    }
    Ok(out)
}

impl Plan {
    /// The download is a part of the mod, not the mod's folder itself.
    pub fn is_part(&self) -> bool { !matches!(&self.place, Place::At { rel, .. } if rel.is_empty()) }

    /// What stayed, for the player to read.
    pub fn say(&self) -> Vec<String> {
        let of = |from| -> Vec<String> {
            let mut v: Vec<String> = self.kept.iter().filter(|p| p.from == from).map(|p| p.name.clone()).collect();
            v.sort_by_key(|n| n.to_lowercase());
            v
        };
        let (theirs, unknown) = (of(CameFrom::Player), of(CameFrom::Unknown));
        let mut out = Vec::new();
        if !theirs.is_empty() { out.push(format!("Kept {}, which you combined with the mod", crate::ini::oxford(&theirs, 6))); }
        let it = if unknown.len() == 1 { "it" } else { "them" };
        if !unknown.is_empty() { out.push(format!("Kept {} from the old copy. gachamod doesn't know if you added {it} or the mod brought {it}", crate::ini::oxford(&unknown, 6))); }
        out
    }
}

// ── an update cut short ──

/// An update that isn't done, saved in the settings (`<game>.halfDone`) before it changes anything in the Mods folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct HalfDone {
    pub id: String,
    /// The folder of the new copy while it is beside the old one, and the one both have in the end. From Mods.
    pub next: String,
    pub place: String,
    /// How the mod was, for the new copy.
    pub was: ModStates,
    /// The last row in the trash before this update: the copy it replaces gets a later one.
    pub trash: i64,
    /// `turn_off_extras`, and `Built::stays`.
    pub renamed: Vec<(String, String)>,
    pub stays: Vec<String>,
}

const BESIDE: &str = "gachamod update ";
/// The new copies that are being put together now. A scan passes over them: one has the id of the mod it is for.
static UNDERWAY: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn underway(p: &Path) -> bool {
    crate::library::display_folder(&name_of(p)).starts_with(BESIDE) && UNDERWAY.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|u| u == p)
}

fn key(game: &str) -> String { format!("{game}.halfDone") }
fn all_half(d: &crate::db::Db, game: &str) -> Vec<HalfDone> { d.setting_json(&key(game)).ok().flatten().unwrap_or_default() }

/// This mod's update isn't done, so it still needs the copy it replaced.
pub(crate) fn half_done(d: &crate::db::Db, game: &str, id: &str) -> bool { all_half(d, game).iter().any(|h| h.id == id) }

/// Save how far the update of a mod is, or with None that it is done.
fn save(d: &crate::db::Db, game: &str, id: &str, now: Option<&HalfDone>) -> Result<()> {
    let mut all = all_half(d, game);
    let had = all.len();
    all.retain(|h| h.id != id);
    if had == 0 && now.is_none() { return Ok(()); }
    all.extend(now.cloned());
    if all.is_empty() { d.clear_setting(&key(game)) } else { d.set_setting_json(&key(game), &all) }
}

/// The update of `old` starts: where its new copy goes until the old one has left.
pub(super) fn begin(db: &crate::db::Shared, game: &str, mods_dir: &Path, old: &ModEntry) -> Result<(HalfDone, PathBuf)> {
    let parent = Path::new(&old.path).parent().map(Path::to_path_buf).unwrap_or_else(|| mods_dir.to_path_buf());
    // off, so the game doesn't load it
    let next = unique_child(&parent, &format!("{DISABLED_PREFIX}{BESIDE}{}", &crate::library::new_id()[..8]));
    let d = lock(db)?;
    let mut was = ModStates { mods: crate::library::states_of(&d, game, std::slice::from_ref(old)), live_all: None };
    // one that doesn't switch in game may do by then, which is no reason to take it out again
    for m in &mut was.mods { m.live = m.live.filter(|l| l.1 > 0); }
    let half = HalfDone { id: old.id.clone(), next: child(parent_of(&old.rel_path), &name_of(&next)), place: old.rel_path.clone(), was, trash: crate::library::last_trash_id(&d)?, ..Default::default() };
    save(&d, game, &old.id, Some(&half))?;
    UNDERWAY.lock().unwrap_or_else(|e| e.into_inner()).push(next.clone());
    Ok((half, next))
}

pub(super) fn note(db: &crate::db::Shared, game: &str, half: &HalfDone) -> Result<()> { save(&*lock(db)?, game, &half.id, Some(half)) }

pub(super) fn done(db: &crate::db::Shared, game: &str, half: &HalfDone) {
    if let Err(e) = lock(db).and_then(|d| save(&d, game, &half.id, None)) { crate::logs::warn(format!("{game}: couldn't note that an update is done: {e}")); }
    UNDERWAY.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| !p.ends_with(&half.next));
}

/// Finish the updates that were cut short, or take them back. Before the first scan of a run, and before the trash is
/// emptied. While a mod is being placed nobody can say which are: they stay out of the library until the next time.
pub fn finish_half_done(db: &crate::db::Shared, game: &str) {
    let _one = match PLACING.try_lock() {
        Ok(g) => g,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => {
            let Ok(d) = lock(db) else { return };
            let Ok(mods_dir) = crate::games::mods_dir(&d, game) else { return };
            let mut hidden = UNDERWAY.lock().unwrap_or_else(|e| e.into_inner());
            for h in all_half(&d, game) { let p = mods_dir.join(h.next); if !hidden.contains(&p) { hidden.push(p); } }
            return;
        }
    };
    take_up(db, game);
}

/// `finish_half_done` for who holds `PLACING`.
pub(super) fn take_up(db: &crate::db::Shared, game: &str) {
    let all = match lock(db) { Ok(d) => all_half(&d, game), Err(_) => return };
    for half in all {
        match take_up_one(db, game, &half) {
            Ok(what) => { crate::logs::info(format!("{game}: {what} an update that was cut short ({})", half.place)); done(db, game, &half); }
            Err(e) => crate::logs::warn(format!("{game}: couldn't finish the update of {} yet: {e}", half.place)),
        }
    }
}

fn take_up_one(db: &crate::db::Shared, game: &str, half: &HalfDone) -> Result<&'static str> {
    let (mods_dir, copy) = { let d = lock(db)?; (crate::games::mods_dir(&d, game)?, crate::library::replaced_copy(&d, game, &half.id, half.trash)) };
    let path = |rel: &str| crate::archive::safe_relative(rel).map(|r| mods_dir.join(r)).ok_or_else(|| Error::Invalid(format!("\"{rel}\" isn't a folder in Mods")));
    let (next, place) = (path(&half.next)?, path(&half.place)?);
    if !crate::library::display_folder(&name_of(&next)).starts_with(BESIDE) { return Err(Error::Invalid(format!("\"{}\" isn't a folder of gachamod's", half.next))); }
    let is_it = |p: &Path| crate::library::read_sidecar(p).is_some_and(|s| s.id == half.id);
    let held = |p: &Path| { let f = p.join(crate::model::SIDECAR_FILE); f.is_file() && fs::read(f).is_err() };
    if held(&next) || held(&place) { return Err(Error::Conflict("its details can't be read right now".into())); }
    let _hold = crate::watch::hold(game);
    crate::watch::expect(game, &[&next, &place]);
    // the old copy only leaves, for the trash, once the new one is whole. The download can be had again
    let stayed = is_it(&place) || (copy.is_none() && place.is_dir());
    if next.is_dir() && (stayed || (copy.is_none() && !is_it(&next))) {
        crate::library::remove_tree(&next)?;
        return Ok("took back");
    }
    // in its place already, when the old copy is in the trash. Else nothing had happened yet
    let src = &if next.is_dir() { next.clone() } else { place.clone() };
    if *src == place && (copy.is_none() || !is_it(&place)) { return Ok("forgot"); }
    // something else is there by now: it stays, and the mod goes beside it
    let place = if *src == next && fs::symlink_metadata(&place).is_ok() { unique_child(place.parent().unwrap_or(&mods_dir), &name_of(&place)) } else { place };
    let mut sidecar = Sidecar { id: half.id.clone(), ..crate::library::read_sidecar(src).unwrap_or_default() };
    let mut notes = Vec::new();
    let own = copy.map(|(e, kept)| Own::of(&kept, &e).map(|own| Own { stays: half.stays.clone(), ..own })).transpose()?;
    if let Some(own) = &own {
        own.details(&mut sidecar);
        own.options(&*lock(db)?, game, &half.id, src)?;
    }
    let entry = settle_in(db, game, &mods_dir, src, &place, true, &mut sidecar, Picture::default(), own.as_ref(), &half.renamed, &mut notes)?;
    all_placed(db, game, &mut [entry], Some(&half.was), &mut notes)?;
    for n in notes { crate::logs::info(n); }
    Ok("finished")
}
