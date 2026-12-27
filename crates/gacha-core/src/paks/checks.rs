//! What is wrong with a mod's sets, and which sets of one mod are versions of the same thing. Only what the files prove: every rule was
//! held against real mods of both games (work/build/tools/utoc.py prints what a set holds). Owner: LIBRARY area.

use super::*;
use crate::ini::{Problem, ProblemFix};
use crate::model::ModEntry;

/// Materials by the names every Unreal project gives them.
fn is_material(name: &str) -> bool {
    let n = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    ["m_", "mi_", "mm_", "mf_", "mit_", "mpc_"].iter().any(|p| n.starts_with(p))
}

/// What a set's own list of its packages says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inside {
    /// What the set is for, by chunk id: the packages that bring others along (a model its materials, a blueprint its parts) and that
    /// nothing else in the set brings, without materials.
    pub main: Vec<String>,
    /// How the ids begin of what it brings along from elsewhere: the game, or another set.
    pub needs: Vec<String>,
    /// It replaces textures that only the game's own materials use. Anomaly loads what is in the set again and leaves those materials, with
    /// the textures from before, until the game starts anew. Silverium loads them too.
    pub lone_textures: bool,
}

/// `header`: that list. `names`: chunk ids with their file names. None for a list that can't be read.
pub(super) fn inside(header: &[u8], names: &[(String, &str)]) -> Option<Inside> {
    let mut r = Bytes { b: header, at: 0 };
    // "IoCn", and the first version whose entries are only two lists each
    if r.u32()? != 0x496F_436E || r.u32()? < 3 { return None; }
    r.take(8)?;
    let n = r.u32()? as usize;
    if n > header.len() / 8 { return None; }
    let packages: Vec<u64> = (0..n).map(|_| r.u64()).collect::<Option<_>>()?;
    r.u32()?;
    let entries = r.at;
    let brings: Vec<Vec<u64>> = (0..n).map(|i| {
        let mut e = Bytes { b: header, at: entries + i * 16 };
        let (count, from) = (e.u32()? as usize, e.u32()? as usize);
        if count > header.len() / 8 { return None; }
        e.at = entries + i * 16 + if count > 0 { from } else { 0 };
        (0..count).map(|_| e.u64()).collect()
    }).collect::<Option<_>>()?;
    let brought: BTreeSet<u64> = brings.iter().flatten().copied().collect();
    // a package's chunk (kind 1) begins with its id
    let named: HashMap<&str, (&str, &str)> = names.iter().filter(|(id, _)| id.ends_with("01")).filter_map(|(id, n)| Some((id.get(..16)?, (id.as_str(), *n)))).collect();
    let hex = |p: &u64| -> String { p.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect() };
    let (mut main, mut textures, mut materials) = (Vec::new(), false, false);
    for (p, brings) in packages.iter().zip(&brings) {
        // all of them or nothing: half of what a set is for could be what another one is for
        let (id, name) = *named.get(hex(p).as_str())?;
        let file = name.rsplit('/').next().unwrap_or(name);
        match (brings.is_empty(), brought.contains(p)) {
            (true, false) => textures |= file.get(..2).is_some_and(|t| t.eq_ignore_ascii_case("t_")),
            (true, true) => {}
            (false, false) if !is_material(name) => main.push(id.to_string()),
            _ => materials = true,
        }
    }
    main.sort();
    Some(Inside { main, needs: brought.iter().filter(|p| !packages.contains(p)).map(hex).collect(), lone_textures: textures && !materials })
}

/// One needs something that the other brings, so it goes over that one: they aren't versions of each other.
pub(crate) fn leans(needs: &[String], ids: &[String]) -> bool { needs.iter().any(|n| ids.iter().any(|i| i.starts_with(n.as_str()))) }

fn read(f: &Path) -> Option<Arc<Contents>> { let m = f.metadata().ok()?; Some(contents(f, m.len(), m.modified().ok()?)) }

/// A set's file. `Path::with_extension` would take "_v1.2_P" apart.
fn file_of(set: &Path, end: &str) -> PathBuf { let mut p = set.as_os_str().to_owned(); p.push("."); p.push(end); p.into() }

