//! Mods whose files belong somewhere else than Mods: sounds and other files of the game, its settings, Endfield Framework's mods,
//! ReShade presets (`Goes`). They live in the Mods folder like any mod, where the game's loader reads nothing of them (`hidden`), so
//! turning them on and off, profiles, updates, the trash and sharing work the same way. `sync` brings the place they are for in
//! step with the ones that are on. Owner: LIBRARY area.
//!
//! What gachamod puts there is on a list (out.rs), each file known by its size and time. A file of the game's own lies beside the
//! mod's while that is there and comes back after. A file somebody else put there stays, and the mod's stays out. While the game
//! runs nothing in its folder changes. Nothing that Windows or a game runs ever goes along (`out::runs`).
use crate::db::{Db, Shared};
use crate::error::{Error, Result};
use crate::model::{Goes, ModEntry};
use out::{Item, List, Made};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub mod out;
pub(crate) mod settings;
pub(crate) mod sounds;
#[cfg(test)]
mod tests;

/// The folders in such a mod's own folder.
pub(crate) const GAME: &str = "game";
pub(crate) const SOUNDS: &str = "sounds";
pub(crate) const SETTINGS: &str = "settings";
pub(crate) const EFF: &str = "eff";
pub(crate) const PRESETS: &str = "presets";
pub(crate) const EFFECTS: &str = "effects";
/// Where Endfield Framework looks for mods, in the game's folder, and its page.
pub(crate) const EFF_MODS: &str = "plugin/mods";
pub(crate) const EFF_PAGE: &str = "https://gamebanana.com/tools/24565";

/// Endfield Framework's file for what the player switched in a mod.
const STATE: &str = "state.ini";

/// The loader reads every ini in Mods, so one that isn't for it has this at the end of its name there.
const HIDDEN: &str = ".gachamod";
pub(crate) fn hidden(name: &str) -> String { if name.to_ascii_lowercase().ends_with(".ini") { format!("{name}{HIDDEN}") } else { name.into() } }
fn shown(name: &str) -> &str { name.strip_suffix(HIDDEN).unwrap_or(name) }

fn name_of(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
fn rel_of(root: &Path, p: &Path) -> String { p.strip_prefix(root).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")).unwrap_or_default() }
fn at(root: &Path, rel: &str) -> PathBuf { rel.split('/').fold(root.to_path_buf(), |d, p| d.join(p)) }
fn files_in(dir: &Path) -> Vec<PathBuf> { walkdir::WalkDir::new(dir).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect() }
fn dirs_in(dir: &Path) -> Vec<PathBuf> { let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(); v.sort(); v }

/// Mods of this game can go to such a place. The Unreal games load their mods another way (paks.rs), and only their settings are changed here.
fn has_places(g: &crate::games::GameDef) -> bool { !g.paks() || settings::folder(g.id).is_some() }
/// The folder a game's files are in: Persona 5 X keeps its exe two folders further in.
pub(crate) fn root_of(game_dir: &Path) -> PathBuf {
    if game_dir.ends_with("client/pc") { if let Some(p) = game_dir.ancestors().nth(2) { return p.to_path_buf(); } }
    game_dir.to_path_buf()
}
/// The game's folder, when gachamod knows it and the drive is there.
pub(crate) fn root(db: &Db, game: &str) -> Option<PathBuf> { crate::games::game_dir(db, game).ok().map(|d| root_of(&d)) }
/// Endfield Framework is in the game's folder.
pub(crate) fn has_eff(root: &Path) -> bool { at(root, "plugin/eff.dll").is_file() }

// ── what has to be there ──

enum From { File(PathBuf), Sounds { own: PathBuf, sounds: HashMap<(Option<u64>, u64), PathBuf> } }
/// A file for a place. `of`: the mod and the path in it, for one that a loader writes the player's choices into.
struct Want { to: PathBuf, from: From, key: String, of: Option<(String, String)>, name: String }

struct Job { game: String, data: PathBuf, root: Option<PathBuf>, on: Vec<ModEntry>, homes: HashMap<String, PathBuf>, running: bool }

fn job(db: &Shared, game: &str, with_mods: bool) -> Result<Option<Job>> {
    let d = db.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()))?;
    let data = crate::pack::data_dir_of(&d);
    let mut mods: Vec<ModEntry> = crate::library::list(&d, game)?.into_iter().filter(|m| m.goes.is_some() || (m.code && crate::paks::code::settings::lends(Path::new(&m.path)).is_some())).collect();
    if mods.is_empty() && !list_of(&data, game).is_file() { return Ok(None); }
    // of two that change the same thing the one that came last wins
    mods.sort_by_key(|m| m.installed_at);
    // a game whose loader is gone has no mods on
    let with_mods = with_mods && crate::games::mods_dir(&d, game).is_ok();
    let homes = mods.iter().map(|m| (m.id.clone(), PathBuf::from(&m.path))).collect();
    Ok(Some(Job { game: game.into(), root: root(&d, game), data, on: mods.into_iter().filter(|m| with_mods && m.loaded()).collect(), homes, running: crate::launch::running(game) }))
}
fn list_of(data: &Path, game: &str) -> PathBuf { data.join(out::FOLDER).join(format!("{game}.json")) }

