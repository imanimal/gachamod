//! Program mods: mods of the Unreal games that bring a program (`.asi`, `.dll`) or a script (`.lua`) the game runs, alone or beside
//! `.pak` sets. Owner: LIBRARY area. Which there are, what loads them and what was decided: program-mods.md in the private notes.
//!
//! - In the library such a mod keeps what goes beside the game's exe in a folder `Win64`, laid out as it is there (`shape`, at the
//!   install). Turning parts, profiles, trash and updates then work as for every other mod.
//! - While it is on, `place.rs` copies those files into the game's `Binaries\Win64`, with what loads them: Ultimate ASI Loader for
//!   `.asi`, and for `.lua` UE4SS, which the same loader starts. Both are from their authors' releases, pinned by hash, and never a
//!   second one of either goes in.
//! - The loaders go in after one yes for the game (`set`). A mod whose loader is in the game already needs none.
//! - `guard.rs` has the only names that are ever touched. A mod's `.exe`, `.bat` and the like stay in the mod's folder and never run.
use crate::db::{Db, Shared};
use crate::error::{Error, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub mod guard;
mod known;
mod place;
pub mod settings;
pub use place::Keeper;
pub(super) use place::{home, loader_out, plan, Wants};

/// The folder in a mod for what goes beside the game's exe.
pub(crate) const WIN: &str = "Win64";
/// The setting with the player's yes to the loaders in this game ("1"), or their no ("0").
pub fn setting(game: &str) -> String { format!("{game}.programs") }
/// Which mod wins a file two of them bring.
fn first_key(game: &str) -> String { format!("{game}.programsFirst") }

/// Libraries of Windows a game loads from beside its exe when a file has that name. In an archive with an `.asi` it is the loader.
const PROXIES: &[&str] = &["winmm.dll", "version.dll", "dsound.dll", "dinput8.dll", "dwmapi.dll", "winhttp.dll", "wininet.dll", "dbghelp.dll", "xinput1_3.dll", "xinput1_4.dll", "xinput9_1_0.dll", "dxgi.dll", "d3d9.dll", "d3d11.dll", "d3d12.dll", "bink2w64.dll"];
/// Programs a mod may bring that gachamod never runs or puts into a game.
const RUNS: &[&str] = &["exe", "com", "scr", "msi", "bat", "cmd", "ps1", "vbs", "js", "wsf", "hta", "jar", "ahk", "reg", "lnk", "py", "pyw", "sh"];
/// What UE4SS brings itself, in its `Mods` folder.
const UE4SS_OWN: &[&str] = &["actordumpermod", "bpml_genericfunctions", "bpmodloadermod", "cheatmanagerenablermod", "consolecommandsmod", "consoleenablermod", "keybinds", "linetracemod", "splitscreenmod", "jsbluaprofilermod", "kismetdebuggermod", "eventviewermod"];

fn ext(name: &str) -> String { super::ext(name) }
fn low(s: &str) -> String { s.to_ascii_lowercase() }

// ── what a mod brings ──

/// A file that goes beside the game's exe.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Part { /** From `Binaries\Win64`, with "/". */ pub rel: String, pub path: PathBuf, pub code: bool }

/// Every `Win64` folder in a mod's folder, with the parts that are off left out unless `all`.
fn win_folders(dir: &Path, all: bool) -> Vec<PathBuf> {
    let on = |e: &walkdir::DirEntry| e.depth() == 0 || all || !crate::library::is_disabled_name(&e.file_name().to_string_lossy());
    let mut out: Vec<PathBuf> = Vec::new();
    for e in walkdir::WalkDir::new(dir).max_depth(8).sort_by_file_name().into_iter().filter_entry(on).flatten() {
        if e.depth() > 0 && e.file_type().is_dir() && e.file_name().eq_ignore_ascii_case(WIN) && !out.iter().any(|o| e.path().starts_with(o)) { out.push(e.into_path()); }
    }
    out
}
fn parts_in(dir: &Path, all: bool) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    for w in win_folders(dir, all) {
        for e in walkdir::WalkDir::new(&w).max_depth(8).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let rel = super::rel_name(&w, e.path());
            if guard::good(&rel) { out.push(Part { code: guard::is_code(&rel), rel, path: e.into_path() }); }
        }
    }
    out
}
pub(crate) fn parts(dir: &Path) -> Vec<Part> { parts_in(dir, false) }
/// It brings a program or script, on or off.
pub(crate) fn brings(dir: &Path) -> bool { parts_in(dir, true).iter().any(|p| p.code) }
/// The folder itself has something for beside the exe that runs.
pub(crate) fn holds(dir: &Path) -> bool {
    let w = dir.join(WIN);
    w.is_dir() && walkdir::WalkDir::new(&w).max_depth(8).into_iter().flatten().any(|e| e.file_type().is_file() && guard::good(&super::rel_name(&w, e.path())) && guard::is_code(&e.file_name().to_string_lossy()))
}
/// What tells two mods apart that bring the same program: its place beside the exe. `rel`: a path in a mod's folder.
pub(crate) fn id_of(rel: &str) -> Option<String> {
    let at = rel.split('/').position(|p| p.eq_ignore_ascii_case(WIN))?;
    let rest: Vec<&str> = rel.split('/').skip(at + 1).collect();
    (!rest.is_empty() && guard::is_code(rel) && guard::good(&rest.join("/"))).then(|| format!("win64/{}", low(&rest.join("/"))))
}
/// A folder that was read already has a program for beside the exe, on or off.
pub(crate) fn in_listing(here: &crate::library::Listing) -> bool {
    let mut found = false;
    here.files(10, &|_| true, &mut |rel, _, s| found = found || (guard::is_code(&s.name) && id_of(&rel).is_some()));
    found
}
/// Before `shape`: an archive's files have something that runs in the game.
pub(crate) fn may_be(staging: &Path) -> bool {
    walkdir::WalkDir::new(staging).max_depth(14).into_iter().flatten().any(|e| e.file_type().is_file() && { let n = low(&e.file_name().to_string_lossy()); guard::is_code(n.strip_suffix(".disabled").unwrap_or(&n)) })
}
/// The names to show for a mod's programs: the last part, a script by its folder.
pub(crate) fn names<'a>(rels: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rels {
        let p: Vec<&str> = r.split('/').collect();
        let n = match p.as_slice() { [u, m, name, .., f] if u.eq_ignore_ascii_case("ue4ss") && m.eq_ignore_ascii_case("mods") => format!("{name}/{f}"), _ => p.last().copied().unwrap_or_default().to_string() };
        if !out.contains(&n) { out.push(n); }
    }
    out
}

