//! Sandbox copies of gachamod, for testing a fresh start or a move from another manager without touching the real
//! setup. Owner: SYSTEM area (testing; docs/spec.md, "Testing").
//!
//! A copy started with `GACHAMOD_SANDBOX=<folder>` (or `--sandbox=<folder>`, which survives a start as administrator,
//! where Windows drops the environment) keeps its data in `<folder>/data` and sees only the fake installs fixtures.rs
//! lays out under `<folder>`: XXMI, community loaders, game folders, launchers, and the stand-ins for %APPDATA%,
//! %LOCALAPPDATA%, %ProgramData% and %USERPROFILE% (`env_dir`) and for the registry (registry.rs). Everything that reads a
//! real install path asks here first (games.rs detection, xxmi.rs, wine.rs, launch.rs, storage.rs), and changes that reach
//! outside the folder are refused with a clear line: starting a game, file associations, desktop shortcuts, starting as
//! administrator, updating, a folder outside it. The copy skips the single-instance check, so it runs beside the real one
//! and never takes its place (src-tauri lib.rs).
//!
//! `make_fresh`, `make_from` and `make_copy` build a sandbox folder under `base()` (%TEMP%\gachamod-sandboxes) for the
//! Testing page and scripts/sandbox.mjs (through the `sandbox` example).

use crate::error::{Error, Result};
use crate::fixtures::{self, FixtureInfo};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const ENV: &str = "GACHAMOD_SANDBOX";
pub const ARG: &str = "--sandbox=";
/// Set by the Testing page on the copies it starts: the real copy's data folder, where the checklist lives, so ticks
/// made in a sandbox copy show in the real one.
pub const TESTS_ENV: &str = "GACHAMOD_TESTS_HOME";
/// The note each sandbox folder gets, read by `list`.
const NOTE: &str = "sandbox.json";

/// Messages for what a sandbox copy refuses (each has its pattern in src/lib/i18n/backend.ts).
pub const NO_PLAY: &str = "This is a sandbox copy for testing, so it doesn't start games. Test Play in the real gachamod";
pub const NO_XXMI: &str = "This is a sandbox copy for testing, so it doesn't open XXMI Launcher";
pub const NO_SHORTCUTS: &str = "This is a sandbox copy for testing, so it doesn't make or remove desktop shortcuts";
pub const NO_ADMIN: &str = "This is a sandbox copy for testing, so it doesn't start as administrator";
pub const NO_LINKS: &str = "This is a sandbox copy for testing, so it doesn't change which app opens files and links";
pub const NO_OUTSIDE: &str = "This is a sandbox copy for testing, so it only uses folders inside the sandbox";
pub const NO_UPDATE: &str = "This is a sandbox copy for testing, so it doesn't update gachamod. Update in the real gachamod";
pub const NO_SETUP: &str = "This is a sandbox copy for testing, so it doesn't open gachamod setup";

/// The sandbox folder from an environment value and the command line: `--sandbox=<folder>` wins, then the value.
/// Empty values count as none.
pub fn parse(env: Option<OsString>, args: impl IntoIterator<Item = OsString>) -> Option<PathBuf> {
    let from_arg = args.into_iter().find_map(|a| a.to_str().and_then(|s| s.strip_prefix(ARG)).map(|s| s.trim_matches('"').to_string()));
    let raw = from_arg.map(PathBuf::from).or_else(|| env.map(PathBuf::from)).filter(|p| !p.as_os_str().is_empty())?;
    Some(if raw.is_absolute() { raw } else { std::env::current_dir().map(|d| d.join(&raw)).unwrap_or(raw) })
}

/// The sandbox folder this copy runs in, or None for the real gachamod. Read once.
pub fn root() -> Option<PathBuf> {
    #[cfg(test)]
    { TEST_ROOT.with(|r| r.borrow().clone()) }
    #[cfg(not(test))]
    {
        static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        ROOT.get_or_init(|| parse(std::env::var_os(ENV), std::env::args_os())).clone()
    }
}