/// The number that says which set goes over which ("Munin_99_P"). Unreal reads it, and without one the names decide.
fn order(stem: &str) -> Option<u32> {
    let bare = stem.to_ascii_lowercase();
    bare.strip_suffix("_p")?.rsplit_once('_')?.1.parse().ok()
}

/// The folder, or the set, that its author calls the main one.
pub(crate) fn is_main(rel: &str) -> bool { rel.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == "main") }

/// What tells versions of one thing: what the set is for, and its number. Empty: nobody can say.
pub(crate) fn purpose(f: &Path, c: &Contents) -> Vec<String> {
    let number = if c.inside.main.is_empty() { None } else { order(&shown(&f.with_extension(""))) };
    c.inside.main.iter().cloned().chain(number.map(|n| format!("_{n}_P"))).collect()
}

/// Sets of one mod that are versions of each other (their paths without an ending), and whether the player picked one. First the one for
/// the game: the picked one, else the author's main one, else the first by name. They are for exactly the same things, and no number in
/// their names says which goes over which. Two that only share textures belong on together, and so do layers with numbers and a set
/// that needs another one's materials.
fn versions<'a>(dir: &Path, sets: impl Iterator<Item = &'a PathBuf>) -> Vec<(Vec<PathBuf>, bool)> {
    let sets: Vec<&PathBuf> = sets.collect();
    if sets.len() < 2 { return Vec::new(); }
    let mut alike: BTreeMap<Vec<String>, Vec<(PathBuf, Arc<Contents>)>> = BTreeMap::new();
    for s in sets {
        let f = file_of(s, "utoc");
        let Some(c) = read(&f) else { continue };
        let what = purpose(&f, &c);
        if !what.is_empty() { alike.entry(what).or_default().push((s.clone(), c)); }
    }
    alike.retain(|_, l| l.len() > 1 && !l.iter().any(|(_, a)| l.iter().any(|(_, b)| leans(&a.inside.needs, &b.ids))));
    if alike.is_empty() { return Vec::new(); }
    let picked = crate::library::read_sidecar(dir).map(|s| s.versions).unwrap_or_default();
    let is_picked = |s: &PathBuf| { let rel = rel_name(dir, s); picked.iter().any(|p| p.eq_ignore_ascii_case(&rel)) };
    let mut out: Vec<(Vec<PathBuf>, bool)> = alike.into_values().map(|l| {
        let mut l: Vec<PathBuf> = l.into_iter().map(|(s, _)| s).collect();
        l.sort_by_cached_key(|s| { let rel = rel_name(dir, s).to_lowercase(); (!is_picked(s), !is_main(&rel), rel) });
        let by_hand = is_picked(&l[0]);
        (l, by_hand)
    }).collect();
    out.sort();
    out
}

/// Of a mod's sets, the versions that stay out of the game: all but one of each.
pub(super) fn left_out<'a>(dir: &Path, sets: impl Iterator<Item = &'a PathBuf>) -> Vec<PathBuf> { versions(dir, sets).into_iter().flat_map(|(v, _)| v.into_iter().skip(1)).collect() }

/// Every group of versions in a mod, as paths in it, and whether the player picked.
fn versions_in(dir: &Path) -> Vec<(Vec<String>, bool)> {
    let sets: BTreeSet<PathBuf> = sets_in(dir).iter().filter(|f| makes_mod(&f.to_string_lossy())).map(|f| f.with_extension("")).collect();
    versions(dir, sets.iter()).into_iter().map(|(v, picked)| (v.iter().map(|s| rel_name(dir, s)).collect(), picked)).collect()
}

/// The versions that `one` of a mod's sets is one of, as paths in it. None when it isn't there any more.
pub(crate) fn versions_of(dir: &Path, one: &str) -> Option<Vec<String>> { versions_in(dir).into_iter().map(|(v, _)| v).find(|v| v.iter().any(|s| s.eq_ignore_ascii_case(one))) }

