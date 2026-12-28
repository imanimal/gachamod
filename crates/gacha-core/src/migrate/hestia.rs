//! Hestia's mods outside Mods, for migrate.rs: archived ones and its profiles. Owner: MODTOOLS area. What it writes in each mod
//! is read in managers.rs. Held against its code, 1.10.2.
//!
//! Beside Mods: `Mods_Archived\` with the mods the player put away, and `Mods_Profiles\<name> [<8 hex>]`, one for each profile
//! that isn't on: a whole library of its own, as a folder or packed (`.tzst`, a tar in zstd), with `Mods\`, `Mods_Archived\` and
//! `profile.json` ({display_name, uncompressed_size}). The profile that is on is Mods itself; its name is only in `hestia.toml`.
//! `hestia.toml` is in `%APPDATA%\Hestia`, or beside a portable program.

use super::readers::{clean, portable_homes};
use super::*;
use std::io::Read;

/// Where a mod that is off has its files, in its own folder.
pub(super) const BOX: &str = "DISABLED_BY_HESTIA";
const OWN: &str = "\u{2B22}HESTIA";

pub(super) fn hestia(env: &Env) -> Vec<Source> {
    let small = |p: &Path| fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_JSON);
    let mut files: Vec<PathBuf> = env.roaming.iter().map(|r| r.join("Hestia").join("hestia.toml")).collect();
    files.extend(portable_homes(env, &|p| p.join("hestia.toml").is_file()).iter().map(|p| p.join("hestia.toml")));
    let Some((file, toml)) = files.into_iter().filter(|f| small(f)).find_map(|f| { let t = crate::ini::decode(&fs::read(&f).ok()?); Some((f, t)) }) else { return Vec::new() };
    let Some(beside) = env.mods.parent() else { return Vec::new() };
    let mods: Vec<(PathBuf, String)> = its_mods(&env.mods);
    let known: Vec<&(PathBuf, String)> = mods.iter().filter(|(d, _)| d.join(OWN).is_dir()).collect();
    let mut s = Source::new("hestia", "Hestia", &["hestia.exe", "Hestia.exe"], &file);
    s.inside = known.len() as u32;
    let put_away = beside.join("Mods_Archived");
    let mut had: HashMap<(String, u64), PathBuf> = known.iter().filter_map(|(d, _)| Some((mark(d)?, d.clone()))).collect();
    // another manager's folder can be called that too
    if s.inside > 0 || its_mods(&put_away).iter().any(|(d, _)| d.join(OWN).is_dir()) { take(&mut s, &put_away, &mut had, false); }
    let kept: Vec<(PathBuf, String, bool)> = fs::read_dir(beside.join("Mods_Profiles")).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let packed = p.is_file() && p.extension().is_some_and(|x| x == "tzst");
        let name = label(&if packed { stem(&p) } else { name_of(&p) })?;
        (packed || is_real_dir(&p)).then_some((p, name, packed))
    }).collect();
    if s.inside == 0 && s.outside.is_empty() && kept.is_empty() { return Vec::new(); }
    for (p, name, packed) in &kept {
        if *packed {
            let about = head(p).unwrap_or_default();
            let bytes = get(&about, "uncompressed_size").and_then(Value::as_u64).unwrap_or_else(|| fs::metadata(p).map(|m| m.len()).unwrap_or(0));
            s.presets.push(Preset { name: clean(text(&about, &["display_name"])).unwrap_or_else(|| name.clone()), packed: Some((p.clone(), bytes)), ..Default::default() });
        } else {
            let about = read_json(&p.join("profile.json")).unwrap_or_default();
            let entries = library_in(&mut s, p, &mut had, false);
            s.presets.push(Preset { name: clean(text(&about, &["display_name"])).unwrap_or_else(|| name.clone()), entries, ..Default::default() });
        }
    }
    s.presets.sort_by_key(|p| p.name.to_lowercase());
    if s.presets.iter().any(|p| p.packed.is_some()) { s.notes.push("The mods in Hestia's packed profiles are counted once they come in".into()); }
    // the one that is on, once there are others to go back from
    if let Some(name) = active_name(&toml, &env.game).filter(|_| !kept.is_empty()) {
        let on = mods.iter().filter(|(d, rel)| !d.join(BOX).is_dir() && !off_rel(rel)).map(|(d, _)| Entry { refs: vec![Ref::Path(d.clone())], ..Default::default() });
        s.presets.insert(0, Preset { name, entries: on.collect(), ..Default::default() });
    }
    // turned off, a mod's picture lies a folder up from its files
    for (d, _) in known {
        let own = d.join(BOX);
        if let Some(p) = Some(&own).filter(|b| b.is_dir()).and_then(|_| cover(d)) { s.pictures.push((vec![Ref::Path(own.clone())], p)); }
    }
    settings::hestia(&mut s, &toml);
    vec![s]
}

