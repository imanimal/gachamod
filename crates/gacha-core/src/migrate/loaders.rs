//! Mods of somebody who had no manager: a 3DMigoto loader unpacked somewhere by hand (GIMI, SRMI, ZZMI ...), and a Mods
//! folder without one that is called after its game. Found by what points at them (the programs this Windows account ran,
//! open ones, shortcuts, the games' own folders), then by a short look into the folders people unpack things in. Only
//! reads. XXMI's importers, gachamod's own folders and what another reader has stay out. Owner: MODTOOLS area.

use super::*;
use crate::games::{GameDef, GAMES};
use std::path::Component;
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

/// What their ids start with: each folder is an entry of its own.
pub(super) const ID: &str = "loader-";
/// How long one look may take. The first start waits 2.5 seconds for everything (First.tsx).
const LIMIT: Duration = Duration::from_millis(if cfg!(test) { 60_000 } else { 1_500 });
/// Every game asks at the same moment, so what one look found is good for all of them.
const FRESH: Duration = Duration::from_secs(20);
/// Where nobody unpacks a loader, or where a look has no end.
const NOT_IN: &[&str] = &["windows", "program files", "program files (x86)", "programdata", "users", "perflogs", "recovery", "system volume information", "appdata", "node_modules"];
/// Shared files that old copies of a loader keep in Mods and the ones of today have in their Core.
const STOCK: &[&str] = &["healthbar.ini", "offset.ini", "fixdash.ini", "orfix.ini", "slotfix.ini", "rabbitfx.ini"];

/// What gachamod knows before the look: the folders the games' programs are in, the ones that are XXMI's or its own, and one the
/// player picked.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Known { games: Vec<PathBuf>, managed: Vec<PathBuf>, picked: Option<PathBuf> }

impl Known {
    pub fn of(db: &Db, picked: Option<&Path>) -> Result<Known> {
        let mut k = Known { games: Vec::new(), managed: vec![crate::pack::data_dir_of(db)], picked: picked.map(Path::to_path_buf) };
        for g in GAMES {
            let p = games::paths(db, g.id)?;
            k.managed.extend([p.importer_dir, p.mods_dir].into_iter().flatten().map(PathBuf::from));
            let Some(dir) = p.game_dir.filter(|_| !g.paks()).map(PathBuf::from) else { continue };
            k.games.extend(g.project_in(&dir).map(|d| d.join("Binaries").join("Win64")));
            k.games.push(dir);
        }
        let root = db.setting("xxmi.root")?.filter(|s| !s.is_empty());
        k.managed.extend(crate::xxmi::status_cached(root.as_deref()).into_iter().flat_map(|x| x.importers).filter_map(|i| i.importer_dir).map(PathBuf::from));
        Ok(k)
    }
}

/// One found folder.
#[derive(Debug, Clone)]
struct Folder {
    game: &'static str,
    /// The loader's folder, or the Mods folder that has none.
    at: PathBuf,
    mods: PathBuf,
    loader: bool,
    /// The end of its path, as much as tells it from the others ("Desktop\GIMI").
    name: String,
    note: Option<String>,
}

impl Folder {
    fn of(d: &Path, open: &[PathBuf], games: &[PathBuf], near: &dyn Fn(&Path) -> bool) -> Option<Folder> {
        let folder = |game, mods, loader, note| Folder { game, at: d.to_path_buf(), mods, loader, name: String::new(), note };
        let Ok(ini) = fs::read(d.join("d3dx.ini")) else {
            // the one in a loader's folder is the loader's
            let loose = d.is_dir() && !d.parent().is_some_and(|p| p.join("d3dx.ini").is_file());
            return named(d).filter(|_| loose).map(|g| folder(g.id, d.to_path_buf(), false, None));
        };
        let text = crate::ini::decode(&ini);
        let game = game_of(d, &text)?.id;
        // beside it, or where its settings say
        let told = || launch::ini_get(&text, "Include", "include_recursive").map(|m| d.join(m)).filter(|m| near(m) && m.is_dir() && !m.join("d3dx.ini").is_file());
        let mods = Some(d.join("Mods")).filter(|m| m.is_dir()).or_else(told)?;
        let note = match open.iter().find(|p| p.parent().is_some_and(|x| same_dir(x, d))) {
            Some(p) => Some(format!("{} is open and would load the mods a second time. Close it before you play", stem(p))),
            // the game takes a d3d11.dll in its own folder for Windows'
            None => (games.iter().any(|g| same_dir(g, d)) && d.join("d3d11.dll").is_file())
                .then(|| "This loader also starts with the game by itself. Take d3d11.dll out of the game's folder before you play, so mods load only once".to_string()),
        };
        Some(folder(game, mods, true, note))
    }
    fn id(&self) -> String { format!("{ID}{:08x}", crc32fast::hash(pkey(&self.at).as_bytes())) }
}