/// What these versions are versions of, by the files all of them replace: "weapon", "vehicle" or "outfit", else the name of the folder their
/// author put them in. A mod can have an outfit and a weapon to pick, and each choice says which one it is.
fn what_they_are(dir: &Path, sets: &[String]) -> Option<String> {
    let all: Vec<Arc<Contents>> = sets.iter().filter_map(|s| read(&file_of(&dir.join(s), "utoc"))).collect();
    let same: Vec<String> = all.first()?.files.iter().filter(|f| all[1..].iter().all(|c| c.files.contains(f))).map(|f| f.to_lowercase()).collect();
    let has = |words: &[&str]| same.iter().any(|f| words.iter().any(|w| f.contains(w)));
    if has(&["weapon", "wpn"]) { return Some("weapon".into()); }
    if has(&["vehicle"]) { return Some("vehicle".into()); }
    if has(&["/characters/player/", "/charres/hero/"]) { return Some("outfit".into()); }
    Some(sets.first()?.rsplit_once('/')?.0.rsplit('/').next()?.to_string())
}

/// The set changes a vehicle.
pub(super) fn is_vehicle(set: &Path) -> bool { read(&file_of(set, "utoc")).is_some_and(|c| c.files.iter().any(|f| f.to_lowercase().contains("vehicle"))) }

/// A set's name without its ending.
fn shown(set: &Path) -> String { crate::library::display_folder(&set.file_name().unwrap_or_default().to_string_lossy()).to_string() }

/// Before an archive's folders are looked at: sets in one folder that are versions of each other get a folder each, so the player can
/// pick. The rest of that folder's sets get one together.
pub(crate) fn part_versions(staging: &Path) {
    let mut dirs: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    for f in sets_in(staging).iter().filter(|f| makes_mod(&f.to_string_lossy())) { if let Some(d) = f.parent() { dirs.entry(d.to_path_buf()).or_default().insert(f.with_extension("")); } }
    for (dir, sets) in dirs {
        let apart: Vec<PathBuf> = versions(&dir, sets.iter()).into_iter().flat_map(|(v, _)| v).collect();
        if apart.is_empty() || dir.join(crate::model::SIDECAR_FILE).is_file() { continue; }
        let rest = sets.iter().filter(|s| !apart.contains(s)).count();
        let together = if dir == staging { String::from("Other parts") } else { dir.file_name().unwrap_or_default().to_string_lossy().into_owned() };
        for s in &sets {
            let (whole, short) = (shown(s), shown(s).len().saturating_sub(2));
            let bare = if whole.to_ascii_lowercase().ends_with("_p") && !dir.join(&whole[..short]).exists() { &whole[..short] } else { whole.as_str() };
            let to = dir.join(if rest > 1 && !apart.contains(s) { together.as_str() } else { bare });
            let _ = std::fs::create_dir_all(&to);
            for f in ["pak", "utoc", "ucas", "sig"].map(|e| file_of(s, e)).iter().filter(|f| f.is_file()) { let _ = std::fs::rename(f, to.join(f.file_name().unwrap_or_default())); }
        }
    }
}

/// What the game's own files say of it, by its project's folder ("silverpalace").
#[derive(Debug, Clone, Default)]
struct Game {
    /// When its exe was last changed, which is its last update.
    updated: i64,
    /// The newest version of a `.utoc` among its own files. 0: not known.
    tables: u8,
}
static GAMES_SEEN: Mutex<BTreeMap<String, Game>> = Mutex::new(BTreeMap::new());

fn project(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().to_lowercase() }

pub(super) fn note_game(game_dir: &Path, updated: Option<i64>) {
    let Some(updated) = updated else { return };
    let mut seen = GAMES_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let g = seen.entry(project(game_dir)).or_default();
    if g.updated == updated { return; }
    let version = |f: PathBuf| { let mut head = [0u8; 17]; std::fs::File::open(f).ok()?.read_exact(&mut head).ok()?; head.starts_with(b"-==--==--==--==-").then_some(head[16]) };
    let tables = std::fs::read_dir(game_dir.join("Content").join("Paks")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| ext(&p.to_string_lossy()) == "utoc").filter_map(version).max().unwrap_or(0);
    *g = Game { updated, tables };
}