/// "<name> [<8 hex>]" -> the name.
fn label(stem: &str) -> Option<String> {
    let (name, id) = stem.strip_suffix(']')?.rsplit_once(" [")?;
    (id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit()) && !name.is_empty()).then(|| name.to_string())
}

/// Mods in a folder of Hestia's, each as the folder around its box when it is off.
fn its_mods(root: &Path) -> Vec<(PathBuf, String)> {
    let mut out: Vec<(PathBuf, String)> = Vec::new();
    for (d, rel) in library_mods(root) {
        let (d, rel) = match (name_of(&d).eq_ignore_ascii_case(BOX), rel.rsplit_once('/')) { (true, Some((up, _))) => (d.parent().unwrap_or(&d).to_path_buf(), up.to_string()), _ => (d, rel) };
        if !out.iter().any(|(x, _)| *x == d) { out.push((d, rel)); }
    }
    out
}

/// The same mod in two profiles has one id, and the same files as long as neither was updated.
fn mark(d: &Path) -> Option<(String, u64)> { Some((text(&read_json(&d.join(OWN).join("metadata.json"))?, &["id"])?, same::shape(d))) }

/// The picture its details name, a path from the mod's folder.
fn cover(d: &Path) -> Option<PathBuf> {
    let v = read_json(&d.join(OWN).join("metadata.json"))?;
    let rel = v.pointer("/metadata/user/cover_image")?.as_str()?.to_string();
    Some(d.join(&rel)).filter(|p| rel.split(['/', '\\']).all(is_folder_name) && p.is_file())
}

/// The mods in `dir` that aren't in Mods or in a profile before it, turned off: (its folder, on there) of all of them.
fn take(s: &mut Source, dir: &Path, had: &mut HashMap<(String, u64), PathBuf>, unpacked: bool) -> Vec<(PathBuf, bool)> {
    its_mods(dir).into_iter().map(|(d, rel)| {
        let on = !d.join(BOX).is_dir() && !off_rel(&rel);
        let known = mark(&d);
        if let Some(first) = known.as_ref().and_then(|m| had.get(m)) { return (first.clone(), on); }
        if let Some(m) = known { had.insert(m, d.clone()); }
        s.outside.push(Outside { dir: d.clone(), rel, unpacked, ..Default::default() });
        (d, on)
    }).collect()
}

/// One profile's folder: its mods come in, and the ones that are on in it are the preset's.
fn library_in(s: &mut Source, dir: &Path, had: &mut HashMap<(String, u64), PathBuf>, unpacked: bool) -> Vec<Entry> {
    let all = take(s, &dir.join("Mods"), had, unpacked);
    take(s, &dir.join("Mods_Archived"), had, unpacked);
    all.into_iter().filter(|(_, on)| *on).map(|(d, _)| Entry { refs: vec![Ref::Path(d)], ..Default::default() }).collect()
}

