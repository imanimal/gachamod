//! Program mods in the game's folder: what has to be beside the exe (`plan`), and getting there (`Plan::apply`). See code.rs.
use super::*;
use guard::{Item, List, Took, STARTER};

/// One at a time in the games' folders.
static ONE: Mutex<()> = Mutex::new(());

#[derive(Clone)]
struct Mod { id: String, name: String, dir: PathBuf }
/// What a look needs from the database.
#[derive(Clone)]
pub(crate) struct Wants {
    game: String, data: PathBuf, top: PathBuf, win: PathBuf,
    /// Every mod in the library, for the settings to come home to.
    dirs: BTreeMap<String, PathBuf>,
    on: Vec<Mod>,
    with_mods: bool,
    /// What the player said about the loaders. None: nobody asked yet.
    yes: Option<bool>,
    /// The ASI loader may go in: with that yes, or since it comes with something else the player turned on.
    asi_ok: bool,
    /// Another part of gachamod's in the game brings the ASI loader: Silverium, or the loader for `.pak` mods.
    silverium: bool, pak_loader: bool,
    /// Anomaly switches mods in the running game, and turns the game's check of mods off itself.
    anomaly: bool,
    /// The game runs: what it loaded stays until it is closed, with the settings its mods still write.
    running: bool,
}
/// A mod that turns the game's check of mods off itself, by the names of its programs.
fn unlocks(rel: &str) -> bool { let n = low(rel); guard::is_code(rel) && (n.contains("greendamn") || n.contains("bypass")) }
impl Wants {
    /// `all`: the library of this game. `pak_loader`: gachamod's loader for `.pak` mods has something to do.
    pub(crate) fn new(db: &Db, game: &str, top: &Path, project: &Path, all: &[crate::model::ModEntry], with_mods: bool, pak_loader: bool) -> Wants {
        let first = first(db, game);
        let mut on: Vec<Mod> = all.iter().filter(|m| cfg!(windows) && with_mods && m.code && m.loaded()).map(|m| Mod { id: m.id.clone(), name: m.name.clone(), dir: PathBuf::from(&m.path) }).collect();
        on.sort_by_key(|m| first.iter().position(|f| *f == m.id).unwrap_or(usize::MAX));
        Wants {
            game: game.into(), data: crate::pack::data_dir_of(db), top: top.into(), win: super::super::silverium::beside_exe(project), with_mods, on,
            dirs: all.iter().filter(|m| m.code).map(|m| (m.id.clone(), PathBuf::from(&m.path))).collect(),
            yes: answer(db, game), asi_ok: answer(db, game) == Some(true) || super::super::sigcheck::on(db, game), silverium: super::super::silverium::on(db, game), pak_loader, anomaly: game == "nte" && super::super::switches(db, game), running: false,
        }
    }
    pub(crate) fn while_running(self, running: bool) -> Wants { Wants { running, ..self } }
    /// One that is on does: gachamod's own program for that would only get in its way.
    pub(crate) fn unlocks(&self) -> bool { !self.anomaly && self.asi_ok && self.on.iter().any(|m| parts(&m.dir).iter().any(|p| unlocks(&p.rel))) }
    /// Another part of gachamod brings the ASI loader.
    fn lent(&self) -> bool { self.silverium || (self.pak_loader && !self.unlocks()) }
    /// That part is the loader for `.pak` mods, and about to put the same file there: from now on it's the one that takes it out.
    pub(crate) fn hand_over(&self) { loader_out(&self.win, asi_name(self), false); }
}

enum From { File(PathBuf), Bytes(Vec<u8>), /** Of the package of UE4SS. */ Packed }
struct Want { rel: String, from: From, item: Item }
/// What goes into the game's folder.
pub(crate) struct Plan { want: BTreeMap<String, Want>, pub(super) state: State }

fn wide(s: &str) -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() }
fn says(at: &Path, what: &[u8]) -> bool { std::fs::metadata(at).is_ok_and(|m| m.is_file() && m.len() < 40 << 20) && std::fs::read(at).is_ok_and(|b| b.windows(what.len()).any(|w| w == what)) }
/// The program that is there says it is the ASI loader.
fn is_asi_loader(at: &Path) -> bool { says(at, &wide("Ultimate ASI Loader")) }