fn short_hash(s: &str) -> String { use sha2::{Digest, Sha256}; hex::encode(&Sha256::digest(s)[..8]) }
fn key_of(p: &Path) -> Option<String> { let (l, t) = out::stamp(&std::fs::metadata(p).ok()?); Some(format!("{l}-{t}")) }
/// A program whatever its name says: they all begin with these two letters.
fn is_program(p: &Path) -> bool { use std::io::Read; let mut b = [0u8; 2]; std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == b"MZ" }

/// Every file in the folder `from` of a mod, to the same place under `to`. `keeps`: a loader writes into them.
fn plain(v: &mut Vec<Want>, m: &ModEntry, from: &str, to: &Path, keeps: bool) {
    let top = Path::new(&m.path).join(from);
    for f in files_in(&top) {
        let rel = rel_of(&top, &f);
        let (Some(key), name) = (key_of(&f), shown(&name_of(&f)).to_string()) else { continue };
        if out::runs(&name) || is_program(&f) { continue; }
        let to = at(to, &rel).with_file_name(&name);
        // a later mod's file takes the place of an earlier one's
        v.retain(|w| w.to != to);
        v.push(Want { to, key, of: keeps.then(|| (m.id.clone(), format!("{from}/{rel}"))), name: m.name.clone(), from: From::File(f) });
    }
}