/// `profile.json`, the first thing in a packed profile.
fn head(p: &Path) -> Option<Value> {
    let mut tar = tar::Archive::new(zstd::stream::read::Decoder::new(fs::File::open(p).ok()?).ok()?);
    let mut first = tar.entries().ok()?.next()?.ok()?;
    if first.path().ok()?.as_os_str() != "profile.json" || first.size() > MAX_JSON { return None; }
    let mut t = String::new();
    first.read_to_string(&mut t).ok()?;
    serde_json::from_str(&t).ok()
}

/// The name of the profile that is on for a game, from `[profiles_by_game.<game>]` `active_profile_id` and the `[[...profiles]]`
/// after it ({id, display_name}).
fn active_name(toml: &str, game: &str) -> Option<String> {
    let id = match game { "ww" => "wuwa", "zzz" => "zzz", "ef" => "endfield", "hsr" => "starrail", "gi" => "genshin", "hi3" => "honkai-impact", _ => return None };
    let word = |v: &str| Some(serde_json::from_str::<String>(v.trim()).unwrap_or_else(|_| v.trim().trim_matches('\'').to_string())).filter(|v| !v.trim().is_empty());
    let (mut at, mut active, mut row, mut names) = (String::new(), None, String::new(), HashMap::new());
    for l in toml.lines().map(str::trim) {
        if l.starts_with('[') { at = l.trim_matches(['[', ']']).to_string(); row.clear(); continue; }
        let Some((k, v)) = l.split_once('=').map(|(k, v)| (k.trim(), v)) else { continue };
        if at == format!("profiles_by_game.{id}") && k == "active_profile_id" { active = word(v); }
        if at == format!("profiles_by_game.{id}.profiles") {
            if k == "id" { row = word(v).unwrap_or_default(); }
            if k == "display_name" { if let Some(n) = word(v) { names.insert(row.clone(), n); } }
        }
    }
    // an older version kept a longer id
    let short = |i: &str| i.chars().filter(char::is_ascii_hexdigit).take(8).collect::<String>().to_lowercase();
    let active = short(&active?);
    names.into_iter().find(|(i, _)| short(i) == active).map(|(_, n)| n)
}

/// Unpack the packed profiles that are still to come in, each into a folder beside Mods, and fill their presets. The folders are
/// for the caller to remove, and the notes for the player.
pub(super) fn open_packed(env: &Env, s: &mut Source) -> (Vec<PathBuf>, Vec<String>) {
    let (mut made, mut notes) = (Vec::new(), Vec::new());
    let Some(beside) = env.mods.parent().filter(|_| s.presets.iter().any(|p| p.packed.is_some())) else { return (made, notes) };
    let mut had: HashMap<(String, u64), PathBuf> = its_mods(&env.mods).into_iter().map(|(d, _)| d).chain(s.outside.iter().map(|o| o.dir.clone())).filter_map(|d| Some((mark(&d)?, d))).collect();
    for mut p in std::mem::take(&mut s.presets) {
        if let Some((file, _)) = p.packed.take() {
            let to = beside.join(format!(".gachamod-profile-{}", library::new_id()));
            made.push(to.clone());
            if let Err(e) = unpack(&file, &to) { notes.push(format!("Couldn't unpack {}: {}", name_of(&file), crate::error::io_text(&e))); continue; }
            p.entries = library_in(s, &to, &mut had, true);
        }
        s.presets.push(p);
    }
    (made, notes)
}

/// Only plain files and folders of the two libraries, never a way out of `to`.
fn unpack(file: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    let mut tar = tar::Archive::new(zstd::stream::read::Decoder::new(fs::File::open(file)?)?);
    for e in tar.entries()? {
        let mut e = e?;
        let path = e.path()?.into_owned();
        let kind = e.header().entry_type();
        if (path.starts_with("Mods") || path.starts_with("Mods_Archived")) && (kind.is_file() || kind.is_dir()) { e.unpack_in(to)?; }
    }
    Ok(())
}