// Tests never read the environment: a sandbox is on only for a test that sets one on its own thread (`with_root`).
#[cfg(test)]
thread_local! { static TEST_ROOT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) }; }

/// Run `f` as if this copy ran in the sandbox `root` (tests only, this thread only).
#[cfg(test)]
pub fn with_root<T>(root: &Path, f: impl FnOnce() -> T) -> T {
    struct Back;
    impl Drop for Back { fn drop(&mut self) { TEST_ROOT.with(|r| *r.borrow_mut() = None); } }
    TEST_ROOT.with(|r| *r.borrow_mut() = Some(root.to_path_buf()));
    let _back = Back;
    f()
}

pub fn on() -> bool { root().is_some() }

/// `<sandbox>/data`: the app's own data (database, logs, trash, downloads).
pub fn data_dir() -> Option<PathBuf> { root().map(|r| r.join("data")) }

/// `<sandbox>/data/webview`: WebView2's profile for the copy's windows, apart from the real one's.
pub fn webview_dir() -> Option<PathBuf> { data_dir().map(|d| d.join("webview")) }

/// The fake XXMI Launcher folder.
pub fn xxmi_root() -> Option<PathBuf> { root().map(|r| fixtures::xxmi_root(&r)) }

/// The stand-in for a folder variable: APPDATA, LOCALAPPDATA, PROGRAMDATA, USERPROFILE or HOME. In the real copy, the
/// variable itself. Code that reads other apps' files asks here instead of `std::env::var_os`.
pub fn env_dir(var: &str) -> Option<PathBuf> {
    let Some(r) = root() else { return std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from) };
    match var.to_ascii_uppercase().as_str() {
        "APPDATA" => Some(fixtures::roaming(&r)),
        "LOCALAPPDATA" => Some(fixtures::local(&r)),
        "PROGRAMDATA" => Some(fixtures::program_data(&r)),
        "USERPROFILE" | "HOME" => Some(fixtures::home(&r)),
        _ => None,
    }
}

/// `p` may be used: always in the real copy, and in a sandbox only when it is inside the sandbox folder.
pub fn allows(p: &Path) -> bool {
    let Some(r) = root() else { return true };
    let norm = |p: &Path| p.components().collect::<PathBuf>().to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (r, p) = (norm(&r), norm(p));
    p == r || p.starts_with(&format!("{r}\\"))
}

/// Err(`message`) in a sandbox copy, Ok in the real one.
pub fn refuse(message: &'static str) -> Result<()> {
    if on() { Err(Error::Invalid(message.into())) } else { Ok(()) }
}

/// Where the Testing page and scripts/sandbox.mjs make sandboxes: %TEMP%\gachamod-sandboxes.
pub fn base() -> PathBuf { std::env::temp_dir().join("gachamod-sandboxes") }

/// What the pretended PC of a brand-new user has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Has {
    /// No games, no launchers and no XXMI.
    Nothing,
    /// The games with their launchers, and no mod loader.
    Games,
    /// The games, and XXMI Launcher with their loaders.
    #[default]
    Xxmi,
}

/// What a sandbox folder was made from, kept in its `sandbox.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    pub root: PathBuf,
    /// "fresh", "from" (a manager's fake library) or "copy" (a copy of a real folder).
    pub kind: String,
    /// For "fresh": what the PC has.
    #[serde(default)]
    pub has: Has,
    pub games: Vec<String>,
    #[serde(default)]
    pub manager: Option<String>,
    /// The real folder a "copy" came from.
    #[serde(default)]
    pub from: Option<PathBuf>,
    /// Mod folders it holds.
    pub mods: usize,
    /// When it was made, ms since 1970.
    pub made: i64,
}