/// A loader's own program: "3DMigoto Loader.exe", "WWMI Loader.exe".
fn loads(exe: &str) -> bool { let n = exe.to_lowercase(); n.ends_with(".exe") && (n.contains("loader") || n.contains("migoto")) }

/// The game a loader is for: the one its d3dx.ini waits for. A program nobody knows is some other game's. With none named,
/// the game it lies in, or the importer its folder is called after ("GIMI", "3dmigoto-GIMI-for-playing-mods").
pub(super) fn game_of(d: &Path, text: &str) -> Option<&'static GameDef> {
    let find = |fits: &dyn Fn(&str) -> bool| GAMES.iter().find(|g| !g.paks() && g.exe_names.iter().chain(g.process_names).any(|e| fits(e)));
    if let Some(t) = launch::ini_get(text, "Loader", "target").filter(|t| !t.is_empty()) {
        let exe = t.trim_matches('"').rsplit(['\\', '/']).next().unwrap_or_default().to_string();
        return find(&|e| e.eq_ignore_ascii_case(&exe));
    }
    let name = name_of(d);
    find(&|e| d.join(e).is_file()).or_else(|| GAMES.iter().find(|g| g.xxmi && name.split(|c: char| !c.is_alphanumeric()).any(|w| w.eq_ignore_ascii_case(g.importer))))
}

/// The game of a Mods folder without a loader, by its own name ("ZZZ Mods") or the one of the folder around it ("Genshin Impact\Mods").
pub(super) fn named(d: &Path) -> Option<&'static GameDef> {
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let own = plain(&name_of(d));
    let rest = own.strip_suffix("mods").or_else(|| own.strip_prefix("mods"))?;
    let said = if rest.is_empty() { plain(&name_of(d.parent()?)) } else { rest.to_string() };
    GAMES.iter().find(|g| !g.paks() && std::iter::once(&g.name).chain(g.folder_names).chain([&g.short, &g.importer, &g.id].into_iter().filter(|n| g.xxmi && n.len() > 2)).any(|n| plain(n) == said))
}

/// A folder OneDrive has only online: opening it would fetch what is in it.
#[cfg(windows)]
fn away(e: &fs::DirEntry) -> bool { e.metadata().is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x4_0000 != 0) }
#[cfg(not(windows))]
fn away(_: &fs::DirEntry) -> bool { false }

/// Look through `bases` (a folder and how many folders down), upper folders first, and tell each one that could be a
/// loader's or a Mods folder.
fn walk(bases: Vec<(PathBuf, u32)>, until: Instant, tell: &mpsc::Sender<PathBuf>) {
    // how far down each folder was looked into
    let mut done: HashMap<String, u32> = HashMap::new();
    for (base, down) in bases {
        let mut next = std::collections::VecDeque::from([(base.clone(), down)]);
        while let Some((dir, deep)) = next.pop_front() {
            if Instant::now() >= until { return; }
            if done.get(&pkey(&dir)).is_some_and(|d| *d >= deep) { continue; }
            done.insert(pkey(&dir), deep);
            let all: Vec<fs::DirEntry> = fs::read_dir(&dir).into_iter().flatten().flatten().collect();
            if all.iter().any(|e| e.file_name().eq_ignore_ascii_case("d3dx.ini")) {
                let _ = tell.send(dir.clone());
                // what is in a loader's folder is its own, except when it was unpacked right into the Downloads
                if dir != base { continue; }
            }
            for e in all.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
                let (at, name) = (e.path(), e.file_name().to_string_lossy().to_lowercase());
                if named(&at).is_some() { let _ = tell.send(at.clone()); }
                if deep > 0 && !name.starts_with(['.', '$']) && !NOT_IN.contains(&name.as_str()) && !away(e) { next.push_back((at, deep - 1)); }
            }
        }
    }
}