// ── an archive comes into shape ──

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Shaped { pub notes: Vec<String>, /** Why nothing of it can go in. */ pub left: Option<String> }

/// Beside a mod's `Win64`: its program uses UE4SS.
const WITH_UE4SS: &str = ".gachamod-ue4ss";
/// A script or program that UE4SS loads. `rel`: from `Win64`.
fn on_ue4ss(rel: &str) -> bool { guard::is_code(rel) && low(rel).starts_with("ue4ss/mods/") }
fn uses_ue4ss(dir: &Path, parts: &[Part]) -> bool { parts.iter().any(|p| on_ue4ss(&p.rel)) || win_folders(dir, false).iter().any(|w| w.with_file_name(WITH_UE4SS).is_file()) }

/// Folders of the game a packer put around the files.
const AROUND: &[&str] = &["binaries", "ht", "windowsnoeditor", "client", "silverpalace", "silver palace", "neverness to everness"];
fn readme(name: &str) -> bool {
    let n = low(name);
    ["md", "url", "html", "htm", "rtf", "pdf", "docx", "log"].contains(&ext(&n).as_str()) || (ext(&n) == "txt" && ["readme", "read me", "read-me", "license", "licence", "changelog", "credits", "notice", "third-party", "third party", "install", "how to", "sha256", "package_info", "ue4ss_source", "说明", "使用", "安装", "更新"].iter().any(|k| n.contains(k)))
}
/// Belongs beside a program that lies loose in an archive: its settings, not the page's picture or an app's note about the mod.
fn loose_data(name: &str, stems: &BTreeSet<String>) -> bool {
    let n = low(name);
    if readme(&n) || n == "mod.json" || n.starts_with("preview.") { return false; }
    let named = stems.contains(n.rsplit_once('.').map_or(n.as_str(), |(s, _)| s));
    guard::good(name) && !guard::is_code(name) && (named || !["txt", "png", "jpg", "dds"].contains(&ext(&n).as_str()))
}

/// A mod with a program somebody dropped into Mods as its author packed it, by itself or in a character's folder.
pub(crate) fn shape_new(mods: &Path) {
    let dirs = |d: &Path| -> Vec<PathBuf> { std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect() };
    let known = |d: &Path| d.join(crate::model::SIDECAR_FILE).is_file();
    // a folder of a script, or one with the program itself in it
    let new = |d: &Path| !known(d) && !holds(d) && (["Scripts/main.lua", "dlls/main.dll"].iter().any(|f| d.join(f).is_file())
        || std::fs::read_dir(d).is_ok_and(|l| l.flatten().any(|e| ["asi", "lua"].contains(&ext(&e.file_name().to_string_lossy()).as_str()))));
    for d in dirs(mods) {
        let inside = if new(&d) || known(&d) || holds(&d) { Vec::new() } else { dirs(&d) };
        for m in std::iter::once(d).chain(inside).filter(|d| new(d)) { keep_shape(&m, crate::library::display_folder(&m.file_name().unwrap_or_default().to_string_lossy())); }
    }
}
/// The programs in there a player starts themself, without the ones that only copy the mod into the game or out of it.
pub(crate) fn tools(staging: &Path) -> Vec<String> {
    let copies = |n: &str| ["install", "setup", "restore", "verify", "detect", "remove", "build", "native"].iter().any(|w| n.contains(w));
    let mut out: Vec<String> = walkdir::WalkDir::new(staging).max_depth(16).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| RUNS.contains(&ext(n).as_str()) && !copies(&low(n))).collect();
    out.sort();
    out.dedup();
    out
}
/// The folder for a script that came without one: the name of the mod without what follows it, in letters every script can open files with.
fn folder_name(name: &str) -> String {
    let n: String = name.split([':', '|', '(', '[', '\u{2013}', '\u{2014}']).next().unwrap_or_default().split(" - ").next().unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if n.is_empty() { "Script".into() } else { n }
}