/// A new, empty sandbox folder under `base`: `<date>-<time>-<tag>`, with a number added when that is taken.
pub fn new_root(base: &Path, tag: &str) -> Result<PathBuf> {
    let tag: String = tag.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' }).collect();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    for n in 0..100 {
        let name = if n == 0 { format!("{stamp}-{tag}") } else { format!("{stamp}-{tag}-{n}") };
        let p = base.join(name);
        if !p.exists() { std::fs::create_dir_all(&p)?; return Ok(p); }
    }
    Err(Error::Invalid("Couldn't make a new sandbox folder. Clear old sandboxes and try again".into()))
}

fn finish(root: &Path, kind: &str, has: Has, games: Vec<String>, manager: Option<String>, from: Option<PathBuf>, infos: &[FixtureInfo]) -> Result<Made> {
    std::fs::create_dir_all(root.join("data"))?;
    let made = Made { root: root.to_path_buf(), kind: kind.into(), has, games, manager, from, mods: infos.iter().map(|i| i.mods).sum(), made: chrono::Utc::now().timestamp_millis() };
    std::fs::write(root.join(NOTE), serde_json::to_string_pretty(&made).map_err(|e| Error::Invalid(e.to_string()))?)?;
    Ok(made)
}

/// The end of a fresh sandbox's folder name.
pub fn fresh_tag(games: &[String], has: Has) -> String {
    let which = match games { [one] => one.as_str(), _ => "all" };
    match has { Has::Nothing => "fresh-nothing".into(), Has::Games => format!("fresh-{which}-noxxmi"), Has::Xxmi => format!("fresh-{which}") }
}

/// A brand-new user whose PC has this much: `games` (every game of XXMI's and with `.pak` mods when empty) with the launchers
/// they came with, and XXMI with an empty Mods folder for each. No data yet, so the copy opens on its first-start page.
pub fn make_fresh(root: &Path, games: &[String], has: Has) -> Result<Made> {
    fixtures::empty(root)?;
    let list: Vec<String> = if has == Has::Nothing { Vec::new() } else if games.is_empty() {
        crate::games::GAMES.iter().filter(|g| g.xxmi || g.paks()).map(|g| g.id.to_string()).collect()
    } else { games.to_vec() };
    for g in &list {
        if has == Has::Xxmi { fixtures::build(root, g, None)?; } else { let g = crate::games::require_def(g)?; fixtures::game(root, g, fixtures::via(g))?; }
    }
    finish(root, "fresh", has, list, None, None, &[])
}

/// Someone moving from `manager`: that manager's fake library for `game` (its first game when None).
pub fn make_from(root: &Path, manager: &str, game: Option<&str>) -> Result<Made> {
    let m = fixtures::managers().into_iter().find(|m| m.key == manager)
        .ok_or_else(|| Error::Invalid(format!("There's no fake library for {manager} yet")))?;
    let game = match game { Some(g) => g.to_string(), None => m.games.first().map(|g| g.to_string()).ok_or_else(|| Error::Invalid(format!("{} has no games in the fixtures", m.name)))? };
    let info = crate::progress::aside(0.0, 0.0, || fixtures::build(root, &game, Some(manager)))?;
    finish(root, "from", Has::Xxmi, vec![game], Some(manager.into()), None, &[info])
}