enum Loader { There, Put(Vec<Want>), /** Somebody else's file is in the way. */ Taken(String), Missing }
fn of_ours(rel: &str, from: From, sha256: String) -> Want { Want { rel: rel.into(), from, item: Item { sha256, code: guard::is_code(rel) || rel == STARTER, ..Default::default() } } }

/// `scripts`: it has to start UE4SS too, which one from before version 10 can't.
fn asi_loader(w: &Wants, l: &List, lent: bool, scripts: bool) -> Loader {
    if lent { return Loader::There; }
    let name = asi_name(w);
    if let Some(theirs) = PROXIES.iter().find(|p| !l.files.contains_key(**p) && is_asi_loader(&w.win.join(p))) {
        return if !scripts || says(&w.win.join(theirs), &wide("\\*.cxx")) { Loader::There } else { Loader::Taken(theirs.to_string()) };
    }
    if w.win.join(name).exists() && !guard::ours(&w.win, l, name) { return Loader::Taken(name.into()); }
    match super::super::sigcheck::loader_bytes(&w.data) { Some(b) => Loader::Put(vec![of_ours(name, From::Bytes(b.clone()), guard::sha(&b))]), None => Loader::Missing }
}
fn asi_name(w: &Wants) -> &'static str { if w.game == "sp" { "winmm.dll" } else { super::super::sigcheck::names(&w.top)[0] } }

/// UE4SS comes with a stand-in for dwmapi.dll that starts it, and so does Anomaly, under the same name. The ASI loader runs a line of text
/// like this one with every start, so UE4SS needs no name of its own beside the exe. UE4SS waits for the thread that loaded it to have a free
/// moment, which it otherwise gets when Windows is done starting the game: here that is the second line.
const START: &str = "// gachamod: starts UE4SS for the mods with a Lua script. This file goes when the last of them is off\r\n\
extern \"C\" void* __stdcall LoadLibraryW(const wchar_t* name);\r\n\
extern \"C\" unsigned long __stdcall SleepEx(unsigned long ms, int alertable);\r\n\
void Init()\r\n{\r\n    if (LoadLibraryW(L\"ue4ss\\\\UE4SS.dll\")) SleepEx(0, 1);\r\n}\r\n";

/// The checked release, as it was packed.
pub(super) fn ue4ss_bytes(data: &Path) -> Option<Vec<u8>> {
    let b = std::fs::read(ue4ss_zip(data)).ok()?;
    // tests bring a small one of their own
    (guard::sha(&b) == UE4SS_SHA || (cfg!(test) && b.ends_with(b"stand-in"))).then_some(b)
}
/// The parts of it a script needs. Its own mods (a cheat console among them) stay out, and so does its stand-in for dwmapi.dll.
fn ue4ss_parts(data: &Path, game: &str) -> Option<Vec<(String, Vec<u8>)>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(ue4ss_bytes(data)?)).ok()?;
    let mut out = Vec::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).ok()?;
        let name = f.name().replace('\\', "/");
        let n = low(&name);
        let to = match n.as_str() {
            "ue4ss/ue4ss.dll" | "ue4ss/ue4ss-settings.ini" => name.clone(),
            "ue4ss/license" => "ue4ss/LICENSE.txt".into(),
            _ if n.starts_with("ue4ss/ue4ss_sdk_backends/") || n.starts_with("ue4ss/mods/shared/uehelpers/") => name.clone(),
            _ => continue,
        };
        if f.is_dir() || f.size() > 64 << 20 || !guard::good(&to) { continue; }
        let mut b = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut b).ok()?;
        // with all its hooks Silver Palace closes for many players (GameBanana 758446). The scripts there need this one only, and the mods that
        // bring UE4SS along turn off the others too
        if n.ends_with("settings.ini") && game == "sp" {
            let t: String = String::from_utf8_lossy(&b).lines().map(|l| match l.split_once('=') {
                Some((k, _)) if k.starts_with("Hook") && k.trim() != "HookEngineTick" => format!("{} = 0\r\n", k.trim()),
                _ => format!("{l}\r\n"),
            }).collect();
            b = t.into_bytes();
        }
        out.push((to, b));
    }
    out.iter().any(|(r, _)| r == UE4SS_DLL).then_some(out)
}
/// The names of those parts with their sha256: the package is unpacked once for as long as gachamod runs.
fn ue4ss_files(data: &Path, game: &str) -> Option<Vec<(String, String)>> {
    type Known = BTreeMap<(PathBuf, String), Vec<(String, String)>>;
    static KNOWN: Mutex<Known> = Mutex::new(BTreeMap::new());
    if !ue4ss_zip(data).is_file() { return None; }
    let key = (data.to_path_buf(), game.to_string());
    if let Some(f) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get(&key) { return Some(f.clone()); }
    let f: Vec<(String, String)> = ue4ss_parts(data, game)?.into_iter().map(|(r, b)| (r, guard::sha(&b))).collect();
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).insert(key, f.clone());
    Some(f)
}
const UE4SS_DLL: &str = "ue4ss/UE4SS.dll";
fn ue4ss(w: &Wants, l: &List) -> Loader {
    let theirs = |rel: &str| w.win.join(rel).is_file() && !l.files.contains_key(rel);
    // an older one that keeps its mods somewhere else
    if theirs("UE4SS.dll") { return Loader::Taken("UE4SS.dll".into()); }
    let starts = says(&w.win.join("dwmapi.dll"), &wide("UE4SS.dll"));
    let starter = || of_ours(STARTER, From::Bytes(START.into()), guard::sha(START.as_bytes()));
    // the player's own, set up by hand. Without what starts it (Anomaly has that name) gachamod does
    if theirs(UE4SS_DLL) { return if starts { Loader::There } else { Loader::Put(vec![starter()]) }; }
    match ue4ss_files(&w.data, &w.game) {
        Some(f) => Loader::Put(f.into_iter().map(|(r, sha)| of_ours(&r, From::Packed, sha)).chain([starter()]).collect()),
        None => Loader::Missing,
    }
}