/// What the shortcuts in `dirs` (each with how deep) open, of the ones that name a loader: a shortcut has its program's path
/// in it as text, and asking Windows about every one of them takes much longer.
fn shortcuts(dirs: &[(PathBuf, usize)]) -> Vec<PathBuf> {
    let says = |b: Vec<u8>| { let t: Vec<u8> = b.into_iter().filter(|c| *c != 0).map(|c| c.to_ascii_lowercase()).collect(); t.windows(6).any(|w| w == b"loader" || w == b"migoto") };
    dirs.iter().flat_map(|(d, deep)| walkdir::WalkDir::new(d).max_depth(*deep).into_iter().flatten()).map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && fs::read(p).is_ok_and(says))
        .filter_map(|p| crate::shortcuts::target(&p)).filter(|p| loads(&name_of(p))).collect()
}

/// Every loader's folder and every Mods folder without one, the surest places first. `before`: what the last look found.
fn look(k: &Known, before: &[Folder]) -> Vec<Folder> {
    let sandbox = crate::sandbox::on();
    // a test sees what its sandbox has, never this PC
    if cfg!(test) && !sandbox { return Vec::new(); }
    let until = Instant::now() + LIMIT;
    let drives = crate::platform::disks();
    // the picked folder can be anywhere, and it can be the Mods folder in the loader's
    let picked: Vec<PathBuf> = k.picked.iter().flat_map(|p| [Some(p.as_path()), p.parent()]).flatten().map(Path::to_path_buf).collect();
    let near = |p: &Path| picked.iter().any(|x| x == p) || k.picked.as_ref().is_some_and(|x| under(&pkey(p), &pkey(x)))
        || (crate::sandbox::allows(p) && (!cfg!(windows) || drives.iter().any(|d| under(&pkey(p), &pkey(d)))));
    let mut homes = if sandbox { Vec::new() } else { crate::shortcuts::user_folders() };
    homes.extend(profile_dir("USERPROFILE").or_else(|| profile_dir("HOME")).into_iter().flat_map(|h| ["Desktop", "Downloads", "Documents"].map(|d| h.join(d))));
    let menus = ["APPDATA", "PROGRAMDATA"].into_iter().filter_map(profile_dir).map(|d| (d.join("Microsoft").join("Windows").join("Start Menu").join("Programs"), 3));
    let mut bases: Vec<(PathBuf, u32)> = k.picked.iter().map(|p| (p.clone(), 2)).chain(homes.iter().map(|h| (h.clone(), 3)))
        .chain(k.games.iter().filter_map(|g| g.parent()).map(|p| (p.to_path_buf(), 1))).collect();
    if !sandbox { bases.extend(drives.iter().map(|d| (d.join("Games"), 3)).chain(drives.iter().map(|d| (d.clone(), 2)))); }
    bases.retain(|(b, _)| near(b));
    // apart, so a drive that doesn't answer holds nothing up
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || walk(bases, until, &tell));

    let links: Vec<(PathBuf, usize)> = homes.iter().map(|h| (h.clone(), 1)).chain(menus).collect();
    let open: Vec<PathBuf> = launch::processes().iter().filter(|p| loads(&p.name)).filter_map(|p| launch::program_of(p.pid)).collect();
    let programs = games::ran(loads).into_iter().chain(open.iter().cloned()).chain(shortcuts(&links));
    let mut dirs: Vec<PathBuf> = picked.iter().cloned().chain(before.iter().map(|f| f.at.clone())).chain(programs.filter_map(|p| p.parent().map(Path::to_path_buf))).chain(k.games.iter().cloned())
        .filter(|d| near(d) && (d.join("d3dx.ini").is_file() || named(d).is_some())).collect();
    while let Some(d) = until.checked_duration_since(Instant::now()).and_then(|left| told.recv_timeout(left).ok()) { dirs.push(d); }

    let managed: Vec<String> = k.managed.iter().map(|m| canon_key(m)).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<Folder> = dirs.iter().filter_map(|d| Folder::of(d, &open, &k.games, &near)).filter(|f| {
        let (at, mods) = (canon_key(&f.at), canon_key(&f.mods));
        // a copy of XXMI that gachamod doesn't know has its settings beside its importers
        !managed.iter().any(|m| under(&at, m) || under(&mods, m)) && !f.at.parent().is_some_and(|p| p.join(crate::xxmi::CONFIG_FILE).is_file()) && seen.insert(mods)
    }).collect();
    // a Mods folder with a loader in it is something else, and one in another is part of that
    let all: Vec<(String, bool)> = out.iter().map(|f| (canon_key(&f.at), f.loader)).collect();
    out.retain(|f| { let at = canon_key(&f.at); f.loader || !all.iter().any(|(o, loader)| *o != at && (under(&at, o) || (*loader && under(o, &at)))) });

    let parts: Vec<Vec<String>> = out.iter().map(|f| f.at.components().filter(|c| *c != Component::RootDir).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()).collect();
    let end = |p: &[String], n: usize| p[p.len().saturating_sub(n)..].join(std::path::MAIN_SEPARATOR_STR);
    for (f, own) in out.iter_mut().zip(&parts) {
        let n = (2..own.len()).find(|n| parts.iter().filter(|p| end(p, *n).eq_ignore_ascii_case(&end(own, *n))).count() == 1);
        f.name = end(own, n.unwrap_or(own.len()));
    }
    out
}

