//! Downloads that are a mod, but not one the game's loader reads: sounds and other files of the game, its settings, mods for
//! Endfield Framework, ReShade presets. `arrange` puts the unpacked files in one folder the way placed.rs keeps them, and from
//! there they go in like any mod.

use super::*;
use crate::model::Goes;
use crate::paks::code::settings::PS_ICONS;
use crate::placed::{self, hidden, out, settings, sounds};
use std::collections::{HashMap, HashSet};

/// What `arrange` made of a download.
pub(super) enum Arranged {
    Mod { goes: Goes, notes: Vec<String>, next: Option<NextStep> },
    /// Several versions of the same files: the player picks one.
    Versions(Vec<Candidate>),
    /// It is one of these, but it can't go in: why, and what to do.
    Not(String, Option<NextStep>),
}

const DIR: &str = "arranged";
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "bmp", "tga", "dds", "cube"];
const NO_GAME: &str = "This mod goes into the game's folder, and gachamod doesn't know where that is. Pick the folder, then this goes in";

fn effect(f: &Path) -> bool { matches!(ext_of(f).as_str(), "fx" | "fxh") }
fn is_preset(f: &Path) -> bool { is_mod_ini(f) && crate::ini::read_text(f, crate::ini::FULL_MAX).is_ok_and(|t| crate::reshade::is_preset(&t)) }
fn is_settings(f: &Path) -> bool { settings::FILES.contains(&name_of(f).to_ascii_lowercase().as_str()) && crate::ini::read_text(f, crate::ini::FULL_MAX).is_ok_and(|t| settings::has_any(&t)) }
/// The unpacked `metadata.json` of a `.zzar` file.
fn is_zzar_list(f: &Path) -> bool { name_of(f) == "metadata.json" && fs::read(f).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).is_some_and(|v| v["replacements"].is_object()) }

/// Which of these the unpacked files are for this game. Quick: nothing is moved, and the game's folder isn't read.
pub(super) fn sort_of(game: &str, staging: &Path) -> Option<Goes> {
    let files = all_files(staging);
    if game == "ef" && !kind::eff_mods(staging).is_empty() { return Some(Goes::Eff); }
    if matches!(game, "zzz" | "hsr") && files.iter().any(|f| sounds::is_sound(&name_of(f)) || is_zzar_list(f)) { return Some(Goes::Sounds); }
    if settings::folder(game).is_some() && files.iter().any(|f| is_settings(f)) { return Some(Goes::Settings); }
    if crate::reshade::way(game).is_some() && files.iter().any(|f| effect(f) || is_preset(f)) { return Some(Goes::Reshade); }
    files.iter().any(|f| of_the_game(game, f)).then_some(Goes::Files)
}
/// A download for an Unreal game with nothing its loader reads, only lines for the game's settings (756981's Icons-Only edition). Newer ones of
/// it come as a script that writes them, which never runs: gachamod knows the lines.
pub(super) fn only_settings(game: &str, staging: &Path) -> bool {
    settings::folder(game).is_some() && (sort_of(game, staging) == Some(Goes::Settings) || icon_script(game, staging).is_some())
}
fn icon_script(game: &str, staging: &Path) -> Option<PathBuf> {
    let says = |f: &Path| fs::read(f).is_ok_and(|b| b.len() < 1 << 20 && { let t = String::from_utf8_lossy(&b); PS_ICONS.lines().all(|l| t.contains(l)) });
    (game == "sp").then(|| all_files(staging).into_iter().find(|f| ["bat", "cmd", "ps1"].contains(&ext_of(f).as_str()) && says(f))).flatten()
}
/// None: it has something else in it.
pub(super) fn place_settings(db: &crate::db::Shared, data_dir: &Path, game: &str, staging: &Path, meta: &InstallMeta, choose: &[String]) -> Result<Option<InstallOutcome>> {
    if has_mod(game, staging) || crate::paks::code::may_be(staging) || !only_settings(game, staging) { return Ok(None); }
    if sort_of(game, staging).is_none() { fs::write(staging.join("Engine.ini"), PS_ICONS)?; }
    let name = meta.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "the mod".into());
    not_a_mod(db, data_dir, game, staging, meta, &name, choose).map(Some)
}
/// A file that can only be one of the game's own.
fn of_the_game(game: &str, f: &Path) -> bool {
    let n = name_of(f).to_ascii_lowercase();
    if out::runs(&n) || matches!(ext_of(f).as_str(), "pak" | "ucas" | "utoc" | "sig" | "wem") { return false; }
    kind::is_game_file(f) || (game == "ww" && n.starts_with("cursor") && n.ends_with(".png"))
}