/// A mod that is on, with what loads it. `starts`: its scripts, and the UE4SS they run on doesn't start by itself.
struct On<'a> { of: &'a Mod, parts: Vec<Part>, asi: bool, scripts: bool, starts: bool }

/// What should be beside the exe, with every clash found. Changes nothing.
pub(crate) fn plan(w: &Wants) -> Plan {
    let mut state = State { yes: w.yes == Some(true), said_no: w.yes == Some(false), ..Default::default() };
    let mut want = BTreeMap::<String, Want>::new();
    let lent = w.lent();
    let l = guard::read(&w.win);
    let brought = if w.on.is_empty() { None } else { known::all(&w.data) };
    let mut mods: Vec<On> = Vec::new();
    for m in &w.on {
        let parts = parts(&m.dir);
        if !parts.iter().any(|p| p.code) { continue; }
        state.dirs.insert(m.id.clone(), m.dir.clone());
        if let Some(p) = parts.iter().find(|p| w.anomaly && unlocks(&p.rel)) { state.clashes.push(clash(m, p, Why::Anomaly, None)); continue; }
        if brought.as_ref().is_some_and(|b| parts.iter().any(|p| p.code && !guard::sha_of(&p.path).is_some_and(|s| b.contains(&s)))) { state.strange.push(Waiting { id: m.id.clone(), name: m.name.clone() }); continue; }
        let scripts = uses_ue4ss(&m.dir, &parts);
        mods.push(On { of: m, asi: parts.iter().any(|p| ext(&p.rel) == "asi"), parts, scripts, starts: scripts });
    }
    if mods.iter().any(|m| m.scripts) && matches!(ue4ss(w, &l), Loader::There) { for m in &mut mods { m.starts = false; } }
    // a mod's own program can have the name the loader needs. Then the others go in
    if !lent && mods.iter().any(|m| m.asi || m.starts) {
        let name = asi_name(w);
        mods.retain(|m| { let own = m.parts.iter().find(|p| p.rel.eq_ignore_ascii_case(name)); state.clashes.extend(own.map(|p| clash(m.of, p, Why::Loader, None))); own.is_none() });
    }
    for (what, scripts) in [("asi", false), ("asi", true), ("ue4ss", true)] {
        let ok = if what == "asi" { w.asi_ok } else { w.yes == Some(true) };
        let needs = |m: &On| if what == "ue4ss" { m.scripts } else if scripts { m.starts } else { m.asi };
        if !mods.iter().any(needs) { continue; }
        let loader = if what == "asi" { asi_loader(w, &l, lent, scripts) } else { ue4ss(w, &l) };
        let file = match loader {
            Loader::There => continue,
            Loader::Put(files) if ok => { want.extend(files.into_iter().map(|f| (low(&f.rel), f))); continue }
            Loader::Taken(file) => Some(file),
            Loader::Put(_) | Loader::Missing => None,
        };
        let (out, rest): (Vec<On>, Vec<On>) = std::mem::take(&mut mods).into_iter().partition(needs);
        mods = rest;
        match file {
            Some(f) => state.clashes.extend(out.iter().map(|m| Clash { id: m.of.id.clone(), name: m.of.name.clone(), file: f.clone(), why: Why::Foreign, other: None })),
            None if ok => if !state.missing.contains(&what) { state.missing.push(what) },
            None => {
                for n in std::iter::once(what).chain(out.iter().any(|m| m.scripts).then_some("ue4ss")) { if !state.needs.contains(&n) { state.needs.push(n); } }
                state.waiting.extend(out.iter().map(|m| Waiting { id: m.of.id.clone(), name: m.of.name.clone() }));
            }
        }
    }
    let mut placed = (false, false);
    for On { of: m, parts, asi, scripts, starts } in &mods {
        let mut mine: Vec<Want> = Vec::new();
        let mut why = None;
        for p in parts {
            let key = low(&p.rel);
            let Some(sha256) = guard::sha_of(&p.path) else { continue };
            if let Some(o) = want.get(&key) {
                if o.item.sha256 == sha256 { continue; }
                why = Some((Why::Mod, w.on.iter().find(|x| x.id == o.item.of).map(|x| x.name.clone()), p));
                break;
            }
            let at = w.win.join(&p.rel);
            // a folder of the game's own, or a program with this name that isn't this one
            let top = p.rel.split('/').next().filter(|_| p.rel.contains('/')).filter(|t| !["ue4ss", "plugins"].contains(&low(t).as_str()));
            let foreign = top.is_some_and(|t| w.win.join(t).exists() && !l.dirs.iter().any(|d| d.eq_ignore_ascii_case(t)))
                || (p.code && at.exists() && !l.files.keys().any(|k| k.eq_ignore_ascii_case(&p.rel) && guard::ours(&w.win, &l, k)) && guard::sha_of(&at).as_ref() != Some(&sha256));
            if foreign { why = Some((Why::Foreign, None, p)); break; }
            mine.push(Want { rel: p.rel.clone(), from: From::File(p.path.clone()), item: Item { sha256, code: p.code, of: m.id.clone(), home: super::super::rel_name(&m.dir, &p.path) } });
        }
        if let Some((why, other, p)) = why { state.clashes.push(clash(m, p, why, other)); continue; }
        // UE4SS starts every script that has this file, whatever its own list says
        for s in mine.iter().filter(|x| on_ue4ss(&x.rel)).filter_map(|x| { let p: Vec<&str> = x.rel.split('/').collect(); (p.len() > 3 && low(p[2]) != "shared").then(|| p[..3].join("/")) }).collect::<BTreeSet<_>>() {
            let rel = format!("{s}/enabled.txt");
            if mine.iter().any(|x| x.rel.eq_ignore_ascii_case(&rel)) { continue; }
            mine.push(Want { rel, from: From::Bytes(Vec::new()), item: Item { sha256: guard::sha(b""), code: false, of: m.id.clone(), home: String::new() } });
        }
        placed = (placed.0 || *asi || *starts, placed.1 || *scripts);
        for x in mine { want.insert(low(&x.rel), x); }
    }
    // a loader only while a mod that needs it goes in
    want.retain(|k, x| !x.item.of.is_empty() || if k == asi_name(w) { placed.0 } else { placed.1 });
    Plan { want, state }
}
fn clash(m: &Mod, p: &Part, why: Why, other: Option<String>) -> Clash { Clash { id: m.id.clone(), name: m.name.clone(), file: names([p.rel.as_str()].into_iter()).pop().unwrap_or_default(), why, other } }