impl Job {
    fn wants(&self, list: &List) -> (Vec<Want>, Vec<Made>, Vec<String>) {
        let (mut v, mut made, mut notes): (Vec<Want>, Vec<Made>, Vec<String>) = Default::default();
        let mut packages: HashMap<String, HashMap<(Option<u64>, u64), PathBuf>> = HashMap::new();
        let foreign = self.effects_of_others();
        for m in &self.on {
            let dir = Path::new(&m.path);
            match (m.goes, &self.root) {
                (Some(Goes::Files), Some(root)) => plain(&mut v, m, GAME, root, false),
                (Some(Goes::Sounds), Some(_)) => for (pck, s) in sounds::of_mod(&dir.join(SOUNDS)) { packages.entry(pck).or_default().extend(s); },
                (Some(Goes::Eff), Some(root)) if has_eff(root) => {
                    let mods = at(root, EFF_MODS);
                    plain(&mut v, m, EFF, &mods, true);
                    made.extend(dirs_in(&dir.join(EFF)).iter().map(|d| Made { path: mods.join(name_of(d)), of: Some((m.id.clone(), format!("{EFF}/{}", name_of(d)))) }));
                }
                (Some(Goes::Reshade), _) if crate::reshade::way(&self.game).is_some() => {
                    let home = crate::reshade::home(&self.data, &self.game).join("presets");
                    for f in files_in(&dir.join(PRESETS)) {
                        let Some(key) = key_of(&f) else { continue };
                        // the player's own preset of that name, and another mod's, stay beside it
                        let stem = Path::new(shown(&name_of(&f))).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                        let taken = |p: &PathBuf| v.iter().any(|w| w.to == *p) || (p.exists() && !list.files.iter().any(|i| i.path == *p));
                        let Some(to) = (1..100).map(|n| home.join(if n == 1 { format!("{stem}.ini") } else { format!("{stem} {n}.ini") })).find(|p| !taken(p)) else { continue };
                        v.push(Want { to, key, of: Some((m.id.clone(), format!("{PRESETS}/{}", name_of(&f)))), name: m.name.clone(), from: From::File(f) });
                    }
                    let own = crate::reshade::effects(&self.data).join(format!("mod-{}", &m.id[..m.id.len().min(12)]));
                    plain(&mut v, m, EFFECTS, &own, false);
                    // an effect ReShade has already would run twice
                    let twice = |w: &Want| w.to.starts_with(&own) && foreign.contains(&name_of(&w.to).to_lowercase());
                    v.retain(|w| !twice(w));
                }
                _ => {}
            }
        }
        if let (false, Some(root)) = (packages.is_empty(), &self.root) {
            if let Some(assets) = sounds::assets(root) {
                let persistent = assets.with_file_name("Persistent");
                for (rel, s) in packages {
                    let own = at(&assets, &rel);
                    let Some(k) = key_of(&own) else { notes.push(format!("The game doesn't have {} anymore, so the sounds for it stay out", name_of(&own))); continue };
                    let mut keys: Vec<String> = s.iter().filter_map(|((b, id), f)| Some(format!("{}/{id}:{}", b.unwrap_or(0), key_of(f)?))).collect();
                    keys.sort();
                    v.push(Want { to: at(&persistent, &rel), key: format!("{k};{}", short_hash(&keys.join(";"))), of: None, name: name_of(&own), from: From::Sounds { own, sounds: s } });
                }
            }
        }
        (v, made, notes)
    }
    /// The names of the effects that didn't come with a mod.
    fn effects_of_others(&self) -> HashSet<String> {
        if !self.on.iter().any(|m| m.goes == Some(Goes::Reshade)) { return HashSet::new(); }
        dirs_in(&crate::reshade::effects(&self.data)).iter().filter(|d| !name_of(d).starts_with("mod-")).flat_map(|d| files_in(d))
            .map(|f| name_of(&f).to_lowercase()).filter(|n| n.ends_with(".fx") || n.ends_with(".fxh")).collect()
    }
    /// The game's settings files that mods change, with each mod's text for it.
    fn settings(&self) -> Vec<(PathBuf, Vec<String>)> {
        let (Some(root), Some(folder)) = (&self.root, settings::folder(&self.game)) else { return Vec::new() };
        let mut by: Vec<(PathBuf, Vec<String>)> = Vec::new();
        for (name, text) in self.on.iter().filter_map(|m| crate::paks::code::settings::lends(Path::new(&m.path))) { by.push((at(root, folder).join(name), vec![text.into()])); }
        for m in self.on.iter().filter(|m| m.goes == Some(Goes::Settings)) {
            for f in files_in(&Path::new(&m.path).join(SETTINGS)) {
                let name = shown(&name_of(&f)).to_string();
                let Some(text) = std::fs::read(&f).ok().map(|b| out::text_of(&b).0).filter(|_| settings::FILES.contains(&name.to_lowercase().as_str())) else { continue };
                let to = at(root, folder).join(name);
                match by.iter_mut().find(|(p, _)| p.to_string_lossy().eq_ignore_ascii_case(&to.to_string_lossy())) { Some((_, v)) => v.push(text), None => by.push((to, vec![text])) }
            }
        }
        by
    }
}

// ── bringing it in step ──

/// What a sync did. `waits`: the game runs, so its folder changes once it is closed.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Synced { pub changed: bool, pub waits: bool, pub notes: Vec<String> }

static ONE: Mutex<()> = Mutex::new(());

/// Make the places mods go to hold what is on, or with `with_mods` false nothing of it.
pub fn sync(db: &Shared, game: &str, with_mods: bool) -> Result<Synced> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(job) = job(db, game, with_mods)? else { return Ok(Synced::default()) };
    apply(&job)
}

fn save(job: &Job, list: &List) -> Result<()> {
    out::step();
    let at = list_of(&job.data, &job.game);
    if list.files.is_empty() && list.made.is_empty() && list.settings.is_empty() { let _ = std::fs::remove_file(at); return Ok(()); }
    if let Some(d) = at.parent() { std::fs::create_dir_all(d)?; }
    crate::xxmi::write_atomic(&at, &serde_json::to_vec_pretty(list)?)
}