/// The Unreal game whose project's folder the names of a set begin with.
fn made_for(c: &Contents) -> Option<&'static crate::games::GameDef> {
    let first = c.files.first()?.split('/').next()?;
    crate::games::GAMES.iter().find(|g| g.paks() && g.folder_children.iter().any(|f| f.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(first))))
}

/// The file of a set that ends before all of it is there: a download that broke off, a full drive. One that can't be opened now says nothing.
fn cut_off(f: &Path) -> Option<PathBuf> {
    let len = |f: &Path| f.metadata().ok().map(|m| m.len());
    match ext(&f.to_string_lossy()).as_str() { "utoc" => {} "pak" => return (len(f)? == 0).then(|| f.to_path_buf()), _ => return None }
    let c = read(f)?;
    if c.version == 0 { return (read_utoc(f).is_none() && std::fs::read(f).is_ok()).then(|| f.to_path_buf()); }
    let data = f.with_extension("ucas");
    (len(&data)? < c.reach).then_some(data)
}

/// What keeps the game from loading a mod's sets, or makes it a matter of luck which of them shows. `game`: whose library it's in.
pub(crate) fn problems(dir: &Path, game: &str) -> Vec<Problem> {
    let files = sets_in(dir);
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let say = |kind: &str, severity: &str, detail: String| Problem { kind: kind.into(), detail, ini: None, severity: severity.into(), fix: None, files: Vec::new() };
    let programs: Vec<Problem> = code::problems(dir).into_iter().map(|(kind, severity, line)| Problem { fix: code::fix_of(kind), ..say(kind, severity, line) }).collect();
    if files.is_empty() {
        if code::brings(dir) { return programs; }
        // all of it off is the player's choice
        return if !walkdir::WalkDir::new(dir).max_depth(10).into_iter().flatten().any(|e| is_part(&e.file_name().to_string_lossy())) { vec![say("no_ini", "bad", "This mod has no .pak or .utoc file, so the game loads nothing from it".into())] } else { Vec::new() };
    }
    let here = crate::games::def(game).filter(|g| g.paks());
    let seen = GAMES_SEEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut out = programs;
    for f in &files {
        // a table without its data, or the other way round
        let other = match ext(&name(f)).as_str() { "utoc" => "ucas", "ucas" => "utoc", _ => "" };
        let twin = f.with_extension(other);
        if !other.is_empty() && !twin.is_file() { out.push(say("missing_file", "bad", format!("{} isn't there, so the game can't load this mod. Install it again", name(&twin)))); continue; }
        if let Some(short) = cut_off(f) { out.push(say("cut_off", "bad", format!("{} is only partly there, so the game can't load this mod. Install it again", name(&short)))); }
    }
    let sets: Vec<(&PathBuf, Arc<Contents>)> = files.iter().filter(|f| makes_mod(&f.to_string_lossy())).filter_map(|f| Some((f, read(f)?))).collect();
    if let Some((g, theirs)) = here.and_then(|g| Some((g, sets.iter().find_map(|(_, c)| made_for(c).filter(|t| t.id != g.id))?))) {
        out.push(say("other_game", "warn", format!("This mod is for {}, so it does nothing in {}", theirs.name, g.name)));
    } else if let Some((f, _)) = sets.iter().find(|(_, c)| c.files.first().and_then(|f| f.split('/').next()).and_then(|p| seen.get(&p.to_lowercase())).is_some_and(|g| g.tables > 0 && c.version > g.tables)) {
        out.push(say("too_new", "warn", format!("{} was made for a newer Unreal Engine than this game has, so the game can't load it. The mod's page may have another file", name(f))));
    }
    for (v, picked) in versions_in(dir) {
        let names: Vec<String> = v.iter().map(|s| shown(Path::new(s))).collect();
        let list = crate::ini::oxford(&names, 6);
        let mut p = if picked { say("versions", "info", format!("This mod has {} versions of the same thing: {list}. You picked {}", v.len(), names[0])) }
            else { say("versions", "warn", format!("This mod has {} versions of the same thing, and only one can show: {list}. The game gets {} until you pick one", v.len(), names[0])) };
        p.fix = Some(ProblemFix { kind: "version".into(), ini: v.first().cloned(), to: what_they_are(dir, &v), inis: v, ..Default::default() });
        out.push(p);
    }
    let installed = crate::library::read_sidecar(dir).map(|s| s.installed_at).filter(|t| *t > 0);
    if let Some(i) = installed.filter(|i| seen.values().any(|g| g.updated > *i)) {
        // the game a set is for is the first folder in its names
        let old = |f: &String| f.split('/').next().and_then(|p| seen.get(&p.to_lowercase())).is_some_and(|g| g.updated > i);
        if sets.iter().any(|(_, c)| c.files.first().is_some_and(old) && has_scripts(c.files.iter())) { out.push(say("old_scripts", "warn", "The game was updated after you installed this mod, and the mod brings the game's older scripts back. If something in the game stops working, turn it off or look for a new version".into())); }
    }
    out
}