/// A file a mod's program wrote for itself: named like it, or in the folder gachamod made for its script.
fn strays(w: &Wants, l: &List, of: &str) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let known = |rel: &str| l.files.keys().chain(&l.before).any(|k| k.eq_ignore_ascii_case(rel));
    for (rel, _) in l.files.iter().filter(|(_, i)| i.code && i.of == of) {
        let p: Vec<&str> = rel.split('/').collect();
        let script = p.len() > 3 && low(p[0]) == "ue4ss" && low(p[1]) == "mods";
        let (dir, depth) = if script { (p[..3].join("/"), 6) } else { (p[..p.len() - 1].join("/"), 1) };
        if script && !l.dirs.iter().any(|d| *d == dir) { continue; }
        let stem = low(p.last().and_then(|n| n.rsplit_once('.')).map_or("", |(s, _)| s));
        for e in walkdir::WalkDir::new(w.win.join(&dir)).min_depth(1).max_depth(depth).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let name = low(&e.file_name().to_string_lossy());
            let rel = super::super::rel_name(&w.win, e.path());
            if (!script && name.rsplit_once('.').is_none_or(|(s, _)| s != stem)) || known(&rel) || guard::is_code(&name) || out.iter().any(|(r, _)| *r == rel) { continue; }
            if ext(&name) == "log" || guard::good(&rel) { out.push((rel, e.into_path())); }
        }
    }
    // the log of a program that is called like its settings
    let inis = l.files.iter().filter(|(rel, i)| !i.code && i.of == of && ext(rel) == "ini").map(|(rel, _)| format!("{}.log", &rel[..rel.len() - 4]));
    for rel in inis { let at = w.win.join(&rel); if at.is_file() && !known(&rel) && !out.iter().any(|(r, _)| r.eq_ignore_ascii_case(&rel)) { out.push((rel, at)); } }
    out
}