/// Folders of the download that each hold the same things (`of`: what a file is, as text), the smallest ones. One when nothing is there twice.
fn versions(dir: &str, files: &[(String, Vec<String>)], out: &mut Vec<(String, Vec<String>)>) {
    let mut seen = HashSet::new();
    if files.iter().flat_map(|(_, k)| k).all(|k| seen.insert(k)) { out.push((dir.to_string(), files.iter().map(|(f, _)| f.clone()).collect())); return; }
    let (mut here, mut below): (Vec<(String, Vec<String>)>, Vec<(String, Vec<(String, Vec<String>)>)>) = Default::default();
    for f in files {
        let inside = if dir.is_empty() { f.0.as_str() } else { &f.0[dir.len() + 1..] };
        let Some((first, _)) = inside.split_once('/') else { here.push(f.clone()); continue };
        let d = if dir.is_empty() { first.to_string() } else { format!("{dir}/{first}") };
        match below.iter_mut().find(|(b, _)| *b == d) { Some((_, v)) => v.push(f.clone()), None => below.push((d, vec![f.clone()])) }
    }
    // files beside each other that are for the same: each is a version by itself
    let mut own = HashSet::new();
    if here.iter().flat_map(|(_, k)| k).all(|k| own.insert(k.clone())) { if !here.is_empty() { out.push((dir.to_string(), here.into_iter().map(|(f, _)| f).collect())); } }
    else { out.extend(here.into_iter().map(|(f, _)| (f.clone(), vec![f]))); }
    for (d, v) in below { versions(&d, &v, out); }
}

/// The files to use: all of them, or of several versions the one the player picked (`choose`), else the question.
fn picked(staging: &Path, name: &str, files: Vec<(String, Vec<String>)>, choose: &[String]) -> std::result::Result<Vec<String>, Vec<Candidate>> {
    let mut sets = Vec::new();
    versions("", &files, &mut sets);
    if sets.len() < 2 { return Ok(files.into_iter().map(|(f, _)| f).collect()); }
    if let Some((_, v)) = sets.iter().find(|(k, _)| choose.contains(k)) { return Ok(v.clone()); }
    let last = |k: &str| { let n = k.rsplit('/').next().unwrap_or(k); n.rsplit_once('.').filter(|(_, e)| e.len() < 6 && staging.join(k).is_file()).map_or(n, |(s, _)| s).to_string() };
    let own: Vec<String> = sets.iter().map(|(k, _)| last(k)).collect();
    Err(sets.iter().enumerate().map(|(i, (key, v))| {
        let alone = own.iter().filter(|n| n.eq_ignore_ascii_case(&own[i])).count() == 1;
        let label = if key.is_empty() { name.to_string() } else if alone { own[i].clone() } else { key.replace('/', " - ") };
        let size = v.iter().filter_map(|f| fs::metadata(staging.join(f)).ok()).map(|m| m.len()).sum();
        Candidate { key: key.clone(), label, size, preview: if staging.join(key).is_dir() { own_image(&staging.join(key)).map(|p| p.to_string_lossy().into_owned()) } else { None }, ..Default::default() }
    }).collect())
}