/// A copy of a real folder (another manager's Mods folder, or a loader folder holding Mods) as `game`'s Mods folder
/// in a fresh fake install: for `.pak` mods the one in the game, where they are found like mods put there by hand. The
/// real folder is only read. A manager's links come along: one to a mod inside the folder
/// is made again in the copy, one to a mod elsewhere becomes a copy of that mod.
pub fn make_copy(root: &Path, game: &str, from: &Path) -> Result<Made> {
    if !from.is_dir() { return Err(Error::NotSetUp(format!("{} isn't a folder", from.display()))); }
    if allows(from) && on() { return Err(Error::Invalid("Pick a folder outside this sandbox".into())); }
    let mut info = fixtures::build(root, game, None)?;
    // a loader folder (d3dx.ini beside Mods): its Mods is what's wanted
    let src = if from.join("d3dx.ini").is_file() && from.join("Mods").is_dir() { from.join("Mods") } else { from.to_path_buf() };
    let files: Vec<walkdir::DirEntry> = walkdir::WalkDir::new(&src).min_depth(1).into_iter().filter_map(|e| e.ok()).collect();
    let real = std::fs::canonicalize(&src)?;
    let linked = |e: &walkdir::DirEntry| if e.path_is_symlink() { std::fs::canonicalize(e.path()).ok() } else { None };
    let size = |d: &Path| walkdir::WalkDir::new(d).into_iter().flatten().filter(|e| e.file_type().is_file()).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum::<u64>();
    let outside: u64 = files.iter().filter_map(linked).filter(|t| !t.starts_with(&real)).map(|t| size(&t)).sum();
    std::fs::create_dir_all(&info.mods_dir)?;
    crate::platform::ensure_room(&info.mods_dir, size(&src) + outside)?;
    let mut links = Vec::new();
    for e in crate::progress::each(&files) {
        let rel = e.path().strip_prefix(&src).map_err(|_| Error::Invalid("A file was outside the folder".into()))?;
        let to = info.mods_dir.join(rel);
        if e.path_is_symlink() {
            // a link to nothing has nothing to copy
            if let Some(t) = linked(e) {
                match t.strip_prefix(&real) {
                    Ok(inner) => links.push((info.mods_dir.join(inner), to)),
                    Err(_) if t.is_dir() => crate::migrate::copy_tree(&t, &to)?,
                    Err(_) => { std::fs::copy(&t, &to)?; }
                }
            }
        } else if e.file_type().is_dir() { std::fs::create_dir_all(&to)?; } else {
            if let Some(p) = to.parent() { std::fs::create_dir_all(p)?; }
            std::fs::copy(e.path(), &to).map_err(|source| Error::IoAt { path: e.path().to_path_buf(), source })?;
        }
    }
    // once what they point at is there
    for (t, at) in &links { if t.is_dir() && !crate::migrate::make_link(t, at) { crate::migrate::copy_tree(t, at)?; } }
    info.mods = if crate::games::require_def(game)?.paks() { crate::paks::lying_in(&info.mods_dir).len() } else { mod_folders(&info.mods_dir) };
    finish(root, "copy", Has::Xxmi, vec![game.into()], None, Some(src), &[info])
}

/// Mod folders under `mods`: folders with an ini of their own, not counting folders inside one (a mod's parts), so
/// a manager's `Character/<name>/<mod>` layout counts its mods, not its groups.
fn mod_folders(mods: &Path) -> usize {
    let has_ini = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten()
        .any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")));
    let mut n = 0;
    let mut walk = walkdir::WalkDir::new(mods).min_depth(1).into_iter();
    while let Some(Ok(e)) = walk.next() {
        if !e.file_type().is_dir() { continue; }
        if has_ini(e.path()) { n += 1; walk.skip_current_dir(); }
    }
    n
}