/// A switch in the running game shows this mod's shape at once and leaves its textures for the next start (`main`).
fn textures_wait(dir: &Path) -> bool { sets_in(dir).iter().filter(|f| ext(&f.to_string_lossy()) == "utoc").filter_map(|f| read(f)).any(|c| c.inside.lone_textures) }

/// What a change of mods leaves for the next start of the running game, for its message. Nothing while it's closed. `before`: the mods as
/// they were.
pub(crate) fn left_for_the_start(game: &str, before: &[ModEntry], changed: &[ModEntry]) -> Option<String> {
    if game != "nte" || !anomaly::live() { return None; }
    let pid = *crate::launch::game_pids(&crate::launch::processes(), game).first()?;
    if !anomaly::draws_all() && zero_stays(before, changed, &mut BARE.lock().unwrap_or_else(|e| e.into_inner()), pid) { return Some("Anomaly can't redraw Zero (F) from or to her original look. Start the game again to see the change".into()); }
    textures_left(before, changed).then(|| "The mod's textures can need a new start of the game to change".into())
}
/// The run of the game (its process) in which Zero (F) got a mod while she had none.
static BARE: Mutex<Option<u32>> = Mutex::new(None);
/// Zero (F) goes from one of her mods to another in the running game, but not out of her original look, for the rest of that run, and not
/// back into it (docs/ingame.md, Anomaly).
pub(super) fn zero_stays(before: &[ModEntry], changed: &[ModEntry], bare: &mut Option<u32>, pid: u32) -> bool {
    let now = |b: &ModEntry| changed.iter().find(|c| c.id == b.id).unwrap_or(b).loaded();
    let hers: Vec<&ModEntry> = before.iter().filter(|m| m.character.as_deref() == Some("Zero (F)")).collect();
    if hers.iter().all(|m| m.loaded() == now(m)) { return false; }
    let (was, is) = (hers.iter().any(|m| m.loaded()), hers.iter().any(|m| now(m)));
    if !was { *bare = Some(pid); }
    *bare == Some(pid) || !is
}
pub(super) fn textures_left(before: &[ModEntry], changed: &[ModEntry]) -> bool {
    let turned = |on: bool| changed.iter().filter(|m| m.enabled == on && before.iter().any(|b| b.id == m.id && b.enabled != on)).collect::<Vec<_>>();
    // of a swap only what came: what went is under it
    let on = turned(true);
    let of = if on.is_empty() { turned(false) } else { on };
    of.iter().any(|m| textures_wait(Path::new(&m.path)))
}

/// The names of what two mods both replace, by chunk id: what the list of conflicts says.
pub(crate) fn names_in(dir: &Path) -> Vec<(String, String)> { sets_in(dir).iter().filter(|f| makes_mod(&f.to_string_lossy())).filter_map(|f| read(f)).flat_map(|c| c.names.clone()).collect() }