/// What there is now, from the last look while that is fresh. One game looks, and the others wait for it.
fn found(k: &Known) -> Vec<Folder> {
    static LAST: Mutex<Option<(Instant, Known, Vec<Folder>)>> = Mutex::new(None);
    if cfg!(test) { return look(k, &[]); }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, list)) = last.as_ref().filter(|(at, was, _)| at.elapsed() < FRESH && was == k) { return list.clone(); }
    let list = look(k, last.as_ref().map_or(&[][..], |l| &l.2[..]));
    *last = Some((Instant::now(), k.clone(), list.clone()));
    list
}

/// Not a mod: a loader, an example, No Reload Mod Manager's rewritten mods, or shared files the game's loader has itself.
fn no_mod(o: &Outside, mods: &Path, libs: &crate::ini::LintCtx) -> bool {
    let top = library::display_folder(o.rel.split('/').next().unwrap_or_default()).to_lowercase();
    if top.starts_with("example") || crate::nrmm::is_managed_name(&top) || o.dir.join("d3dx.ini").is_file() { return true; }
    let inis: Vec<PathBuf> = walkdir::WalkDir::new(&o.dir).into_iter().flatten().map(|e| e.into_path()).filter(|p| library::is_ini(&name_of(p))).collect();
    let stock = |f: &PathBuf| STOCK.contains(&name_of(f).to_lowercase().as_str()) && (top == "buffervalues" || mods.as_os_str().is_empty() || libs.shipped_copy(f).is_some());
    !inis.is_empty() && inis.iter().all(stock)
}

/// The game's folders, each a source of its own. `others`: what the other readers found. A mod that is in Mods or in an
/// earlier one of them isn't offered again.
pub(super) fn read(env: &Env, others: &[Source]) -> Vec<Source> {
    let mine: Vec<Folder> = found(&env.known).into_iter().filter(|f| f.game == env.game).collect();
    if mine.is_empty() { return Vec::new(); }
    let theirs: Vec<String> = others.iter().flat_map(|s| s.library.iter().chain([&s.place])).map(|p| canon_key(p)).collect();
    let used: Vec<String> = others.iter().flat_map(|s| &s.outside).map(|o| canon_key(&o.dir)).collect();
    let libs = crate::ini::LintCtx::new(env.mods.parent().map(Path::to_path_buf), None, false);
    let mut here = same::Here::new(&library_mods(&env.mods).into_iter().map(|(d, _)| d).collect::<Vec<_>>());
    let mut out = Vec::new();
    for f in mine {
        let at = canon_key(&f.mods);
        if theirs.iter().any(|t| under(&at, t)) || used.iter().any(|u| under(u, &at)) { continue; }
        let mut s = Source::new("", "", &[], &f.at);
        (s.id, s.name) = (f.id(), f.name);
        s.outside = outside_at(&f.mods, 1, &env.game);
        s.outside.retain(|o| !no_mod(o, &env.mods, &libs) && here.twin(&o.dir).is_none());
        here.add(&s.outside.iter().map(|o| o.dir.clone()).collect::<Vec<_>>());
        // nothing loads a Mods folder by itself: its mods were on only when somebody turned others in it off
        let chosen = f.loader || s.outside.iter().any(|o| off_rel(&o.rel));
        for o in &mut s.outside { o.on = chosen && !off_rel(&o.rel); }
        if f.loader {
            let lines = crate::ini::read_user_vars(&f.at).unwrap_or_default();
            let kept = s.outside.iter().map(|o| (vec![Ref::Path(o.dir.clone())], crate::ini::user_vars_in(&lines, &f.at, &o.rel)));
            s.values = kept.filter(|(_, v)| !v.is_empty()).collect();
        }
        s.notes = f.note.into_iter().chain((!chosen).then(|| "Nothing loads the mods in this folder now, so they come in off".to_string())).collect();
        s.library = Some(f.mods);
        out.push(s);
    }
    out
}