/// Everything but the arranged folder and the page's picture goes, so nothing of it is taken for a mod of the loader's.
fn settle(staging: &Path, new: &Path) -> Result<()> {
    crate::library::write_sidecar(new, &Sidecar::default())?;
    for e in entries(staging) {
        if e == *new || name_of(&e).starts_with(PREVIEW_STEM) || name_of(&e) == NESTED_FILE { continue; }
        if e.is_dir() { fs::remove_dir_all(&e)?; } else { fs::remove_file(&e)?; }
    }
    Ok(())
}
/// Move `from` to its place in the arranged folder, an ini under the name the loader doesn't read.
fn put(from: &Path, to: &Path) -> Result<()> {
    let to = to.with_file_name(hidden(&name_of(to)));
    if let Some(d) = to.parent() { fs::create_dir_all(d)?; }
    fs::rename(from, &to).map_err(Error::from)
}

/// Arrange the download when it is one of these. None: it is something else. `root`: the game's folder.
pub(super) fn arrange(game: &str, root: Option<&Path>, staging: &Path, name: &str, choose: &[String], reshade_on: bool) -> Result<Option<Arranged>> {
    let Some(goes) = sort_of(game, staging) else { return Ok(None) };
    let new = staging.join(DIR);
    let rel = |f: &Path| rel_key(staging, f);
    let files = all_files(staging);
    let (mut notes, mut next) = (Vec::new(), None);
    match goes {
        Goes::Eff => {
            for d in kind::eff_mods(staging) {
                let own = if d == *staging { sanitize_name(name) } else { sanitize_name(&name_of(&d)) };
                let to = unique_child(&new.join(placed::EFF), &own);
                for f in all_files(&d).iter().filter(|f| !out::runs(&name_of(f)) && !name_of(f).starts_with(".gachamod")) { put(f, &to.join(rel_key(&d, f)))?; }
            }
            if !root.is_some_and(placed::has_eff) {
                notes.push("The mod needs Endfield Framework (EFF) in the game's folder, which isn't there yet".into());
                next = Some(NextStep::Open { url: placed::EFF_PAGE.into(), name: "Endfield Framework".into() });
            }
        }
        Goes::Sounds => {
            let Some(root) = root else { return Ok(Some(Arranged::Not(NO_GAME.into(), Some(NextStep::PickGame)))) };
            let what = |f: &Path| -> Vec<String> {
                let r = rel(f).to_lowercase();
                match ext_of(f).as_str() {
                    // the place a sound is for: the folders after the one named like a package
                    "wem" => { let p: Vec<&str> = r.split('/').collect(); let at = p.iter().position(|x| x.starts_with("soundbank_") || x.starts_with("streamed_") || x.starts_with("music") || x.ends_with(".pck")).unwrap_or(0); vec![p[at..].join("/").replace(".pck", "")] }
                    "pck" => vec![name_of(f).to_lowercase()],
                    _ => sounds::zzar_sounds(f),
                }
            };
            let all: Vec<(String, Vec<String>)> = files.iter().filter(|f| sounds::is_sound(&name_of(f))).map(|f| (rel(f), what(f))).collect();
            let one = match picked(staging, name, all, choose) { Ok(v) => v, Err(c) => return Ok(Some(Arranged::Versions(c))) };
            let skip = |f: &Path| sounds::is_sound(&name_of(f)) && !one.contains(&rel(f));
            let got = sounds::gather(root, staging, &skip, &new.join(placed::SOUNDS))?;
            if let Some(p) = got.unclear.first() { if got.sounds == 0 { return Ok(Some(Arranged::Not(format!("{p} was made for a version of the game too far from yours to tell what the mod changed. The mod's page may have a newer file"), None))); } }
            if got.sounds == 0 { return Ok(Some(Arranged::Not("The game doesn't have the sounds this mod changes. The mod may be for another version of the game".into(), None))); }
            notes.push(if got.sounds == 1 { "1 sound goes into the game at the next start".into() } else { format!("{} sounds go into the game at the next start", got.sounds) });
        }
        Goes::Settings => {
            let all: Vec<(String, Vec<String>)> = files.iter().filter(|f| is_settings(f)).map(|f| (rel(f), vec![name_of(f).to_lowercase()])).collect();
            let one = match picked(staging, name, all, choose) { Ok(v) => v, Err(c) => return Ok(Some(Arranged::Versions(c))) };
            for f in one { let f = staging.join(f); put(&f, &new.join(placed::SETTINGS).join(name_of(&f)))?; }
            notes.push("The settings go into the game's own file at the next start. Turn the mod off and they come out again".into());
        }
        Goes::Reshade => {
            let has_effects = files.iter().any(|f| effect(f));
            let mut names = HashSet::new();
            for f in &files {
                let n = name_of(f);
                if is_preset(f) {
                    let (stem, mut own) = (f.file_stem().unwrap_or_default().to_string_lossy().trim().to_string(), sanitize_name(&n));
                    // two of one name in different folders
                    for i in 2.. { if names.insert(own.to_lowercase()) { break; } own = sanitize_name(&format!("{stem} {i}.ini")); }
                    put(f, &new.join(placed::PRESETS).join(own))?;
                } else if effect(f) || (has_effects && PICTURES.contains(&ext_of(f).as_str()) && rel(f).contains('/')) {
                    put(f, &new.join(placed::EFFECTS).join(rel(f)))?;
                }
            }
            if !reshade_on { notes.push("Turn ReShade on in Settings, ReShade to see it".into()); next = Some(NextStep::ReShade); }
        }
        Goes::Files => {
            let Some(root) = root else { return Ok(Some(Arranged::Not(NO_GAME.into(), Some(NextStep::PickGame)))) };
            if let Some(p) = game_files::program_in(staging) { return Ok(Some(Arranged::Not(game_files::has_program(&p), None))); }
            if let Some(from) = game_files::like_the_games(root, staging) {
                let own: HashSet<String> = entries(root).into_iter().filter(|p| p.is_dir()).map(|p| name_of(&p).to_lowercase()).collect();
                for f in all_files(&from) {
                    let r = rel_key(&from, &f);
                    if out::runs(&name_of(&f)) || !r.split_once('/').is_some_and(|(top, _)| own.contains(&top.to_lowercase())) { continue; }
                    put(&f, &new.join(placed::GAME).join(r))?;
                }
            } else {
                let all: Vec<(String, Vec<String>)> = files.iter().filter(|f| of_the_game(game, f)).map(|f| (rel(f), vec![name_of(f).to_lowercase()])).collect();
                let one = match picked(staging, name, all, choose) { Ok(v) => v, Err(c) => return Ok(Some(Arranged::Versions(c))) };
                let Some(place) = place_by_name(root, &one) else { return Ok(None) };
                for f in one { let f = staging.join(f); put(&f, &new.join(placed::GAME).join(&place[&name_of(&f).to_lowercase()]))?; }
            }
            notes.push("The files go into the game's folder at the next start. Turn the mod off and the game's own come back".into());
        }
    }
    if !new.is_dir() { return Ok(None); }
    settle(staging, &new)?;
    Ok(Some(Arranged::Mod { goes, notes, next }))
}

/// Where the game has files of these names, by lowercase name: all in one folder, and only there.
fn place_by_name(root: &Path, files: &[String]) -> Option<HashMap<String, String>> {
    let names: HashSet<String> = files.iter().map(|f| f.rsplit('/').next().unwrap_or(f).to_lowercase()).collect();
    let mut by_folder: HashMap<String, HashMap<String, String>> = HashMap::new();
    for e in walkdir::WalkDir::new(root).max_depth(10).into_iter().flatten().take(400_000).filter(|e| e.file_type().is_file()) {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if !names.contains(&n) { continue; }
        let r = rel_key(root, e.path());
        by_folder.entry(r.rsplit_once('/').map_or(String::new(), |(d, _)| d.to_string())).or_default().insert(n, r);
    }
    let mut whole = by_folder.into_values().filter(|m| m.len() == names.len());
    let one = whole.next()?;
    whole.next().is_none().then_some(one)
}