struct Found { path: PathBuf, parts: Vec<String> }
impl Found {
    fn name(&self) -> &str { self.parts.last().map(String::as_str).unwrap_or_default() }
    fn dir(&self) -> &[String] { &self.parts[..self.parts.len() - 1] }
}

/// Bring an unpacked archive's programs and scripts into the shape the library keeps them in: `<mod>/Win64/<as in the game>`. The
/// loaders that came along and programs that would run by themselves are left out. `name`: the mod's, for a script without a folder.
pub(crate) fn shape(staging: &Path, name: &str) -> Result<Shaped> { shape_as(staging, folder_name(name), true) }
/// The same for a folder from another manager or one dropped into Mods, which can be the only one there is: nothing in it is deleted.
/// `name`: what the script's folder is called, when it is this one.
pub(crate) fn keep_shape(dir: &Path, name: &str) {
    if let Err(e) = shape_as(dir, name.to_string(), false) { crate::logs::warn(format!("couldn't bring a program mod into shape: {e}")); }
}
fn shape_as(staging: &Path, own_name: String, delete: bool) -> Result<Shaped> {
    let drop = |p: &Path| if delete { let _ = std::fs::remove_file(p); };
    let mut out = Shaped::default();
    if !may_be(staging) { return Ok(out); }
    let mut files: Vec<Found> = Vec::new();
    for e in walkdir::WalkDir::new(staging).max_depth(16).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let (mut path, own) = (e.path().to_path_buf(), e.file_name().to_string_lossy().into_owned());
        // Aurora Launcher turns one off by its name
        if let Some(on) = own.len().checked_sub(9).filter(|c| own.is_char_boundary(*c) && own[*c..].eq_ignore_ascii_case(".disabled")).map(|c| own[..c].to_string()).filter(|n| guard::is_code(n)) {
            let to = path.with_file_name(on);
            if !to.exists() && std::fs::rename(&path, &to).is_ok() { path = to; }
        }
        let rel = super::rel_name(staging, &path);
        if rel.split('/').any(|p| p.starts_with(".gachamod")) { continue; }
        files.push(Found { parts: rel.split('/').map(str::to_string).collect(), path });
    }
    // a mod's own programs stay in its folder: some are the settings of the mod
    files.retain(|f| !RUNS.contains(&ext(f.name()).as_str()));
    let tools = tools(staging);
    let key = |p: &[String]| p.iter().map(|x| low(x)).collect::<Vec<_>>().join("/");
    let is = |f: &Found, e: &str| ext(f.name()) == e;
    // a folder is a script mod of UE4SS's when its Scripts folder has a main.lua, or its dlls folder a main.dll
    let script_mods: BTreeSet<String> = files.iter().filter(|f| f.parts.len() >= 2 && { let (n, d) = (low(f.name()), low(&f.parts[f.parts.len() - 2])); (n == "main.lua" && d == "scripts") || (n == "main.dll" && d == "dlls") })
        .map(|f| key(&f.parts[..f.parts.len() - 2])).collect();
    let in_ue4ss = |f: &Found| f.parts.iter().any(|p| p.eq_ignore_ascii_case("ue4ss"));
    let asis = files.iter().any(|f| is(f, "asi") && !in_ue4ss(f));
    let scripts = !script_mods.is_empty() || files.iter().any(|f| is(f, "lua"));
    let (mut loader, mut packed_ue4ss) = (false, false);
    // what gachamod brings itself
    files.retain(|f| {
        let n = low(f.name());
        let theirs = (PROXIES.contains(&n.as_str()) && ((asis && !in_ue4ss(f)) || (n == "dwmapi.dll" && scripts))) || ["ue4ss.dll", "ue4ss-settings.ini", "universalsigbypasser.asi", "everlight.asi"].contains(&n.as_str());
        let path: Vec<String> = f.parts.iter().map(|p| low(p)).collect();
        // before version 4 its `Mods` lay beside the exe
        let inside = path.iter().position(|p| p == "ue4ss").map(|i| i + 1);
        let rest = &path[inside.or(path.iter().position(|p| p == "mods")).unwrap_or(path.len())..];
        let own = match rest {
            [] => false,
            [m, x, ..] if m == "mods" => UE4SS_OWN.contains(&x.as_str()) || ["mods.txt", "mods.json"].contains(&x.as_str()) || (x == "shared" && rest.get(2).is_some_and(|s| ["uehelpers", "types.lua", "jsbprofiler"].contains(&s.as_str()))),
            _ => inside.is_some(),
        };
        if theirs || own { loader |= theirs; packed_ue4ss |= n == "ue4ss.dll"; drop(&f.path); }
        !(theirs || own)
    });
    let dirs_with = |ok: &dyn Fn(&Found) -> bool| -> BTreeMap<String, BTreeSet<String>> {
        let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for f in files.iter().filter(|f| ok(f)) { m.entry(key(f.dir())).or_default().insert(low(f.name()).rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_default()); }
        m
    };
    let asi_dirs = dirs_with(&|f| is(f, "asi"));
    let proxy_dirs = dirs_with(&|f| PROXIES.contains(&low(f.name()).as_str()));
    let lua_dirs = dirs_with(&|f| is(f, "lua"));

    // where each file goes: the folder its `Win64` is made in, and its place there
    let place = |f: &Found| -> Option<(Vec<String>, Vec<String>)> {
        let p = &f.parts;
        let at = |n: &str| p[..p.len() - 1].iter().position(|x| x.eq_ignore_ascii_case(n));
        let base = |mut i: usize| { while i > 0 && AROUND.contains(&low(&p[i - 1]).as_str()) { i -= 1; } p[..i].to_vec() };
        if let Some(i) = at(WIN) { return (!readme(f.name())).then(|| (base(i), p[i + 1..].to_vec())); }
        if let Some(i) = at("ue4ss") { return (!readme(f.name())).then(|| (base(i), p[i..].to_vec())); }
        let ue = |folder: &str, rest: &[String]| ["ue4ss".to_string(), "Mods".into(), folder.to_string()].into_iter().chain(rest.iter().cloned()).collect::<Vec<_>>();
        if let Some(i) = (0..p.len()).find(|i| script_mods.contains(&key(&p[..*i]))) {
            if readme(f.name()) { return None; }
            return Some(if i == 0 { (Vec::new(), ue(&own_name, p)) } else { (p[..i - 1].to_vec(), ue(&p[i - 1], &p[i..])) });
        }
        let d = key(f.dir());
        let beside = |stems: &BTreeSet<String>| guard::is_code(f.name()) && !is(f, "lua") || loose_data(f.name(), stems);
        if let Some(stems) = asi_dirs.get(&d) {
            if !beside(stems) { return None; }
            let sub = f.dir().last().filter(|x| ["plugins", "scripts"].contains(&low(x).as_str()));
            return Some(match sub { Some(_) => (f.dir()[..f.dir().len() - 1].to_vec(), vec!["plugins".into(), f.name().into()]), None => (f.dir().to_vec(), vec![f.name().into()]) });
        }
        if let Some(stems) = proxy_dirs.get(&d) { if beside(stems) { return Some((f.dir().to_vec(), vec![f.name().into()])); } }
        // a script that isn't in a folder of its own
        let luas = lua_dirs.get(&d)?;
        if !is(f, "lua") && !loose_data(f.name(), luas) { return None; }
        let folder = if luas.len() == 1 && !luas.contains("main") { luas.iter().next().cloned().unwrap_or_default() } else { own_name.clone() };
        let to = if is(f, "lua") && luas.len() == 1 { "main.lua".to_string() } else { f.name().into() };
        if luas.len() > 1 && !luas.contains("main") { return None; }
        Some((f.dir().to_vec(), ue(&folder, &["Scripts".into(), to])))
    };
    let mut bases: BTreeMap<Vec<String>, Vec<(String, PathBuf)>> = BTreeMap::new();
    let mut alone: Vec<String> = Vec::new();
    for f in &files {
        let to = place(f).map(|(b, r)| (b, r.join("/")));
        match to {
            Some((b, r)) if guard::good(&r) => bases.entry(b).or_default().push((r, f.path.clone())),
            _ if guard::is_code(f.name()) => alone.push(f.name().to_string()),
            _ => {}
        }
    }
    // settings without a program beside them are no reason for a folder of their own
    bases.retain(|_, v| v.iter().any(|(r, _)| guard::is_code(r)));
    let sets: Vec<Vec<String>> = files.iter().filter(|f| super::makes_mod(super::off_name(f.name()).unwrap_or(f.name()))).map(|f| f.dir().to_vec()).collect();
    if bases.is_empty() {
        alone.sort();
        alone.dedup();
        if sets.is_empty() && (loader || !alone.is_empty()) {
            out.left = Some(if alone.is_empty() { "This is a mod loader, not a mod. gachamod sets one up when a mod needs it".into() }
                else { format!("Nothing in the game loads {} by itself. The mod's page says how to use it", crate::ini::oxford(&alone, 3)) });
        }
        return Ok(out);
    }
    // the same program in several folders: versions of one mod to pick from. Anything else is one mod
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for v in bases.values() { for r in v.iter().filter(|(r, _)| guard::is_code(r)).map(|(r, _)| low(r)).collect::<BTreeSet<_>>() { *seen.entry(r).or_default() += 1; } }
    let versions = seen.values().any(|n| *n > 1);
    let common = |a: &[String], b: &[String]| a.iter().zip(b).take_while(|(x, y)| x == y).map(|(x, _)| x.clone()).collect::<Vec<_>>();
    let all = || { let mut i = bases.keys(); let first = i.next().cloned().unwrap_or_default(); i.chain(&sets).fold(first, |a, b| common(&a, b)) };
    let one = (!versions).then(all);
    let outer: BTreeSet<Vec<String>> = bases.keys().filter(|b| bases.keys().any(|o| o.len() > b.len() && o.starts_with(b))).cloned().collect();
    for (base, list) in &bases {
        // the one that lies around the others would swallow them
        let own = [base.as_slice(), &["Standard".to_string()]].concat();
        let base = one.as_ref().unwrap_or(if outer.contains(base) { &own } else { base });
        let win = base.iter().fold(staging.to_path_buf(), |p, c| p.join(c)).join(WIN);
        for (rel, from) in list {
            let to = rel.split('/').fold(win.clone(), |p, c| p.join(c));
            if to == *from || to.exists() { continue; }
            if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
            std::fs::rename(from, &to)?;
        }
        // a program that came with UE4SS uses it, also without a script of its own to say so
        if packed_ue4ss && !list.iter().any(|(r, _)| on_ue4ss(r)) { std::fs::write(win.with_file_name(WITH_UE4SS), b"")?; }
    }
    for e in walkdir::WalkDir::new(staging).min_depth(1).contents_first(true).into_iter().flatten().filter(|e| e.file_type().is_dir()) { let _ = std::fs::remove_dir(e.path()); }
    // Wine loads such files only when it's told to for each game, which nobody here could try
    if !cfg!(windows) {
        let line = "gachamod can't put a mod's program into a game on Linux yet. The mod's page says how to do it by hand".to_string();
        if sets.is_empty() { out.left = Some(line); return Ok(out); }
        out.notes.push(line);
    }
    if !tools.is_empty() { out.notes.push(format!("The mod also has a program to start yourself: {}. You find it in the mod's folder", crate::ini::oxford(&tools, 2))); }
    // a script that keeps its pictures in the player's Documents, packed with them
    let docs = |f: &&Found| f.parts.iter().position(|p| p.eq_ignore_ascii_case("documents")).filter(|i| f.parts.len() > i + 2).map(|i| f.parts[i + 1].clone());
    if let Some(d) = files.iter().find_map(|f| docs(&f)) { out.notes.push(format!("The mod reads the folder {d} from your Documents. Copy it there from the mod's folder")); }
    Ok(out)
}