/// The settings in the game the player or the mod changed come into the mod's folder, so they are there for the next time, the next
/// profile and the next version. `going`: this mod is leaving the game, and what its program wrote for itself comes along.
fn fetch(w: &Wants, l: &mut List, going: impl Fn(&str) -> bool) {
    let whole = l.clone();
    for (rel, i) in l.files.iter_mut().filter(|(_, i)| !i.code && !i.home.is_empty()) {
        let (Some(dir), at) = (w.dirs.get(&i.of), w.win.join(rel.as_str())) else { continue };
        if !guard::ours(&w.win, &whole, rel) || std::fs::metadata(&at).is_ok_and(|m| m.len() > 16 << 20) { continue; }
        let Ok(b) = std::fs::read(&at) else { continue };
        let sha = guard::sha(&b);
        if sha == i.sha256 { continue; }
        // the part it is in may have been turned off since, which renames its folder
        let to = parts_in(dir, true).into_iter().find(|p| !p.code && p.rel.eq_ignore_ascii_case(rel)).map(|p| p.path).unwrap_or_else(|| dir.join(&i.home));
        if to.parent().is_some_and(Path::is_dir) && crate::xxmi::write_atomic(&to, &b).is_ok() { i.sha256 = sha; }
    }
    let gone: BTreeSet<&String> = whole.files.values().filter(|i| i.code && !i.of.is_empty() && going(&i.of)).map(|i| &i.of).collect();
    for of in gone {
        for (rel, at) in strays(w, &whole, of) {
            let there = ext(&rel) == "log" || w.dirs.get(of).and_then(|d| win_folders(d, true).into_iter().next()).is_some_and(|win| {
                let to = rel.split('/').fold(win, |p, c| p.join(c));
                to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::copy(&at, &to).is_ok()
            });
            // the running game still writes there
            if there && !w.running { let _ = std::fs::remove_file(at); }
        }
    }
}
/// Only that, for mods about to be replaced or removed (`leaving`, by their ids), or before a reset.
pub(crate) fn home(w: &Wants, leaving: &[String]) {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut l = guard::read(&w.win);
    if l.files.is_empty() { return; }
    fetch(w, &mut l, |of| leaving.iter().any(|x| x == of));
    let _ = guard::save(&w.win, &l);
}

/// What `apply` did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Done { pub added: u32, pub removed: u32, pub busy: u32 }