fn apply(job: &Job) -> Result<Synced> {
    let mut done = Synced::default();
    let mut list: List = crate::xxmi::read_own(&list_of(&job.data, &job.game))?;
    let root = job.root.clone().unwrap_or_else(|| list.root.clone());
    // the game was moved, or is another copy now: what lies in the old folder goes
    if list.root != root {
        if out::take_out(&job.data, &mut list) > 0 { save(job, &list)?; done.waits = true; return Ok(done); }
        list.root = root.clone();
    }
    let graphics = crate::reshade::effects(&job.data).parent().map(Path::to_path_buf).unwrap_or_default();
    // Endfield Framework reads its folder again on its own key. The rest of a running game's folder is left alone
    let still = |p: &Path| job.running && !p.starts_with(&graphics) && !p.starts_with(at(&root, EFF_MODS));

    if job.on.iter().any(|m| m.goes == Some(Goes::Reshade)) && crate::reshade::way(&job.game).is_some() { crate::reshade::make_home(&job.data, &job.game)?; }
    bring_home(job, &mut list);
    let (wants, homes, notes) = job.wants(&list);
    done.notes = notes;
    let is_preset = |p: &Path| p.parent().is_some_and(|d| d.ends_with("presets") && d.starts_with(&graphics));
    let mut without = false;
    let were: HashSet<PathBuf> = list.files.iter().map(|i| i.path.clone()).collect();
    let fits = |i: &Item| wants.iter().any(|w| w.to == i.path && w.key == i.key) && out::unchanged(i);
    let mut held = false;
    let before = list.files.len();
    list.files.retain(|i| {
        if fits(i) { return true; }
        if still(&i.path) { done.waits = true; return true; }
        let gone = out::drop_item(&job.data, &root, i);
        held |= !gone;
        without |= gone && is_preset(&i.path);
        !gone
    });
    done.changed = list.files.len() != before;
    let keeps: HashSet<PathBuf> = homes.iter().map(|m| m.path.clone()).collect();
    save(job, &list)?;

    // the new files are whole beside their places first, and on the list before the first one goes in
    let mut ready: Vec<(Item, PathBuf)> = Vec::new();
    let mut need = 0;
    let todo: Vec<&Want> = wants.iter().filter(|w| !list.files.iter().any(|i| i.path == w.to)).filter(|w| { let s = still(&w.to); done.waits |= s; !s }).collect();
    for w in &todo { need += std::fs::metadata(match &w.from { From::File(f) => f, From::Sounds { own, .. } => own }).map_or(0, |m| m.len()); }
    if need > 0 { crate::platform::ensure_room(&root, need)?; }
    let mut in_the_way: BTreeSet<String> = BTreeSet::new();
    let eff = at(&root, EFF_MODS);
    // the list names every file and folder before it is made: a stop in between leaves nothing behind
    for w in todo.iter().filter(|w| out::may_touch(&job.data, &root, &w.to)) {
        list_dirs(&w.to, &mut list);
        list.files.push(Item { path: w.to.clone(), ..Default::default() });
    }
    if !todo.is_empty() { save(job, &list)?; }
    for w in todo {
        if !out::may_touch(&job.data, &root, &w.to) { continue; }
        // somebody else's mod of that name: nothing goes into its folder
        if let Some(own) = w.to.strip_prefix(&eff).ok().and_then(|r| r.components().next()) {
            if eff.join(own).exists() && !homes.iter().any(|h| h.path == eff.join(own) && list.made.contains(h)) && !ready.iter().any(|(i, _)| i.path.starts_with(eff.join(own))) {
                in_the_way.insert(own.as_os_str().to_string_lossy().into_owned());
                continue;
            }
        }
        // only a file of the game's own makes room
        let theirs = w.to.exists();
        let of_the_game = matches!(w.from, From::File(_)) && w.of.is_none();
        if theirs && !of_the_game { in_the_way.insert(name_of(&w.to)); continue; }
        let made = w.to.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(Error::from);
        let tmp = out::tmp_of(&w.to);
        out::step();
        let wrote = made.and_then(|()| match &w.from {
            From::File(f) => std::fs::copy(f, &tmp).map(|_| 1).map_err(Error::from),
            From::Sounds { own, sounds } => sounds::Pck::read(own).ok_or_else(|| Error::Invalid(format!("gachamod can't read the game's {}", name_of(own)))).and_then(|p| sounds::build(&p, sounds, &tmp)),
        });
        match wrote {
            Ok(0) => { let _ = std::fs::remove_file(&tmp); done.notes.push(format!("None of the sounds for {} are in the game anymore", w.name)); continue; }
            Ok(_) => {}
            Err(e) => { let _ = std::fs::remove_file(&tmp); for (_, t) in ready { let _ = std::fs::remove_file(t); } return Err(e); }
        }
        out::step();
        let (len, time) = out::stamp(&std::fs::metadata(&tmp)?);
        ready.push((Item { path: w.to.clone(), len, time, key: w.key.clone(), original: theirs || out::original_of(&w.to).is_file(), of: w.of.clone() }, tmp));
    }
    list.files.retain(|i| i.time != 0);
    list.files.extend(ready.iter().map(|(i, _)| i.clone()));
    for m in homes { if list.files.iter().any(|i| i.path.starts_with(&m.path)) && !list.made.contains(&m) { list.made.retain(|x| x.path != m.path); list.made.push(m); } }
    save(job, &list)?;
    for (i, tmp) in &ready {
        let own = out::original_of(&i.path);
        let went = (|| {
            // an older file of the game's that lies there already is the real one: what is in its place came from gachamod
            if i.path.exists() { if own.exists() { std::fs::remove_file(&i.path)?; } else { std::fs::rename(&i.path, &own)?; } }
            out::step();
            std::fs::rename(tmp, &i.path)
        })();
        match went {
            Ok(()) => { done.changed = true; if i.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pck")) { lock_file(&i.path); } }
            Err(e) => {
                let _ = std::fs::remove_file(tmp);
                if !i.path.exists() && own.is_file() { let _ = std::fs::rename(&own, &i.path); }
                list.files.retain(|x| x.path != i.path);
                held = true;
                crate::logs::warn(format!("{}: {} didn't go into its place: {e}", job.game, name_of(&i.path)));
            }
        }
    }
    let went_on = list.made.len();
    out::drop_folders(&job.data, &mut list, |m| !keeps.contains(&m.path));
    done.changed |= went_on != list.made.len();
    settle_settings(job, &root, &mut list, &mut done, &still);
    save(job, &list)?;
    // a preset that came shows, and one that went no longer does
    let new = ready.iter().map(|(i, _)| &i.path).find(|p| is_preset(p) && p.is_file() && !were.contains(*p)).map(|p| p.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    if new.is_some() || without { crate::reshade::settle_preset(&job.data, &job.game, new.as_deref()); }
    if !in_the_way.is_empty() {
        let names: Vec<String> = in_the_way.into_iter().collect();
        done.notes.push(format!("gachamod didn't put {} in the game's folder, so nothing there changes and the mod stays out", crate::ini::oxford(&names, 3)));
    }
    if held { done.waits = true; }
    Ok(done)
}

/// The game's own packages in there are read-only too.
fn lock_file(p: &Path) { if let Ok(m) = std::fs::metadata(p) { let mut own = m.permissions(); own.set_readonly(true); let _ = std::fs::set_permissions(p, own); } }

/// Note the folders gachamod will have to make for this file.
fn list_dirs(file: &Path, list: &mut List) {
    for d in file.ancestors().skip(1).take_while(|a| !a.exists()) {
        if !list.made.iter().any(|m| m.path == d) { list.made.push(Made { path: d.to_path_buf(), of: None }); }
    }
}

/// What the player did in the game to a mod's own files (a switch in Endfield Framework, a slider in ReShade) goes into the library's copy.
fn bring_home(job: &Job, list: &mut List) {
    let home = |of: &(String, String)| job.homes.get(&of.0).map(|d| at(d, &of.1));
    for i in list.files.iter_mut().filter(|i| i.path.is_file() && !out::unchanged(i)) {
        let Some(to) = i.of.as_ref().and_then(&home).filter(|t| t.is_file()) else { continue };
        if name_of(&i.path) == STATE { continue; }
        // the library's copy changed as well (an update of the mod): that one counts
        if key_of(&to).as_deref() != Some(i.key.as_str()) { continue; }
        if std::fs::copy(&i.path, &to).is_err() { continue; }
        if let (Some(k), Ok(m)) = (key_of(&to), std::fs::metadata(&i.path)) { i.key = k; (i.len, i.time) = out::stamp(&m); }
    }
    // the player's choices stay theirs, also when an update of the mod brought its author's
    for i in list.files.iter_mut().filter(|i| name_of(&i.path) == STATE && i.path.is_file()) {
        let Some(to) = i.of.as_ref().and_then(&home).filter(|t| t.parent().is_some_and(|d| d.is_dir())) else { continue };
        if std::fs::read(&to).ok() != std::fs::read(&i.path).ok() && std::fs::copy(&i.path, &to).is_err() { continue; }
        if let (Some(k), Ok(m)) = (key_of(&to), std::fs::metadata(&i.path)) { i.key = k; (i.len, i.time) = out::stamp(&m); }
    }
    // files the loader made in there
    let mut new = Vec::new();
    for m in &list.made {
        let Some((of, to)) = m.of.as_ref().and_then(|of| Some((of, home(of)?))) else { continue };
        for f in files_in(&m.path) {
            let (rel, name) = (rel_of(&m.path, &f), name_of(&f));
            if list.files.iter().any(|i| i.path == f) || out::runs(&name) || is_program(&f) || !out::may_touch(&job.data, &list.root, &f) { continue; }
            let to = at(&to, &rel).with_file_name(hidden(&name));
            if to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::copy(&f, &to)).is_err() { continue; }
            if let (Some(key), Ok(x)) = (key_of(&to), std::fs::metadata(&f)) { let (len, time) = out::stamp(&x); new.push(Item { path: f, len, time, key, original: false, of: Some((of.0.clone(), format!("{}/{}", of.1, hidden(&rel)))) }); }
        }
    }
    list.files.extend(new);
}

fn settle_settings(job: &Job, root: &Path, list: &mut List, done: &mut Synced, still: &dyn Fn(&Path) -> bool) {
    let want = job.settings();
    let mut files: Vec<PathBuf> = list.settings.iter().map(|s| s.path.clone()).collect();
    files.extend(want.iter().map(|w| w.0.clone()).filter(|p| !list.settings.iter().any(|s| s.path == *p)));
    for path in files {
        if still(&path) {
            // on and off again changes nothing in the end
            done.waits |= settled(&path, list, &want).is_some();
            continue;
        }
        if !out::may_touch(&job.data, root, &path) { continue; }
        let _ = std::fs::remove_file(out::tmp_of(&path));
        let Some((b, now)) = settled(&path, list, &want) else { continue };
        let kept = now.lines.is_empty() && now.sections.is_empty();
        // here too the list comes first, with the lines that are in there and the ones to come
        let had = list.settings.iter().find(|s| s.path == path).cloned();
        let mut both = had.clone().unwrap_or_default();
        both.lines.extend(now.lines.iter().cloned());
        both.sections.extend(now.sections.iter().cloned());
        list.settings.retain(|s| s.path != path);
        list.settings.push(out::Settings { path: path.clone(), made: now.made, ..both });
        let ok = save(job, list).is_ok() && if kept && now.made && out::text_of(&b).0.trim().is_empty() { !path.exists() || std::fs::remove_file(&path).is_ok() }
            else { path.parent().is_none_or(|d| std::fs::create_dir_all(d).is_ok()) && out::write_settings(&path, &b) };
        list.settings.retain(|s| s.path != path);
        if !ok { done.waits = true; list.settings.extend(had); continue; }
        if !kept { list.settings.push(now); }
        done.changed = true;
    }
}
/// What the settings file has to say now and what of it is gachamod's. None when it says so already.
fn settled(path: &Path, list: &List, want: &[(PathBuf, Vec<String>)]) -> Option<(Vec<u8>, out::Settings)> {
    let had = list.settings.iter().find(|s| s.path == path);
    let b = std::fs::read(path).ok();
    let (text, wide) = b.as_deref().map(out::text_of).unwrap_or_default();
    let own = had.map_or(text.clone(), |s| out::without(&text, s));
    let mods = want.iter().find(|w| w.0 == path).map(|w| w.1.as_slice()).unwrap_or_default();
    let (new, mut s) = settings::with(&own, mods);
    s.path = path.to_path_buf();
    s.made = had.map_or(b.is_none(), |h| h.made);
    let same = new == text && had.map_or(s.lines.is_empty(), |h| h.lines == s.lines && h.sections == s.sections);
    (!same).then(|| (out::bytes_of(&new, wide), s))
}

// ── when ──

/// Games started without mods, until they close.
static PLAIN: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
fn plain_start(game: &str) -> bool {
    let mut l = PLAIN.lock().unwrap_or_else(|e| e.into_inner());
    // the game takes a while to come up
    l.retain(|(g, at)| at.elapsed() < Duration::from_secs(180) || crate::launch::running(g));
    l.iter().any(|(g, _)| g == game)
}
static WORKER: Mutex<Option<Sender<String>>> = Mutex::new(None);

/// The library changed, or the game closed: bring its places in step soon, on a thread of its own.
pub fn later(game: &str) {
    if let Some(tx) = WORKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { let _ = tx.send(game.to_string()); }
}

/// Start that thread, beginning with how things are now. `say` gets what the player should know, once for as long as it stays the same.
pub fn start(db: Shared, say: impl Fn(&str, String) + Send + 'static) {
    let (tx, rx) = channel::<String>();
    {
        let mut w = WORKER.lock().unwrap_or_else(|e| e.into_inner());
        if w.is_some() { return; }
        *w = Some(tx);
    }
    let _ = std::thread::Builder::new().name("placed".into()).spawn(move || {
        let mut told: HashMap<String, String> = HashMap::new();
        let mut games: BTreeSet<String> = crate::games::GAMES.iter().filter(|g| has_places(g)).map(|g| g.id.to_string()).collect();
        loop {
            loop {
                match if games.is_empty() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(Duration::from_millis(600)) } {
                    Ok(g) => { games.insert(g); }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            for g in std::mem::take(&mut games) {
                if !crate::games::def(&g).is_some_and(has_places) || plain_start(&g) { continue; }
                let line = match sync(&db, &g, true) {
                    Ok(s) => s.notes.join(". "),
                    Err(e) => { crate::logs::warn(format!("{g}: couldn't bring files into their place: {e}")); e.to_string() }
                };
                if line.is_empty() { told.remove(&g); } else if told.insert(g.clone(), line.clone()).as_deref() != Some(&line) { say(&g, line); }
            }
        }
    });
}

/// Right before a start. What goes wrong here never keeps the game from starting.
pub fn before_start(db: &Shared, game: &str, with_mods: bool) {
    if !crate::games::def(game).is_some_and(has_places) { return; }
    {
        let mut l = PLAIN.lock().unwrap_or_else(|e| e.into_inner());
        l.retain(|(g, _)| g != game);
        if !with_mods { l.push((game.into(), Instant::now())); }
    }
    if let Err(e) = sync(db, game, with_mods) { crate::logs::warn(format!("{game}: before its start: {e}")); }
}

/// Take everything out of a game's folder and forget it (its loader is uninstalled, a reset). How many files something holds.
pub fn leave_game(db: &Shared, game: &str) -> Result<u32> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(job) = job(db, game, false)? else { return Ok(0) };
    apply(&job)?;
    let left: List = crate::xxmi::read_own(&list_of(&job.data, game))?;
    Ok((left.files.len() + left.settings.len()) as u32)
}
pub fn leave_games(db: &Shared) -> Result<u32> { crate::games::all().iter().filter(|g| has_places(g)).map(|g| leave_game(db, g.id)).sum() }

/// For the message after mods went on or off while the game runs.
pub(crate) fn left_for_the_start(game: &str, changed: &[ModEntry]) -> Option<String> {
    let waits = |m: &ModEntry| matches!(m.goes, Some(Goes::Files | Goes::Sounds | Goes::Settings));
    (changed.iter().any(waits) && crate::launch::running(game)).then(|| "The change shows at the game's next start".into())
}

/// Two mods change the same thing outside Mods, so only one of them can show.
pub(crate) fn clash(a: &ModEntry, b: &ModEntry) -> bool {
    if a.goes != b.goes { return false; }
    let spots = |m: &ModEntry| -> HashSet<String> {
        let dir = Path::new(&m.path);
        match m.goes {
            Some(Goes::Files) => files_in(&dir.join(GAME)).iter().map(|f| rel_of(dir, f).to_lowercase()).collect(),
            Some(Goes::Sounds) => files_in(&dir.join(SOUNDS)).iter().map(|f| rel_of(dir, f).to_lowercase()).collect(),
            // two whole sets of settings
            Some(Goes::Settings) => files_in(&dir.join(SETTINGS)).iter().map(|f| rel_of(dir, f).to_lowercase()).collect(),
            _ => HashSet::new(),
        }
    };
    !spots(a).is_disjoint(&spots(b))
}

// ── put there by hand ──

/// A mod in one of these places that gachamod didn't put there.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ByHand { pub name: String, pub path: String, pub goes: Goes }

/// Mods for Endfield Framework in its folder, and sound packages where only mods put any.
pub fn by_hand(db: &Db, game: &str) -> Vec<ByHand> {
    let Some(root) = root(db, game) else { return Vec::new() };
    let list = out::read(&list_of(&crate::pack::data_dir_of(db), game)).unwrap_or_default();
    let one = |p: &Path, goes| ByHand { name: name_of(p), path: p.to_string_lossy().into_owned(), goes };
    match game {
        "ef" => {
            let mut found: Vec<PathBuf> = walkdir::WalkDir::new(at(&root, EFF_MODS)).min_depth(1).max_depth(4).sort_by_file_name().into_iter().flatten()
                .filter(|e| e.file_type().is_file() && e.file_name().eq_ignore_ascii_case("mod.ini")).filter_map(|e| Some(e.path().parent()?.to_path_buf())).collect();
            found.retain(|d| !list.made.iter().any(|m| m.of.is_some() && d.starts_with(&m.path)));
            found.iter().map(|d| one(d, Goes::Eff)).collect()
        }
        "zzz" | "hsr" => {
            let Some(assets) = sounds::assets(&root) else { return Vec::new() };
            let persistent = assets.with_file_name("Persistent");
            // the packages the game loaded itself are on a list of its own
            let theirs = std::fs::read_to_string(persistent.join("audio_version_persist")).unwrap_or_default().to_lowercase();
            let mut v: Vec<PathBuf> = sounds::packages(&root).into_values().filter(|(own, _)| std::fs::metadata(own).is_ok_and(|m| m.len() > 4096)).map(|(_, rel)| (at(&persistent, &rel), rel))
                .filter(|(p, rel)| p.is_file() && !theirs.contains(&rel.to_lowercase()) && !list.files.iter().any(|i| i.path == *p)).map(|(p, _)| p).collect();
            v.sort();
            v.iter().map(|p| one(p, Goes::Sounds)).collect()
        }
        _ => Vec::new(),
    }
}

/// Bring one of those into the library, on, and call the files there gachamod's from now on. The copy in the library comes first.
pub fn take_in(db: &Shared, data_dir: &Path, game: &str, path: &str) -> Result<ModEntry> {
    let found = { let d = db.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()))?; by_hand(&d, game).into_iter().find(|b| b.path == path) }
        .ok_or_else(|| Error::Invalid("That isn't there anymore".into()))?;
    if crate::launch::running(game) { return Err(Error::Invalid("Close the game first, then add it".into())); }
    let from = PathBuf::from(&found.path);
    let meta = crate::install::InstallMeta { name: Some(if from.is_dir() { name_of(&from) } else { from.file_stem().unwrap_or_default().to_string_lossy().into_owned() }), again: true, ..Default::default() };
    let staging = crate::install::stage_any(data_dir, &from)?;
    let o = crate::install::place_all(db, data_dir, game, &staging, &meta)?;
    let new = o.installed.into_iter().next().ok_or_else(|| Error::Invalid(o.elsewhere.unwrap_or_else(|| "gachamod can't tell what is in it".into())))?;
    {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(job) = job(db, game, false)? else { return Ok(new) };
        let mut list: List = crate::xxmi::read_own(&list_of(&job.data, game))?;
        if let (true, Some(root)) = (list.root.as_os_str().is_empty(), &job.root) { list.root = root.clone(); }
        let dir = from.is_dir();
        for f in if dir { files_in(&from) } else { vec![from.clone()] } {
            let Ok(m) = std::fs::metadata(&f) else { continue };
            let (len, time) = out::stamp(&m);
            let rel = format!("{EFF}/{}/{}", name_of(&from), hidden(&rel_of(&from, &f)));
            list.files.push(Item { path: f, len, time, key: String::new(), original: false, of: dir.then(|| (new.id.clone(), rel)) });
        }
        if dir { list.made.push(Made { path: from.clone(), of: Some((new.id.clone(), format!("{EFF}/{}", name_of(&from)))) }); }
        save(&job, &list)?;
    }
    let d = db.lock().map_err(|_| Error::Db("The local database is stuck. Restart gachamod".into()))?;
    crate::library::set_enabled_with(&d, game, std::slice::from_ref(&new.id), true, Some(false))?;
    crate::library::get(&d, game, &new.id)
}