// ── programs other managers and the player put somewhere ──

/// A program for the game that lies by itself, on or turned off by Aurora Launcher, or the folder of a script where UE4SS has them.
pub(crate) fn is_program(f: &Path) -> bool { is_script(f) || settings::known_at(f).is_some() || { let n = low(&f.to_string_lossy()); f.is_file() && ext(n.strip_suffix(".disabled").unwrap_or(&n)) == "asi" } }
fn is_script(f: &Path) -> bool { f.is_dir() && f.ancestors().skip(1).zip(["mods", "ue4ss"]).all(|(d, n)| d.file_name().is_some_and(|x| x.eq_ignore_ascii_case(n))) }
/// The `.asi` files lying in these folders, each a mod of its own.
pub(crate) fn lying_in(dirs: &[PathBuf]) -> Vec<super::Lying> {
    let mut out: Vec<super::Lying> = Vec::new();
    for f in dirs.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).map(|e| e.path()).filter(|p| p.is_file() && is_program(p) && settings::known_at(p).is_none()) {
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let on = !low(&name).ends_with(".disabled");
        let own = if on { name } else { name[..name.len() - 9].to_string() };
        // a loader isn't a mod
        if !guard::good(&own) || low(&own).contains("bypass") || out.iter().any(|l| low(&l.rel) == low(&own[..own.len() - 4])) { continue; }
        out.push(super::Lying { at: f, rel: own[..own.len() - 4].to_string(), on });
    }
    out.sort_by_key(|l| low(&l.rel));
    out
}
/// Programs and scripts beside a game's exe that gachamod didn't put there.
pub(crate) fn by_hand(project: &Path) -> Vec<super::Lying> {
    let win = super::silverium::beside_exe(project);
    let ours = guard::read(&win);
    let known = |p: &Path| { let r = super::rel_name(&win, p); ours.files.keys().any(|k| k.eq_ignore_ascii_case(&r) || low(k).starts_with(&format!("{}/", low(&r)))) };
    let mut out: Vec<super::Lying> = lying_in(&[win.clone(), win.join("plugins")]).into_iter().filter(|l| !known(&l.at)).collect();
    out.extend(scripts_in(&win.join("ue4ss").join("Mods")).into_iter().filter(|l| !known(&l.at)));
    // a library of Windows with a mod's settings beside it
    out.extend(PROXIES.iter().map(|p| win.join(p)).filter_map(|at| Some(super::Lying { rel: settings::known_at(&at)?.name.into(), at, on: true })).filter(|l| !known(&l.at)));
    out
}
/// The scripts in a folder UE4SS reads, without its own ones.
pub(crate) fn scripts_in(mods: &Path) -> Vec<super::Lying> {
    let list = std::fs::read_to_string(mods.join("mods.txt")).unwrap_or_default().to_lowercase();
    let mut out: Vec<super::Lying> = Vec::new();
    for at in std::fs::read_dir(mods).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let rel = at.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if low(&rel) == "shared" || UE4SS_OWN.contains(&low(&rel).as_str()) || !may_be(&at) { continue; }
        let on = at.join("enabled.txt").is_file() || list.lines().any(|l| l.split_once(':').is_some_and(|(n, v)| n.trim() == rel.to_lowercase() && v.trim() == "1"));
        out.push(super::Lying { at, rel, on });
    }
    out.sort_by_key(|l| low(&l.rel));
    out
}
/// One of them into a folder of its own, with the settings that are named like it.
pub(crate) fn copy_program(from: &Path, to: &Path) -> Result<()> {
    let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if is_script(from) {
        let home = to.join(WIN).join("ue4ss").join("Mods").join(&name);
        for f in walkdir::WalkDir::new(from).max_depth(6).into_iter().flatten().filter(|e| e.file_type().is_file() && ext(&e.file_name().to_string_lossy()) != "log") {
            let at = home.join(f.path().strip_prefix(from).unwrap_or(f.path()));
            std::fs::create_dir_all(at.parent().unwrap_or(&home))?;
            std::fs::copy(f.path(), at)?;
        }
        return Ok(());
    }
    let own = if low(&name).ends_with(".disabled") { &name[..name.len() - 9] } else { &name };
    let win = to.join(WIN);
    std::fs::create_dir_all(&win)?;
    std::fs::copy(from, win.join(own))?;
    if let Some(k) = settings::known_at(from) { for f in k.files(from) { std::fs::copy(&f, win.join(f.file_name().unwrap_or_default()))?; } return Ok(()); }
    let stem = low(&own[..own.len() - 4]);
    for f in std::fs::read_dir(from.parent().unwrap_or(from))?.flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if low(&n).rsplit_once('.').is_some_and(|(s, _)| s == stem) && !guard::is_code(&n) && guard::good(&n) { std::fs::copy(f.path(), win.join(&n))?; }
    }
    Ok(())
}