impl Plan {
    /// Bring the folder beside the exe in step: exactly these files, and everything somebody else has there.
    pub(crate) fn apply(self, w: &Wants) -> Result<Done> {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut done = Done::default();
        // a start without mods says nothing about them
        if w.with_mods { seen(&w.game, self.state.clone()); }
        // the game was moved, or has another copy: what is in the one before goes. The other game's folder isn't this one's business
        let same_game = |d: &Path| crate::games::def(&w.game).is_some_and(|g| g.process_names.iter().any(|e| d.join(e).is_file()));
        for old in guard::places(&w.data).iter().filter(|p| **p != w.win && same_game(p)) {
            let mut l = guard::read(old);
            fetch(&Wants { win: old.clone(), dirs: w.dirs.clone(), on: Vec::new(), data: w.data.clone(), top: w.top.clone(), game: w.game.clone(), ..*w }, &mut l, |_| true);
            let _ = guard::save(old, &l);
            done.busy += guard::clear(old);
        }
        let mut l = guard::read(&w.win);
        if (self.want.is_empty() && l == List::default()) || !w.win.is_dir() { return Ok(done); }
        if !guard::good_folder(&w.win) { return Err(Error::Invalid("The game's folder is a link gachamod doesn't follow, so mods with a program can't go in".into())); }
        let going = |of: &str| !w.running && !self.want.values().any(|x| x.item.of == of);
        fetch(w, &mut l, going);
        guard::save(&w.win, &l)?;

        // out: what isn't wanted anymore, and programs of another version
        let whole = l.clone();
        let mut held = BTreeSet::new();
        for (rel, i) in &whole.files {
            let new = self.want.get(&low(rel));
            if new.is_some_and(|n| !n.item.code || n.item.sha256 == i.sha256) { continue; }
            // what is gone already comes off the list
            match if w.running && w.win.join(rel).exists() { Took::Held } else { guard::take(&w.win, &whole, rel) } {
                Took::Held => { done.busy += 1; held.insert(low(rel)); }
                t => { l.files.remove(rel); if t == Took::Out { done.removed += 1; } }
            }
        }
        guard::save(&w.win, &l)?;

        // in. A mod that has a part of its version before in the game waits with all of the new one
        let half: BTreeSet<&String> = whole.files.iter().filter(|(r, i)| held.contains(&low(r)) && !i.of.is_empty()).map(|(_, i)| &i.of).collect();
        let mut packed: Option<Vec<(String, Vec<u8>)>> = None;
        for (key, x) in &self.want {
            if held.contains(key) || half.contains(&x.item.of) { continue; }
            let was = l.files.iter().find(|(r, _)| r.eq_ignore_ascii_case(&x.rel)).map(|(r, i)| (r.clone(), i.clone()));
            let at = w.win.join(&x.rel);
            let there = at.is_file();
            let was_ours = was.as_ref().is_some_and(|(rel, _)| there && guard::ours(&w.win, &l, rel));
            if let (true, Some((_, i)), From::Packed) = (was_ours, &was, &x.from) { if i.sha256 == x.item.sha256 || !x.item.code { continue; } }
            let b = match &x.from {
                From::Bytes(b) => b.clone(),
                From::File(p) => std::fs::read(p)?,
                From::Packed => {
                    if packed.is_none() { packed = ue4ss_parts(&w.data, &w.game); }
                    packed.iter().flatten().find(|(r, _)| *r == x.rel).map(|(_, b)| b.clone()).ok_or_else(|| Error::NotSetUp("The loader's files aren't here anymore. An antivirus may have taken them".into()))?
                }
            };
            // read once and checked: what goes in is what the yes was for. Settings may have come home from the game since
            let item = Item { sha256: guard::sha(&b), ..x.item.clone() };
            if item.code && item.sha256 != x.item.sha256 { return Err(Error::Invalid(format!("{} changed while gachamod copied it, so it didn't go into the game", x.rel))); }
            match &was {
                Some((rel, i)) if was_ours => {
                    // the loader's settings are the player's once they are there
                    if i.sha256 == item.sha256 || item.home.is_empty() { l.files.insert(rel.clone(), Item { sha256: i.sha256.clone(), ..item }); continue; }
                }
                // settings somebody else left there are what the mod reads, and stay. The very same ones came in with the mod the player put there by hand
                _ if there && !item.code && guard::sha_of(&at).as_ref() != Some(&item.sha256) => { if let Some((rel, _)) = &was { l.files.remove(rel); } continue; }
                _ => {}
            }
            if let Some((rel, _)) = was.filter(|(r, _)| *r != x.rel) { l.files.remove(&rel); }
            // on the list first: if gachamod is closed in between, it still knows the file is its own
            if item.code && !l.files.keys().any(|k| k.eq_ignore_ascii_case(&x.rel)) {
                let stem = low(x.rel.rsplit('/').next().unwrap_or_default());
                let stem = stem.rsplit_once('.').map_or(stem.as_str(), |(s, _)| s).to_string();
                for e in at.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    let rel = super::super::rel_name(&w.win, &e.path());
                    if low(&n).rsplit_once('.').is_some_and(|(s, _)| s == stem) && !l.files.contains_key(&rel) && !l.before.contains(&rel) { l.before.push(rel); }
                }
            }
            let same = there && guard::sha_of(&at).as_ref() == Some(&item.sha256);
            l.files.insert(x.rel.clone(), item);
            note(w)?;
            guard::save(&w.win, &l)?;
            if same {
                // and so did its script's folder, which goes with it once nothing is in there
                let p: Vec<&str> = x.rel.split('/').collect();
                if on_ue4ss(&x.rel) && !x.item.of.is_empty() && p.len() > 3 && low(p[2]) != "shared" {
                    for d in (3..p.len()).map(|n| p[..n].join("/")) { if !l.dirs.contains(&d) { l.dirs.push(d); } }
                }
                continue;
            }
            guard::put(&w.win, &mut l, &x.rel, &b)?;
            done.added += 1;
        }
        // UE4SS writes these beside itself
        if !l.files.contains_key(UE4SS_DLL) && l.dirs.iter().any(|d| d == "ue4ss") {
            for n in ["UE4SS.log", "imgui.ini"] { let _ = std::fs::remove_file(w.win.join("ue4ss").join(n)); }
            let _ = std::fs::remove_dir_all(w.win.join("ue4ss").join("cache"));
        }
        guard::tidy(&w.win, &mut l);
        if l.files.is_empty() { l = List::default(); }
        guard::save(&w.win, &l)?;
        if l.files.is_empty() {
            let mut all = guard::places(&w.data);
            all.retain(|p| *p != w.win && p.join(guard::LIST).is_file());
            let _ = write_places(&w.data, &all);
        }
        Ok(done)
    }
}
/// For the uninstaller, and for when the game moves.
fn note(w: &Wants) -> std::io::Result<()> {
    let mut all = guard::places(&w.data);
    if all.contains(&w.win) { return Ok(()); }
    all.push(w.win.clone());
    write_places(&w.data, &all)
}
fn write_places(data: &Path, all: &[PathBuf]) -> std::io::Result<()> {
    let at = data.join(guard::PLACES);
    if all.is_empty() { return std::fs::remove_file(at).or(Ok(())); }
    if let Some(d) = at.parent() { std::fs::create_dir_all(d)?; }
    std::fs::write(at, all.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"))
}
/// gachamod's ASI loader leaves this folder: `delete` the file, or only the list's line when another part of gachamod uses the same one.
pub(crate) fn loader_out(win: &Path, name: &str, delete: bool) {
    let mut l = guard::read(win);
    if !l.files.get(name).is_some_and(|i| i.of.is_empty()) { return; }
    if delete && guard::take(win, &l, name) == Took::Held { return; }
    l.files.remove(name);
    let _ = guard::save(win, &l);
}

/// Puts the files back while a launcher gets the game going: some clear out what they don't know before the start.
pub struct Keeper { w: Wants, files: Vec<String> }
impl Keeper {
    pub fn look(&self) {
        if self.files.iter().all(|f| self.w.win.join(f).exists()) { return; }
        let back = plan(&self.w).apply(&self.w);
        crate::logs::info(format!("{}: files of mods with a program were gone from the game's folder before it started. Put back: {}", self.w.game, back.is_ok()));
    }
    /// None: no such mod is in the game.
    pub(crate) fn new(w: Wants) -> Option<Keeper> {
        let files: Vec<String> = guard::read(&w.win).files.into_keys().collect();
        (!files.is_empty()).then_some(Keeper { w, files })
    }
}