/// The sandboxes under `base`, newest first.
pub fn list(base: &Path) -> Vec<Made> {
    let mut out: Vec<Made> = std::fs::read_dir(base).into_iter().flatten().flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join(NOTE)).ok().and_then(|t| serde_json::from_str::<Made>(&t).ok()).map(|mut m| { m.root = e.path(); m }))
        .collect();
    out.sort_by(|a, b| b.made.cmp(&a.made));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gachamod-sandbox-{tag}-{}", crate::library::new_id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_argument_wins_over_the_environment() {
        let args = |a: &[&str]| a.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(parse(None, args(&["gachamod.exe"])), None);
        assert_eq!(parse(Some("".into()), args(&["gachamod.exe"])), None);
        let abs = std::env::temp_dir().join("sb-a");
        assert_eq!(parse(Some(abs.clone().into()), args(&["x"])), Some(abs.clone()));
        let other = std::env::temp_dir().join("sb-b");
        let arg = format!("{ARG}{}", other.display());
        assert_eq!(parse(Some(abs.into()), args(&["x", &arg])), Some(other));
    }

    #[test]
    fn outside_a_sandbox_nothing_changes() {
        assert!(!on());
        assert!(refuse(NO_PLAY).is_ok());
        assert!(allows(Path::new(r"C:\Games")));
        assert_eq!(env_dir("APPDATA"), std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from));
    }

    /// The folders of every file detection found, each of them in the sandbox.
    fn found_in(root: &Path) -> Vec<(&'static str, bool, bool)> {
        let found = crate::games::discover(None);
        for f in &found { for p in [&f.game_dir, &f.importer_dir].into_iter().flatten() { assert!(p.starts_with(root), "{} {}", f.game, p.display()); } }
        found.iter().map(|f| (f.game, f.game_dir.is_some(), f.importer_dir.is_some())).collect()
    }

    #[test]
    fn a_fresh_pc_has_as_much_as_was_asked_for() {
        let root = temp("has");
        for has in [Has::Nothing, Has::Games, Has::Xxmi] {
            let at = root.join(format!("{has:?}"));
            let made = make_fresh(&at, &[], has).unwrap();
            assert_eq!((made.has, made.mods, made.games.len()), (has, 0, if has == Has::Nothing { 0 } else { 8 }));
            with_root(&at, || {
                let found = found_in(&at);
                assert_eq!(crate::xxmi::status(None).unwrap().found, has == Has::Xxmi);
                assert_eq!(found.len(), made.games.len(), "{has:?}: {found:?}");
                for (game, dir, loader) in found {
                    assert_eq!((dir, loader), (true, has == Has::Xxmi && crate::games::def(game).unwrap().xxmi), "{has:?}: {game}");
                }
            });
        }
        // one game alone, and a folder made before a PC could have less than everything
        assert_eq!(make_fresh(&root.join("one"), &["nte".into()], Has::Games).unwrap().games, ["nte"]);
        let old = r#"{ "root": "x", "kind": "fresh", "games": ["zzz"], "mods": 0, "made": 1 }"#;
        assert_eq!(serde_json::from_str::<Made>(old).unwrap().has, Has::Xxmi);
        fs::remove_dir_all(&root).unwrap();
    }

    /// The whole way of a `.pak` mod in a sandbox: gachamod's own folder in its data, the game's folder in its `Games`.
    #[test]
    fn pak_mods_come_and_go_inside_the_sandbox() {
        for game in ["sp", "nte"] {
            let root = temp("paks");
            make_from(&root, "byhand", Some(game)).unwrap();
            let files = || walkdir::WalkDir::new(root.join("Games")).into_iter().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "pak")).count();
            assert_eq!(files(), 6);
            with_root(&root, || {
                let db = std::sync::Arc::new(std::sync::Mutex::new(crate::db::Db::open(&root.join("data").join("gachamod.sqlite")).unwrap()));
                let one = |id: &str, on: bool| { crate::library::set_enabled(&db.lock().unwrap(), game, &[id.to_string()], on).unwrap(); crate::paks::sync(&db, game, true).unwrap(); files() };
                { let d = db.lock().unwrap(); crate::games::apply(&d, &crate::games::discover(None)).unwrap(); }
                let paths = crate::games::paths(&db.lock().unwrap(), game).unwrap();
                assert_eq!(paths.mods_dir.map(PathBuf::from), Some(root.join("data").join(crate::games::def(game).unwrap().name).join("Mods")));
                assert!(PathBuf::from(paths.game_dir.unwrap()).starts_with(root.join("Games")));
                let there = crate::migrate::detect(&db, game, None).unwrap();
                assert_eq!(there.iter().map(|m| (m.id.as_str(), m.outside)).collect::<Vec<_>>(), [("byhand", 6)]);
                let came = crate::migrate::import(&db, game, "byhand", &Default::default()).unwrap();
                assert_eq!(came.added.len(), 6, "{:?}", came.notes);
                let mods = crate::library::scan(&db, game).unwrap();
                assert!(mods.iter().all(|m| m.enabled && Path::new(&m.path).starts_with(&root)));
                let who = fixtures::characters(game);
                assert!(mods.iter().all(|m| m.character.as_deref().is_some_and(|c| who.contains(&c))), "{:?}", mods.iter().map(|m| (&m.name, &m.character)).collect::<Vec<_>>());
                assert_eq!(files(), 6, "each once");
                assert_eq!((one(&mods[0].id, false), one(&mods[0].id, true)), (5, 6));
                // the mod loaders, ReShade and OptiScaler keep their files in the one and put them into the other
                let d = db.lock().unwrap();
                assert_eq!(crate::pack::data_dir_of(&d), root.join("data"));
                assert!(crate::paks::exe_dir(&d, game).unwrap().unwrap().starts_with(root.join("Games")));
            });
            // thumbnails and the database are let go of a moment later
            for _ in 0..50 { if fs::remove_dir_all(&root).is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(40)); }
        }
    }

    /// A folder on the real PC, picked by hand in a sandbox, is refused.
    #[test]
    fn a_real_folder_isnt_taken() {
        let (root, real) = (temp("inside"), temp("real-game"));
        make_fresh(&root, &["sp".into()], Has::Games).unwrap();
        let game = real.join("Silver Palace");
        fs::create_dir_all(game.join("SilverPalace").join("Content").join("Paks")).unwrap();
        fs::write(game.join("SilverPalaceClient.exe"), "").unwrap();
        let db = crate::db::Db::memory().unwrap();
        let text = |p: &Path| Some(p.to_string_lossy().into_owned());
        with_root(&root, || {
            use crate::games::{adopt, paths, save_paths, GamePaths};
            assert_eq!(save_paths(&db, "sp", &GamePaths { game_dir: text(&game), ..Default::default() }).unwrap_err().to_string(), NO_OUTSIDE);
            assert_eq!(save_paths(&db, "zzz", &GamePaths { mods_dir: text(&real), ..Default::default() }).unwrap_err().to_string(), NO_OUTSIDE);
            assert_eq!(adopt(&db, &real).unwrap_err().to_string(), NO_OUTSIDE);
            assert!(paths(&db, "sp").unwrap().game_dir.is_none());
        });
        assert!(crate::games::adopt(&db, &real).is_ok(), "the real gachamod takes it");
        for d in [&root, &real] { fs::remove_dir_all(d).unwrap(); }
    }

    #[test]
    fn a_sandbox_returns_no_real_path() {
        let root = temp("paths");
        make_fresh(&root, &["zzz".into(), "gi".into(), "hi3".into()], Has::Xxmi).unwrap();
        with_root(&root, || {
            assert!(on());
            for var in ["APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "USERPROFILE", "HOME"] { assert!(env_dir(var).unwrap().starts_with(&root), "{var}"); }
            assert!(!allows(Path::new(r"C:\Program Files\HoYoPlay")));
            assert!(allows(&root.join("XXMI Launcher").join("ZZMI")));
            assert_eq!(crate::xxmi::default_root(), Some(root.join("XXMI Launcher")));
            // a folder set by hand outside the sandbox is ignored
            assert_eq!(crate::xxmi::find_root(Some(r"C:\XXMI Launcher")), Some(root.join("XXMI Launcher")));
            assert!(crate::wine::home().unwrap().starts_with(&root));
            assert!(crate::wine::prefixes().is_empty());
            assert!(crate::wine::roaming_dirs().iter().all(|(p, _)| p.starts_with(&root)));
            assert!(crate::launch::processes().is_empty() && crate::launch::running_games().is_empty());
            let found = crate::games::discover(None);
            assert!(!found.is_empty());
            for f in &found {
                for p in [&f.game_dir, &f.importer_dir].into_iter().flatten() { assert!(p.starts_with(&root), "{} {}", f.game, p.display()); }
            }
            let zzz = found.iter().find(|f| f.game == "zzz").unwrap();
            assert!(zzz.via_xxmi && zzz.game_dir.is_some() && zzz.importer_dir.is_some());
            assert!(!found.iter().any(|f| f.game == "hsr"), "a game the sandbox doesn't hold isn't found");
            assert!(crate::games::steam_exe().is_none());
            // the PC's own browsers and apps
            assert!(crate::gb_browser::default_browser().is_none() && crate::gb_browser::profiles().is_empty());
            assert!(crate::extensions::expand_env("%AppData%/App/a.exe").unwrap().starts_with(&root) && crate::extensions::expand_env("%ProgramFiles%/App").is_none());
        });
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_sandbox_refuses_what_reaches_outside() {
        let root = temp("refuse");
        make_fresh(&root, &["zzz".into()], Has::Xxmi).unwrap();
        let db = crate::db::Db::memory().unwrap();
        with_root(&root, || {
            let found = crate::games::discover(None);
            crate::games::apply(&db, &found).unwrap();
            assert_eq!(crate::launch::plan(&db, "zzz", false).unwrap_err().to_string(), NO_PLAY);
            assert_eq!(crate::xxmi::launch(None, "ZZMI").unwrap_err().to_string(), NO_PLAY);
            assert_eq!(crate::devtools::set_always_admin(true).unwrap_err().to_string(), NO_ADMIN);
            assert_eq!(crate::devtools::restart_elevated(0).unwrap_err().to_string(), NO_ADMIN);
            let exe = Path::new(r"C:\made up\gachamod.exe");
            assert_eq!(crate::platform::set(exe, "links", true).unwrap_err().to_string(), NO_LINKS);
            crate::platform::register_free(exe, &[]).unwrap();
            assert!(!crate::devtools::win::set_reg_value(r"Software\gachamod sandbox test", "a", Some("1")));
        });
        assert!(crate::platform::integrations(Path::new(r"C:\made up\gachamod.exe")).unwrap().iter().all(|i| !i.ours));
        #[cfg(windows)]
        assert_eq!(crate::devtools::win::reg_value(r"Software\gachamod sandbox test", "a"), None);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn copies_read_the_real_folder_and_fill_the_mods_folder() {
        let (real, base) = (temp("real"), temp("copy"));
        let root = new_root(&base, "copy zzz").unwrap();
        let loader = real.join("ZZMI");
        fs::create_dir_all(loader.join("Mods").join("Ellen Maid")).unwrap();
        fs::write(loader.join("Mods").join("Ellen Maid").join("mod.ini"), "[TextureOverride]\n").unwrap();
        fs::create_dir_all(loader.join("Mods").join("DISABLED_Old")).unwrap();
        fs::write(loader.join("Mods").join("DISABLED_Old").join("Old.ini"), "").unwrap();
        fs::create_dir_all(loader.join("Mods").join("Character").join("Ellen").join("Shark").join("Parts")).unwrap();
        fs::write(loader.join("Mods").join("Character").join("Ellen").join("Shark").join("Shark.ini"), "").unwrap();
        fs::write(loader.join("Mods").join("Character").join("Ellen").join("Shark").join("Parts").join("p.ini"), "").unwrap();
        fs::write(loader.join("d3dx.ini"), "").unwrap();
        let made = make_copy(&root, "zzz", &loader).unwrap();
        assert_eq!(made.mods, 3, "Ellen Maid, DISABLED_Old and Character/Ellen/Shark (its Parts aren't a mod)");
        let mods = root.join("XXMI Launcher").join("ZZMI").join("Mods");
        assert!(mods.join("Ellen Maid").join("mod.ini").is_file() && mods.join("DISABLED_Old").is_dir());
        assert!(loader.join("Mods").join("Ellen Maid").join("mod.ini").is_file(), "the real folder keeps its files");
        assert!(root.file_name().unwrap().to_string_lossy().ends_with("-copy-zzz"));
        let listed = list(&base);
        assert_eq!(listed.len(), 1);
        assert_eq!((listed[0].root.clone(), listed[0].kind.as_str()), (root.clone(), "copy"));
        fs::remove_dir_all(&base).unwrap();
        fs::remove_dir_all(&real).unwrap();
    }

    /// A folder with `.pak` mods goes to where the game loads them from, so the copy offers to bring them in.
    #[test]
    fn copies_of_pak_mods_lie_in_the_game() {
        let (real, base) = (temp("real-paks"), temp("copy-paks"));
        fs::create_dir_all(real.join("Bunny")).unwrap();
        for f in ["Uid_99_P.pak", "Uid_99_P.utoc", "Bunny/Bunny_98_P.pak"] { fs::write(real.join(f), "x").unwrap(); }
        for game in ["sp", "nte"] {
            let root = new_root(&base, game).unwrap();
            assert_eq!(make_copy(&root, game, &real).unwrap().mods, 2);
            with_root(&root, || {
                let db = std::sync::Arc::new(std::sync::Mutex::new(crate::db::Db::open(&root.join("data").join("gachamod.sqlite")).unwrap()));
                crate::games::apply(&db.lock().unwrap(), &crate::games::discover(None)).unwrap();
                let there = crate::migrate::detect(&db, game, None).unwrap();
                assert_eq!(there.iter().map(|m| (m.id.as_str(), m.outside)).collect::<Vec<_>>(), [("byhand", 2)], "{game}");
            });
        }
        for d in [&base, &real] { fs::remove_dir_all(d).unwrap(); }
    }

    /// Managers that link mods into Mods: the copy has the same mods, and none of its links leave the sandbox.
    #[test]
    fn copies_bring_linked_mods_along() {
        let (real, base) = (temp("real-links"), temp("copy-links"));
        let root = new_root(&base, "copy zzz").unwrap();
        let mods = real.join("Mods");
        for m in ["Lib/Jane", "Mods/DISABLED Store/Ellen"] {
            fs::create_dir_all(real.join(m)).unwrap();
            fs::write(real.join(m).join("mod.ini"), "[TextureOverride]\n").unwrap();
        }
        fs::create_dir_all(mods.join("On")).unwrap();
        let ok = crate::migrate::make_link(&real.join("Lib").join("Jane"), &mods.join("Jane")) && crate::migrate::make_link(&mods.join("DISABLED Store").join("Ellen"), &mods.join("On").join("Ellen"));
        if ok {
            make_copy(&root, "zzz", &mods).unwrap();
            let copy = root.join("XXMI Launcher").join("ZZMI").join("Mods");
            let is_link = |p: &Path| fs::symlink_metadata(p).unwrap().file_type().is_symlink();
            assert!(copy.join("Jane").join("mod.ini").is_file() && !is_link(&copy.join("Jane")));
            assert!(copy.join("On").join("Ellen").join("mod.ini").is_file() && is_link(&copy.join("On").join("Ellen")));
            assert!(fs::canonicalize(copy.join("On").join("Ellen")).unwrap().starts_with(fs::canonicalize(&root).unwrap()));
            assert!(is_link(&mods.join("Jane")) && real.join("Lib").join("Jane").join("mod.ini").is_file(), "the real folder keeps its links");
        }
        fs::remove_dir_all(&base).unwrap();
        fs::remove_dir_all(&real).unwrap();
    }
}