/// The files of a program that lies in the game's folder and is about to come into the library. They count as gachamod's from then on, so
/// an import that is taken back needs their names (`super::give_back`).
pub(crate) fn lay_of(at: &Path) -> Vec<String> {
    if !at.ancestors().skip(1).any(guard::good_folder) || at.ancestors().any(|d| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Everlight"))) { return Vec::new(); }
    let stem = at.with_extension("");
    let files: Vec<PathBuf> = if let Some(k) = settings::known_at(at) { k.files(at).to_vec() } else if at.is_dir() { walkdir::WalkDir::new(at).max_depth(6).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect() }
        else { std::fs::read_dir(at.parent().unwrap_or(at)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p == at || (p.is_file() && p.with_extension("") == stem && guard::good(&p.file_name().unwrap_or_default().to_string_lossy()))).collect() };
    files.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}
/// This file beside a game's exe is the player's again.
pub(super) fn forget(at: &Path) {
    let Some(win) = at.ancestors().skip(1).find(|d| guard::good_folder(d)) else { return };
    let (mut l, rel) = (guard::read(win), super::rel_name(win, at));
    let n = l.files.len();
    l.files.retain(|k, _| !k.eq_ignore_ascii_case(&rel));
    if l.files.len() < n { let _ = guard::save(win, &l); }
}

// ── the settings of a mod ──

/// gachamod just put these mods into the library: note their programs (known.rs), and the settings as the author shipped them. What differs from
/// these later is the player's, and so is what `carry` put in.
pub(crate) fn brought(db: &Db, mods: &[crate::model::ModEntry]) -> Result<()> {
    for m in mods {
        let dir = Path::new(&m.path);
        let all = parts_in(dir, true);
        if !all.iter().any(|p| p.code) { continue; }
        let mut notes: BTreeMap<String, String> = shipped(dir).into_iter().filter(|(_, s)| s.is_empty()).collect();
        for p in all.iter().filter(|p| !p.code) { if let Some(s) = guard::sha_of(&p.path) { notes.entry(p.rel.clone()).or_insert(s); } }
        crate::xxmi::write_atomic(&dir.join(SHIPPED), &serde_json::to_vec(&notes)?)?;
        known::add(&crate::pack::data_dir_of(db), all.iter().filter(|p| p.code).filter_map(|p| guard::sha_of(&p.path)))?;
    }
    Ok(())
}
pub(crate) const SHIPPED: &str = ".gachamod-code.json";

/// By a setting's place its SHA-256 as the author shipped it, or nothing for one that came from the version before.
fn shipped(dir: &Path) -> BTreeMap<String, String> { std::fs::read(dir.join(SHIPPED)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// The new version of a mod takes over the settings the player changed in the old one, and what its program saved for itself.
pub(crate) fn carry(old: &Path, new: &Path) {
    let (was, now, mut carried) = (shipped(old), parts_in(new, true), BTreeMap::<String, String>::new());
    let known = old.join(SHIPPED).is_file();
    let script = |rel: &str| { let p: Vec<&str> = rel.split('/').collect(); (p.len() > 3 && low(rel).starts_with("ue4ss/mods/")).then(|| p[2].to_string()) };
    let scripts: BTreeSet<String> = now.iter().filter(|p| p.code).filter_map(|p| script(&p.rel)).collect();
    for p in parts_in(old, true).iter().filter(|p| !p.code) {
        if guard::sha_of(&p.path) == was.get(&p.rel).cloned() { continue; }
        // the author can have given the script's folder another name, "Clock v2" after "Clock"
        let rel = match (script(&p.rel), scripts.first()) { (Some(s), Some(n)) if scripts.len() == 1 && s != *n => p.rel.replacen(&s, n, 1), _ => p.rel.clone() };
        let same: Vec<PathBuf> = now.iter().filter(|n| !n.code && n.rel.eq_ignore_ascii_case(&rel)).map(|n| n.path.clone()).collect();
        // one that neither version came with is the program's own
        let own = (same.is_empty() && known && was.get(&p.rel).is_none_or(String::is_empty)).then(|| win_folders(new, true).into_iter().next()).flatten().map(|w| rel.split('/').fold(w, |p, c| p.join(c)));
        for to in same.into_iter().chain(own) {
            // of a mod whose settings the window shows, the ones that came with the new version stay in it, around the player's values
            let both = settings::is_known(&rel).then(|| settings::merged(&std::fs::read(&p.path).ok()?, &std::fs::read(&to).ok()?)).flatten();
            let went = |to: &Path| both.as_ref().map_or_else(|| std::fs::copy(&p.path, to).is_ok(), |b| std::fs::write(to, b).is_ok());
            if to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && went(&to) { carried.insert(rel.clone(), String::new()); }
        }
    }
    if !carried.is_empty() { if let Ok(b) = serde_json::to_vec(&carried) { let _ = std::fs::write(new.join(SHIPPED), b); } }
}

/// A mod that is on and waits for the player's yes to its loader.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Waiting { pub id: String, pub name: String }
/// A mod that is on and whose program can't go in as things are.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Clash { pub id: String, pub name: String, pub file: String, pub why: Why, /** The mod that has the place. */ pub other: Option<String> }
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why { /** Another mod brings a file with that name. */ Mod, /** The loader needs that name. */ Loader, /** Another app's file is there. */ Foreign, /** It is a way past the game's check of mods, and Anomaly is one already. */ Anomaly }

/// How the program mods of a game stand after the last look at its folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub waiting: Vec<Waiting>,
    /// Mods whose program gachamod didn't bring itself (known.rs).
    pub strange: Vec<Waiting>,
    /// What the waiting ones need: "asi", "ue4ss".
    pub needs: Vec<&'static str>,
    /// The player's yes to the loaders is there, or their no, and then nothing asks by itself.
    pub yes: bool,
    pub said_no: bool,
    pub clashes: Vec<Clash>,
    /// Loaders the player said yes to that aren't on this PC yet.
    pub missing: Vec<&'static str>,
    #[serde(skip)] dirs: BTreeMap<String, PathBuf>,
}

static SEEN: Mutex<BTreeMap<String, State>> = Mutex::new(BTreeMap::new());
type Look = Box<dyn Fn(&str, &State) + Send + Sync>;
static LOOK: OnceLock<Look> = OnceLock::new();
/// `f` hears when the program mods of a game stand differently: one waits for the yes, or needs a loader first.
pub fn on_look(f: impl Fn(&str, &State) + Send + Sync + 'static) { let _ = LOOK.set(Box::new(f)); }
fn seen(game: &str, now: State) {
    let new = { let mut s = SEEN.lock().unwrap_or_else(|e| e.into_inner()); s.insert(game.into(), now.clone()).unwrap_or_default() != now };
    if new { if let Some(f) = LOOK.get() { f(game, &now); } }
}
pub fn state(game: &str) -> State { SEEN.lock().unwrap_or_else(|e| e.into_inner()).get(game).cloned().unwrap_or_default() }

/// The player's yes to the loaders in this game, or their no, which takes them out with the programs they load. The files have to be on this PC
/// for a yes (`get`). In the game with the next look at its folder.
pub fn set(db: &Shared, game: &str, on: bool) -> Result<()> {
    { let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?; d.set_setting(&setting(game), if on { "1" } else { "0" })?; }
    super::sync(db, game, true)?;
    Ok(())
}
/// The player says the programs of this mod are theirs, though gachamod didn't bring them (known.rs).
pub fn mine(db: &Shared, game: &str, id: &str) -> Result<()> {
    {
        let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
        let m = crate::library::get(&d, game, id)?;
        known::add(&crate::pack::data_dir_of(&d), parts(Path::new(&m.path)).iter().filter(|p| p.code).filter_map(|p| guard::sha_of(&p.path)))?;
    }
    super::later(game);
    Ok(())
}
fn answer(db: &Db, game: &str) -> Option<bool> { db.setting(&setting(game)).ok().flatten().map(|v| v == "1") }

/// Of mods that bring the same file, this one is the one in the game.
pub fn prefer(db: &Shared, game: &str, id: &str) -> Result<()> {
    {
        let d = db.lock().map_err(|_| Error::Db("The local database is stuck after an earlier error. Restart gachamod".into()))?;
        let mut l = first(&d, game);
        l.retain(|x| x != id);
        l.insert(0, id.into());
        l.truncate(200);
        d.set_setting(&first_key(game), &serde_json::to_string(&l)?)?;
    }
    super::later(game);
    Ok(())
}
fn first(db: &Db, game: &str) -> Vec<String> { db.setting(&first_key(game)).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }

/// What keeps a mod's program out of the game, as (kind, severity, line) for Problems.
pub(crate) fn problems(dir: &Path) -> Vec<(&'static str, &'static str, String)> {
    let s = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some((s, id)) = s.values().find_map(|s| s.dirs.iter().find(|(_, d)| d.as_path() == dir).map(|(id, _)| (s, id.clone()))) else { return Vec::new() };
    let mut out = Vec::new();
    if s.waiting.iter().any(|a| a.id == id) { out.push(("code_ask", "warn", "This mod needs a loader in the game's folder, which isn't set up yet".into())); }
    if s.strange.iter().any(|a| a.id == id) { out.push(("code_strange", "warn", "This mod's program was added or changed outside gachamod, so it isn't in the game".into())); }
    for c in s.clashes.iter().filter(|c| c.id == id) {
        out.push(match c.why {
            Why::Mod => ("code_clash", "warn", format!("{} is also in {}, and the game takes only one of them. That one is in the game now", c.file, c.other.as_deref().unwrap_or("another mod"))),
            Why::Loader => ("code_blocked", "bad", format!("This mod's {} has the name the mod loader needs in this game, so it isn't in the game", c.file)),
            Why::Foreign => ("code_blocked", "bad", format!("{} in the game's folder is from another app, so gachamod left it alone and this mod isn't in the game. Take it out with that app", c.file)),
            Why::Anomaly => ("code_blocked", "warn", format!("{} doesn't work together with switching skins, so it isn't in the game. To use it, turn that off in Settings, In game", c.file)),
        });
    }
    out
}

/// The button beside one of them.
pub(crate) fn fix_of(kind: &str) -> Option<crate::ini::ProblemFix> {
    let k = match kind { "code_ask" => "allow", "code_strange" => "mine", "code_clash" => "first", _ => return None };
    Some(crate::ini::ProblemFix { kind: k.into(), ..Default::default() })
}

// ── the loaders ──

/// UE4SS (MIT, github.com/UE4SS-RE/RE-UE4SS): the scripts on GameBanana are made for it. Its packed release is kept as it came and checked by
/// hash before every use, so what goes into a game is always what its authors released. New version: change these three lines, run
/// the ignored test `the_real_loaders_go_in`, and read program-mods.md in the private notes.
const UE4SS_URL: &str = "https://github.com/UE4SS-RE/RE-UE4SS/releases/download/v4.0.0/UE4SS_v4.0.0.zip";
const UE4SS_SHA: &str = "251ad0d1381a241750e036f5918cbf2b5d7ec58ebc608cb2dd09d459d0c81e45";
const UE4SS_LEN: u64 = 8_758_673;
/// In gachamod's own folder: that package, and where programs were put.
pub const FOLDER: &str = "programs";
fn ue4ss_zip(data: &Path) -> PathBuf { data.join(FOLDER).join("UE4SS.zip") }

/// Load what is missing of these loaders ("asi", "ue4ss"). `progress`: bytes so far and in all.
pub async fn get(http: &reqwest::Client, data: &Path, needs: &[&str], progress: impl Fn(u64, u64) + Send + Sync) -> Result<()> {
    let script = needs.contains(&"ue4ss") && place::ue4ss_bytes(data).is_none();
    let asi = !needs.is_empty() && super::sigcheck::loader_bytes(data).is_none();
    let all = if script { UE4SS_LEN } else { 0 } + if asi { super::sigcheck::LOADER_LEN } else { 0 };
    // UE4SS is started by the other one
    if asi { super::sigcheck::get_loader(http, data, |n| progress(n, all)).await?; }
    if script {
        let b = super::tool::load(http, UE4SS_URL, "UE4SS", UE4SS_LEN, UE4SS_SHA, |n| progress(all - UE4SS_LEN + n, all)).await?;
        std::fs::create_dir_all(data.join(FOLDER))?;
        crate::xxmi::write_atomic(&ue4ss_zip(data), &b)?;
    }
    Ok(())
}

// ── a start with scripts ──

/// Scripts are in this game, as far as gachamod put them there.
pub(super) fn has_scripts(win: &Path) -> bool { guard::read(win).files.iter().any(|(r, i)| !i.of.is_empty() && on_ue4ss(r)) }
/// What UE4SS wrote since this start: true once it started a mod, false when it gave up. None: not that far yet.
pub(super) fn log_says(win: &Path, since: std::time::SystemTime) -> Option<bool> {
    let at = win.join("ue4ss").join("UE4SS.log");
    if at.metadata().ok()?.modified().ok()? < since { return None; }
    let t = String::from_utf8_lossy(&std::fs::read(at).ok()?).into_owned();
    if t.contains("Fatal Error:") { Some(false) } else { t.contains("starting mod.").then_some(true) }
}
pub(super) fn line(up: super::CameUp, says: Option<bool>) -> Option<&'static str> {
    match (up, says) {
        (_, Some(false)) => Some("UE4SS doesn't know this version of the game yet, so mods with a Lua script don't work. Your other mods do"),
        (super::CameUp::Without, _) => Some("UE4SS didn't start with the game, so mods with a Lua script don't work"),
        _ => None,
    }
}

/// Before a reset: everything out of the games, with the settings of the mods home first. How many files a game still holds.
pub(super) fn leave(db: &Shared, data: &Path) -> u32 {
    for g in ["sp", "nte"] { if let Ok(Some(j)) = super::plain_job(db, g) { home(&j.code, &[]); } }
    let held = guard::places(data).iter().map(|w| guard::clear(w)).sum();
    if held == 0 { let _ = std::fs::remove_file(data.join(guard::PLACES)); }
    known::forget(data);
    held
}

// what they check is beside a Windows game's exe
#[cfg(all(test, windows))]
mod tests;
